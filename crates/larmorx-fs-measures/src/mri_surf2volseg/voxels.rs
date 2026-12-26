// SPDX-License-Identifier: Apache-2.0
//! The label of a voxel (`specs/mri_surf2volseg.md` §2.3): by the ribbon, or by the region of the vertex nearest to it.

use larmorx_core::defects::{FS_1949, FS_1954};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::cma::{is_cerebellar_gm, is_cerebral_wm, is_cortex, is_hypo};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::mesh::Lists;
use larmorx_fs_surf::{Columns, Surface};

use super::options::{Options, Task};
use crate::nearest::Nearest;

/// A surface that voxels ask for their nearest vertex.
pub(super) struct Sheet<'a> {
    at: &'a Columns,
    near: Nearest<'a>,
    normal: &'a [[f32; 3]],
}

impl<'a> Sheet<'a> {
    pub fn new(s: &'a Surface, kept: impl Fn(usize) -> bool, normal: &'a [[f32; 3]]) -> Sheet<'a> {
        Sheet {
            at: &s.position,
            near: Nearest::among(&s.position, kept),
            normal,
        }
    }
}

/// One hemisphere, ready.
pub(super) struct Hemisphere<'a> {
    pub white: Sheet<'a>,
    /// None where no voxel asks for it.
    pub pial: Option<Sheet<'a>>,
    /// The vertices of the cortex's label.
    pub marked: Vec<bool>,
    /// Each vertex's region by its place in the table.
    pub place: Vec<i32>,
    pub vertices: usize,
    pub neighbours: &'a Lists<u32>,
    pub offset: i32,
}

/// Numbers of a volume, whatever their type, without their fractions.
#[derive(Clone, Copy)]
struct Numbers<'a> {
    kind: i32,
    bytes: &'a [u8],
    dims: [usize; 3],
}

impl<'a> Numbers<'a> {
    fn of(m: &'a Mri) -> Numbers<'a> {
        let g = &m.geom;
        Numbers {
            kind: m.kind,
            bytes: m.voxels.as_deref().unwrap_or_default(),
            dims: [g.width, g.height, g.depth].map(|n| n.max(0) as usize),
        }
    }

    /// The row `(r, s)`, 0 beyond the volume.
    fn row(&self, r: usize, s: usize, out: &mut [i32]) {
        out.fill(0);
        let [w, h, d] = self.dims;
        if r >= h || s >= d {
            return;
        }
        let at = (s * h + r) * w;
        let n = out.len().min(w);
        let out = &mut out[..n];
        fn each<const N: usize>(b: &[u8], at: usize, out: &mut [i32], of: impl Fn([u8; N]) -> i32) {
            for (to, &v) in out.iter_mut().zip(b.as_chunks::<N>().0.iter().skip(at)) {
                *to = of(v);
            }
        }
        let b = self.bytes;
        match self.kind {
            types::UCHAR => each::<1>(b, at, out, |v| v[0].into()),
            types::SHORT => each::<2>(b, at, out, |v| i16::from_le_bytes(v).into()),
            types::USHRT => each::<2>(b, at, out, |v| u16::from_le_bytes(v).into()),
            types::INT => each::<4>(b, at, out, |v| i32::from_le_bytes(v) as f32 as i32),
            types::FLOAT => each::<4>(b, at, out, |v| f32::from_le_bytes(v) as i32),
            _ => {}
        }
    }
}

/// A vertex found: which, how far, on which hemisphere and surface.
#[derive(Clone, Copy, Debug)]
struct Found {
    vertex: usize,
    far: f32,
    side: usize,
    pial: bool,
}

/// What a voxel's label comes from.
enum Asked {
    Known(i32),
    /// The nearest vertex of the surfaces of a side (of all: none), and on which side of them the voxel should be.
    Search(Option<usize>),
}

/// What a thread keeps from one voxel to the next.
#[derive(Default)]
struct Kept {
    ties: Vec<u32>,
    /// The vertex of the last search on each surface: the next voxel's is near.
    last: [[Option<u32>; 2]; 2],
    seen: Vec<u32>,
    list: Vec<u32>,
    pub counts: Counts,
    /// `--debug`'s lines.
    lines: Option<Vec<u8>>,
}

pub(super) struct Work<'a> {
    task: Task,
    own: Numbers<'a>,
    ribbon: Option<Numbers<'a>>,
    sides: [Option<Hemisphere<'a>>; 2],
    to_ras: [[f32; 4]; 3],
    resolution: f32,
    farthest: f32,
    hops: i32,
    unknown: [i32; 2],
    hypo_as_white: bool,
    reproduce: bool,
}

/// Counted while a slice is labelled.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Counts {
    /// Labels that changed, and the second looks they took.
    pub changed: u64,
    pub checks: u64,
    /// Voxels of the hemisphere not asked for (FS-1951), beside their vertex along an axis on its wrong side (FS-1952), dark spots of the
    /// white matter that are to be left (FS-1953).
    pub other_side: u64,
    pub along: u64,
    pub left: u64,
    /// The colours looked up in the table of regions.
    pub lookups: u64,
}

