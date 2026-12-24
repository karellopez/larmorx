// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_fill -atlas <atlas> <subject>`: the lateral ventricles filled after the hemispheres
//! (`mri_fill/mri_fill.cpp` 3117-3227, 5503-5857; relay 8 of track G): `main`'s part
//! ([`fill_ventricles`]), `mriReadBinaryProbabilities` ([`binary_probabilities`]),
//! `mriReadConditionalProbabilities` ([`conditional_probabilities`]) and `MRIfillVentricle`
//! ([`fill_ventricle`]). The old 3D morph is `larmorx_freesurfer_volume::morph3d`, the
//! probabilities `mriprob`, the growing `growlabel`.
//!
//! The subject's T1 (`$SUBJECTS_DIR/<subject>/mri/T1`), its morph (`mri/transforms/<atlas>.m3d`)
//! and the atlas's volumes (`$FREESURFER_HOME/average/<atlas>_<side>_ventricle.mgz`: the prior and
//! the means and deviations inside and outside the ventricle, five frames) give each voxel's
//! probability of being ventricle. The voxels at 90 % or more, without those within 10 voxels of
//! their box's faces, are the start; it grows through the T1's voxels below 50 inside a box that
//! follows it, up to 20,000 voxels; it is dilated twice and joined to the fill. Then each
//! hemisphere's label is grown from its seed and the background from the corner: islands are
//! turned off and holes take their neighbours' label.
//!
//! FreeSurfer 8.2.0 ships no atlas of this kind and no program that makes the morph.
//!
//! Defects: FS-2070 (a morph file that ends early), FS-2071 (volumes that do not fit), FS-2072
//! (names of 1,024 bytes or more), FS-2073 (`-lhonly` and `-rhonly`), FS-1299 (a volume that is not
//! written).

use std::io::Write;

use larmorx_core::defects::{FS_2071, FS_2072, FS_2073};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOFILE, ERROR_UNSUPPORTED, Fatal};
use larmorx_freesurfer_core::utils::{nint, resolve};
use larmorx_freesurfer_mri::lta::Lta;
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri};
use larmorx_freesurfer_volume::arith::{Pair, Tri, mri_clone};
use larmorx_freesurfer_volume::growlabel::{
    Bounds, Front, Grid, grow_label, turn_off_bg, turn_on_fg,
};
use larmorx_freesurfer_volume::morph3d::{Morph3d, apply_inverse, read_small};
use larmorx_freesurfer_volume::mriprob::{
    apply_bayes_law, compute_conditional_probabilities, covers, row,
};
use larmorx_freesurfer_volume::mriset::{mri_dilate, mri_union};

use super::hemi::FillState;
use super::local::{ABORT, SEGFAULT, set_vox};
use super::main::{NAME, Run, read, tal_to_vox, unwritten, write};

/// `STRLEN`: the names' buffers.
const STRLEN: usize = 1024;
/// `MRIfillVentricle`'s `BUFFER` and `MAX_EXPANSIONS`, the size it stops at, and the T1's value the
/// ventricle lies below.
const BUFFER: i32 = 10;
const MAX_EXPANSIONS: i32 = 5;
const MAX_VOXELS: i32 = 20000;
const T1_BELOW: u8 = 50;
/// The probability (a percentage) a ventricle's voxel starts at.
const THRESHOLD: f32 = 90.0;

/// The filled volume's extent, which every volume of the step must have (FS-2071).
#[derive(Clone, Copy)]
struct Extent {
    w: i32,
    h: i32,
    d: i32,
}

/// FS-2072's notice.
fn long_name(g: &mut Globals, what: &str) -> bool {
    g.notices.add(
        &FS_2072,
        format!("mri_fill -atlas: {what} of 1,024 bytes or more"),
    );
    g.notices.reproduce()
}

/// A folder or a name FreeSurfer copies into 1,024 bytes with a check (`strcpy`, `sprintf`):
/// 1,024 bytes or more abort it (FS-2072: `reproduce`); the whole text by default.
fn checked(g: &mut Globals, r: &mut Run, s: String, what: &str) -> Result<String, Fatal> {
    if s.len() >= STRLEN && long_name(g, what) {
        let _ = r
            .err
            .write_all(b"*** buffer overflow detected ***: terminated\n");
        return Err(Fatal::Exit(ABORT));
    }
    Ok(s)
}

