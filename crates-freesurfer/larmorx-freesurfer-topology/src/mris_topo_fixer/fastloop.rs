// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The topology fixer's loop finder (relay 74 of track D, `mris_topo_fixer` part 1):
//! `mris_topo_fixer/fastloop.{h,cpp}` (`FastLoop`): a fast marching front over a defect's faces
//! from a seed face until it meets itself around a handle, a race of two fronts that tells
//! whether the meeting closes a loop, and the loop's faces extracted, simplified and ordered.
//!
//! The two fronts' priority queues are `std::priority_queue<int, std::vector<int>, HeapCompare>`
//! (the smallest `val` on top): [`FaceHeap`] keeps libstdc++'s own heap algorithms (GCC 8.4.0's
//! `__push_heap` and `__adjust_heap`), so faces of equal values leave in FreeSurfer's order, also
//! when a face's value changes while it waits (the second front reuses `val`).

use std::io::Write;

use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse::{add64, sub64};

use super::classes::{Loop, Segment, check};
use super::surface::{Surface, norm};

/// The states of the fronts (`eState`).
pub const E_ALIVE: i32 = 0;
pub const E_TRIAL: i32 = 1;
pub const E_FAR: i32 = 2;
pub const E_FORBIDDEN: i32 = 3;
pub const E_TEMPORARY: i32 = 4;

fn idx(n: i32) -> usize {
    usize::try_from(n).expect("a face or vertex number outside the surface")
}

/// Where a face's father on the first front comes from (FS-1547): FreeSurfer gives none to a face
/// that joins the front with its region ([`FastLoop::update_segment_faces`]) unless it already
/// waited in the front's queue, so its record keeps what an earlier search on the same records
/// left there, or, before the first, what the memory held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FatherFrom {
    /// Never written on these records: FreeSurfer's memory (here 0).
    Memory,
    /// An earlier search's father or mark ([`FastLoop::simplify_loop`] marks with 0 to 3).
    Earlier,
    /// This search's.
    Front,
    /// The region's own (its way back to the clashing face), as larmorx fills it by default.
    Region,
}

/// What the loop finder met that FreeSurfer leaves undefined (FS-1547), counted over its searches,
/// and whether the originals' behaviour is asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoopNotes {
    pub reproduce: bool,
    /// Loops whose way back ran through a face with an earlier search's father (`reproduce`).
    pub earlier: u32,
    /// The same with a father never written (`reproduce`).
    pub memory: u32,
    /// Loops whose way back never ends (FreeSurfer runs forever; the search finds none here).
    pub endless: u32,
    /// Loops whose way back ran through a face given its region's father (the default).
    pub region: u32,
    /// Loops whose simplification ran out of faces (FreeSurfer reads before its face records; the
    /// search finds none here): no input known reaches it.
    pub stuck: u32,
    /// Loops whose faces are not one ring (FS-1548): FreeSurfer leaves the end of the ordered
    /// list unset (0 here with `reproduce`); by default the search finds no loop.
    pub open: u32,
}

/// `FaceData`: a face's corners and neighbours (a border's neighbour the extra face `nfaces`),
/// centroid and the fronts' states.
#[derive(Clone, Copy, Debug)]
pub struct FaceData {
    pub v: [i32; 3],
    pub f: [i32; 3],
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub border: bool,
    pub fm_state: i32,
    pub nfather: i32,
    pub fm_father: i32,
    pub father_from: FatherFrom,
    pub val: f64,
    pub val2: f64,
    pub fcc_state: i32,
    pub fcc_father: i32,
    pub fcc_label: i32,
}

impl Default for FaceData {
    /// `FaceData()`: forbidden for both fronts, a border; the rest 0 (FreeSurfer's memory as it
    /// was: never read before it is written).
    fn default() -> Self {
        FaceData {
            v: [0; 3],
            f: [0; 3],
            x: 0.0,
            y: 0.0,
            z: 0.0,
            border: true,
            fm_state: E_FORBIDDEN,
            nfather: 0,
            fm_father: 0,
            father_from: FatherFrom::Memory,
            val: 0.0,
            val2: 0.0,
            fcc_state: E_FORBIDDEN,
            fcc_father: 0,
            fcc_label: 0,
        }
    }
}

/// `VertexData`.
#[derive(Clone, Copy, Debug)]
pub struct VertexData {
    pub fm_father: i32,
    pub fm_state: i32,
}

impl Default for VertexData {
    fn default() -> Self {
        VertexData {
            fm_father: -2,
            fm_state: E_FORBIDDEN,
        }
    }
}

/// `std::priority_queue<int, std::vector<int>, HeapCompare>` with libstdc++'s algorithms: the
/// comparison `facedata[a].val > facedata[b].val` read at each operation.
#[derive(Clone, Debug, Default)]
pub struct FaceHeap {
    c: Vec<i32>,
}

impl FaceHeap {
    fn comp(fd: &[FaceData], a: i32, b: i32) -> bool {
        fd[idx(a)].val > fd[idx(b)].val
    }

    pub fn is_empty(&self) -> bool {
        self.c.is_empty()
    }

    pub fn len(&self) -> usize {
        self.c.len()
    }

    /// `top()`.
    pub fn top(&self) -> i32 {
        self.c[0]
    }

    /// `__push_heap(first, hole, top, value)`.
    fn push_heap(&mut self, fd: &[FaceData], mut hole: usize, top: usize, value: i32) {
        let mut parent = hole.wrapping_sub(1) / 2;
        while hole > top && Self::comp(fd, self.c[parent], value) {
            self.c[hole] = self.c[parent];
            hole = parent;
            parent = hole.wrapping_sub(1) / 2;
        }
        self.c[hole] = value;
    }

    /// `push(x)`: appended, then `push_heap`.
    pub fn push(&mut self, fd: &[FaceData], x: i32) {
        self.c.push(x);
        let last = self.c.len() - 1;
        self.push_heap(fd, last, 0, x);
    }

