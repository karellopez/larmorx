// SPDX-License-Identifier: Apache-2.0
//! The distance maps (`specs/freesurfer-filter.md` §2 to §6): `MRIextractDistanceMap` and
//! `MRIdistanceTransform`, by fast marching.
//!
//! The order in which the trial points leave FreeSurfer's queue decides the distances where a waiting point's
//! value falls, so the queue is its heap, step by step. What is around it is not: the labels, the boundary and the first
//! values are found a row at a time, and a point's six neighbours are asked for once.

use larmorx_core::defects::{FS_539, FS_540, FS_542, FS_543, FS_544};

use super::{Elem, F32, Values, extents, frame_mut, plain};
use crate::mri::{Mri, types};
use crate::process::{Process, Stop, codes};
use crate::sse;
use crate::volume::{Dst, VolOut, Vols};

/// A voxel's state.
const FAR: u8 = 0;
const TRIAL: u8 = 1;
const ALIVE: u8 = 2;
const FORBIDDEN: u8 = 3;

/// `EDOM`: glibc's `sqrtf` of a number below 0.
const EDOM: i32 = 33;
/// `1e-6f`.
const SLACK: f32 = 1e-6;

/// One pass of the march over a volume. The values of the voxels that wait in the queue are kept together, in slots used again: the queue's
/// comparisons read them all the time, and in the volume they would lie anywhere. A waiting voxel's own place holds its slot's number.
struct March<'a> {
    v: &'a mut [[u8; 4]],
    slot: Vec<f32>,
    /// The voxel of each slot.
    voxel: Vec<u32>,
    free: Vec<u32>,
    state: Vec<u8>,
    n: [usize; 3],
    /// The pass outside (1) or inside (-1) the label.
    inward: bool,
    limit: f32,
    /// FreeSurfer's reading past an axis of one voxel along x (FS-539).
    next_voxel: bool,
    heap: Vec<u32>,
    /// A root of a number below 0 was asked for; an axis of one voxel was met (along x with a voxel after it; elsewhere).
    domain: bool,
    single: [bool; 2],
}