/// A name `main` writes with `snprintf`: cut at 1,023 bytes with the message of its line
/// (FS-2072: `reproduce`); the whole name by default.
fn cut(g: &mut Globals, r: &mut Run, s: String, line: i32) -> String {
    if s.len() >= STRLEN && long_name(g, "a file name") {
        let _ = writeln!(r.err, "main: Truncation on line {line}");
        let mut b = s.into_bytes();
        b.truncate(STRLEN - 1);
        return String::from_utf8_lossy(&b).into_owned();
    }
    s
}

/// FS-2071: `m` (the file `fname`) must have the filled volume's extent and hold bytes. By default
/// a message and status 1; with `reproduce` FreeSurfer goes on.
fn fits(g: &mut Globals, r: &mut Run, m: &Mri, fname: &str, e: Extent) -> Result<(), Fatal> {
    let (w, h, d) = (m.vg.width, m.vg.height, m.vg.depth);
    if (w, h, d) == (e.w, e.h, e.d) && m.mtype == MRI_UCHAR {
        return Ok(());
    }
    let how = format!(
        "{fname} is {w} x {h} x {d} of type {}, the white matter {} x {} x {} of bytes",
        m.mtype, e.w, e.h, e.d
    );
    g.notices.add(&FS_2071, format!("mri_fill -atlas: {how}"));
    if g.notices.reproduce() {
        return Ok(());
    }
    let _ = writeln!(r.err, "{NAME}: -atlas: {how}");
    Err(Fatal::Exit(1))
}

/// FreeSurfer reads a row, a slice or a volume that is not there: it crashes (FS-2071, noted by
/// [`fits`]).
fn there(ok: bool) -> Result<(), Fatal> {
    if ok {
        Ok(())
    } else {
        Err(Fatal::Exit(SEGFAULT))
    }
}

/// `MRIread("<subject>/mri/T1")`: a COR folder, or a file that says by its contents what it is: the
/// reader asks then whether it is DICOM, which flushes standard output (what a crash after it
/// keeps).
fn read_t1(g: &mut Globals, r: &mut Run, fname: &str) -> Result<Option<Mri>, Fatal> {
    if resolve(r.dir, fname).is_file() {
        let _ = r.out.flush();
    }
    read(g, r, fname)
}

/// What the step reads of the subject and of the atlas.
struct Names {
    /// `$FREESURFER_HOME`
    home: String,
    /// `$SUBJECTS_DIR/<subject>`
    subject: String,
    atlas: String,
}

/// An atlas volume read and brought into the subject's space by the morph; `None` for a type the
/// morph does not take (`reproduce`, FS-2071): FreeSurfer goes on without a volume, to the crash
/// where it is used.
fn atlas_volume(
    g: &mut Globals,
    r: &mut Run,
    fname: &str,
    what: &str,
    m3d: &Morph3d,
    e: Extent,
) -> Result<Option<Mri>, Fatal> {
    let Some(m) = read(g, r, fname)? else {
        log::error_exit(
            g,
            r.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read {what} file {fname}"),
        )?;
        return Err(Fatal::Exit(SEGFAULT));
    };
    fits(g, r, &m, fname, e)?;
    apply_inverse(g, r.out, r.err, &m, m3d)
}

/// `mriReadConditionalProbabilities(mri_T1, atlas_name, suffix, offset, m3d, NULL)`: the probability
/// of the T1's value given the atlas's mean (frame `offset`) and deviation (the next).
#[allow(clippy::too_many_arguments)]
fn conditional_probabilities(
    g: &mut Globals,
    r: &mut Run,
    t1: &Mri,
    n: &Names,
    suffix: &str,
    offset: i32,
    m3d: &Morph3d,
    e: Extent,
) -> Result<Mri, Fatal> {
    let base = format!("{}/average/{}_{suffix}.mgz", n.home, n.atlas);
    let fname = checked(g, r, format!("{base}#{offset}"), "a file name")?;
    let _ = writeln!(r.err, "reading atlas means from {fname}...");
    let mean = atlas_volume(g, r, &fname, "mean", m3d, e)?;
    let fname = checked(g, r, format!("{base}#{}", offset + 1), "a file name")?;
    let _ = writeln!(r.err, "reading atlas sigmas from {fname}...");
    let std = atlas_volume(g, r, &fname, "std", m3d, e)?;
    let (Some(mean), Some(std)) = (mean, std) else {
        return Err(Fatal::Exit(SEGFAULT));
    };
    let (w, h, d) = (t1.vg.width.max(0) as usize, t1.vg.height, t1.vg.depth);
    there([t1, &mean, &std].iter().all(|m| covers(m, w, h, d)))?;
    compute_conditional_probabilities(g, r.out, r.err, t1, &mean, &std)
}

