// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Three of `utils/mriset.cpp`'s functions (relay 8 of track G, for `mri_fill -atlas`):
//! `MRIgrowLabel` (2691-2794), `MRIturnOnFG` (2795-2828) and `MRIturnOffBG` (2874-2902) with
//! `findLabel` (2829-2866).
//!
//! **Growing in passes.** FreeSurfer grows a set by passes over a box: a voxel of the set found
//! there puts the neighbours that may join into the set at once, so a pass carries the set as far
//! as the scan's order (x innermost, z outermost) allows, and each pass's count is printed. A voxel
//! met once has nothing left to give (its neighbours that may join are in the set and stay), so
//! [`Front`] keeps the voxels of the set not met yet, as bits in the scan's order, and a pass
//! takes only those, in that order: the same voxels in the same passes, the same counts, without
//! walking the box again and again.

use std::io::Write;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::mri::Mri;

use crate::arith::check_dims;

/// `WM_MIN_VAL` (`include/mri.h`): `findLabel` counts the labels above it.
const WM_MIN_VAL: usize = 5;

/// A volume's first byte of each voxel column as FreeSurfer's `MRIvox(mri, x, y, z)` reads it:
/// the byte `x` of the row.
#[derive(Clone, Copy)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub d: usize,
    /// bytes from one row to the next
    pub row: usize,
}

impl Grid {
    pub fn of(m: &Mri) -> Grid {
        Grid {
            w: m.vg.width.max(0) as usize,
            h: m.vg.height.max(0) as usize,
            d: m.vg.depth.max(0) as usize,
            row: m.vox_per_row as usize * m.bytes_per_vox,
        }
    }

    #[inline]
    pub fn at(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.h + y) * self.row + x
    }
}

/// A box of voxels, both ends in it; empty where an end lies before its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub lo: [i32; 3],
    pub hi: [i32; 3],
}

impl Bounds {
    /// The box no voxel was put into: from the extent down to 0, as FreeSurfer starts it.
    pub fn none(w: i32, h: i32, d: i32) -> Bounds {
        Bounds {
            lo: [w, h, d],
            hi: [0; 3],
        }
    }

    /// The box of the voxels `is` holds for (their byte).
    pub fn of(m: &Mri, is: impl Fn(u8) -> bool) -> Bounds {
        let mut b = Bounds::none(m.vg.width, m.vg.height, m.vg.depth);
        let gr = Grid::of(m);
        let Some(c) = m.chunk.as_ref() else {
            return b;
        };
        for z in 0..gr.d {
            for y in 0..gr.h {
                let o = gr.at(0, y, z);
                let r = &c[o..o + gr.w];
                let Some(first) = r.iter().position(|&v| is(v)) else {
                    continue;
                };
                let last = r.iter().rposition(|&v| is(v)).unwrap_or(first);
                b.lo = [
                    b.lo[0].min(first as i32),
                    b.lo[1].min(y as i32),
                    b.lo[2].min(z as i32),
                ];
                b.hi = [
                    b.hi[0].max(last as i32),
                    b.hi[1].max(y as i32),
                    b.hi[2].max(z as i32),
                ];
            }
        }
        b
    }
}

/// The voxels of a growing set that no pass has met yet (see the module's text).
pub struct Front {
    w: usize,
    h: usize,
    d: usize,
    /// one bit a voxel, each row starting a new word
    bits: Vec<u64>,
    words: usize,
}

impl Front {
    /// The voxels of `m` whose byte is `label`, none met.
    pub fn new(m: &Mri, label: i32) -> Front {
        let gr = Grid::of(m);
        let words = gr.w.div_ceil(64);
        let mut f = Front {
            w: gr.w,
            h: gr.h,
            d: gr.d,
            bits: vec![0; words * gr.h * gr.d],
            words,
        };
        let (Some(c), Ok(label)) = (m.chunk.as_ref(), u8::try_from(label)) else {
            return f;
        };
        for z in 0..gr.d {
            for y in 0..gr.h {
                let o = gr.at(0, y, z);
                for (x, v) in c[o..o + gr.w].iter().enumerate() {
                    if *v == label {
                        f.bits[(z * gr.h + y) * words + x / 64] |= 1 << (x % 64);
                    }
                }
            }
        }
        f
    }

