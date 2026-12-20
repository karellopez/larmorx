// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_remesh`'s remesher (`mris_remesh/remesher.cpp` and `remesher.h`, Martin Reuter's
//! implementation of Botsch and Kobelt's isotropic remeshing, 2004): the mesh tables of
//! [`Remesher`] (points, triangles, the vertex-to-edge matrix `v_to_e`, the edge, triangle and
//! vertex tables), the long edges split at their midpoints and the short ones contracted, each
//! through its priority queue, the tangential smoothing, and the conversion back to a surface.
//!
//! What only the paths `mris_remesh` reaches is translated: the ridge (`makeRidge`, `ridge` is
//! never true), the ordered one-ring and the unqueued loops (`contractShortEdges`,
//! `insertVerticesOnLongEdges`) are not called by the program and are left out. `verbose` is 0, so
//! its messages are left out too.
//!
//! FreeSurfer compiles this file with its assertions active (`#undef NDEBUG` at its top): a failed
//! one prints glibc's message (`mris_remesh: <file>:<line>: <function>: Assertion `<test>'
//! failed.`) and aborts (status 134, standard output not yet written out lost). FS-1520: by default
//! the same message ends the program with status 1 ([`Cx::fail`]).
//!
//! The arithmetic is FreeSurfer's in `double`, operation for operation (`Vector`'s and `Matrix`'s
//! inline operators, left to right; GCC 8.4.0's `-O3` without contraction). The two priority
//! queues are libstdc++'s heap algorithms move for move ([`PQueue`]), so equal or NaN lengths pop
//! in FreeSurfer's order. `SparseMatrix`'s rows, linked lists kept sorted by column, are sorted
//! vectors here: the same entries in the same order. The tables of three (triangles, their edges)
//! and two (edges' vertices) entries are fixed arrays with a length, the edges' triangles two
//! entries in place and the rest beside them: the same contents as FreeSurfer's vectors.

use std::io::Write;

use larmorx_core::defects::FS_1520;
use larmorx_freesurfer_core::cstd::{double_to_int_x86, format_double};
use larmorx_freesurfer_core::diag::BUILD_ROOT;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;

/// The status of a process ended by `SIGABRT`, as a shell reports it.
pub const ABORT: i32 = 134;
/// The status of a process ended by `SIGSEGV`, as a shell reports it.
pub const SEGFAULT: i32 = 139;

type Res<T> = Result<T, Fatal>;
type V3 = [f64; 3];

/// The program's streams and globals as the remesher writes to them (`std::cout`, `std::cerr`).
pub struct Cx<'a> {
    pub g: &'a mut Globals,
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
}

impl Cx<'_> {
    /// `std::cout << text << std::endl`.
    pub fn line(&mut self, text: &str) {
        let _ = self.out.write_all(text.as_bytes());
        let _ = self.out.write_all(b"\n");
        let _ = self.out.flush();
    }

    /// `std::cerr << text << std::endl` (the error stream is tied to the output stream, which
    /// writes through the C library's buffer: standard output is passed on first).
    pub fn eline(&mut self, text: &str) {
        self.g.stderr.mark_cxx_message();
        let _ = self.err.write_all(text.as_bytes());
        let _ = self.err.write_all(b"\n");
        let _ = self.err.flush();
    }

    /// A failed `assert(test)` at `line` of `function`: glibc's message on standard error, then
    /// the abort (`reproduce`: status 134, the run's standard output not written out lost) or, by
    /// default, status 1 (FS-1520).
    pub fn fail(&mut self, line: u32, function: &str, test: &str) -> Fatal {
        let _ = write!(
            self.err,
            "mris_remesh: {BUILD_ROOT}/mris_remesh/remesher.cpp:{line}: {function}: Assertion `{test}' failed.\n"
        );
        let _ = self.err.flush();
        self.g.notices.add(
            &FS_1520,
            format!(
                "mris_remesh: the remesher's check `{test}' failed ({function}, line {line}): FreeSurfer aborts (status 134)"
            ),
        );
        if self.g.notices.reproduce() {
            Fatal::Exit(ABORT)
        } else {
            Fatal::Exit(1)
        }
    }
}

/// `assert(test)`: [`Cx::fail`] when `test` is false.
macro_rules! check {
    ($cx:expr, $ok:expr, $line:expr, $func:expr, $test:expr) => {
        if !$ok {
            return Err($cx.fail($line, $func, $test));
        }
    };
}

const F_RMFREE: &str = "int Remesher::rmFreeVertices(bool)";
const F_EDGES: &str = "void Remesher::createEdges()";
const F_VBOUND: &str = "void Remesher::createVBoundary()";
const F_BK: &str = "void Remesher::remeshBK(unsigned int, double, bool)";
const F_BKV: &str = "void Remesher::remeshBKV(unsigned int, int, bool)";
const F_AREA: &str = "double Remesher::computeArea(unsigned int) const";
const F_RING: &str = "std::vector<int> Remesher::get1Ring(unsigned int, bool) const";
const F_INSERT: &str = "int Remesher::insertVertexOnEdge(const Vector&)";
const F_CONTRACT: &str = "bool Remesher::contractEdge(int, bool)";
const F_CREATEV: &str = "int Remesher::createVertexOnEdge(const Vector&)";
const F_HANGING: &str = "bool Remesher::removeHangingEdge(unsigned int)";
const F_RMTRIA: &str = "bool Remesher::removeTria(unsigned int)";
const F_REPLACE: &str = "int Remesher::replaceVertexInEdges(int, int, bool, int, int)";
const F_RMEDGE: &str = "bool Remesher::rmEdgeInVtoE(int)";
const F_CINTRIA: &str = "void Remesher::contractEdgeInTria(int, int)";
const F_COLLAPSED: &str = "int Remesher::removeCollapsedTrias(int, int)";
const F_MERGE: &str = "bool Remesher::mergeEdges(unsigned int, unsigned int)";
const F_REDIM: &str = "void SparseMatrix::redim(int, int)";
const F_ERASE: &str = "bool SparseMatrix::erase(int, int)";
const F_GETVAL: &str = "double SparseMatrix::getVal(int, int) const";
const F_GETREF: &str = "double& SparseMatrix::getRef(int, int)";
const F_ERASEGET: &str = "double SparseMatrix::eraseGetVal(int, int)";
const F_ISSET: &str = "bool SparseMatrix::isSet(int, int) const";
const T_IJ: &str = "i>=0 && i<row && j>=0 && j<col";

/// A `double` as `std::ostream` writes it by default (`%g`).
pub fn g6(x: f64) -> String {
    format_double("%g", x).unwrap_or_default()
}

/// A `Vector` as its `operator<<` writes it: `[x, y, z]`.
fn vstr(v: &V3) -> String {
    format!("[{}, {}, {}]", g6(v[0]), g6(v[1]), g6(v[2]))
}

/// A `std::vector<int>` as remesher.h's `operator<<` writes it: `[a, b, ]`, nothing when empty.
fn ivec(v: impl IntoIterator<Item = i32>) -> String {
    let mut s = String::new();
    for (k, x) in v.into_iter().enumerate() {
        if k == 0 {
            s.push('[');
        }
        s.push_str(&format!("{x}, "));
    }
    if !s.is_empty() {
        s.push(']');
    }
    s
}

