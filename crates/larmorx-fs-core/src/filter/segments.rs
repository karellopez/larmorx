// SPDX-License-Identifier: Apache-2.0
//! The connected segments (`specs/freesurfer-filter.md` §22): `MRIsegment`, `MRImaxsegment`, their dilation,
//! removal, erasure, images and values.
//!
//! The scan finds the regions connected by faces in one walk through the volume, and keeps what the later
//! functions depend on: the order of the segments (the slot each keeps when regions meet) and the order of the voxels in
//! each (a region that joins another is appended to it). A segment's voxels are kept as runs along the rows, and
//! joining two regions joins two chains of runs and two numbers: nothing is labelled twice, and of the
//! label map only the slice before is needed.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use larmorx_core::defects::{FS_577, FS_578, FS_579, FS_581, FS_582};

use super::{extents, plain, row_values};
use crate::diag::double_to_int;
use crate::mri::Mri;
use crate::process::{Process, Stop, codes};
use crate::sse;
use crate::volume::{Dst, VolOut, Vols};

/// One segment: a slot of the table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Segment {
    pub area: f32,
    /// Column, row and slice of each voxel, in the order added.
    pub voxels: Vec<[i16; 3]>,
    pub label: i32,
    /// The scan's flag.
    pub found: i32,
    /// The centroid: `cx`, `cy`, `cz`.
    pub centroid: [f32; 3],
    /// `x0`, `x1`, `y0`, `y1`, `z0`, `z1`.
    pub bounds: [i16; 6],
    pub ignore: bool,
}

/// `MRI_SEGMENTATION`: the table and the number of segments.
#[derive(Clone, Debug, Default)]
pub struct Segmentation {
    pub segments: Vec<Segment>,
    /// The table's length (slots past `segments` are empty: fields 0).
    pub max_segments: i32,
    pub nsegments: i32,
}

/// The scan's first table.
const TABLE: i32 = 8000;
/// A table longer than this reports the memory use (`MRImaxsegment`).
const REPORT: i32 = 8800;
/// No segment: a voxel that is in none.
const NONE: u32 = u32::MAX;
/// The C library's `errno` for "Cannot allocate memory".
const ENOMEM: i32 = 12;
/// How far outside a volume its index tables reach (FS-582).
const MARGIN: i32 = 500;

impl Segmentation {
    /// Slot `s`, when the table has it with fields that are not all 0.
    fn slot(&self, s: usize) -> Option<&Segment> {
        self.segments.get(s)
    }

    /// The first `count` segments.
    fn counted(&self) -> usize {
        (self.nsegments.max(0) as usize).min(self.segments.len())
    }

    /// The compaction: the slots with voxels in their order, each empty slot before one taking its area and voxels; the
    /// table cut at the first empty slot. A table with a count of 0 is left as it is.
    fn compact(&mut self) {
        if self.nsegments <= 0 {
            return;
        }
        let mut to = 0;
        for from in 0..self.segments.len() {
            if self.segments[from].voxels.is_empty() {
                continue;
            }
            if from != to {
                let voxels = std::mem::take(&mut self.segments[from].voxels);
                let area = std::mem::take(&mut self.segments[from].area);
                self.segments[to].voxels = voxels;
                self.segments[to].area = area;
            }
            to += 1;
        }
        if to < self.max_segments.max(0) as usize {
            self.segments.truncate(to);
            self.max_segments = to as i32;
        }
        self.nsegments = self.max_segments;
    }

    /// The bounds and centroid of the first `count` segments.
    fn statistics(&mut self) {
        let n = self.counted();
        for s in &mut self.segments[..n] {
            let mut lo = [10_000i16; 3];
            let mut hi = [-10_000i16; 3];
            let mut sum = [0f32; 3];
            for v in &s.voxels {
                for k in 0..3 {
                    lo[k] = lo[k].min(v[k]);
                    hi[k] = hi[k].max(v[k]);
                    sum[k] += f32::from(v[k]);
                }
            }
            s.bounds = [lo[0], hi[0], lo[1], hi[1], lo[2], hi[2]];
            if !s.voxels.is_empty() {
                sum = sum.map(|v| v / s.voxels.len() as f32);
            }
            s.centroid = sum;
        }
    }

