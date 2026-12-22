// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A volume sampled at a surface's vertices (relay 4 of track F, for `mri_vol2surf`): `vol2surf_linear`
//! (`utils/resample.cpp` 611-662, 685-850, with `ProjNormDist` and `ProjNormFracThick`),
//! `MRIvol2surfVSM` (`utils/mri2.cpp` 3292-3511), `MRISsampleProfile` and `MRISnorm2Pointset`
//! (`utils/mrisurf_mri.cpp` 7669-7741, 7791-7826), `ClosestVertex` (`include/mrisurf.h` 2614-2671,
//! `utils/mrisurf_metricProperties.cpp` 4566-4700).
//!
//! The two samplers are one here: where each vertex falls in the volume ([`linear_places`],
//! [`vsm_places`]), then the values there ([`sample`]), taken into the sum or the largest over the
//! steps along the normal as they are read, on the run's threads: FreeSurfer makes a volume of the
//! values of every step, on one thread. The same values for any number of threads.

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1978, FS_1979};
use larmorx_freesurfer_core::affine::{AffineMatrix, AffineVector, affine_mv, float_to_int};
use larmorx_freesurfer_core::affine::{get_affine_vector, set_affine_matrix, set_affine_vector};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply, matrix_multiply_d};
use larmorx_freesurfer_core::matrix::{mul_rows4, rows4x4};
use larmorx_freesurfer_core::matrix_ops::{matrix_inverse, matrix_print};
use larmorx_freesurfer_core::sse::{add, add64, mul, mul64};
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::lta::{
    LINEAR_RAS_TO_RAS, LINEAR_VOX_TO_VOX, Lta, REGISTER_DAT, lta_copy,
};
use larmorx_freesurfer_mri::mri::{
    MRI_FLOAT, Mri, SAMPLE_CUBIC_BSPLINE, SAMPLE_NEAREST, SAMPLE_SINC, SAMPLE_TRILINEAR,
    mri_alloc_sequence,
};
use larmorx_freesurfer_mri::tkreg::{vg_ras2tkreg, xfm_crs2xyz_tkreg};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::bspline::{mri_sample_bspline, mri_to_bspline};
use larmorx_freesurfer_volume::deriv::sample_volume_derivative_scale;
use larmorx_freesurfer_volume::ltaops::{InvertInto, lta_change_type, lta_invert, lta_print};
use larmorx_freesurfer_volume::points::{Frames, Trilinear};
use larmorx_freesurfer_volume::sample::{
    sample_volume_type, sinc_sample_volume, sinc_sample_volume_frame,
};
use larmorx_freesurfer_volume::seq::sample_seq_volume;
use larmorx_freesurfer_volume::vgeom::vg_is_equal;

use crate::coords::Io;
use crate::mris::Mris;
use crate::par;
use crate::props::find_closest_vertex;
use crate::sras::{mris_make_ras2voxel_map, mris_use_ras2voxel_map};
use crate::views::CURRENT_VERTICES;

/// `FLT2INT_ROUND`, `FLT2INT_FLOOR`, `FLT2INT_TKREG`.
pub const ROUND: i32 = 0;
pub const FLOOR: i32 = 1;
pub const TKREG: i32 = 2;

/// How far along its normal a vertex is moved before it is looked up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Along {
    /// Millimetres.
    Distance(f32),
    /// A part of the vertex's `curv` (the thickness).
    Thickness(f32),
}

impl Along {
    /// The vertex moved: `ProjNormDist` (`x + dist nx`), `ProjNormFracThick` (`r = frac curv`), in
    /// `float`; the vertex itself for 0.
    fn of(self, surf: &Mris, vtx: usize) -> [f32; 3] {
        let v = surf.vertex(vtx);
        let r = match self {
            Along::Distance(0.0) | Along::Thickness(0.0) => return [v.x, v.y, v.z],
            Along::Distance(d) => d,
            Along::Thickness(f) => mul(f, v.curv),
        };
        [
            add(v.x, mul(r, v.nx)),
            add(v.y, mul(r, v.ny)),
            add(v.z, mul(r, v.nz)),
        ]
    }
}

/// Where a vertex falls: the point in voxels and the voxel it is in; `None` outside the volume.
pub type Place = Option<([f32; 3], [i32; 3])>;

fn inside(src: &Mri, v: [i32; 3]) -> bool {
    let [c, r, s] = v;
    r >= 0 && r < src.vg.height && c >= 0 && c < src.vg.width && s >= 0 && s < src.vg.depth
}

