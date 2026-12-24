// SPDX-License-Identifier: Apache-2.0
//! A volume's dimensions put in another order (`specs/freesurfer-io.md` §138, §160): its three axes with their directions and
//! geometry (`MRIreorder`, `mri_convert -r`), or its four dimensions with the header as it is (`MRIreorder4`,
//! `mri_convert --reorder4`).

use larmorx_core::defects::{FS_166, FS_843, FS_844, FS_845, FS_937, FS_938};

use crate::clib::printf::sprintf_f64;
use crate::filter::each;
use crate::maths::Returned;
use crate::maths::matrix::{MATRIX_REAL, Matrix};
use crate::mri::{Mri, has_size, sizeof, types};
use crate::process::{Process, Stop, codes};
use crate::sse;

/// The side of the squares a plane is moved in where its rows become columns.
const TILE: usize = 32;

/// Where each voxel of a new volume comes from: the source's voxel of its first voxel, and the source's steps (voxels)
/// along its columns, rows, slices and frames.
struct Move {
    first: i64,
    step: [i64; 4],
    /// The new volume's extents.
    to: [usize; 4],
}

impl Move {
    /// Fills `to`'s voxels of `N` bytes from `from`'s.
    fn run<const N: usize>(&self, from: &[u8], to: &mut [u8], threads: usize) {
        let from = from.as_chunks::<N>().0;
        let to = to.as_chunks_mut::<N>().0;
        let [w, h, d, _] = self.to;
        let [sx, sy, sz, sf] = self.step;
        each(
            threads,
            to.chunks_mut(w * h).enumerate().collect(),
            |(i, plane)| {
                let first = self.first + (i % d) as i64 * sz + (i / d) as i64 * sf;
                let at = |x: usize, y: usize| (first + x as i64 * sx + y as i64 * sy) as usize;
                if sx == 1 {
                    for (y, row) in plane.chunks_mut(w).enumerate() {
                        let a = at(0, y);
                        row.copy_from_slice(&from[a..a + w]);
                    }
                    return;
                }
                if sx == -1 {
                    for (y, row) in plane.chunks_mut(w).enumerate() {
                        let a = at(w - 1, y);
                        for (t, f) in row.iter_mut().zip(from[a..a + w].iter().rev()) {
                            *t = *f;
                        }
                    }
                    return;
                }
                for y0 in (0..h).step_by(TILE) {
                    for x0 in (0..w).step_by(TILE) {
                        let x1 = (x0 + TILE).min(w);
                        for y in y0..(y0 + TILE).min(h) {
                            let mut a = first + x0 as i64 * sx + y as i64 * sy;
                            for t in &mut plane[y * w + x0..y * w + x1] {
                                *t = from[a as usize];
                                a += sx;
                            }
                        }
                    }
                }
            },
        );
    }

    /// [`Move::run`] for voxels of `size` bytes.
    fn run_sized(&self, size: usize, from: &[u8], to: &mut [u8], threads: usize) {
        match size {
            1 => self.run::<1>(from, to, threads),
            2 => self.run::<2>(from, to, threads),
            8 => self.run::<8>(from, to, threads),
            _ => self.run::<4>(from, to, threads),
        }
    }
}

/// A volume's extents and frames.
fn extents(m: &Mri) -> [i32; 4] {
    [m.geom.width, m.geom.height, m.geom.depth, m.nframes]
}

/// The steps between the voxels of a volume of these extents.
fn steps(e: [i32; 4]) -> [i64; 4] {
    let [w, h, d, _] = e.map(i64::from);
    [1, w, w * h, w * h * d]
}

impl Process {
    /// An error of a call that began without one.
    fn reorder_error(&mut self, code: i32, message: &str) {
        self.errno = 0;
        self.error_printf(code, message.as_bytes());
    }

