// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The template deformation (`mri_watershed/mri_watershed.cpp`): `Template_Deformation`
//! (4618-4788), `read_geometry` (4792-4822), `brain_params` (4824-4920), `init_surf_to_image`
//! (4922-4937), `write_image` (4940-5017), `MRISpeelBrain` (6261-6428), `shrinkstep` (6433-6512),
//! `writeSurface` (980-992).
//!
//! A sphere made from the brain's basins (`ic4.tri`, 2,562 vertices) is moved to their border; the
//! values of the cerebrospinal fluid, grey and white matter are measured around it, by region with
//! the atlas ([`super::local`]); a finer sphere (`ic5.tri`, 10,242 vertices) is fitted to the
//! peeled volume, compared with a template of the brain's shape ([`super::validate`]) and refined
//! with values local to each vertex ([`super::fine`]).
//!
//! `MRISpeelBrain`'s filling: FreeSurfer sweeps the whole volume forwards and backwards until
//! nothing changes; the voxels it reaches are those joined to voxel (1, 1, 1) by faces through
//! voxels the surface does not touch, found here by rows ([`fill_outside`]), the same set.
//! `brain_size`'s debug counterparts (`calcBrainSize`, `#ifndef __OPTIMIZE__`) are not in the
//! official build.

use std::io::Write;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::ORIGINAL_VERTICES;
use larmorx_freesurfer_surf::{mp_slow, positions, readwrite};
use larmorx_freesurfer_volume::vgeom::get_vol_geom;

use super::fine::{compute_local_values, fine_segmentation, go_to_closest_darkest_point};
use super::fit::{Force2, calc_force1, fit_shape, highly_tesselated_smoothed_surface};
use super::geom::{ToVox, cvt, init_direction, nverts, positions as pos_of, to_world, vi};
use super::local::{compute_closer_label, local_params};
use super::main::{Run, error};
use super::types::{MriVariables, StripParms};
use super::validate::{Field, correct_surface, scale_fields, validation_surface_shape};

/// The streams for a surface function.
macro_rules! io {
    ($r:expr) => {
        &mut Io {
            out: &mut *$r.out,
            err: &mut *$r.err,
            env: $r.env,
        }
    };
}
pub(crate) use io;

/// The unit checks' stage, when a hook is set.
fn stage(g: &Globals, r: &mut Run, name: &str, parms: &StripParms, v: &MriVariables) {
    let _ = g;
    if let Some(h) = r.surf_hook {
        h(r.out, name, parms, v);
    }
}

/// `$FREESURFER_HOME/<rest>`; without the variable, FreeSurfer's error.
pub fn home_file(r: &mut Run, rest: &str) -> Result<String, Fatal> {
    match r.env.get("FREESURFER_HOME") {
        Some(h) => Ok(format!("{}/{rest}", h.to_string_lossy())),
        None => Err(error(
            r.out,
            "\n\nCannot find the environment variable FREESURFER_HOME\n",
        )),
    }
}

/// `read_geometry(type, MRI_var, surf_fname)`: the sphere `ic4.tri` (0) or `ic5.tri` (1) of
/// `$FREESURFER_HOME/lib/bem`, or the surface `surf_fname` (2), its normals computed. A surface
/// that cannot be read ends the program with `Could not open the file <surf_fname>` (for the
/// spheres FreeSurfer prints its `NULL` name, `(null)`).
pub fn read_geometry(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    kind: i32,
    surf_fname: Option<&str>,
) -> Result<Mris, Fatal> {
    let home = home_file(r, "lib/bem/")?;
    let fname = match kind {
        0 => format!("{home}ic4.tri"),
        1 => format!("{home}ic5.tri"),
        _ => surf_fname.unwrap_or("").to_owned(),
    };
    let dir = r.dir;
    let Some(mut mris) = readwrite::read(g, sg, io!(r), dir, &fname, true)? else {
        log::error_exit(
            g,
            r.err,
            ERROR_NOFILE,
            &format!(
                "Could not open the file {}\n",
                surf_fname.unwrap_or("(null)")
            ),
        )?;
        unreachable!("ErrorExit ends the program")
    };
    mp_slow::compute_normals(g, sg, io!(r), &mut mris);
    Ok(mris)
}