/// The matrices of `MRIxfmCRS2XYZtkreg(src)`, inverted: tkregister coordinates to voxels.
fn ras2vox(g: &mut Globals, io: &mut Io, src: &Mri) -> Result<Option<Matrix>, Fatal> {
    let vox2ras = xfm_crs2xyz_tkreg(g, io.out, io.err, &src.vg)?;
    Ok(matrix_inverse(g, io.out, io.err, Some(&vox2ras), None)?.into_new())
}

/// `ComputeQFWD(Q, NULL, NULL, D, NULL)`: `Q` the volume's tkregister coordinates to voxels.
pub fn compute_qfwd(
    g: &mut Globals,
    io: &mut Io,
    src: &Mri,
    reg: &Matrix,
) -> Result<Option<Matrix>, Fatal> {
    let Some(q) = ras2vox(g, io, src)? else {
        return Ok(None);
    };
    let one = larmorx_freesurfer_core::matrix_ops::matrix_identity(g, io.out, io.err, 4, None)?;
    let Some(one) = one.into_new() else {
        return Ok(None);
    };
    let Some(iq) = matrix_multiply(g, io.out, io.err, Some(&one), Some(&q), None)?.into_new()
    else {
        return Ok(None);
    };
    Ok(matrix_multiply(g, io.out, io.err, Some(&iq), Some(reg), None)?.into_new())
}

/// A matrix on standard output (`MatrixPrint(stdout, m)`, which writes the output out).
pub fn print_matrix(g: &mut Globals, io: &mut Io, m: &Matrix) {
    let mut text: Vec<u8> = Vec::new();
    matrix_print(g, Some(&mut text), &mut std::io::sink(), io.err, Some(m), 5);
    let _ = io.out.write_all(&text);
    let _ = io.out.flush();
}

/// `vol2surf_linear`'s places: each vertex moved, through the registration to voxels, the voxel by
/// `float2int`. With `Gdiag_no` at or above 0 the matrix is printed. `None` after
/// `vol2surf_linear(): unrecoginized float2int code <n>`.
pub fn linear_places(
    g: &mut Globals,
    io: &mut Io,
    src: &Mri,
    reg: &Matrix,
    surf: &Mris,
    along: Along,
    float2int: i32,
) -> Result<Option<Vec<Place>>, Fatal> {
    let Some(m) = compute_qfwd(g, io, src, reg)? else {
        return Ok(None);
    };
    if g.gdiag_no >= 0 {
        let _ = writeln!(io.out, "QFWDsrc: vol2surf: ------------------------------");
        print_matrix(g, io, &m);
        let _ = writeln!(io.out, "--------------------------------------------------");
    }
    if !(ROUND..=TKREG).contains(&float2int) {
        let _ = writeln!(
            io.err,
            "vol2surf_linear(): unrecoginized float2int code {float2int}"
        );
        return Ok(None);
    }
    let Some(rows) = rows4x4(&m) else {
        return Ok(None);
    };
    let int = |g: &mut Globals, v: f64| float_to_int(g, v, "vol2surf_linear");
    let mut places = Vec::with_capacity(surf.nvertices as usize);
    for vtx in 0..surf.nvertices as usize {
        let t = along.of(surf, vtx);
        let [c, r, s, _] = mul_rows4(&rows, [t[0], t[1], t[2], 1.0]);
        let (dc, dr, ds) = (f64::from(c), f64::from(r), f64::from(s));
        let vox = match float2int {
            ROUND => [nint(g, dc), nint(g, dr), nint(g, ds)],
            FLOOR => [int(g, dc.floor()), int(g, dr.floor()), int(g, ds.floor())],
            _ => [int(g, dc.floor()), int(g, dr.ceil()), int(g, ds.floor())],
        };
        let within = inside(src, vox);
        if within && g.gdiag_no == vtx as i32 {
            say_place(io.out, vtx, t, [c, r, s], vox);
        }
        places.push(within.then_some(([c, r, s], vox)));
    }
    Ok(Some(places))
}

/// The diagnostic vertex's lines.
fn say_place(out: &mut dyn Write, vtx: usize, t: [f32; 3], p: [f32; 3], v: [i32; 3]) {
    let three = |p: [f32; 3]| p.map(|x| cfmt::g(f64::from(x), 6)).join(" ");
    let _ = write!(
        out,
        "diag -----------------------------\nvtx = {vtx}  {}\nfCRS  {}\nCRS  {} {} {}\n",
        three(t),
        three(p),
        v[0],
        v[1],
        v[2]
    );
}

