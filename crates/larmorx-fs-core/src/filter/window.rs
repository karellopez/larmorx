// SPDX-License-Identifier: Apache-2.0
//! The window statistics (`specs/freesurfer-filter.md` §11: `MRImean`, `MRIstd`, `MRIstdNonzero`)
//! and the Sobel derivatives (§13): `MRIsobel` and its three filters,
//! `MRIsobelFrame`, `MRIdivergence`, `MRIlaplacian`.
//!
//! A window's sum is a sum in single precision, so its order is part of the result. The voxels of a row have the same
//! order, so their sums run side by side: one voxel of every window at a time, a whole vector of windows together.

use larmorx_core::defects::{FS_554, FS_555, FS_556};
use larmorx_core::wide::{self, Kernel};

use super::{Elem, F32, Values, each, extents, frame, frame_mut, plain};
use crate::mri::{Mri, types};
use crate::process::{Process, Stop, codes};
use crate::sse;
use crate::volume::{Dst, VolOut, Vols};

/// What a window gives.
#[derive(Clone, Copy, PartialEq)]
enum What {
    /// `MRImean`.
    Mean,
    /// `MRIstd`: the root mean square about the centre of the means.
    Std,
    /// `MRIstdNonzero`: over the voxels that are not 0.
    StdNonzero,
}

/// The windows of one row of voxels, side by side.
struct Windows<'a> {
    /// The rows of the window, the columns before and after the row included, slices outermost.
    rows: &'a [&'a [f32]],
    /// The means at the windows' centres.
    means: &'a [f32],
    what: What,
    /// `2h + 1`: the columns of a window.
    side: usize,
    out: &'a mut [f32],
}

impl Kernel for Windows<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        // (as many sums at once as stay in the processor's registers)
        if BYTES >= 64 {
            self.tiled::<64>()
        } else {
            self.tiled::<32>()
        }
    }
}

impl Windows<'_> {
    #[inline(always)]
    fn tiled<const T: usize>(self) {
        let w = self.out.len();
        let count = (self.rows.len() * self.side) as f32;
        let mut x = 0;
        while x < w {
            let n = T.min(w - x);
            let mut sum = [0f32; T];
            let mut many = [0f32; T];
            let mut m = [0f32; T];
            m[..n].copy_from_slice(&self.means[x..x + n]);
            for r in self.rows {
                for k in 0..self.side {
                    let v = &r[x + k..x + k + n];
                    match self.what {
                        What::Mean => {
                            for (s, &v) in sum[..n].iter_mut().zip(v) {
                                *s += v;
                            }
                        }
                        What::Std => {
                            for ((s, &v), &m) in sum[..n].iter_mut().zip(v).zip(&m[..n]) {
                                let d = v - m;
                                *s += d * d;
                            }
                        }
                        What::StdNonzero => {
                            for (((s, c), &v), &m) in
                                sum[..n].iter_mut().zip(&mut many[..n]).zip(v).zip(&m[..n])
                            {
                                let on = !(v.abs() < f32::EPSILON);
                                let d = v - m;
                                *s = if on { *s + d * d } else { *s };
                                *c += f32::from(u8::from(on));
                            }
                        }
                    }
                }
            }
            for (o, (&s, &c)) in self.out[x..x + n].iter_mut().zip(sum.iter().zip(&many)) {
                *o = match self.what {
                    What::Mean => s / count,
                    What::Std => (s / count).sqrt(),
                    What::StdNonzero => {
                        if c == 0.0 {
                            0.0
                        } else {
                            (s / c).sqrt()
                        }
                    }
                };
            }
            x += n;
        }
    }
}

