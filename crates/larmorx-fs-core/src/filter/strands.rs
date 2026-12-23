// SPDX-License-Identifier: Apache-2.0
//! The thin strands of white matter and the labels by intensity (`specs/freesurfer-filter.md` §39):
//! `MRIintensitySegmentation`, `MRImaskLabels`, `MRIremoveIslands`, `MRIfillPlanarHoles` and
//! `MRIthickenThinWMStrands`.
//!
//! FreeSurfer walks the whole volume for every strand, several times. A strand is a small thing: here everything done for one
//! stays inside the box around its voxels (and as far beyond as the step can reach), so the time goes with
//! the strands, not with the head.

use super::border::{AMBIGUOUS, NOT_WHITE, WHITE};
use super::planes::{most_white_of, quadrants, sample_of};
use super::segments::Segmentation;
use super::{Values, each, extents, frame, frame_mut, plain, values};
use crate::maths::histo::DIAG_WRITE;
use crate::mri::geom::DIAG_SHOW;
use crate::mri::{Mri, types};
use crate::process::{DIAG_VERBOSE, Process, Stop, codes};
use crate::volume::{Dst, VolOut, Vols};

/// `WM_MIN_VAL`: the least value of a voxel of white matter.
const WM_MIN: u8 = 5;
/// `THICKEN_FILL` and `NBHD_FILL`: the values of the voxels added.
const THICKEN: u8 = 200;
const NBHD: u8 = 210;
/// The window of the planes a hole is judged by.
const HOLE: i32 = 5;

/// A box of voxels: the first and last column, row and slice.
#[derive(Clone, Copy, Debug)]
struct Box3 {
    lo: [i32; 3],
    hi: [i32; 3],
}

impl Box3 {
    fn empty() -> Box3 {
        Box3 {
            lo: [i32::MAX; 3],
            hi: [i32::MIN; 3],
        }
    }

    fn add(&mut self, p: [i32; 3]) {
        for k in 0..3 {
            self.lo[k] = self.lo[k].min(p[k]);
            self.hi[k] = self.hi[k].max(p[k]);
        }
    }

    /// `by` voxels larger on every side, within `edge..extent - edge`.
    fn grown(&self, by: i32, n: [usize; 3], edge: i32) -> Box3 {
        if self.lo[0] > self.hi[0] {
            return *self;
        }
        Box3 {
            lo: std::array::from_fn(|k| (self.lo[k] - by).max(edge)),
            hi: std::array::from_fn(|k| (self.hi[k] + by).min(n[k] as i32 - 1 - edge)),
        }
    }
}

/// The voxels of a box, slices outermost, columns innermost; `f` gives false to stop.
fn walk(b: &Box3, mut f: impl FnMut(i32, i32, i32) -> bool) -> bool {
    for z in b.lo[2]..=b.hi[2] {
        for y in b.lo[1]..=b.hi[1] {
            for x in b.lo[0]..=b.hi[0] {
                if !f(x, y, z) {
                    return false;
                }
            }
        }
    }
    true
}

/// For each row of a volume of bytes the number of voxels that are not 0 in each voxel's window of `2 half + 1` a side, the nearest voxel
/// standing for one past the edge: `row(y, z, counts, out)`, `out` the row to write.
fn window_counts(
    v: &[u8],
    [w, h, d]: [usize; 3],
    half: usize,
    out: &mut [u8],
    threads: usize,
    row: impl Fn(usize, usize, &[u32], &mut [u8]) + Sync + Send,
) {
    let n = w * h;
    let near = |c: usize, k: usize, e: usize| (c + k).saturating_sub(half).min(e - 1);
    each(
        threads,
        out.chunks_mut(n).enumerate().collect(),
        |(z, out): (usize, &mut [u8])| {
            let mut slices = vec![0u16; n];
            for k in 0..=2 * half {
                for (s, &v) in slices.iter_mut().zip(&v[near(z, k, d) * n..][..n]) {
                    *s += u16::from(v != 0);
                }
            }
            let (mut rows, mut counts) = (vec![0u32; w + 2 * half], vec![0u32; w]);
            for (y, out) in out.chunks_mut(w).enumerate() {
                rows.fill(0);
                for k in 0..=2 * half {
                    let r = &slices[near(y, k, h) * w..][..w];
                    for (r, &v) in rows[half..].iter_mut().zip(r) {
                        *r += u32::from(v);
                    }
                }
                let (first, last) = (rows[half], rows[half + w - 1]);
                rows[..half].fill(first);
                rows[half + w..].fill(last);
                counts.fill(0);
                for k in 0..=2 * half {
                    for (c, &r) in counts.iter_mut().zip(&rows[k..]) {
                        *c += r;
                    }
                }
                row(y, z, &counts, out);
            }
        },
    );
}