/// A voxel-shift map: the map (of the volume's size), the registration between its space and the
/// volume's, the axis the shift goes along with its sign (1 column, 2 row, 3 slice).
pub struct Shift<'a> {
    pub map: &'a Mri,
    pub lta: Option<&'a Lta>,
    pub pedir: i32,
}

/// `MRIvol2surfVSM`'s places: as [`linear_places`] with rounding, each place then moved by the shift
/// map's value there (trilinear; a vertex whose four voxels around it in its slice are not all
/// something other than 0 is left out, so is one whose shift is 0) and through the map's
/// registration. Its messages and their end of the program: `ERROR: MRIvol2surfVSM: vsm dimension
/// mismatch <n>`, `ERROR: MRIvol2surfVSM: pedir=<n>, must be +/-1, +/-2, +/-3` (status 1).
pub fn vsm_places(
    g: &mut Globals,
    io: &mut Io,
    src: &Mri,
    reg: Option<&Matrix>,
    surf: &Mris,
    along: Along,
    vsm: Option<&Shift>,
) -> Result<Option<Vec<Place>>, Fatal> {
    let mut v2v = None;
    if let Some(s) = vsm {
        let bad = larmorx_freesurfer_volume::combine::mri_dim_mismatch(s.map, src, false);
        if bad != 0 {
            let _ = writeln!(
                io.out,
                "ERROR: MRIvol2surfVSM: vsm dimension mismatch {bad}"
            );
            return Err(Fatal::Exit(1));
        }
        if !(1..=3).contains(&s.pedir.wrapping_abs()) {
            let _ = writeln!(
                io.out,
                "ERROR: MRIvol2surfVSM: pedir={}, must be +/-1, +/-2, +/-3",
                s.pedir
            );
            return Err(Fatal::Exit(1));
        }
        if let Some(l) = s.lta {
            let Some(mut copy) = lta_copy(g, io.out, io.err, l, None)?.into_new() else {
                return Ok(None);
            };
            lta_change_type(g, io.out, io.err, io.env, &mut copy, LINEAR_VOX_TO_VOX)?;
            v2v = copy.xforms.into_iter().next().and_then(|x| x.m_l);
        }
    }
    let Some(mut m) = ras2vox(g, io, src)? else {
        return Ok(None);
    };
    if let Some(reg) = reg {
        match matrix_multiply(g, io.out, io.err, Some(&m), Some(reg), None)?.into_new() {
            Some(x) => m = x,
            None => return Ok(None),
        }
    }
    let mut affine = AffineMatrix::default();
    set_affine_matrix(io.err, &mut affine, &m)?;
    let mut places = Vec::with_capacity(surf.nvertices as usize);
    for vtx in 0..surf.nvertices as usize {
        if surf.vertex(vtx).ripflag != 0 {
            places.push(None);
            continue;
        }
        let t = along.of(surf, vtx);
        let mut v = AffineVector::default();
        set_affine_vector(&mut v, t[0], t[1], t[2]);
        let (c, r, s) = get_affine_vector(&affine_mv(&affine, &v));
        let p = [c, r, s];
        let vox = p.map(|x| nint(g, f64::from(x)));
        if !inside(src, vox) {
            places.push(None);
            continue;
        }
        places.push(match vsm {
            None => Some((p, vox)),
            Some(s) => shifted(g, io, src, s, v2v.as_ref(), p, vox[2])?,
        });
    }
    Ok(Some(places))
}

