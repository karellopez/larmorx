// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Volume-to-volume resampling of `utils/mri2.cpp` (3.1-37's piece d): `MRIvol2Vol`,
//! `MRIvol2VolTLKernel`, `MRIvol2VolVSM`, `MRIvol2VolDelta` and `MRImaskAndUpsample`, with
//! `transform.cpp`'s `TransformRegDat2LTA` (3.1-40, taken early: `MRImaskAndUpsample` returns its
//! transform).
//!
//! Each target voxel `(ct, rt, st)` maps to the source point `Vt2s (ct, rt, st, 1)`: in
//! `MRIvol2Vol` and `MRIvol2VolTLKernel` each row is summed in `float` (`r1 ct + r2 rt + r3 st +
//! r4`, the products and sums rounded to `float`, the order of the official build's sums for NaN
//! operands: [`row`]); in `MRIvol2VolVSM` by `MatrixMultiply`. A point whose nearest voxel (`nint`
//! of each coordinate; `nint2` in `MRIvol2Vol` for a source one voxel thick in some direction) is
//! outside the source leaves the target voxel as it was.
//!
//! Defect (`larmorx_core::defects`; the findings in `docs/findings/freesurfer-volume.md` §15):
//! - **FS-482** (memory): `MRIvol2VolVSM`'s voxel shift is the last one the shift map's sampler
//!   wrote; a shift map of a type the sampler refuses (`MRIsampleSeqVolume: unsupported type`)
//!   leaves it as it was, at the first such voxel never written. Both modes take 0 there, noted.
//!
//! Cubic B-spline sampling (`SAMPLE_CUBIC_BSPLINE`) samples the source's cubic B-spline
//! coefficients ([`crate::bspline`], `MRItoBSpline` of degree 3, made once per call). A voxel-shift
//! transform that is not voxel-to-voxel is changed to it on a copy (`LTAchangeType`, track A's
//! relay 53: [`mri_vol2vol_vsm_env`]).
//!
//! `MRIvol2VolFill` (relay 29) maps the other way, each source voxel to its nearest target voxel,
//! summing (or averaging) the voxels that land in one; FS-504 where `MRImaskAndUpsample` returns no
//! volume (FreeSurfer then reads its unset transform).

use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_core::defects::{FS_482, FS_504};
use larmorx_freesurfer_core::diag::DIAG_VERBOSE;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_UNSUPPORTED, Fatal};
use larmorx_freesurfer_core::matrix::{
    MATRIX_REAL, Matrix, matrix_alloc, matrix_copy, matrix_multiply, matrix_multiply_d,
};
use larmorx_freesurfer_core::matrix_ops::{matrix_identity, matrix_inverse, matrix_print};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse::{add, add64, div64, mul, sub};
use larmorx_freesurfer_core::utils::{nint, nint2};
use larmorx_freesurfer_mri::lta::{LINEAR_VOX_TO_VOX, Lta, lta_alloc, lta_copy};
use larmorx_freesurfer_mri::mri::{
    MRI_FLOAT, Mri, mri_alloc_sequence, mri_copy_header, use_vol_geom_to_mri,
};
use larmorx_freesurfer_mri::tkreg::{tkreg_mtx, xfm_crs2xyz_tkreg};
use larmorx_freesurfer_mri::vol_geom::{VolGeom, xfm_crs2xyz};
use larmorx_freesurfer_mri::voxel::{PlainVoxels, mri_get_vox_val, mri_set_vox_val, set_plain};

use crate::arith::{mri_clear, mri_extract_region};
use crate::bspline::{MriBspline, mri_sample_bspline, mri_to_bspline};
use crate::coords::index_not_in_volume;
use crate::labels::int_of;
use crate::ltaops::{lta_change_type, lta_fill_inverse, lta_mri_is_source, lta_mri_is_target};
use crate::region::{region_get_bounding_box, region_print};
use crate::resize::{mri_upsample_n, mri_upsample_n_conserve};
use crate::rows;
use crate::sample::{
    SAMPLE_CUBIC_BSPLINE, SAMPLE_NEAREST, SAMPLE_SINC, SAMPLE_TRILINEAR, SincWeights, sampled_type,
    sinc_sample_volume_cached,
};
use crate::seq::{sample_seq_volume, trilin_kernel};
use crate::vgeom::get_vol_geom;

/// How a row's three products are summed (the official build's operands; only NaN payloads
/// tell them apart): `(p1 + p2) + p3`, `p3 + (p1 + p2)` or `p3 + (p2 + p1)`, then `+ r4`.
#[derive(Clone, Copy)]
enum Sum {
    P12P3,
    P3P12,
    P3P21,
}

/// Row `r` of `Vt2s (ct, rt, st, 1)` in `float`.
fn row(m: &Matrix, r: i32, ct: i32, rt: i32, st: i32, sum: Sum) -> f32 {
    let e = [m.relt(r, 1), m.relt(r, 2), m.relt(r, 3), m.relt(r, 4)];
    row_of(&e, ct, rt, st, sum)
}

/// [`row`] of a row's four elements.
#[inline(always)]
fn row_of(e: &[f32; 4], ct: i32, rt: i32, st: i32, sum: Sum) -> f32 {
    let p1 = mul(e[0], ct as f32);
    let p2 = mul(e[1], rt as f32);
    let p3 = mul(e[2], st as f32);
    let s = match sum {
        Sum::P12P3 => add(add(p1, p2), p3),
        Sum::P3P12 => add(p3, add(p1, p2)),
        Sum::P3P21 => add(p3, add(p2, p1)),
    };
    add(s, e[3])
}

/// Rows 1 to 3 of `Vt2s` read once (relay 62 of track C), when the matrix has them all;
/// `None` otherwise (the voxel loop then reads them per voxel, as FreeSurfer, and stops where a
/// read is outside the matrix).
fn rows_of(m: &Matrix) -> Option<[[f32; 4]; 3]> {
    let mut e = [[0.0f32; 4]; 3];
    for (r, er) in (1..=3).zip(e.iter_mut()) {
        for (c, v) in (1..=4).zip(er.iter_mut()) {
            m.relt_index(r, c)?;
            *v = m.relt(r, c);
        }
    }
    Some(e)
}

/// `Vt2s` when the caller gave none: `inv(vox2ras(src)) * vox2ras(targ)` (both scanner
/// voxel-to-RAS matrices, `MatrixInverse` then `MatrixMultiply`).
fn vox2vox(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &VolGeom,
    targ: &VolGeom,
) -> Result<Option<Matrix>, Fatal> {
    let v2r_src = xfm_crs2xyz(g, out, err, src, 0, false)?;
    let inv = matrix_inverse(g, out, err, Some(&v2r_src), None)?.into_new();
    let v2r_targ = xfm_crs2xyz(g, out, err, targ, 0, false)?;
    Ok(matrix_multiply(g, out, err, inv.as_ref(), Some(&v2r_targ), None)?.into_new())
}

/// `MatrixPrint(stdout, m)` (`% 2.5f` elements).
fn print_matrix(g: &mut Globals, out: &mut dyn Write, err: &mut dyn Write, m: Option<&Matrix>) {
    let mut buf = Vec::new();
    matrix_print(
        g,
        Some(&mut buf as &mut dyn Write),
        &mut std::io::sink(),
        err,
        m,
        5,
    );
    let _ = out.write_all(&buf);
}