    /// One pass over the box `b` (inside the volume, or empty): each voxel of the set there not met yet, in the scan's
    /// order, puts its 26 neighbours that `join` lets into the set (`join` marks them); the
    /// count of the voxels that joined. A neighbour outside the volume is none.
    pub fn pass(&mut self, b: &Bounds, mut join: impl FnMut(usize, usize, usize) -> bool) -> i32 {
        let mut n = 0;
        if (0..3).any(|k| b.lo[k] > b.hi[k]) {
            return n;
        }
        let lo = b.lo.map(|v| v as usize);
        let hi = b.hi.map(|v| v as usize);
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                let r = (z * self.h + y) * self.words;
                let mut x = lo[0];
                while x <= hi[0] {
                    let left = self.bits[r + x / 64] >> (x % 64);
                    if left == 0 {
                        x = (x / 64 + 1) * 64;
                        continue;
                    }
                    x += left.trailing_zeros() as usize;
                    if x > hi[0] {
                        break;
                    }
                    self.bits[r + x / 64] &= !(1 << (x % 64));
                    for zi in z.saturating_sub(1)..=(z + 1).min(self.d - 1) {
                        for yi in y.saturating_sub(1)..=(y + 1).min(self.h - 1) {
                            for xi in x.saturating_sub(1)..=(x + 1).min(self.w - 1) {
                                if join(xi, yi, zi) {
                                    n += 1;
                                    self.bits[(zi * self.h + yi) * self.words + xi / 64] |=
                                        1 << (xi % 64);
                                }
                            }
                        }
                    }
                    x += 1;
                }
            }
        }
        n
    }
}

/// `MRIgrowLabel(mri, mri_filled, in_label, out_label)`: `mri_filled`'s voxels of `out_label` grow
/// through `mri`'s voxels of `in_label` (26 neighbours), in passes over the box of `in_label`,
/// until one adds none; each pass prints `<n> voxels filled, total = <sum>.` on standard error.
/// With `in_label` 0 (the background) the box is that of the other voxels, and every voxel on or
/// outside its faces is filled first (and counted). `MRIcheckVolDims` first.
pub fn grow_label(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    filled: &mut Mri,
    in_label: i32,
    out_label: i32,
) -> Result<(), Fatal> {
    check_dims(g, err, mri, filled)?;
    let (gm, gf) = (Grid::of(mri), Grid::of(filled));
    let mut total = 0;
    let b = if in_label != 0 {
        Bounds::of(mri, |v| i32::from(v) == in_label)
    } else {
        let b = Bounds::of(mri, |v| v != 0);
        if let Some(c) = filled.chunk.as_mut() {
            for z in 0..gf.d {
                for y in 0..gf.h {
                    for x in 0..gf.w {
                        let p = [x as i32, y as i32, z as i32];
                        if (0..3).any(|k| p[k] <= b.lo[k] || p[k] >= b.hi[k]) {
                            total += 1;
                            c[gf.at(x, y, z)] = out_label as u8;
                        }
                    }
                }
            }
        }
        b
    };
    let mut front = Front::new(filled, out_label);
    loop {
        let n = match (mri.chunk.as_ref(), filled.chunk.as_mut()) {
            (Some(cm), Some(cf)) => front.pass(&b, |x, y, z| {
                let o = gf.at(x, y, z);
                let joins =
                    i32::from(cm[gm.at(x, y, z)]) == in_label && i32::from(cf[o]) != out_label;
                if joins {
                    cf[o] = out_label as u8;
                }
                joins
            }),
            _ => 0,
        };
        total += n;
        let _ = writeln!(err, "{n} voxels filled, total = {total}.");
        if n == 0 {
            return Ok(());
        }
    }
}

/// `MRIturnOnFG(mri, mri_fg, mri_bg)`: `mri_fg`'s voxels above 0 copied into `mri`; then every voxel
/// of `mri` above 0 that `mri_fg` has not is turned off and set to 1 in `mri_bg`.
pub fn turn_on_fg(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &mut Mri,
    fg: &Mri,
    bg: &mut Mri,
) -> Result<(), Fatal> {
    check_dims(g, err, mri, fg)?;
    let (gm, gf, gb) = (Grid::of(mri), Grid::of(fg), Grid::of(bg));
    let (Some(cm), Some(cf), Some(cb)) = (mri.chunk.as_mut(), fg.chunk.as_ref(), bg.chunk.as_mut())
    else {
        return Ok(());
    };
    for z in 0..gm.d {
        for y in 0..gm.h {
            for x in 0..gm.w {
                let v = cf[gf.at(x, y, z)];
                let m = &mut cm[gm.at(x, y, z)];
                if v > 0 {
                    *m = v;
                } else if *m > 0 {
                    *m = 0;
                    cb[gb.at(x, y, z)] = 1;
                }
            }
        }
    }
    Ok(())
}

/// `findLabel(mri, x, y, z)`: the label above `WM_MIN_VAL` most frequent in the cube around the voxel
/// (the smallest of equal ones), the cube grown from 3 to 9 voxels a side until it holds one; 0
/// when none does.
fn find_label(c: &[u8], gr: &Grid, x: usize, y: usize, z: usize) -> u8 {
    for whalf in 1..5usize {
        let mut counts = [0i32; 256];
        for zi in z.saturating_sub(whalf)..=(z + whalf).min(gr.d - 1) {
            for yi in y.saturating_sub(whalf)..=(y + whalf).min(gr.h - 1) {
                for xi in x.saturating_sub(whalf)..=(x + whalf).min(gr.w - 1) {
                    counts[usize::from(c[gr.at(xi, yi, zi)])] += 1;
                }
            }
        }
        let (mut max_count, mut max_label) = (0, 0);
        for (label, n) in counts.iter().enumerate().skip(WM_MIN_VAL + 1) {
            if *n > max_count {
                max_count = *n;
                max_label = label;
            }
        }
        if max_count > 0 {
            return max_label as u8;
        }
    }
    0
}