/// A place moved by the shift map.
fn shifted(
    g: &mut Globals,
    io: &mut Io,
    src: &Mri,
    s: &Shift,
    v2v: Option<&Matrix>,
    mut p: [f32; 3],
    islc: i32,
) -> Result<Place, Fatal> {
    let int = |g: &mut Globals, v: f32| float_to_int(g, f64::from(v.floor()), "MRIvol2surfVSM");
    let (c, r) = (int(g, p[0]), int(g, p[1]));
    if c < 0 || c + 1 >= s.map.vg.width || r < 0 || r + 1 >= s.map.vg.height {
        return Ok(None);
    }
    for (c, r) in [(c, r), (c + 1, r), (c, r + 1), (c + 1, r + 1)] {
        let v = mri_get_vox_val(g, io.err, s.map, c, r, islc, 0, 0)?;
        if v.abs() < f32::MIN_POSITIVE {
            return Ok(None);
        }
    }
    let mut one = [0f32];
    let at = p.map(f64::from);
    sample_seq_volume(g, io.err, s.map, at[0], at[1], at[2], &mut one, 0, 0)?;
    if one[0] == 0.0 {
        return Ok(None);
    }
    let sign = if s.pedir < 0 { -1.0f32 } else { 1.0 };
    let k = s.pedir.wrapping_abs() as usize - 1;
    p[k] = add(p[k], mul(one[0], sign));
    if let Some(m) = v2v {
        let mut x = Matrix::real(4, 1);
        for (i, v) in p.iter().enumerate() {
            x.set_relt(i as i32 + 1, 1, *v);
        }
        x.set_relt(4, 1, 1.0);
        let Some(y) = matrix_multiply_d(g, io.out, io.err, Some(m), Some(&x), None)?.into_new()
        else {
            return Ok(None);
        };
        p = [y.relt(1, 1), y.relt(2, 1), y.relt(3, 1)];
    }
    let vox = p.map(|x| nint(g, f64::from(x)));
    Ok(inside(src, vox).then_some((p, vox)))
}

/// What becomes of a sampled value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Into {
    /// The first step's values (`MRIcopy`).
    First,
    /// Added to the steps' before it (`MRIadd`).
    Sum,
    /// The larger of the two (`MRImax`).
    Largest,
}

impl Into {
    #[inline]
    fn put(self, to: &mut f32, v: f32) {
        *to = match self {
            Into::First => v,
            Into::Sum => add(*to, v),
            Into::Largest => {
                if *to < v {
                    v
                } else {
                    *to
                }
            }
        };
    }
}

/// Which of the two samplers' ways an interpolation it does not know goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sampler {
    /// `vol2surf_linear`: the value stays 0 (FS-1979).
    Linear,
    /// `MRIvol2surfVSM`: `ERROR: MRIvol2surfVSM: interpolation method <n> unknown`, status 1.
    Vsm,
}

/// The values of every frame of `src` at the places, `interp` (`SAMPLE_NEAREST`, `SAMPLE_TRILINEAR`,
/// `SAMPLE_SINC`, `SAMPLE_CUBIC_BSPLINE`), into `to` (a place's frames `places.len()` apart; a vertex
/// outside gives 0).
///
/// FS-1978: with `SAMPLE_SINC` FreeSurfer gives every frame the first one's value; FS-1979:
/// `vol2surf_linear` gives 0 for a cubic B-spline.
#[allow(clippy::too_many_arguments)]
pub fn sample(
    g: &mut Globals,
    io: &mut Io,
    src: &Mri,
    places: &[Place],
    interp: i32,
    sampler: Sampler,
    how: Into,
    to: &mut [f32],
) -> Result<(), Fatal> {
    let n = places.len();
    let frames = src.nframes.max(0) as usize;
    if interp == SAMPLE_NEAREST || interp == SAMPLE_TRILINEAR {
        if let Some(fr) = Frames::of(src) {
            sample_plain(
                g.threads,
                src,
                &fr,
                places,
                interp == SAMPLE_TRILINEAR,
                how,
                to,
            );
            say_values(g, io.out, places, interp, src.nframes, &fr, src);
            return Ok(());
        }
    }
    let multi = interp == SAMPLE_SINC && frames > 1;
    if multi {
        let how = if g.notices.reproduce() {
            "every frame gets the first one's values, as in FreeSurfer"
        } else {
            "each frame sampled (FreeSurfer gives every frame the first one's values)"
        };
        g.notices.add(
            &FS_1978,
            format!("sinc interpolation of {frames} frames: {how}"),
        );
    }
    let zeros = sampler == Sampler::Linear && interp == SAMPLE_CUBIC_BSPLINE;
    if zeros {
        let how = if g.notices.reproduce() {
            "every value 0, as in FreeSurfer"
        } else {
            "cubic B-splines, as with --use-new (FreeSurfer gives 0 everywhere)"
        };
        g.notices
            .add(&FS_1979, format!("cubic interpolation: {how}"));
    }
    let bspline = if interp == SAMPLE_CUBIC_BSPLINE && !(zeros && g.notices.reproduce()) {
        Some(mri_to_bspline(g, io.out, io.err, src, None, 3)?)
    } else {
        None
    };
    let every = !multi || !g.notices.reproduce();
    let mut vals = vec![0f32; frames];
    let mut rval = 0f64;
    for (vtx, place) in places.iter().enumerate() {
        vals.fill(0.0);
        if let Some((p, vox)) = place {
            let [x, y, z] = p.map(f64::from);
            for (f, v) in vals.iter_mut().enumerate() {
                let f = f as i32;
                match interp {
                    SAMPLE_TRILINEAR => {}
                    SAMPLE_NEAREST => {
                        *v = mri_get_vox_val(g, io.err, src, vox[0], vox[1], vox[2], f, 0)?;
                    }
                    SAMPLE_CUBIC_BSPLINE => {
                        if let Some(b) = &bspline {
                            mri_sample_bspline(g, io.out, io.err, b, x, y, z, f, &mut rval)?;
                            *v = rval as f32;
                        }
                    }
                    SAMPLE_SINC if every => {
                        sinc_sample_volume_frame(g, io.err, src, x, y, z, f, 5, &mut rval)?;
                        *v = rval as f32;
                    }
                    SAMPLE_SINC => {
                        sinc_sample_volume(g, io.err, src, x, y, z, 5, &mut rval)?;
                        *v = rval as f32;
                    }
                    _ if sampler == Sampler::Linear => {}
                    n => {
                        let _ = writeln!(
                            io.out,
                            "ERROR: MRIvol2surfVSM: interpolation method {n} unknown"
                        );
                        return Err(Fatal::Exit(1));
                    }
                }
            }
            if interp == SAMPLE_TRILINEAR {
                sample_seq_volume(g, io.err, src, x, y, z, &mut vals, 0, src.nframes - 1)?;
            }
            if g.gdiag_no == vtx as i32 {
                say_vertex(io.out, interp, &vals);
            }
        }
        for (f, v) in vals.iter().enumerate() {
            how.put(&mut to[f * n + vtx], *v);
        }
    }
    Ok(())
}