/// One window by FreeSurfer's order, cut at the volume's sides; `None` for a window without a voxel.
fn window(
    v: &[f32],
    n: [usize; 3],
    at: [usize; 3],
    half: i64,
    what: What,
    mean: f32,
) -> Option<f32> {
    let range = |k: usize| {
        let c = at[k] as i64;
        ((c - half).max(0), (c + half).min(n[k] as i64 - 1))
    };
    let ((x0, x1), (y0, y1), (z0, z1)) = (range(0), range(1), range(2));
    let (mut sum, mut count) = (0f32, 0i32);
    for z in z0..=z1 {
        for y in y0..=y1 {
            for x in x0..=x1 {
                let v = v[(z as usize * n[1] + y as usize) * n[0] + x as usize];
                match what {
                    What::Mean => sum = sse::add32(v, sum),
                    What::StdNonzero if v.abs() < f32::EPSILON => continue,
                    _ => {
                        let d = sse::sub32(v, mean);
                        sum = sse::add32(sse::mul32(d, d), sum);
                    }
                }
                count += 1;
            }
        }
    }
    if count == 0 {
        return if what == What::Mean { None } else { Some(0.0) };
    }
    let q = sse::div32(sum, count as f32);
    Some(if what == What::Mean {
        q
    } else {
        sse::sqrt32(q)
    })
}

/// The slices of a volume that a slice's work reads, as floats.
struct Slab {
    v: Vec<f32>,
    /// The first slice, and the extents of the slab.
    first: usize,
    n: [usize; 3],
}

impl Slab {
    /// The slices up to `k` away from slice `z`.
    fn around(v: &Values, [w, h, d]: [usize; 3], z: usize, k: usize) -> Slab {
        let first = z.saturating_sub(k);
        let count = (z + k + 1).min(d) - first;
        let mut s = Slab {
            v: larmorx_core::pages::zeros(w * h * count),
            first,
            n: [w, h, count],
        };
        v.copy(first * w * h, &mut s.v);
        s
    }

    /// Row `y` of slice `z` of the volume.
    fn row(&self, y: usize, z: usize) -> &[f32] {
        let [w, h, _] = self.n;
        &self.v[((z - self.first) * h + y) * w..][..w]
    }
}

/// Every window of a frame into a frame of floats; a voxel whose window gives nothing is left as it is.
fn windows(
    v: &Values,
    n: [usize; 3],
    half: i64,
    what: What,
    means: Option<&Values>,
    threads: usize,
    out: &mut [[u8; 4]],
) {
    let [w, h, d] = n;
    // (a negative window holds no voxel: nothing but the rules of an empty one)
    let k = half.max(0) as usize;
    let jobs = out.chunks_mut(w * h).enumerate().collect();
    each(threads, jobs, |(z, out): (usize, &mut [[u8; 4]])| {
        let s = Slab::around(v, n, z, k.min(d));
        let mut t = vec![0f32; w];
        let mut m = vec![0f32; w];
        for (y, out) in out.chunks_mut(w).enumerate() {
            if let Some(means) = means {
                means.copy((z * h + y) * w, &mut m);
            }
            let mut done = 0..0;
            if half >= 0 && z >= k && z + k < d && y >= k && y + k < h && w > 2 * k {
                let rows: Vec<&[f32]> = (z - k..=z + k)
                    .flat_map(|z| (y - k..=y + k).map(move |y| (y, z)))
                    .map(|(y, z)| s.row(y, z))
                    .collect();
                done = k..w - k;
                wide::run(Windows {
                    rows: &rows,
                    means: &m[done.clone()],
                    what,
                    side: 2 * k + 1,
                    out: &mut t[done.clone()],
                });
            }
            for (x, o) in out.iter_mut().enumerate() {
                if what == What::StdNonzero && m[x] == 0.0 {
                    continue;
                }
                if done.contains(&x) && !t[x].is_nan() {
                    *o = t[x].to_le_bytes();
                } else if let Some(v) = window(&s.v, s.n, [x, y, z - s.first], half, what, m[x]) {
                    // (a NaN keeps FreeSurfer's operand order)
                    *o = v.to_le_bytes();
                }
            }
        }
    });
}

/// The three derivatives.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// A row of one Sobel derivative from the rows it reads.
struct Sobel<'a> {
    /// For x: the row above, the row, the row below. For y and z: the row after, then before, along the axis.
    rows: [&'a [f32]; 3],
    axis: Axis,
    out: &'a mut [f32],
}

