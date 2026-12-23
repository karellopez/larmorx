// SPDX-License-Identifier: Apache-2.0
//! The white-matter border classification (`specs/freesurfer-filter.md` §14): `MRImarkBorderVoxels`,
//! `MRIborderClassifyVoxel`, `MRIreclassify` and `MRIcomputeClassStatistics`.
//!
//! The border labels are two questions a voxel (is a neighbour white? is one not white?), two bits a voxel
//! joined along the slices, the rows and the columns in turn: a few byte operations a voxel instead of 27
//! reads. A window's sums are whole numbers while they stay below 2^24, where single precision holds every
//! one of them: those are summed as integers, a row of the window at a time; larger ones in FreeSurfer's
//! order.

use larmorx_core::wide::{self, Kernel};

use larmorx_core::defects::{FS_549, FS_557, FS_559, FS_560};

use super::{each, extents, frame, frame_mut, map, plain, values};
use crate::clib::printf::sprintf_f64;
use crate::maths::Returned;
use crate::mri::geom::DIAG_SHOW;
use crate::mri::{Mri, types};
use crate::process::{Process, Stop};
use crate::sse;
use crate::volume::{Dst, VolOut, Vols};

/// `MRI_AMBIGUOUS`: a voxel of no class.
pub const AMBIGUOUS: i32 = 128;
/// `MRI_WHITE`: white matter.
pub const WHITE: i32 = 255;
/// `MRI_NOT_WHITE`: not white matter.
pub const NOT_WHITE: i32 = 1;

const B_NOT: u8 = 1;
const B_WHITE: u8 = 2;

/// The whole numbers single precision holds without a gap.
const WHOLE: i64 = 1 << 24;

/// One voxel's classification: the label and the probabilities of white and gray matter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderClass {
    pub label: i32,
    pub pw: f32,
    pub pg: f32,
}

/// What [`Process::mri_compute_class_statistics`] measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClassStatistics {
    pub white_mean: f32,
    pub white_std: f32,
    pub gray_mean: f32,
    pub gray_std: f32,
}

/// `a |= b`, voxel by voxel.
#[inline]
fn join(a: &mut [u8], b: &[u8]) {
    for (a, &b) in a.iter_mut().zip(b) {
        *a |= b;
    }
}

/// Each voxel's bits joined with those of its 3 x 3 x 3 neighbourhood (inside the volume).
pub(crate) fn join_neighbours(bits: &[u8], [w, h, d]: [usize; 3], threads: usize) -> Vec<u8> {
    let mut out = vec![0u8; bits.len()];
    let n = w * h;
    each(
        threads,
        out.chunks_mut(n).enumerate().collect(),
        |(z, o): (usize, &mut [u8])| {
            // over the slices, then the rows, then the columns
            let mut a = bits[z * n..][..n].to_vec();
            if z > 0 {
                join(&mut a, &bits[(z - 1) * n..][..n]);
            }
            if z + 1 < d {
                join(&mut a, &bits[(z + 1) * n..][..n]);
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
                let o = &mut o[y * w..][..w];
                o.copy_from_slice(&r);
                join(&mut o[1..], &r[..w - 1]);
                join(&mut o[..w - 1], &r[1..]);
            }
        },
    );
    out
}

/// The probabilities' exponential: the mode's `expf`, and whether glibc's differs.
#[derive(Clone, Copy)]
struct Exp {
    reproduce: bool,
}

impl Exp {
    fn at(self, x: f32, differs: &mut bool) -> f32 {
        let (a, b) = (
            larmorx_core::math::expf(x),
            larmorx_core::math::expf_glibc(x),
        );
        if a.is_nan() || self.reproduce {
            *differs |= !a.is_nan() && a.to_bits() != b.to_bits();
            return b;
        }
        *differs |= a.to_bits() != b.to_bits();
        a
    }
}

/// The two volumes of a classification: whole-number intensities and the border labels' bits.
struct Window<'a> {
    v: &'a [i32],
    bits: &'a [u8],
    n: [usize; 3],
    exp: Exp,
    /// 32-bit squares that wrap (FS-557), as FreeSurfer's.
    wrap: bool,
}

/// A window's sums of one class.
#[derive(Default)]
struct Sums {
    n: i32,
    sum: i64,
    squares: i64,
}

/// The classifications of one slice, in the widest vectors the processor has.
struct WideSlice<F>(F);

impl<O, F: Fn() -> O> Kernel for WideSlice<F> {
    type Out = O;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> O {
        (self.0)()
    }
}