/// The largest (or smallest) value of each voxel's 3 x 3 x 3 neighbourhood inside the volume.
fn box_extreme(v: &[u8], [w, h, d]: [usize; 3], largest: bool, threads: usize) -> Vec<u8> {
    let mut out = vec![0u8; v.len()];
    let n = w * h;
    let join = move |a: &mut [u8], b: &[u8]| {
        for (a, &b) in a.iter_mut().zip(b) {
            *a = if largest { (*a).max(b) } else { (*a).min(b) };
        }
    };
    each(
        threads,
        out.chunks_mut(n).enumerate().collect(),
        |(z, out): (usize, &mut [u8])| {
            let mut a = v[z * n..][..n].to_vec();
            if z > 0 {
                join(&mut a, &v[(z - 1) * n..][..n]);
            }
            if z + 1 < d {
                join(&mut a, &v[(z + 1) * n..][..n]);
            }
            let mut r = vec![0u8; w];
            for y in 0..h {
                r.copy_from_slice(&a[y * w..][..w]);
                if y > 0 {
                    join(&mut r, &a[(y - 1) * w..][..w]);
                }
                if y + 1 < h {
                    join(&mut r, &a[(y + 1) * w..][..w]);
                }
                let o = &mut out[y * w..][..w];
                o.copy_from_slice(&r);
                join(&mut o[1..], &r[..w - 1]);
                join(&mut o[..w - 1], &r[1..]);
            }
        },
    );
    out
}

/// How far a search along a row's column goes before it meets a value below [`WM_MIN`]: the steps to it, or none.
struct Search {
    limit: i32,
    outside: bool,
}

impl Search {
    /// From row `y`, `step` a row (-1 or 1), `at` a voxel's value; the distance to half a voxel before the first low one,
    /// `limit` when there is none.
    fn run(&self, y: i32, rows: i32, step: i32, at: impl Fn(i32) -> u8) -> f64 {
        for nd in 0..=self.limit {
            let r = y + step * nd;
            let low = if (0..rows).contains(&r) {
                at(r) < WM_MIN
            } else {
                self.outside
            };
            if low {
                return f64::from(nd) - 0.5;
            }
        }
        f64::from(self.limit)
    }
}

/// The volume of the strands while they grow: its bytes and those of the strand at work.
struct Grow<'a> {
    n: [usize; 3],
    v: &'a mut [u8],
    thin: &'a mut [u8],
    t1: &'a Values<'a>,
    t1_n: [usize; 3],
    wm_hi: f32,
    outside: f64,
}

