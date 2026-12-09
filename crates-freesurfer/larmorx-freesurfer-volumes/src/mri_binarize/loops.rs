// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_binarize`'s two loops FreeSurfer runs on OpenMP's threads (`mri_binarize.cpp` 457-519, the
//! binarisation of a frame, and 642-656, the count of the final mask: each `#pragma omp parallel
//! for if_ROMP(assume_reproducible) reduction(+ : nhits)` over the columns, so on OpenMP's threads
//! in the official build), on larmorx's thread count ([`Globals::threads`]; relay 61 of track D,
//! the user's rule of 2026-11-30) with one thread's answer for any count.
//!
//! Each voxel of the loops is its own (its value from the input, the mask and the merge volume at
//! the same place) and the counts are sums, so the threads share out runs of whole slices: each
//! reads the volumes through [`FrameReader`]s and writes its slices of the output frame directly,
//! converting each value as [`mri_set_vox_val`] does ([`int_voxel_value`], [`uchar_voxel_value`])
//! on its own copy of the globals. Where that cannot give what one thread gives (a volume
//! `MRIgetVoxVal` reads otherwise, a read outside a volume, an output that is not one
//! contiguous `int` or `uchar` buffer) or a conversion notes a defect (FS-12: the order of the
//! threads' notices would pick another first detail), the frame is computed again on this thread
//! through `MRIgetVoxVal`/`MRIsetVoxVal`, as FreeSurfer's loop reads (every voxel of the frame is
//! written again, so nothing of the first attempt remains). So the output, the count and the
//! notices are one thread's for any thread count. FS-1018 (FreeSurfer's threads share the match
//! loop's counter) is not reproduced: every voxel is matched as one thread matches it.

use std::io::Write;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::mri::{MRI_INT, MRI_UCHAR, Mri};
use larmorx_freesurfer_mri::voxel::{
    FrameReader, int_voxel_value, mri_get_vox_val, mri_set_vox_val, uchar_voxel_value,
};

use super::options::Options;

/// What the binarisation reads: the input, the mask (frame 0) and the merge volume.
pub(super) struct Inputs<'a> {
    pub invol: &'a Mri,
    pub mask: Option<&'a Mri>,
    pub merge: Option<&'a Mri>,
}

/// Whether voxel (c, r, s) lies on an edge `--zero-edges` (and its variants) zero.
#[inline]
fn on_edge(o: &Options, (c, r, s): (i32, i32, i32), (w, h, d): (i32, i32, i32)) -> bool {
    (o.zero_col_edges && (c == 0 || c == w - 1))
        || (o.zero_row_edges && (r == 0 || r == h - 1))
        || (o.zero_slice_edges && (s == 0 || s == d - 1))
}

/// Whether the input's value `val` is binarised to `binval` (a match, or within the thresholds).
#[inline]
fn hits(o: &Options, val: f64) -> bool {
    if o.do_match {
        o.match_values
            .iter()
            .any(|&m| (val - f64::from(m)).abs() < 2.0 * f64::from(f32::MIN_POSITIVE))
    } else {
        !((o.min_set && val < o.min_thresh) || (o.max_set && val > o.max_thresh))
    }
}

/// The binarisation of input frame `f` into output frame `fo` (`frame - fstart`): its voxels
/// written, the voxels binarised to `binval` counted.
pub(super) fn binarize_frame(
    g: &mut Globals,
    err: &mut dyn Write,
    o: &Options,
    x: &Inputs<'_>,
    out: &mut Mri,
    f: i32,
    fo: i32,
) -> Result<i32, Fatal> {
    if let Some(n) = binarize_fast(g, o, x, out, f, fo) {
        return Ok(n);
    }
    binarize_serial(g, err, o, x, out, f, fo)
}