/// The diagnostic vertex's values.
fn say_vertex(out: &mut dyn Write, interp: i32, vals: &[f32]) {
    let six = |v: f32| cfmt::f(f64::from(v), 6);
    if interp == SAMPLE_TRILINEAR {
        let _ = writeln!(out, "val = {}", six(vals.first().copied().unwrap_or(0.0)));
        return;
    }
    for (f, v) in vals.iter().enumerate() {
        let _ = writeln!(out, "val[{f}] = {}", six(*v));
    }
}

fn say_values(
    g: &Globals,
    out: &mut dyn Write,
    places: &[Place],
    interp: i32,
    frames: i32,
    fr: &Frames,
    src: &Mri,
) {
    let Some(Some(place)) = usize::try_from(g.gdiag_no).ok().and_then(|v| places.get(v)) else {
        return;
    };
    let of = Reader::of(src, interp == SAMPLE_TRILINEAR, place);
    let vals: Vec<f32> = (0..frames.max(0) as usize)
        .map(|f| of.value(fr, f))
        .collect();
    say_vertex(out, interp, &vals);
}

/// A place as it is read from every frame.
#[derive(Clone, Copy)]
enum Reader {
    Out,
    Voxel(usize),
    Eight(Trilinear),
}

impl Reader {
    fn of(src: &Mri, trilinear: bool, (p, v): &([f32; 3], [i32; 3])) -> Reader {
        if trilinear {
            let [x, y, z] = p.map(f64::from);
            return Trilinear::of(src, x, y, z).map_or(Reader::Out, Reader::Eight);
        }
        let (w, h) = (src.vg.width as usize, src.vg.height as usize);
        Reader::Voxel((v[2] as usize * h + v[1] as usize) * w + v[0] as usize)
    }

    #[inline]
    fn value(&self, fr: &Frames, f: usize) -> f32 {
        match self {
            Reader::Out => fr.outside,
            Reader::Voxel(at) => fr.voxel(f, *at),
            Reader::Eight(p) => fr.trilinear(f, p),
        }
    }
}