/// One target voxel's values sampled from the source at `(fcs, frs, fss)` (nearest voxel
/// `(ics, irs, iss)`) into `valvect`: trilinear for every frame at once, else frame by frame;
/// sinc samples frame 0 for every frame. Another method prints `ERROR: <who>: interpolation
/// method <m> unknown` and ends the program (`exit(1)`).
#[allow(clippy::too_many_arguments)]
fn sample_voxel(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    (fcs, frs, fss): (f32, f32, f32),
    (ics, irs, iss): (i32, i32, i32),
    interp: i32,
    sinchw: i32,
    bspline: Option<&MriBspline>,
    valvect: &mut [f32],
    who: &str,
    cache: &mut SincWeights,
) -> Result<(), Fatal> {
    let (x, y, z) = (f64::from(fcs), f64::from(frs), f64::from(fss));
    if interp == SAMPLE_TRILINEAR {
        sample_seq_volume(g, err, src, x, y, z, valvect, 0, src.nframes - 1)?;
        return Ok(());
    }
    for f in 0..src.nframes {
        valvect[f as usize] = match interp {
            SAMPLE_NEAREST => mri_get_vox_val(g, err, src, ics, irs, iss, f, 0)?,
            SAMPLE_CUBIC_BSPLINE => {
                let b = bspline.expect("the source's B-spline");
                let mut rval = 0.0f64;
                mri_sample_bspline(g, out, err, b, x, y, z, f, &mut rval)?;
                rval as f32
            }
            SAMPLE_SINC => {
                let mut rval = 0.0f64;
                sinc_sample_volume_cached(g, err, src, (x, y, z), sinchw, &mut rval, cache)?;
                rval as f32
            }
            _ => {
                let _ = writeln!(out, "ERROR: {who}: interpolation method {interp} unknown");
                return Err(Fatal::Exit(1));
            }
        };
    }
    Ok(())
}

/// `MRIvol2Vol(src, targ, Vt2s, InterpCode, param)`: each target voxel (columns outermost) gets
/// the source sampled at its point (module documentation): `SAMPLE_NEAREST` the nearest voxel's
/// frames, `SAMPLE_TRILINEAR` `MRIsampleSeqVolume`'s, `SAMPLE_SINC` `MRIsincSampleVolume` with
/// half-width `nint(param)` (frame 0, for every frame), stored with `MRIsetVoxVal`; the values a
/// voxel's sampler did not write are the previous voxel's (0 before any). `Vt2s` `None`: computed
/// from the two volumes' scanner voxel-to-RAS matrices. Different frame counts print `ERROR:
/// MRIvol2vol: source and target have different number of frames` and return 1; else 0. With
/// `Gdiag_no > 0` the matrix is printed first (`MRIvol2Vol: Vt2s Matrix (<computed>)`).
#[allow(clippy::too_many_arguments)]
pub fn mri_vol2vol(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    targ: &mut Mri,
    vt2s: Option<&Matrix>,
    interp: i32,
    param: f32,
) -> Result<i32, Fatal> {
    let thin = src.vg.width == 1 || src.vg.height == 1 || src.vg.depth == 1;
    let nintf = |g: &mut Globals, x: f32| {
        if thin {
            nint2(g, f64::from(x))
        } else {
            nint(g, f64::from(x))
        }
    };
    if src.nframes != targ.nframes {
        let _ = writeln!(
            out,
            "ERROR: MRIvol2vol: source and target have different number of frames"
        );
        return Ok(1);
    }
    let computed;
    let (m, free) = match vt2s {
        Some(m) => (Some(m), 0),
        None => {
            computed = vox2vox(g, out, err, &src.vg, &targ.vg)?;
            (computed.as_ref(), 1)
        }
    };
    if g.gdiag_no > 0 {
        let _ = writeln!(out, "MRIvol2Vol: Vt2s Matrix ({free})");
        print_matrix(g, out, err, m);
    }
    let sinchw = nint(g, f64::from(param));
    let bspline = if interp == SAMPLE_CUBIC_BSPLINE {
        Some(mri_to_bspline(g, out, err, src, None, 3)?)
    } else {
        None
    };
    let mut valvect = vec![0.0f32; src.nframes.max(0) as usize];
    let Some(m) = m else {
        return no_matrix(g, err, "MRIvol2Vol");
    };
    let rows = rows_of(m);
    if let Some(rows) = &rows {
        let call = Vol2VolCall {
            src,
            rows,
            thin,
            interp,
            sinchw,
            bspline: bspline.as_ref(),
        };
        if vol2vol_threads(g, &call, targ) {
            return Ok(0);
        }
    }
    let rowf = |r: i32, ct: i32, rt: i32, st: i32, sum: Sum| match &rows {
        Some(e) => row_of(&e[r as usize - 1], ct, rt, st, sum),
        None => row(m, r, ct, rt, st, sum),
    };
    let plain = PlainVoxels::of(targ);
    let mut cache = SincWeights::default();
    for ct in 0..targ.vg.width {
        for rt in 0..targ.vg.height {
            for st in 0..targ.vg.depth {
                let fcs = rowf(1, ct, rt, st, Sum::P12P3);
                let ics = nintf(g, fcs);
                if ics < 0 || ics >= src.vg.width {
                    continue;
                }
                let frs = rowf(2, ct, rt, st, Sum::P12P3);
                let irs = nintf(g, frs);
                if irs < 0 || irs >= src.vg.height {
                    continue;
                }
                let fss = rowf(3, ct, rt, st, Sum::P3P21);
                let iss = nintf(g, fss);
                if iss < 0 || iss >= src.vg.depth {
                    continue;
                }
                sample_voxel(
                    g,
                    out,
                    err,
                    src,
                    (fcs, frs, fss),
                    (ics, irs, iss),
                    interp,
                    sinchw,
                    bspline.as_ref(),
                    &mut valvect,
                    "MRIvol2vol",
                    &mut cache,
                )?;
                for f in 0..src.nframes {
                    let v = valvect[f as usize];
                    if !plain
                        .as_ref()
                        .is_some_and(|p| set_plain(g, targ, p, ct, rt, st, f, v))
                    {
                        mri_set_vox_val(g, err, targ, ct, rt, st, f, v, 0)?;
                    }
                }
            }
        }
    }
    Ok(0)
}

/// What [`mri_vol2vol`]'s voxels read: the source, the rows of `Vt2s`, `nint2` for a thin source,
/// the method, the sinc half-width and the B-spline.
struct Vol2VolCall<'a> {
    src: &'a Mri,
    rows: &'a [[f32; 4]; 3],
    thin: bool,
    interp: i32,
    sinchw: i32,
    bspline: Option<&'a MriBspline>,
}

