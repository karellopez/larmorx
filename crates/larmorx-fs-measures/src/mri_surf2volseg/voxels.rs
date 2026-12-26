// SPDX-License-Identifier: Apache-2.0
//! The label of a voxel (`specs/mri_surf2volseg.md` §2.3): by the ribbon, or by the region of the vertex nearest to it.

use larmorx_fs_core::clib::printf::sprintf_f64;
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
    /// Its colour's number, as the annotation has it.
    pub code: &'a [i32],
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

/// A vertex found: which, how far, on which hemisphere.
#[derive(Clone, Copy, Debug)]
struct Found {
    vertex: usize,
    far: f32,
    side: usize,
}

/// What a voxel's label comes from.
enum Asked {
    Known(i32),
    /// The nearest vertex of the surfaces of a side (of all: none), and on which side of them the voxel should be.
    Search(Option<usize>),
}

/// The last search's vertex: its hemisphere and surface (1, 2) and its distance.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Last {
    on: [i32; 2],
    far: f64,
}

/// C's `%g`.
fn g(v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(b"%g", v)).into_owned()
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
    /// The labels below 256 that stay whatever the surfaces are.
    stays: [bool; 256],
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
            stays: std::array::from_fn(|l| {
                let v = l as f64;
                let white = is_cerebral_wm(v) || is_hypo(v);
                match o.task() {
                    Task::Ribbon => l != 0 && !is_cortex(v) && !white && !is_cerebellar_gm(v),
                    Task::Cortex => !is_cortex(v),
                    Task::White => !white,
                }
            }),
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
                let nothing = self.task == Task::Ribbon && v == 0 && ribbon[c] == 0;
                if nothing || usize::try_from(v).is_ok_and(|v| v < 256 && self.stays[v]) {
                    *to = v.to_le_bytes();
                    continue;
                }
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
        let of = |k: usize| {
            self.sides[k]
                .as_ref()
                .filter(|_| side.is_none_or(|s| s == k))
        };
        // the vertices of the last voxel are near: none farther than the nearest of them matters. (Where a side does, each surface has
        // its own answer)
        let known = |k: usize, pial: usize, kept: &Kept| -> f64 {
            let sheet = of(k).and_then(|h| {
                if pial == 1 {
                    h.pial.as_ref()
                } else {
                    Some(&h.white)
                }
            });
            match (sheet, kept.last[k][pial]) {
                (Some(sheet), Some(v)) => sheet.near.square_to(p, v),
                _ => f64::INFINITY,
            }
        };
        let mut within = f64::INFINITY;
        if side.is_none() {
            for (k, pial) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                within = within.min(known(k, pial, kept));
            }
        }
        for k in 0..2 {
            let Some(h) = of(k) else {
                continue;
            };
            let sheets = [(false, Some(&h.white)), (true, h.pial.as_ref())];
            for (pial, sheet) in sheets {
                let Some(sheet) = sheet else {
                    continue;
                };
                // the cortex lies outside the white surface and inside the pial one, the white matter inside the white one
                let outside = side.map(|_| self.task == Task::Cortex && !pial);
                if outside.is_some() {
                    within = known(k, usize::from(pial), kept);
                }
                let Some((v, far)) = sheet
                    .near
                    .beside(p, self.resolution, within, &mut kept.ties)
                else {
                    continue;
                };
                kept.last[k][usize::from(pial)] = Some(v as u32);
                let mut found = Some((v, far));
                if let Some(outside) = outside {
                    let (right, checked) =
                        self.right(sheet, p, outside, (v, far), &mut kept.counts.along);
                    checks += u8::from(checked);
                    found = right;
                } else {
                    // (a little more: the distances are compared in single precision)
                    within = within.min(f64::from(far).powi(2) * (1.0 + 1e-6));
                }
                if let Some((vertex, far)) = found
                    && best.is_none_or(|b| far < b.far)
                {
                    best = Some(Found {
                        vertex,
                        far,
                        side: k,
                    });
                }
            }
        }
        (best, checks)
    }

    /// The vertex found when it has the voxel on its right side, else the nearest that has (none: the surface is left out), and whether
    /// that took a second look.
    fn right(
        &self,
        sheet: &Sheet,
        p: [f64; 3],
        outside: bool,
        (v, far): (usize, f32),
        along: &mut u64,
    ) -> (Option<(usize, f32)>, bool) {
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

    /// A vertex's region; without one, that of the first vertex around it that has one; 0 for none.
    fn region(&self, h: &Hemisphere, v: usize, kept: &mut Kept) -> i32 {
        match h.place.get(v) {
            Some(&place) if place != -1 => place,
            _ => self.around(h, v, kept).map_or(0, |v| h.place[v]),
        }
    }

    /// The first vertex around one that has a region, ring by ring.
    fn around(&self, h: &Hemisphere, v: usize, kept: &mut Kept) -> Option<usize> {
        kept.counts.lookups += 2;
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
                    if h.place.get(u as usize).is_some_and(|&p| p != -1) {
                        return Some(u as usize);
                    }
                    kept.seen.push(u);
                    kept.list.push(u);
                }
            }
        }
        None
    }

    /// [`Work::label`] with `--debug`'s lines (§3). `last`: the hemisphere, surface and distance of the search before, told with every
    /// voxel (FS-1954: FreeSurfer tells memory contents before the first).
    pub fn told(
        &self,
        at: [usize; 3],
        counts: &mut Counts,
        last: &mut Last,
        lines: &mut String,
    ) -> i32 {
        let mut kept = Kept {
            counts: *counts,
            ..Kept::default()
        };
        let w = self.own.dims[0].max(1);
        let (mut own, mut ribbon) = (vec![0; w], vec![0; w]);
        self.own.row(at[1], at[2], &mut own);
        if let Some(m) = &self.ribbon {
            m.row(at[1], at[2], &mut ribbon);
        }
        let (v, ribbon) = (own[at[0]], ribbon[at[0]]);
        let [c, r, s] = at;
        let on = |t: Task| i32::from(self.task == t);
        let mut say = |line: String| {
            lines.push_str(&line);
            lines.push('\n');
        };
        say(format!(
            "RelabelSegVox(): {c} {r} {s}   {} {} {}   {v}",
            on(Task::Ribbon),
            on(Task::Cortex),
            on(Task::White)
        ));
        if self.task == Task::Ribbon {
            say(format!(
                "RelabelSegVoxWithRibbon(): {c} {r} {s}   {v} {ribbon} "
            ));
        }
        if let Asked::Search(side) = self.asked(at, v, ribbon, &mut Counts::default()) {
            self.tell_search(at, (v, ribbon), side, last, &mut say);
        }
        let (label, checks) = self.label(at, v, ribbon, &mut kept);
        *counts = kept.counts;
        if label != v {
            counts.changed += 1;
            counts.checks += u64::from(checks);
        }
        let [hemi, surface] = last.on;
        say(format!(
            "RelabelSegVox(): {c} {r} {s}   {v} {label}   {checks} {hemi} {surface} {}",
            g(last.far)
        ));
        label
    }

    /// The lines of one search.
    fn tell_search(
        &self,
        [c, r, s]: [usize; 3],
        (own, _): (i32, i32),
        side: Option<usize>,
        last: &mut Last,
        say: &mut impl FnMut(String),
    ) {
        let p = self.place([c, r, s]);
        let [x, y, z] = p.map(g);
        let cortex = self.task == Task::Cortex;
        if let Some(side) = side {
            say(format!(
                "RelabelSegVoxWithSurf(): LabelType {} volsegid {own}, LabelHypoAsWM {}, crs {c} {r} {s}, xyz {x} {y} {z}",
                if cortex { 1 } else { 2 },
                i32::from(self.hypo_as_white)
            ));
            say(format!(
                "  Allow LH {} RH {} White 1 Pial {}, WDD {}, PDD {}",
                i32::from(side == 0),
                i32::from(side == 1),
                i32::from(cortex),
                if cortex { 1 } else { -1 },
                if cortex { -1 } else { 0 }
            ));
        }
        say(format!("voxxyz = [{x} {y} {z}]"));
        let mut kept = Kept::default();
        let mut found = [(-1i64, 1e10); 4];
        for (n, to) in found.iter_mut().enumerate() {
            let (k, pial) = (n / 2, n % 2 == 1);
            let sheet = self.sides[k]
                .as_ref()
                .filter(|_| side.is_none_or(|s| s == k));
            let Some(sheet) = sheet.and_then(|h| {
                if pial {
                    h.pial.as_ref()
                } else {
                    Some(&h.white)
                }
            }) else {
                continue;
            };
            let near = sheet
                .near
                .beside(p, self.resolution, f64::INFINITY, &mut kept.ties);
            let Some((v, far)) = near else {
                continue;
            };
            *to = (v as i64, f64::from(far));
            if side.is_none() {
                continue;
            }
            let (right, checked) = self.right(sheet, p, cortex && !pial, (v, far), &mut 0);
            if !checked {
                continue;
            }
            let angle = |v: usize| {
                let q = sheet.at.at(v).map(f64::from);
                let way = [0, 1, 2].map(|k| p[k] - q[k]);
                let square = way.map(|w| w * w);
                let length = if self.reproduce {
                    (square[0] + square[1] * square[2]).sqrt()
                } else {
                    (square[0] + square[1] + square[2]).sqrt()
                };
                let n = sheet.normal[v].map(f64::from);
                let u = way.map(|w| if length == 0.0 { 0.0 } else { w / length });
                n[0] * u[0] + n[1] * u[1] + n[2] * u[2]
            };
            let what = if pial { "pial" } else { "white" };
            let old = g(angle(v));
            say(match (k, pial) {
                (0, false) => format!("lh white dot check failed dot = {old}, vtxno {v} "),
                (0, true) => format!("lh pial dot check failed dot = {old}, vtxno {v}"),
                _ => format!(
                    "rh {what} dot check failed dot = {old}, vtxno {v}, d={}",
                    g(far.into())
                ),
            });
            *to = right.map_or((-1, 1e10), |(v, far)| (v as i64, f64::from(far)));
            if k == 1 {
                let new = right.map_or(f64::NAN, |(v, _)| angle(v));
                say(format!(
                    "  new dot = {}, vtxno {}, d={}",
                    g(new),
                    to.0,
                    g(to.1)
                ));
            }
        }
        for ((v, far), name) in found.iter().zip(["lhw", "lhp", "rhw", "rhp"]) {
            say(format!("{name}vtx {v} d{name} {}", g(*far)));
        }
        let mut best: Option<usize> = None;
        for (n, f) in found.iter().enumerate() {
            if f.0 >= 0 && best.is_none_or(|b| (f.1 as f32) < found[b].1 as f32) {
                best = Some(n);
            }
        }
        let vertex = best.map_or(-1, |n| found[n].0);
        if let Some(n) = best {
            *last = Last {
                on: [n as i32 / 2 + 1, n as i32 % 2 + 1],
                far: found[n].1,
            };
        }
        let h = best.and_then(|n| self.sides[n / 2].as_ref());
        let v = usize::try_from(vertex).unwrap_or(0);
        let Some(side) = side else {
            let masked = h.map_or(0, |h| i32::from(h.marked.get(v) == Some(&true)));
            let [hemi, surface] = last.on;
            say(format!(
                "{c} {r} {s}   {vertex} {surface} {hemi} {}   {masked}",
                g(last.far)
            ));
            return;
        };
        let (Some(h), Some(n)) = (h, best) else {
            say(format!("  Closest Surf is NULL, hemi set to {}", side + 1));
            return;
        };
        let sheet = if n % 2 == 1 { h.pial.as_ref() } else { None }.unwrap_or(&h.white);
        let [x, y, z] = sheet.at.at(v).map(|c| g(c.into()));
        let place = |v: usize| h.place.get(v).copied().unwrap_or(-1);
        let code = |v: usize| h.code.get(v).copied().unwrap_or(0);
        say(format!(
            "  vtxno {v} vtxxyz = [{x},{y},{z}] annot {}   annotid {}",
            code(v),
            place(v)
        ));
        if place(v) == -1 {
            let from = self.around(h, v, &mut kept);
            let (code, place) = from.map_or((-1, -1), |v| (code(v), place(v)));
            say(format!(
                "  nearest annot {code}   annotid {place} (nHopsMax {})",
                self.hops
            ));
        }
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
    pub fn one(&self, at: [i32; 3]) -> String {
        let mut lines = String::new();
        let inside = (0..3).all(|k| at[k] >= 0 && (at[k] as usize) < self.own.dims[k]);
        if inside {
            let at = at.map(|v| v as usize);
            self.told(at, &mut Counts::default(), &mut Last::default(), &mut lines);
        }
        lines
    }
}
