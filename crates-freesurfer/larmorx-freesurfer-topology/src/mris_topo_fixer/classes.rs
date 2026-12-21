// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The topology fixer's small classes (relay 74 of track D, `mris_topo_fixer` part 1):
//! `mris_topo_fixer/vertex.{h,cpp}` (`Vertex`), `face.{h,cpp}` (`Face`), `loop.{h,cpp}` (`Loop`),
//! `segment.{h,cpp}` (`Segment`) and `globals.{h,cpp}` (`check`, `ErrorExit(string)`, `Random`).
//!
//! The lists keep FreeSurfer's layout: a count in use and an allocation of a capacity (`fnum` and
//! `maxfnum`, ...), the vectors as long as the capacity, so that every index the C++ code reads
//! (in use or not) is the same one here. A newly made `Vertex` or `Face` has zeros where
//! FreeSurfer's constructor leaves memory as it was (no code reads them before writing them).

use std::io::Write;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::random::random_number;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::utils::nint;

/// `Vertex` (`vertex.h`): a vertex of the fixer's own surface.
#[derive(Clone, Debug, Default)]
pub struct Vertex {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub tx: f64,
    pub ty: f64,
    pub tz: f64,
    pub xorig: f64,
    pub yorig: f64,
    pub zorig: f64,
    pub sx: f64,
    pub sy: f64,
    pub sz: f64,
    pub nx: f64,
    pub ny: f64,
    pub nz: f64,
    /// The adjacent faces in use and allocated.
    pub fnum: i32,
    pub maxfnum: i32,
    /// The adjacent faces (`maxfnum` long).
    pub f: Vec<i32>,
    /// The vertex's position in each adjacent face.
    pub n: Vec<i32>,
    /// The adjacent vertices in use and allocated.
    pub vnum: i32,
    pub maxvnum: i32,
    /// The adjacent vertices (`maxvnum` long).
    pub v: Vec<i32>,
    /// The state of each adjacent vertex (or of its edge).
    pub e: Vec<i32>,
    pub curv: f64,
    pub marked: i32,
}

