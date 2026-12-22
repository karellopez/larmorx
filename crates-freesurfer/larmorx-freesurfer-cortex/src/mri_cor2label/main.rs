// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_cor2label`'s program (`mri_cor2label/mri_cor2label.cpp`): the entry point [`run`]
//! (registered as `mri_cor2label` in the crate's `PROGRAMS`) and [`main`].
//!
//! `mri_cor2label --i <volume or overlay> (--id <label> | --thresh <value> | --stat) (--l <label
//! file> | --v <volume file>) [--surf <subject> <hemi> [<surface>] | --surf-path <surface>]
//! [options]`: the options (`options`), the volume read (`--opt`: made 0 and 1 at the threshold
//! whose sum in a map comes closest to a target), the surface read, each voxel (vertex) of the
//! value, or at or above the threshold, taken into a label at its tkregister coordinates (the
//! vertex's own), the label's holes and islands removed, grown, eroded or made a ring, written with
//! its centroid, and as a binary overlay (`--m`).
//!
//! FreeSurfer makes a label with a place for every voxel; the port one with the places it needs.

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1958, FS_1959, FS_1960};
use larmorx_freesurfer_core::cstd::double_to_int_x86;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{mul_rows4, rows4x4};
use larmorx_freesurfer_core::matrix_ops::matrix_print;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::sse::{add, div, mul};
use larmorx_freesurfer_core::utils::resolve;
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_io::label::{
    Label, LabelVertex, label_alloc, label_copy, label_remove_overlap, label_write,
};
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::ctab::ctab_deep_copy;
use larmorx_freesurfer_mri::mri::{MRI_INT, Mri, mri_alloc, mri_copy_pulse_parameters};
use larmorx_freesurfer_mri::tkreg::xfm_crs2xyz_tkreg;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::labelsurf::{
    label_dilate, label_erode, label_remove_holes_and_islands_surf,
};
use larmorx_freesurfer_surf::look::read_to_look;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::views::CURRENT_VERTICES;
use larmorx_freesurfer_volume::arith::{Pair, mri_binarize};

use super::options::{Options, check, fail, fits, parse, usage_exit};
use crate::program::{self, Run};

/// The program's name as `argv[0]` gives it.
pub const NAME: &str = "mri_cor2label";

/// `mri_cor2label`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// `mri_cor2label`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let args = program::start(g, r, NAME, args)?;
    if args.is_empty() {
        return Err(usage_exit(r));
    }
    let mut env = r.env.clone();
    let o = parse(g, r, &mut env, &args)?;
    check(g, r, &o)?;
    let mut own = Run {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
        dir: r.dir,
        lost: false,
    };
    let done = whole(g, &mut own, &o);
    let lost = own.lost;
    r.lost |= lost;
    done
}

/// What a label is made of: the points, the sums of their coordinates (in `float`).
struct Points {
    lv: Vec<LabelVertex>,
    sum: [f32; 3],
}