/// [`mri_vol2vol`]'s voxels on `g.threads` threads (FreeSurfer's loop is OpenMP's, over the
/// target's columns, at `assume_reproducible`; relay 62 of track C): a target laid out as
/// `MRIalloc` makes it ([`rows::plain_elems`]: bytes, shorts, unsigned shorts, ints or floats),
/// its slices handed out in turn, each thread with a copy of the state writing the values it
/// samples (converted as `MRIsetVoxVal` converts them) into its slices' bytes. The one-thread
/// answer at any count: a voxel's value depends on its point alone once its sampler wrote every
/// frame, which it does unless it prints an error; so the first voxel with a message, a notice
/// or an error stops every thread and `false` sends the call to the serial loop, which then
/// writes every voxel the threads wrote (the same points pass the same tests) with its messages,
/// notices and FreeSurfer's carry-over of the previous voxel's values. `false` too, with nothing
/// written, for one thread, another target or an unknown method.
fn vol2vol_threads(g: &Globals, call: &Vol2VolCall, targ: &mut Mri) -> bool {
    let src = call.src;
    let (w, h, d) = (targ.vg.width, targ.vg.height, targ.vg.depth);
    let nf = src.nframes;
    let ty = targ.mtype;
    let threads = g.threads.min(usize::try_from(d).unwrap_or(0));
    let known_method = matches!(
        call.interp,
        SAMPLE_NEAREST | SAMPLE_TRILINEAR | SAMPLE_CUBIC_BSPLINE | SAMPLE_SINC
    );
    if threads < 2 || !known_method || nf < 1 || targ.nframes != nf {
        return false;
    }
    let Some((total, size)) = rows::plain_elems(targ).map(|(c, size)| (c.len(), size)) else {
        return false;
    };
    let plane = w as usize * h as usize * size;
    let Some(chunk) = targ.chunk.as_mut() else {
        return false;
    };
    // the plane of frame f of slice st is plane f d + st: each slice's frames to one thread
    let mut planes: Vec<Vec<&mut [u8]>> = (0..d).map(|_| Vec::new()).collect();
    for (i, p) in chunk[..total].chunks_mut(plane).enumerate() {
        planes[i % d as usize].push(p);
    }
    let queue = Mutex::new(planes.into_iter().enumerate());
    let state = format!("{g:?}");
    let stop = AtomicBool::new(false);
    let work = |mut gw: Globals| -> bool {
        let known = gw.notices.as_slice().len();
        let (mut out, mut err) = (Vec::<u8>::new(), Vec::<u8>::new());
        let mut valvect = vec![0.0f32; nf as usize];
        let mut cache = SincWeights::default();
        loop {
            if stop.load(Ordering::Relaxed) {
                return false;
            }
            let next = queue.lock().map(|mut q| q.next());
            let Ok(Some((st, mut fr))) = next else {
                break;
            };
            let st = st as i32;
            for rt in 0..h {
                for ct in 0..w {
                    let ok = vol2vol_voxel(
                        &mut gw,
                        &mut out,
                        &mut err,
                        call,
                        (ct, rt, st),
                        &mut valvect,
                        &mut cache,
                    );
                    let mut fine = ok.is_ok() && out.is_empty() && err.is_empty();
                    if fine && let Ok(true) = ok {
                        let i = (rt as usize * w as usize + ct as usize) * size;
                        for (p, &v) in fr.iter_mut().zip(&valvect) {
                            rows::store_as(&mut gw, ty, v, &mut p[i..i + size]);
                        }
                    }
                    fine &= gw.notices.as_slice().len() == known;
                    if !fine {
                        stop.store(true, Ordering::Relaxed);
                        return false;
                    }
                }
            }
        }
        format!("{gw:?}") == state
    };
    let done: Vec<bool> = std::thread::scope(|sc| {
        let work = &work;
        let hs: Vec<_> = (0..threads)
            .map(|_| {
                let gw = g.clone();
                sc.spawn(move || work(gw))
            })
            .collect();
        hs.into_iter()
            .map(|h| h.join().expect("a resampling thread"))
            .collect()
    });
    !stop.load(Ordering::Relaxed) && done.into_iter().all(|ok| ok)
}

/// One target voxel of [`mri_vol2vol`] on a thread: `Ok(true)` with its frames in `valvect`,
/// `Ok(false)` for a point whose nearest voxel is outside the source (the voxel left as it was).
fn vol2vol_voxel(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    call: &Vol2VolCall,
    (ct, rt, st): (i32, i32, i32),
    valvect: &mut [f32],
    cache: &mut SincWeights,
) -> Result<bool, Fatal> {
    let src = call.src;
    let nintf = |g: &mut Globals, x: f32| {
        if call.thin {
            nint2(g, f64::from(x))
        } else {
            nint(g, f64::from(x))
        }
    };
    let fcs = row_of(&call.rows[0], ct, rt, st, Sum::P12P3);
    let ics = nintf(g, fcs);
    if ics < 0 || ics >= src.vg.width {
        return Ok(false);
    }
    let frs = row_of(&call.rows[1], ct, rt, st, Sum::P12P3);
    let irs = nintf(g, frs);
    if irs < 0 || irs >= src.vg.height {
        return Ok(false);
    }
    let fss = row_of(&call.rows[2], ct, rt, st, Sum::P3P21);
    let iss = nintf(g, fss);
    if iss < 0 || iss >= src.vg.depth {
        return Ok(false);
    }
    sample_voxel(
        g,
        out,
        err,
        src,
        (fcs, frs, fss),
        (ics, irs, iss),
        call.interp,
        call.sinchw,
        call.bspline,
        valvect,
        "MRIvol2vol",
        cache,
    )?;
    Ok(true)
}

/// FreeSurfer dereferences a matrix its products failed to make (a crash): a port error.
fn no_matrix(g: &mut Globals, err: &mut dyn Write, what: &str) -> Result<i32, Fatal> {
    log::error_exit(
        g,
        err,
        ERROR_UNSUPPORTED,
        &format!("{what}: no voxel-to-voxel matrix (FreeSurfer crashes here)\n"),
    )?;
    Ok(1)
}

/// `MRIvol2VolTLKernel(src, targ, Vt2s)`: for each target voxel (columns outermost) whose nearest
/// source voxel (`nint`) lies in the source, the eight trilinear weights of its source point
/// (`MRItrilinKernel`) go into the TARGET's frames 0 to 7 (`MRIsetVoxVal`, as `float`s): the
/// caller passes an 8-frame target. A work volume (8 `float` frames, the target's header) is made
/// and dropped; the result is always `NULL` (here `Ok(())`). `Vt2s` `None`: as
/// [`mri_vol2vol`]'s.
pub fn mri_vol2vol_tl_kernel(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    targ: &mut Mri,
    vt2s: Option<&Matrix>,
) -> Result<(), Fatal> {
    let mut kernel = mri_alloc_sequence(
        g,
        out,
        err,
        targ.vg.width,
        targ.vg.height,
        targ.vg.depth,
        MRI_FLOAT,
        8,
    )?;
    mri_copy_header(g, out, err, targ, Some(&mut kernel))?;
    let computed;
    let m = match vt2s {
        Some(m) => Some(m),
        None => {
            computed = vox2vox(g, out, err, &src.vg, &targ.vg)?;
            computed.as_ref()
        }
    };
    let Some(m) = m else {
        no_matrix(g, err, "MRIvol2VolTLKernel")?;
        return Ok(());
    };
    for ct in 0..targ.vg.width {
        for rt in 0..targ.vg.height {
            for st in 0..targ.vg.depth {
                let fcs = row(m, 1, ct, rt, st, Sum::P12P3);
                let ics = nint(g, f64::from(fcs));
                if ics < 0 || ics >= src.vg.width {
                    continue;
                }
                let frs = row(m, 2, ct, rt, st, Sum::P3P12);
                let irs = nint(g, f64::from(frs));
                if irs < 0 || irs >= src.vg.height {
                    continue;
                }
                let fss = row(m, 3, ct, rt, st, Sum::P12P3);
                let iss = nint(g, f64::from(fss));
                if iss < 0 || iss >= src.vg.depth {
                    continue;
                }
                let k = trilin_kernel(src, f64::from(fcs), f64::from(frs), f64::from(fss));
                for (f, w) in k.iter().enumerate() {
                    mri_set_vox_val(g, err, targ, ct, rt, st, f as i32, *w as f32, 0)?;
                }
            }
        }
    }
    Ok(())
}