impl Kernel for Sobel<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let w = self.out.len();
        let [a, b, c] = self.rows.map(|r| &r[..w]);
        if self.axis == Axis::X {
            for x in 1..w - 1 {
                let left = (a[x - 1] + (b[x - 1] + b[x - 1])) + c[x - 1];
                let right = (a[x + 1] + (b[x + 1] + b[x + 1])) + c[x + 1];
                self.out[x] = (right - left) * 0.125;
            }
        } else {
            for x in 1..w - 1 {
                let (l, m, r) = (a[x - 1] - b[x - 1], a[x] - b[x], a[x + 1] - b[x + 1]);
                self.out[x] = ((r + (m + m)) + l) * 0.125;
            }
        }
    }
}

/// Column `x` of a derivative in the official build's operand orders: `v(c, d)` is column `c`, `d` rows or slices away.
fn sobel_at(axis: Axis, x: i32, v: impl Fn(i32, i32) -> f32) -> f32 {
    use sse::{add32, mul32, sub32};
    let twice = |v: f32| add32(v, v);
    if axis == Axis::X {
        // the columns' sums, each made once: the first two in orders of their own
        let sum = |c: i32| {
            let (t, m, b) = (v(c, -1), twice(v(c, 0)), v(c, 1));
            match c {
                0 => add32(add32(m, t), b),
                1 => add32(add32(t, m), b),
                _ => add32(b, add32(m, t)),
            }
        };
        return mul32(sub32(sum(x + 1), sum(x - 1)), 0.125);
    }
    let d = |c: i32| sub32(v(c, 1), v(c, -1));
    mul32(add32(add32(twice(d(x)), d(x + 1)), d(x - 1)), 0.125)
}

impl Process {
    /// The destination of a window function: false for one that is not float.
    fn window_dst(&mut self, v: &mut Vols, frames: i32, name: Option<&str>) -> Result<bool, Stop> {
        if !v.has_dst() {
            let d = self.new_with_header(v.a(), types::FLOAT, frames)?;
            v.set_dst(d);
        } else if let Some(name) = name
            && v.d().kind != types::FLOAT
        {
            self.error_printf(
                codes::UNSUPPORTED,
                format!("{name}: dst must be MRI_FLOAT").as_bytes(),
            );
            return Ok(false);
        }
        Ok(true)
    }