/// `brain_params(MRI_var)`: the basins' centre of gravity (over the brain's voxels, `mask`), then
/// the radius: the largest of the extents from it, each truncated: along x both ways, along z
/// the far way (FreeSurfer's second z extent subtracts the same end again, never the larger),
/// along y the near way. Under 30 voxels the program ends (` Watershed Error !`, or with
/// `... Try with the T1-weighted volume` when the white matter's values are not a T1 volume's).
fn brain_params(r: &mut Run, v: &mut MriVariables, mask: &[u8]) -> Result<(), Fatal> {
    let (w, h) = (v.width as usize, v.height as usize);
    let (mut sx, mut sy, mut sz, mut n) = (0u64, 0u64, 0u64, 0u64);
    let (mut xmin, mut xmax) = (v.width, 0i32);
    let (mut ymin, mut zmin, mut zmax) = (v.height, v.depth, 0i32);
    for (o, row) in mask.chunks_exact(w.max(1)).enumerate() {
        let (j, k) = (o % h, o / h);
        let mut c = 0u64;
        for (i, &m) in row.iter().enumerate() {
            if m != 0 {
                sx += i as u64;
                c += 1;
                xmin = xmin.min(i as i32);
                xmax = xmax.max(i as i32);
            }
        }
        if c != 0 {
            sy += c * j as u64;
            sz += c * k as u64;
            n += c;
            ymin = ymin.min(j as i32);
            zmin = zmin.min(k as i32);
            zmax = zmax.max(k as i32);
        }
    }
    if n == 0 {
        return Err(error(r.out, "\n Problem of COG calculation"));
    }
    // sums of whole numbers below 2^53: exact in double, as FreeSurfer's running sums
    v.x_cog = sx as f64 / n as f64;
    v.y_cog = sy as f64 / n as f64;
    v.z_cog = sz as f64 / n as f64;
    let max = |a: f64, b: f64| if a >= b { a } else { b };
    let x = cvt(max(f64::from(xmax) - v.x_cog, v.x_cog - f64::from(xmin)));
    let z = cvt(max(f64::from(zmax) - v.z_cog, v.z_cog - f64::from(zmax)));
    let y = cvt(v.y_cog - f64::from(ymin));
    v.rad_brain = f64::from(x.max(z.max(y)));
    if v.rad_brain < 30.0 {
        if v.wm_intensity == 110 && v.wm_variance == 5 && v.wm_max == 110 {
            return Err(error(r.out, "\n Watershed Error !\n"));
        }
        let _ = write!(
            r.out,
            "\n      second estimation of the COG coord: x={},y={}, z={}, r={}",
            cvt(v.x_cog),
            cvt(v.y_cog),
            cvt(v.z_cog),
            cvt(v.rad_brain)
        );
        return Err(error(
            r.out,
            "\n Watershed Error... Try with the T1-weighted volume\n",
        ));
    }
    let _ = write!(
        r.out,
        "\n      second estimation of the COG coord: x={},y={}, z={}, r={}",
        cvt(v.x_cog),
        cvt(v.y_cog),
        cvt(v.z_cog),
        cvt(v.rad_brain)
    );
    Ok(())
}

/// `init_surf_to_image(rx, ry, rz, MRI_var)`: the unit sphere scaled (`y` by `rz`, `z` by `ry`)
/// and centred on the brain's centre of gravity, its normals computed.
#[allow(clippy::too_many_arguments)]
pub fn init_surf_to_image(
    g: &mut Globals,
    sg: &SurfGlobals,
    r: &mut Run,
    v: &mut MriVariables,
    use_sras: bool,
    rx: f32,
    ry: f32,
    rz: f32,
) -> Result<(), Fatal> {
    let c = [v.x_cog, v.y_cog, v.z_cog];
    let p = to_world(g, r, v.src(), use_sras, c)?;
    let mris = v.mris_mut();
    coords::scale_then_translate(
        g,
        mris,
        f64::from(rx),
        f64::from(rz),
        f64::from(ry),
        p[0],
        p[1],
        p[2],
    );
    mp_slow::compute_normals(g, sg, io!(r), mris);
    Ok(())
}