/// FreeSurfer's loop as one thread runs it: `MRIgetVoxVal` and `MRIsetVoxVal` per voxel, columns
/// outermost.
fn binarize_serial(
    g: &mut Globals,
    err: &mut dyn Write,
    o: &Options,
    x: &Inputs<'_>,
    out: &mut Mri,
    f: i32,
    fo: i32,
) -> Result<i32, Fatal> {
    let (w, h, d) = (x.invol.vg.width, x.invol.vg.height, x.invol.vg.depth);
    let bin_val = o.bin_val as f32;
    let mut nhits = 0i32;
    for c in 0..w {
        let mut mergeval = f64::from(o.bin_val_not);
        for rr in 0..h {
            for s in 0..d {
                if let Some(m) = x.merge {
                    mergeval = f64::from(mri_get_vox_val(g, err, m, c, rr, s, f, 0)?);
                }
                if on_edge(o, (c, rr, s), (w, h, d)) {
                    mri_set_vox_val(g, err, out, c, rr, s, fo, mergeval as f32, 0)?;
                    continue;
                }
                if let Some(m) = x.mask {
                    let maskval = f64::from(mri_get_vox_val(g, err, m, c, rr, s, 0, 0)?);
                    if maskval < o.mask_thresh {
                        mri_set_vox_val(g, err, out, c, rr, s, fo, mergeval as f32, 0)?;
                        continue;
                    }
                }
                let val = f64::from(mri_get_vox_val(g, err, x.invol, c, rr, s, f, 0)?);
                let v = if hits(o, val) {
                    nhits = nhits.wrapping_add(1);
                    bin_val
                } else {
                    mergeval as f32
                };
                mri_set_vox_val(g, err, out, c, rr, s, fo, v, 0)?;
            }
        }
    }
    Ok(nhits)
}

/// The output frame `fo`'s bytes when `out` is one contiguous `int` or `uchar` buffer (each
/// voxel's bytes at `(c + w (r + h s)) size`) holding the frame: (the bytes, the voxel's size).
fn frame_bytes(out: &mut Mri, fo: i32) -> Option<(&mut [u8], usize)> {
    let size = match out.mtype {
        MRI_INT => 4usize,
        MRI_UCHAR => 1,
        _ => return None,
    };
    let (w, h, d) = (out.vg.width, out.vg.height, out.vg.depth);
    if w <= 0 || h <= 0 || d <= 0 {
        return None;
    }
    let (wu, hu, du) = (w as u64, h as u64, d as u64);
    if out.vox_per_row != wu
        || Some(out.vox_per_slice) != wu.checked_mul(hu)
        || Some(out.vox_per_vol) != out.vox_per_slice.checked_mul(du)
    {
        return None;
    }
    let vol = usize::try_from(out.vox_per_vol).ok()?.checked_mul(size)?;
    let start = usize::try_from(fo).ok()?.checked_mul(vol)?;
    let body = out
        .chunk
        .as_mut()?
        .get_mut(start..start.checked_add(vol)?)?;
    Some((body, size))
}

/// The readers of the binarisation's voxels.
struct Readers<'a> {
    invol: FrameReader<'a>,
    mask: Option<FrameReader<'a>>,
    merge: Option<FrameReader<'a>>,
}