    /// `MRImaxSegmentArea`: the most voxels of any slot (-1 for an empty table).
    pub fn max_area(&self) -> i32 {
        let filled = self.segments.iter().map(|s| s.voxels.len() as i32).max();
        let rest = if self.max_segments > self.segments.len() as i32 {
            0
        } else {
            -1
        };
        filled.unwrap_or(-1).max(rest)
    }

    /// `MRIsegmentMax`: the first segment that is not ignored with the most voxels (above 0), or -1.
    pub fn max_segment(&self) -> i32 {
        let (mut best, mut most) = (-1, 0);
        for (i, s) in self.segments[..self.counted()].iter().enumerate() {
            if !s.ignore && s.voxels.len() > most {
                most = s.voxels.len();
                best = i as i32;
            }
        }
        best
    }

    /// `MRIfindMaxSegmentNumber`: the last segment with the most voxels (0 for none).
    pub fn max_segment_number(&self) -> i32 {
        let (mut best, mut most) = (0, 0);
        for (i, s) in self.segments[..self.counted()].iter().enumerate() {
            if s.voxels.len() >= most {
                most = s.voxels.len();
                best = i as i32;
            }
        }
        best
    }

    /// Slot `s` left out of [`Segmentation::max_segment`]; false when the table has no such slot.
    pub fn ignore(&mut self, s: i32) -> bool {
        if s < 0 || s >= self.max_segments {
            return false;
        }
        let s = s as usize;
        if s >= self.segments.len() {
            self.segments.resize(s + 1, Segment::default());
        }
        self.segments[s].ignore = true;
        true
    }

    /// `MRIsegmentClearIgnoreFlags`.
    pub fn clear_ignore_flags(&mut self) {
        for s in &mut self.segments {
            s.ignore = false;
        }
    }

    /// `MRIcompactSegments`.
    pub fn compact_segments(&mut self) {
        self.compact();
    }

    /// `MRIremoveSmallSegments(seg, n)`: the slots with fewer than `n` voxels emptied (their area kept), the table
    /// compacted.
    pub fn remove_small(&mut self, n: i32) {
        for s in &mut self.segments {
            if (s.voxels.len() as i64) < i64::from(n) {
                s.voxels = Vec::new();
            }
        }
        self.compact();
    }
}

/// A run of voxels along a row, and the run after it in its segment.
#[derive(Clone, Copy)]
struct Run {
    start: u64,
    len: u32,
    next: u32,
}

/// A slot while the scan runs.
#[derive(Clone, Copy)]
struct Open {
    area: f32,
    voxels: u32,
    head: u32,
    tail: u32,
    /// The region's number (its voxels' in the label map).
    root: u32,
}

const EMPTY: Open = Open {
    area: 0.0,
    voxels: 0,
    head: NONE,
    tail: NONE,
    root: NONE,
};

/// The regions met so far.
struct Scan {
    slots: Vec<Open>,
    /// Emptied slots.
    empty: BinaryHeap<Reverse<u32>>,
    count: i32,
    length: i32,
    /// For each region begun: the region it joined (itself: none), and its slot.
    joined: Vec<u32>,
    slot_of: Vec<u32>,
    runs: Vec<Run>,
    vox: f32,
}

impl Scan {
    fn new(vox: f32) -> Scan {
        Scan {
            slots: Vec::new(),
            empty: BinaryHeap::new(),
            count: 0,
            length: TABLE,
            joined: Vec::new(),
            slot_of: Vec::new(),
            runs: Vec::new(),
            vox,
        }
    }