/// `mriReadBinaryProbabilities(atlas_name, suffix, m3d, subject_name, NULL)`: each voxel's
/// probability (a percentage, bytes) of being what `suffix` names.
fn binary_probabilities(
    g: &mut Globals,
    r: &mut Run,
    n: &Names,
    suffix: &str,
    m3d: &Morph3d,
    e: Extent,
) -> Result<Mri, Fatal> {
    let fname = checked(g, r, format!("{}/mri/T1", n.subject), "a file name")?;
    let _ = writeln!(r.err, "reading T1 volume from {fname}...");
    let Some(t1) = read_t1(g, r, &fname)? else {
        log::error_exit(
            g,
            r.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read T1 volume from {fname}"),
        )?;
        return Err(Fatal::Exit(SEGFAULT));
    };
    fits(g, r, &t1, &fname, e)?;
    let fname = format!("{}/average/{}_{suffix}.mgz#0", n.home, n.atlas);
    let fname = checked(g, r, fname, "a file name")?;
    let _ = writeln!(r.err, "reading atlas priors from {fname} offset 0...");
    let priors = atlas_volume(g, r, &fname, "priors", m3d, e)?;
    let on = conditional_probabilities(g, r, &t1, n, suffix, 1, m3d, e)?;
    let off = conditional_probabilities(g, r, &t1, n, suffix, 3, m3d, e)?;
    drop(t1);
    let Some(priors) = priors else {
        return Err(Fatal::Exit(SEGFAULT));
    };
    let (w, h, d) = (
        priors.vg.width.max(0) as usize,
        priors.vg.height,
        priors.vg.depth,
    );
    there(covers(&priors, w, h, d) && covers(&on, w * 4, h, d) && covers(&off, w * 4, h, d))?;
    apply_bayes_law(g, r.out, r.err, &priors, &on, &off)
}