/// [`binarize_frame`] on [`Globals::threads`] threads, each a run of whole slices; `None` where
/// one thread's answer needs FreeSurfer's per-voxel functions (see the module).
fn binarize_fast(
    g: &Globals,
    o: &Options,
    x: &Inputs<'_>,
    out: &mut Mri,
    f: i32,
    fo: i32,
) -> Option<i32> {
    let rd = Readers {
        invol: x.invol.frame_reader(f)?,
        mask: match x.mask {
            Some(m) => Some(m.frame_reader(0)?),
            None => None,
        },
        merge: match x.merge {
            Some(m) => Some(m.frame_reader(f)?),
            None => None,
        },
    };
    let dims = (out.vg.width, out.vg.height, out.vg.depth);
    let (body, size) = frame_bytes(out, fo)?;
    let depth = dims.2 as usize;
    let plane = body.len() / depth;
    let nt = g.threads.clamp(1, depth);
    let rd = &rd;
    let known = g.notices.as_slice().len();
    // each thread its own copy of the globals (the conversions' notices)
    let work = move |mut tg: Globals, part: &mut [u8], s0: usize| -> Option<i32> {
        let n = bin_slices(&mut tg, o, rd, part, s0 as i32, size, dims)?;
        // a conversion that noted a defect: the notices' order is one thread's only serially
        (tg.notices.as_slice().len() == known).then_some(n)
    };
    let parts: Vec<Option<i32>> = if nt == 1 {
        vec![work(g.clone(), body, 0)]
    } else {
        std::thread::scope(|sc| {
            let mut rest = body;
            let mut at = 0usize;
            let mut handles = Vec::with_capacity(nt);
            for k in 0..nt {
                let end = (k + 1) * depth / nt;
                let (mine, tail) = rest.split_at_mut((end - at) * plane);
                rest = tail;
                let s0 = at;
                at = end;
                let tg = g.clone();
                handles.push(sc.spawn(move || work(tg, mine, s0)));
            }
            handles
                .into_iter()
                .map(|h| h.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
                .collect()
        })
    };
    let mut nhits = 0i32;
    for p in parts {
        nhits = nhits.wrapping_add(p?);
    }
    Some(nhits)
}

/// The binarisation of the slices `part` holds (the first being slice `s0`), each voxel as
/// [`binarize_serial`] computes and stores it; the count; `None` at a read outside a volume.
fn bin_slices(
    g: &mut Globals,
    o: &Options,
    rd: &Readers<'_>,
    part: &mut [u8],
    s0: i32,
    size: usize,
    (w, h, d): (i32, i32, i32),
) -> Option<i32> {
    let bin_val = o.bin_val as f32;
    let bin_val_not = f64::from(o.bin_val_not);
    let row = w as usize * size;
    let mut nhits = 0i32;
    for (k, plane) in part.chunks_exact_mut(row * h as usize).enumerate() {
        let s = s0 + k as i32;
        for (rr, line) in plane.chunks_exact_mut(row).enumerate() {
            let rr = rr as i32;
            for c in 0..w {
                let mergeval = match &rd.merge {
                    Some(m) => f64::from(m.get(c, rr, s)?),
                    None => bin_val_not,
                };
                let v = if on_edge(o, (c, rr, s), (w, h, d)) {
                    mergeval as f32
                } else if let Some(m) = &rd.mask
                    && f64::from(m.get(c, rr, s)?) < o.mask_thresh
                {
                    mergeval as f32
                } else if hits(o, f64::from(rd.invol.get(c, rr, s)?)) {
                    nhits = nhits.wrapping_add(1);
                    bin_val
                } else {
                    mergeval as f32
                };
                let at = c as usize * size;
                if size == 4 {
                    line[at..at + 4].copy_from_slice(&int_voxel_value(g, v).to_le_bytes());
                } else {
                    line[at] = uchar_voxel_value(g, v);
                }
            }
        }
    }
    Some(nhits)
}

/// The count of the final mask (`Found <n> voxels in final mask`): the voxels of frame 0 within
/// 0.00001 of `binval`, on [`Globals::threads`] threads (runs of whole slices, each count a sum).
pub(super) fn count_bin_val(
    g: &mut Globals,
    err: &mut dyn Write,
    out: &Mri,
    bin_val: f64,
) -> Result<i32, Fatal> {
    let (w, h, d) = (out.vg.width, out.vg.height, out.vg.depth);
    let near = |v: f32| (f64::from(v) - bin_val).abs() < 0.00001;
    if let Some(rd) = out.frame_reader(0)
        && w > 0
        && h > 0
        && d > 0
    {
        let depth = d as usize;
        let nt = g.threads.clamp(1, depth);
        let count = |s0: usize, s1: usize| -> Option<i32> {
            let mut n = 0i32;
            for s in s0 as i32..s1 as i32 {
                for rr in 0..h {
                    for c in 0..w {
                        n = n.wrapping_add(i32::from(near(rd.get(c, rr, s)?)));
                    }
                }
            }
            Some(n)
        };
        let parts: Vec<Option<i32>> = if nt == 1 {
            vec![count(0, depth)]
        } else {
            let count = &count;
            std::thread::scope(|sc| {
                let handles: Vec<_> = (0..nt)
                    .map(|k| sc.spawn(move || count(k * depth / nt, (k + 1) * depth / nt)))
                    .collect();
                handles
                    .into_iter()
                    .map(|h| h.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
                    .collect()
            })
        };
        if let Some(n) = parts
            .into_iter()
            .try_fold(0i32, |acc, p| p.map(|n| acc.wrapping_add(n)))
        {
            return Ok(n);
        }
    }
    let mut nhits = 0i32;
    for c in 0..w {
        for rr in 0..h {
            for s in 0..d {
                if near(mri_get_vox_val(g, err, out, c, rr, s, 0, 0)?) {
                    nhits = nhits.wrapping_add(1);
                }
            }
        }
    }
    Ok(nhits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_SHORT, mri_alloc_sequence};

    /// A volume of `mtype`, `dims`, `nf` frames, each voxel `f(c, r, s, frame)` stored through
    /// `MRIsetVoxVal` (a `float` NaN keeps its bits: no conversion).
    fn vol(
        mtype: i32,
        (w, h, d): (i32, i32, i32),
        nf: i32,
        f: impl Fn(i32, i32, i32, i32) -> f32,
    ) -> Mri {
        let mut g = Globals::new(UpstreamDefects::Reproduce);
        let (mut o, mut e) = (std::io::sink(), std::io::sink());
        let mut m =
            mri_alloc_sequence(&mut g, &mut o, &mut e, w, h, d, mtype, nf).expect("a volume");
        for fr in 0..nf {
            for s in 0..d {
                for r in 0..h {
                    for c in 0..w {
                        mri_set_vox_val(&mut g, &mut e, &mut m, c, r, s, fr, f(c, r, s, fr), 0)
                            .expect("set");
                    }
                }
            }
        }
        m
    }

    fn notices(g: &Globals) -> Vec<(&'static str, String)> {
        g.notices
            .as_slice()
            .iter()
            .map(|n| (n.defect.id, n.detail.clone()))
            .collect()
    }

    /// The label-like pattern of the inputs (integer arithmetic only).
    fn pat(c: i32, r: i32, s: i32, f: i32) -> i32 {
        (c * 7 + r * 13 + s * 29 + f * 3) % 11
    }

    /// Every combination of the loop's options and inputs, on odd extents and 1 to 8 and 13
    /// threads (more than the slices): the frame's bytes, the count and the notices equal to
    /// FreeSurfer's loop run serially; where no conversion notes a defect, the threads' path
    /// itself ran.
    #[test]
    fn the_threads_give_the_serial_loop_s_answer() {
        let dims = (7, 5, 9);
        let special = |c: i32, r: i32, s: i32| -> Option<f32> {
            // NaN at a small column late in memory order, values beyond `int` earlier in memory
            // order at larger columns: the first notice's detail tells the order
            match (c, r, s) {
                (1, 3, 7) => Some(f32::from_bits(0x7fc0_0000)),
                (5, 0, 0) => Some(f32::from_bits(0x4f32_d05e)),
                (6, 4, 1) => Some(f32::from_bits(0xd015_02f9)),
                _ => None,
            }
        };
        let inputs = [
            vol(MRI_UCHAR, dims, 2, |c, r, s, f| pat(c, r, s, f) as f32),
            vol(MRI_SHORT, dims, 2, |c, r, s, f| {
                (pat(c, r, s, f) - 4) as f32
            }),
            vol(MRI_INT, dims, 2, |c, r, s, f| pat(c, r, s, f) as f32),
            vol(MRI_FLOAT, dims, 2, |c, r, s, f| {
                special(c, r, s).unwrap_or((pat(c, r, s, f) as f32) * 0.5)
            }),
        ];
        let mask = vol(MRI_FLOAT, dims, 1, |c, r, s, _| {
            (pat(c, r, s, 1) % 4) as f32
        });
        let merge_plain = vol(MRI_INT, dims, 2, |c, r, s, f| (pat(c, r, s, f) * 3) as f32);
        let merge_special = vol(MRI_FLOAT, dims, 2, |c, r, s, f| {
            special(c, r, s).unwrap_or((pat(c, r, s, f) * 3) as f32)
        });
        let (mut cases, mut fast, mut noted) = (0, 0, 0);
        for (ii, invol) in inputs.iter().enumerate() {
            for out_type in [MRI_INT, MRI_UCHAR] {
                for (mi, mask) in [None, Some(&mask)].into_iter().enumerate() {
                    for merge in [None, Some(&merge_plain), Some(&merge_special)] {
                        for variant in 0..4 {
                            let mut o = Options::default();
                            match variant {
                                0 => {
                                    o.min_set = true;
                                    o.min_thresh = 3.0;
                                }
                                1 => {
                                    o.do_match = true;
                                    o.match_values = vec![2, 7];
                                    o.zero_col_edges = true;
                                }
                                2 => {
                                    o.min_set = true;
                                    o.max_set = true;
                                    o.min_thresh = 1.5;
                                    o.max_thresh = 6.0;
                                    o.zero_row_edges = true;
                                    o.zero_slice_edges = true;
                                    o.bin_val = 300;
                                    o.bin_val_not = -2;
                                }
                                _ => {
                                    o.max_set = true;
                                    o.max_thresh = 4.0;
                                    o.mask_thresh = 2.0;
                                }
                            }
                            let x = Inputs { invol, mask, merge };
                            for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
                                let mut sg = Globals::new(mode);
                                let (mut o1, mut e) = (std::io::sink(), Vec::new());
                                let mut want = mri_alloc_sequence(
                                    &mut sg, &mut o1, &mut e, 7, 5, 9, out_type, 2,
                                )
                                .expect("a volume");
                                let mut wn = [0i32; 2];
                                for f in 0..2 {
                                    wn[f as usize] =
                                        binarize_serial(&mut sg, &mut e, &o, &x, &mut want, f, f)
                                            .expect("the serial loop");
                                }
                                let wcount =
                                    count_bin_val(&mut sg, &mut e, &want, f64::from(o.bin_val))
                                        .expect("count");
                                for threads in [1, 2, 3, 4, 5, 8, 13] {
                                    let mut tg = Globals::new(mode);
                                    tg.threads = threads;
                                    let mut got = mri_alloc_sequence(
                                        &mut tg, &mut o1, &mut e, 7, 5, 9, out_type, 2,
                                    )
                                    .expect("a volume");
                                    let mut gn = [0i32; 2];
                                    for f in 0..2 {
                                        if binarize_fast(&tg, &o, &x, &mut got, f, f).is_some() {
                                            fast += 1;
                                        }
                                        gn[f as usize] =
                                            binarize_frame(&mut tg, &mut e, &o, &x, &mut got, f, f)
                                                .expect("the loop");
                                    }
                                    let gcount =
                                        count_bin_val(&mut tg, &mut e, &got, f64::from(o.bin_val))
                                            .expect("count");
                                    let what = format!(
                                        "input {ii}, out {out_type}, mask {mi}, variant {variant}, {mode:?}, {threads} threads"
                                    );
                                    assert_eq!(got.chunk, want.chunk, "{what}");
                                    assert_eq!((gn, gcount), (wn, wcount), "{what}");
                                    assert_eq!(notices(&tg), notices(&sg), "{what}");
                                    cases += 1;
                                }
                                noted += usize::from(!sg.notices.is_empty());
                            }
                        }
                    }
                }
            }
        }
        assert!(cases > 0 && fast > 0 && noted > 0, "{cases} {fast} {noted}");
    }

    /// The first notice's detail is the first voxel's in FreeSurfer's column order (the merge
    /// volume's NaN at column 1, slice 7; values beyond `int` at columns 5 and 6, slices 0 and 1).
    #[test]
    fn the_first_notice_is_the_first_column_s() {
        let dims = (7, 5, 9);
        let merge = vol(MRI_FLOAT, dims, 1, |c, r, s, _| match (c, r, s) {
            (1, 3, 7) => f32::from_bits(0x7fc0_0000),
            (5, 0, 0) => 3.0e9,
            (6, 4, 1) => -1.0e10,
            _ => 1.0,
        });
        let invol = vol(MRI_INT, dims, 1, |_, _, _, _| 0.0);
        let o = Options {
            min_set: true,
            min_thresh: 1.0,
            ..Options::default()
        };
        let x = Inputs {
            invol: &invol,
            mask: None,
            merge: Some(&merge),
        };
        for threads in [1, 2, 3, 8] {
            let mut g = Globals::new(UpstreamDefects::Fix);
            g.threads = threads;
            let (mut o1, mut e) = (std::io::sink(), Vec::new());
            let mut out =
                mri_alloc_sequence(&mut g, &mut o1, &mut e, 7, 5, 9, MRI_INT, 1).expect("a volume");
            binarize_frame(&mut g, &mut e, &o, &x, &mut out, 0, 0).expect("the loop");
            let n = notices(&g);
            assert_eq!(n.len(), 1, "{n:?}");
            assert_eq!(n[0].0, "FS-12");
            assert!(n[0].1.contains("NaN"), "{threads} threads: {}", n[0].1);
        }
    }
}