/// The points `MRISpeelBrain`, `write_image` and `generateFinalMRI` sample on a triangle, `f` at
/// each: `numv + 1` lines between two sides, `numu + 1` points along each (twice the longest and
/// the first side's lengths, rounded up).
#[inline(always)]
pub fn for_face_points<F: FnMut(f32, f32, f32)>(p: [[f32; 3]; 3], mut f: F) {
    let [a, b, c] = p;
    let len = |p: &[f32; 3], q: &[f32; 3]| {
        ((p[0] - q[0]) * (p[0] - q[0])
            + (p[1] - q[1]) * (p[1] - q[1])
            + (p[2] - q[2]) * (p[2] - q[2]))
            .sqrt()
    };
    let (d0, d1, d2) = (len(&b, &a), len(&c, &b), len(&a, &c));
    let dmax = if d0 >= d1 && d0 >= d2 {
        d0
    } else if d1 >= d0 && d1 >= d2 {
        d1
    } else {
        d2
    };
    let numu = cvt(f64::from((2.0 * d0).ceil()));
    let numv = cvt(f64::from((2.0 * dmax).ceil()));
    let (nu, nv) = (numu as f32, numv as f32);
    for v in 0..=numv {
        let v = v as f32;
        let q0: [f32; 3] = std::array::from_fn(|i| a[i] + (c[i] - a[i]) * v / nv);
        let q1: [f32; 3] = std::array::from_fn(|i| b[i] + (c[i] - b[i]) * v / nv);
        for u in 0..=numu {
            let u = u as f32;
            f(
                q0[0] + (q1[0] - q0[0]) * u / nu,
                q0[1] + (q1[1] - q0[1]) * u / nu,
                q0[2] + (q1[2] - q0[2]) * u / nu,
            );
        }
    }
}

/// `write_image(MRI_var)`: the surface drawn in the output volume: 255 on its faces, 80 at its
/// vertices.
pub fn write_image(v: &mut MriVariables, map: &ToVox) {
    let mris = v.mris.as_ref().expect("the surface");
    let dst = v.mri_dst.as_mut().expect("the output volume");
    let data = dst.chunk.as_mut().expect("voxels");
    let pos = pos_of(mris);
    for f in 0..mris.nfaces.max(0) as usize {
        let t = mris.face(f).v;
        for_face_points(
            [pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]],
            |x, y, z| {
                if let Some(p) = map.voxel(x, y, z) {
                    data[map.off(p)] = 255;
                }
            },
        );
    }
    for p in &pos {
        if let Some(p) = map.voxel(p[0], p[1], p[2]) {
            data[map.off(p)] = 80;
        }
    }
}

/// The voxels of `buf` (0: free) joined to voxel (1, 1, 1) by faces through free voxels, set to
/// 64; that voxel is set whatever it holds. FreeSurfer's sweeps reach the same voxels.
fn fill_outside(buf: &mut [u8], w: usize, h: usize, d: usize) {
    if w < 2 || h < 2 || d < 2 {
        return;
    }
    let seed = 1 + w * (1 + h);
    buf[seed] = 64;
    // each entry a free voxel to grow a run from
    let mut stack: Vec<usize> = Vec::new();
    let around = |buf: &[u8], stack: &mut Vec<usize>, lo: usize, hi: usize, y: usize, z: usize| {
        // the runs of free voxels beside the row's voxels lo..=hi, one entry for each
        let mut row = |y: usize, z: usize| {
            let base = w * (y + h * z);
            let mut open = false;
            for x in lo..=hi {
                let free = buf[base + x] == 0;
                if free && !open {
                    stack.push(base + x);
                }
                open = free;
            }
        };
        if y > 0 {
            row(y - 1, z);
        }
        if y + 1 < h {
            row(y + 1, z);
        }
        if z > 0 {
            row(y, z - 1);
        }
        if z + 1 < d {
            row(y, z + 1);
        }
    };
    // the seed's own neighbours
    for x in [0, 2] {
        if x < w && buf[x + w * (1 + h)] == 0 {
            stack.push(x + w * (1 + h));
        }
    }
    around(buf, &mut stack, 1, 1, 1, 1);
    while let Some(o) = stack.pop() {
        if buf[o] != 0 {
            continue;
        }
        let (z, rest) = (o / (w * h), o % (w * h));
        let (y, x) = (rest / w, rest % w);
        let base = o - x;
        let (mut lo, mut hi) = (x, x);
        while lo > 0 && buf[base + lo - 1] == 0 {
            lo -= 1;
        }
        while hi + 1 < w && buf[base + hi + 1] == 0 {
            hi += 1;
        }
        buf[base + lo..=base + hi].fill(64);
        around(buf, &mut stack, lo, hi, y, z);
    }
}