/// The run after its options.
fn whole(g: &mut Globals, r: &mut Run, o: &Options) -> Result<(), Fatal> {
    let dir = r.dir;
    let _ = writeln!(r.out, "{}", get_version());
    let input = o.input.clone().unwrap_or_default();
    let _ = writeln!(r.err, "Loading mri {input}");
    let Some(mut mri) = mri_read_volume(g, r.out, r.err, r.env, dir, &input)? else {
        // FS-1958: the size of the volume that was not read
        g.notices.add(
            &FS_1958,
            format!("{NAME}: the input {input} cannot be read"),
        );
        if g.notices.reproduce() {
            // (the reader's message, through `std::cerr`, wrote the standard output out)
            let _ = r.out.flush();
            return Err(r.crash());
        }
        return Err(Fatal::Exit(1));
    };
    if let Some((target, step, map)) = &o.opt {
        let _ = writeln!(r.out, "Computing optimal threshold");
        let map = mri_read_volume(g, r.out, r.err, r.env, dir, map)?.ok_or(Fatal::Exit(1))?;
        let thresh = optimal_threshold(g, r, *target, &map, &mri, *step)?;
        let _ = writeln!(r.out, "Binarizing at {}", cfmt::g(thresh, 6));
        if let Some(m) =
            mri_binarize(g, r.out, r.err, Pair::New(&mri), thresh as f32, 0.0, 1.0)?.into_new()
        {
            mri = m;
        }
    }
    let mut vox2ras = None;
    if o.hemi.is_none() {
        let m = xfm_crs2xyz_tkreg(g, r.out, r.err, &mri.vg)?;
        let _ = writeln!(r.out, "------- Vox2RAS of input volume -----------");
        let mut text: Vec<u8> = Vec::new();
        matrix_print(g, Some(&mut text), &mut std::io::sink(), r.err, Some(&m), 5);
        let _ = r.out.write_all(&text);
        vox2ras = rows4x4(&m);
    }
    let mut path = o.surf_path.clone();
    if let Some(hemi) = &o.hemi {
        let sdir = r
            .env
            .get("SUBJECTS_DIR")
            .map_or_else(|| "(null)".into(), |s| s.to_string_lossy());
        let subject = o.subject.as_deref().unwrap_or("");
        path = fits(
            g,
            r,
            format!("{sdir}/{subject}/surf/{hemi}.{}", o.surf_name),
        )?;
    }
    let nv = mri
        .vg
        .width
        .wrapping_mul(mri.vg.height)
        .wrapping_mul(mri.vg.depth);
    let mut surf = None;
    if o.do_surf {
        let _ = writeln!(r.out, "Loading surf {path}");
        let mut sg = SurfGlobals::default();
        // (the label shaped on the surface needs its areas and distances)
        let shaped = o.clean || o.dilate != 0 || o.erode != 0 || o.ring > 0;
        let s = if shaped {
            readwrite::read(g, &mut sg, &mut r.io(), dir, &path, true)?
        } else {
            read_to_look(g, &mut sg, &mut r.io(), dir, &path, true)?
        }
        .ok_or(Fatal::Exit(1))?;
        if nv != s.nvertices {
            return Err(fail(
                r,
                &format!(
                    "ERROR: dim mismatch between surface ({}) and input ({nv})",
                    s.nvertices
                ),
            ));
        }
        surf = Some(s);
    }
    let subject = o.subject.as_ref().map(|s| s.as_bytes());
    let name = o.label.as_ref().map(|s| s.as_bytes());
    let mut lb = label_alloc(g, r.env, r.err, 1, subject, name)?;
    let _ = writeln!(r.err, "Scanning the volume");
    let points = scan(g, r, o, &mri, surf.as_ref(), vox2ras)?;
    let found = points.lv.len() as i32;
    lb.n_points = found;
    lb.max_points = found.max(1);
    if !points.lv.is_empty() {
        lb.lv = points.lv;
    }
    let _ = writeln!(r.out, "Found {found} label voxels");
    if let Some(file) = &o.volume {
        let _ = writeln!(r.out, "Writing volume to  {file}");
        let size = mul(
            mul(mul(found as f32, mri.vg.xsize), mri.vg.ysize),
            mri.vg.zsize,
        );
        let text = format!("{}\n", cfmt::f(f64::from(size), 6));
        if std::fs::write(resolve(dir, file), text).is_err() {
            return Err(fail(r, &format!("ERROR: could not open  {file}")));
        }
    }
    let Some(file) = &o.label else {
        return Ok(());
    };
    if found == 0 {
        return Err(fail(
            r,
            &format!("ERROR: found no voxels matching id {} ", o.id),
        ));
    }
    if let Some(surf) = &mut surf {
        shape(g, r, o, surf, &mut lb)?;
    }
    let mut unwritten = Vec::new();
    let _ = writeln!(r.out, "Writing label file {file}");
    if label_write(g, r.env, r.out, r.err, dir, &lb, file)? != NO_ERROR {
        unwritten.push(file.clone());
    }
    let centre = points
        .sum
        .map(|s| cfmt::pad(&cfmt::f(f64::from(div(s, found as f32)), 2), 6));
    let _ = writeln!(r.out, "Centroid: {} ", centre.join("  "));
    if let (Some(file), Some(surf)) = (&o.mask, &surf) {
        let _ = writeln!(r.out, "Creating binary mask {file}");
        if !write_mask(g, r, o.mask_value, &mri, surf, &lb, file)? {
            unwritten.push(file.clone());
        }
    }
    let _ = writeln!(r.err, "{NAME} completed SUCCESSFULLY");
    if unwritten.is_empty() {
        return Ok(());
    }
    // FS-1960: FreeSurfer ends with status 0
    g.notices.add(
        &FS_1960,
        format!("{NAME}: could not write {}", unwritten.join(", ")),
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    Err(Fatal::Exit(1))
}

/// The voxels (vertices) of the label: of the value `--id` (cut to a whole number), at or above
/// `--thresh`, or not 0 (`--stat`, the value kept), slice by slice, row by row.
fn scan(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    mri: &Mri,
    surf: Option<&Mris>,
    vox2ras: Option<[[f32; 4]; 4]>,
) -> Result<Points, Fatal> {
    let mut p = Points {
        lv: Vec::new(),
        sum: [0.0; 3],
    };
    let reader = mri.frame_reader(0);
    let mut nth = 0usize;
    for z in 0..mri.vg.depth {
        for y in 0..mri.vg.height {
            for x in 0..mri.vg.width {
                let at = nth;
                nth += 1;
                let value = match reader.as_ref().and_then(|m| m.get(x, y, z)) {
                    Some(v) => v,
                    None => mri_get_vox_val(g, r.err, mri, x, y, z, 0, 0)?,
                };
                let value = f64::from(value);
                let mut lv = LabelVertex {
                    vno: -1,
                    ..LabelVertex::default()
                };
                if let Some(thresh) = o.thresh {
                    if value < thresh {
                        continue;
                    }
                } else if o.stat {
                    if value == 0.0 {
                        continue;
                    }
                    lv.stat = value as f32;
                } else if double_to_int_x86(value) != o.id {
                    continue;
                }
                let c = match surf {
                    Some(s) => {
                        let v = s.vertex(at);
                        lv.vno = at as i32;
                        [v.x, v.y, v.z]
                    }
                    None => {
                        let q = mul_rows4(
                            &vox2ras.unwrap_or_default(),
                            [x as f32, y as f32, z as f32, 1.0],
                        );
                        [q[0], q[1], q[2]]
                    }
                };
                if o.verbose {
                    let f = c.map(|v| cfmt::pad(&cfmt::f(f64::from(v), 2), 6));
                    let _ = writeln!(
                        r.out,
                        "{:5}   {x:3} {y:3} {z:3}   {} {} {} ",
                        p.lv.len(),
                        f[0],
                        f[1],
                        f[2]
                    );
                }
                [lv.x, lv.y, lv.z] = c;
                p.lv.push(lv);
                for (sum, v) in p.sum.iter_mut().zip(c) {
                    *sum = add(*sum, v);
                }
            }
        }
    }
    Ok(p)
}

/// The label on the surface: its holes and islands removed, grown, eroded, made a ring (`--ring`:
/// what a growth adds; the label itself marked deleted).
fn shape(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    surf: &mut Mris,
    lb: &mut Label,
) -> Result<(), Fatal> {
    if o.clean {
        let _ = writeln!(r.out, "Removing holes and islands");
        if let Some(l) = label_remove_holes_and_islands_surf(g, &mut r.io(), surf, lb)? {
            *lb = l;
        }
    }
    if o.dilate != 0 {
        let _ = writeln!(r.out, "Dilating label {} times ", o.dilate);
        label_dilate(g, &mut r.io(), lb, surf, o.dilate, CURRENT_VERTICES, None)?;
    }
    if o.erode != 0 {
        let _ = writeln!(r.out, "Eroding label {} times", o.erode);
        label_erode(g, &mut r.io(), lb, surf, o.erode)?;
    }
    if o.ring > 0 {
        let inside = label_copy(g, r.env, r.err, lb, None)?;
        label_dilate(g, &mut r.io(), lb, surf, o.ring, CURRENT_VERTICES, None)?;
        label_remove_overlap(g, lb, &inside);
    }
    Ok(())
}

/// `--m`: an overlay of `int`, `value` at the label's vertices; whether it was written.
fn write_mask(
    g: &mut Globals,
    r: &mut Run,
    value: i32,
    mri: &Mri,
    surf: &Mris,
    lb: &Label,
    file: &str,
) -> Result<bool, Fatal> {
    let mut mask = mri_alloc(g, r.out, r.err, surf.nvertices, 1, 1, MRI_INT)?;
    if mri.ct.is_some() {
        mask.ct = ctab_deep_copy(g, r.err, mri.ct.as_ref());
    }
    mri_copy_pulse_parameters(mri, &mut mask);
    let n = usize::try_from(lb.n_points).unwrap_or(0);
    for lv in lb.lv.iter().take(n).filter(|lv| lv.deleted == 0) {
        mri_set_vox_val(g, r.err, &mut mask, lv.vno, 0, 0, 0, value as f32, 0)?;
    }
    let status = mri_write(g, r.out, r.err, r.env, r.dir, &mut mask, file, None, 0)?;
    Ok(status == NO_ERROR)
}

/// `GetOptThresh(target, valmap, pmap, delta)`: of the thresholds `delta`, `2 delta`, ... below 1
/// (each added to the last), the first whose voxels of `pmap` at or above it sum up in `valmap`
/// closest to `target`; it stops at one that keeps no voxel. FS-1959: a step not above 0 never
/// ends, a map smaller than `pmap` is read outside its memory.
fn optimal_threshold(
    g: &mut Globals,
    r: &mut Run,
    target: f64,
    valmap: &Mri,
    pmap: &Mri,
    delta: f64,
) -> Result<f64, Fatal> {
    if delta <= 0.0 {
        g.notices.add(
            &FS_1959,
            format!("{NAME}: --opt with a step of {delta}: FreeSurfer's search never ends"),
        );
        return Err(fail(
            r,
            &format!(
                "ERROR: --opt needs a step above 0, not {}",
                cfmt::g(delta, 6)
            ),
        ));
    }
    let (p, v) = (&pmap.vg, &valmap.vg);
    if v.width < p.width || v.height < p.height || v.depth < p.depth {
        g.notices.add(
            &FS_1959,
            format!("{NAME}: --opt's map ({}x{}x{}) is smaller than the input ({}x{}x{}): FreeSurfer reads outside it", v.width, v.height, v.depth, p.width, p.height, p.depth),
        );
        if !g.notices.reproduce() {
            return Err(fail(r, "ERROR: --opt's map is smaller than the input"));
        }
    }
    let mut values = Vec::new();
    for c in 0..p.width {
        for y in 0..p.height {
            for s in 0..p.depth {
                let a = mri_get_vox_val(g, r.err, pmap, c, y, s, 0, 0)?;
                let inside = c < v.width && y < v.height && s < v.depth;
                let b = if inside {
                    mri_get_vox_val(g, r.err, valmap, c, y, s, 0, 0)?
                } else {
                    0.0
                };
                values.push((f64::from(a), f64::from(b)));
            }
        }
    }
    let (mut least, mut best, mut best_sum) = (10e10, 0.0, 0.0);
    let mut thresh = delta;
    while thresh < 1.0 {
        let (mut sum, mut hits) = (0.0f64, 0u64);
        for &(a, b) in &values {
            if a < thresh {
                continue;
            }
            hits += 1;
            sum += b;
        }
        let miss = (sum - target).abs();
        if least > miss {
            (least, best, best_sum) = (miss, thresh, sum);
        }
        if hits == 0 {
            break;
        }
        thresh += delta;
    }
    let g6 = |x: f64| cfmt::g(x, 6);
    let _ = writeln!(
        r.out,
        "GetOptThresh: optThresh={}, optSumVal={}, targetSumVal={}, errmin={}",
        g6(best),
        g6(best_sum),
        g6(target),
        g6(least)
    );
    Ok(best)
}