    /// `MRIreorder(src, dst, xdim, ydim, zdim)` (§138): the source's columns, rows and slices along the axes `|order[k]|`
    /// (1 columns, 2 rows, 3 slices) of the volume returned, reversed for a negative number; the geometry follows.
    pub fn mri_reorder(
        &mut self,
        src: &Mri,
        dst: Option<&mut Mri>,
        order: [i32; 3],
    ) -> Result<Returned<Mri>, Stop> {
        if self.gdiag != 0 {
            let [x, y, z] = order;
            let text = format!("MRIreorder() -----------\nxdim={x} ydim={y} zdim={z}\n");
            self.put_out(text.as_bytes());
        }
        if !self.axes(order, "MRIreorder")? {
            return Ok(Returned::Nothing);
        }
        let axis = order.map(|o| (o.unsigned_abs() - 1) as usize);
        let e = extents(src);
        let mut fresh = None;
        let is_new = dst.is_none();
        let d = match dst {
            Some(d) => d,
            None => {
                let mut to = [0; 3];
                let mut size = [0.0; 3];
                for k in 0..3 {
                    to[axis[k]] = e[k];
                    size[axis[k]] = src.geom.size(k);
                }
                let mut m = self.mri_alloc_sequence(to[0], to[1], to[2], src.kind, src.nframes)?;
                self.copy_header_into(src, &mut m)?;
                [m.geom.xsize, m.geom.ysize, m.geom.zsize] = size;
                fresh.insert(m)
            }
        };
        self.mri_reorder_vox2ras(src, d, order)?;
        if self.gdiag != 0 {
            for (name, g) in [("src", &src.geom), ("dst", &d.geom)] {
                let mut b = format!("{name} {} {} {}, ", g.width, g.height, g.depth).into_bytes();
                for k in 0..3 {
                    b.extend_from_slice(&sprintf_f64(b"%f", sse::widen(g.size(k))));
                    b.push(if k == 2 { b'\n' } else { b' ' });
                }
                self.put_out(&b);
            }
        }
        if !is_new {
            let to = extents(d);
            for k in 0..3 {
                if to[axis[k]] != e[k] {
                    let what = match k {
                        0 => "width",
                        2 => "depth",
                        _ => [
                            "width != src height",
                            "height != src height",
                            "depth != height",
                        ][axis[1]],
                    };
                    let text = format!("MRIreorder: incorrect dst {what}");
                    self.reorder_error(codes::BAD_PARM, &text);
                    return Ok(Returned::Nothing);
                }
            }
        }
        let done = |fresh: Option<Mri>| match fresh {
            Some(m) => Returned::New(m),
            None => Returned::Output,
        };
        if e.iter().any(|&n| n <= 0) {
            return Ok(done(fresh));
        }
        if !matches!(
            src.kind,
            types::UCHAR | types::SHORT | types::USHRT | types::INT | types::FLOAT
        ) {
            let text = format!("MRIreorder: unsupported voxel format {}", src.kind);
            self.reorder_error(codes::UNSUPPORTED, &text);
            return Ok(Returned::Nothing);
        }
        if d.nframes < src.nframes {
            self.note(
                &FS_844,
                "a reordering into a volume of fewer frames refused (FreeSurfer writes past its slices)",
            );
            let text = format!(
                "MRIreorder: dst has fewer frames ({}) than src ({})",
                d.nframes, src.nframes
            );
            self.reorder_error(codes::BAD_PARM, &text);
            return Ok(Returned::Nothing);
        }
        if src.voxels.is_none() || d.voxels.is_none() {
            self.no_voxels("MRIreorder")?;
            return Ok(Returned::Nothing);
        }
        if d.kind != src.kind && !self.reorder_misplaced(src, d, order) {
            return Ok(Returned::Nothing);
        }
        if d.kind == src.kind {
            // the new volume's steps in the source: its axis `axis[k]` runs along the source's axis `k`
            let own = steps(e);
            let mut mv = Move {
                first: 0,
                step: [0, 0, 0, own[3]],
                to: [0, 0, 0, src.nframes as usize],
            };
            for k in 0..3 {
                mv.to[axis[k]] = e[k] as usize;
                mv.step[axis[k]] = if order[k] < 0 { -own[k] } else { own[k] };
                mv.first += if order[k] < 0 {
                    own[k] * i64::from(e[k] - 1)
                } else {
                    0
                };
            }
            let size = sizeof(src.kind) as usize;
            let bytes = mv.to.iter().product::<usize>() * size;
            let threads = self.io.threads;
            if let (Some(from), Some(to)) = (&src.voxels, &mut d.voxels) {
                mv.run_sized(size, &from[..bytes], &mut to[..bytes], threads);
            }
        }
        Ok(done(fresh))
    }