    /// `pop()`: `pop_heap` (the top to the end, the last value sifted from the top down to a
    /// leaf by the better child, then up), then the end removed.
    pub fn pop(&mut self, fd: &[FaceData]) {
        let n = self.c.len();
        if n > 1 {
            let last = n - 1;
            let value = self.c[last];
            self.c[last] = self.c[0];
            // __adjust_heap(first, 0, last, value)
            let len = last;
            let top = 0usize;
            let mut hole = 0usize;
            let mut second = 0usize;
            while len > 0 && second < (len - 1) / 2 {
                second = 2 * (second + 1);
                if Self::comp(fd, self.c[second], self.c[second - 1]) {
                    second -= 1;
                }
                self.c[hole] = self.c[second];
                hole = second;
            }
            if len & 1 == 0 && len >= 2 && second == (len - 2) / 2 {
                second = 2 * (second + 1);
                self.c[hole] = self.c[second - 1];
                hole = second - 1;
            }
            self.push_heap(fd, hole, top, value);
        }
        self.c.pop();
    }
}

/// `FastLoop` on a surface.
pub struct FastLoop<'s> {
    pub surface: &'s mut Surface,
    pub facedata: Vec<FaceData>,
    pub vertexdata: Vec<VertexData>,
    pub defect_faces: Vec<i32>,
    pub fm_trial_heap: FaceHeap,
    pub fcc_trial_heap: FaceHeap,
    pub final_face: [i32; 2],
    pub nsegments: [i32; 2],
    pub segments: [Segment; 2],
    pub notes: LoopNotes,
}