/// `MRIvol2VolVSM(src, targ, Vt2s, InterpCode, param, vsm, vsmlta, pedir)`: [`mri_vol2vol`]'s
/// sampling (always `nint`; the target voxel's point `Vt2s (ct, rt, st, 1)` by `MatrixMultiply`;
/// one value vector for the whole call) with a voxel-shift map `vsm` in the source's voxels:
/// where the point's four in-plane neighbours (`floor` of the column and row, and the next ones,
/// all inside the source) have shifts of magnitude at least `FLT_MIN`, the trilinear shift
/// (`MRIsampleSeqVolume` of `vsm`'s frame 0; 0 skips the voxel) times the sign of `pedir` moves
/// the point along axis `|pedir|` (1 column, 2 row, 3 slice), then `vsmlta`'s voxel-to-voxel
/// matrix (`MatrixMultiplyD`) maps it, and its nearest voxel must again lie in the source.
/// Messages: `ERROR: MRIvol2volVSM(): source and target have different number of frames` (1);
/// `ERROR: MRIvol2volVSM: pedir=<p>, must be +/-1, +/-2, +/-3` with a map, then `exit(1)`; with
/// `DIAG_VERBOSE`, `Using MRIvol2VolVSM` and `MRIvol2VolVSM interp=<i>, param=<p>, pedir=<d>`
/// first; with `Gdiag_no > 0` the matrix as [`mri_vol2vol`]. 0 otherwise. FS-482. A `vsmlta` of
/// another type is changed to voxel-to-voxel on a copy (`LTAchangeType`; [`mri_vol2vol_vsm_env`]
/// with an empty environment: the FSL type's conversion would read `FSLOUTPUTTYPE`).
#[allow(clippy::too_many_arguments)]
pub fn mri_vol2vol_vsm(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    targ: &mut Mri,
    vt2s: Option<&Matrix>,
    interp: i32,
    param: f32,
    vsm: Option<&Mri>,
    vsmlta: Option<&Lta>,
    pedir: i32,
) -> Result<i32, Fatal> {
    let env = Environment::default();
    mri_vol2vol_vsm_env(
        g, out, err, src, targ, vt2s, interp, param, vsm, vsmlta, pedir, &env,
    )
}

/// [`mri_vol2vol_vsm`] with the program's environment for `LTAchangeType` (track A's relay 53,
/// for `mri_vol2vol --vsm-reg`: FreeSurfer changes the transform's copy to voxel-to-voxel).
#[allow(clippy::too_many_arguments)]
pub fn mri_vol2vol_vsm_env(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    targ: &mut Mri,
    vt2s: Option<&Matrix>,
    interp: i32,
    param: f32,
    vsm: Option<&Mri>,
    vsmlta: Option<&Lta>,
    pedir: i32,
    env: &Environment,
) -> Result<i32, Fatal> {
    if g.gdiag & DIAG_VERBOSE != 0 {
        let _ = writeln!(out, "Using MRIvol2VolVSM");
        let p = larmorx_core::cfmt::g(f64::from(param), 6);
        let _ = writeln!(
            out,
            "MRIvol2VolVSM interp={interp}, param={p}, pedir={pedir}"
        );
    }
    if src.nframes != targ.nframes {
        let _ = writeln!(
            out,
            "ERROR: MRIvol2volVSM(): source and target have different number of frames"
        );
        return Ok(1);
    }
    let mut vsm_v2v = None;
    if vsm.is_some() {
        let ap = pedir.wrapping_abs();
        if ap != 1 && ap != 2 && ap != 3 {
            let _ = writeln!(
                out,
                "ERROR: MRIvol2volVSM: pedir={pedir}, must be +/-1, +/-2, +/-3"
            );
            return Err(Fatal::Exit(1));
        }
        if let Some(l) = vsmlta {
            let mut copy = lta_copy(g, out, err, l, None)?
                .into_new()
                .expect("LTAcopy makes a new transform");
            lta_change_type(g, out, err, env, &mut copy, LINEAR_VOX_TO_VOX)?;
            let m = copy.xforms.first().and_then(|x| x.m_l.as_ref());
            vsm_v2v = matrix_copy(g, out, err, m, None)?.into_new();
        }
    }
    let computed;
    let (m, free) = match vt2s {
        Some(m) => (Some(m), 0),
        None => {
            computed = vox2vox(g, out, err, &src.vg, &targ.vg)?;
            (computed.as_ref(), 1)
        }
    };
    if g.gdiag_no > 0 {
        let _ = writeln!(out, "MRIvol2Vol: Vt2s Matrix ({free})");
        print_matrix(g, out, err, m);
    }
    let sinchw = nint(g, f64::from(param));
    let mut valvect = vec![0.0f32; src.nframes.max(0) as usize];
    let mut cache = SincWeights::default();
    let bspline = if interp == SAMPLE_CUBIC_BSPLINE {
        Some(mri_to_bspline(g, out, err, src, None, 3)?)
    } else {
        None
    };
    let Some(m) = m else {
        return no_matrix(g, err, "MRIvol2VolVSM");
    };
    let mut crs_t = matrix_alloc(g, out, err, 4, 1, MATRIX_REAL)?.expect("a 4 x 1 vector");
    crs_t.set_relt(4, 1, 1.0);
    let mut crs_s = matrix_alloc(g, out, err, 4, 1, MATRIX_REAL)?.expect("a 4 x 1 vector");
    // the voxel shift: FreeSurfer's `float dvsm`, kept from voxel to voxel (None: never written)
    let mut dvsm: Option<f32> = None;
    let (w, h, d) = (src.vg.width, src.vg.height, src.vg.depth);
    let tiny = f64::from(f32::MIN_POSITIVE);
    for ct in 0..targ.vg.width {
        for rt in 0..targ.vg.height {
            for st in 0..targ.vg.depth {
                crs_t.set_relt(1, 1, ct as f32);
                crs_t.set_relt(2, 1, rt as f32);
                crs_t.set_relt(3, 1, st as f32);
                if matrix_multiply(g, out, err, Some(m), Some(&crs_t), Some(&mut crs_s))?.is_null()
                {
                    no_matrix(g, err, "MRIvol2VolVSM")?;
                    return Ok(1);
                }
                let (mut fcs, mut frs, mut fss) =
                    (crs_s.relt(1, 1), crs_s.relt(2, 1), crs_s.relt(3, 1));
                let mut ics = nint(g, f64::from(fcs));
                let mut irs = nint(g, f64::from(frs));
                let mut iss = nint(g, f64::from(fss));
                if ics < 0 || ics >= w || irs < 0 || irs >= h || iss < 0 || iss >= d {
                    continue;
                }
                if let Some(vsm) = vsm {
                    const WHAT: &str = "MRIvol2VolVSM";
                    let cvsm = int_of(g, WHAT, f64::from(fcs.floor()));
                    let rvsm = int_of(g, WHAT, f64::from(frs.floor()));
                    if cvsm < 0 || cvsm.wrapping_add(1) >= w {
                        continue;
                    }
                    if rvsm < 0 || rvsm.wrapping_add(1) >= h {
                        continue;
                    }
                    let mut skip = false;
                    for (c, r) in [
                        (cvsm, rvsm),
                        (cvsm + 1, rvsm),
                        (cvsm, rvsm + 1),
                        (cvsm + 1, rvsm + 1),
                    ] {
                        let v = mri_get_vox_val(g, err, vsm, c, r, iss, 0, 0)?;
                        if f64::from(v).abs() < tiny {
                            skip = true;
                            break;
                        }
                    }
                    if skip {
                        continue;
                    }
                    let mut one = [dvsm.unwrap_or(0.0)];
                    let (x, y, z) = (f64::from(fcs), f64::from(frs), f64::from(fss));
                    let written = sampled_type(vsm.mtype) || index_not_in_volume(vsm, x, y, z) == 1;
                    sample_seq_volume(
                        g,
                        err,
                        vsm,
                        f64::from(fcs),
                        f64::from(frs),
                        f64::from(fss),
                        &mut one,
                        0,
                        0,
                    )?;
                    if dvsm.is_none() && !written {
                        g.notices.add(
                            &FS_482,
                            "MRIvol2VolVSM uses a voxel shift its sampler never wrote (memory contents in FreeSurfer)",
                        );
                    }
                    if written || dvsm.is_some() {
                        dvsm = Some(one[0]);
                    }
                    let shift = one[0];
                    if shift == 0.0 {
                        continue;
                    }
                    let sign = if pedir < 0 { -1.0f32 } else { 1.0f32 };
                    let delta = mul(sign, shift);
                    match pedir.wrapping_abs() {
                        1 => fcs = add(fcs, delta),
                        2 => frs = add(frs, delta),
                        _ => fss = add(fss, delta),
                    }
                    if let Some(v2v) = vsm_v2v.as_ref() {
                        let mut p = Matrix::real(4, 1);
                        p.set_relt(1, 1, fcs);
                        p.set_relt(2, 1, frs);
                        p.set_relt(3, 1, fss);
                        p.set_relt(4, 1, 1.0);
                        let Some(q) =
                            matrix_multiply_d(g, out, err, Some(v2v), Some(&p), None)?.into_new()
                        else {
                            no_matrix(g, err, WHAT)?;
                            return Ok(1);
                        };
                        (fcs, frs, fss) = (q.relt(1, 1), q.relt(2, 1), q.relt(3, 1));
                    }
                    ics = nint(g, f64::from(fcs));
                    if ics < 0 || ics >= w {
                        continue;
                    }
                    irs = nint(g, f64::from(frs));
                    if irs < 0 || irs >= h {
                        continue;
                    }
                    iss = nint(g, f64::from(fss));
                    if iss < 0 || iss >= d {
                        continue;
                    }
                }
                sample_voxel(
                    g,
                    out,
                    err,
                    src,
                    (fcs, frs, fss),
                    (ics, irs, iss),
                    interp,
                    sinchw,
                    bspline.as_ref(),
                    &mut valvect,
                    "MRIvol2volVSM",
                    &mut cache,
                )?;
                for f in 0..src.nframes {
                    mri_set_vox_val(g, err, targ, ct, rt, st, f, valvect[f as usize], 0)?;
                }
            }
        }
    }
    Ok(0)
}