    /// Whether three axis numbers are 1, 2 and 3 in some order; else FreeSurfer's message (FS-843 for the numbers that
    /// pass its own test by the overflow of an `int`).
    fn axes(&mut self, order: [i32; 3], who: &str) -> Result<bool, Stop> {
        let a = order.map(i32::wrapping_abs);
        let passes = a.iter().fold(1i32, |p, &v| p.wrapping_mul(v)) == 6
            && a.iter().fold(0i32, |s, &v| s.wrapping_add(v)) == 6;
        let mut sorted = a;
        sorted.sort_unstable();
        if sorted == [1, 2, 3] {
            return Ok(true);
        }
        if passes {
            self.note(
                &FS_843,
                format!("{who}: axis numbers that are not 1, 2 and 3 refused (their product and sum overflow to 6; FreeSurfer crashes)"),
            );
            if self.mode().reproduce() {
                self.flush();
                return Err(Stop::Exit(139));
            }
        }
        self.put_out(b"ERROR: replicated/incorrect dimension number\n");
        Ok(false)
    }

    /// FS-845: a destination of another voxel type. Refused; with `reproduce` the source's bytes where FreeSurfer puts
    /// them, as long as they stay in the destination's voxels.
    fn reorder_misplaced(&mut self, src: &Mri, d: &mut Mri, order: [i32; 3]) -> bool {
        let stepped = has_size(d.kind) && d.kind != types::TENSOR;
        if self.mode().reproduce() && stepped {
            let (e, to) = (extents(src), extents(d));
            let (own, size) = (sizeof(src.kind) as usize, sizeof(d.kind) as usize);
            let rows = steps(to);
            let mut place = [0i64; 3];
            let mut writes = Vec::new();
            let mut from = 0;
            for f in 0..e[3] {
                for s in 0..e[2] {
                    for r in 0..e[1] {
                        for c in 0..e[0] {
                            for (k, i) in [c, r, s].into_iter().enumerate() {
                                place[(order[k].unsigned_abs() - 1) as usize] =
                                    i64::from(if order[k] < 0 { e[k] - 1 - i } else { i });
                            }
                            let row =
                                place[1] * rows[1] + place[2] * rows[2] + i64::from(f) * rows[3];
                            writes.push((from, row as usize * size + place[0] as usize * own));
                            from += own;
                        }
                    }
                }
            }
            if let (Some(a), Some(b)) = (&src.voxels, &mut d.voxels)
                && writes.iter().all(|&(_, t)| t + own <= b.len())
            {
                self.note(
                    &FS_845,
                    "a reordering into a volume of another type: the voxels' bytes put as FreeSurfer puts them",
                );
                for (f, t) in writes {
                    b[t..t + own].copy_from_slice(&a[f..f + own]);
                }
                return true;
            }
        }
        if !stepped {
            self.note(
                &FS_166,
                "a reordering into a volume of a type without rows refused",
            );
        }
        self.note(
            &FS_845,
            "a reordering into a volume of another type refused (FreeSurfer misplaces the voxels)",
        );
        let text = format!(
            "MRIreorder: dst type {} differs from src type {}",
            d.kind, src.kind
        );
        self.reorder_error(codes::BAD_PARM, &text);
        false
    }