impl March<'_> {
    /// The value of a voxel that is not far.
    #[inline(always)]
    fn value(&self, i: usize) -> f32 {
        if self.state[i] == TRIAL {
            self.slot[u32::from_le_bytes(self.v[i]) as usize]
        } else {
            f32::from_le_bytes(self.v[i])
        }
    }

    #[inline(always)]
    fn set(&mut self, i: usize, v: f32) {
        self.v[i] = v.to_le_bytes();
    }

    /// `s * v`: a sign flip for the inward pass.
    #[inline(always)]
    fn signed(&self, v: f32) -> f32 {
        if self.inward { -v } else { v }
    }

    /// `s * g(i)`: the limit for a far voxel.
    #[inline(always)]
    fn near(&self, i: usize) -> f32 {
        let v = if self.state[i] == FAR {
            self.limit
        } else {
            self.value(i)
        };
        self.signed(v)
    }

    /// The smaller of an axis' two neighbours.
    #[inline(always)]
    fn axis(&mut self, k: usize, c: usize, i: usize, step: usize) -> f32 {
        let e = self.n[k];
        if e == 1 {
            let after = k == 0 && i + 1 < self.v.len();
            self.single[usize::from(!after)] = true;
            return if after && self.next_voxel {
                self.near(i + 1)
            } else {
                self.signed(self.limit)
            };
        }
        if c == 0 {
            self.near(i + step)
        } else if c == e - 1 {
            self.near(i - step)
        } else {
            let (a, b) = (self.near(i + step), self.near(i - step));
            if a < b { a } else { b }
        }
    }

    /// The value of a trial point (§4).
    fn trial(&mut self, i: usize) -> f32 {
        let [w, h, _] = self.n;
        let (x, y, z) = (i % w, i / w % h, i / w / h);
        let mut a = self.axis(0, x, i, 1);
        let mut b = self.axis(1, y, i, w);
        let mut c = self.axis(2, z, i, w * h);
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        if b > c {
            std::mem::swap(&mut b, &mut c);
        }
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        if (a + b + c).is_nan() {
            return self.with_nan(a, b, c);
        }
        let p = a * a + b * b;
        let s = (a + b) + c;
        let d = s * s - ((c * c + p) - 1.0) * 3.0;
        self.domain |= d < 0.0;
        if d >= 0.0 {
            let t = (d.sqrt() + s) / 3.0;
            if SLACK + t >= c {
                return self.signed(t);
            }
        }
        let c = p - 1.0;
        let e = (a + b) * (a + b) - (c + c);
        if e >= 0.0 {
            let t = ((a + b) + e.sqrt()) * 0.5;
            if SLACK + t >= b {
                return self.signed(t);
            }
        }
        self.signed(a + 1.0)
    }

    /// [`March::trial`]'s arithmetic with FreeSurfer's NaN operands.
    fn with_nan(&mut self, a: f32, b: f32, c: f32) -> f32 {
        use sse::{add32, div32, mul32, sqrt32, sub32};
        let (aa, bb) = (mul32(a, a), mul32(b, b));
        let p = if self.inward {
            add32(aa, bb)
        } else {
            add32(bb, aa)
        };
        let s = add32(add32(a, b), c);
        let d = sub32(mul32(s, s), mul32(sub32(add32(mul32(c, c), p), 1.0), 3.0));
        self.domain |= d < 0.0;
        if d >= 0.0 {
            let t = div32(add32(sqrt32(d), s), 3.0);
            if add32(SLACK, t) >= c {
                return self.signed(t);
            }
        }
        let c = sub32(p, 1.0);
        let ab = add32(a, b);
        let e = sub32(mul32(ab, ab), add32(c, c));
        if e >= 0.0 {
            let t = mul32(add32(ab, sqrt32(e)), 0.5);
            if add32(SLACK, t) >= b {
                return self.signed(t);
            }
        }
        self.signed(add32(a, 1.0))
    }

    /// Whether slot `a` leaves the queue after `b`.
    #[inline(always)]
    fn less(&self, a: u32, b: u32) -> bool {
        self.signed(self.slot[a as usize]) > self.signed(self.slot[b as usize])
    }

    fn up(&mut self, mut hole: usize, v: u32) {
        while hole > 0 {
            let parent = (hole - 1) / 2;
            if !self.less(self.heap[parent], v) {
                break;
            }
            self.heap[hole] = self.heap[parent];
            hole = parent;
        }
        self.heap[hole] = v;
    }

    fn push(&mut self, v: u32) {
        self.heap.push(v);
        self.up(self.heap.len() - 1, v);
    }

    fn pop(&mut self) {
        let n = self.heap.len();
        if n > 1 {
            let v = self.heap[n - 1];
            self.heap[n - 1] = self.heap[0];
            let len = n - 1;
            let (mut hole, mut child) = (0, 0);
            while child < (len - 1) / 2 {
                child = 2 * (child + 1);
                if self.less(self.heap[child], self.heap[child - 1]) {
                    child -= 1;
                }
                self.heap[hole] = self.heap[child];
                hole = child;
            }
            if len.is_multiple_of(2) && child == (len - 2) / 2 {
                child = 2 * (child + 1);
                self.heap[hole] = self.heap[child - 1];
                hole = child - 1;
            }
            self.up(hole, v);
        }
        self.heap.pop();
    }

    /// The neighbours of voxel `i` inside the volume, columns, rows, slices, before and after; asked in turn.
    #[inline(always)]
    fn neighbours(&self, i: usize) -> ([usize; 6], usize) {
        let [w, h, d] = self.n;
        let (x, y, z) = (i % w, i / w % h, i / w / h);
        let mut out = [0; 6];
        let mut n = 0;
        for (inside, to) in [
            (x > 0, i.wrapping_sub(1)),
            (x + 1 < w, i + 1),
            (y > 0, i.wrapping_sub(w)),
            (y + 1 < h, i + w),
            (z > 0, i.wrapping_sub(w * h)),
            (z + 1 < d, i + w * h),
        ] {
            if inside {
                out[n] = to;
                n += 1;
            }
        }
        (out, n)
    }

    /// A far voxel becomes a trial one, with its value and a slot in the queue.
    fn wait(&mut self, i: usize) {
        let v = self.trial(i);
        let t = match self.free.pop() {
            Some(t) => {
                self.slot[t as usize] = v;
                self.voxel[t as usize] = i as u32;
                t
            }
            None => {
                self.slot.push(v);
                self.voxel.push(i as u32);
                self.slot.len() as u32 - 1
            }
        };
        self.state[i] = TRIAL;
        self.v[i] = t.to_le_bytes();
        self.push(t);
    }

    fn make_alive(&mut self, i: usize, alive: &mut Vec<u32>) {
        if self.state[i] == FORBIDDEN {
            return;
        }
        self.set(i, if self.inward { -0.5 } else { 0.5 });
        if self.state[i] == FAR {
            self.state[i] = ALIVE;
            alive.push(i as u32);
        }
    }

    /// The pass (§3): `on` the label's voxels, `out` those a mask leaves out.
    fn run(&mut self, on: &[bool], out: Option<&[bool]>) {
        let [w, h, d] = self.n;
        let limit = self.limit.to_le_bytes();
        for (i, &on) in on.iter().enumerate() {
            if on == self.inward {
                self.v[i] = limit;
            } else {
                self.state[i] = FORBIDDEN;
            }
        }
        if let Some(out) = out {
            for (i, _) in out.iter().enumerate().filter(|(_, o)| **o) {
                self.state[i] = FORBIDDEN;
                self.v[i] = limit;
            }
        }
        // the voxels on the boundary
        let mut alive = Vec::new();
        for z in 0..d {
            for y in 0..h {
                let row = (z * h + y) * w;
                let (a, b) = (
                    &on[row..row + w],
                    if y + 1 < h {
                        &on[row + w..row + 2 * w]
                    } else {
                        &on[row..row + w]
                    },
                );
                let c = if z + 1 < d {
                    &on[row + w * h..row + w * h + w]
                } else {
                    a
                };
                // (most rows have none)
                let same = a == b && a == c && a.iter().all(|&v| v == a[0]);
                if same {
                    continue;
                }
                for x in 0..w {
                    let p = a[x];
                    let next = [
                        (x + 1 < w && a[x + 1] != p, 1),
                        (b[x] != p, w),
                        (c[x] != p, w * h),
                    ];
                    for (other, step) in next {
                        if other {
                            self.make_alive(row + x + step, &mut alive);
                        }
                    }
                    if next.iter().any(|n| n.0) {
                        self.make_alive(row + x, &mut alive);
                    }
                }
            }
        }
        for i in alive {
            let (to, n) = self.neighbours(i as usize);
            for &i in &to[..n] {
                if self.state[i] == FAR {
                    self.wait(i);
                }
            }
        }
        while let Some(&t) = self.heap.first() {
            let value = self.slot[t as usize];
            if self.signed(value) >= self.signed(self.limit) {
                for t in std::mem::take(&mut self.heap) {
                    let i = self.voxel[t as usize] as usize;
                    self.state[i] = FAR;
                    self.v[i] = limit;
                }
                break;
            }
            self.pop();
            let i = self.voxel[t as usize] as usize;
            self.state[i] = ALIVE;
            self.set(i, value);
            self.free.push(t);
            let (to, n) = self.neighbours(i);
            for &i in &to[..n] {
                match self.state[i] {
                    FAR => self.wait(i),
                    TRIAL => {
                        let v = self.trial(i);
                        self.slot[u32::from_le_bytes(self.v[i]) as usize] = v;
                    }
                    _ => {}
                }
            }
        }
        if let Some(out) = out {
            for (i, _) in out.iter().enumerate().filter(|(_, o)| **o) {
                self.v[i] = limit;
            }
        }
    }
}