fn len(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

impl Vertex {
    /// `Clear()`: the four lists freed, the counts and capacities 0.
    pub fn clear(&mut self) {
        self.f = Vec::new();
        self.n = Vec::new();
        self.v = Vec::new();
        self.e = Vec::new();
        self.fnum = 0;
        self.vnum = 0;
        self.maxfnum = 0;
        self.maxvnum = 0;
    }

    /// `AllocateFaces(mf)`: room for `mf` faces when there is less (the old ones dropped); `fnum`
    /// 0.
    pub fn allocate_faces(&mut self, mf: i32) {
        if self.maxfnum < mf {
            self.maxfnum = mf;
            self.f = vec![0; len(mf)];
            self.n = vec![0; len(mf)];
        }
        self.fnum = 0;
    }

    /// `ExpandFaces(nf)`: 1 when `nf` more faces fit, else the lists grown to `fnum + nf` (the
    /// faces in use kept) and 0.
    pub fn expand_faces(&mut self, nf: i32) -> i32 {
        // `(unsigned int)fnum + (unsigned int)nf <= (unsigned int)maxfnum`
        if (self.fnum as u32).wrapping_add(nf as u32) <= self.maxfnum as u32 {
            return 1;
        }
        self.maxfnum = self.fnum + nf;
        let keep = len(self.fnum);
        let mut f = vec![0; len(self.maxfnum)];
        let mut n = vec![0; len(self.maxfnum)];
        f[..keep].copy_from_slice(&self.f[..keep]);
        n[..keep].copy_from_slice(&self.n[..keep]);
        self.f = f;
        self.n = n;
        0
    }

    /// `AllocateVertices(mv)`: as [`Vertex::allocate_faces`] for the adjacent vertices; `vnum` 0.
    pub fn allocate_vertices(&mut self, mv: i32) {
        if self.maxvnum < mv {
            self.maxvnum = mv;
            self.v = vec![0; len(mv)];
            self.e = vec![0; len(mv)];
        }
        self.vnum = 0;
    }

    /// `ExpandVertices(nv)`: 1 when `nv` more vertices fit, else the lists grown to `vnum + nv`
    /// and 0.
    pub fn expand_vertices(&mut self, nv: i32) -> i32 {
        if self.vnum + nv <= self.maxvnum {
            return 1;
        }
        self.maxvnum = self.vnum + nv;
        let keep = len(self.vnum);
        let mut v = vec![0; len(self.maxvnum)];
        let mut e = vec![0; len(self.maxvnum)];
        v[..keep].copy_from_slice(&self.v[..keep]);
        e[..keep].copy_from_slice(&self.e[..keep]);
        self.v = v;
        self.e = e;
        0
    }

    /// `AddFace(fn, n)`: a face and the vertex's position in it appended (the lists grown by 2
    /// when full).
    pub fn add_face(&mut self, fno: i32, pos: i32) {
        if self.fnum == self.maxfnum {
            self.expand_faces(2);
        }
        let k = len(self.fnum);
        self.f[k] = fno;
        self.n[k] = pos;
        self.fnum += 1;
    }

    /// `AddEdge(nv)`: an adjacent vertex appended with the state 0 (the lists grown by 1 when
    /// full).
    pub fn add_edge(&mut self, nv: i32) {
        if self.vnum == self.maxvnum {
            self.expand_vertices(1);
        }
        let k = len(self.vnum);
        self.v[k] = nv;
        self.e[k] = 0;
        self.vnum += 1;
    }

    /// `operator=(vertex)`: the faces and vertices in use copied into lists of at least their
    /// size (the capacities grow only), then the coordinates, the curvature and the mark.
    pub fn assign(&mut self, src: &Vertex) {
        self.allocate_faces(src.fnum);
        self.fnum = src.fnum;
        let k = len(src.fnum);
        self.f[..k].copy_from_slice(&src.f[..k]);
        self.n[..k].copy_from_slice(&src.n[..k]);
        self.allocate_vertices(src.vnum);
        self.vnum = src.vnum;
        let k = len(src.vnum);
        self.v[..k].copy_from_slice(&src.v[..k]);
        self.e[..k].copy_from_slice(&src.e[..k]);
        (self.x, self.y, self.z) = (src.x, src.y, src.z);
        (self.tx, self.ty, self.tz) = (src.tx, src.ty, src.tz);
        (self.xorig, self.yorig, self.zorig) = (src.xorig, src.yorig, src.zorig);
        (self.sx, self.sy, self.sz) = (src.sx, src.sy, src.sz);
        (self.nx, self.ny, self.nz) = (src.nx, src.ny, src.nz);
        self.curv = src.curv;
        self.marked = src.marked;
    }
}

/// `Face` (`face.h`): a triangle of the fixer's own surface.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Face {
    /// The corners.
    pub v: [i32; 3],
    /// The neighbouring faces across the edges `v[j]`-`v[j + 1]` (-1 at a border).
    pub f: [i32; 3],
    pub marked: i32,
    pub nx: f64,
    pub ny: f64,
    pub nz: f64,
    /// The centroid.
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// `Loop` (`loop.h`): a list of vertices or faces.
#[derive(Clone, Debug, Default)]
pub struct Loop {
    pub npoints: i32,
    pub maxpoints: i32,
    /// `maxpoints` long.
    pub points: Vec<i32>,
}

impl Loop {
    /// `Loop(maxpts)`.
    pub fn with_capacity(maxpts: i32) -> Loop {
        let mut l = Loop::default();
        l.alloc(maxpts);
        l
    }

    /// `Alloc(maxpts)`: a new list of `maxpts` points, none in use.
    pub fn alloc(&mut self, maxpts: i32) {
        self.maxpoints = maxpts;
        self.points = vec![0; len(maxpts)];
        self.npoints = 0;
    }

    /// `_ReAlloc(maxpts)`: the capacity `maxpts`, or 1.2 times it plus 1 when `maxpts` is
    /// smaller than it (the default -1), the points in use kept.
    fn realloc(&mut self, maxpts: i32) {
        if maxpts < self.maxpoints {
            // `int(maxpoints * INCREASE_FACTOR + 1)`
            self.maxpoints = (f64::from(self.maxpoints) * 1.2 + 1.0) as i32;
        } else {
            self.maxpoints = maxpts;
        }
        let keep = len(self.npoints);
        let mut p = vec![0; len(self.maxpoints)];
        p[..keep].copy_from_slice(&self.points[..keep]);
        self.points = p;
    }

    /// `AddPoint(pt)`: appended (a full list grown: to 10 from nothing, else by 1.2 times + 1).
    pub fn add_point(&mut self, pt: i32) {
        if self.npoints == self.maxpoints {
            if self.maxpoints == 0 {
                self.realloc(10);
            } else {
                self.realloc(-1);
            }
        }
        self.points[len(self.npoints)] = pt;
        self.npoints += 1;
    }

    /// `Print()`: `p0->p1->...->pn.` and a line end on standard output (`cout`).
    pub fn print(&self, out: &mut dyn Write) {
        let n = len(self.npoints);
        let mut s = String::new();
        for p in &self.points[..n.saturating_sub(1)] {
            s.push_str(&format!("{p}->"));
        }
        // FreeSurfer reads `points[-1]` of an empty list (memory before the list)
        let last = n.checked_sub(1).map_or(0, |k| self.points[k]);
        s.push_str(&format!("{last}.\n"));
        let _ = out.write_all(s.as_bytes());
    }

    /// `End()`: the last point.
    pub fn end(&self) -> i32 {
        self.points[len(self.npoints - 1)]
    }

    /// `Pop()`: the last point dropped (nothing for an empty list).
    pub fn pop(&mut self) {
        if self.npoints == 0 {
            return;
        }
        self.npoints -= 1;
    }

    /// `Replace(pt, new_pt)`: every `pt` in use becomes `new_pt`; the count replaced.
    pub fn replace(&mut self, pt: i32, new_pt: i32) -> i32 {
        let mut nreplaced = 0;
        for p in &mut self.points[..len(self.npoints)] {
            if *p == pt {
                *p = new_pt;
                nreplaced += 1;
            }
        }
        nreplaced
    }

    /// `operator[](n)`: the `n`-th point (FreeSurfer's `ASSERT` prints `e` for an index out of
    /// use, and reads it anyway).
    pub fn at(&self, out: &mut dyn Write, n: i32) -> i32 {
        check(out, n >= 0 && n < self.npoints);
        self.points[len(n)]
    }

    /// `operator=(loop)`: the points in use copied (the capacity grown to their count when
    /// smaller).
    pub fn assign(&mut self, src: &Loop) {
        if self.maxpoints < src.npoints {
            self.realloc(src.npoints);
        }
        self.npoints = src.npoints;
        let k = len(src.npoints);
        self.points[..k].copy_from_slice(&src.points[..k]);
    }
}

/// `NUMBER_OF_POINTS`.
const NUMBER_OF_POINTS: i32 = 10;

/// `Segment` (`segment.h`): a list of faces with a mark.
#[derive(Clone, Debug)]
pub struct Segment {
    pub npoints: i32,
    pub maxpoints: i32,
    /// `maxpoints` long.
    pub points: Vec<i32>,
    pub marked: i32,
}

impl Default for Segment {
    /// `Segment()`: room for 10 points.
    fn default() -> Self {
        Segment {
            npoints: 0,
            maxpoints: NUMBER_OF_POINTS,
            points: vec![0; len(NUMBER_OF_POINTS)],
            marked: 0,
        }
    }
}

impl Segment {
    pub fn get_mark(&self) -> i32 {
        self.marked
    }

    pub fn set_mark(&mut self, m: i32) {
        self.marked = m;
    }

    /// `_ReallocSegment(new_maxpoints)`: the capacity `new_maxpoints`, or 1.2 times it plus 1
    /// when that is negative or smaller; the whole old list copied.
    fn realloc(&mut self, new_maxpoints: i32) {
        let new_maxpoints = if new_maxpoints < 0 || new_maxpoints < self.maxpoints {
            (f64::from(self.maxpoints) * 1.2 + 1.0) as i32
        } else {
            new_maxpoints
        };
        let mut p = vec![0; len(new_maxpoints)];
        let keep = len(self.maxpoints).min(self.points.len());
        p[..keep].copy_from_slice(&self.points[..keep]);
        self.maxpoints = new_maxpoints;
        self.points = p;
    }

    /// `AddPoint(pt)`.
    pub fn add_point(&mut self, pt: i32) {
        if self.npoints == self.maxpoints {
            self.realloc(-1);
        }
        self.points[len(self.npoints)] = pt;
        self.npoints += 1;
    }

    /// `size()`.
    pub fn size(&self) -> i32 {
        self.npoints
    }

    /// `clear()`: none in use.
    pub fn clear(&mut self) {
        self.npoints = 0;
    }

    /// `AddSegment(s)`: `s`'s points appended, `s` emptied.
    pub fn add_segment(&mut self, s: &mut Segment) {
        let new_maxpoints = self.npoints + s.npoints;
        if new_maxpoints > self.maxpoints {
            self.realloc(new_maxpoints);
        }
        let (at, k) = (len(self.npoints), len(s.npoints));
        self.points[at..at + k].copy_from_slice(&s.points[..k]);
        self.npoints += s.npoints;
        s.clear();
    }

    /// `GetPointList()`: the list (its first `size()` in use).
    pub fn point_list(&self) -> &[i32] {
        &self.points
    }

    /// `Transfer(b)`: `b`'s list taken over (count and capacity), `b` left with none.
    pub fn transfer(&mut self, b: &mut Segment) {
        self.npoints = b.npoints;
        self.maxpoints = b.maxpoints;
        self.points = std::mem::take(&mut b.points);
        b.maxpoints = 0;
        b.npoints = 0;
    }
}

/// `check(exp)` (`ASSERT`): `e` on standard output when `exp` is false (nothing else).
pub fn check(out: &mut dyn Write, exp: bool) {
    if !exp {
        let _ = out.write_all(b"e");
    }
}

/// `ErrorExit(string s)` (`globals.cpp`): `\nERROR: <s>\n` on standard output, then the end with
/// status 255 (`exit(-1)`).
pub fn error_exit(out: &mut dyn Write, s: &str) -> Fatal {
    let _ = write!(out, "\nERROR: {s}\n");
    Fatal::Exit(255)
}

/// `Random(nmax)`: `nint(randomNumber(0.0, nmax - 1))`, a number from 0 to `nmax - 1`.
pub fn random(
    g: &mut Globals,
    env: &Environment,
    out: &mut dyn Write,
    err: &mut dyn Write,
    nmax: i32,
) -> Result<i32, Fatal> {
    let x = random_number(g, env, out, err, 0.0, f64::from(nmax) - 1.0)?;
    Ok(nint(g, x))
}