/// `MRISpeelBrain(h, mri_dst, mris, val)`: the surface moved out by `h` mm along its normals and
/// drawn; what is joined to the volume's corner without crossing it, and the volume's six faces,
/// is outside. With `val` 0 the outside becomes 0 (the count: the voxels kept); else the rest
/// becomes `val` (the count: the voxels outside). The surface comes back to its place, its
/// normals computed again.
#[allow(clippy::too_many_arguments)]
pub fn peel_brain(
    g: &mut Globals,
    sg: &SurfGlobals,
    r: &mut Run,
    map: &ToVox,
    h: f32,
    dst: &mut Mri,
    mris: &mut Mris,
    val: u8,
) -> Result<u64, Fatal> {
    let (w, ht, d) = (
        dst.vg.width.max(0) as usize,
        dst.vg.height.max(0) as usize,
        dst.vg.depth.max(0) as usize,
    );
    let mut buf = vec![0u8; w * ht * d];
    let saved = coords::export_xyz(g, io!(r), mris)?;
    coords::blend_xyz_and_nxyz(mris, h);
    let pos = pos_of(mris);
    for f in 0..mris.nfaces.max(0) as usize {
        let t = mris.face(f).v;
        for_face_points(
            [pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]],
            |x, y, z| {
                if let Some([i, j, k]) = map.voxel(x, y, z) {
                    buf[i as usize + w * (j as usize + ht * k as usize)] = 255;
                }
            },
        );
    }
    fill_outside(&mut buf, w, ht, d);
    let row = dst.vox_per_row.max(0) as usize;
    let data = dst.chunk.as_mut().expect("voxels");
    let mut count = 0u64;
    for k in 0..d {
        for j in 0..ht {
            let edge = k == 0 || k == d - 1 || j == 0 || j == ht - 1;
            let b = &mut buf[w * (j + ht * k)..][..w];
            if edge {
                b.fill(64);
            } else {
                b[0] = 64;
                b[w - 1] = 64;
            }
            let o = (k * ht + j) * row;
            let line = &mut data[o..o + w];
            if val == 0 {
                for (v, &m) in line.iter_mut().zip(b.iter()) {
                    if m == 64 {
                        *v = 0;
                    } else {
                        count += 1;
                    }
                }
            } else {
                for (v, &m) in line.iter_mut().zip(b.iter()) {
                    if m == 64 {
                        count += 1;
                    } else {
                        *v = val;
                    }
                }
            }
        }
    }
    coords::import_xyz(g, io!(r), mris, &saved.0, &saved.1, &saved.2)?;
    mp_slow::compute_normals(g, sg, io!(r), mris);
    let _ = write!(r.out, "\n      mri_strip_skull: done peeling brain");
    Ok(count)
}