/// `MRIvol2VolDelta(mov, targ, Rt2s)`: a new 3-frame `float` volume with the target's extent and
/// header whose frames at each target voxel hold `tkRAS(targ) - Rt2s tkRAS(targ)` (the target's
/// tkregister RAS of the voxel minus its image under the RAS-to-RAS `Rt2s`; each product
/// `MatrixMultiply`'s, the difference in `float`). `Rt2s` `None`: `MRItkRegMtx(targ, mov)`.
pub fn mri_vol2vol_delta(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    mov: &Mri,
    targ: &Mri,
    rt2s: Option<&Matrix>,
) -> Result<Option<Mri>, Fatal> {
    let mut delta = mri_alloc_sequence(
        g,
        out,
        err,
        targ.vg.width,
        targ.vg.height,
        targ.vg.depth,
        MRI_FLOAT,
        3,
    )?;
    mri_copy_header(g, out, err, targ, Some(&mut delta))?;
    let computed;
    let r = match rt2s {
        Some(r) => r,
        None => {
            computed = tkreg_mtx(g, out, err, &targ.vg, &mov.vg, None)?;
            &computed
        }
    };
    let t_v2r = xfm_crs2xyz_tkreg(g, out, err, &targ.vg)?;
    let t_v2m = matrix_multiply(g, out, err, Some(r), Some(&t_v2r), None)?.into_new();
    let mut crs = matrix_alloc(g, out, err, 4, 1, MATRIX_REAL)?.expect("a 4 x 1 vector");
    crs.set_relt(4, 1, 1.0);
    let mut t_ras: Option<Matrix> = None;
    let mut m_ras: Option<Matrix> = None;
    for ct in 0..targ.vg.width {
        for rt in 0..targ.vg.height {
            for st in 0..targ.vg.depth {
                crs.set_relt(1, 1, ct as f32);
                crs.set_relt(2, 1, rt as f32);
                crs.set_relt(3, 1, st as f32);
                product_into(g, out, err, Some(&t_v2r), &crs, &mut t_ras)?;
                product_into(g, out, err, t_v2m.as_ref(), &crs, &mut m_ras)?;
                let (Some(a), Some(b)) = (t_ras.as_ref(), m_ras.as_ref()) else {
                    no_matrix(g, err, "MRIvol2VolDelta")?;
                    return Ok(None);
                };
                for k in 1..=3 {
                    let dv = sub(a.relt(k, 1), b.relt(k, 1));
                    mri_set_vox_val(g, err, &mut delta, ct, rt, st, k - 1, dv, 0)?;
                }
            }
        }
    }
    Ok(Some(delta))
}

/// `dst = MatrixMultiply(a, b, dst)`: a new product the first time, then into it.
fn product_into(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    a: Option<&Matrix>,
    b: &Matrix,
    dst: &mut Option<Matrix>,
) -> Result<(), Fatal> {
    match dst.as_mut() {
        Some(d) => {
            if matrix_multiply(g, out, err, a, Some(b), Some(d))?.is_null() {
                *dst = None;
            }
        }
        None => *dst = matrix_multiply(g, out, err, a, Some(b), None)?.into_new(),
    }
    Ok(())
}

/// `TransformRegDat2LTA(targ, mov, R)` (`transform.cpp`, 3.1-40, taken early): a one-transform
/// `LINEAR_VOX_TO_VOX` LTA from the target's voxels to the moving volume's, `inv(Tmov) R Ttarg`
/// (`MatrixMultiply` twice, left to right), its source geometry the target's and its destination
/// the moving volume's. `R` `None`: the identity between the scanner voxel-to-RAS matrices;
/// given: between the tkregister ones. `None` when a product fails (FreeSurfer then copies a
/// `NULL` matrix: a crash).
pub fn transform_reg_dat2_lta(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    targ: &VolGeom,
    mov: &VolGeom,
    r: Option<&Matrix>,
) -> Result<Option<Lta>, Fatal> {
    let identity;
    let (t_targ, t_mov, r) = match r {
        None => {
            let a = xfm_crs2xyz(g, out, err, targ, 0, false)?;
            let b = xfm_crs2xyz(g, out, err, mov, 0, false)?;
            identity = matrix_identity(g, out, err, 4, None)?
                .into_new()
                .expect("a 4 x 4 identity");
            (a, b, &identity)
        }
        Some(r) => (
            xfm_crs2xyz_tkreg(g, out, err, targ)?,
            xfm_crs2xyz_tkreg(g, out, err, mov)?,
            r,
        ),
    };
    let inv = matrix_inverse(g, out, err, Some(&t_mov), None)?.into_new();
    let Some(v1) = matrix_multiply(g, out, err, inv.as_ref(), Some(r), None)?.into_new() else {
        return Ok(None);
    };
    let Some(v2v) = matrix_multiply(g, out, err, Some(&v1), Some(&t_targ), None)?.into_new() else {
        return Ok(None);
    };
    let mut lta = lta_alloc(g, out, err, 1, None)?;
    lta.ltype = LINEAR_VOX_TO_VOX;
    let x = &mut lta.xforms[0];
    x.ltype = LINEAR_VOX_TO_VOX;
    get_vol_geom(targ, &mut x.src);
    get_vol_geom(mov, &mut x.dst);
    x.m_l = matrix_copy(g, out, err, Some(&v2v), None)?.into_new();
    Ok(Some(lta))
}