/// `MRIturnOffBG(mri, mri_bg)`: `mri`'s voxels that `mri_bg` has above 0 turned off; then every voxel
/// that is 0 in both takes [`find_label`]'s label, in the scan's order (a voxel filled is seen by
/// the next ones).
pub fn turn_off_bg(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &mut Mri,
    bg: &Mri,
) -> Result<(), Fatal> {
    check_dims(g, err, mri, bg)?;
    let (gm, gb) = (Grid::of(mri), Grid::of(bg));
    let (Some(cm), Some(cb)) = (mri.chunk.as_mut(), bg.chunk.as_ref()) else {
        return Ok(());
    };
    for z in 0..gm.d {
        for y in 0..gm.h {
            for x in 0..gm.w {
                if cb[gb.at(x, y, z)] > 0 {
                    cm[gm.at(x, y, z)] = 0;
                }
            }
        }
    }
    for z in 0..gm.d {
        for y in 0..gm.h {
            for x in 0..gm.w {
                if cb[gb.at(x, y, z)] == 0 && cm[gm.at(x, y, z)] == 0 {
                    cm[gm.at(x, y, z)] = find_label(cm, &gm, x, y, z);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_mri::mri::{MRI_UCHAR, mri_alloc};

    fn vol(g: &mut Globals, n: i32, f: impl Fn(i32) -> u8) -> Mri {
        let mut m = mri_alloc(
            g,
            &mut std::io::sink(),
            &mut std::io::sink(),
            n + 3,
            n + 1,
            n,
            MRI_UCHAR,
        )
        .expect("a volume");
        for (i, v) in m.chunk.as_mut().expect("voxels").iter_mut().enumerate() {
            *v = f(i as i32);
        }
        m
    }

    /// FreeSurfer's own loop: the whole box walked at each pass.
    fn walked(mri: &Mri, filled: &mut Mri, b: &Bounds, inl: u8, outl: u8) -> Vec<i32> {
        let gr = Grid::of(mri);
        let cm = mri.chunk.as_ref().expect("voxels");
        let cf = filled.chunk.as_mut().expect("voxels");
        let ext = [gr.w as i32, gr.h as i32, gr.d as i32];
        let mut counts = Vec::new();
        loop {
            let mut n = 0;
            for z in b.lo[2]..=b.hi[2] {
                for y in b.lo[1]..=b.hi[1] {
                    for x in b.lo[0]..=b.hi[0] {
                        if cf[gr.at(x as usize, y as usize, z as usize)] != outl {
                            continue;
                        }
                        for k in 0..27 {
                            let p = [x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1];
                            if (0..3).any(|a| p[a] < 0 || p[a] >= ext[a]) {
                                continue;
                            }
                            let o = gr.at(p[0] as usize, p[1] as usize, p[2] as usize);
                            if cm[o] == inl && cf[o] != outl {
                                cf[o] = outl;
                                n += 1;
                            }
                        }
                    }
                }
            }
            counts.push(n);
            if n == 0 {
                return counts;
            }
        }
    }

    #[test]
    fn the_front_gives_the_walks_passes() {
        for seed in 0..12i32 {
            let mut g = Globals::new(UpstreamDefects::Fix);
            // some 40 % of the voxels in the label: winding paths, many passes
            let m = vol(&mut g, 21, |i| {
                let r = (i
                    .wrapping_mul(1_103_515_245)
                    .wrapping_add(12_345 * (seed + 1)))
                    >> 16;
                if r.rem_euclid(100) < 38 { 7 } else { 0 }
            });
            let mut a = vol(&mut g, 21, |i| if i % 3001 == seed { 9 } else { 0 });
            let mut b = vol(&mut g, 21, |i| if i % 3001 == seed { 9 } else { 0 });
            let bounds = Bounds::of(&m, |v| v == 7);
            let want = walked(&m, &mut a, &bounds, 7, 9);
            let mut text = Vec::new();
            grow_label(&mut g, &mut text, &m, &mut b, 7, 9).expect("grown");
            assert_eq!(a.chunk, b.chunk, "seed {seed}");
            let got: Vec<i32> = String::from_utf8(text)
                .expect("text")
                .lines()
                .map(|l| l.split(' ').next().expect("a count").parse().expect("n"))
                .collect();
            assert_eq!(got, want, "seed {seed}");
        }
    }
}