    fn find(&mut self, mut r: u32) -> u32 {
        while self.joined[r as usize] != r {
            let up = self.joined[self.joined[r as usize] as usize];
            self.joined[r as usize] = up;
            r = up;
        }
        r
    }

    /// A longer table.
    fn grow(&mut self) {
        let longer = (f64::from(self.length) * 1.1) as i32;
        self.length = if longer > self.length {
            longer
        } else if self.length < 4000 {
            4000
        } else {
            self.length + 1024
        };
    }

    /// A new region in the first empty slot; its number.
    fn begin(&mut self) -> u32 {
        self.count += 1;
        let slot = match self.empty.pop() {
            Some(Reverse(s)) => s as usize,
            None => {
                self.slots.push(EMPTY);
                self.slots.len() - 1
            }
        };
        let root = self.joined.len() as u32;
        self.joined.push(root);
        self.slot_of.push(slot as u32);
        self.slots[slot] = Open { root, ..EMPTY };
        root
    }

    /// Region `b` joins region `a` (both roots, `a != b`): its voxels after `a`'s.
    fn join(&mut self, a: u32, b: u32) {
        let (sa, sb) = (
            self.slot_of[a as usize] as usize,
            self.slot_of[b as usize] as usize,
        );
        let from = self.slots[sb];
        let to = &mut self.slots[sa];
        if to.voxels == 0 {
            to.head = from.head;
        } else {
            self.runs[to.tail as usize].next = from.head;
        }
        to.tail = from.tail;
        to.voxels += from.voxels;
        to.area += from.area;
        self.slots[sb] = EMPTY;
        self.empty.push(Reverse(sb as u32));
        self.joined[b as usize] = a;
        self.count -= 1;
    }

    /// Voxel `i` (its place in the volume) appended to region `a`.
    #[inline]
    fn append(&mut self, a: u32, i: u64) {
        let s = &mut self.slots[self.slot_of[a as usize] as usize];
        s.voxels += 1;
        s.area += self.vox;
        if s.tail != NONE {
            let t = &mut self.runs[s.tail as usize];
            if t.start + u64::from(t.len) == i {
                t.len += 1;
                return;
            }
        }
        let r = self.runs.len() as u32;
        self.runs.push(Run {
            start: i,
            len: 1,
            next: NONE,
        });
        if s.tail == NONE {
            s.head = r;
        } else {
            self.runs[s.tail as usize].next = r;
        }
        s.tail = r;
    }

    /// The table of the finished scan, `w` columns and `h` rows a slice.
    fn table(self, w: usize, h: usize) -> Segmentation {
        let mut out = Segmentation {
            segments: Vec::with_capacity(self.slots.len()),
            max_segments: self.length,
            nsegments: self.count,
        };
        for s in &self.slots {
            let mut voxels = Vec::with_capacity(s.voxels as usize);
            let mut at = s.head;
            while at != NONE {
                let r = self.runs[at as usize];
                // (a run may go on into the next row)
                let (mut i, end) = (r.start as usize, r.start as usize + r.len as usize);
                while i < end {
                    let (row, x) = (i / w, i % w);
                    let n = (w - x).min(end - i);
                    let (y, z) = ((row % h) as i16, (row / h) as i16);
                    voxels.extend((x..x + n).map(|x| [x as i16, y, z]));
                    i += n;
                }
                at = r.next;
            }
            out.segments.push(Segment {
                area: s.area,
                voxels,
                ..Segment::default()
            });
        }
        out
    }
}

impl Process {
    /// FS-581 (both modes): a volume whose coordinates 16 bits do not hold.
    fn too_wide(&mut self, m: &Mri, name: &str) -> bool {
        let wide = extents(m).iter().any(|&e| e > 32_768);
        if wide {
            self.note(&FS_581, format!("{name} of a volume of more than 32,768 columns, rows or slices: refused (FreeSurfer's 16-bit coordinates wrap)"));
        }
        wide
    }