impl Window<'_> {
    #[inline(always)]
    fn classify(
        &self,
        wsize: i32,
        at: [usize; 3],
        differs: &mut bool,
        wrapped: &mut bool,
    ) -> BorderClass {
        let half = (wsize.wrapping_sub(1)) / 2;
        let [w, h, _] = self.n;
        let centre = (at[2] * h + at[1]) * w + at[0];
        let v = self.v[centre] as f32;
        let (mut gm, mut wm, mut wvar) = (1f32, 1f32, 1f32);
        if half >= 0 {
            let inside = at.iter().zip(self.n).all(|(&c, e)| {
                c as i64 >= i64::from(half) && c as i64 + i64::from(half) < e as i64
            });
            let whole = if inside {
                self.inside(half as usize, at)
            } else {
                None
            };
            let (ng, g, nw, wh, ws) = whole.unwrap_or_else(|| self.in_order(half, at, wrapped));
            if nw != 0 {
                wm = wh / nw as f32;
                wvar = ws / nw as f32 - wm * wm;
            }
            if ng != 0 {
                gm = g / ng as f32;
            }
        }
        let p = |m: f32, differs: &mut bool| {
            let q = v - m;
            self.exp.at(sse::div32(-(q * q), 2.0 * wvar), differs)
        };
        let mut pw = p(wm, differs);
        let mut pg = p(gm, differs);
        let t = sse::add32(pg, pw);
        if !(t.abs() < f32::EPSILON) {
            pg = sse::div32(pg, t);
        }
        pw = sse::div32(pw, t);
        BorderClass {
            label: if pg > pw { NOT_WHITE } else { WHITE },
            pw,
            pg,
        }
    }

    /// The sums of a window inside the volume, when single precision holds them all.
    #[inline(always)]
    fn inside(&self, half: usize, at: [usize; 3]) -> Option<(i32, f32, i32, f32, f32)> {
        let [w, h, _] = self.n;
        let (mut white, mut not) = (Sums::default(), Sums::default());
        let side = 2 * half + 1;
        let (mut most, mut negative) = (0i32, false);
        for z in at[2] - half..=at[2] + half {
            for y in at[1] - half..=at[1] + half {
                let from = (z * h + y) * w + at[0] - half;
                let (v, b) = (&self.v[from..][..side], &self.bits[from..][..side]);
                for (&v, &b) in v.iter().zip(b) {
                    let (g, l) = (i32::from(b & B_NOT), i32::from(b >> 1));
                    not.n += g;
                    white.n += l;
                    let (g, l) = (v & -g, v & -l);
                    not.sum += i64::from(g);
                    white.sum += i64::from(l);
                    white.squares += i64::from(l) * i64::from(l);
                    most = most.max(v);
                    negative |= v < 0;
                }
            }
        }
        // the centre itself is left out
        let (v, b) = (
            self.v[(at[2] * h + at[1]) * w + at[0]],
            self.bits[(at[2] * h + at[1]) * w + at[0]],
        );
        if b & B_NOT != 0 {
            not.n -= 1;
            not.sum -= i64::from(v);
        } else if b & B_WHITE != 0 {
            white.n -= 1;
            white.sum -= i64::from(v);
            white.squares -= i64::from(v) * i64::from(v);
        }
        let whole = !negative
            && most <= 46_340
            && not.sum <= WHOLE
            && white.squares <= WHOLE
            && white.sum <= WHOLE;
        whole.then_some((
            not.n,
            not.sum as f32,
            white.n,
            white.sum as f32,
            white.squares as f32,
        ))
    }

    /// The sums in FreeSurfer's order, each in single precision, the nearest voxel past an edge.
    fn in_order(&self, half: i32, at: [usize; 3], wrapped: &mut bool) -> (i32, f32, i32, f32, f32) {
        let [w, h, d] = self.n;
        let near =
            |c: usize, k: i32, e: usize| (c as i64 + i64::from(k)).clamp(0, e as i64 - 1) as usize;
        let (mut ng, mut nw, mut g, mut wh, mut ws) = (0i32, 0i32, 0f32, 0f32, 0f32);
        for zk in -half..=half {
            let z = near(at[2], zk, d);
            for yk in -half..=half {
                let row = (z * h + near(at[1], yk, h)) * w;
                for xk in -half..=half {
                    if zk == 0 && yk == 0 && xk == 0 {
                        continue;
                    }
                    let i = row + near(at[0], xk, w);
                    let v = self.v[i];
                    if self.bits[i] & B_NOT != 0 {
                        ng += 1;
                        g += v as f32;
                    } else if self.bits[i] & B_WHITE != 0 {
                        nw += 1;
                        wh += v as f32;
                        let square = i64::from(v) * i64::from(v);
                        *wrapped |= square > i64::from(i32::MAX);
                        ws += if self.wrap {
                            v.wrapping_mul(v) as f32
                        } else {
                            square as f32
                        };
                    }
                }
            }
        }
        (ng, g, nw, wh, ws)
    }
}