impl Grow<'_> {
    fn i(&self, x: i32, y: i32, z: i32) -> usize {
        (z as usize * self.n[1] + y as usize) * self.n[0] + x as usize
    }

    fn t1(&self, x: i32, y: i32, z: i32) -> Option<f32> {
        let p = [x, y, z];
        (0..3).all(|k| (p[k] as usize) < self.t1_n[k]).then(|| {
            self.t1
                .get((z as usize * self.t1_n[1] + y as usize) * self.t1_n[0] + x as usize)
        })
    }

    /// Step 4's passes that fill the gaps between a strand's voxels; the voxels added.
    fn gaps(&mut self, strand: &mut Box3) -> i32 {
        let mut total = 0;
        loop {
            let mut filled = 0;
            let b = strand.grown(1, self.n, 1);
            let [w, h, _] = self.n;
            let steps = [1usize, w, w * h];
            walk(&b, |x, y, z| {
                let i = self.i(x, y, z);
                if self.v[i] != 0
                    || !steps
                        .iter()
                        .any(|&s| self.thin[i - s] != 0 && self.thin[i + s] != 0)
                {
                    return true;
                }
                if !self.t1(x, y, z).is_some_and(|v| v < self.wm_hi) {
                    return true;
                }
                for dz in [i - w * h, i, i + w * h] {
                    for dy in [dz - w, dz, dz + w] {
                        for k in dy - 1..=dy + 1 {
                            if self.v[k] != 0 && self.thin[k] == 0 {
                                return true;
                            }
                        }
                    }
                }
                self.v[i] = NBHD;
                self.thin[i] = NBHD;
                strand.add([x, y, z]);
                filled += 1;
                true
            });
            total += filled;
            if filled == 0 {
                return total;
            }
        }
    }

    /// `MRIfillPlanarHoles(mri, segment, mri, mseg)`; the voxels filled.
    fn planar_holes(&mut self, strand: &Box3) -> i32 {
        // the box that holds the strand and its border, two voxels wide; everywhere else both are 0
        let area = strand.grown(2, self.n, 0);
        if area.lo[0] > area.hi[0] {
            return 0;
        }
        let side: [usize; 3] = std::array::from_fn(|k| (area.hi[k] - area.lo[k] + 1) as usize);
        let mut b = Vec::with_capacity(side.iter().product());
        walk(&area, |x, y, z| {
            b.push(u8::from(self.thin[self.i(x, y, z)] >= WM_MIN));
            true
        });
        let twice = box_extreme(&box_extreme(&b, side, true, 1), side, true, 1);
        let mut border: Vec<u8> = b.iter().zip(&twice).map(|(&b, &d)| b ^ d).collect();
        let n = self.n.map(|e| e as i32);
        // the strand's voxel at a position of the volume (its index tables)
        let place = |p: [i32; 3]| {
            let c: [i32; 3] = std::array::from_fn(|k| p[k].clamp(0, n[k] - 1) - area.lo[k]);
            (0..3)
                .all(|k| c[k] >= 0 && c[k] < side[k] as i32)
                .then(|| (c[2] as usize * side[1] + c[1] as usize) * side[0] + c[0] as usize)
        };
        let mut total = 0;
        loop {
            let mut filled = 0;
            let mut k = 0;
            walk(&area, |x, y, z| {
                let (i, here) = (self.i(x, y, z), k);
                k += 1;
                if self.v[i] > WM_MIN || border[here] == 0 {
                    return true;
                }
                let at = |p: [i32; 3]| place(p).map_or(0, |i| b[i]);
                let plane = most_white_of([x, y, z], HOLE, |p| at(p) > 0);
                let sample = |q: [f32; 3]| Ok::<f32, ()>(sample_of(q, self.n, self.outside, at));
                if quadrants([x, y, z], plane, HOLE, sample) != Ok(true) {
                    return true;
                }
                // the face neighbours in the strand and in the volume
                let (mut own, mut all) = (0, 0);
                for (k, step) in [(0, -1), (0, 1), (1, -1), (1, 1), (2, -1), (2, 1)] {
                    let mut p = [x, y, z];
                    p[k] = (p[k] + step).clamp(0, n[k] - 1);
                    own += i32::from(at(p) >= 1);
                    all += i32::from(self.v[self.i(p[0], p[1], p[2])] >= WM_MIN);
                }
                if own == all {
                    self.v[i] = THICKEN;
                    b[here] = 1;
                    border[here] = 0;
                    filled += 1;
                }
                true
            });
            total += filled;
            if filled == 0 {
                return total;
            }
        }
    }

    /// The passes along the rows' columns that widen a strand's voxels to more than two; the voxels added. `invalid` is
    /// called where a step would leave the volume.
    fn widen(
        &mut self,
        voxels: &[[i16; 3]],
        strand: &mut Box3,
        outside: bool,
        mut invalid: impl FnMut(),
    ) -> i32 {
        let rows = self.n[1] as i32;
        let near = Search { limit: 3, outside };
        let round = |v: f64| if v < 0.0 { v - 0.5 } else { v + 0.5 } as i32;
        let mut filled = 0;
        for v in voxels {
            let [x, y, z] = v.map(i32::from);
            if self.v[self.i(x, y, z)] < WM_MIN {
                continue;
            }
            let at = |r: i32| self.v[self.i(x, r, z)];
            let mut down = near.run(y, rows, -1, at);
            let mut up = near.run(y, rows, 1, at);
            let mid = f64::from(y);
            'widen: while up + down <= 2.0 {
                let mut grown = [false; 2];
                let sides = [(up <= down, 1.0, up), (up >= down, -1.0, down)];
                for (k, (now, way, far)) in sides.into_iter().enumerate() {
                    if !now {
                        continue;
                    }
                    let beyond = round(mid + way * (far + 1.5));
                    if !(0..rows).contains(&beyond) {
                        invalid();
                        break 'widen;
                    }
                    let known = k == 1 || self.t1(x, beyond, z).is_some();
                    if known && self.v[self.i(x, beyond, z)] == 0 {
                        grown[k] = true;
                        let row = round(mid + way * (far + 0.5));
                        if self.t1(x, row, z).is_some_and(|v| v < self.wm_hi) {
                            let i = self.i(x, row, z);
                            self.v[i] = THICKEN;
                            self.thin[i] = THICKEN;
                            strand.add([x, row, z]);
                            filled += 1;
                        }
                    }
                }
                up += f64::from(u8::from(grown[0]));
                down += f64::from(u8::from(grown[1]));
                if grown == [false; 2] {
                    break;
                }
            }
        }
        filled
    }
}