    /// `MRIsegmentAlloc(n, m)`: `n` empty slots.
    pub fn mri_segment_alloc(&mut self, n: i32, m: i32) -> Result<Segmentation, Stop> {
        let what = if n < 0 {
            Some("mrisegments")
        } else if m < 0 && n > 0 {
            Some("0th voxel list")
        } else {
            None
        };
        if let Some(what) = what {
            self.errno = ENOMEM;
            self.error_exit(
                codes::NO_MEMORY,
                format!("MRIsegmentAlloc: could not alloc {what}").as_bytes(),
            )?;
        }
        Ok(Segmentation {
            segments: Vec::new(),
            max_segments: n.max(0),
            nsegments: 0,
        })
    }

    /// `MRIsegment(mri, low, hi)` (§22).
    pub fn mri_segment(&mut self, m: &Mri, low: f32, hi: f32) -> Result<Segmentation, Stop> {
        self.scan(m, low, hi, false)
    }

    /// `MRImaxsegment(mri, low, hi)` (§22): the values truncated, the segments of less than one hundredth of the
    /// largest's voxels removed. It prints the memory use (Linux) as FreeSurfer does.
    pub fn mri_max_segment(&mut self, m: &Mri, low: f32, hi: f32) -> Result<Segmentation, Stop> {
        self.scan(m, low, hi, true)
    }

    fn scan(&mut self, m: &Mri, low: f32, hi: f32, largest: bool) -> Result<Segmentation, Stop> {
        let name = if largest {
            "MRImaxsegment"
        } else {
            "MRIsegment"
        };
        if self.too_wide(m, name) {
            return Ok(Segmentation::default());
        }
        let g = &m.geom;
        let vox = sse::mul32(sse::mul32(g.xsize, g.ysize), g.zsize);
        let [w, h, d] = extents(m);
        let mut scan = Scan::new(vox);
        let slow = if plain(m, 0) && row_values(m, 0, 0, 0, &mut []) {
            None
        } else {
            Some(self.values_slowly(m, 0)?)
        };
        let reproduce = self.mode().reproduce();
        let mut row = vec![0f32; w];
        let mut left = 0i64;
        if largest {
            let mut odd = None;
            for z in 0..d {
                for y in 0..h {
                    self.row_of(m, slow.as_deref(), y, z, &mut row);
                    for &v in &row {
                        let (i, differs) = double_to_int(f64::from(v), reproduce);
                        let i = i as f32;
                        left += i64::from(i >= low && i <= hi);
                        if differs {
                            odd = Some(v);
                        }
                    }
                }
            }
            if let Some(v) = odd {
                self.to_int(f64::from(v));
            }
        }
        // the regions' numbers of the slice before and of this one
        let mut before = vec![NONE; w * h];
        let mut now = vec![NONE; w * h];
        let mut split = false;
        for z in 0..d {
            for y in 0..h {
                self.row_of(m, slow.as_deref(), y, z, &mut row);
                if largest {
                    for v in &mut row {
                        *v = double_to_int(f64::from(*v), reproduce).0 as f32;
                    }
                }
                let base = ((z * h + y) * w) as u64;
                let (done, line) = now.split_at_mut(y * w);
                let line = &mut line[..w];
                let above = y.checked_sub(1).map(|y| y * w);
                // the numbers the voxel before met, and the region it went to
                let (mut last, mut region) = ([NONE; 2], NONE);
                for x in 0..w {
                    let v = row[x];
                    if !(v >= low && v <= hi) {
                        line[x] = NONE;
                        region = NONE;
                        continue;
                    }
                    let met = [before[y * w + x], above.map_or(NONE, |a| done[a + x])];
                    left -= 1;
                    if region != NONE && met == last {
                        line[x] = region;
                        scan.append(region, base + x as u64);
                        continue;
                    }
                    let mut to = NONE;
                    for r in [met[0], met[1], region] {
                        if r == NONE {
                            continue;
                        }
                        let r = scan.find(r);
                        if to == NONE {
                            to = r;
                        } else if r != to {
                            scan.join(to, r);
                        }
                    }
                    if to == NONE {
                        if scan.count == scan.length {
                            if largest {
                                self.crowded(
                                    &mut scan,
                                    left + 1,
                                    [&mut before, done, &mut line[..x]],
                                );
                            }
                            scan.grow();
                        }
                        to = scan.begin();
                    }
                    scan.append(to, base + x as u64);
                    line[x] = to;
                    region = to;
                    last = met;
                    let slot = scan.slot_of[to as usize];
                    if slot > i16::MAX as u32 {
                        split = true;
                        if reproduce {
                            // the voxels after see this one through the 16-bit number
                            let wrapped = slot as i16;
                            line[x] = if wrapped < 0 {
                                NONE
                            } else {
                                scan.slots[wrapped as usize].root
                            };
                            region = line[x];
                            last = [NONE, NONE - 1];
                        }
                    }
                }
            }
            std::mem::swap(&mut before, &mut now);
        }
        if split {
            let how = if reproduce {
                "wrapped in 16 bits, as FreeSurfer's"
            } else {
                "kept in 32 bits"
            };
            self.note(
                &FS_577,
                format!("more than 32,767 segments at once: their numbers {how}"),
            );
        }
        let mut s = scan.table(w.max(1), h.max(1));
        if largest {
            let most = s.max_area();
            self.heap_usage();
            self.put_out(
                b"\n             removing small segments (less than 1 percent of maxarea).",
            );
            s.remove_small((0.01 * f64::from(most)) as i32);
        } else {
            s.compact();
        }
        s.statistics();
        Ok(s)
    }