/// `MRImaskAndUpsample(src, mask, UpsampleFactor, nPad, DoConserve, &src2out)`: the bounding box
/// of the mask's (else the source's) nonzero voxels of frame 0, padded by `nPad`
/// (`REGIONgetBoundingBox`), cut out of the source (`MRIextractRegion`; `None` when that fails),
/// upsampled by the factor when it is above 1 (`MRIupsampleNConserve` with `DoConserve`, else
/// `MRIupsampleN`), and the voxel-to-voxel LTA from the source to the result
/// (`TransformRegDat2LTA(src, result, NULL)`). With `Gdiag_no > 0`, ` mask-and-upsample bounding
/// box <ratio> ` and the box (`REGIONprint`) on standard output first.
#[allow(clippy::too_many_arguments)]
pub fn mri_mask_and_upsample(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    src: &mut Mri,
    mask: Option<&Mri>,
    upsample: i32,
    npad: i32,
    conserve: bool,
) -> Result<Option<(Mri, Option<Lta>)>, Fatal> {
    let region = match mask {
        Some(m) => region_get_bounding_box(g, err, m, npad)?,
        None => region_get_bounding_box(g, err, src, npad)?,
    };
    if g.gdiag_no > 0 {
        let n = (src.vg.width as f32) * (src.vg.height as f32) * (src.vg.depth as f32);
        let v = region.dx.wrapping_mul(region.dy).wrapping_mul(region.dz) as f32;
        let ratio = n / v;
        let _ = write!(
            out,
            " mask-and-upsample bounding box {} ",
            larmorx_core::cfmt::g(f64::from(ratio), 6)
        );
        region_print(out, &region);
    }
    let Some(mut srcmask) = mri_extract_region(g, out, err, src, None, Some(&region))?.into_new()
    else {
        return Ok(None);
    };
    let srcus = if upsample > 1 {
        let r = if conserve {
            mri_upsample_n_conserve(g, out, err, env, &mut srcmask, None, upsample)?
        } else {
            mri_upsample_n(g, out, err, &srcmask, None, upsample)?
        };
        match r.into_new() {
            Some(m) => m,
            None => {
                log::error_exit(
                    g,
                    err,
                    ERROR_UNSUPPORTED,
                    "MRImaskAndUpsample: no upsampled volume (FreeSurfer crashes here)\n",
                )?;
                return Ok(None);
            }
        }
    } else {
        srcmask
    };
    let lta = transform_reg_dat2_lta(g, out, err, &src.vg, &srcus.vg, None)?;
    Ok(Some((srcus, lta)))
}

/// `MRIvol2VolTkRegVSM(mov, targ, Rtkreg, InterpCode, param, vsm, vsmlta, pedir)`:
/// [`mri_vol2vol_vsm`] with the vox2vox `inv(Tmov) Rtkreg Ttarg` (`T` the tkregister vox2ras of
/// each; `MatrixMultiply`), or none without a registration.
#[allow(clippy::too_many_arguments)]
pub fn mri_vol2vol_tkreg_vsm(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    mov: &Mri,
    targ: &mut Mri,
    rtkreg: Option<&Matrix>,
    interp: i32,
    param: f32,
    vsm: Option<&Mri>,
    vsmlta: Option<&Lta>,
    pedir: i32,
) -> Result<i32, Fatal> {
    let vox2vox = match rtkreg {
        Some(r) => {
            let tmov = xfm_crs2xyz_tkreg(g, out, err, &mov.vg)?;
            let inv_tmov = matrix_inverse(g, out, err, Some(&tmov), None)?.into_new();
            let ttarg = xfm_crs2xyz_tkreg(g, out, err, &targ.vg)?;
            let mut v = matrix_multiply(g, out, err, inv_tmov.as_ref(), Some(r), None)?.into_new();
            // MatrixMultiply(vox2vox, Ttarg, vox2vox): FreeSurfer copies the input it writes into
            match v.as_mut() {
                Some(m) => {
                    let c = m.clone();
                    matrix_multiply(g, out, err, Some(&c), Some(&ttarg), Some(m))?;
                }
                None => {
                    matrix_multiply(g, out, err, None, Some(&ttarg), None)?;
                }
            }
            v
        }
        None => None,
    };
    mri_vol2vol_vsm(
        g,
        out,
        err,
        mov,
        targ,
        vox2vox.as_ref(),
        interp,
        param,
        vsm,
        vsmlta,
        pedir,
    )
}

/// `(double)` of a `float` as `cvtss2sd` makes it (a signalling NaN quieted).
fn widen(x: f32) -> f64 {
    if x.is_nan() {
        f64::from(f32::from_bits(x.to_bits() | 0x0040_0000))
    } else {
        f64::from(x)
    }
}

/// A `double` stored in a `float` (`cvtsd2ss`): rounded to nearest; a NaN keeps its sign and the
/// top 22 bits of its payload, quieted.
fn narrow(x: f64) -> f32 {
    if x.is_nan() {
        let b = x.to_bits();
        f32::from_bits(
            (((b >> 32) as u32) & 0x8000_0000) | 0x7fc0_0000 | (((b >> 29) as u32) & 0x003f_ffff),
        )
    } else {
        x as f32
    }
}

/// FS-504: `MRImaskAndUpsample` returned no volume (or no transform), whose transform FreeSurfer
/// then reads: an error in both modes.
fn no_upsampled(g: &mut Globals, err: &mut dyn Write) -> Result<Ret<Mri>, Fatal> {
    g.notices.add(
        &FS_504,
        "MRIvol2VolFill: no transform array (MRImaskAndUpsample gave none; FreeSurfer reads memory it does not own)",
    );
    log::error_exit(
        g,
        err,
        ERROR_BADPARM,
        "MRIvol2VolFill: no transform array (FreeSurfer reads memory it does not own here)\n",
    )?;
    Ok(Ret::Null)
}