/// `shrinkstep(MRI_var)`: the surface's centre and its smallest half extents (the bounds begin at
/// the volume's dimensions and 0) make the finer sphere `ic5.tri`; the centre becomes the
/// brain's.
fn shrinkstep(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    v: &mut MriVariables,
    map: &ToVox,
) -> Result<(), Fatal> {
    let (mut lo, mut hi) = (
        [v.width as f32, v.height as f32, v.depth as f32],
        [0.0f32; 3],
    );
    let mut c = [0.0f64; 3];
    let mris = v.mris.take().expect("the surface");
    let n = nverts(&mris);
    for k in 0..n {
        let p = mris.vertex(k);
        for (i, x) in [p.x, p.y, p.z].into_iter().enumerate() {
            c[i] += f64::from(x);
            if x < lo[i] {
                lo[i] = x;
            }
            if x > hi[i] {
                hi[i] = x;
            }
        }
    }
    drop(mris);
    for x in &mut c {
        *x /= n as f64;
    }
    let half: [f64; 3] = std::array::from_fn(|i| {
        let (a, b) = (f64::from(hi[i]) - c[i], c[i] - f64::from(lo[i]));
        if a < b { a } else { b }
    });
    [v.xs_cog, v.ys_cog, v.zs_cog] = c;
    let mut fine = read_geometry(g, sg, r, 1, None)?;
    coords::scale_then_translate(g, &mut fine, half[0], half[1], half[2], c[0], c[1], c[2]);
    v.mris = Some(fine);
    let t = map.at(c[0] as f32, c[1] as f32, c[2] as f32);
    [v.x_cog, v.y_cog, v.z_cog] = t;
    Ok(())
}

/// `writeSurface(fname, var, parms)`: the surface with the volume's geometry, in scanner
/// coordinates unless `-useSRAS` (`useRealRAS`), written by `MRISwrite`.
pub fn write_surface(
    g: &mut Globals,
    r: &mut Run,
    v: &mut MriVariables,
    parms: &StripParms,
    fname: &str,
) -> Result<(), Fatal> {
    let vg = v.src().vg.clone();
    let mris = v.mris_mut();
    mris.useRealRAS = i32::from(parms.use_sras == 0);
    get_vol_geom(&vg, &mut mris.vg);
    let dir = r.dir;
    readwrite::write(g, io!(r), dir, mris, fname)?;
    Ok(())
}