    /// Row `(y, z)` of frame 0's values.
    fn row_of(&self, m: &Mri, slow: Option<&[f32]>, y: usize, z: usize, row: &mut [f32]) {
        match slow {
            Some(v) => row.copy_from_slice(&v[(z * extents(m)[1] + y) * row.len()..][..row.len()]),
            None => {
                row_values(m, 0, y, z, row);
            }
        }
    }

    /// The memory use's line (`MRImaxsegment`).
    fn heap_usage(&mut self) {
        let n = self.memory_used();
        if n > 0 {
            self.put_out(format!("\n             heap usage = {n} Kbytes.").as_bytes());
        }
    }

    /// `MRImaxsegment`'s full table: its report and the removal of small segments, `left` voxels still to visit, `maps`
    /// the label map's parts that are still read.
    fn crowded(&mut self, scan: &mut Scan, left: i64, maps: [&mut [u32]; 3]) {
        if scan.length <= REPORT {
            self.memory_used();
            return;
        }
        self.heap_usage();
        let most = scan.slots.iter().map(|s| s.voxels).max().unwrap_or(0);
        self.put_out(format!("\n             current max segment has {most} voxels").as_bytes());
        if left as f64 >= 0.99 * f64::from(most) {
            return;
        }
        self.put_out(b"\n             removing small segments (less than 1 percent of maxarea).");
        let small = (f64::from(most) * 0.01) as u32;
        let reproduce = self.mode().reproduce();
        let old: Vec<u32> = if reproduce {
            scan.slot_of.clone()
        } else {
            Vec::new()
        };
        let kept: Vec<Open> = scan
            .slots
            .iter()
            .copied()
            .filter(|s| s.voxels > 0 && s.voxels >= small)
            .collect();
        let cut = kept.len() < scan.length as usize;
        for s in scan.slots.drain(..) {
            if s.root != NONE {
                scan.slot_of[s.root as usize] = NONE;
            }
        }
        for (i, s) in kept.iter().enumerate() {
            scan.slot_of[s.root as usize] = i as u32;
        }
        scan.slots = kept;
        scan.empty.clear();
        if cut {
            scan.length = scan.slots.len() as i32;
        }
        scan.count = scan.length;
        let how = if reproduce {
            "the voxels already scanned keep the old ones, as FreeSurfer's"
        } else {
            "so are the voxels already scanned"
        };
        self.note(
            &FS_578,
            format!("small segments removed during the scan, the others renumbered: {how}"),
        );
        for v in maps.into_iter().flatten() {
            if *v == NONE {
                continue;
            }
            let r = scan.find(*v);
            *v = if reproduce {
                scan.slots
                    .get(old[r as usize] as usize)
                    .map_or(NONE, |s| s.root)
            } else if scan.slot_of[r as usize] == NONE {
                NONE
            } else {
                r
            };
        }
    }