impl Process {
    /// Frame 0's values (`MRIgetVoxVal`) in memory order.
    pub(crate) fn frame_values(&mut self, m: &Mri) -> Result<Vec<f32>, Stop> {
        match values(m, 0) {
            Some(v) => Ok(v),
            None => self.values_slowly(m, 0),
        }
    }

    /// `MRIintensitySegmentation(src, NULL, labeled, wm_low, wm_hi, gray_hi)`: each voxel's label by its
    /// intensity, into `labeled` or a clone of the source.
    pub fn mri_intensity_segmentation(
        &mut self,
        src: &mut Mri,
        labeled: Dst,
        wm_low: f32,
        wm_hi: f32,
        gray_hi: f32,
    ) -> Result<VolOut, Stop> {
        let g = |v: f32| {
            String::from_utf8_lossy(&crate::clib::printf::sprintf_f64(b"%g", f64::from(v)))
                .into_owned()
        };
        self.put_out(
            format!(
                "MRIintensitySegmentation() wm_low={}, wm_hi={}, gray_hi={}\n",
                g(wm_low),
                g(wm_hi),
                g(gray_hi)
            )
            .as_bytes(),
        );
        let mut v = Vols::new(src, None, labeled);
        self.clone_dst(&mut v)?;
        let label = |v: f32| {
            if v < wm_low || v > wm_hi {
                NOT_WHITE
            } else if v <= gray_hi {
                AMBIGUOUS
            } else {
                WHITE
            }
        };
        let [w, h, _] = extents(v.a());
        let labels: Vec<u8> = if v.a().kind == types::UCHAR && plain(v.a(), 0) {
            let table: [u8; 256] = std::array::from_fn(|k| label(k as f32) as u8);
            frame(v.a(), 0)
                .iter()
                .map(|&b| table[usize::from(b)])
                .collect()
        } else {
            self.frame_values(v.a())?
                .into_iter()
                .map(|v| label(v) as u8)
                .collect()
        };
        let count = |l: i32| labels.iter().filter(|&&v| i32::from(v) == l).count();
        let (white, not, ambiguous) = (count(WHITE), count(NOT_WHITE), count(AMBIGUOUS));
        self.store_bytes(v.d_mut(), &labels, w, h)?;
        self.put_out(
            format!("white = {white}, nonwhite = {not}, ambig = {ambiguous}, nmask = 0\n")
                .as_bytes(),
        );
        Ok(v.out())
    }

    /// Whole values into frame 0 of a volume of any type (`w` columns, `h` rows a slice).
    fn store_bytes(&mut self, d: &mut Mri, labels: &[u8], w: usize, h: usize) -> Result<(), Stop> {
        if d.kind == types::UCHAR
            && plain(d, 0)
            && frame(d, 0).len() == labels.len()
            && extents(d)[..2] == [w, h]
        {
            frame_mut(d, 0).copy_from_slice(labels);
            return Ok(());
        }
        for (i, &l) in labels.iter().enumerate() {
            let (row, x) = (i / w, i % w);
            self.mri_set_vox_val(
                d,
                x as i32,
                (row % h) as i32,
                (row / h) as i32,
                0,
                l.into(),
                0,
            )?;
        }
        Ok(())
    }