    /// `MRImean(src, dst, wsize)`: the mean of the voxels of each voxel's window that lie in the volume.
    pub fn mri_mean(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        wsize: i32,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, None, dst);
        let frames = v.a().nframes;
        self.window_dst(&mut v, frames, None)?;
        let half = i64::from(wsize.wrapping_sub(1) / 2);
        for f in 0..frames {
            self.window_frame(&mut v, f, half, What::Mean, None, threads)?;
        }
        Ok(v.out())
    }

    fn window_frame(
        &mut self,
        v: &mut Vols,
        f: i32,
        half: i64,
        what: What,
        means: Option<&Values>,
        threads: usize,
    ) -> Result<(), Stop> {
        let n = extents(v.a());
        if n.contains(&0) {
            return Ok(());
        }
        if v.d().kind == types::FLOAT && extents(v.d()) == n && plain(v.d(), f) && !v.d_is_a() {
            let (a, d) = v.a_and_d();
            let values = Values::of(self, a, f)?;
            windows(
                &values,
                n,
                half,
                what,
                means,
                threads,
                F32::all_mut(frame_mut(d, f)),
            );
            return Ok(());
        }
        // (the source itself, or a destination of another form: the results first)
        let mut out = vec![[0u8; 4]; n[0] * n[1] * n[2]];
        for z in 0..n[2] {
            for y in 0..n[1] {
                for x in 0..n[0] {
                    let v = self.mri_get_vox_val(v.d(), x as i32, y as i32, z as i32, f, 0)?;
                    out[(z * n[1] + y) * n[0] + x] = v.to_le_bytes();
                }
            }
        }
        windows(
            &Values::of(self, v.a(), f)?,
            n,
            half,
            what,
            means,
            threads,
            &mut out,
        );
        for (i, v_new) in out.iter().enumerate() {
            let (x, y, z) = (i % n[0], i / n[0] % n[1], i / n[0] / n[1]);
            self.mri_set_vox_val(
                v.d_mut(),
                x as i32,
                y as i32,
                z as i32,
                f,
                f32::from_le_bytes(*v_new),
                0,
            )?;
        }
        Ok(())
    }

    /// `MRIstd(src, dst, mean, wsize)`: the deviation of each voxel's window from `mean` at its centre.
    pub fn mri_std(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        mean: &Mri,
        wsize: i32,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        self.std(src, dst, mean, wsize, What::Std, threads)
    }

    /// `MRIstdNonzero(src, dst, mean, wsize)`: over the voxels that are not 0; voxels whose mean is 0 are left as they are.
    pub fn mri_std_nonzero(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        mean: &Mri,
        wsize: i32,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        self.std(src, dst, mean, wsize, What::StdNonzero, threads)
    }

    fn std(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        mean: &Mri,
        wsize: i32,
        what: What,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, None, dst);
        if !self.window_dst(&mut v, 1, Some("MRIstd"))? {
            return Ok(v.out());
        }
        let n = extents(v.a());
        let means = if extents(mean) == n {
            Values::of(self, mean, 0)?
        } else {
            let mut out = Vec::new();
            for z in 0..n[2] as i32 {
                for y in 0..n[1] as i32 {
                    for x in 0..n[0] as i32 {
                        out.push(self.mri_get_vox_val(mean, x, y, z, 0, 0)?);
                    }
                }
            }
            Values::Own(out)
        };
        self.window_frame(&mut v, 0, i64::from(wsize / 2), what, Some(&means), threads)?;
        Ok(v.out())
    }

    /// `MRIxSobel`, `MRIySobel` or `MRIzSobel(src, dst, frame)`: the derivative of frame 0 into frame `f` of the
    /// destination.
    pub fn mri_sobel_axis(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        axis: Axis,
        f: i32,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, None, dst);
        self.window_dst(&mut v, 1, None)?;
        let (s, d) = (extents(v.a()), extents(v.d()));
        let bytes = v.a().kind == types::UCHAR;
        if bytes && v.d().kind != types::FLOAT {
            let name = match axis {
                Axis::X => "MRIxSobel",
                Axis::Y => "MRIySobel",
                Axis::Z => "MRIzSobel",
            };
            let msg = format!(
                "{name}: unsupported src or dst type ({} or {})",
                v.a().kind,
                v.d().kind
            );
            self.error_printf(codes::UNSUPPORTED, msg.as_bytes());
            return Ok(VolOut::Nothing);
        }
        let holds = s.iter().zip(&d).all(|(s, d)| s <= d)
            && (0..v.d().nframes).contains(&f)
            && v.d().kind == types::FLOAT;
        if !holds {
            let reproduce = self.mode().reproduce();
            let how = if reproduce {
                "floats written into other voxels' bytes, as FreeSurfer's"
            } else {
                "refused"
            };
            self.note(&FS_555, format!("a Sobel derivative into a smaller volume, one without the frame or one that is not float: {how}"));
            if !reproduce {
                return Ok(VolOut::Nothing);
            }
        }
        let [w, h, depth] = s;
        if w < 3 || if axis == Axis::Z { depth < 3 } else { h < 3 } {
            return Ok(v.out());
        }
        // the rows and slices with a derivative
        let (ys, zs) = if axis == Axis::Z {
            (0..h, 1..depth - 1)
        } else {
            (1..h - 1, 0..depth)
        };
        let line = |s: &Slab, y: usize, z: usize, out: &mut [f32]| {
            let rows = match axis {
                Axis::X => [s.row(y - 1, z), s.row(y, z), s.row(y + 1, z)],
                Axis::Y => [s.row(y + 1, z), s.row(y - 1, z), s.row(y, z)],
                Axis::Z => [s.row(y, z + 1), s.row(y, z - 1), s.row(y, z)],
            };
            wide::run(Sobel { rows, axis, out });
            for (x, o) in out.iter_mut().enumerate().take(w - 1).skip(1) {
                if o.is_nan() {
                    *o = sobel_at(axis, x as i32, |c, d| {
                        let row = match (axis, d) {
                            (Axis::X, 0) | (Axis::Y | Axis::Z, 0) => s.row(y, z),
                            (Axis::Z, d) => s.row(y, (z as i32 + d) as usize),
                            (_, d) => s.row((y as i32 + d) as usize, z),
                        };
                        row[c as usize]
                    });
                }
            }
        };
        let reach = usize::from(axis == Axis::Z);
        if holds && s == d && plain(v.d(), f) && !v.d_is_a() {
            let (a, to) = v.a_and_d();
            let values = Values::of(self, a, 0)?;
            let jobs: Vec<_> = F32::all_mut(frame_mut(to, f))
                .chunks_mut(w * h)
                .enumerate()
                .filter(|(z, _)| zs.contains(z))
                .collect();
            each(threads, jobs, |(z, out)| {
                let slab = Slab::around(&values, s, z, reach);
                let mut t = vec![0f32; w];
                for y in ys.clone() {
                    line(&slab, y, z, &mut t);
                    for (o, v) in out[y * w + 1..][..w - 2].iter_mut().zip(&t[1..w - 1]) {
                        *o = v.to_le_bytes();
                    }
                }
            });
            return Ok(v.out());
        }
        let values = Values::Own(self.frame_values(v.a())?);
        self.direct_needs_voxels(v.d(), "MRIsobel")?;
        let mut t = vec![0f32; w];
        for z in zs {
            let slab = Slab::around(&values, s, z, reach);
            for y in ys.clone() {
                line(&slab, y, z, &mut t);
                for (x, value) in t.iter().enumerate().take(w - 1).skip(1) {
                    let place = self.place_of(v.d(), x as i64, y as i64, z as i64, f.into(), 4);
                    self.direct_write(v.d_mut(), place, &value.to_le_bytes(), "MRIsobel");
                }
            }
        }
        Ok(v.out())
    }

    /// `MRIsobel(src, grad, mag)`: the three derivatives into frames 0, 1 and 2 of `grad` (the caller's, or
    /// a new volume, which is returned), and their magnitude into `mag`.
    pub fn mri_sobel(
        &mut self,
        src: &mut Mri,
        grad: Option<&mut Mri>,
        mag: Option<&mut Mri>,
        threads: usize,
    ) -> Result<Option<Mri>, Stop> {
        let mut made = None;
        let grad = match grad {
            Some(g) => g,
            None => made.insert(self.new_with_header(src, types::FLOAT, 3)?),
        };
        for (f, axis) in [Axis::X, Axis::Y, Axis::Z].into_iter().enumerate() {
            self.mri_sobel_axis(src, Dst::Given(grad), axis, f as i32, threads)?;
        }
        let Some(mag) = mag else {
            return Ok(made);
        };
        let n = extents(src);
        let holds = |m: &Mri, frames: i32| {
            extents(m).iter().zip(n).all(|(&m, s)| m >= s) && m.nframes >= frames
        };
        if !holds(grad, 3) || !holds(mag, 1) {
            let reproduce = self.mode().reproduce();
            let how = if reproduce {
                "FreeSurfer's places"
            } else {
                "refused"
            };
            self.note(&FS_555, format!("a gradient's magnitude from or into a smaller volume, or one without its frames: {how}"));
            if !reproduce {
                return Ok(made);
            }
        }
        let magnitude = |[x, y, z]: [f32; 3]| {
            use sse::{add32, mul32};
            sse::sqrt32(add32(mul32(z, z), add32(mul32(x, x), mul32(y, y))))
        };
        let float = |m: &Mri, frames: i32| {
            m.kind == types::FLOAT && extents(m) == n && plain(m, frames - 1)
        };
        if !n.contains(&0) && float(grad, 3) && float(mag, 1) {
            let g: [&[[u8; 4]]; 3] = std::array::from_fn(|f| F32::all(frame(grad, f as i32)));
            let size = n[0] * n[1];
            each(
                threads,
                F32::all_mut(frame_mut(mag, 0))
                    .chunks_mut(size)
                    .enumerate()
                    .collect(),
                |(z, out): (usize, &mut [[u8; 4]])| {
                    let g = g.map(|g| &g[z * size..][..size]);
                    for (i, o) in out.iter_mut().enumerate() {
                        let v = g.map(|g| f32::from_le_bytes(g[i]));
                        let m = (v[2] * v[2] + (v[0] * v[0] + v[1] * v[1])).sqrt();
                        *o = if m.is_nan() { magnitude(v) } else { m }.to_le_bytes();
                    }
                },
            );
            return Ok(made);
        }
        let [w, h, d] = n.map(|e| e as i32);
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let mut v = [0f32; 3];
                    for (f, v) in v.iter_mut().enumerate() {
                        *v = self.mri_get_vox_val(grad, x, y, z, f as i32, 0)?;
                    }
                    self.mri_set_vox_val(mag, x, y, z, 0, magnitude(v), 0)?;
                }
            }
        }
        Ok(made)
    }

    /// `MRIsobelFrame(src, grad, mag, frame)`: [`Process::mri_sobel`] of one frame.
    pub fn mri_sobel_frame(
        &mut self,
        src: &mut Mri,
        grad: Option<&mut Mri>,
        mag: Option<&mut Mri>,
        f: i32,
        threads: usize,
    ) -> Result<Option<Mri>, Stop> {
        match self.mri_copy_frame(src, Dst::New, f, 0)? {
            VolOut::New(mut one) => self.mri_sobel(&mut one, grad, mag, threads),
            _ => Ok(None),
        }
    }

    /// `MRIdivergence(src, div)`: the sum of the three derivatives. FreeSurfer returns a new volume and leaves a given one
    /// as it is (FS-556); by default the given one is filled and returned.
    pub fn mri_divergence(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let given = !matches!(dst, Dst::New);
        let Some(g) = self.mri_sobel(src, None, None, threads)? else {
            return Ok(VolOut::Nothing);
        };
        let reproduce = self.mode().reproduce();
        if given {
            let how = if reproduce {
                "left as it is, as FreeSurfer's"
            } else {
                "filled and returned"
            };
            self.note(
                &FS_556,
                format!("the divergence's given destination: {how}"),
            );
        }
        let mut v = Vols::new(src, None, if reproduce { Dst::New } else { dst });
        self.window_dst(&mut v, 1, None)?;
        let [w, h, d] = extents(v.a()).map(|e| e as i32);
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let mut sum = 0f64;
                    for f in 0..3 {
                        let v = sse::widen(self.mri_get_vox_val(&g, x, y, z, f, 0)?);
                        sum = if f == 0 { v } else { sse::add64(sum, v) };
                    }
                    self.mri_set_vox_val(v.d_mut(), x, y, z, 0, sse::narrow(sum), 0)?;
                }
            }
        }
        Ok(v.out())
    }

    /// `MRIlaplacian(src, lap)`: the six face neighbours (the nearest voxel past an edge) less six times the voxel.
    pub fn mri_laplacian(&mut self, src: &mut Mri, dst: Dst) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, None, dst);
        if !v.has_dst() {
            let d = self.mri_clone_different_type(v.a(), types::FLOAT)?;
            v.set_dst(d);
        }
        let n = [v.a().geom.width, v.a().geom.height, v.a().geom.depth];
        let reproduce = self.mode().reproduce();
        if v.a().nframes > 1 {
            let how = if reproduce {
                "frame 0's, as FreeSurfer's"
            } else {
                "the frame's own"
            };
            self.note(
                &FS_554,
                format!("the Laplacian of several frames: the centre voxel is {how}"),
            );
        }
        for f in 0..v.a().nframes {
            for z in 0..n[2] {
                for y in 0..n[1] {
                    for x in 0..n[0] {
                        let c =
                            self.mri_get_vox_val(v.a(), x, y, z, if reproduce { 0 } else { f }, 0)?;
                        let mut sum = sse::mul32(c, -6.0);
                        for (i, (k, s)) in [(0, -1), (0, 1), (1, -1), (1, 1), (2, -1), (2, 1)]
                            .into_iter()
                            .enumerate()
                        {
                            let mut p = [x, y, z];
                            p[k] = (p[k] + s).clamp(0, n[k] - 1);
                            let q = self.mri_get_vox_val(v.a(), p[0], p[1], p[2], f, 0)?;
                            sum = if i % 2 == 0 {
                                sse::add32(sum, q)
                            } else {
                                sse::add32(q, sum)
                            };
                        }
                        self.mri_set_vox_val(v.d_mut(), x, y, z, f, sum, 0)?;
                    }
                }
            }
        }
        Ok(v.out())
    }
}