/// `MRIfillVentricle(mri_src, mri_prob, mri_T1, NULL, 90, out_label, xabs_min, xabs_max)`: a volume
/// like the fill holding `out_label` where the ventricle is, and whether the volume it writes on
/// the way (`left_ventricle_p_fill.mgz` or `right_ventricle_p_fill.mgz`) was written.
#[allow(clippy::too_many_arguments)]
fn fill_ventricle(
    g: &mut Globals,
    r: &mut Run,
    src: &Mri,
    prob: &Mri,
    t1: &Mri,
    out_label: i32,
    lh_fill_val: i32,
    xabs: [i32; 2],
) -> Result<(Mri, bool), Fatal> {
    if prob.mtype != MRI_UCHAR {
        log::error_printf(
            g,
            r.err,
            ERROR_UNSUPPORTED,
            "MRI3Dthreshold: prob must be MRI_UCHAR",
        );
        // FreeSurfer goes on with no volume
        return Err(Fatal::Exit(SEGFAULT));
    }
    let mut dst = mri_clone(g, r.out, r.err, src, None)?.unwrap_new();
    let (w, h, d) = (src.vg.width, src.vg.height, src.vg.depth);
    let gr = Grid::of(&dst);
    there(covers(prob, gr.w, h, d) && covers(t1, gr.w, h, d))?;
    let mut voxels = 0;
    if let Some(c) = dst.chunk.as_mut() {
        for z in 0..d {
            for y in 0..h {
                let o = gr.at(0, y as usize, z as usize);
                for (v, p) in c[o..o + gr.w].iter_mut().zip(row(prob, gr.w, y, z)) {
                    *v = if f32::from(*p) >= THRESHOLD {
                        out_label as u8
                    } else {
                        0
                    };
                    voxels += i32::from(*v != 0);
                }
            }
        }
    }
    let is = |v: u8| i32::from(v) == out_label;
    let mut written = true;
    let mut total = 0;
    let mut nfilled = 0;
    let mut first = true;
    let mut b = Bounds::none(w, h, d);
    let mut front = None;
    loop {
        let mut expansions = 0;
        // no voxel joined in the last box: the box of all of them
        let expanded = nfilled == 0;
        if expanded {
            b = Bounds::of(&dst, is);
            expansions += 1;
        }
        // never past the limits the caller gives (the third ventricle lies there)
        b.lo[0] = b.lo[0].max(xabs[0]);
        b.hi[0] = b.hi[0].min(xabs[1]);
        if first {
            first = false;
            if let Some(c) = dst.chunk.as_mut() {
                for z in b.lo[2]..=b.hi[2] {
                    for y in b.lo[1]..=b.hi[1] {
                        for x in b.lo[0]..=b.hi[0] {
                            let near = [x, y, z]
                                .iter()
                                .enumerate()
                                .any(|(k, p)| p - b.lo[k] <= BUFFER || b.hi[k] - p <= BUFFER);
                            let v = &mut c[gr.at(x as usize, y as usize, z as usize)];
                            if near && is(*v) {
                                *v = 0;
                            }
                        }
                    }
                }
            }
            b.lo = b.lo.map(|v| v + BUFFER);
            b.hi = b.hi.map(|v| v - BUFFER);
            let name = if out_label == lh_fill_val {
                "left_ventricle_p_fill.mgz"
            } else {
                "right_ventricle_p_fill.mgz"
            };
            written = write(g, r, &mut dst, name)? == 0 || !unwritten(g, name);
        }
        let _ = writeln!(
            r.err,
            "ventricle bounding box [{}, {}, {}] --> [{}, {}, {}]",
            b.lo[0], b.lo[1], b.lo[2], b.hi[0], b.hi[1], b.hi[2]
        );
        let front = front.get_or_insert_with(|| Front::new(&dst, out_label));
        let gt = Grid::of(t1);
        nfilled = match (dst.chunk.as_mut(), t1.chunk.as_ref()) {
            (Some(c), Some(t)) => front.pass(&b, |x, y, z| {
                let v = &mut c[gr.at(x, y, z)];
                let joins = t[gt.at(x, y, z)] < T1_BELOW && !is(*v);
                if joins {
                    *v = out_label as u8;
                }
                joins
            }),
            _ => 0,
        };
        let _ = writeln!(r.err, "{nfilled} ventricular voxels filled");
        total += nfilled;
        expansions += 1;
        if voxels + total > MAX_VOXELS || expansions >= MAX_EXPANSIONS {
            break;
        }
        if expanded && nfilled == 0 {
            break;
        }
    }
    let _ = writeln!(
        r.err,
        "{:5} ventricular voxels, {voxels:5} from atlas {total:5} from fill.",
        voxels + total
    );
    Ok((dst, written))
}

/// The seeds and the corpus callosum's place `main` found.
pub struct Found<'a> {
    pub wm_lh: (i32, i32, i32),
    pub wm_rh: (i32, i32, i32),
    pub cc_tal: [f64; 3],
    pub lta: Option<&'a Lta>,
}