    /// `MRIeraseSmallSegments(seg, mri, n)`: the voxels of each slot with fewer than `n` voxels set to 0 in every
    /// frame of `mri`; their number.
    pub fn mri_erase_small_segments(
        &mut self,
        seg: &Segmentation,
        m: &mut Mri,
        n: i32,
    ) -> Result<i32, Stop> {
        let mut erased = 0;
        for s in &seg.segments {
            if s.voxels.len() as i64 >= i64::from(n) {
                continue;
            }
            for v in &s.voxels {
                let [x, y, z] = v.map(i32::from);
                if [x, y, z] == self.gvoxel {
                    self.put_out(
                        format!("MRIeraseSmallSegments: erasing ({x}, {y} {z})\n").as_bytes(),
                    );
                }
                for f in 0..m.nframes {
                    self.mri_set_vox_val(m, x, y, z, f, 0.0, 0)?;
                }
                erased += 1;
            }
        }
        Ok(erased)
    }

    /// `MRIsegmentDilate(seg, mri)`.
    pub fn mri_segment_dilate(&mut self, seg: &mut Segmentation, m: &Mri) -> Result<(), Stop> {
        self.dilate_segments(seg, m, None)
    }

    /// `MRIsegmentDilateThreshold(seg, bin, thr, lo, hi)`.
    pub fn mri_segment_dilate_threshold(
        &mut self,
        seg: &mut Segmentation,
        bin: &Mri,
        thr: &Mri,
        lo: i32,
        hi: i32,
    ) -> Result<(), Stop> {
        self.dilate_segments(seg, bin, Some((thr, lo, hi)))
    }

    fn dilate_segments(
        &mut self,
        seg: &mut Segmentation,
        m: &Mri,
        thr: Option<(&Mri, i32, i32)>,
    ) -> Result<(), Stop> {
        let n = extents(m);
        let e = n.map(|e| e as i32);
        let outside = |v: &[i16; 3], by: i32| {
            (0..3).any(|k| i32::from(v[k]) < -by || i32::from(v[k]) >= e[k] + by)
        };
        let count = seg.counted();
        if seg.segments[..count]
            .iter()
            .flat_map(|s| &s.voxels)
            .any(|v| outside(v, MARGIN))
        {
            self.note(&FS_582, "a dilated segment's voxel more than 500 outside the volume: refused (FreeSurfer reads outside its index tables)");
            return Ok(());
        }
        let g = &m.geom;
        let vox = sse::mul32(sse::mul32(g.xsize, g.ysize), g.zsize);
        // which voxels FreeSurfer's image of the segments holds (their value in `m`, never 0 where it is asked)
        let mut taken = vec![false; n[0] * n[1] * n[2]];
        let place = |x: i32, y: i32, z: i32| (z as usize * n[1] + y as usize) * n[0] + x as usize;
        for s in seg.segments.iter() {
            for v in &s.voxels {
                let [x, y, z] = v.map(i32::from);
                if outside(v, 0) {
                    // the image's voxel there: the rules of a voxel outside a volume (nothing is asked of it later)
                    self.mri_get_vox_val(m, x, y, z, 0, 0)?;
                } else {
                    taken[place(x, y, z)] = true;
                }
            }
        }
        const FACES: [[i32; 3]; 6] = [
            [-1, 0, 0],
            [0, -1, 0],
            [0, 0, -1],
            [0, 0, 1],
            [0, 1, 0],
            [1, 0, 0],
        ];
        for s in &mut seg.segments[..count] {
            for i in 0..s.voxels.len() {
                let v = s.voxels[i].map(i32::from);
                for f in FACES {
                    let at: [i32; 3] = std::array::from_fn(|k| (v[k] + f[k]).clamp(0, e[k] - 1));
                    let i = place(at[0], at[1], at[2]);
                    if taken[i] {
                        continue;
                    }
                    let value = match m.inside_vox_val(at[0], at[1], at[2], 0) {
                        Some(v) => v,
                        None => self.mri_get_vox_val(m, at[0], at[1], at[2], 0, 0)?,
                    };
                    if value == 0.0 {
                        continue;
                    }
                    if let Some((t, lo, hi)) = thr {
                        let v = self.mri_get_vox_val(t, at[0], at[1], at[2], 0, 0)?;
                        if !(lo..=hi).contains(&self.to_int(f64::from(v))) {
                            continue;
                        }
                    }
                    taken[i] = true;
                    s.voxels.push(at.map(|c| c as i16));
                    s.area = sse::add32(s.area, vox);
                }
            }
        }
        Ok(())
    }