/// [`sample`] of a plain `float` volume by the nearest voxel or eight of them: one frame: the
/// vertices shared among the threads; several: the frames, each vertex's voxels found once.
fn sample_plain(
    threads: usize,
    src: &Mri,
    fr: &Frames,
    places: &[Place],
    trilinear: bool,
    how: Into,
    to: &mut [f32],
) {
    let n = places.len();
    if n == 0 {
        return;
    }
    let frames = to.len() / n;
    let reader = |p: &Place| p.as_ref().map(|p| Reader::of(src, trilinear, p));
    if frames == 1 {
        let parts = par::parts(threads, n);
        let cut = par::cut(to, &parts);
        par::run_parts(&parts, cut, |lo, hi, to| {
            for (to, p) in to.iter_mut().zip(&places[lo..hi]) {
                how.put(to, reader(p).map_or(0.0, |r| r.value(fr, 0)));
            }
        });
        return;
    }
    let readers: Vec<Option<Reader>> = places.iter().map(reader).collect();
    let t = threads.clamp(1, frames);
    let parts: Vec<(usize, usize)> = (0..t)
        .map(|k| (k * frames / t, (k + 1) * frames / t))
        .collect();
    let bytes: Vec<(usize, usize)> = parts.iter().map(|&(a, b)| (a * n, b * n)).collect();
    let cut = par::cut(to, &bytes);
    par::run_parts(&parts, cut, |lo, _, to| {
        for (k, to) in to.chunks_exact_mut(n).enumerate() {
            for (to, r) in to.iter_mut().zip(&readers) {
                how.put(to, r.as_ref().map_or(0.0, |r| r.value(fr, lo + k)));
            }
        }
    });
}

/// `MRISsampleProfile(mris, mri, dstart, dend, dstep, sigma, interptype, NULL, dmap)`: the volume at
/// every step from `dstart` to `dend` along each vertex's normal (`dmap`: times the vertex's value
/// there), a frame each; with `sigma` at or above 0 the volume's derivative along the normal instead,
/// over the columns' size. One line says so. Vertices with a value below 0 are left out.
#[allow(clippy::too_many_arguments)]
pub fn sample_profile(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
    mri: &Mri,
    (dstart, dend, dstep): (f64, f64, f64),
    sigma: f64,
    interp: i32,
    dmap: Option<&Mri>,
) -> Result<Mri, Fatal> {
    let mut map = mris_make_ras2voxel_map(g, io, mri, mris)?;
    let Some(rows) = map.sras2vox.as_ref().and_then(rows4x4) else {
        // (`MatrixMultiply`'s message and the end)
        mris_use_ras2voxel_map(g, io, &mut map, 0.0, 0.0, 0.0)?;
        return Err(Fatal::Exit(1));
    };
    let steps = steps(dstart, dend, dstep);
    let f6 = |x: f64| cfmt::g(x, 6);
    let _ = writeln!(
        io.out,
        "MRISsampleProfile(): {} {} {} {} {interp} {}",
        f6(dstart),
        f6(dend),
        f6(dstep),
        f6(sigma),
        steps.len()
    );
    let n = mris.nvertices as usize;
    let mut profile = mri_alloc_sequence(
        g,
        io.out,
        io.err,
        mris.nvertices,
        1,
        1,
        MRI_FLOAT,
        steps.len() as i32,
    )?;
    let one = Profile {
        mris,
        mri,
        map: rows,
        steps: &steps,
        sigma,
        interp,
        dmap,
    };
    // each thread with globals of its own; if one had something to say, all again on one thread
    // with the run's
    let parts = par::parts(g.threads, n);
    let mode = g.notices.mode();
    let quiet = g.gdiag_no < 0;
    let mut rows: Option<Vec<Vec<f32>>> = None;
    if parts.len() > 1 && quiet {
        let env = io.env;
        let done = par::run_parts(&parts, vec![(); parts.len()], |lo, hi, ()| {
            let mut g = Globals::new(mode);
            let (mut o, mut e) = (Vec::new(), Vec::new());
            let mut io = Io {
                out: &mut o,
                err: &mut e,
                env,
            };
            let r = one.vertices(&mut g, &mut io, lo, hi);
            let silent = g.notices.is_empty() && o.is_empty() && e.is_empty();
            r.ok().filter(|_| silent)
        });
        rows = done.into_iter().collect();
    }
    let rows = match rows {
        Some(r) => r,
        None => vec![one.vertices(g, io, 0, n)?],
    };
    let mut vno = 0;
    for part in &rows {
        for v in part.chunks_exact(steps.len().max(1)) {
            for (f, v) in v.iter().enumerate() {
                mri_set_vox_val(g, io.err, &mut profile, vno, 0, 0, f as i32, *v, 0)?;
            }
            vno += 1;
        }
    }
    Ok(profile)
}

/// The values of `for (d = start; d <= end; d += step)`.
pub fn steps(start: f64, end: f64, step: f64) -> Vec<f64> {
    let mut v = Vec::new();
    let mut d = start;
    while d <= end {
        v.push(d);
        d = add64(d, step);
    }
    v
}