/// `-atlas`'s part of `main`: the ventricles filled in `mri_fill`, the hemispheres grown from their
/// seeds, islands and holes removed. Whether every volume it writes was written (`false`: status
/// 1 at the end by default, FS-1299).
pub fn fill_ventricles(
    g: &mut Globals,
    r: &mut Run,
    fill: &FillState,
    atlas: &str,
    sname: Option<&str>,
    mri_fill: &mut Mri,
    f: &Found,
) -> Result<bool, Fatal> {
    let var = |g: &mut Globals, r: &mut Run, name: &str| -> Result<String, Fatal> {
        match r.env.get(name).map(|v| v.to_string_lossy().into_owned()) {
            Some(v) => checked(g, r, v, name),
            None => {
                log::error_exit(
                    g,
                    r.err,
                    ERROR_BADPARM,
                    &format!("{NAME}: could not read {name} from environment"),
                )?;
                Err(Fatal::Exit(SEGFAULT))
            }
        }
    };
    let home = var(g, r, "FREESURFER_HOME")?;
    let subjects = var(g, r, "SUBJECTS_DIR")?;
    let n = Names {
        home,
        subject: format!("{subjects}/{}", sname.unwrap_or("(null)")),
        atlas: atlas.to_owned(),
    };
    let fname = cut(
        g,
        r,
        format!("{}/mri/transforms/{atlas}.m3d", n.subject),
        3139,
    );
    let Some(m3d) = read_small(g, r.err, r.dir, &fname)? else {
        log::error_exit(
            g,
            r.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not open transform file {fname}\n"),
        )?;
        return Err(Fatal::Exit(SEGFAULT));
    };
    let _ = writeln!(r.err, "filling ventricles using atlas {atlas}...");
    let e = Extent {
        w: mri_fill.vg.width,
        h: mri_fill.vg.height,
        d: mri_fill.vg.depth,
    };
    let mut written = true;
    let prob = binary_probabilities(g, r, &n, "left_ventricle", &m3d, e)?;
    let fname = cut(g, r, format!("{}/mri/T1", n.subject), 3157);
    let Some(t1) = read_t1(g, r, &fname)? else {
        log::error_exit(
            g,
            r.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read T1 volume {fname}\n"),
        )?;
        return Err(Fatal::Exit(SEGFAULT));
    };
    let mut side = |g: &mut Globals,
                    r: &mut Run,
                    mri_fill: &mut Mri,
                    prob: Mri,
                    right: bool|
     -> Result<(), Fatal> {
        let dx = if right { 10.0 } else { -10.0 };
        let p = [f.cc_tal[0] + dx, f.cc_tal[1], f.cc_tal[2]];
        let xr = tal_to_vox(g, r, mri_fill, p, f.lta)?[0];
        let xr = nint(g, xr);
        let (label, xabs) = if right {
            (fill.rh_fill_val, [0, xr])
        } else {
            (fill.lh_fill_val, [xr, mri_fill.vg.width - 1])
        };
        let (mut v, ok) =
            fill_ventricle(g, r, mri_fill, &prob, &t1, label, fill.lh_fill_val, xabs)?;
        written &= ok;
        drop(prob);
        if right {
            let name = "right_ventricle.mgz";
            written &= write(g, r, &mut v, name)? == 0 || !unwritten(g, name);
        }
        mri_dilate(g, r.out, r.err, Pair::Same(&mut v))?;
        mri_dilate(g, r.out, r.err, Pair::Same(&mut v))?;
        mri_union(g, r.out, r.err, Tri::First(mri_fill, &v))?;
        Ok(())
    };
    side(g, r, mri_fill, prob, false)?;
    let prob = binary_probabilities(g, r, &n, "right_ventricle", &m3d, e)?;
    side(g, r, mri_fill, prob, true)?;
    drop(t1);
    drop(m3d);

    let (lhv, rhv) = (fill.lh_fill_val, fill.rh_fill_val);
    let mut fg = mri_clone(g, r.out, r.err, mri_fill, None)?.unwrap_new();
    for (seed, label, side) in [(f.wm_rh, rhv, "right"), (f.wm_lh, lhv, "left")] {
        if seed == (-1, -1, -1) {
            // `-lhonly`, `-rhonly`: the side left out has no seed
            g.notices.add(
                &FS_2073,
                format!(
                    "mri_fill -atlas with -lhonly or -rhonly: the {side} hemisphere has no seed{}",
                    if g.notices.reproduce() {
                        ": FreeSurfer writes outside the volume and crashes"
                    } else {
                        ", so it is not grown (FreeSurfer writes outside the volume and crashes)"
                    }
                ),
            );
            there(!g.notices.reproduce())?;
            continue;
        }
        set_vox(g, &mut fg, seed.0, seed.1, seed.2, label as u8);
    }
    grow_label(g, r.err, mri_fill, &mut fg, lhv, lhv)?;
    grow_label(g, r.err, mri_fill, &mut fg, rhv, rhv)?;
    let mut bg = mri_clone(g, r.out, r.err, mri_fill, None)?.unwrap_new();
    set_vox(g, &mut bg, 0, 0, 0, 1);
    grow_label(g, r.err, mri_fill, &mut bg, 0, 1)?;
    turn_on_fg(g, r.err, mri_fill, &fg, &mut bg)?;
    turn_off_bg(g, r.err, mri_fill, &bg)?;
    Ok(written)
}