impl Process {
    /// A value as FreeSurfer's integer under FS-542.
    fn int_542(&mut self, v: f64) -> i32 {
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
            &FS_542,
            format!("a distance map's label or mask value NaN or beyond the int range: {how}"),
        );
        if reproduce { i32::MIN } else { v as i32 }
    }

    /// FS-544: an unknown mode, `text` the default's error; false where the call ends.
    fn unknown_mode(&mut self, text: &str) -> Result<bool, Stop> {
        if self.mode().reproduce() {
            self.note(
                &FS_544,
                "a distance map's unknown mode: a map of zeros, as FreeSurfer's",
            );
            return Ok(true);
        }
        self.note(
            &FS_544,
            "a distance map's unknown mode: an error (FreeSurfer gives a map of zeros)",
        );
        self.error_exit(codes::BAD_PARM, text.as_bytes())?;
        Ok(false)
    }

    /// `MRIextractDistanceMap(src, dst, label, max_distance, mode, mask)`: 1 outside, 2 inside, 3 both, 4 both
    /// unsigned.
    pub fn mri_extract_distance_map(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        label: i32,
        max: f32,
        mode: i32,
        mask: Option<&Mri>,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, None, dst);
        let g = &v.a().geom;
        let e = [g.width, g.height, g.depth];
        let max = if max <= 0.0 {
            2i32.wrapping_mul(e[0].max(e[1]).max(e[2])) as f32
        } else {
            max
        };
        if !v.has_dst() {
            let mut m = self.mri_alloc_sequence(e[0], e[1], e[2], types::FLOAT, 1)?;
            self.copy_header_into(v.a(), &mut m)?;
            v.set_dst(m);
        } else {
            let d = &v.d().geom;
            let mut bad = false;
            let mut text = String::new();
            for (name, a, b) in [
                ("width", d.width, e[0]),
                ("height", d.height, e[1]),
                ("depth", d.depth, e[2]),
            ] {
                if a != b {
                    bad = true;
                    text += &format!(
                        "ERROR : incompatible structure with mri_src:\nmri_dst->{name}={a} != mri_src->{name}={b}\n"
                    );
                }
            }
            if v.d().kind != types::FLOAT {
                bad = true;
                text += &format!(
                    "ERROR : incompatible structure with mri_dst:\nmri_dst->type={} != MRI_FLOAT\n",
                    v.d().kind
                );
            }
            if bad {
                self.put_err(text.as_bytes());
                return Ok(v.out());
            }
        }
        if !(1..=4).contains(&mode) {
            let text = format!(
                "MRIextractDistanceMap: unknown mode {mode} (1 outside, 2 inside, 3 both, 4 both unsigned)"
            );
            if !self.unknown_mode(&text)? {
                return Ok(VolOut::Nothing);
            }
        }
        let n = extents(v.a());
        // which voxels are the label's (in place: before the map is cleared)
        let on: Vec<bool> = if mode_marches(mode) {
            let values = Values::of(self, v.a(), 0)?;
            if let Values::Bytes(b) = &values {
                b.iter().map(|&b| i32::from(b) == label).collect()
            } else {
                (0..n[0] * n[1] * n[2])
                    .map(|i| self.int_542(f64::from(values.get(i)).round()) == label)
                    .collect()
            }
        } else {
            Vec::new()
        };
        let out = match mask {
            Some(m) if mode_marches(mode) => Some(self.left_out(m, n)?),
            _ => None,
        };
        if !plain(v.d(), 0) {
            self.direct_needs_voxels(v.d(), "MRIextractDistanceMap")?;
            return Ok(v.out());
        }
        let reproduce = self.mode().reproduce();
        let map = F32::all_mut(frame_mut(v.d_mut(), 0));
        map.fill([0; 4]);
        let (mut domain, mut single) = (false, [false; 2]);
        for inward in [false, true] {
            if mode == 3 || mode == 4 || (mode == 1 && !inward) || (mode == 2 && inward) {
                let mut m = March {
                    v: map,
                    state: vec![FAR; on.len()],
                    n,
                    inward,
                    limit: if inward { -max } else { max },
                    next_voxel: reproduce,
                    heap: Vec::new(),
                    slot: Vec::new(),
                    voxel: Vec::new(),
                    free: Vec::new(),
                    domain: false,
                    single: [false; 2],
                };
                m.run(&on, out.as_deref());
                domain |= m.domain;
                single = [single[0] | m.single[0], single[1] | m.single[1]];
            }
        }
        if mode == 4 {
            for v in map {
                v[3] &= 0x7f;
            }
        }
        if domain {
            self.errno = EDOM;
        }
        if single[0] {
            let how = if reproduce {
                "the next voxel in memory, as FreeSurfer's"
            } else {
                "no neighbour"
            };
            self.note(
                &FS_539,
                format!("a distance along an axis of one voxel: {how}"),
            );
        }
        if single[1] {
            self.note(&FS_540, "a distance along an axis of one voxel: no neighbour (FreeSurfer reads memory outside the volume)");
        }
        Ok(v.out())
    }

    /// The voxels whose mask value truncates to 0.
    fn left_out(&mut self, m: &Mri, n: [usize; 3]) -> Result<Vec<bool>, Stop> {
        let same = extents(m) == n;
        let v = if same {
            self.frame_values(m)?
        } else {
            let mut v = larmorx_core::pages::room(n[0] * n[1] * n[2]);
            for z in 0..n[2] as i32 {
                for y in 0..n[1] as i32 {
                    for x in 0..n[0] as i32 {
                        v.push(self.mri_get_vox_val(m, x, y, z, 0, 0)?);
                    }
                }
            }
            v
        };
        Ok(v.into_iter()
            .map(|v| self.int_542(f64::from(v)) == 0)
            .collect())
    }

    /// `MRIdistanceTransform(src, dst, label, max_dist, mode, mask)`: 1 signed, 2 unsigned, 3 outside, 4 inside; the
    /// distances times the columns' size.
    pub fn mri_distance_transform(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        label: i32,
        max: f32,
        mode: i32,
        mask: Option<&Mri>,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, None, dst);
        if v.has_dst() {
            self.mri_clear(v.d_mut())?;
        } else {
            let g = &v.a().geom;
            let mut m = self.mri_alloc_sequence(g.width, g.height, g.depth, types::FLOAT, 1)?;
            self.copy_header_into(v.a(), &mut m)?;
            v.set_dst(m);
        }
        let reproduce = self.mode().reproduce();
        let inner = match mode {
            1 => 3,
            2 => 4,
            3 => 1,
            4 => {
                let how = if reproduce {
                    "unsigned on both sides, as FreeSurfer's"
                } else {
                    "the distances inside"
                };
                self.note(&FS_543, format!("the inside distance map: {how}"));
                if reproduce { 4 } else { 2 }
            }
            other => {
                let text = format!(
                    "MRIdistanceTransform: unknown mode {other} (DTRANS_MODE_SIGNED 1, UNSIGNED 2, OUTSIDE 3, INSIDE 4)"
                );
                if !self.unknown_mode(&text)? {
                    return Ok(VolOut::Nothing);
                }
                other
            }
        };
        if v.d_is_a() {
            // (the source itself, cleared: its float copy or itself)
            let size = v.a().geom.xsize;
            let mut c = if v.a().kind == types::FLOAT {
                None
            } else {
                self.mri_change_type(v.a(), types::FLOAT, 0.0, 1.0, 1)?
            };
            match &mut c {
                Some(c) => self.mri_extract_distance_map(
                    c,
                    Dst::Given(v.d_mut()),
                    label,
                    max,
                    inner,
                    mask,
                )?,
                None => {
                    self.mri_extract_distance_map(v.d_mut(), Dst::Src, label, max, inner, mask)?
                }
            };
            self.scale_map(v.d_mut(), max, size)?;
            return Ok(v.out());
        }
        let size = v.a().geom.xsize;
        let (a, d) = v.a_and_d();
        // (the values of a source of another type are read as they are: no float copy of the volume)
        self.mri_extract_distance_map(a, Dst::Given(d), label, max, inner, mask)?;
        self.scale_map(d, max, size)?;
        Ok(v.out())
    }

    /// The map's outside value, and every voxel times the columns' size.
    fn scale_map(&mut self, d: &mut Mri, max: f32, size: f32) -> Result<(), Stop> {
        d.outside_val = sse::widen(max);
        if d.kind == types::FLOAT
            && let Some(v) = d.voxels.as_deref_mut()
        {
            for b in F32::all_mut(v) {
                *b = sse::mul32(f32::from_le_bytes(*b), size).to_le_bytes();
            }
            return Ok(());
        }
        self.mri_scalar_mul(d, Dst::Src, size)?;
        Ok(())
    }
}

/// Whether a mode of [`Process::mri_extract_distance_map`] marches.
fn mode_marches(mode: i32) -> bool {
    (1..=4).contains(&mode)
}