    /// `MRIsegmentToImage(src, dst, seg, s)`: the source's values at segment `s`'s voxels (every segment for `s` below
    /// 0), the source its own destination allowed.
    pub fn mri_segment_to_image(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        seg: &Segmentation,
        s: i32,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, None, dst);
        self.clone_dst(&mut v)?;
        if s >= seg.nsegments {
            self.error_printf(
                codes::BAD_PARM,
                format!("MRIsegmentToImage: invalid segment #{s}").as_bytes(),
            );
            return Ok(v.out());
        }
        let which = if s < 0 {
            0..seg.counted()
        } else {
            s as usize..s as usize + 1
        };
        for s in &seg.segments[which] {
            for at in &s.voxels {
                let [x, y, z] = at.map(i32::from);
                let value = self.mri_get_vox_val(v.a(), x, y, z, 0, 0)?;
                self.mri_set_vox_val(v.d_mut(), x, y, z, 0, value, 0)?;
            }
        }
        Ok(v.out())
    }

    /// `MRIsetSegmentValue(mri, seg, s, v)`: false for a segment outside the table (FS-579).
    pub fn mri_set_segment_value(
        &mut self,
        m: &mut Mri,
        seg: &Segmentation,
        s: i32,
        value: f32,
    ) -> Result<bool, Stop> {
        if s < 0 || s >= seg.max_segments {
            self.note(&FS_579, format!("MRIsetSegmentValue of segment {s}, outside the table: refused (FreeSurfer reads outside it)"));
            return Ok(false);
        }
        for at in seg.slot(s as usize).map_or(&[][..], |s| &s.voxels) {
            let [x, y, z] = at.map(i32::from);
            self.mri_set_vox_val(m, x, y, z, 0, value, 0)?;
        }
        Ok(true)
    }

    /// `MRIsegmentFill(seg, s, mri, v)`: the voxels of segment `s` of `m`'s segmentation set to `value` in the
    /// destination (without one: zeros of `m`'s form).
    pub fn mri_segment_fill(
        &mut self,
        m: &mut Mri,
        seg: &Segmentation,
        s: i32,
        dst: Dst,
        value: f32,
    ) -> Result<VolOut, Stop> {
        if s < 0 || s >= seg.nsegments {
            self.error_printf(
                codes::BAD_PARM,
                format!("MRIsegmentFill: invalid segment #{s}").as_bytes(),
            );
            return Ok(VolOut::Nothing);
        }
        let mut v = Vols::new(m, None, dst);
        self.clone_dst(&mut v)?;
        self.mri_set_segment_value(v.d_mut(), seg, s, value)?;
        Ok(v.out())
    }
}