impl std::ops::Add for Counts {
    type Output = Counts;
    fn add(self, b: Counts) -> Counts {
        Counts {
            changed: self.changed + b.changed,
            checks: self.checks + b.checks,
            other_side: self.other_side + b.other_side,
            along: self.along + b.along,
            left: self.left + b.left,
            lookups: self.lookups + b.lookups,
        }
    }
}

impl<'a> Work<'a> {
    pub fn new(
        p: &mut Process,
        o: &Options,
        segmentation: &'a Mri,
        ribbon: Option<&'a Mri>,
        sides: [Option<Hemisphere<'a>>; 2],
    ) -> Result<Work<'a>, Stop> {
        let m = p.vox2ras_tkreg(&segmentation.geom)?;
        let _ = (&FS_1949, &FS_1954);
        Ok(Work {
            task: o.task(),
            own: Numbers::of(segmentation),
            ribbon: ribbon.map(Numbers::of),
            sides,
            to_ras: [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c))),
            resolution: o.resolution,
            farthest: o.farthest,
            hops: o.hops,
            unknown: o.unknown,
            hypo_as_white: o.hypo_as_white,
            reproduce: p.mode().reproduce(),
        })
    }

    /// The places of a hemisphere's regions, known late.
    pub fn name(&mut self, side: usize, place: Vec<i32>) {
        if let Some(h) = &mut self.sides[side] {
            h.place = place;
        }
    }

    /// A row of the segmentation.
    pub fn row(&self, r: usize, s: usize, out: &mut [i32]) {
        self.own.row(r, s, out);
    }

    /// The labels of slice `s`, as they are stored.
    pub fn slice(&self, s: usize, plane: &mut [[u8; 4]]) -> Counts {
        let w = self.own.dims[0].max(1);
        let mut kept = Kept::default();
        let (mut own, mut ribbon) = (vec![0; w], vec![0; w]);
        for (r, out) in plane.chunks_mut(w).enumerate() {
            self.own.row(r, s, &mut own);
            if let Some(m) = &self.ribbon {
                m.row(r, s, &mut ribbon);
            }
            for (c, to) in out.iter_mut().enumerate() {
                let v = own[c];
                let (label, checks) = self.label([c, r, s], v, ribbon[c], &mut kept);
                *to = label.to_le_bytes();
                if label != v {
                    kept.counts.changed += 1;
                    kept.counts.checks += u64::from(checks);
                }
            }
        }
        kept.counts
    }

    fn place(&self, at: [usize; 3]) -> [f64; 3] {
        let [x, y, z] = at.map(|v| v as f32);
        self.to_ras
            .map(|r| f64::from(0.0 + r[0] * x + r[1] * y + r[2] * z + r[3]))
    }

    /// A voxel's label, and how many times the nearest vertex had it on its wrong side.
    #[inline]
    fn label(&self, at: [usize; 3], own: i32, ribbon: i32, kept: &mut Kept) -> (i32, u8) {
        match self.asked(at, own, ribbon, &mut kept.counts) {
            Asked::Known(label) => (label, 0),
            Asked::Search(side) => {
                let p = self.place(at);
                let (found, checks) = self.find(p, side, kept);
                (self.of_vertex(found, side, own, ribbon, kept), checks)
            }
        }
    }

    fn asked(&self, at: [usize; 3], own: i32, ribbon: i32, counts: &mut Counts) -> Asked {
        let (v, r) = (f64::from(own), f64::from(ribbon));
        let (cortex, white, hypo) = (is_cortex(v), is_cerebral_wm(v), is_hypo(v));
        match self.task {
            Task::Ribbon => {
                if !(cortex || white || hypo || own == 0 || is_cerebellar_gm(v)) {
                    return Asked::Known(own);
                }
                let known = if ribbon == 0 {
                    match () {
                        () if own == 0 || cortex || hypo => Some(0),
                        () if white => None,
                        () => Some(own),
                    }
                } else if is_cortex(r) {
                    match () {
                        () if own == 0 => None,
                        () if cortex => Some(own),
                        () => Some(ribbon),
                    }
                } else if is_cerebral_wm(r) {
                    match () {
                        () if own == 0 => None,
                        () if white || (hypo && !self.hypo_as_white) => Some(own),
                        () => Some(ribbon),
                    }
                } else {
                    None
                };
                known.map_or(Asked::Search(None), Asked::Known)
            }
            Task::Cortex | Task::White => {
                let side = match own {
                    3 if self.task == Task::Cortex => 0,
                    42 if self.task == Task::Cortex => 1,
                    _ if self.task == Task::Cortex => return Asked::Known(own),
                    2 => 0,
                    41 => 1,
                    _ if !hypo => return Asked::Known(own),
                    _ if !self.hypo_as_white => {
                        counts.left += 1;
                        return Asked::Known(if self.reproduce { 0 } else { own });
                    }
                    78 | 88 => 0,
                    79 | 89 => 1,
                    _ => usize::from(self.place(at)[0] > 0.0),
                };
                if self.sides[side].is_some() {
                    return Asked::Search(Some(side));
                }
                counts.other_side += 1;
                match self.task {
                    _ if !self.reproduce => Asked::Known(own),
                    Task::White => Asked::Known(self.unknown[side]),
                    _ => Asked::Known(0),
                }
            }
        }
    }

    /// The nearest vertex, and the second looks taken.
    fn find(&self, p: [f64; 3], side: Option<usize>, kept: &mut Kept) -> (Option<Found>, u8) {
        let mut best: Option<Found> = None;
        let mut checks = 0;
        for (k, h) in self.sides.iter().enumerate() {
            let Some(h) = h.as_ref().filter(|_| side.is_none_or(|s| s == k)) else {
                continue;
            };
            let sheets = [(false, Some(&h.white)), (true, h.pial.as_ref())];
            for (pial, sheet) in sheets {
                let Some(sheet) = sheet else {
                    continue;
                };
                // the cortex lies outside the white surface and inside the pial one, the white matter inside the white one
                let outside = side.map(|_| self.task == Task::Cortex && !pial);
                let last = &mut kept.last[k][usize::from(pial)];
                let (found, checked) = self.on(
                    sheet,
                    p,
                    outside,
                    last,
                    &mut kept.ties,
                    &mut kept.counts.along,
                );
                checks += u8::from(checked);
                let Some((v, far)) = found else {
                    continue;
                };
                if best.is_none_or(|b| far < b.far) {
                    best = Some(Found {
                        vertex: v,
                        far,
                        side: k,
                        pial,
                    });
                }
            }
        }
        (best, checks)
    }

    /// The nearest vertex of a surface that has the voxel on its right side, and whether that took a second look.
    fn on(
        &self,
        sheet: &Sheet,
        p: [f64; 3],
        outside: Option<bool>,
        last: &mut Option<u32>,
        ties: &mut Vec<u32>,
        along: &mut u64,
    ) -> (Option<(usize, f32)>, bool) {
        let Some((v, far)) = sheet.near.beside(p, self.resolution, *last, ties) else {
            return (None, false);
        };
        *last = Some(v as u32);
        let Some(outside) = outside else {
            return (Some((v, far)), false);
        };
        let dot = |v: usize, way: [f64; 3]| {
            let n = sheet.normal[v].map(f64::from);
            n[0] * way[0] + n[1] * way[1] + n[2] * way[2]
        };
        let wrong = |dot: f64| if outside { dot < 0.0 } else { dot > 0.0 };
        let q = sheet.at.at(v).map(f64::from);
        let way = [0, 1, 2].map(|k| p[k] - q[k]);
        // (the angle's sign is that of its sum: the way made one of length 1 first. FreeSurfer's length is another, 0 for a way along an
        // axis but x, and it takes such a way for right)
        let angle = |square: f64| {
            let length = square.sqrt();
            if length == 0.0 {
                0.0
            } else {
                dot(v, way.map(|w| w / length))
            }
        };
        let [x, y, z] = way.map(|w| w * w);
        let (ours, theirs) = (wrong(angle(x + y + z)), wrong(angle(x + y * z)));
        *along += u64::from(ours != theirs);
        if !(if self.reproduce { theirs } else { ours }) {
            return (Some((v, far)), false);
        }
        // (a surface with no vertex on the right side is left out)
        let other = sheet
            .near
            .first_right(p, |v, way| !wrong(dot(v as usize, way)));
        (other.map(|(v, far)| (v, far as f32)), true)
    }

    /// The label that a vertex gives.
    fn of_vertex(
        &self,
        found: Option<Found>,
        side: Option<usize>,
        own: i32,
        ribbon: i32,
        kept: &mut Kept,
    ) -> i32 {
        let Some(f) = found else {
            return match (self.task, side) {
                (Task::White, Some(side)) => self.unknown[side],
                _ => 0,
            };
        };
        let Some(h) = &self.sides[f.side] else {
            return 0;
        };
        if side.is_none() {
            return if h.marked.get(f.vertex) == Some(&true) {
                ribbon
            } else {
                own
            };
        }
        let place = self.region(h, f.vertex, kept);
        match self.task {
            Task::White if place == 0 || f64::from(f.far) > f64::from(self.farthest) => {
                self.unknown[f.side]
            }
            _ if place == 0 => 0,
            _ => place + h.offset,
        }
    }

    /// A vertex's region; without one, that of the first vertex around it that has one, ring by ring.
    fn region(&self, h: &Hemisphere, v: usize, kept: &mut Kept) -> i32 {
        let place = |v: usize| h.place.get(v).copied().unwrap_or(-1);
        kept.counts.lookups += 2;
        if place(v) != -1 {
            return place(v);
        }
        kept.list.clear();
        if v < h.vertices {
            kept.list.push(v as u32);
        }
        kept.seen.clear();
        kept.seen.push(v as u32);
        for _ in 1..self.hops {
            let ring = std::mem::take(&mut kept.list);
            for &v in &ring {
                for &u in h.neighbours.of(v as usize) {
                    if kept.seen.contains(&u) {
                        continue;
                    }
                    kept.counts.lookups += 1;
                    if place(u as usize) != -1 {
                        return place(u as usize);
                    }
                    kept.seen.push(u);
                    kept.list.push(u);
                }
            }
        }
        0
    }

    /// [`Work::label`] with `--debug`'s lines: the label, the voxel's own and the second looks.
    pub fn told(&self, at: [usize; 3], counts: &mut Counts, lines: &mut Vec<u8>) -> i32 {
        let mut kept = Kept {
            counts: *counts,
            lines: Some(std::mem::take(lines)),
            ..Kept::default()
        };
        let w = self.own.dims[0].max(1);
        let (mut own, mut ribbon) = (vec![0; w], vec![0; w]);
        self.own.row(at[1], at[2], &mut own);
        if let Some(m) = &self.ribbon {
            m.row(at[1], at[2], &mut ribbon);
        }
        let v = own[at[0]];
        let (label, checks) = self.label(at, v, ribbon[at[0]], &mut kept);
        *lines = kept.lines.take().unwrap_or_default();
        *counts = kept.counts;
        if label != v {
            counts.changed += 1;
            counts.checks += u64::from(checks);
        }
        label
    }

    /// The first column with a voxel whose vertex is asked for its region.
    pub fn first_asked(&self) -> Option<usize> {
        let [w, h, d] = self.own.dims;
        let mut kept = Kept::default();
        let mut row = vec![0; w];
        let mut first = w;
        for s in 0..d {
            for r in 0..h {
                self.own.row(r, s, &mut row);
                for (c, &v) in row[..first].iter().enumerate() {
                    if let Asked::Search(side) = self.asked([c, r, s], v, 0, &mut kept.counts)
                        && self
                            .find(self.place([c, r, s]), side, &mut kept)
                            .0
                            .is_some()
                    {
                        first = c;
                        break;
                    }
                }
            }
        }
        (first < w).then_some(first)
    }

    /// `--crs-test`: one voxel's lines.
    pub fn one(&self, at: [i32; 3]) -> Vec<u8> {
        let mut lines = Vec::new();
        let inside = (0..3).all(|k| at[k] >= 0 && (at[k] as usize) < self.own.dims[k]);
        if inside {
            self.told(at.map(|v| v as usize), &mut Counts::default(), &mut lines);
        }
        lines
    }
}