fn sub(a: &V3, b: &V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: &V3, b: &V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// `vect * scalar` (and `scalar * vect`, which calls it).
fn scale(a: &V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: &V3, b: &V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(u: &V3, v: &V3) -> V3 {
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

fn norm(a: &V3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn norm_squared(a: &V3) -> f64 {
    a[0] * a[0] + a[1] * a[1] + a[2] * a[2]
}

/// A `std::vector<int>` of at most three entries (a triangle's vertices or edges). `clear` keeps
/// the entries, as the vector keeps its memory.
#[derive(Clone, Copy, Default, Debug)]
pub struct Three {
    pub v: [i32; 3],
    pub n: u8,
}

impl Three {
    fn of(v: [i32; 3]) -> Three {
        Three { v, n: 3 }
    }

    fn len(&self) -> usize {
        usize::from(self.n)
    }

    fn clear(&mut self) {
        self.n = 0;
    }

    fn text(&self) -> String {
        ivec(self.v[..self.len()].iter().copied())
    }
}

/// A `std::vector<int>` of an edge's two vertices.
#[derive(Clone, Copy, Default, Debug)]
pub struct Two {
    pub v: [i32; 2],
    pub n: u8,
}

impl Two {
    fn len(&self) -> usize {
        usize::from(self.n)
    }

    fn text(&self) -> String {
        ivec(self.v[..self.len()].iter().copied())
    }
}

/// A `std::vector<int>` of an edge's triangles: two in place, the rest beside them.
#[derive(Clone, Default, Debug)]
pub struct Tris {
    n: u32,
    a: [i32; 2],
    more: Vec<i32>,
}

impl Tris {
    fn one(t: i32) -> Tris {
        Tris {
            n: 1,
            a: [t, 0],
            more: Vec::new(),
        }
    }

    fn two(t0: i32, t1: i32) -> Tris {
        Tris {
            n: 2,
            a: [t0, t1],
            more: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.n as usize
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    pub fn get(&self, k: usize) -> i32 {
        if k < 2 { self.a[k] } else { self.more[k - 2] }
    }

    fn set(&mut self, k: usize, x: i32) {
        if k < 2 {
            self.a[k] = x;
        } else {
            self.more[k - 2] = x;
        }
    }

    fn push(&mut self, x: i32) {
        if self.n < 2 {
            self.a[self.n as usize] = x;
        } else {
            self.more.push(x);
        }
        self.n += 1;
    }

    fn pop(&mut self) {
        self.n -= 1;
        if self.n >= 2 {
            self.more.pop();
        }
    }

    fn back(&self) -> i32 {
        self.get(self.len() - 1)
    }

    fn clear(&mut self) {
        self.n = 0;
        self.more.clear();
    }

    fn iter(&self) -> impl Iterator<Item = i32> + '_ {
        (0..self.len()).map(|k| self.get(k))
    }

    fn text(&self) -> String {
        ivec(self.iter())
    }
}

/// `SparseMatrix`: rows of `(column, value)` entries sorted by column (FreeSurfer's lists, which
/// its inserts keep sorted), `row` and `col` its sizes.
#[derive(Default)]
pub struct SparseMatrix {
    row: i32,
    col: i32,
    entries: Vec<Vec<(i32, f64)>>,
}

impl SparseMatrix {
    fn inside(&self, i: i32, j: i32) -> bool {
        i >= 0 && i < self.row && j >= 0 && j < self.col
    }

    /// `redim(m, n)`.
    fn redim(&mut self, cx: &mut Cx, m: i32, n: i32) -> Res<()> {
        check!(cx, m == n, 2086, F_REDIM, "m == n");
        if self.row == m && self.col == n {
            return Ok(());
        }
        self.entries.resize_with(n as usize, Vec::new);
        self.row = n;
        self.col = n;
        Ok(())
    }

    /// `fillzero()`.
    fn fillzero(&mut self) {
        for r in &mut self.entries {
            r.clear();
        }
    }

    /// `erase(i, j)`.
    fn erase(&mut self, cx: &mut Cx, i: i32, j: i32) -> Res<bool> {
        check!(
            cx,
            self.inside(i, j),
            2104,
            F_ERASE,
            "i >= 0 && i < row && j >= 0 && j < col"
        );
        let r = &mut self.entries[i as usize];
        if let Some(k) = r.iter().position(|e| e.0 == j) {
            r.remove(k);
            return Ok(true);
        }
        Ok(false)
    }

    /// `getVal(i, j)`.
    fn get_val(&self, cx: &mut Cx, i: i32, j: i32) -> Res<f64> {
        check!(cx, self.inside(i, j), 2121, F_GETVAL, T_IJ);
        for e in &self.entries[i as usize] {
            if e.0 == j {
                return Ok(e.1);
            } else if e.0 > j {
                return Ok(0.0);
            }
        }
        Ok(0.0)
    }

    /// `setVal(i, j, d)`.
    fn set_val(&mut self, i: i32, j: i32, d: f64) {
        if i >= self.row {
            self.row = i + 1;
            self.col = i + 1;
            self.entries.resize_with((i + 1) as usize, Vec::new);
        }
        let r = &mut self.entries[i as usize];
        let k = r.iter().position(|e| e.0 >= j).unwrap_or(r.len());
        if k < r.len() && r[k].0 == j {
            r[k].1 = d;
        } else {
            r.insert(k, (j, d));
        }
    }

    /// `getRef(i, j)` (the non-constant one, `operator()`): the entry's position in its row, a 0
    /// entry inserted when there is none.
    fn get_ref(&mut self, cx: &mut Cx, i: i32, j: i32) -> Res<usize> {
        if !self.inside(i, j) {
            cx.line(&format!(
                "SparseMatrix::getRef( {i} , {j} ) with row: {}  col: {}",
                self.row, self.col
            ));
            check!(cx, i >= 0, 2173, F_GETREF, "i >= 0");
            check!(cx, i < self.row, 2174, F_GETREF, "i < row");
            check!(cx, j >= 0, 2175, F_GETREF, "j >= 0");
            check!(cx, j < self.col, 2176, F_GETREF, "j < col");
            return Err(Fatal::Exit(1));
        }
        let r = &mut self.entries[i as usize];
        let k = r.iter().position(|e| e.0 >= j).unwrap_or(r.len());
        if k == r.len() || r[k].0 != j {
            r.insert(k, (j, 0.0));
        }
        Ok(k)
    }

    /// `operator()(i, j)` read (inserting a 0 entry when there is none).
    fn at(&mut self, cx: &mut Cx, i: i32, j: i32) -> Res<f64> {
        let k = self.get_ref(cx, i, j)?;
        Ok(self.entries[i as usize][k].1)
    }

    /// `operator()(i, j) = d`.
    fn put(&mut self, cx: &mut Cx, i: i32, j: i32, d: f64) -> Res<()> {
        let k = self.get_ref(cx, i, j)?;
        self.entries[i as usize][k].1 = d;
        Ok(())
    }

    /// `eraseGetVal(i, j)`.
    fn erase_get_val(&mut self, cx: &mut Cx, i: i32, j: i32) -> Res<f64> {
        check!(cx, self.inside(i, j), 2197, F_ERASEGET, T_IJ);
        let r = &mut self.entries[i as usize];
        if let Some(k) = r.iter().position(|e| e.0 == j) {
            return Ok(r.remove(k).1);
        }
        Ok(0.0)
    }

    /// `isSet(i, j)`.
    fn is_set(&self, cx: &mut Cx, i: i32, j: i32) -> Res<bool> {
        check!(cx, self.inside(i, j), 2214, F_ISSET, T_IJ);
        for e in &self.entries[i as usize] {
            if e.0 == j {
                return Ok(true);
            } else if e.0 > j {
                return Ok(false);
            }
        }
        Ok(false)
    }

    /// `getMax()`.
    fn get_max(&self, cx: &mut Cx) -> Res<f64> {
        let mut max = self.get_val(cx, 0, 0)?;
        for r in &self.entries[..self.row.max(0) as usize] {
            for e in r {
                if e.1 > max {
                    max = e.1;
                }
            }
        }
        Ok(max)
    }

    /// `getMin()`.
    fn get_min(&self, cx: &mut Cx) -> Res<f64> {
        let mut min = self.get_val(cx, 0, 0)?;
        for r in &self.entries[..self.row.max(0) as usize] {
            for e in r {
                if e.1 < min {
                    min = e.1;
                }
            }
        }
        Ok(min)
    }
}

/// `std::priority_queue<std::pair<double, int>>` (`std::less`: the largest first) or with
/// `std::greater` (the smallest first), as libstdc++ (GCC 8.4.0) keeps it: `push` is `push_back`
/// and `__push_heap`, `pop` is `__pop_heap` (the last element taken out, the top moved to the end,
/// `__adjust_heap` from the root) and `pop_back`.
pub struct PQueue {
    c: Vec<(f64, i32)>,
    greater: bool,
}

/// `std::pair<double, int>`'s `operator<`.
fn pair_less(a: (f64, i32), b: (f64, i32)) -> bool {
    a.0 < b.0 || (!(b.0 < a.0) && a.1 < b.1)
}

impl PQueue {
    pub fn new(greater: bool) -> PQueue {
        PQueue {
            c: Vec::new(),
            greater,
        }
    }

    fn comp(&self, a: (f64, i32), b: (f64, i32)) -> bool {
        if self.greater {
            pair_less(b, a)
        } else {
            pair_less(a, b)
        }
    }

    pub fn is_empty(&self) -> bool {
        self.c.is_empty()
    }

    pub fn top(&self) -> (f64, i32) {
        self.c[0]
    }

    /// `__push_heap(first, hole, top, value)`.
    fn push_heap(&mut self, mut hole: usize, top: usize, value: (f64, i32)) {
        while hole > top {
            let parent = (hole - 1) / 2;
            if !self.comp(self.c[parent], value) {
                break;
            }
            self.c[hole] = self.c[parent];
            hole = parent;
        }
        self.c[hole] = value;
    }

    pub fn push(&mut self, x: (f64, i32)) {
        self.c.push(x);
        let hole = self.c.len() - 1;
        self.push_heap(hole, 0, x);
    }

    /// `__adjust_heap(first, hole, len, value)`.
    fn adjust_heap(&mut self, mut hole: usize, len: usize, value: (f64, i32)) {
        let top = hole;
        let mut second = hole;
        while second < (len - 1) / 2 {
            second = 2 * (second + 1);
            if self.comp(self.c[second], self.c[second - 1]) {
                second -= 1;
            }
            self.c[hole] = self.c[second];
            hole = second;
        }
        if len & 1 == 0 && second == (len - 2) / 2 {
            second = 2 * (second + 1);
            self.c[hole] = self.c[second - 1];
            hole = second - 1;
        }
        self.push_heap(hole, top, value);
    }

    pub fn pop(&mut self) {
        let n = self.c.len();
        if n > 1 {
            let last = n - 1;
            let value = self.c[last];
            self.c[last] = self.c[0];
            self.adjust_heap(0, last, value);
        }
        self.c.pop();
    }
}

/// `Remesher`'s state.
pub struct Remesher {
    pub points3d: Vec<V3>,
    pub tria: Vec<Three>,
    v_to_e: SparseMatrix,
    t_to_e: Vec<Three>,
    e_to_t: Vec<Tris>,
    e_to_v: Vec<Two>,
    v_to_t: Vec<Vec<i32>>,
    v_to_lv: Vec<Vec<i16>>,
    bedgecount: i32,
    ismanifold: bool,
    onridge: Vec<bool>,
    onboundary: Vec<bool>,
    indexwoboundary: Vec<i32>,
    innercount: i32,
    pointcount: i32,
    vertexn: Vec<V3>,
    elementn: Vec<V3>,
    worstqual: f64,
    averagequal: f64,
    /// `cos(M_PI/3.0)` (glibc's value: the double above 0.5).
    eps: f64,
}

impl Remesher {
    /// `Remesher(surf)`: the points (`x`, `y`, `z` in `double`) and triangles of a surface, then
    /// `init`.
    pub fn new(cx: &mut Cx, points: Vec<V3>, faces: Vec<[i32; 3]>) -> Res<Remesher> {
        let mut r = Remesher {
            points3d: points,
            tria: faces.into_iter().map(Three::of).collect(),
            v_to_e: SparseMatrix::default(),
            t_to_e: Vec::new(),
            e_to_t: Vec::new(),
            e_to_v: Vec::new(),
            v_to_t: Vec::new(),
            v_to_lv: Vec::new(),
            bedgecount: 0,
            ismanifold: false,
            onridge: Vec::new(),
            onboundary: Vec::new(),
            indexwoboundary: Vec::new(),
            innercount: 0,
            pointcount: 0,
            vertexn: Vec::new(),
            elementn: Vec::new(),
            worstqual: 0.0,
            averagequal: 0.0,
            eps: larmorx_core::math::cos(std::f64::consts::PI / 3.0),
        };
        r.init(cx)?;
        Ok(r)
    }

    /// `getPointCount()`.
    pub fn point_count(&self) -> i32 {
        self.points3d.len() as i32
    }

    /// `init()`.
    fn init(&mut self, cx: &mut Cx) -> Res<()> {
        self.rm_free_vertices(cx, false)?;
        self.create_v_to_t();
        self.create_edges(cx)?;
        self.create_v_boundary(cx)?;
        self.create_qualities(0.04);
        Ok(())
    }

    /// `rmFreeVertices(fix)`: the points no triangle uses removed and the rest renumbered;
    /// `init` again with `fix`. Returns the number removed.
    fn rm_free_vertices(&mut self, cx: &mut Cx, fix: bool) -> Res<i32> {
        let hasridge = self.onridge.len() == self.points3d.len();
        let mut newvidx = vec![-1i32; self.points3d.len()];
        for t in &self.tria {
            for i in 0..3 {
                newvidx[t.v[i] as usize] = 0;
            }
        }
        let mut vcount = 0i32;
        for x in newvidx.iter_mut() {
            if *x == 0 {
                *x = vcount;
                vcount += 1;
            }
        }
        let delvertex = self.points3d.len() as i32 - vcount;
        if delvertex > 0 {
            let mut new_points = Vec::with_capacity(vcount as usize);
            for (v, p) in self.points3d.iter().enumerate() {
                if newvidx[v] > -1 {
                    new_points.push(*p);
                }
            }
            self.points3d = new_points;
            for t in 0..self.tria.len() {
                for i in 0..3 {
                    let nv = newvidx[self.tria[t].v[i] as usize];
                    self.tria[t].v[i] = nv;
                    check!(cx, nv != -1, 121, F_RMFREE, "tria[t][i] != -1");
                }
            }
            if hasridge {
                let mut newridge = vec![false; self.points3d.len()];
                for (i, &n) in newvidx.iter().enumerate() {
                    if n != -1 {
                        newridge[n as usize] = self.onridge[i];
                    }
                }
                self.onridge = newridge;
            }
        }
        if fix {
            self.init(cx)?;
        }
        Ok(delvertex)
    }

    /// `createVtoT()`: each point's triangles and its place in them.
    fn create_v_to_t(&mut self) {
        let n = self.points3d.len();
        for l in &mut self.v_to_t {
            l.clear();
        }
        for l in &mut self.v_to_lv {
            l.clear();
        }
        self.v_to_t.resize_with(n, Vec::new);
        self.v_to_lv.resize_with(n, Vec::new);
        for (t, tr) in self.tria.iter().enumerate() {
            for j in 0..3 {
                let vertex = tr.v[j] as usize;
                // triangles come in order: t can only be the list's last
                if self.v_to_t[vertex].last() != Some(&(t as i32)) {
                    self.v_to_t[vertex].push(t as i32);
                    self.v_to_lv[vertex].push(j as i16);
                }
            }
        }
    }

    /// `createEdges()`.
    fn create_edges(&mut self, cx: &mut Cx) -> Res<()> {
        self.e_to_t.clear();
        self.t_to_e.resize(self.tria.len(), Three::default());
        self.e_to_v.clear();
        self.pointcount = self.points3d.len() as i32;
        let pc = self.pointcount;
        self.v_to_e.redim(cx, pc, pc)?;
        self.v_to_e.fillzero();
        let mut ecount = 0i32;
        for t in 0..self.tria.len() {
            let tr = self.tria[t];
            self.t_to_e[t].n = tr.n;
            if tr.len() != 3 {
                cx.eline(&format!(" tria[ {t} ] : {}", tr.text()));
            }
            check!(cx, tr.len() == 3, 207, F_EDGES, "tria[t].size() == 3");
            for e in 0..3 {
                let mut v1 = tr.v[e];
                let mut v2 = tr.v[(e + 1) % 3];
                if v1 > v2 {
                    std::mem::swap(&mut v1, &mut v2);
                }
                if v1 < 0 || v2 >= pc {
                    cx.eline(&format!(" tria[ {t} ]{}", tr.text()));
                    cx.eline(&format!(" pointcount: {pc} v1: {v1} v2: {v2}"));
                    check!(cx, v1 > -1, 219, F_EDGES, "v1 > -1");
                    check!(cx, v2 < pc, 220, F_EDGES, "v2 < pointcount");
                }
                let k = self.v_to_e.get_ref(cx, v1, v2)?;
                let mut edge = double_to_int_x86(self.v_to_e.entries[v1 as usize][k].1) - 1;
                if edge == -1 {
                    self.v_to_e.entries[v1 as usize][k].1 = f64::from(ecount + 1);
                    self.v_to_e.put(cx, v2, v1, f64::from(ecount + 1))?;
                    edge = ecount;
                    self.e_to_v.push(Two { v: [v1, v2], n: 2 });
                    self.e_to_t.push(Tris::one(t as i32));
                    ecount += 1;
                } else {
                    let eu = edge as usize;
                    for tt in 0..self.e_to_t[eu].len() {
                        if self.e_to_t[eu].get(tt) == t as i32 {
                            cx.eline("");
                            cx.eline(&format!(
                                "Tria {t} found in e_to_t[ {edge} ] : {}",
                                self.e_to_t[eu].text()
                            ));
                            cx.eline(&format!(
                                " Maybe tria has double vertex? tria : {}",
                                tr.text()
                            ));
                        }
                        check!(
                            cx,
                            self.e_to_t[eu].get(tt) != t as i32,
                            256,
                            F_EDGES,
                            "e_to_t[edge][tt] != (int)t"
                        );
                    }
                    self.e_to_t[eu].push(t as i32);
                }
                self.t_to_e[t].v[e] = edge;
            }
        }
        Ok(())
    }

    /// `createVBoundary()`.
    fn create_v_boundary(&mut self, cx: &mut Cx) -> Res<()> {
        let esize = self.e_to_t.len();
        check!(cx, esize > 0, 280, F_VBOUND, "esize > 0");
        check!(
            cx,
            esize == self.e_to_v.len(),
            281,
            F_VBOUND,
            "esize == e_to_v.size()"
        );
        let psize = self.points3d.len();
        self.onboundary.clear();
        self.onboundary.resize(psize, false);
        self.bedgecount = 0;
        let mut maxt = 0usize;
        let mut medg = -1i64;
        for e in 0..esize {
            let tnum = self.e_to_t[e].len();
            if tnum > maxt {
                maxt = tnum;
                medg = e as i64;
            }
            if tnum == 1 {
                self.onboundary[self.e_to_v[e].v[0] as usize] = true;
                self.onboundary[self.e_to_v[e].v[1] as usize] = true;
                self.bedgecount += 1;
            }
        }
        self.indexwoboundary.resize(psize, 0);
        self.innercount = 0;
        self.pointcount = psize as i32;
        for v in 0..psize {
            if self.onboundary[v] {
                self.indexwoboundary[v] = -1;
            } else {
                self.indexwoboundary[v] = self.innercount;
                self.innercount += 1;
            }
        }
        self.ismanifold = true;
        if maxt > 2 {
            let m = medg as usize;
            cx.eline(&format!(
                "NOT Manifold: e.g. edge {medg} ( {} , {} )  has {maxt} triangles: {}",
                self.e_to_v[m].v[0],
                self.e_to_v[m].v[1],
                self.e_to_t[m].text()
            ));
            self.ismanifold = false;
        }
        Ok(())
    }

    /// `createQualities(tmin)`: the triangles' qualities' worst and average (the qualities
    /// themselves, and the warning `verbose` prints about those below `tmin`, are never read).
    fn create_qualities(&mut self, _tmin: f64) {
        self.worstqual = 1.0;
        self.averagequal = 0.0;
        for k in 0..self.tria.len() {
            let t = self.compute_quality(k).abs();
            if t < self.worstqual {
                self.worstqual = t;
            }
            self.averagequal += t;
        }
        self.averagequal /= self.tria.len() as f64;
    }

    /// `computeQuality(k)`.
    fn compute_quality(&self, k: usize) -> f64 {
        let t = &self.tria[k];
        let p1 = self.points3d[t.v[0] as usize];
        let p2 = self.points3d[t.v[1] as usize];
        let p3 = self.points3d[t.v[2] as usize];
        let d1 = sub(&p2, &p1);
        let d2 = sub(&p3, &p2);
        let d3 = sub(&p3, &p1);
        let lsumsq = norm_squared(&d1) + norm_squared(&d2) + norm_squared(&d3);
        let a = 0.5 * norm(&cross(&d1, &d3));
        4.0 * 3.0f64.sqrt() * a / lsumsq
    }

    /// `remeshBK(it, l)` (the ridge off): Botsch and Kobelt's remeshing to edge length `l` (a
    /// negative `l`: 0.8 times the average edge length).
    pub fn remesh_bk(&mut self, cx: &mut Cx, it: u32, mut l: f64) -> Res<()> {
        let qual0 = self.averagequal;
        if l < 0.0 {
            let f = 0.8;
            l = f * self.average_edge_length();
            cx.line(&format!("   adjusted l: {}", g6(l)));
        }
        self.onridge.clear();
        cx.line(&format!(
            "remeshing to edge length {} with {it} iterations",
            g6(l)
        ));
        for _ii in 0..it {
            while self.insert_vertices_on_long_edges_queue(cx, l * 4.0 / 3.0, -1)? > 0 {}
            self.init(cx)?;
            check!(
                cx,
                self.onridge.len() == self.points3d.len() || self.onridge.is_empty(),
                407,
                F_BK,
                "onridge.size() == points3d.size() || onridge.size() == 0"
            );
            while self.contract_short_edges_queue(cx, l * 4.0 / 5.0, -1)? > 0 {}
            check!(
                cx,
                self.onridge.len() == self.points3d.len() || self.onridge.is_empty(),
                417,
                F_BK,
                "onridge.size() == points3d.size() || onridge.size() == 0"
            );
            self.tangential_smoothing(cx, 2, true, true)?;
        }
        self.init(cx)?;
        let cs = self.check_structure(cx)?;
        if cs > 0 {
            return Err(Fatal::Exit(cs));
        }
        let qual1 = self.averagequal;
        cx.line("");
        cx.line(&format!(
            "avg qual before   : {}  after: {}",
            g6(qual0),
            g6(qual1)
        ));
        cx.line("");
        Ok(())
    }

    /// `remeshBKV(it, vnum)` (the ridge off): the remeshing to `vnum` vertices.
    pub fn remesh_bkv(&mut self, cx: &mut Cx, it: u32, vnum: i32) -> Res<()> {
        cx.line(&format!(" Remesher::remeshBKV( {it} , {vnum} )"));
        if vnum < 0 {
            cx.eline("Error: specify number of target vertices!");
            return Err(Fatal::Exit(1));
        }
        let qual0 = self.averagequal;
        let vcount = self.point_count();
        let avel = self.average_edge_length();
        let area = self.compute_area_total();
        let s3 = 3.0f64.sqrt();
        let s0 = (2.0 * area / (s3 * f64::from(vcount))).sqrt();
        let st = (2.0 * area / (s3 * f64::from(vnum))).sqrt();
        cx.line(&format!("vcount = {vcount}  vnum: {vnum}"));
        cx.line(&format!("area   = {}  avel: {}", g6(area), g6(avel)));
        cx.line(&format!("s0     = {}  st:   {}", g6(s0), g6(st)));
        self.onridge.clear();
        let mut maxndown = -1i32;
        let itf = f64::from(it);
        for ii in 0..it {
            let ii1 = f64::from(ii) + 1.0;
            let targetn = double_to_int_x86(
                ((itf - ii1) / itf) * f64::from(vcount) + (ii1 / itf) * f64::from(vnum),
            );
            let targetl = ((itf - ii1) / itf) * avel + (ii1 / itf) * st;
            cx.line("");
            cx.line(&format!("Targetn: {targetn}"));
            cx.line(&format!("points: {}", self.point_count()));
            cx.line(&format!(
                "Targetl: {}  avg l: {}",
                g6(targetl),
                g6(self.average_edge_length())
            ));
            let mut n = 100;
            while n > 0 {
                n = self.insert_vertices_on_long_edges_queue(cx, targetl * 4.0 / 3.0, -1)?;
            }
            self.init(cx)?;
            maxndown = self.point_count().wrapping_sub(targetn);
            if maxndown < 0 {
                maxndown = double_to_int_x86(0.1 * f64::from(maxndown).abs());
            } else {
                maxndown = double_to_int_x86(1.1 * f64::from(maxndown));
            }
            if ii == it - 1 {
                maxndown = self.point_count() - vnum;
                if maxndown < 0 {
                    cx.eline(&format!(
                        "Error, too small before last shrinking step: {}",
                        self.point_count()
                    ));
                    return Err(Fatal::Exit(1));
                }
            }
            cx.line("");
            cx.line(&format!(
                " points: {} Maxndown:{maxndown}",
                self.point_count()
            ));
            let mut n = 1;
            while n > 0 && maxndown != 0 {
                n = self.contract_short_edges_queue(cx, targetl * 4.0 / 5.0, maxndown)?;
                maxndown -= n;
            }
            self.tangential_smoothing(cx, 2, true, true)?;
            cx.line(&format!(" Points: {}", self.point_count()));
            cx.line(&format!("  avg edge: {}", g6(self.average_edge_length())));
        }
        check!(cx, maxndown == 0, 517, F_BKV, "maxndown == 0");
        cx.line(&format!("Final Points: {}", self.point_count()));
        cx.line(&format!(
            "final avg edge: {}",
            g6(self.average_edge_length())
        ));
        let qual1 = self.averagequal;
        cx.line("");
        cx.line(&format!(
            "avg qual before   : {}  after: {}",
            g6(qual0),
            g6(qual1)
        ));
        cx.line("");
        Ok(())
    }

    /// `checkStructure()`: 0, or the number of the first test the tables fail.
    fn check_structure(&mut self, cx: &mut Cx) -> Res<i32> {
        if self.tria.len() != self.t_to_e.len() {
            return Ok(1);
        }
        if self.e_to_v.len() != self.e_to_t.len() {
            return Ok(2);
        }
        if self.v_to_e.row != self.points3d.len() as i32 {
            return Ok(3);
        }
        if self.onboundary.len() != self.points3d.len() {
            return Ok(4);
        }
        if self.pointcount != self.points3d.len() as i32 {
            return Ok(5);
        }
        if self.indexwoboundary.len() as i32 != self.pointcount {
            return Ok(6);
        }
        for t in 0..self.tria.len() {
            if self.tria[t].len() != 3 {
                return Ok(7);
            }
            if self.t_to_e[t].len() != 3 {
                return Ok(8);
            }
        }
        for e in &self.e_to_v {
            if e.len() != 2 {
                return Ok(9);
            }
        }
        for e in 0..self.e_to_v.len() {
            let [v0, v1] = self.e_to_v[e].v;
            if v0 == -1 || v1 == -1 {
                return Ok(10);
            }
            if double_to_int_x86(self.v_to_e.at(cx, v0, v1)?) - 1 != e as i32 {
                cx.line(" v_to_e not correct (1)");
                return Ok(10);
            }
            if double_to_int_x86(self.v_to_e.at(cx, v1, v0)?) - 1 != e as i32 {
                cx.line(" v_to_e not correct (2)");
                return Ok(11);
            }
        }
        let maxe = double_to_int_x86(self.v_to_e.get_max(cx)?) - 1;
        let mine = double_to_int_x86(self.v_to_e.get_min(cx)?) - 1;
        if mine < -1 || maxe >= self.e_to_v.len() as i32 {
            return Ok(12);
        }
        let pc = self.pointcount;
        for t in 0..self.tria.len() {
            for j in 0..3 {
                if self.tria[t].v[j] < 0 || self.tria[t].v[j] >= pc {
                    return Ok(13);
                }
                if self.t_to_e[t].v[j] < 0 || self.t_to_e[t].v[j] >= self.e_to_t.len() as i32 {
                    return Ok(14);
                }
            }
        }
        // test 15 (`e_to_t.size() == 0` inside the loop over it) never fails
        for t in 0..self.tria.len() {
            for j in 0..3 {
                let v0 = self.tria[t].v[j];
                let v1 = self.tria[t].v[(j + 1) % 3];
                if v0 == -1 || v1 == -1 {
                    return Ok(16);
                }
                let e = self.t_to_e[t].v[j];
                if double_to_int_x86(self.v_to_e.at(cx, v0, v1)?) != e + 1 {
                    return Ok(16);
                }
                if double_to_int_x86(self.v_to_e.at(cx, v1, v0)?) != e + 1 {
                    return Ok(17);
                }
                let ev = self.e_to_v[e as usize].v;
                if ev[0] != v0 && ev[1] != v0 {
                    return Ok(18);
                }
                if ev[0] != v1 && ev[1] != v1 {
                    return Ok(19);
                }
                if !self.e_to_t[e as usize].iter().any(|x| x == t as i32) {
                    return Ok(20);
                }
            }
        }
        for t in 0..self.tria.len() {
            for j in 0..3 {
                let e = self.t_to_e[t].v[j] as usize;
                if !self.e_to_t[e].iter().any(|x| x == t as i32) {
                    return Ok(21);
                }
            }
        }
        for e in 0..self.e_to_t.len() {
            for lt in 0..self.e_to_t[e].len() {
                let t = self.e_to_t[e].get(lt) as usize;
                if !(0..3).any(|j| self.t_to_e[t].v[j] == e as i32) {
                    return Ok(22);
                }
            }
        }
        for e in 0..self.e_to_t.len() {
            if self.e_to_t[e].len() == 1 {
                let [a, b] = self.e_to_v[e].v;
                if !self.onboundary[a as usize] || !self.onboundary[b as usize] {
                    return Ok(23);
                }
            }
        }
        let mut icount = 0;
        for p in 0..self.points3d.len() {
            if self.onboundary[p] && self.indexwoboundary[p] != -1 {
                return Ok(24);
            }
            if !self.onboundary[p]
                && (self.indexwoboundary[p] < 0 || self.indexwoboundary[p] >= self.innercount)
            {
                return Ok(25);
            }
            if !self.onboundary[p] {
                icount += 1;
            }
        }
        if icount != self.innercount {
            return Ok(26);
        }
        Ok(0)
    }

    /// `computeArea(tidx)`.
    fn compute_area(&self, cx: &mut Cx, tidx: usize) -> Res<f64> {
        check!(
            cx,
            tidx < self.tria.len(),
            661,
            F_AREA,
            "tidx < tria.size()"
        );
        let t = &self.tria[tidx];
        let p0 = self.points3d[t.v[0] as usize];
        let cr = cross(
            &sub(&self.points3d[t.v[1] as usize], &p0),
            &sub(&self.points3d[t.v[2] as usize], &p0),
        );
        Ok(norm(&cr) / 2.0)
    }

    /// `computeArea()`: the total area.
    fn compute_area_total(&self) -> f64 {
        let mut area = 0.0;
        for t in &self.tria {
            let p0 = self.points3d[t.v[0] as usize];
            let cr = cross(
                &sub(&self.points3d[t.v[1] as usize], &p0),
                &sub(&self.points3d[t.v[2] as usize], &p0),
            );
            area += norm(&cr);
        }
        area / 2.0
    }

    /// `getAverageEdgeLength()`.
    fn average_edge_length(&self) -> f64 {
        let mut l = 0.0;
        for e in &self.e_to_v {
            l += norm(&sub(
                &self.points3d[e.v[0] as usize],
                &self.points3d[e.v[1] as usize],
            ));
        }
        l / self.e_to_v.len() as f64
    }

    fn edge_length(&self, i: usize) -> f64 {
        let e = self.e_to_v[i].v;
        norm(&sub(
            &self.points3d[e[0] as usize],
            &self.points3d[e[1] as usize],
        ))
    }

    /// `contractShortEdgesQueue(l, maxn)`: the inner edges shorter than `l` contracted, the
    /// shortest first, at most `maxn` (-1: no limit); then the collapsed triangles removed.
    fn contract_short_edges_queue(&mut self, cx: &mut Cx, mut l: f64, maxn: i32) -> Res<i32> {
        if l == -1.0 {
            l = 0.9 * self.average_edge_length() * 4.0 / 5.0;
        }
        self.create_element_n(true);
        let mut en = 0i32;
        let mut q = PQueue::new(true);
        for i in 0..self.e_to_v.len() {
            if self.e_to_t[i].is_empty() {
                continue;
            }
            let [v1, v2] = self.e_to_v[i].v;
            if self.e_to_t[i].len() < 2
                || self.onboundary[v1 as usize]
                || self.onboundary[v2 as usize]
            {
                continue;
            }
            q.push((self.edge_length(i), i as i32));
        }
        while !q.is_empty() && q.top().0 < l && maxn != en {
            let (len, i) = q.top();
            q.pop();
            let iu = i as usize;
            if self.e_to_t[iu].is_empty() {
                continue;
            }
            let ll = self.edge_length(iu);
            if ll > len {
                q.push((ll, i));
            } else if self.contract_edge(cx, i)? {
                en += 1;
            }
        }
        self.rm_trias(cx, true)?;
        Ok(en)
    }

    /// `insertVerticesOnLongEdgesQueue(l, maxn)`: the edges longer than `l` split at their
    /// midpoints, the longest first, at most `maxn` (-1: no limit). Returns the number split.
    fn insert_vertices_on_long_edges_queue(
        &mut self,
        cx: &mut Cx,
        mut l: f64,
        maxn: i32,
    ) -> Res<i32> {
        if l == -1.0 {
            l = 0.9 * self.average_edge_length() * 4.0 / 3.0;
        }
        let es = self.e_to_v.len();
        let mut vnum = 0i32;
        let mut q = PQueue::new(false);
        q.c.reserve(es);
        for i in 0..es {
            q.push((self.edge_length(i), i as i32));
        }
        while !q.is_empty() && q.top().0 > l && maxn != vnum {
            let (len, i) = q.top();
            q.pop();
            let iu = i as usize;
            if self.e_to_t[iu].is_empty() {
                continue;
            }
            let ll = self.edge_length(iu);
            if ll < len {
                q.push((ll, i));
            } else {
                let [v1, v2] = self.e_to_v[iu].v;
                self.insert_vertex_on_edge(cx, v1, v2, 0.5)?;
                vnum += 1;
            }
        }
        Ok(vnum)
    }

    /// `tangentialSmoothing(it, gravity, tangent)`.
    fn tangential_smoothing(
        &mut self,
        cx: &mut Cx,
        it: i32,
        gravity: bool,
        tangent: bool,
    ) -> Res<()> {
        let n = self.points3d.len();
        let mut a: Vec<f64> = Vec::new();
        let mut ring: Vec<i32> = Vec::new();
        for _run in 0..it {
            a.clear();
            if gravity {
                a.resize(n, 0.0);
                for t in 0..self.tria.len() {
                    let ta = self.compute_area(cx, t)? / 3.0;
                    for i in 0..3 {
                        a[self.tria[t].v[i] as usize] += ta;
                    }
                }
            } else {
                a.resize(n, 1.0);
            }
            self.create_vertex_n_simple(cx, true);
            for i in 0..n {
                if self.onboundary[i] {
                    continue;
                }
                if self.onridge.len() == n && self.onridge[i] {
                    continue;
                }
                self.get_1_ring(cx, i, &mut ring)?;
                if ring.is_empty() {
                    continue;
                }
                let mut gi = [0.0f64; 3];
                let mut d = 0.0f64;
                for &nj in &ring {
                    let w = a[nj as usize];
                    d += w;
                    gi = add(&gi, &scale(&self.points3d[nj as usize], w));
                }
                gi = scale(&gi, 1.0 / d);
                let p = self.points3d[i];
                if tangent {
                    let lambda = 0.99;
                    let vn = self.vertexn[i];
                    // I - M, M(ii, jj) = n[ii] * n[jj]
                    let mut im = [0.0f64; 9];
                    for ii in 0..3 {
                        for jj in 0..3 {
                            let id = if ii == jj { 1.0 } else { 0.0 };
                            im[3 * ii + jj] = id - vn[ii] * vn[jj];
                        }
                    }
                    let dv = sub(&gi, &p);
                    let mv = [
                        im[0] * dv[0] + im[1] * dv[1] + im[2] * dv[2],
                        im[3] * dv[0] + im[4] * dv[1] + im[5] * dv[2],
                        im[6] * dv[0] + im[7] * dv[1] + im[8] * dv[2],
                    ];
                    self.points3d[i] = add(&p, &scale(&mv, lambda));
                } else {
                    self.points3d[i] = gi;
                }
            }
        }
        Ok(())
    }

    /// `get1Ring(vn, false)`: the neighbours of `vn` in the order of its `v_to_e` row, none when
    /// one of its edges has more than two triangles.
    fn get_1_ring(&self, cx: &mut Cx, vn: usize, ret: &mut Vec<i32>) -> Res<()> {
        check!(
            cx,
            vn < self.points3d.len(),
            999,
            F_RING,
            "vn < points3d.size()"
        );
        ret.clear();
        let row = &self.v_to_e.entries[vn];
        for e in row {
            ret.push(e.0);
            let edge = double_to_int_x86(e.1) - 1;
            if self.e_to_t[edge as usize].len() > 2 {
                ret.clear();
                return Ok(());
            }
        }
        if ret.is_empty() {
            // `ret[0]` of a vector never filled: a null pointer read
            return Err(Fatal::Exit(SEGFAULT));
        }
        let mut rs = ret.len();
        if ret[0] == ret[rs - 1] {
            rs -= 1;
        }
        check!(cx, rs == row.len(), 1094, F_RING, "rs == (int)row.size()");
        Ok(())
    }

    /// `createVertexNSimple(force)`: the vertex normals, the sums of their triangles' normals
    /// normalized (a zero length is reported).
    fn create_vertex_n_simple(&mut self, cx: &mut Cx, force: bool) {
        if self.vertexn.len() == self.points3d.len() && !force {
            return;
        }
        self.create_element_n(force);
        let n = self.points3d.len();
        self.vertexn.clear();
        self.vertexn.resize(n, [0.0; 3]);
        for (elem, t) in self.tria.iter().enumerate() {
            for knoten in 0..3 {
                let idx = t.v[knoten] as usize;
                self.vertexn[idx] = add(&self.vertexn[idx], &self.elementn[elem]);
            }
        }
        for idx in 0..n {
            let length = norm(&self.vertexn[idx]);
            if length < 0.0000001 {
                cx.line(&format!(
                    "Remesher.createVertexN {idx}: normal length is zero!"
                ));
                let tn = &self.v_to_t[idx];
                cx.line(&format!("  tn : {}", ivec(tn.iter().copied())));
                for &t in tn {
                    cx.line(&format!(
                        " tria {t} : {} tnormal: {}",
                        self.tria[t as usize].text(),
                        vstr(&self.elementn[t as usize])
                    ));
                }
            }
            self.vertexn[idx] = scale(&self.vertexn[idx], 1.0 / length);
        }
    }

    /// `createElementN(force)`: the triangles' unit normals (0 for a normal shorter than 1e-11).
    fn create_element_n(&mut self, force: bool) {
        if self.elementn.len() == self.tria.len() && !force {
            return;
        }
        self.elementn.resize(self.tria.len(), [0.0; 3]);
        for i in 0..self.tria.len() {
            let t = &self.tria[i];
            let p1 = self.points3d[t.v[0] as usize];
            let p2 = self.points3d[t.v[1] as usize];
            let p3 = self.points3d[t.v[2] as usize];
            let n = cross(&sub(&p2, &p1), &sub(&p3, &p1));
            self.elementn[i] = if norm(&n) < 0.00000000001 {
                [0.0; 3]
            } else {
                scale(&n, 1.0 / norm(&n))
            };
        }
    }

    /// `insertVertexOnEdge(Vector(v1, v2, w))`: a point on edge `v1`-`v2` (at `w * v1 + (1 - w)
    /// * v2`), the edge and its triangles split; the tables updated but `v_to_t`. Returns the
    /// new point's number.
    fn insert_vertex_on_edge(&mut self, cx: &mut Cx, v1o: i32, v2o: i32, wo: f64) -> Res<i32> {
        let (mut v1, mut v2) = (v1o, v2o);
        if v1 > v2 {
            std::mem::swap(&mut v1, &mut v2);
        }
        let np = self.points3d.len() as i32;
        check!(cx, v1 < np, 1186, F_INSERT, "v1 < (int)points3d.size()");
        check!(cx, v2 < np, 1187, F_INSERT, "v2 < (int)points3d.size()");
        let e = double_to_int_x86(self.v_to_e.at(cx, v1, v2)?) - 1;
        check!(cx, e > -1, 1189, F_INSERT, "e > -1");
        let eu = e as usize;
        let ev = self.e_to_v[eu].v;
        check!(
            cx,
            (ev[0] == v1 && ev[1] == v2) || (ev[0] == v2 && ev[1] == v1),
            1190,
            F_INSERT,
            "(e_to_v[e][0] == v1 && e_to_v[e][1] == v2) || (e_to_v[e][0] == v2 && e_to_v[e][1] == v1)"
        );
        let ni = self.create_vertex_on_edge(cx, v1o, v2o, wo)?;
        self.pointcount += 1;
        if self.e_to_t[eu].len() == 1 {
            self.onboundary.push(true);
            self.indexwoboundary.push(-1);
        } else {
            self.onboundary.push(false);
            self.indexwoboundary.push(self.innercount);
            self.innercount += 1;
        }
        if self.onridge.len() == self.points3d.len().wrapping_sub(1) {
            let r = self.onridge[v1 as usize] && self.onridge[v2 as usize];
            self.onridge.push(r);
        }
        let en = self.e_to_v.len() as i32;
        self.e_to_v.push(Two { v: [ni, v2], n: 2 });
        self.v_to_e.redim(cx, ni + 1, ni + 1)?;
        self.v_to_e.put(cx, v2, ni, f64::from(en + 1))?;
        self.v_to_e.put(cx, ni, v2, f64::from(en + 1))?;
        if self.e_to_v[eu].v[0] == v2 {
            self.e_to_v[eu].v[0] = ni;
        } else {
            check!(
                cx,
                self.e_to_v[eu].v[1] == v2,
                1235,
                F_INSERT,
                "e_to_v[e][1] == v2"
            );
            self.e_to_v[eu].v[1] = ni;
        }
        self.v_to_e.put(cx, v1, ni, f64::from(e + 1))?;
        self.v_to_e.put(cx, ni, v1, f64::from(e + 1))?;
        self.v_to_e.erase(cx, v1, v2)?;
        self.v_to_e.erase(cx, v2, v1)?;
        self.e_to_t.push(Tris::default());
        let enu = en as usize;
        let mut etote = Tris::default();
        let mut ti = 0;
        while ti < self.e_to_t[eu].len() {
            let t = self.e_to_t[eu].get(ti);
            let tu = t as usize;
            let tr = self.tria[tu].v;
            let mut vother = 0usize;
            while vother < 3 {
                if tr[vother] != v1 && tr[vother] != v2 {
                    break;
                }
                vother += 1;
            }
            check!(cx, vother < 3, 1256, F_INSERT, "vother < 3");
            let mut reverse = false;
            if tr[(vother + 1) % 3] == v2 {
                check!(
                    cx,
                    tr[(vother + 2) % 3] == v1,
                    1264,
                    F_INSERT,
                    "tria[t][(vother+2)%3] == v1"
                );
                reverse = true;
            } else {
                check!(
                    cx,
                    tr[(vother + 1) % 3] == v1,
                    1269,
                    F_INSERT,
                    "tria[t][(vother+1)%3] == v1"
                );
                check!(
                    cx,
                    tr[(vother + 2) % 3] == v2,
                    1270,
                    F_INSERT,
                    "tria[t][(vother+2)%3] == v2"
                );
            }
            let other = tr[vother];
            let eint = self.e_to_v.len() as i32;
            self.e_to_v.push(Two {
                v: [other, ni],
                n: 2,
            });
            self.v_to_e.put(cx, other, ni, f64::from(eint + 1))?;
            self.v_to_e.put(cx, ni, other, f64::from(eint + 1))?;
            let t2i = self.tria.len() as i32;
            self.tria.push(Three::of([ni, other, tr[(vother + 1) % 3]]));
            let tte = self.t_to_e[tu].v[vother];
            self.t_to_e
                .push(Three::of([eint, tte, if reverse { en } else { e }]));
            let mut cc = 0;
            let tteu = tte as usize;
            for tt in 0..self.e_to_t[tteu].len() {
                if self.e_to_t[tteu].get(tt) == t {
                    self.e_to_t[tteu].set(tt, t2i);
                    cc += 1;
                }
            }
            check!(cx, cc == 1, 1302, F_INSERT, "cc ==1");
            self.e_to_t.push(Tris::two(t, t2i));
            self.tria[tu].v[(vother + 1) % 3] = ni;
            self.t_to_e[tu].v[vother] = eint;
            self.t_to_e[tu].v[(vother + 1) % 3] = if reverse { e } else { en };
            if reverse {
                self.e_to_t[enu].push(t2i);
                etote.push(t);
            } else {
                self.e_to_t[enu].push(t);
                etote.push(t2i);
            }
            ti += 1;
        }
        self.e_to_t[eu] = etote;
        Ok(self.pointcount - 1)
    }

    /// `createVertexOnEdge(Vector(v1, v2, w))`: the point `w * v1 + (1 - w) * v2` (`v1` the
    /// smaller number) added; a NaN first coordinate ends the program (status 1).
    fn create_vertex_on_edge(&mut self, cx: &mut Cx, v1o: i32, v2o: i32, wo: f64) -> Res<i32> {
        let (mut v1, mut v2, mut w) = (v1o, v2o, wo);
        let np = self.points3d.len() as i32;
        check!(cx, v1 < np, 1553, F_CREATEV, "v1 < (int)points3d.size()");
        check!(cx, v2 < np, 1554, F_CREATEV, "v2 < (int)points3d.size()");
        if v1 > v2 {
            std::mem::swap(&mut v1, &mut v2);
            w = 1.0 - w;
        }
        let nv = add(
            &scale(&self.points3d[v1 as usize], w),
            &scale(&self.points3d[v2 as usize], 1.0 - w),
        );
        if nv[0].is_nan() {
            cx.eline(&format!(
                " createVertexOnEdge ERROR point nan? {}",
                vstr(&nv)
            ));
            return Err(Fatal::Exit(1));
        }
        self.points3d.push(nv);
        Ok(self.points3d.len() as i32 - 1)
    }

    /// `contractEdge(eidx)`: the inner edge contracted to its midpoint unless that collapses a
    /// larger triangle or turns a neighbouring triangle's normal by more than 60 degrees; the
    /// emptied triangles stay in the tables (cleared) until `rmTrias`.
    fn contract_edge(&mut self, cx: &mut Cx, eidx: i32) -> Res<bool> {
        let ei = eidx as usize;
        if self.e_to_t[ei].is_empty() {
            return Ok(false);
        }
        check!(cx, self.ismanifold, 1358, F_CONTRACT, "ismanifold");
        let [v0, v1] = self.e_to_v[ei].v;
        check!(
            cx,
            self.e_to_t[ei].len() == 2,
            1366,
            F_CONTRACT,
            "e_to_t[eidx].size() ==2"
        );
        let t0 = self.e_to_t[ei].get(0);
        let t1 = self.e_to_t[ei].get(1);
        let tr0 = self.tria[t0 as usize].v;
        let mut vt0 = tr0[0];
        if vt0 == v0 || vt0 == v1 {
            vt0 = tr0[1];
        }
        if vt0 == v0 || vt0 == v1 {
            vt0 = tr0[2];
        }
        check!(
            cx,
            vt0 != v0 && vt0 != v1,
            1373,
            F_CONTRACT,
            "vt0 != v0 && vt0 != v1"
        );
        let tr1 = self.tria[t1 as usize].v;
        let mut vt1 = tr1[0];
        if vt1 == v0 || vt1 == v1 {
            vt1 = tr1[1];
        }
        if vt1 == v0 || vt1 == v1 {
            vt1 = tr1[2];
        }
        check!(
            cx,
            vt1 != v0 && vt1 != v1,
            1377,
            F_CONTRACT,
            "vt1 != v0 && vt1 != v1"
        );
        let sup = self.replace_vertex_in_edges(cx, v1, v0, true, vt0, vt1)?;
        if sup > 0 {
            return Ok(false);
        }
        let (p0, p1) = (self.points3d[v0 as usize], self.points3d[v1 as usize]);
        let mut midpoint = scale(&add(&p0, &p1), 0.5);
        let mut ridge = false;
        if self.onridge.len() == self.points3d.len() {
            let (r0, r1) = (self.onridge[v0 as usize], self.onridge[v1 as usize]);
            if r0 && !r1 {
                midpoint = p0;
                ridge = true;
            }
            if r1 && !r0 {
                midpoint = p1;
                ridge = true;
            }
            if r0 && r1 {
                return Ok(false);
            }
        }
        let eps = self.eps;
        for (vv, line, test) in [
            (v0, 1417u32, "tria[tt][lv] == v0"),
            (v1, 1441u32, "tria[tt][lv] == v1"),
        ] {
            let vu = vv as usize;
            for t in 0..self.v_to_t[vu].len() {
                let tt = self.v_to_t[vu][t];
                if tt == t0 || tt == t1 {
                    continue;
                }
                let lv = self.v_to_lv[vu][t] as usize;
                let tr = self.tria[tt as usize].v;
                check!(cx, tr[lv] == vv, line, F_CONTRACT, test);
                let pb = tr[(lv + 1) % 3] as usize;
                let pc = tr[(lv + 2) % 3] as usize;
                let tn = cross(
                    &sub(&self.points3d[pb], &midpoint),
                    &sub(&self.points3d[pc], &midpoint),
                );
                let proj = dot(&tn, &self.elementn[tt as usize]) / norm(&tn);
                if proj < eps {
                    return Ok(false);
                }
            }
        }
        self.points3d[v0 as usize] = midpoint;
        if ridge {
            self.onridge[v0 as usize] = true;
        }
        self.contract_edge_in_tria(cx, eidx, t0)?;
        self.contract_edge_in_tria(cx, eidx, t1)?;
        let (v0u, v1u) = (v0 as usize, v1 as usize);
        for lt in 0..self.v_to_t[v1u].len() {
            let tnum = self.v_to_t[v1u][lt] as usize;
            let lvid = self.v_to_lv[v1u][lt] as usize;
            self.tria[tnum].v[lvid] = v0;
        }
        self.rm_tria_in_v_to_t(v0u, t0);
        self.rm_tria_in_v_to_t(v0u, t1);
        self.rm_tria_in_v_to_t(v1u, t0);
        self.rm_tria_in_v_to_t(v1u, t1);
        self.rm_tria_in_v_to_t(vt0 as usize, t0);
        self.rm_tria_in_v_to_t(vt1 as usize, t1);
        let moved_t = std::mem::take(&mut self.v_to_t[v1u]);
        let moved_lv = std::mem::take(&mut self.v_to_lv[v1u]);
        self.v_to_t[v0u].extend_from_slice(&moved_t);
        self.v_to_lv[v0u].extend_from_slice(&moved_lv);
        // the emptied lists keep their memory (C++'s clear)
        self.v_to_t[v1u] = moved_t;
        self.v_to_t[v1u].clear();
        self.v_to_lv[v1u] = moved_lv;
        self.v_to_lv[v1u].clear();
        self.rm_edge_in_v_to_e(cx, eidx)?;
        let special = self.replace_vertex_in_edges(cx, v1, v0, false, -1, -1)?;
        self.e_to_t[ei].clear();
        self.e_to_v[ei].n = 0;
        self.tria[t0 as usize].clear();
        self.tria[t1 as usize].clear();
        self.t_to_e[t0 as usize].clear();
        self.t_to_e[t1 as usize].clear();
        let mut sp = 0;
        for start in [vt0, vt1] {
            let mut nextv = start;
            while nextv != -1 {
                nextv = self.remove_collapsed_trias(cx, nextv, v0)?;
                if nextv != -1 {
                    sp += 1;
                }
            }
        }
        check!(cx, sp == special, 1540, F_CONTRACT, "sp == special");
        Ok(true)
    }

    /// `rmTrias(fix)`: the cleared triangles (or with a vertex -1) removed, each replaced by the
    /// last; then `rmFreeVertices(fix)` when `fix` or one was found.
    fn rm_trias(&mut self, cx: &mut Cx, fix: bool) -> Res<bool> {
        let mut found = false;
        let mut t = 0;
        while t < self.tria.len() {
            let tr = self.tria[t];
            if tr.len() == 0 || tr.v[0] == -1 || tr.v[1] == -1 || tr.v[2] == -1 {
                let last = *self.tria.last().expect("a triangle");
                self.tria[t] = last;
                self.tria.pop();
                found = true;
                continue;
            }
            t += 1;
        }
        if fix || found {
            self.rm_free_vertices(cx, fix)?;
        }
        Ok(found)
    }

    /// `removeHangingEdge(eidx)`: an edge without triangles taken out of `v_to_e` and cleared.
    fn remove_hanging_edge(&mut self, cx: &mut Cx, eidx: usize) -> Res<bool> {
        check!(
            cx,
            eidx < self.e_to_v.len(),
            1627,
            F_HANGING,
            "eidx < e_to_v.size()"
        );
        if !self.e_to_t[eidx].is_empty() {
            return Ok(false);
        }
        check!(
            cx,
            self.e_to_v[eidx].len() == 2,
            1629,
            F_HANGING,
            "e_to_v[eidx].size() == 2"
        );
        let [a, b] = self.e_to_v[eidx].v;
        for (x, y, line) in [(a, b, 1638u32), (b, a, 1644u32)] {
            let e = double_to_int_x86(self.v_to_e.erase_get_val(cx, x, y)?) - 1;
            if e != eidx as i32 {
                cx.eline(&format!(
                    " hanging edge: {eidx} e_to_v: {} but e {e}",
                    self.e_to_v[eidx].text()
                ));
            }
            check!(cx, e == eidx as i32, line, F_HANGING, "e == (int) eidx");
        }
        self.e_to_v[eidx].n = 0;
        Ok(true)
    }

    /// `removeTria(tidx)`: the triangle taken out of its edges' and vertices' lists (an edge left
    /// without triangles removed) and cleared; its steps on standard output.
    fn remove_tria(&mut self, cx: &mut Cx, tidx: usize) -> Res<bool> {
        cx.line(&format!("Remesher::removeTria( {tidx} )"));
        check!(
            cx,
            tidx < self.tria.len(),
            1659,
            F_RMTRIA,
            "tidx < tria.size()"
        );
        if self.tria[tidx].len() < 3 {
            return Ok(false);
        }
        let ti = tidx as i32;
        for e in 0..3 {
            let eid = self.t_to_e[tidx].v[e] as usize;
            cx.line(&format!(
                " e_to_t[ {eid} ] before: {}",
                self.e_to_t[eid].text()
            ));
            check!(
                cx,
                !self.e_to_t[eid].is_empty(),
                1668,
                F_RMTRIA,
                "e_to_t[eid].size() > 0"
            );
            let mut found = 0;
            let mut t = 0;
            while t < self.e_to_t[eid].len() {
                if self.e_to_t[eid].get(t) == ti {
                    let b = self.e_to_t[eid].back();
                    self.e_to_t[eid].set(t, b);
                    self.e_to_t[eid].pop();
                    found += 1;
                    continue;
                }
                t += 1;
            }
            check!(cx, found == 1, 1678, F_RMTRIA, "found == 1");
            cx.line(&format!(
                " e_to_t[ {eid} ] after: {}",
                self.e_to_t[eid].text()
            ));
            if self.e_to_t[eid].is_empty() {
                self.remove_hanging_edge(cx, eid)?;
                self.bedgecount -= 1;
            }
            if self.e_to_t[eid].len() == 1 {
                self.bedgecount += 1;
            }
        }
        for v in 0..3 {
            let vidx = self.tria[tidx].v[v] as usize;
            check!(
                cx,
                self.v_to_t.len() > 1,
                1697,
                F_RMTRIA,
                "v_to_t.size() >1"
            );
            let mut found = 0;
            let mut t = 0;
            while t < self.v_to_t[vidx].len() {
                if self.v_to_t[vidx][t] == ti {
                    let b = *self.v_to_t[vidx].last().expect("an entry");
                    self.v_to_t[vidx][t] = b;
                    self.v_to_t[vidx].pop();
                    let bl = *self.v_to_lv[vidx].last().expect("an entry");
                    self.v_to_lv[vidx][t] = bl;
                    self.v_to_lv[vidx].pop();
                    found += 1;
                    continue;
                }
                t += 1;
            }
            check!(cx, found == 1, 1709, F_RMTRIA, "found == 1");
        }
        self.tria[tidx].clear();
        self.t_to_e[tidx].clear();
        Ok(true)
    }

    /// `rmTriaInVtoT(vidx, tidx)`: each entry `tidx` replaced by the list's last (the moved
    /// entry not looked at again). Returns whether one was found.
    fn rm_tria_in_v_to_t(&mut self, vidx: usize, tidx: i32) -> bool {
        let mut found = false;
        let mut i = 0;
        while i < self.v_to_t[vidx].len() {
            if self.v_to_t[vidx][i] == tidx {
                found = true;
                let b = *self.v_to_t[vidx].last().expect("an entry");
                self.v_to_t[vidx][i] = b;
                self.v_to_t[vidx].pop();
                let bl = *self.v_to_lv[vidx].last().expect("an entry");
                self.v_to_lv[vidx][i] = bl;
                self.v_to_lv[vidx].pop();
            }
            i += 1;
        }
        found
    }

    /// `replaceVertexInEdges(vold, vnew, simulate, vtip0, vtip1)`: `vold` replaced by `vnew` in
    /// its edges (but the edge between them and, when simulating, those to the tips), `v_to_e`
    /// with them; an edge `vnew` already has merged into it. Returns the number of such merges.
    fn replace_vertex_in_edges(
        &mut self,
        cx: &mut Cx,
        vold: i32,
        vnew: i32,
        simulate: bool,
        vtip0: i32,
        vtip1: i32,
    ) -> Res<i32> {
        let row = self.v_to_e.entries[vold as usize].clone();
        let mut ret = 0;
        for (pos, value) in row {
            let edge = double_to_int_x86(value) - 1;
            check!(cx, edge >= 0, 1795, F_REPLACE, "edge >= 0");
            check!(
                cx,
                edge < self.e_to_v.len() as i32,
                1796,
                F_REPLACE,
                "edge < (int) e_to_v.size()"
            );
            let eu = edge as usize;
            if self.e_to_v[eu].len() != 2 {
                cx.line(&format!(
                    "replaceVertexInEdges ERROR: more than two vertices? e_to_v[{edge}] : {}",
                    self.e_to_v[eu].text()
                ));
                check!(
                    cx,
                    self.e_to_v[eu].len() == 2,
                    1800,
                    F_REPLACE,
                    "e_to_v[edge].size() == 2"
                );
            }
            let ev = self.e_to_v[eu].v;
            check!(
                cx,
                ev[0] == vold || ev[1] == vold,
                1809,
                F_REPLACE,
                "e_to_v[edge][0] == vold || e_to_v[edge][1] == vold"
            );
            let vother;
            if ev[0] == vold {
                if ev[1] == vnew {
                    continue;
                }
                if vtip0 >= 0 && ev[1] == vtip0 {
                    continue;
                }
                if vtip1 >= 0 && ev[1] == vtip1 {
                    continue;
                }
                if !simulate {
                    self.e_to_v[eu].v[0] = vnew;
                }
                vother = ev[1];
            } else {
                if ev[0] == vnew {
                    continue;
                }
                if vtip0 >= 0 && ev[0] == vtip0 {
                    continue;
                }
                if vtip1 >= 0 && ev[0] == vtip1 {
                    continue;
                }
                if !simulate {
                    self.e_to_v[eu].v[1] = vnew;
                }
                vother = ev[0];
            }
            check!(cx, vother != vold, 1827, F_REPLACE, "vother != vold");
            check!(cx, vother != vnew, 1828, F_REPLACE, "vother != vnew");
            check!(cx, vother == pos, 1829, F_REPLACE, "vother == iter->pos");
            if !simulate {
                self.v_to_e.erase(cx, vold, vother)?;
                self.v_to_e.erase(cx, vother, vold)?;
            }
            if !self.v_to_e.is_set(cx, vother, vnew)? {
                if !simulate {
                    self.v_to_e.set_val(vother, vnew, f64::from(edge + 1));
                    self.v_to_e.set_val(vnew, vother, f64::from(edge + 1));
                }
            } else {
                if !simulate {
                    let target = double_to_int_x86(self.v_to_e.get_val(cx, vother, vnew)?) - 1;
                    self.merge_edges(cx, target as u32, edge as u32)?;
                }
                ret += 1;
            }
        }
        Ok(ret)
    }

    /// `rmEdgeInVtoE(eidx)`.
    fn rm_edge_in_v_to_e(&mut self, cx: &mut Cx, eidx: i32) -> Res<bool> {
        let ei = eidx as usize;
        check!(
            cx,
            self.e_to_v[ei].len() == 2,
            1870,
            F_RMEDGE,
            "e_to_v[eidx].size() == 2"
        );
        let [v0, v1] = self.e_to_v[ei].v;
        let val1 = double_to_int_x86(self.v_to_e.erase_get_val(cx, v0, v1)?) - 1;
        let val2 = double_to_int_x86(self.v_to_e.erase_get_val(cx, v1, v0)?) - 1;
        check!(cx, val1 == val2, 1877, F_RMEDGE, "val1 == val2");
        if val1 == -1 {
            return Ok(false);
        }
        check!(cx, val1 == eidx, 1882, F_RMEDGE, "val1 == eidx");
        Ok(true)
    }

    /// `contractEdgeInTria(eidx, tidx)`: the two other edges of the triangle merged (the one at
    /// the edge's second end into the one at its first).
    fn contract_edge_in_tria(&mut self, cx: &mut Cx, eidx: i32, tidx: i32) -> Res<()> {
        let tu = tidx as usize;
        check!(
            cx,
            self.tria[tu].len() == 3,
            1890,
            F_CINTRIA,
            "tria[tidx].size() == 3"
        );
        let mut lv = 0usize;
        while lv < 3 {
            if self.t_to_e[tu].v[lv] == eidx {
                break;
            }
            lv += 1;
        }
        check!(cx, lv < 3, 1896, F_CINTRIA, "lv < 3");
        let e0 = self.t_to_e[tu].v[(lv + 2) % 3];
        let e1 = self.t_to_e[tu].v[(lv + 1) % 3];
        check!(cx, e0 != e1, 1902, F_CINTRIA, "e0 != e1");
        let (e0u, e1u) = (e0 as usize, e1 as usize);
        if self.e_to_t[e0u].len() != 2 {
            cx.line(&format!(
                "e_to_t[{e0}] size !=2 : {}",
                self.e_to_t[e0u].text()
            ));
            check!(
                cx,
                self.e_to_t[e0u].len() == 2,
                1908,
                F_CINTRIA,
                "e_to_t[e0].size() == 2"
            );
        }
        let mut t0 = self.e_to_t[e0u].get(0);
        let mut lei = 1usize;
        if t0 == tidx {
            t0 = self.e_to_t[e0u].get(1);
            lei = 0;
        } else {
            check!(
                cx,
                self.e_to_t[e0u].get(lei) == tidx,
                1913,
                F_CINTRIA,
                "e_to_t[e0][lei] == tidx"
            );
        }
        check!(
            cx,
            self.e_to_t[e1u].len() == 2,
            1914,
            F_CINTRIA,
            "e_to_t[e1].size() == 2"
        );
        let mut t1 = self.e_to_t[e1u].get(0);
        if t1 == tidx {
            t1 = self.e_to_t[e1u].get(1);
        } else {
            check!(
                cx,
                self.e_to_t[e1u].get(1) == tidx,
                1917,
                F_CINTRIA,
                "e_to_t[e1][1] == tidx"
            );
        }
        check!(cx, t0 != t1, 1918, F_CINTRIA, "t0 != t1");
        self.e_to_t[e0u].set(lei, t1);
        let t1u = t1 as usize;
        let mut i = 0usize;
        while i < 3 {
            if self.t_to_e[t1u].v[i] == e1 {
                self.t_to_e[t1u].v[i] = e0;
                break;
            }
            i += 1;
        }
        check!(cx, i < 3, 1926, F_CINTRIA, "i<3");
        self.rm_edge_in_v_to_e(cx, e1)?;
        self.e_to_t[e1u].clear();
        self.e_to_v[e1u].n = 0;
        Ok(())
    }

    /// `removeCollapsedTrias(vidx, mididx)`: two triangles at `vidx` that are the same triangle
    /// turned over (after a contraction at `mididx`) removed, their edges merged; returns the
    /// next vertex to look at, -1 when none.
    fn remove_collapsed_trias(&mut self, cx: &mut Cx, vidx: i32, mididx: i32) -> Res<i32> {
        let vu = vidx as usize;
        if self.v_to_t[vu].len() > 2 {
            return Ok(-1);
        }
        if self.v_to_t[vu].len() == 1 {
            let t = self.v_to_t[vu][0] as usize;
            cx.line(&format!(" tria: {}", self.tria[t].text()));
        }
        check!(
            cx,
            self.v_to_t[vu].len() == 2,
            1946,
            F_COLLAPSED,
            "v_to_t[vidx].size() == 2"
        );
        let t0 = self.v_to_t[vu][0] as usize;
        let lv0 = self.v_to_lv[vu][0] as usize;
        let t1 = self.v_to_t[vu][1] as usize;
        let lv1 = self.v_to_lv[vu][1] as usize;
        let (a, b) = (self.tria[t0].v, self.tria[t1].v);
        check!(
            cx,
            a[lv0] == b[lv1],
            1953,
            F_COLLAPSED,
            "tria[t0][lv0] == tria[t1][lv1]"
        );
        if b[(lv1 + 2) % 3] != a[(lv0 + 1) % 3] {
            return Ok(-1);
        }
        if b[(lv1 + 1) % 3] != a[(lv0 + 2) % 3] {
            return Ok(-1);
        }
        cx.line(&format!(
            " Remesher::removeCollapsedTrias( {vidx} , {mididx} )"
        ));
        cx.line(&format!(
            " v_to_t[vidx] : {}",
            ivec(self.v_to_t[vu].iter().copied())
        ));
        cx.line(" Trias are identical : ... removing ... ");
        let (te0, te1) = (self.t_to_e[t0].v, self.t_to_e[t1].v);
        for (e, line, test) in [
            (te0[lv0], 1965u32, "e_to_t[t_to_e[t0][lv0]].size() == 2"),
            (
                te0[(lv0 + 2) % 3],
                1966,
                "e_to_t[t_to_e[t0][(lv0+2)%3]].size() == 2",
            ),
            (te1[lv1], 1967, "e_to_t[t_to_e[t1][lv1]].size() == 2"),
            (
                te1[(lv1 + 2) % 3],
                1968,
                "e_to_t[t_to_e[t1][(lv1+2)%3]].size() == 2",
            ),
        ] {
            check!(
                cx,
                self.e_to_t[e as usize].len() == 2,
                line,
                F_COLLAPSED,
                test
            );
        }
        check!(
            cx,
            te0[lv0] == te1[(lv1 + 2) % 3],
            1970,
            F_COLLAPSED,
            "t_to_e[t0][lv0] == t_to_e[t1][(lv1+2)%3]"
        );
        check!(
            cx,
            te1[lv1] == te0[(lv0 + 2) % 3],
            1971,
            F_COLLAPSED,
            "t_to_e[t1][lv1] == t_to_e[t0][(lv0+2)%3]"
        );
        let e0 = te0[(lv0 + 1) % 3];
        let e1 = te1[(lv1 + 1) % 3];
        let (x, y) = (self.e_to_v[e0 as usize].v, self.e_to_v[e1 as usize].v);
        check!(
            cx,
            x[0] == y[0] || x[0] == y[1],
            1979,
            F_COLLAPSED,
            "e_to_v[e0][0] == e_to_v[e1][0] || e_to_v[e0][0] == e_to_v[e1][1]"
        );
        check!(
            cx,
            x[1] == y[0] || x[1] == y[1],
            1980,
            F_COLLAPSED,
            "e_to_v[e0][1] == e_to_v[e1][0] || e_to_v[e0][1] == e_to_v[e1][1]"
        );
        check!(
            cx,
            x[0] == mididx || x[1] == mididx,
            1981,
            F_COLLAPSED,
            "e_to_v[e0][0] == mididx || e_to_v[e0][1] == mididx"
        );
        let mut nextidx = x[0];
        if nextidx == mididx {
            nextidx = x[1];
        }
        self.merge_edges(cx, e0 as u32, e1 as u32)?;
        self.remove_tria(cx, t1)?;
        self.remove_tria(cx, t0)?;
        cx.line(&format!(" NEXTIDX : {nextidx}"));
        Ok(nextidx)
    }

    /// `mergeEdges(etarg, edel)`: the triangles of `edel` (two edges between the same vertices)
    /// moved to `etarg`, `edel` cleared.
    fn merge_edges(&mut self, cx: &mut Cx, etarg: u32, edel: u32) -> Res<bool> {
        if etarg == edel {
            return Ok(true);
        }
        let (tu, du) = (etarg as usize, edel as usize);
        let (a, b) = (self.e_to_v[tu].v, self.e_to_v[du].v);
        let same = (a[0] == b[0] && a[1] == b[1]) || (a[0] == b[1] && a[1] == b[0]);
        if !same {
            cx.line(&format!("Remesher::mergeEdges( {etarg} , {edel} )"));
            cx.line(&format!(" e_to_v[{etarg}] : {}", self.e_to_v[tu].text()));
            cx.line(&format!(" e_to_v[{edel}] : {}", self.e_to_v[du].text()));
            check!(
                cx,
                same,
                2034,
                F_MERGE,
                "(e_to_v[etarg][0] == e_to_v[edel][0] && e_to_v[etarg][1] == e_to_v[edel][1]) || (e_to_v[etarg][0] == e_to_v[edel][1] && e_to_v[etarg][1] == e_to_v[edel][0])"
            );
        }
        if self.e_to_t[du].len() == 1 {
            self.bedgecount -= 1;
        }
        if self.e_to_t[tu].len() == 1 {
            self.bedgecount -= 1;
        }
        for t in 0..self.e_to_t[du].len() {
            let tidx = self.e_to_t[du].get(t) as usize;
            let mut found = false;
            for i in 0..3 {
                if self.t_to_e[tidx].v[i] == edel as i32 {
                    found = true;
                    self.t_to_e[tidx].v[i] = etarg as i32;
                }
            }
            check!(cx, found, 2053, F_MERGE, "found");
        }
        for td in 0..self.e_to_t[du].len() {
            let x = self.e_to_t[du].get(td);
            if !self.e_to_t[tu].iter().any(|y| y == x) {
                self.e_to_t[tu].push(x);
            }
        }
        let a = self.e_to_v[tu].v;
        let val = f64::from(etarg.wrapping_add(1));
        self.v_to_e.set_val(a[0], a[1], val);
        self.v_to_e.set_val(a[1], a[0], val);
        self.e_to_t[du].clear();
        self.e_to_v[du].n = 0;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eps_is_glibc_cos_of_a_third_of_pi() {
        // glibc 2.35's cos(M_PI/3.0), measured: the double just above 0.5
        assert_eq!(
            larmorx_core::math::cos(std::f64::consts::PI / 3.0).to_bits(),
            0x3FE0_0000_0000_0001
        );
    }

    #[test]
    fn queues_pop_in_libstdcxx_order() {
        // distinct keys: the order is the comparison's, largest (or smallest) first
        let mut q = PQueue::new(false);
        let mut m = PQueue::new(true);
        let xs = [3.0, 1.0, 4.0, 1.0, 5.0, 9.0, 2.0, 6.0];
        for (i, &x) in xs.iter().enumerate() {
            q.push((x, i as i32));
            m.push((x, i as i32));
        }
        let mut got = Vec::new();
        let mut low = Vec::new();
        while !q.is_empty() {
            got.push(q.top());
            q.pop();
            low.push(m.top());
            m.pop();
        }
        assert_eq!(got[0], (9.0, 5));
        assert_eq!(got[got.len() - 1], (1.0, 1));
        assert_eq!(low[0], (1.0, 1));
        assert_eq!(low[1], (1.0, 3));
        assert_eq!(low[low.len() - 1], (9.0, 5));
    }

    #[test]
    fn vectors_print_as_remesher_h() {
        assert_eq!(ivec([1, 2]), "[1, 2, ]");
        assert_eq!(ivec([]), "");
        assert_eq!(vstr(&[0.5, -1.0, 1e-7]), "[0.5, -1, 1e-07]");
    }
}
