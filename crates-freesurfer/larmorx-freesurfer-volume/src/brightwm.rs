// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIclipBrightWM` and `MRIfindBrightNonWM` (`utils/mrimorph.cpp`, `utils/mri2.cpp`), faster
//! (relay 81 of track D, for `mris_place_surface`, which runs both on one thread before every
//! placement): the same voxels, labels and messages as [`crate::labels::mri_clip_bright_wm`] and
//! [`crate::mri2ops::mri_find_bright_non_wm`], read straight from two volumes of bytes, the
//! dilations made from the voxels labelled so far instead of asking every voxel of a box for its
//! 27 neighbours. Any other volumes go to those functions.
//!
//! Why the labels are the same: each step of `MRIdilateThreshLabel` works on a copy, so a voxel is
//! labelled exactly when the threshold lets it and one of its neighbours (an index outside the
//! volume is the face's voxel, itself a neighbour) was labelled before the step; neither the box
//! the step searches nor its growth leaves such a voxel out, and a voxel the threshold refused once
//! is refused by every later step.

use std::io::Write;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri};

use crate::arith::{Pair, mri_clone, plain_voxels};
use crate::labels::mri_clip_bright_wm;
use crate::mri2ops::{BRIGHT_BORDER_LABEL, BRIGHT_LABEL, mri_find_bright_non_wm};
use crate::mriset::{mri_close, tables_clamp};

/// `WM_MIN_VAL`, `DEFAULT_DESIRED_WHITE_MATTER_VALUE`.
const WM_MIN_VAL: u8 = 5;
const CLIP: u8 = 110;
/// The T1 values a bright voxel is above, a bright voxel's border at least.
const BRIGHT: u8 = 125;
const BORDER: u8 = 100;

/// The volume's extent when it is one of bytes, one frame, laid out in one buffer.
fn bytes(m: &Mri) -> Option<[usize; 3]> {
    let n = [m.vg.width, m.vg.height, m.vg.depth];
    let plain = m.nframes == 1 && plain_voxels(m, MRI_UCHAR, n[0], n[1], n[2], 1).is_some();
    plain.then(|| n.map(|x| x as usize))
}

/// The buffers of a T1 and its white matter, when both are [`bytes`] of one extent.
fn both(t1: &Mri, wm: &Mri) -> Option<[usize; 3]> {
    let n = bytes(t1)?;
    (bytes(wm)? == n).then_some(n)
}

/// `MRIclipBrightWM(T1, wm)` ([`crate::labels::mri_clip_bright_wm`]).
pub fn clip_bright_wm(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    t1: &mut Mri,
    wm: &Mri,
) -> Result<i32, Fatal> {
    let Some(n) = both(t1, wm) else {
        return mri_clip_bright_wm(g, out, err, t1, wm);
    };
    let all = n.iter().product();
    let (Some(t), Some(w)) = (t1.chunk.as_mut(), wm.chunk.as_ref()) else {
        return mri_clip_bright_wm(g, out, err, t1, wm);
    };
    let mut clipped = 0;
    for (t, &w) in t[..all].iter_mut().zip(&w[..all]) {
        if w >= WM_MIN_VAL && *t > CLIP {
            *t = CLIP;
            clipped += 1;
        }
    }
    let _ = writeln!(
        out,
        "MRIclipBrightWM(): nthresh={clipped}, wmmin={WM_MIN_VAL}, clip={CLIP} "
    );
    Ok(NO_ERROR)
}

/// The voxels around `i` (itself too), those inside the extent `n`.
fn around(n: [usize; 3], i: usize) -> impl Iterator<Item = usize> {
    let (x, y, z) = (i % n[0], i / n[0] % n[1], i / n[0] / n[1]);
    let near = |x: usize, n: usize| x.saturating_sub(1)..=(x + 1).min(n - 1);
    near(z, n[2]).flat_map(move |z| {
        near(y, n[1]).flat_map(move |y| near(x, n[0]).map(move |x| (z * n[1] + y) * n[0] + x))
    })
}

/// `steps` dilations of the voxels `from` (all those labelled `label` in `m`) into the voxels
/// `may` lets; the voxels labelled.
fn dilate(
    m: &mut [u8],
    n: [usize; 3],
    label: u8,
    from: Vec<usize>,
    steps: usize,
    may: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let (mut all, mut last) = (Vec::new(), from);
    for _ in 0..steps {
        let mut new = Vec::new();
        for &p in &last {
            for q in around(n, p) {
                if m[q] != label && may(q) {
                    m[q] = label;
                    new.push(q);
                }
            }
        }
        all.extend_from_slice(&new);
        last = new;
    }
    all
}