struct Profile<'a> {
    mris: &'a Mris,
    mri: &'a Mri,
    /// The surface's coordinates to voxels.
    map: [[f32; 4]; 4],
    steps: &'a [f64],
    sigma: f64,
    interp: i32,
    dmap: Option<&'a Mri>,
}

impl Profile<'_> {
    /// The vertices `lo..hi`'s values, a vertex after the other.
    fn vertices(
        &self,
        g: &mut Globals,
        io: &mut Io,
        lo: usize,
        hi: usize,
    ) -> Result<Vec<f32>, Fatal> {
        let to_vox = |p: [f64; 3]| {
            let [c, r, s, _] = mul_rows4(&self.map, [p[0] as f32, p[1] as f32, p[2] as f32, 1.0]);
            [c, r, s].map(f64::from)
        };
        let mut all = Vec::with_capacity((hi - lo) * self.steps.len());
        for vno in lo..hi {
            let v = self.mris.vertex(vno);
            if v.ripflag != 0 || v.val < 0.0 {
                all.resize(all.len() + self.steps.len(), 0.0);
                continue;
            }
            let p = [v.x, v.y, v.z].map(f64::from);
            let nrm = [v.nx, v.ny, v.nz].map(f64::from);
            // (a value no sampler writes stays what it was, 0 at first)
            let mut val = 0f64;
            for &d0 in self.steps {
                let d = match self.dmap {
                    Some(m) => {
                        let t = mri_get_vox_val(g, io.err, m, vno as i32, 0, 0, 0, 0)?;
                        mul64(d0, f64::from(t))
                    }
                    None => d0,
                };
                let q: [f64; 3] = std::array::from_fn(|k| add64(p[k], mul64(d, nrm[k])));
                let [c, r, s] = to_vox(q);
                if self.sigma < 0.0 {
                    sample_volume_type(g, io.err, self.mri, c, r, s, &mut val, self.interp)?;
                    if vno as i32 == g.gdiag_no {
                        let two = |x: f64| format!("{:>6}", cfmt::f(x, 2));
                        let _ = writeln!(
                            io.out,
                            "#P# {} {} {} {} {:>9} ",
                            two(d),
                            two(c),
                            two(r),
                            two(s),
                            cfmt::f(val, 7)
                        );
                    }
                } else {
                    let e: [f64; 3] = std::array::from_fn(|k| add64(q[k], nrm[k]));
                    let to = to_vox(e);
                    let (mut dc, mut dr, mut ds) = (to[0] - c, to[1] - r, to[2] - s);
                    let mag = (dc * dc + dr * dr + ds * ds).sqrt();
                    dc /= mag;
                    dr /= mag;
                    ds /= mag;
                    sample_volume_derivative_scale(
                        g, io.err, self.mri, c, r, s, dc, dr, ds, &mut val, self.sigma,
                    )?;
                    val /= f64::from(self.mri.xsize);
                }
                all.push(val as f32);
            }
        }
        Ok(all)
    }
}

/// `MRISnorm2Pointset(mris, vno, dstart, dend, dstep, fp)`: the vertex, then the points along its
/// normal at every step, as a point set's text; a line each on standard output.
pub fn norm2pointset(
    out: &mut dyn Write,
    mris: &Mris,
    vno: usize,
    (dstart, dend, dstep): (f64, f64, f64),
) -> String {
    let v = mris.vertex(vno);
    let p = [v.x, v.y, v.z].map(f64::from);
    let nrm = [v.nx, v.ny, v.nz].map(f64::from);
    let three = |p: [f64; 3]| p.map(|x| cfmt::g(x, 6)).join(" ");
    let mut text = format!("{}\n", three(p));
    let mut frame = 0;
    let mut say = |d: f64| {
        let q: [f64; 3] = std::array::from_fn(|k| add64(p[k], mul64(d, nrm[k])));
        let _ = writeln!(
            out,
            "{vno}  {frame:2} {:>6} {}   {}  {}",
            cfmt::f(d, 4),
            three(p),
            three(nrm),
            three(q)
        );
        frame += 1;
        q
    };
    say(0.0);
    for d in steps(dstart, dend, dstep) {
        let q = say(d);
        text.push_str(&format!("{}\n", three(q)));
    }
    text.push_str(&format!("info\nnumpoints {frame}\nuseRealRAS 0\n"));
    text
}