/// `Template_Deformation(parms, MRI_var)` (`orig`: `mri_orig`, the input).
pub fn template_deformation(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    parms: &mut StripParms,
    v: &mut MriVariables,
    orig: &Mri,
) -> Result<(), Fatal> {
    let _ = write!(
        r.out,
        "\n****************TEMPLATE DEFORMATION****************\n"
    );
    let _ = r.out.flush();
    let sras = parms.use_sras != 0;
    v.mris = Some(read_geometry(g, sg, r, 0, None)?);
    // the basins' voxels alone are used from here on (FreeSurfer frees the basins after the first
    // fit)
    let mask: Vec<u8> = v.basin.iter().map(|c| u8::from(c.typ != 0)).collect();
    v.basin = Vec::new();
    v.basins = Vec::new();
    brain_params(r, v, &mask)?;
    if parms.cx != -1 {
        v.x_cog = f64::from(parms.cx);
        v.y_cog = f64::from(parms.cy);
        v.z_cog = f64::from(parms.cz);
        let _ = write!(
            r.out,
            "\n      modification of the brain COG: x={} y={} z={}",
            parms.cx, parms.cy, parms.cz
        );
    }
    if parms.rb != -1 {
        v.rad_brain = f64::from(parms.rb);
        let _ = write!(
            r.out,
            "\n      modification of the brain radius to {}",
            parms.rb
        );
    }
    let rad = (0.8 * v.rad_brain) as f32;
    init_surf_to_image(g, sg, r, v, sras, rad, rad, rad)?;
    let map = ToVox::new(g, r, v.src(), sras)?;
    {
        let mut mris = v.mris.take().expect("the surface");
        fit_shape(g, sg, r, &mut mris, 5, 150, |_, p, _, n| {
            Ok(calc_force1(&map, &mask, p, n))
        })?;
        v.mris = Some(mris);
    }
    drop(mask);
    stage(g, r, "fit1", parms, v);
    if parms.surf_dbg != 0 {
        write_image(v, &map);
    }
    if parms.template_deformation != 2 {
        let direction = init_direction();
        local_params(g, r, parms, v, &map, &direction)?;
        stage(g, r, "local", parms, v);
        peel_src(g, sg, r, v, &map)?;
        shrinkstep(g, sg, r, v, &map)?;
        stage(g, r, "shrink", parms, v);
        let _ = write!(
            r.out,
            "\n      highly tesselated surface with {} vertices",
            nverts(v.mris())
        );
        if parms.template_deformation == 3 {
            highly_tesselated_smoothed_surface(g, sg, r, v, &map)?;
        } else {
            let _ = write!(r.out, "\n      matching...");
            if parms.tregion == 1 {
                compute_closer_label(g, r, parms, v, &map, &direction)?;
            }
            let mut mris = v.mris.take().expect("the surface");
            let labels: Vec<i32> = (0..nverts(&mris))
                .map(|k| mris.vertex(k).annotation)
                .collect();
            let regions = parms.tregion == 1;
            let force = Force2::new(g, v, &map, &direction);
            fit_shape(g, sg, r, &mut mris, 1, 100, |k, p, t, n| {
                force.force(if regions { labels[k] } else { 0 }, p, t, n)
            })?;
            v.mris = Some(mris);
        }
        let _ = write!(
            r.out,
            "\n\n*********************VALIDATION*********************\n"
        );
        v.atlas = parms.atlas;
        stage(g, r, "fit2", parms, v);
        v.validation = validation_surface_shape(g, sg, r, v)?;
        stage(g, r, "valid", parms, v);
        let _ = write!(
            r.out,
            "\nScaling of atlas fields onto current surface fields"
        );
        scale_both(g, sg, r, v)?;
        if v.validation == 0 && v.atlas != 0 {
            let _ = write!(r.out, "\nCorrecting the shape of the surface...");
            correct_surface(g, sg, r, v)?;
            let _ = write!(
                r.out,
                "\nScaling of atlas fields onto current surface fields"
            );
            scale_both(g, sg, r, v)?;
        }
        let _ = write!(
            r.out,
            "\n\n********FINAL ITERATIVE TEMPLATE DEFORMATION********"
        );
        stage(g, r, "scaled", parms, v);
        let _ = write!(r.out, "\nCompute Local values csf/gray");
        let _ = r.out.flush();
        compute_local_values(g, sg, r, v, &map, orig)?;
        stage(g, r, "localval", parms, v);
        let _ = write!(r.out, "\nFine Segmentation...");
        let _ = r.out.flush();
        fine_segmentation(g, sg, r, v, &map, &direction, orig)?;
        stage(g, r, "fine", parms, v);
        v.dark_iter = parms.dark_iter;
        go_to_closest_darkest_point(g, sg, r, v, &map, orig)?;
        stage(g, r, "dark", parms, v);
        if parms.surf_dbg != 0 {
            write_image(v, &map);
        }
    }
    let _ = r.out.flush();
    Ok(())
}

/// The surface's positions kept as the original ones, then the template's curvature and distance
/// fields scaled to it.
fn scale_both(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    v: &mut MriVariables,
) -> Result<(), Fatal> {
    positions::save_vertex_positions(g, io!(r), v.mris_mut(), ORIGINAL_VERTICES)?;
    scale_fields(g, sg, r, v, Field::Curvature)?;
    scale_fields(g, sg, r, v, Field::Distance)
}

/// `MRISpeelBrain(0, mri_src, mris, 0)`: the source outside the surface set to 0.
pub fn peel_src(
    g: &mut Globals,
    sg: &SurfGlobals,
    r: &mut Run,
    v: &mut MriVariables,
    map: &ToVox,
) -> Result<u64, Fatal> {
    let mut src = v.mri_src.take().expect("the source volume");
    let mut mris = v.mris.take().expect("the surface");
    let n = peel_brain(g, sg, r, map, 0.0, &mut src, &mut mris, 0);
    v.mri_src = Some(src);
    v.mris = Some(mris);
    n
}

/// `(int)(t + 0.5)` for the tests.
#[doc(hidden)]
pub fn voxel_of(t: f64) -> i32 {
    vi(t)
}