/// `MRIvol2VolFill(src, mask, lta, UpsampleFactor, DoConserve, outfill)`: every source voxel
/// mapped to its nearest target voxel (`nint` of `v2v (c, r, s, 1)`, `MatrixMultiply` in
/// `float`), the voxels that land in one summed (`DoConserve`) or averaged (the sum divided by the
/// count); target voxels no source voxel reaches stay 0. The LTA must have at most one transform
/// (else `ERROR: MRIvol2VolFill(): LTA can only have one xform` on standard output and `Null`) and
/// the source must be its source or its destination (else `ERROR: MRIvol2VolFill(): src MRI is
/// neither source nor target in LTA`); a copy of it is changed to `LINEAR_VOX_TO_VOX` and its
/// voxel-to-voxel matrix is used, inverted when the source is not its source. The target's grid is
/// that end's geometry. With `UpsampleFactor > 0` the source is first cut to its (or the mask's)
/// bounding box padded by 2 and upsampled ([`mri_mask_and_upsample`]), the matrix composed with the
/// inverse of that step's. The output is a new `float` volume of the target's grid with the
/// source's frames, TR, TE, TI and flip angle, or the caller's (cleared first). With `Gdiag_no > 0`
/// `MRIvol2VolFill(): USF=<n>, DoConserve=<n>` and `MRIvol2VolFill(): not using inverse` (or `using
/// inverse`) on standard output. Each sum is `vout + vsrc` in `double` (the official build's
/// operands), each average `vout / nhits`. FS-504.
#[allow(clippy::too_many_arguments)]
pub fn mri_vol2vol_fill(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    src: &mut Mri,
    mask: Option<&Mri>,
    lta: &Lta,
    upsample: i32,
    conserve: i32,
    outfill: Option<&mut Mri>,
) -> Result<Ret<Mri>, Fatal> {
    if lta.num_xforms > 1 {
        let _ = writeln!(out, "ERROR: MRIvol2VolFill(): LTA can only have one xform");
        return Ok(Ret::Null);
    }
    if lta_mri_is_source(g, err, lta, src)? == 0 && lta_mri_is_target(g, err, lta, src)? == 0 {
        let _ = writeln!(
            out,
            "ERROR: MRIvol2VolFill(): src MRI is neither source nor target in LTA"
        );
        return Ok(Ret::Null);
    }
    if lta.num_xforms <= 0 {
        // LTAmriIsSource ended the program (FS-504)
        return Ok(Ret::Null);
    }
    if g.gdiag_no > 0 {
        let _ = writeln!(
            out,
            "MRIvol2VolFill(): USF={upsample}, DoConserve={conserve}"
        );
    }
    let Some(mut ltatmp) = lta_copy(g, out, err, lta, None)?.into_new() else {
        return no_upsampled(g, err);
    };
    if ltatmp.ltype != LINEAR_VOX_TO_VOX {
        lta_change_type(g, out, err, env, &mut ltatmp, LINEAR_VOX_TO_VOX)?;
    }
    // the last transform of the caller's LTA (one here)
    let last = (lta.num_xforms - 1) as usize;
    let mut vgtarg = VolGeom::default();
    let mut v2v = if lta_mri_is_source(g, err, &ltatmp, src)? != 0 {
        if g.gdiag_no > 0 {
            let _ = writeln!(out, "MRIvol2VolFill(): not using inverse");
        }
        vgtarg.assign(g, &ltatmp.xforms[last].dst);
        ltatmp.xforms[0].m_l.clone()
    } else {
        if g.gdiag_no > 0 {
            let _ = writeln!(out, "MRIvol2VolFill(): using inverse");
        }
        lta_fill_inverse(g, out, err, &mut ltatmp)?;
        vgtarg.assign(g, &ltatmp.inv_xforms[last].dst);
        ltatmp.inv_xforms[0].m_l.clone()
    };
    let mut srcmus_own: Option<Mri> = None;
    if upsample > 0 {
        let Some((mu, l)) =
            mri_mask_and_upsample(g, out, err, env, src, mask, upsample, 2, conserve != 0)?
        else {
            return no_upsampled(g, err);
        };
        let Some(l) = l else {
            return no_upsampled(g, err);
        };
        let vmusinv = matrix_inverse(g, out, err, l.xforms[0].m_l.as_ref(), None)?.into_new();
        // v2v = MatrixMultiply(v2v, vmusinv, v2v): into its own first operand
        match v2v.as_mut() {
            Some(m) => {
                let c = m.clone();
                if matrix_multiply(g, out, err, Some(&c), vmusinv.as_ref(), Some(m))?.is_null() {
                    v2v = None;
                }
            }
            None => {
                v2v = matrix_multiply(g, out, err, None, vmusinv.as_ref(), None)?.into_new();
            }
        }
        srcmus_own = Some(mu);
    }
    let src: &Mri = src;
    let srcmus: &Mri = srcmus_own.as_ref().unwrap_or(src);
    let mut fresh = None;
    let o: &mut Mri = match outfill {
        Some(d) => d,
        None => {
            let mut m = mri_alloc_sequence(
                g,
                out,
                err,
                vgtarg.width,
                vgtarg.height,
                vgtarg.depth,
                MRI_FLOAT,
                src.nframes,
            )?;
            use_vol_geom_to_mri(g, out, err, &vgtarg, &mut m.vg)?;
            m.tr = src.tr;
            m.te = src.te;
            m.flip_angle = src.flip_angle;
            m.ti = src.ti;
            fresh.insert(m)
        }
    };
    mri_clear(g, err, o)?;
    let mut hitmap = if conserve == 0 {
        // the number of source voxels in each target voxel
        let mut h = mri_alloc_sequence(
            g,
            out,
            err,
            vgtarg.width,
            vgtarg.height,
            vgtarg.depth,
            MRI_FLOAT,
            1,
        )?;
        use_vol_geom_to_mri(g, out, err, &vgtarg, &mut h.vg)?;
        Some(h)
    } else {
        None
    };
    let mut crssrc = Matrix::real(4, 1);
    crssrc.set_relt(4, 1, 1.0);
    let mut crstarg = Matrix::real(4, 1);
    for c in 0..srcmus.vg.width {
        for r in 0..srcmus.vg.height {
            for s in 0..srcmus.vg.depth {
                crssrc.set_relt(1, 1, c as f32);
                crssrc.set_relt(2, 1, r as f32);
                crssrc.set_relt(3, 1, s as f32);
                if matrix_multiply(g, out, err, v2v.as_ref(), Some(&crssrc), Some(&mut crstarg))?
                    .is_null()
                {
                    // FreeSurfer reads the NULL result: unreachable with LTA matrices
                    return no_upsampled(g, err);
                }
                let ct = nint(g, f64::from(crstarg.relt(1, 1)));
                let rt = nint(g, f64::from(crstarg.relt(2, 1)));
                let st = nint(g, f64::from(crstarg.relt(3, 1)));
                if ct < 0 || ct >= vgtarg.width {
                    continue;
                }
                if rt < 0 || rt >= vgtarg.height {
                    continue;
                }
                if st < 0 || st >= vgtarg.depth {
                    continue;
                }
                if let Some(h) = hitmap.as_mut() {
                    let nhits = mri_get_vox_val(g, err, h, ct, rt, st, 0, 0)? as i32;
                    mri_set_vox_val(g, err, h, ct, rt, st, 0, (nhits + 1) as f32, 0)?;
                }
                for f in 0..src.nframes {
                    let vsrc = mri_get_vox_val(g, err, srcmus, c, r, s, f, 0)?;
                    let vout = mri_get_vox_val(g, err, o, ct, rt, st, f, 0)?;
                    let v = narrow(add64(widen(vout), widen(vsrc)));
                    mri_set_vox_val(g, err, o, ct, rt, st, f, v, 0)?;
                }
            }
        }
    }
    if let Some(h) = hitmap.as_ref() {
        for ct in 0..vgtarg.width {
            for rt in 0..vgtarg.height {
                for st in 0..vgtarg.depth {
                    let nhits = mri_get_vox_val(g, err, h, ct, rt, st, 0, 0)? as i32;
                    if nhits == 0 {
                        continue;
                    }
                    for f in 0..src.nframes {
                        let vout = mri_get_vox_val(g, err, o, ct, rt, st, f, 0)?;
                        let v = narrow(div64(widen(vout), f64::from(nhits)));
                        mri_set_vox_val(g, err, o, ct, rt, st, f, v, 0)?;
                    }
                }
            }
        }
    }
    Ok(match fresh {
        Some(m) => Ret::New(m),
        None => Ret::Given,
    })
}