/// `ClosestVertex` without a hash table: the matrices from a point's space to the surface's.
#[derive(Default)]
pub struct ClosestVertex {
    pub lta: Option<Lta>,
    pub scanner2tkreg: Option<Matrix>,
    pub tkreg2tkreg: Option<Matrix>,
}

impl ClosestVertex {
    /// `InitMatrices()`, with `m_debug`: `false` after `ERROR: ClosestVertex::InitMatrices(): surf
    /// volgeom does not match either LTA src or dst`.
    pub fn init(&mut self, g: &mut Globals, io: &mut Io, surf: &Mris) -> Result<bool, Fatal> {
        let Some(lta) = &self.lta else {
            self.scanner2tkreg = vg_ras2tkreg(g, io.out, io.err, &surf.vg)?;
            return Ok(true);
        };
        let Some(mut l) = lta_copy(g, io.out, io.err, lta, None)?.into_new() else {
            return Ok(false);
        };
        if vg_is_equal(g, &surf.vg, &l.xforms[0].dst) == 0 {
            if vg_is_equal(g, &surf.vg, &l.xforms[0].src) == 0 {
                let _ = writeln!(
                    io.out,
                    "ERROR: ClosestVertex::InitMatrices(): surf volgeom does not match either LTA src or dst"
                );
                return Ok(false);
            }
            let _ = writeln!(io.out, "ClosestVertex::InitMatrices(): inverting LTA");
            lta_invert(g, io.out, io.err, InvertInto::Same(&mut l))?;
        }
        lta_change_type(g, io.out, io.err, io.env, &mut l, LINEAR_RAS_TO_RAS)?;
        let t = vg_ras2tkreg(g, io.out, io.err, &l.xforms[0].dst)?;
        self.scanner2tkreg = matrix_multiply_d(
            g,
            io.out,
            io.err,
            t.as_ref(),
            l.xforms[0].m_l.as_ref(),
            None,
        )?
        .into_new();
        lta_change_type(g, io.out, io.err, io.env, &mut l, REGISTER_DAT)?;
        self.tkreg2tkreg =
            matrix_inverse(g, io.out, io.err, l.xforms[0].m_l.as_ref(), None)?.into_new();
        Ok(true)
    }

    /// `PrintMatrices(stdout)`.
    pub fn print(&self, g: &mut Globals, io: &mut Io) -> Result<(), Fatal> {
        let _ = writeln!(io.out, "Closest Vertex");
        match &self.lta {
            Some(l) => {
                let _ = writeln!(io.out, "LTA -----------------------------");
                let mut text = Vec::new();
                lta_print(g, io.err, &mut text, l)?;
                let _ = io.out.write_all(&text);
            }
            None => {
                let _ = writeln!(io.out, "LTA is NULL");
            }
        }
        for (name, m) in [
            ("Tkreg2Tkreg", &self.tkreg2tkreg),
            ("Scanner2Tkreg", &self.scanner2tkreg),
        ] {
            match m {
                Some(m) => {
                    let _ = writeln!(io.out, "{name} -----------------------------");
                    print_matrix(g, io, m);
                }
                None => {
                    let _ = writeln!(io.out, "{name} is NULL");
                }
            }
        }
        Ok(())
    }

    /// `Closest(x, y, z, &dist, M)`: the nearest vertex and its distance, the point first through
    /// `m`.
    pub fn closest(
        g: &mut Globals,
        io: &mut Io,
        surf: &Mris,
        mut p: [f64; 3],
        m: Option<&Matrix>,
    ) -> Result<(i32, f64), Fatal> {
        let two = |p: [f64; 3]| p.map(|x| format!("{:>6}", cfmt::f(x, 2))).join(" ");
        let _ = writeln!(io.out, "Closest(): Input: {}", two(p));
        if let Some(m) = m {
            let mut v = Matrix::real(4, 1);
            for (i, x) in p.iter().enumerate() {
                v.set_relt(i as i32 + 1, 1, *x as f32);
            }
            v.set_relt(4, 1, 1.0);
            if let Some(q) =
                matrix_multiply_d(g, io.out, io.err, Some(m), Some(&v), None)?.into_new()
            {
                p = std::array::from_fn(|k| f64::from(q.relt(k as i32 + 1, 1)));
            }
        }
        let _ = writeln!(io.out, "Closest(): Xformed: {}", two(p));
        let (vno, d) = find_closest_vertex(g, io, surf, p.map(|x| x as f32), CURRENT_VERTICES)?;
        Ok((vno, f64::from(d)))
    }
}