impl Process {
    /// C's `(int) v` under FS-557: beyond the range or NaN, -2147483648 with `reproduce`, else the
    /// range's end (NaN 0).
    fn int_557(&mut self, v: f64) -> i32 {
        if v > -2147483649.0 && v < 2147483648.0 {
            return v as i32;
        }
        let reproduce = self.mode().reproduce();
        let how = if reproduce {
            "-2147483648, as FreeSurfer's"
        } else {
            "the range's end (0 for NaN)"
        };
        self.note(
            &FS_557,
            format!("the border classification's value NaN or beyond the int range: {how}"),
        );
        if reproduce { i32::MIN } else { v as i32 }
    }

    /// Frame 0's values as whole numbers (`MRIgetVoxVal`, truncated).
    fn whole_values(&mut self, m: &Mri) -> Result<Vec<i32>, Stop> {
        if plain(m, 0) && m.kind == types::UCHAR {
            return Ok(frame(m, 0).iter().map(|&b| i32::from(b)).collect());
        }
        let v = match values(m, 0) {
            Some(v) => v,
            None => self.values_slowly(m, 0)?,
        };
        Ok(v.into_iter().map(|v| self.int_557(f64::from(v))).collect())
    }

    /// Frame `f`'s values by `MRIgetVoxVal`, for a volume that is not plain.
    pub(crate) fn values_slowly(&mut self, m: &Mri, f: i32) -> Result<Vec<f32>, Stop> {
        let (w, h, d) = (m.geom.width, m.geom.height, m.geom.depth);
        let mut out = Vec::new();
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    out.push(self.mri_get_vox_val(m, x, y, z, f, 0)?);
                }
            }
        }
        Ok(out)
    }

    /// The voxels' own classes and the bits of their neighbourhoods, and the counts of border voxels.
    fn border_labels(&mut self, src: &Mri, threads: usize) -> Result<(Vec<u8>, i32, i32), Stop> {
        let n = extents(src);
        let bit = |v: i32| match v {
            NOT_WHITE => B_NOT,
            WHITE => B_WHITE,
            _ => 0,
        };
        // a voxel's own label is rounded, its neighbours' are truncated
        let (own, bits): (Vec<u8>, Vec<u8>) = if src.kind == types::UCHAR {
            self.direct_needs_voxels(src, "MRImarkBorderVoxels")?;
            let b: Vec<u8> = if plain(src, 0) {
                frame(src, 0).iter().map(|&b| bit(b.into())).collect()
            } else {
                self.values_slowly(src, 0)?
                    .into_iter()
                    .map(|v| bit(v as i32))
                    .collect()
            };
            (b.clone(), b)
        } else {
            let v = match values(src, 0) {
                Some(v) => v,
                None => self.values_slowly(src, 0)?,
            };
            v.into_iter()
                .map(|v| {
                    let v = f64::from(v);
                    let own = if v < 0.0 { v - 0.5 } else { v + 0.5 };
                    (bit(self.int_557(own)), bit(self.int_557(v)))
                })
                .unzip()
        };
        let near = if n.contains(&0) {
            Vec::new()
        } else {
            join_neighbours(&bits, n, threads)
        };
        let (mut white, mut not) = (0, 0);
        let labels = own
            .iter()
            .zip(near)
            .map(|(&own, near)| {
                if own & (near >> 1) & 1 != 0 {
                    not += 1;
                    NOT_WHITE as u8
                } else if own & (near << 1) & 2 != 0 {
                    white += 1;
                    WHITE as u8
                } else {
                    AMBIGUOUS as u8
                }
            })
            .collect();
        Ok((labels, white, not))
    }

    /// `100 n / (w h d)` in single precision, as its messages print it.
    fn percent(&mut self, m: &Mri, n: i32) -> String {
        let g = &m.geom;
        let all = g.width.wrapping_mul(g.height).wrapping_mul(g.depth) as f32;
        String::from_utf8_lossy(&sprintf_f64(
            b"%2.2f",
            f64::from(sse::div32(100.0 * n as f32, all)),
        ))
        .into_owned()
    }

    fn border_counts(&mut self, src: &Mri, white: i32, not: i32) {
        if self.gdiag & DIAG_SHOW == 0 {
            return;
        }
        for (name, n) in [("border white: ", white), ("border gray   ", not)] {
            let p = self.percent(src, n);
            self.put_err(format!("{name} {n:8} voxels ({p}%)\n").as_bytes());
        }
    }

    /// `MRImarkBorderVoxels(src, dst)` (§14).
    pub fn mri_mark_border_voxels(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, None, dst);
        self.clone_dst(&mut v)?;
        let (s, d) = (extents(v.a()), extents(v.d()));
        let bytes = v.a().kind == types::UCHAR;
        if bytes && (v.d().kind != types::UCHAR || s.iter().zip(&d).any(|(s, d)| s > d)) {
            let reproduce = self.mode().reproduce();
            let how = if reproduce {
                "written as bytes, as FreeSurfer's"
            } else {
                "refused"
            };
            self.note(&FS_559, format!("border labels of a uchar volume into a volume of another type or a smaller one: {how}"));
            if !reproduce {
                return Ok(VolOut::Nothing);
            }
        }
        let (labels, white, not) = self.border_labels(v.a(), threads)?;
        if labels.is_empty() {
            self.border_counts(v.a(), white, not);
            return Ok(v.out());
        }
        if bytes {
            self.direct_needs_voxels(v.d(), "MRImarkBorderVoxels")?;
        }
        if s == d && v.d().kind == types::UCHAR && plain(v.d(), 0) {
            frame_mut(v.d_mut(), 0).copy_from_slice(&labels);
        } else {
            let mut l = labels.iter();
            for z in 0..s[2] as i32 {
                for y in 0..s[1] as i32 {
                    for x in 0..s[0] as i32 {
                        let label = *l.next().unwrap_or(&0);
                        if bytes {
                            let place = self.row_place(v.d(), x.into(), y.into(), z.into(), 0, 1);
                            self.direct_write(v.d_mut(), place, &[label], "MRImarkBorderVoxels");
                        } else {
                            self.mri_set_vox_val(v.d_mut(), x, y, z, 0, label.into(), 0)?;
                        }
                    }
                }
            }
        }
        self.border_counts(v.a(), white, not);
        Ok(v.out())
    }

    fn wide_window(&mut self, wsize: i32) {
        if wsize > 1001 {
            self.note(&FS_549, "a classification window over 1,001 voxels: the edge voxel past FreeSurfer's index tables");
        }
    }

    fn class_notices(&mut self, differs: bool, wrapped: bool) {
        if differs {
            self.note_glibc07("expf");
        }
        if wrapped {
            let how = if self.mode().reproduce() {
                "wrapped, as FreeSurfer's"
            } else {
                "in 64 bits"
            };
            self.note(
                &FS_557,
                format!("the border classification's squares beyond 32 bits: {how}"),
            );
        }
    }

    /// `MRIborderClassifyVoxel(src, labeled, wsize, x, y, z, &pw, &pg)` (§14) of a voxel of the volume.
    pub fn mri_border_classify_voxel(
        &mut self,
        src: &Mri,
        labeled: &Mri,
        wsize: i32,
        at: [i32; 3],
    ) -> Result<BorderClass, Stop> {
        self.wide_window(wsize);
        let v = self.whole_values(src)?;
        let bits = self.label_bits(labeled, src)?;
        let reproduce = self.mode().reproduce();
        let w = Window {
            v: &v,
            bits: &bits,
            n: extents(src),
            exp: Exp { reproduce },
            wrap: reproduce,
        };
        let (mut differs, mut wrapped) = (false, false);
        let c = w.classify(
            wsize,
            at.map(|c| c.max(0) as usize),
            &mut differs,
            &mut wrapped,
        );
        self.class_notices(differs, wrapped);
        Ok(c)
    }

    /// The classes of a label volume, voxel by voxel of `like`'s extent.
    fn label_bits(&mut self, labeled: &Mri, like: &Mri) -> Result<Vec<u8>, Stop> {
        let bit = |v: i32| match v {
            NOT_WHITE => B_NOT,
            WHITE => B_WHITE,
            _ => 0,
        };
        if extents(labeled) == extents(like) {
            return Ok(self.whole_values(labeled)?.into_iter().map(bit).collect());
        }
        let g = &like.geom;
        let mut out = Vec::new();
        for z in 0..g.depth {
            for y in 0..g.height {
                for x in 0..g.width {
                    let v = self.mri_get_vox_val(labeled, x, y, z, 0, 0)?;
                    out.push(bit(self.int_557(f64::from(v))));
                }
            }
        }
        Ok(out)
    }

    /// `MRIreclassify(src, labeled, dst, wm_low, gray_hi, wsize)` (§14): `dst` none, the labels
    /// themselves ([`Dst::Other`]) or the caller's volume. Returns 0.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_reclassify(
        &mut self,
        src: &Mri,
        labeled: &mut Mri,
        dst: Dst,
        wm_low: f32,
        gray_hi: f32,
        wsize: i32,
        threads: usize,
    ) -> Result<i32, Stop> {
        let g = |v: f32| String::from_utf8_lossy(&sprintf_f64(b"%g", f64::from(v))).into_owned();
        self.put_out(
            format!(
                "MRIreclassify(): wm_low={}, gray_hi={}, wsize={wsize}\n",
                g(wm_low),
                g(gray_hi)
            )
            .as_bytes(),
        );
        self.wide_window(wsize);
        let border = match self.mri_mark_border_voxels(labeled, Dst::New, threads)? {
            VolOut::New(m) => m,
            _ => return Ok(0),
        };
        let n = extents(src);
        let v = self.whole_values(src)?;
        let bits = self.label_bits(&border, src)?;
        drop(border);
        let old: Vec<i32> = self.whole_values(labeled)?;
        let reproduce = self.mode().reproduce();
        let window = Window {
            v: &v,
            bits: &bits,
            n,
            exp: Exp { reproduce },
            wrap: reproduce,
        };
        // (voxel, its label), the searches over several windows, the exponential's and the squares' notices
        struct Slice {
            changed: Vec<(usize, u8)>,
            tested: i32,
            multi: i32,
            differs: bool,
            wrapped: bool,
        }
        let of_slice = |z: usize| {
            let mut s = Slice {
                changed: Vec::new(),
                tested: 0,
                multi: 0,
                differs: false,
                wrapped: false,
            };
            let row = z * n[1] * n[0];
            for y in 0..n[1] {
                for x in 0..n[0] {
                    let i = row + y * n[0] + x;
                    let val = v[i] as f32;
                    if !(val > wm_low && val < gray_hi) {
                        continue;
                    }
                    s.tested += 1;
                    let at = [x, y, z];
                    let c = window.classify(wsize, at, &mut s.differs, &mut s.wrapped);
                    let p = if c.pw > c.pg { c.pw } else { c.pg };
                    let mut label = c.label;
                    if p < 0.7 {
                        s.multi += 1;
                        let (mut pw, mut pg) = (0f32, 0f32);
                        for size in [5, 9, 13, 17] {
                            let c = window.classify(size, at, &mut s.differs, &mut s.wrapped);
                            pw += c.pw;
                            pg += c.pg;
                        }
                        label = if pg > pw { NOT_WHITE } else { WHITE };
                    }
                    s.changed.push((i, label as u8));
                }
            }
            s
        };
        let slices = map(threads, (0..n[2]).collect(), |z| {
            wide::run(WideSlice(|| of_slice(z)))
        });
        let mut labels = old.clone();
        let (mut tested, mut multi, mut changed) = (0i32, 0i32, 0i32);
        let (mut differs, mut wrapped) = (false, false);
        for (z, s) in slices.into_iter().enumerate() {
            self.diag_show_pct_done(sse::div32(z as f32, (n[2] as i32 - 1) as f32), 5);
            tested += s.tested;
            multi += s.multi;
            differs |= s.differs;
            wrapped |= s.wrapped;
            for (i, l) in s.changed {
                let l = i32::from(l);
                changed += i32::from(labels.get(i).copied() != Some(l));
                if let Some(o) = labels.get_mut(i) {
                    *o = l;
                }
            }
        }
        self.class_notices(differs, wrapped);
        let to = match dst {
            Dst::New | Dst::Src => None,
            Dst::Other => Some(labeled),
            Dst::Given(m) => Some(m),
        };
        if let Some(to) = to {
            let mut l = labels.iter();
            for z in 0..n[2] as i32 {
                for y in 0..n[1] as i32 {
                    for x in 0..n[0] as i32 {
                        let v = *l.next().unwrap_or(&0);
                        self.mri_set_vox_val(to, x, y, z, 0, v as f32, 0)?;
                    }
                }
            }
        }
        for (n, what) in [(tested, "tested"), (changed, "changed"), (multi, "")] {
            let p = self.percent(src, n);
            let line = if what.is_empty() {
                format!("  {n:8} multi-scale searches  ({p}%)\n")
            } else {
                format!("  {n:8} voxels {what} ({p}%)\n")
            };
            self.put_out(line.as_bytes());
        }
        Ok(0)
    }

    /// `MRIcomputeClassStatistics(T1, labeled, gray_low, gray_hi, ...)` (§14).
    pub fn mri_compute_class_statistics(
        &mut self,
        t1: &Mri,
        labeled: &mut Mri,
        gray_low: f32,
        gray_hi: f32,
        threads: usize,
    ) -> Result<ClassStatistics, Stop> {
        let border = match self.mri_mark_border_voxels(labeled, Dst::New, threads)? {
            VolOut::New(m) => m,
            _ => {
                return Ok(ClassStatistics {
                    white_mean: 0.0,
                    white_std: 0.0,
                    gray_mean: 0.0,
                    gray_std: 0.0,
                });
            }
        };
        let bits = self.label_bits(&border, t1)?;
        drop(border);
        let (mut lo, mut hi) = (0f32, 0f32);
        self.mri_val_range(t1, &mut lo, &mut hi)?;
        let bins = self.int_557(f64::from(hi).ceil() + 1.0);
        let bins = if hi.is_nan() || f64::from(hi).ceil() + 1.0 > f64::from(i32::MAX) {
            i32::MIN
        } else {
            bins
        };
        let mut hist = Vec::new();
        for _ in 0..2 {
            let mut h = self.histo_alloc(bins)?;
            let r = self.histo_init(Some(&mut h), bins, 0.0, 0.0)?;
            if let Returned::New(new) = r {
                h = new;
            }
            hist.push(h);
        }
        let v = match values(t1, 0) {
            Some(v) => v,
            None => self.values_slowly(t1, 0)?,
        };
        let middle = sse::div32(sse::add32(gray_low, gray_hi), 2.0);
        #[derive(Clone, Copy)]
        struct Class {
            n: i32,
            sum: f64,
            squares: f64,
            min: f64,
            max: f64,
        }
        let mut class = [Class {
            n: 0,
            sum: 0.0,
            squares: 0.0,
            min: 100_000.0,
            max: -100_000.0,
        }; 2];
        let mut dropped = false;
        for (&v, &b) in v.iter().zip(&bits) {
            let k = if b == 0 {
                continue;
            } else {
                usize::from(b & B_NOT != 0)
            };
            let takes = gray_low < 0.0
                || if k == 0 {
                    v >= middle
                } else {
                    v >= gray_low && v <= gray_hi
                };
            if !takes {
                continue;
            }
            let (c, x) = (&mut class[k], sse::widen(v));
            c.n += 1;
            c.sum = sse::add64(c.sum, x);
            c.squares = sse::add64(c.squares, sse::mul64(x, x));
            if x < c.min {
                c.min = x;
            }
            if x > c.max {
                c.max = x;
            }
            let bin = self.nint(x);
            if x.is_nan() || bin < 0 || bin >= hist[k].counts.len() as i32 {
                dropped = true;
            } else {
                hist[k].counts[bin as usize] += 1.0;
            }
        }
        if dropped {
            self.note(&FS_560, "a negative or NaN intensity left out of a class's histogram (FreeSurfer counts it before the histogram)");
        }
        let mut out = [[0f32; 2]; 2];
        for (k, name) in ["CCS WM", "CCS GM"].into_iter().enumerate() {
            let c = class[k];
            let n = f64::from(c.n);
            let mean = sse::div64(c.sum, n);
            let std = sse::sqrt64(sse::sub64(sse::div64(c.squares, n), sse::mul64(mean, mean)));
            let mode = self.histo_find_median(&hist[k]);
            let f = |v: f64| String::from_utf8_lossy(&sprintf_f64(b"%2.1f", v)).into_owned();
            let gap = if k == 0 { "" } else { " " };
            self.put_out(
                format!(
                    "{name} ({}){gap}: {} +- {} [{} --> {}]\n",
                    f(mode),
                    f(mean),
                    f(std),
                    f(c.min),
                    f(c.max)
                )
                .as_bytes(),
            );
            out[k] = [sse::narrow(mean), sse::narrow(std)];
        }
        Ok(ClassStatistics {
            white_mean: out[0][0],
            white_std: out[0][1],
            gray_mean: out[1][0],
            gray_std: out[1][1],
        })
    }
}