/// `MRIfindBrightNonWM(mri_T1, mri_wm)` ([`crate::mri2ops::mri_find_bright_non_wm`]).
pub fn find_bright_non_wm(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    t1: &Mri,
    wm: &Mri,
) -> Result<Option<Mri>, Fatal> {
    let quick = both(t1, wm).filter(|_| tables_clamp(t1));
    let (Some(n), Some(t), Some(w)) = (quick, t1.chunk.as_deref(), wm.chunk.as_deref()) else {
        return mri_find_bright_non_wm(g, out, err, t1, wm);
    };
    let Some(mut labeled) = mri_clone(g, out, err, t1, None)?.into_new() else {
        return Ok(None);
    };
    if bytes(&labeled) != Some(n) {
        return mri_find_bright_non_wm(g, out, err, t1, wm);
    }
    let all: usize = n.iter().product();
    let (t, w) = (&t[..all], &w[..all]);
    let (label, border) = (BRIGHT_LABEL as u8, BRIGHT_BORDER_LABEL as u8);

    // bright, not white, and fewer than 13 of its 27 neighbours white (at a face the face's own
    // voxels stand for those outside)
    let white = |i: usize| {
        let (x, y, z) = (i % n[0], i / n[0] % n[1], i / n[0] / n[1]);
        let near = |x: usize, n: usize| [x.saturating_sub(1), x, (x + 1).min(n - 1)];
        let mut nwhite = 0;
        for z in near(z, n[2]) {
            for y in near(y, n[1]) {
                for x in near(x, n[0]) {
                    nwhite += u32::from(w[(z * n[1] + y) * n[0] + x] >= WM_MIN_VAL);
                }
            }
        }
        nwhite
    };
    let bright: Vec<usize> = (t.iter().zip(w).enumerate())
        .filter(|(_, (t, w))| **t > BRIGHT && **w < WM_MIN_VAL)
        .map(|(i, _)| i)
        .filter(|&i| white(i) < 13)
        .collect();
    {
        let l = labeled.chunk.as_mut().expect("bytes");
        for &i in &bright {
            l[i] = label;
        }
    }
    mri_close(g, out, err, Pair::Same(&mut labeled))?;

    let l = &mut labeled.chunk.as_mut().expect("bytes")[..all];
    let labelled = |l: &[u8]| -> Vec<usize> {
        let on = l.iter().enumerate().filter(|(_, v)| **v == label);
        on.map(|(i, _)| i).collect()
    };
    let from = labelled(l);
    // the shell around them in the bright tissue gets the border's label
    let shell = dilate(l, n, label, from.clone(), 1, |q| t[q] >= BORDER);
    for &q in &shell {
        l[q] = border;
    }
    let _ = writeln!(
        out,
        "MRIfindBrightNonWM(): {} bright non-wm voxels segmented.",
        from.len()
    );
    dilate(l, n, label, from, 3, |q| t[q] == 0);
    Ok(Some(labeled))
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_mri::copy::mri_copy;
    use larmorx_freesurfer_mri::mri::{MRI_FLOAT, mri_alloc};
    use larmorx_freesurfer_mri::voxel::mri_set_vox_val;

    /// The labels, the clipped T1 and the messages are the general functions': volumes of blobs of
    /// every range the thresholds tell apart, thin ones and one voxel wide too, and a T1 of
    /// `float`s.
    #[test]
    fn the_general_functions_answers() {
        let mut seed = 0x6272_6967_6874u64;
        let mut next = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 20) % n
        };
        let mut labels = 0;
        for round in 0..160 {
            let mode = [UpstreamDefects::Fix, UpstreamDefects::Reproduce][round % 2];
            let mut g = Globals::new(mode);
            let (mut o, mut e) = (Vec::new(), Vec::new());
            let n = [0; 3].map(|_| match next(5) {
                0 => 1 + next(3) as i32,
                _ => 6 + next(14) as i32,
            });
            let ty = if round % 20 == 19 {
                MRI_FLOAT
            } else {
                MRI_UCHAR
            };
            let mut new = |g: &mut Globals, ty: i32| {
                let m = mri_alloc(g, &mut o, &mut e, n[0], n[1], n[2], ty);
                m.unwrap_or_else(|_| panic!("a volume"))
            };
            let (mut t1, mut wm) = (new(&mut g, ty), new(&mut g, MRI_UCHAR));
            let coarse: Vec<u64> = (0..512).map(|_| next(6)).collect();
            for z in 0..n[2] {
                for y in 0..n[1] {
                    for x in 0..n[0] {
                        let c = coarse[((z / 3 % 8) * 64 + (y / 3 % 8) * 8 + x / 3 % 8) as usize];
                        let v = match c {
                            0 | 1 => 0,
                            2 => 90 + next(20),
                            3 => 100 + next(50),
                            _ => 120 + next(136),
                        };
                        let w = if c == 3 && next(3) > 0 { 250 } else { next(7) };
                        let e = &mut std::io::sink();
                        mri_set_vox_val(&mut g, e, &mut t1, x, y, z, 0, v as f32, 0).ok();
                        mri_set_vox_val(&mut g, e, &mut wm, x, y, z, 0, w as f32, 0).ok();
                    }
                }
            }
            let answer = |quick: bool| {
                let mut g = Globals::new(mode);
                let (mut o, mut e) = (Vec::new(), Vec::new());
                let t = mri_copy(&mut g, &mut o, &mut e, &t1, None).ok();
                let mut t = t.and_then(|t| t.into_new()).expect("a copy");
                let r = if quick {
                    clip_bright_wm(&mut g, &mut o, &mut e, &mut t, &wm)
                } else {
                    mri_clip_bright_wm(&mut g, &mut o, &mut e, &mut t, &wm)
                };
                assert_eq!(r.ok(), Some(NO_ERROR));
                let l = if quick {
                    find_bright_non_wm(&mut g, &mut o, &mut e, &t, &wm)
                } else {
                    mri_find_bright_non_wm(&mut g, &mut o, &mut e, &t, &wm)
                };
                let l = l.ok().flatten().expect("labels");
                (t.chunk, l.chunk, o, e, g.notices.into_vec().len())
            };
            let (a, b) = (answer(true), answer(false));
            labels +=
                b.1.as_ref()
                    .map_or(0, |l| l.iter().filter(|&&v| v == 100).count());
            assert!(a == b, "round {round}, {n:?}");
        }
        assert!(labels > 1000, "{labels}");
    }
}