    /// `MRIreorderVox2RAS(src, dst, xdim, ydim, zdim)` (§138, item 4): the destination's directions and centre for the
    /// source's voxels in this order; 0, or 1 for numbers that are not 1, 2 and 3.
    pub fn mri_reorder_vox2ras(
        &mut self,
        src: &Mri,
        dst: &mut Mri,
        order: [i32; 3],
    ) -> Result<i32, Stop> {
        let mut a = order.map(i32::unsigned_abs);
        a.sort_unstable();
        if a != [1, 2, 3] {
            self.axes(order, "MRIreorderVox2RAS")?;
            return Ok(1);
        }
        let scanner = self.vox2ras_scanner(&src.geom, 0, false)?;
        let mut q = Matrix::zeros(4, 4, MATRIX_REAL);
        for (k, &o) in order.iter().enumerate() {
            let row = k as i32 + 1;
            q.set(row, o.abs(), if o < 0 { -1.0 } else { 1.0 });
            if o < 0 {
                q.set(row, 4, (src.geom.extent(k) - 1) as f32);
            }
        }
        q.set(4, 4, 1.0);
        let Some(m) = self
            .matrix_multiply(Some(&scanner), Some(&q), None)?
            .new_object()
        else {
            return Ok(1);
        };
        if self.gdiag != 0 {
            let back = self.inverse_of(&q)?;
            for (name, m) in [
                ("Msrc", Some(&scanner)),
                ("Q", Some(&q)),
                ("Qinv", back.as_ref()),
                ("Mdst", Some(&m)),
            ] {
                self.put_out(format!("{name} ------------------------\n").as_bytes());
                self.matrix_print(Some(false), m, 5);
            }
        }
        self.set_vox2ras_from_matrix(&mut dst.geom, &m)?;
        Ok(0)
    }

    /// `MRIreorder4(src, order)` (§160): dimension `n` (columns, rows, slices, frames) of the new volume is the source's
    /// dimension `order[n]`; the header stays the source's.
    pub fn mri_reorder4(&mut self, src: &Mri, order: [i32; 4]) -> Result<Option<Mri>, Stop> {
        let e = extents(src);
        if let Some(v) = order.iter().find(|v| !(1..=4).contains(*v)) {
            self.note(
                &FS_937,
                format!("an order value of {v} refused (FreeSurfer reads outside its arrays)"),
            );
            let text = format!("MRIreorder4: order value {v} outside 1 to 4");
            self.reorder_error(codes::BAD_PARM, &text);
            return Ok(None);
        }
        let from = order.map(|o| o as usize - 1);
        let mut sorted = order;
        sorted.sort_unstable();
        let repeated = sorted != [1, 2, 3, 4];
        if repeated {
            let [a, b, c, d] = order;
            if !self.mode().reproduce() {
                self.note(
                    &FS_938,
                    "an order that repeats a dimension refused (FreeSurfer makes a volume of the last voxels written)",
                );
                let text =
                    format!("MRIreorder4: order {a} {b} {c} {d} is not a permutation of 1 2 3 4");
                self.reorder_error(codes::BAD_PARM, &text);
                return Ok(None);
            }
            self.note(
                &FS_938,
                format!("the order {a} {b} {c} {d} repeats a dimension: each voxel at the place its repeated index gives"),
            );
        }
        let to = from.map(|k| e[k]);
        let mut m = self.mri_alloc_sequence(to[0], to[1], to[2], src.kind, to[3])?;
        self.copy_header_into(src, &mut m)?;
        if to.iter().chain(&e).any(|&n| n <= 0) {
            return Ok(Some(m));
        }
        let own = steps(e);
        // the voxels a `float` holds are moved as they are; the others through their values
        let held = match (src.kind, &src.voxels) {
            (types::UCHAR | types::SHORT | types::USHRT | types::FLOAT, Some(_)) => true,
            (types::INT, Some(v)) => v
                .as_chunks::<4>()
                .0
                .iter()
                .all(|b| i32::from_le_bytes(*b).unsigned_abs() <= 1 << 24),
            _ => false,
        };
        let whole = held && !repeated;
        if whole {
            let mv = Move {
                first: 0,
                step: from.map(|k| own[k]),
                to: to.map(|n| n as usize),
            };
            let size = sizeof(src.kind) as usize;
            let threads = self.io.threads;
            if let (Some(a), Some(b)) = (&src.voxels, &mut m.voxels) {
                mv.run_sized(size, a, b, threads);
            }
            return Ok(Some(m));
        }
        for c in 0..e[0] {
            for r in 0..e[1] {
                for s in 0..e[2] {
                    for f in 0..e[3] {
                        let i = [c, r, s, f];
                        let v = self.mri_get_vox_val(src, c, r, s, f, 0)?;
                        let [x, y, z, g] = from.map(|k| i[k]);
                        self.mri_set_vox_val(&mut m, x, y, z, g, v, 0)?;
                    }
                }
            }
        }
        Ok(Some(m))
    }
}