#[cfg(test)]
mod thread_tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_mri::mri::{
        MRI_INT, MRI_LONG, MRI_RGB, MRI_SHORT, MRI_UCHAR, MRI_USHRT,
    };

    fn lcg(seed: u64) -> impl FnMut() -> u64 {
        let mut x = seed;
        move || {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            x >> 33
        }
    }

    /// `MRIvol2Vol` on 2, 3, 5 and 8 threads gives one thread's voxels (those the loop skips
    /// left as they were), return value, messages and notices: sources of every sampled type,
    /// a 64-bit one (FS-298's notice), an RGB one (the samplers refuse it: an error per voxel
    /// and the carry-over), targets of bytes, shorts, unsigned shorts, ints, floats and 64-bit
    /// integers, NaNs and infinities in float sources (built from their bits: the integer
    /// targets' `nint` notices), nearest, trilinear, cubic B-spline, sinc and an unknown method
    /// (its exit), one and two frames, a thin source (`nint2`), oblique and axis-aligned
    /// matrices, one with a NaN element, both modes (relay 62 of track C).
    #[test]
    fn the_threaded_vol2vol_gives_one_threads_voxels() {
        let mut next = lcg(0x7632_7600);
        let src_types = [
            MRI_UCHAR, MRI_SHORT, MRI_USHRT, MRI_INT, MRI_LONG, MRI_FLOAT, MRI_RGB,
        ];
        let targ_types = [
            MRI_FLOAT, MRI_UCHAR, MRI_SHORT, MRI_USHRT, MRI_INT, MRI_LONG,
        ];
        let interps = [
            SAMPLE_NEAREST,
            SAMPLE_TRILINEAR,
            SAMPLE_CUBIC_BSPLINE,
            SAMPLE_SINC,
            7,
        ];
        let (mut cases, mut threaded) = (0, 0);
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for (si, &sty) in src_types.iter().enumerate() {
                for (ii, &interp) in interps.iter().enumerate() {
                    for nf in [1, 2] {
                        let k = cases;
                        let tty = targ_types[(si + ii + nf as usize + k) % targ_types.len()];
                        let thin = k % 5 == 3;
                        let (sw, sh, sd) = if thin { (7, 6, 1) } else { (7, 6, 5) };
                        let (tw, th, td) = (6, 5, 7);
                        let mut g0 = Globals::new(mode);
                        let (mut o, mut e) = (Vec::new(), Vec::new());
                        let mut src =
                            mri_alloc_sequence(&mut g0, &mut o, &mut e, sw, sh, sd, sty, nf)
                                .unwrap();
                        let small_long = k % 2 == 0;
                        let bytes = src.chunk.as_mut().unwrap();
                        match sty {
                            MRI_FLOAT => {
                                for c in bytes.chunks_mut(4) {
                                    let r = next();
                                    let bits: u32 = match r % 23 {
                                        0 => 0x7fc0_1234,
                                        1 => 0xff80_0000,
                                        2 => 0x7fa0_0001,
                                        _ => ((r % 4000) as f32 - 500.0).to_bits(),
                                    };
                                    c.copy_from_slice(&bits.to_le_bytes());
                                }
                            }
                            MRI_LONG if small_long => {
                                for c in bytes.chunks_mut(8) {
                                    let v = (next() % 3000) as i64 - 1000;
                                    c.copy_from_slice(&v.to_le_bytes());
                                }
                            }
                            _ => {
                                for b in bytes.iter_mut() {
                                    *b = next() as u8;
                                }
                            }
                        }
                        let mut m = Matrix::real(4, 4);
                        let aligned = k % 3 == 0;
                        for r in 1..=4 {
                            for c in 1..=4 {
                                let v = if r == 4 {
                                    if c == 4 { 1.0 } else { 0.0 }
                                } else if c == 4 {
                                    (next() % 300) as f32 / 100.0 - 1.0
                                } else if aligned {
                                    if (r + k as i32) % 3 + 1 == c {
                                        1.0
                                    } else {
                                        0.0
                                    }
                                } else if r == c {
                                    0.8 + (next() % 40) as f32 / 100.0
                                } else {
                                    (next() % 60) as f32 / 100.0 - 0.3
                                };
                                m.set_relt(r, c, v);
                            }
                        }
                        if k % 11 == 7 {
                            m.set_relt(2, 3, f32::from_bits(0x7fc0_0042));
                        }
                        let fill: Vec<u8> =
                            (0..tw * th * td * nf * 8).map(|_| next() as u8).collect();
                        let run = |threads: usize| {
                            let mut g = Globals::new(mode);
                            g.threads = threads;
                            let (mut o, mut e) = (Vec::new(), Vec::new());
                            let mut t =
                                mri_alloc_sequence(&mut g, &mut o, &mut e, tw, th, td, tty, nf)
                                    .unwrap();
                            let n = t.chunk.as_ref().unwrap().len();
                            t.chunk.as_mut().unwrap().copy_from_slice(&fill[..n]);
                            let r = mri_vol2vol(
                                &mut g,
                                &mut o,
                                &mut e,
                                &src,
                                &mut t,
                                Some(&m),
                                interp,
                                3.0,
                            );
                            let r = match r {
                                Ok(v) => format!("Ok({v})"),
                                Err(f) => format!("{f:?}"),
                            };
                            (r, t.chunk, o, e, g.notices.as_slice().to_vec())
                        };
                        let one = run(1);
                        for t in [2, 3, 5, 8] {
                            assert_eq!(
                                one,
                                run(t),
                                "{mode:?}, source type {sty}, target type {tty}, method {interp}, {nf} frames, case {k}, {t} threads"
                            );
                        }
                        // whether the threads wrote the voxels themselves (no message, notice or
                        // error on the way)
                        let mut g = Globals::new(mode);
                        g.threads = 4;
                        let (mut o, mut e) = (Vec::new(), Vec::new());
                        let mut t = mri_alloc_sequence(&mut g, &mut o, &mut e, tw, th, td, tty, nf)
                            .unwrap();
                        let bspline = (interp == SAMPLE_CUBIC_BSPLINE).then(|| {
                            mri_to_bspline(&mut g, &mut o, &mut e, &src, None, 3).unwrap()
                        });
                        let rows = rows_of(&m).unwrap();
                        let call = Vol2VolCall {
                            src: &src,
                            rows: &rows,
                            thin,
                            interp,
                            sinchw: 3,
                            bspline: bspline.as_ref(),
                        };
                        threaded += usize::from(vol2vol_threads(&g, &call, &mut t));
                        cases += 1;
                    }
                }
            }
        }
        assert_eq!(cases, 140);
        assert!(threaded > 40, "{threaded} calls on threads");
    }
}