    /// `MRImaskLabels(src, mask, dst)`: the source where the mask is white, ambiguous where it is ambiguous, else 0; the
    /// source may be its own destination.
    pub fn mri_mask_labels(
        &mut self,
        src: &mut Mri,
        mask: &mut Mri,
        dst: Dst,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, Some(mask), dst);
        self.clone_dst(&mut v)?;
        let n = extents(v.a());
        let bytes = |m: &Mri| m.kind == types::UCHAR && plain(m, 0) && extents(m) == n;
        if bytes(v.a()) && bytes(v.b()) && bytes(v.d()) {
            let labels: Vec<u8> = frame(v.a(), 0)
                .iter()
                .zip(frame(v.b(), 0))
                .map(|(&v, &m)| match i32::from(m) {
                    AMBIGUOUS => AMBIGUOUS as u8,
                    WHITE => v,
                    _ => 0,
                })
                .collect();
            frame_mut(v.d_mut(), 0).copy_from_slice(&labels);
            return Ok(v.out());
        }
        let [w, h, d] = n.map(|e| e as i32);
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let m = self.mri_get_vox_val(v.b(), x, y, z, 0, 0)?;
                    let value = if m == AMBIGUOUS as f32 {
                        m
                    } else if m == WHITE as f32 {
                        self.mri_get_vox_val(v.a(), x, y, z, 0, 0)?
                    } else {
                        0.0
                    };
                    self.mri_set_vox_val(v.d_mut(), x, y, z, 0, value, 0)?;
                }
            }
        }
        Ok(v.out())
    }

    /// `MRIremoveIslands(src, NULL, w, t)`: a voxel of a window with `t` zeros or more becomes 0, a zero of a window with
    /// `t` other voxels or more [`THICKEN`]; the first `w / 2` slices and rows stay 0.
    pub fn mri_remove_islands(
        &mut self,
        src: &Mri,
        wsize: i32,
        t: i32,
        threads: usize,
    ) -> Result<Mri, Stop> {
        let mut out = self.mri_clone_new(src)?;
        let n = extents(src);
        let [w, h, d] = n;
        if n.contains(&0) {
            return Ok(out);
        }
        let half = (wsize / 2).max(0) as usize;
        let whole = (2 * half as u32 + 1).pow(3);
        let value = |v: f32, on: u32| {
            if v != 0.0 && i64::from(whole - on) >= i64::from(t) {
                0.0
            } else if v == 0.0 && i64::from(on) >= i64::from(t) {
                f32::from(THICKEN)
            } else {
                v
            }
        };
        if src.kind == types::UCHAR && plain(src, 0) && plain(&out, 0) {
            let v = frame(src, 0);
            window_counts(
                v,
                n,
                half,
                frame_mut(&mut out, 0),
                threads,
                |y, z, counts, out| {
                    if y >= half && z >= half {
                        for ((o, &v), &c) in out.iter_mut().zip(&v[(z * h + y) * w..]).zip(counts) {
                            *o = value(v.into(), c) as u8;
                        }
                    }
                },
            );
            return Ok(out);
        }
        let v = self.frame_values(src)?;
        let mut on: Vec<u8> = v.iter().map(|&v| u8::from(v != 0.0)).collect();
        // what each voxel becomes: itself (0), 0 or 200
        let old = on.clone();
        window_counts(&old, n, half, &mut on, threads, |y, z, counts, out| {
            for ((o, &on), &c) in out.iter_mut().zip(&old[(z * h + y) * w..]).zip(counts) {
                let new = value(f32::from(on), c);
                *o = if new == f32::from(on) {
                    0
                } else {
                    1 + u8::from(new != 0.0)
                };
            }
        });
        for z in half..d {
            for y in half..h {
                for x in 0..w {
                    let i = (z * h + y) * w + x;
                    let new = [v[i], 0.0, f32::from(THICKEN)][usize::from(on[i])];
                    self.mri_set_vox_val(&mut out, x as i32, y as i32, z as i32, 0, new, 0)?;
                }
            }
        }
        Ok(out)
    }

    /// `MRIthickenThinWMStrands(T1, mri, mri, thickness, nsegments, wm_hi)`: the strands of `m`, a volume of bytes,
    /// thickened in place.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_thicken_thin_wm_strands(
        &mut self,
        t1: &Mri,
        m: &mut Mri,
        thickness: i32,
        nsegments: i32,
        wm_hi: f32,
        threads: usize,
    ) -> Result<(), Stop> {
        self.put_out(
            format!("MRIthickenThinWMStrands(): thickness={thickness}, nsegments={nsegments}\n")
                .as_bytes(),
        );
        let n = extents(m);
        if m.kind != types::UCHAR || !plain(m, 0) || n.contains(&0) {
            return self.error_exit(
                codes::BAD_PARM,
                b"MRIthickenThinWMStrands: the segmentation must be a volume of bytes",
            );
        }
        let [w, h, _] = n;
        let slices = w * h;
        // 1. the islands removed, then closed
        let closed = {
            let c = self.mri_remove_islands(m, 3, 24, threads)?;
            box_extreme(
                &box_extreme(frame(&c, 0), n, true, threads),
                n,
                false,
                threads,
            )
        };
        // 2. the voxels thin along the rows
        let mut thin = self.mri_clone_new(m)?;
        let low_outside = (m.outside_val as f32) < f32::from(WM_MIN);
        let search = Search {
            limit: thickness.wrapping_add(1),
            outside: low_outside,
        };
        {
            let v = frame(m, 0);
            let jobs = frame_mut(&mut thin, 0)
                .chunks_mut(slices)
                .enumerate()
                .collect();
            each(threads, jobs, |(z, thin): (usize, &mut [u8])| {
                let c = &closed[z * slices..][..slices];
                let v = &v[z * slices..][..slices];
                for (i, t) in thin.iter_mut().enumerate() {
                    if v[i] == 0 {
                        continue;
                    }
                    let (x, y) = (i % w, (i / w) as i32);
                    let at = |r: i32| c[r as usize * w + x];
                    let down = search.run(y, h as i32, -1, at);
                    let up = search.run(y, h as i32, 1, at);
                    if down + up <= f64::from(thickness) {
                        *t = 1;
                    }
                }
            });
        }
        // 3. their segments, dilated five times into the volume
        let mut seg = self.mri_segment(&thin, 1.0, 255.0)?;
        let written = self.gdiag & (DIAG_WRITE | DIAG_VERBOSE) == DIAG_WRITE | DIAG_VERBOSE;
        if written {
            self.write_strands(m, &seg, nsegments, "seg")?;
        }
        for _ in 0..5 {
            self.mri_segment_dilate(&mut seg, m)?;
        }
        if written {
            self.write_strands(m, &seg, nsegments, "dilated_seg")?;
        }
        // 4. the largest segments, one after the other
        let t1_values = Values::of(self, t1, 0)?;
        let shown = self.gdiag & (DIAG_SHOW | DIAG_VERBOSE) == DIAG_SHOW | DIAG_VERBOSE;
        let outside = m.outside_val;
        let (mut total, mut done) = (0i32, 0);
        frame_mut(&mut thin, 0).fill(0);
        let mut last = Box3::empty();
        for k in 0..nsegments {
            let s = seg.max_segment();
            if s < 0 {
                break;
            }
            let thin = frame_mut(&mut thin, 0);
            // the strand before leaves the image
            walk(&last, |x, y, z| {
                thin[(z as usize * h + y as usize) * w + x as usize] = 0;
                true
            });
            let mut g = Grow {
                n,
                v: frame_mut(m, 0),
                thin,
                t1: &t1_values,
                t1_n: extents(t1),
                wm_hi,
                outside,
            };
            let voxels = &seg.segments[s as usize].voxels;
            let mut strand = Box3::empty();
            for v in voxels {
                let [x, y, z] = v.map(i32::from);
                let i = g.i(x, y, z);
                if closed[i] != 0 {
                    g.thin[i] = closed[i];
                    strand.add([x, y, z]);
                }
            }
            let mut invalid = 0;
            let filled = g.widen(voxels, &mut strand, low_outside, || invalid += 1);
            for _ in 0..invalid {
                self.error_printf(
                    codes::BAD_PARM,
                    b"ERROR: MRIthickenThinWMStrands: invalid x,y,z!\n",
                );
            }
            total += filled;
            if shown {
                self.put_err(
                    format!(
                        "{k}: segment {s}, {} voxels, filled = {filled}, total = {total}\n",
                        voxels.len()
                    )
                    .as_bytes(),
                );
            }
            total += g.gaps(&mut strand);
            let holes = g.planar_holes(&strand);
            if shown {
                self.put_err(format!("{holes} planar holes filled\n").as_bytes());
            }
            // (FreeSurfer's total leaves the holes out)
            last = strand;
            seg.ignore(s);
            done += 1;
        }
        self.put_out(format!("  {done:2} segments, {total} filled\n").as_bytes());
        if written {
            self.mri_write(&mut thin, b"thin.mgh", -1)?;
        }
        Ok(())
    }

    /// The diagnostics' images of the largest segments.
    fn write_strands(
        &mut self,
        m: &mut Mri,
        seg: &Segmentation,
        n: i32,
        name: &str,
    ) -> Result<(), Stop> {
        let mut seg = seg.clone();
        for i in 0..n {
            let s = seg.max_segment();
            if s < 0 {
                break;
            }
            if let VolOut::New(mut image) = self.mri_segment_to_image(m, Dst::New, &seg, s)? {
                self.mri_write(&mut image, format!("{name}{i}.mgh").as_bytes(), -1)?;
            }
            seg.ignore(s);
        }
        Ok(())
    }
}