impl<'s> FastLoop<'s> {
    /// `FastLoop(s)`: one face record per face and one more (the borders' neighbour), one vertex
    /// record per vertex, the faces' data copied ([`FastLoop::init_face_data`]).
    pub fn new(surface: &'s mut Surface) -> FastLoop<'s> {
        let nf = usize::try_from(surface.nfaces).unwrap_or(0);
        let nv = usize::try_from(surface.nvertices).unwrap_or(0);
        let mut fl = FastLoop {
            surface,
            facedata: vec![FaceData::default(); nf + 1],
            vertexdata: vec![VertexData::default(); nv],
            defect_faces: Vec::new(),
            fm_trial_heap: FaceHeap::default(),
            fcc_trial_heap: FaceHeap::default(),
            final_face: [0; 2],
            nsegments: [0; 2],
            segments: [Segment::default(), Segment::default()],
            notes: LoopNotes {
                reproduce: true,
                ..LoopNotes::default()
            },
        };
        fl.init_face_data();
        fl
    }

    /// `_InitFaceData()`.
    fn init_face_data(&mut self) {
        let nfaces = self.surface.nfaces;
        for n in 0..idx(nfaces) {
            let src = self.surface.faces[n];
            let d = &mut self.facedata[n];
            (d.x, d.y, d.z) = (src.x, src.y, src.z);
            for i in 0..3 {
                d.v[i] = src.v[i];
                d.f[i] = if src.f[i] == -1 { nfaces } else { src.f[i] };
            }
        }
        let e = &mut self.facedata[idx(nfaces)];
        e.border = true;
        e.fm_state = E_FORBIDDEN;
        e.fcc_state = E_FORBIDDEN;
        e.fm_father = -1;
        e.fcc_father = -2;
        e.nfather = -3;
        e.fcc_label = -4;
        e.f = [-5; 3];
        e.v = [-6; 3];
    }

    /// `Init()`: both queues emptied.
    pub fn init(&mut self) {
        while !self.fm_trial_heap.is_empty() {
            self.fm_trial_heap.pop(&self.facedata);
        }
        while !self.fcc_trial_heap.is_empty() {
            self.fcc_trial_heap.pop(&self.facedata);
        }
    }

    /// `SetSeed(seed)`.
    pub fn set_seed(&mut self, seed: i32) {
        self.add_alive_face(seed);
        let s = &mut self.facedata[idx(seed)];
        s.val = 0.0;
        s.fm_father = -1;
        s.father_from = FatherFrom::Front;
        for i in 0..3 {
            let f = self.facedata[idx(seed)].f[i];
            self.update_face(f, seed);
        }
    }

    /// `_AddAliveFace(fno)`.
    fn add_alive_face(&mut self, fno: i32) {
        let f = &mut self.facedata[idx(fno)];
        f.fm_state = E_ALIVE;
        f.fcc_state = E_FORBIDDEN;
        let v = f.v;
        for vn in v {
            let vd = &mut self.vertexdata[idx(vn)];
            if vd.fm_state == E_FAR {
                vd.fm_state = E_ALIVE;
                vd.fm_father = fno;
            }
        }
    }

    /// `_UpdateFace(fdst, fsrc)`.
    fn update_face(&mut self, fdst: i32, fsrc: i32) {
        let st = self.facedata[idx(fdst)].fm_state;
        if st == E_FAR {
            let d = self.distance(fdst, fsrc);
            let val = add64(self.facedata[idx(fsrc)].val, d);
            let f = &mut self.facedata[idx(fdst)];
            f.fm_state = E_TRIAL;
            f.fm_father = fsrc;
            f.father_from = FatherFrom::Front;
            f.nfather = 1;
            f.val = val;
            self.fm_trial_heap.push(&self.facedata, fdst);
        } else if st == E_TRIAL {
            self.facedata[idx(fdst)].nfather += 1;
        }
    }

    /// `_Distance(fdst, fsrc)`: the centroids' distance.
    fn distance(&self, fdst: i32, fsrc: i32) -> f64 {
        let (a, b) = (&self.facedata[idx(fdst)], &self.facedata[idx(fsrc)]);
        norm(sub64(a.x, b.x), sub64(a.y, b.y), sub64(a.z, b.z))
    }

    /// `_AddTrialFace(fno)`: -1 when the face can join the front, else the face it clashes with
    /// (the father of its corner its own father lacks); 0 after FreeSurfer's failed assertion.
    fn add_trial_face(&mut self, out: &mut dyn Write, fno: i32) -> i32 {
        let f = self.facedata[idx(fno)];
        if f.v
            .iter()
            .any(|&v| self.vertexdata[idx(v)].fm_state == E_FAR)
        {
            return -1;
        }
        if f.nfather >= 2 {
            return -1;
        }
        for i in 0..3 {
            let fnb = f.f[i];
            let n = &self.facedata[idx(fnb)];
            if n.fm_state == E_TRIAL && n.nfather >= 2 {
                self.add_alive_face(fnb);
                return -1;
            }
        }
        let father = self.facedata[idx(f.fm_father)].v;
        for i in 0..3 {
            if !father.contains(&f.v[i]) {
                return self.vertexdata[idx(f.v[i])].fm_father;
            }
        }
        check(out, false);
        0
    }

    /// `_Run(stopping_face)`: the front grown face by face from the queue's top; the face that
    /// clashed (and the face it clashed with), or -1 when the queue empties.
    fn run(&mut self, out: &mut dyn Write, stopping_face: &mut i32) -> i32 {
        while !self.fm_trial_heap.is_empty() {
            let fno = self.fm_trial_heap.top();
            if self.facedata[idx(fno)].fm_state == E_ALIVE {
                self.fm_trial_heap.pop(&self.facedata);
                continue;
            }
            let res = self.add_trial_face(out, fno);
            if res >= 0 {
                *stopping_face = res;
                return fno;
            }
            self.fm_trial_heap.pop(&self.facedata);
            self.add_alive_face(fno);
            for i in 0..3 {
                let f = self.facedata[idx(fno)].f[i];
                self.update_face(f, fno);
            }
        }
        -1
    }

    /// The faces of a list made the alive or reset (`_UpdateSegmentFaces`' two loops).
    fn reset_fcc(&mut self, fno: i32) {
        let f = &mut self.facedata[idx(fno)];
        f.fcc_father = -1;
        f.val = f.val2;
        f.fcc_state = E_FAR;
        f.fcc_label = -1;
    }

    /// `_UpdateSegmentFaces(which_segment)`: the segment that does not hold the handle (Euler
    /// number 0 or more of its faces) joins the first front when it stopped growing, every other
    /// face of the race is reset. A joining face not yet in the front's queue gets no father in
    /// FreeSurfer (FS-1547, [`FatherFrom`]); by default its way back goes on through its region to
    /// `clash`, the face the two races started from.
    fn update_segment_faces(&mut self, which_segment: usize, clash: i32) {
        let list: Vec<i32> = {
            let s = &self.segments[which_segment];
            s.point_list()[..idx(s.size())].to_vec()
        };
        let euler = self.surface.euler_of_faces(&list);
        let (segment_add, segment_keep) = if euler < 0 {
            ((which_segment + 1) % 2, which_segment)
        } else {
            (which_segment, (which_segment + 1) % 2)
        };
        let add: Vec<i32> = {
            let s = &self.segments[segment_add];
            s.point_list()[..idx(s.size())].to_vec()
        };
        if self.nsegments[segment_add] == 0 {
            for &f in &add {
                let face = &mut self.facedata[idx(f)];
                if !self.notes.reproduce && face.father_from != FatherFrom::Front {
                    face.fm_father = if face.fcc_father == -1 {
                        clash
                    } else {
                        face.fcc_father
                    };
                    face.father_from = FatherFrom::Region;
                }
                self.add_alive_face(f);
            }
            for &fno in &add {
                for i in 0..3 {
                    let f = self.facedata[idx(fno)].f[i];
                    self.update_face(f, fno);
                }
            }
        } else {
            for &f in &add {
                self.reset_fcc(f);
            }
        }
        let keep: Vec<i32> = {
            let s = &self.segments[segment_keep];
            s.point_list()[..idx(s.size())].to_vec()
        };
        for &f in &keep {
            self.reset_fcc(f);
        }
        while !self.fcc_trial_heap.is_empty() {
            let fno = self.fcc_trial_heap.top();
            self.fcc_trial_heap.pop(&self.facedata);
            self.reset_fcc(fno);
        }
    }

    /// `_FindSeedFaces(conflicting_face, init_fn1, init_fn2)`: the neighbours neither alive nor
    /// forbidden (the first and the last of them); their count.
    fn find_seed_faces(&self, conflicting_face: i32) -> (i32, i32, i32) {
        let mut number_of_faces = 0;
        let (mut fn1, mut fn2) = (-1, -1);
        for &fnb in &self.facedata[idx(conflicting_face)].f {
            let st = self.facedata[idx(fnb)].fm_state;
            if st == E_ALIVE || st == E_FORBIDDEN {
                continue;
            }
            if number_of_faces == 0 {
                fn1 = fnb;
            } else {
                fn2 = fnb;
            }
            number_of_faces += 1;
        }
        (number_of_faces, fn1, fn2)
    }

    /// `_InitSegment(which_segment, fn)`.
    fn init_segment(&mut self, which: usize, fno: i32) {
        self.nsegments[which] = 0;
        self.segments[which].clear();
        self.segments[which].set_mark(0);
        if fno == -1 {
            self.segments[which].set_mark(1);
            return;
        }
        self.segments[which].add_point(fno);
        let nb = self.facedata[idx(fno)].f;
        for f in nb {
            if self.facedata[idx(f)].border {
                self.segments[which].set_mark(1);
            }
        }
        let face = &mut self.facedata[idx(fno)];
        face.fcc_state = E_ALIVE;
        face.val2 = face.val;
        face.val = 0.0;
        face.fcc_father = -1;
        face.fcc_label = which as i32;
        for f in nb {
            self.update_segment_face(f, fno);
        }
    }

    /// `_UpdateSegmentFace(fdst, fsrc)`.
    fn update_segment_face(&mut self, fdst: i32, fsrc: i32) {
        let label = self.facedata[idx(fsrc)].fcc_label;
        if self.facedata[idx(fdst)].fcc_state != E_FAR {
            return;
        }
        let d = self.distance(fdst, fsrc);
        let val = add64(self.facedata[idx(fsrc)].val, d);
        let face = &mut self.facedata[idx(fdst)];
        face.fcc_state = E_TRIAL;
        face.fcc_label = label;
        face.fcc_father = fsrc;
        face.val2 = face.val;
        face.val = val;
        self.fcc_trial_heap.push(&self.facedata, fdst);
        self.nsegments[idx(label)] += 1;
    }

    /// `_InitSegmentation(fn)`: the two races started from the clashing face's free neighbours;
    /// their count.
    fn init_segmentation(&mut self, out: &mut dyn Write, fno: i32) -> i32 {
        check(out, self.fcc_trial_heap.is_empty());
        let (number_of_faces, fn1, fn2) = self.find_seed_faces(fno);
        self.init_segment(0, fn1);
        self.init_segment(1, fn2);
        number_of_faces
    }

    /// `_FastSegmentation()`: the two races grown from the queue's top until they meet (-1, the
    /// meeting faces in `final_face`) or one stops (the other one's number: 0 or 1).
    fn fast_segmentation(&mut self) -> i32 {
        while self.nsegments[0] != 0 && self.nsegments[1] != 0 {
            let fno = self.fcc_trial_heap.top();
            self.fcc_trial_heap.pop(&self.facedata);
            let label = self.facedata[idx(fno)].fcc_label;
            self.nsegments[idx(label)] -= 1;
            let fn2 = self.check_adjacency(fno);
            if fn2 >= 0 {
                // FreeSurfer's `while (FCC_trial_heap->empty()) pop()` (meant: until empty) does
                // nothing here: the other race still has a face in the queue
                self.final_face[idx(label)] = fno;
                self.final_face[(idx(label) + 1) % 2] = fn2;
                return -1;
            }
            let which = idx(self.facedata[idx(fno)].fcc_label);
            self.segments[which].add_point(fno);
            let nb = self.facedata[idx(fno)].f;
            for f in nb {
                if self.facedata[idx(f)].border {
                    self.segments[which].set_mark(1);
                }
            }
            self.facedata[idx(fno)].fcc_state = E_ALIVE;
            for f in nb {
                self.update_segment_face(f, fno);
            }
        }
        i32::from(self.nsegments[1] == 0)
    }

    /// `_CheckAdjacency(fn)`: the neighbour of the other race (alive or waiting) with the
    /// smallest value (below 1e10), or -1.
    fn check_adjacency(&self, fno: i32) -> i32 {
        let face = &self.facedata[idx(fno)];
        let label = face.fcc_label;
        let mut val = 1e10f64;
        let mut which = -1;
        for &fnb in &face.f {
            let f = &self.facedata[idx(fnb)];
            if (f.fcc_state == E_ALIVE || f.fcc_state == E_TRIAL)
                && f.fcc_label != label
                && f.val < val
            {
                val = f.val;
                which = fnb;
            }
        }
        which
    }

    /// The loop's walk from `start` along the first front's fathers (`_ExtractFirstLoop`'s two
    /// walks): a face already in the loop among the face's neighbours of the same chain cuts the
    /// loop back to it; the walk stops after the first face with a corner marked `stop` (marked
    /// `next` then). The last face added.
    fn walk(&mut self, l: &mut Loop, start: i32, chain: i32, stop: i32, next: i32) -> i32 {
        let mut last = -1;
        let mut fno = start;
        while fno != -1 {
            for i in 0..3 {
                let nfn = self.facedata[idx(fno)].f[i];
                let face = &self.facedata[idx(nfn)];
                if face.fm_state == E_ALIVE && face.fcc_label == chain {
                    let k = idx(l.npoints);
                    if l.points[..k].contains(&nfn) {
                        while l.points[idx(l.npoints - 1)] != nfn {
                            l.npoints -= 1;
                        }
                        break;
                    }
                }
            }
            let mut adjacent_vertex = false;
            for i in 0..3 {
                let v = &mut self.vertexdata[idx(self.facedata[idx(fno)].v[i])];
                if v.fm_state == stop {
                    adjacent_vertex = true;
                    v.fm_state = next;
                }
            }
            l.add_point(fno);
            last = fno;
            fno = self.facedata[idx(fno)].fm_father;
            if adjacent_vertex {
                break;
            }
        }
        last
    }

    /// The fathers met on a loop's way back that are not the front's (never written, an earlier
    /// search's, the region's), counted.
    fn note_fathers(&mut self, met: [bool; 3]) {
        self.notes.memory += u32::from(met[0]);
        self.notes.earlier += u32::from(met[1]);
        self.notes.region += u32::from(met[2]);
    }

    /// `_ExtractFirstLoop(loop, init_fn1, init_fn2)`: the two fathers' chains from the clashing
    /// faces walked towards each other, the gaps between their ends closed around the common
    /// vertices ([`FastLoop::find_face_path`]); 0 when that fails.
    fn extract_first_loop(
        &mut self,
        out: &mut dyn Write,
        l: &mut Loop,
        init_fn1: i32,
        init_fn2: i32,
    ) -> i32 {
        for n in 0..self.defect_faces.len() {
            self.facedata[idx(self.defect_faces[n])].fcc_label = 0;
            // FreeSurfer resets the corners of face `n`, not of defect face `n`
            for i in 0..3 {
                let v = self.facedata[n].v[i];
                self.vertexdata[idx(v)].fm_state = 0;
            }
        }
        // a way back longer than the surface goes round for ever
        let most = self.surface.nfaces;
        let mut met = [false; 3];
        let mut meet = |f: FatherFrom| match f {
            FatherFrom::Front => {}
            FatherFrom::Memory => met[0] = true,
            FatherFrom::Earlier => met[1] = true,
            FatherFrom::Region => met[2] = true,
        };
        let mut endless = false;
        let mut number_of_faces = 0;
        let mut fno = init_fn1;
        while fno != -1 {
            number_of_faces += 1;
            if number_of_faces > most {
                endless = true;
                break;
            }
            meet(self.facedata[idx(fno)].father_from);
            self.facedata[idx(fno)].fcc_label = 1;
            for i in 0..3 {
                let v = self.facedata[idx(fno)].v[i];
                self.vertexdata[idx(v)].fm_state = 1;
            }
            let father = self.facedata[idx(fno)].fm_father;
            check(out, fno != father);
            if fno == father {
                let _ = writeln!(out, "ExtractFirstLoop: father same as son...");
                self.note_fathers(met);
                return 0;
            }
            fno = father;
        }
        let first_chain = number_of_faces;
        fno = init_fn2;
        while fno != -1 && !endless {
            number_of_faces += 1;
            if number_of_faces - first_chain > most {
                endless = true;
                break;
            }
            meet(self.facedata[idx(fno)].father_from);
            self.facedata[idx(fno)].fcc_label = 2;
            for i in 0..3 {
                let v = self.facedata[idx(fno)].v[i];
                self.vertexdata[idx(v)].fm_state = 2;
            }
            fno = self.facedata[idx(fno)].fm_father;
        }
        self.note_fathers(met);
        if endless {
            self.notes.endless += 1;
            return 0;
        }
        let vno = self.find_common_vertex(init_fn1, init_fn2);
        // with no common vertex FreeSurfer writes this 0 before its records (into zeros), and the
        // first way round fails below
        if vno != -1 {
            self.vertexdata[idx(vno)].fm_state = 0;
        }
        l.alloc(number_of_faces);
        let final_fn1 = self.walk(l, init_fn1, 1, 2, 3);
        let final_fn2 = self.walk(l, init_fn2, 2, 3, 1);
        if self.find_face_path(out, l, init_fn1, init_fn2) == 0 {
            return 0;
        }
        if self.find_face_path(out, l, final_fn1, final_fn2) == 0 {
            return 0;
        }
        1
    }

    /// `_FindCommonVertex(init_fn1, init_fn2)`: the first corner of the first face that the
    /// second has, or -1.
    fn find_common_vertex(&self, fn1: i32, fn2: i32) -> i32 {
        let (a, b) = (self.facedata[idx(fn1)].v, self.facedata[idx(fn2)].v);
        a.into_iter().find(|v| b.contains(v)).unwrap_or(-1)
    }

    /// `_FindNextFace(next_fn, vno)`: the first neighbour that is the target (label 3: -1), or
    /// unmarked and holding `vno`; -2 for none (and for the extra face).
    fn find_next_face(&self, out: &mut dyn Write, next_fn: i32, vno: i32) -> i32 {
        check(out, next_fn < self.surface.nfaces);
        if next_fn == self.surface.nfaces {
            return -2;
        }
        for &fno in &self.facedata[idx(next_fn)].f {
            let f = &self.facedata[idx(fno)];
            if f.fcc_label == 3 {
                return -1;
            }
            if f.fcc_label != 0 {
                continue;
            }
            if f.v.contains(&vno) {
                return fno;
            }
        }
        -2
    }

    /// One of `_FindFacePath`'s two walks around the common vertex from `init_fn1`: the faces
    /// (marked 4) and the length; no faces when the walk is stuck.
    fn face_path(&mut self, out: &mut dyn Write, init_fn1: i32, vno: i32) -> (Vec<i32>, f64) {
        let mut path = 0.0f64;
        let mut faces = Vec::new();
        let mut next_fn = init_fn1;
        loop {
            let fno = next_fn;
            next_fn = self.find_next_face(out, next_fn, vno);
            if next_fn == -1 {
                break;
            }
            if next_fn == -2 {
                faces.clear();
                break;
            }
            path = add64(path, self.distance(fno, next_fn));
            self.facedata[idx(next_fn)].fcc_label = 4;
            faces.push(next_fn);
        }
        (faces, path)
    }

    /// `_FindFacePath(loop, init_fn1, init_fn2)`: the faces around the vertex the two faces share
    /// that join them, by the shorter of the two ways round (as many as the vertex has faces
    /// at most), appended to the loop; 0 when there is no common vertex or no way.
    fn find_face_path(&mut self, out: &mut dyn Write, l: &mut Loop, fn1i: i32, fn2i: i32) -> i32 {
        for n in 0..self.defect_faces.len() {
            self.facedata[idx(self.defect_faces[n])].fcc_label = 0;
        }
        for n in 0..idx(l.npoints) {
            self.facedata[idx(l.points[n])].fcc_label = 1;
        }
        self.facedata[idx(fn1i)].fcc_label = 2;
        self.facedata[idx(fn2i)].fcc_label = 3;
        let (mut fn1, mut fn2) = (-1, -1);
        for &n in &self.facedata[idx(fn1i)].f {
            if self.facedata[idx(n)].fcc_label == 0 {
                if fn1 == -1 {
                    fn1 = n;
                } else {
                    fn2 = n;
                }
            }
        }
        let _ = fn1;
        let vno = self.find_common_vertex(fn1i, fn2i);
        if vno == -1 {
            let _ = writeln!(out, "_FindFacePath: could not find the common vertex! ");
            return 0;
        }
        if fn2 >= 0 {
            self.facedata[idx(fn2)].fcc_label = 1;
        }
        let (p0, len0) = self.face_path(out, fn1i, vno);
        let (p1, len1) = if fn2 >= 0 {
            self.facedata[idx(fn2)].fcc_label = 0;
            self.face_path(out, fn1i, vno)
        } else {
            (Vec::new(), 0.0)
        };
        let which = if p0.is_empty() || p1.is_empty() {
            if p0.is_empty() && p1.is_empty() {
                let _ = writeln!(out, "_FindFacePath: could not find path!");
                return 0;
            }
            usize::from(p0.is_empty())
        } else {
            usize::from(len1 < len0)
        };
        for &f in if which == 0 { &p0 } else { &p1 } {
            l.add_point(f);
        }
        1
    }

    /// `_ExtractSecondLoop(loop, init_fn)`: the two races' fathers' chains from the meeting faces
    /// and the clashing face. Returns 0.
    fn extract_second_loop(&mut self, l: &mut Loop, init_fn: i32) -> i32 {
        let (fn1, fn2) = (self.final_face[0], self.final_face[1]);
        let mut count = 0;
        for start in [fn1, fn2] {
            let mut fno = start;
            while fno != -1 {
                count += 1;
                fno = self.facedata[idx(fno)].fcc_father;
            }
        }
        l.alloc(count + 1);
        for start in [fn1, fn2] {
            let mut fno = start;
            while fno != -1 {
                l.add_point(fno);
                fno = self.facedata[idx(fno)].fcc_father;
            }
        }
        l.add_point(init_fn);
        0
    }

    /// `_OrderLoop(loop)`: the loop's faces from its first one, each next the first neighbour
    /// still in the loop; the list replaced (as long as before; FreeSurfer's assertion prints
    /// `e` when fewer were reached, and its list's end is never set: FS-1548). Whether the loop
    /// can be used: with no face it cannot, nor by default when fewer were reached.
    fn order_loop(&mut self, out: &mut dyn Write, l: &mut Loop) -> bool {
        if l.npoints < 1 {
            self.notes.stuck += 1;
            return false;
        }
        for n in 0..self.defect_faces.len() {
            self.facedata[idx(self.defect_faces[n])].fcc_state = 0;
        }
        for n in 0..idx(l.npoints) {
            self.facedata[idx(l.points[n])].fcc_state = E_TEMPORARY;
        }
        let mut new_faces = vec![0i32; idx(l.npoints)];
        let mut npoints = 0usize;
        let mut current = l.points[0];
        loop {
            new_faces[npoints] = current;
            npoints += 1;
            self.facedata[idx(current)].fcc_state = 0;
            let next = self.facedata[idx(current)]
                .f
                .into_iter()
                .find(|&f| self.facedata[idx(f)].fcc_state == E_TEMPORARY);
            match next {
                Some(n) => current = n,
                None => break,
            }
        }
        check(out, npoints == idx(l.npoints));
        let whole = npoints == idx(l.npoints);
        l.points = new_faces;
        l.maxpoints = l.npoints;
        self.notes.open += u32::from(!whole);
        whole || self.notes.reproduce
    }

    /// `_SimplifyLoop(loop)`: the faces with three neighbours in the loop ("triple" faces)
    /// removed where the loop runs through them twice, then [`FastLoop::order_loop`]. Whether the
    /// loop can be used: where the walk needs a face that is not there (FreeSurfer reads the
    /// record before its first), it cannot.
    fn simplify_loop(&mut self, out: &mut dyn Write, l: &mut Loop) -> bool {
        for n in 0..self.defect_faces.len() {
            let f = &mut self.facedata[idx(self.defect_faces[n])];
            f.fcc_state = 0;
            f.fm_state = 0;
            f.fm_father = 0;
            f.father_from = FatherFrom::Earlier;
        }
        let np = idx(l.npoints);
        for n in 0..np {
            self.facedata[idx(l.points[n])].fcc_state = E_TEMPORARY;
        }
        let mut ntriple = 0;
        for n in 0..np {
            let p = l.points[n];
            let count = self.facedata[idx(p)]
                .f
                .iter()
                .filter(|&&f| self.facedata[idx(f)].fcc_state == E_TEMPORARY)
                .count();
            if count == 3 {
                ntriple += 1;
                self.facedata[idx(p)].fm_state = 1;
            }
        }
        if ntriple == 0 {
            return self.order_loop(out, l);
        }
        let mut current_face = l.points[..np]
            .iter()
            .copied()
            .find(|&p| self.facedata[idx(p)].fm_state == 0)
            .unwrap_or(-1);
        check(out, current_face != -1);
        let fd = |s: &Self, f: i32| s.facedata[idx(f)];
        loop {
            if current_face == -1 {
                self.notes.stuck += 1;
                return false;
            }
            self.facedata[idx(current_face)].fm_father = 1;
            let next_face = fd(self, current_face).f.into_iter().find(|&f| {
                let d = fd(self, f);
                d.fcc_state == E_TEMPORARY && d.fm_father == 0
            });
            let Some(next_face) = next_face else { break };
            if fd(self, next_face).fm_state == 0 {
                current_face = next_face;
                continue;
            }
            self.facedata[idx(next_face)].fm_father = 1;
            current_face = next_face;
            let (mut fn1, mut fn2) = (-1, -1);
            for f in fd(self, current_face).f {
                if fd(self, f).fm_father == 1 {
                    continue;
                }
                if fn1 == -1 {
                    fn1 = f;
                } else {
                    fn2 = f;
                }
            }
            if fn1 == -1 || fn2 == -1 {
                self.notes.stuck += 1;
                return false;
            }
            if fd(self, fn1).fm_state == 0 {
                std::mem::swap(&mut fn1, &mut fn2);
            }
            self.facedata[idx(fn1)].fm_father = 2;
            self.facedata[idx(fn2)].fm_father = 2;
            if fd(self, fn2).fm_state == 0 {
                let mut flist = Loop::default();
                flist.add_point(fn2);
                while flist.npoints != 0 {
                    let fno = flist.end();
                    self.facedata[idx(fno)].fm_father = 2;
                    flist.pop();
                    for f in fd(self, fno).f {
                        let d = fd(self, f);
                        if d.fcc_state == E_TEMPORARY && d.fm_father == 0 {
                            flist.add_point(f);
                        }
                    }
                }
                current_face = fn1;
                continue;
            }
            let (mut fn11, mut fn12) = (-1, -1);
            for f in fd(self, fn1).f {
                if fd(self, f).fm_father != 0 {
                    continue;
                }
                if fn11 == -1 {
                    fn11 = f;
                } else {
                    fn12 = f;
                }
            }
            if fn11 == -1 {
                self.notes.stuck += 1;
                return false;
            }
            let mut flist = Loop::default();
            flist.add_point(fn11);
            let mut ending_face = -1;
            let mut found = false;
            self.facedata[idx(fn1)].fm_father = 3;
            while !found && flist.npoints != 0 {
                let fno = flist.end();
                flist.pop();
                self.facedata[idx(fno)].fm_father = 3;
                for nfn in fd(self, fno).f {
                    let d = fd(self, nfn);
                    if d.fcc_state != E_TEMPORARY {
                        continue;
                    }
                    if d.fm_father == 0 {
                        flist.add_point(nfn);
                        continue;
                    }
                    if d.fm_father == 1 {
                        found = true;
                        ending_face = nfn;
                        break;
                    }
                }
            }
            let relabel = |s: &mut Self, l: &Loop, to: i32| {
                for n in 0..idx(l.npoints) {
                    let p = idx(l.points[n]);
                    if s.facedata[p].fm_father == 3 {
                        s.facedata[p].fm_father = to;
                    }
                }
            };
            if ending_face == -1 {
                if fn12 == -1 {
                    self.notes.stuck += 1;
                    return false;
                }
                if fd(self, fn12).fm_father == 0 {
                    self.facedata[idx(fn1)].fm_father = 1;
                    relabel(self, l, 2);
                    current_face = fn12;
                } else {
                    let fn22 = fd(self, fn2)
                        .f
                        .into_iter()
                        .find(|&f| fd(self, f).fm_father == 0)
                        .unwrap_or(-1);
                    self.facedata[idx(fn2)].fm_father = 1;
                    relabel(self, l, 2);
                    current_face = fn22;
                }
            } else {
                self.facedata[idx(fn1)].fm_father = 1;
                relabel(self, l, 0);
                current_face = fn11;
            }
        }
        let kept: Vec<i32> = l.points[..np]
            .iter()
            .copied()
            .filter(|&p| self.facedata[idx(p)].fm_father == 1)
            .collect();
        let mut new_faces = vec![0i32; np];
        new_faces[..kept.len()].copy_from_slice(&kept);
        l.points = new_faces;
        l.maxpoints = l.npoints;
        l.npoints = kept.len() as i32;
        self.order_loop(out, l)
    }

    /// `_InitDefect()`: the queues emptied; the defect's faces and their corners far from the
    /// front, the faces no border.
    fn init_defect(&mut self) {
        self.init();
        for n in 0..self.defect_faces.len() {
            let face = &mut self.facedata[idx(self.defect_faces[n])];
            face.fm_state = E_FAR;
            face.fcc_state = E_FAR;
            face.border = false;
            if face.father_from != FatherFrom::Memory {
                face.father_from = FatherFrom::Earlier;
            }
            let v = face.v;
            for vn in v {
                self.vertexdata[idx(vn)].fm_state = E_FAR;
            }
        }
    }

    /// `SetDefectList(nfaces, list_of_faces)`: the defect's faces kept; every face of the
    /// surface a forbidden border, every corner forbidden.
    pub fn set_defect_list(&mut self, list: &[i32]) {
        self.defect_faces = list.to_vec();
        for n in 0..idx(self.surface.nfaces) {
            let face = &mut self.facedata[n];
            face.border = true;
            face.fcc_state = E_FORBIDDEN;
            face.fm_state = E_FORBIDDEN;
            let v = face.v;
            for vn in v {
                self.vertexdata[idx(vn)].fm_state = E_FORBIDDEN;
            }
        }
    }

    /// `FindLoop(seed)`: the two loops found from `seed` (a seed outside the faces redrawn by
    /// `random`), the second empty when only one loop (touching the defect's border) was found;
    /// `None` when none is.
    pub fn find_loop(
        &mut self,
        out: &mut dyn Write,
        random: &mut dyn FnMut(i32) -> Result<i32, Fatal>,
        mut seed: i32,
    ) -> Result<Option<[Loop; 2]>, Fatal> {
        while seed >= self.surface.nfaces || seed < 0 {
            seed = random(self.surface.nfaces)?;
        }
        self.init_defect();
        self.set_seed(seed);
        let mut stopping_face = -1;
        let conflicting_face;
        loop {
            let c = self.run(out, &mut stopping_face);
            if c == -1 {
                return Ok(None);
            }
            self.fm_trial_heap.pop(&self.facedata);
            self.add_alive_face(c);
            for i in 0..3 {
                let f = self.facedata[idx(c)].f[i];
                self.update_face(f, c);
            }
            self.init_segmentation(out, c);
            let which = self.fast_segmentation();
            if which < 0 {
                conflicting_face = c;
                break;
            }
            let which = idx(which);
            if self.segments[which].get_mark() != 0 {
                let mut is_loop = false;
                let other = (which + 1) % 2;
                if self.segments[other].get_mark() != 0 {
                    is_loop = true;
                } else {
                    while self.nsegments[other] != 0 {
                        let fno = self.fcc_trial_heap.top();
                        self.fcc_trial_heap.pop(&self.facedata);
                        let label = self.facedata[idx(fno)].fcc_label;
                        check(out, idx(label) == other);
                        self.nsegments[idx(label)] -= 1;
                        self.segments[idx(label)].add_point(fno);
                        let nb = self.facedata[idx(fno)].f;
                        if nb.iter().any(|&f| self.facedata[idx(f)].border) {
                            is_loop = true;
                            break;
                        }
                        self.facedata[idx(fno)].fcc_state = E_ALIVE;
                        for f in nb {
                            self.update_segment_face(f, fno);
                        }
                    }
                }
                if is_loop {
                    let mut loops = [Loop::default(), Loop::default()];
                    if self.extract_first_loop(out, &mut loops[0], c, stopping_face) == 0 {
                        return Ok(None);
                    }
                    let mut l0 = std::mem::take(&mut loops[0]);
                    if !self.simplify_loop(out, &mut l0) {
                        return Ok(None);
                    }
                    loops[0] = l0;
                    return Ok(Some(loops));
                }
            }
            self.update_segment_faces(which, c);
        }
        let mut loops = [Loop::default(), Loop::default()];
        if self.extract_first_loop(out, &mut loops[0], conflicting_face, stopping_face) == 0 {
            return Ok(None);
        }
        let [mut l0, mut l1] = loops;
        self.extract_second_loop(&mut l1, conflicting_face);
        let usable = self.simplify_loop(out, &mut l0);
        if !(self.simplify_loop(out, &mut l1) && usable) {
            return Ok(None);
        }
        Ok(Some([l0, l1]))
    }

    /// `_GetLoopLength(loop)`: the sum of the distances between consecutive faces, the last to
    /// the first.
    pub fn loop_length(&self, l: &Loop) -> f64 {
        let n = idx(l.npoints);
        let mut length = 0.0f64;
        for k in 0..n {
            let f0 = l.points[k];
            let f1 = if k == n - 1 {
                l.points[0]
            } else {
                l.points[k + 1]
            };
            length = add64(length, self.distance(f0, f1));
        }
        length
    }

    /// `FindMinimalLoop(minimal_loop, max_init_face, nattempts)`: `nattempts` (10 when below 1)
    /// seeds drawn below `max_init_face` (-1: every face), the shorter loop of each kept when
    /// shorter than the best so far (or when none was kept yet).
    pub fn find_minimal_loop(
        &mut self,
        out: &mut dyn Write,
        random: &mut dyn FnMut(i32) -> Result<i32, Fatal>,
        minimal_loop: &mut Loop,
        max_init_face: i32,
        nattempts: i32,
    ) -> Result<(), Fatal> {
        let mut minimal_length = self.loop_length(minimal_loop);
        let max_init_face = if max_init_face == -1 {
            self.surface.nfaces
        } else {
            max_init_face
        };
        let nattempts = if nattempts < 1 { 10 } else { nattempts };
        for _ in 0..nattempts {
            let mut seed_face;
            loop {
                seed_face = random(max_init_face)?;
                if (0..max_init_face).contains(&seed_face) {
                    break;
                }
            }
            let Some(loops) = self.find_loop(out, random, seed_face)? else {
                continue;
            };
            let mut which = 0;
            let mut length = self.loop_length(&loops[0]);
            if loops[1].npoints != 0 {
                let olength = self.loop_length(&loops[1]);
                if olength < length {
                    which = 1;
                    length = olength;
                }
            }
            if minimal_loop.npoints == 0 || length < minimal_length {
                minimal_length = length;
                minimal_loop.assign(&loops[which]);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An octahedron with each face divided in four (32 faces).
    fn octahedron() -> Surface {
        let mut v = vec![
            [2, 0, 0],
            [-2, 0, 0],
            [0, 2, 0],
            [0, -2, 0],
            [0, 0, 2],
            [0, 0, -2],
        ];
        let mut f = Vec::new();
        for t in [
            [0, 2, 4],
            [2, 1, 4],
            [1, 3, 4],
            [3, 0, 4],
            [2, 0, 5],
            [1, 2, 5],
            [3, 1, 5],
            [0, 3, 5],
        ] {
            let mut half = |a: usize, b: usize| {
                let (p, q): ([i32; 3], [i32; 3]) = (v[a], v[b]);
                let m = [0, 1, 2].map(|k| i32::midpoint(p[k], q[k]));
                v.iter().position(|w| *w == m).unwrap_or_else(|| {
                    v.push(m);
                    v.len() - 1
                })
            };
            let (ab, bc, ca) = (half(t[0], t[1]), half(t[1], t[2]), half(t[2], t[0]));
            f.extend([[t[0], ab, ca], [t[1], bc, ab], [t[2], ca, bc], [ab, bc, ca]]);
        }
        let mut s = Surface::new(v.len() as i32, f.len() as i32);
        s.nvertices = v.len() as i32;
        s.nfaces = f.len() as i32;
        for (d, p) in s.vertices.iter_mut().zip(&v) {
            (d.x, d.y, d.z) = (f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
        }
        for (d, t) in s.faces.iter_mut().zip(&f) {
            d.v = t.map(|a| a as i32);
        }
        s.init_surface();
        s
    }

    /// FS-1547: a region of three faces (0 to 2, the race started at 2) joins the front that
    /// clashed at face 9. By default each gets its way back through the region to face 9;
    /// FreeSurfer gives them none.
    #[test]
    fn a_region_that_joins_the_front_gets_its_way_back() {
        for reproduce in [false, true] {
            let mut s = octahedron();
            let all: Vec<i32> = (0..s.nfaces).collect();
            let mut fl = FastLoop::new(&mut s);
            fl.notes.reproduce = reproduce;
            fl.set_defect_list(&all);
            fl.init_defect();
            for (f, father) in [(2, -1), (1, 2), (0, 1)] {
                fl.facedata[f].fcc_father = father;
                fl.segments[0].add_point(f as i32);
            }
            fl.facedata[9].fm_father = -1;
            fl.facedata[9].father_from = FatherFrom::Front;
            fl.nsegments = [0, 1];
            fl.update_segment_faces(0, 9);
            let fathers = [0, 1, 2].map(|f: usize| fl.facedata[f].fm_father);
            let from = fl.facedata[1].father_from;
            let mut l = Loop::default();
            let mut out = Vec::new();
            let r = fl.extract_first_loop(&mut out, &mut l, 1, 9);
            if reproduce {
                // the unset numbers are 0 here: face 0 its own father, as FreeSurfer checks for
                assert_eq!((fathers, from), ([0, 0, 0], FatherFrom::Memory));
                assert_eq!((r, fl.notes.memory, fl.notes.endless), (0, 1, 0));
                assert_eq!(out, b"eExtractFirstLoop: father same as son...\n");
                // the second way back has no such check: FreeSurfer goes round for ever
                fl.facedata[9].fcc_label = 0;
                assert_eq!(fl.extract_first_loop(&mut out, &mut l, 9, 1), 0);
                assert_eq!((fl.notes.memory, fl.notes.endless), (2, 1));
            } else {
                assert_eq!((fathers, from), ([1, 2, 9], FatherFrom::Region));
                assert_eq!(
                    (fl.notes.region, fl.notes.memory, fl.notes.endless),
                    (1, 0, 0)
                );
                // the two faces share no vertex
                assert_eq!(
                    (r, out.as_slice()),
                    (
                        0,
                        &b"_FindFacePath: could not find the common vertex! \n"[..]
                    )
                );
            }
        }
    }

    /// FS-1548: faces that are not one ring. By default the loop is not used; with `reproduce`
    /// the places never set hold 0.
    #[test]
    fn a_loop_that_is_no_ring_is_not_used() {
        for reproduce in [false, true] {
            let mut s = octahedron();
            let all: Vec<i32> = (0..s.nfaces).collect();
            // a face and one that is no neighbour of it
            let far = (1..s.nfaces)
                .find(|f| !s.faces[0].f.contains(f))
                .expect("a far face");
            let mut fl = FastLoop::new(&mut s);
            fl.notes.reproduce = reproduce;
            fl.set_defect_list(&all);
            let mut l = Loop::default();
            l.add_point(0);
            l.add_point(far);
            let mut out = Vec::new();
            assert_eq!(fl.order_loop(&mut out, &mut l), reproduce);
            assert_eq!((fl.notes.open, out.as_slice()), (1, &b"e"[..]));
            assert_eq!(l.points[..2], [0, 0]);
        }
    }
}
