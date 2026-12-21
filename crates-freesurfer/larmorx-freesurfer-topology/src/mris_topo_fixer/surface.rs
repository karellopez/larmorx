// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The topology fixer's surface (relay 74 of track D, `mris_topo_fixer` part 1):
//! `mris_topo_fixer/surface.{h,cpp}` lines 23-115 and 188-598 (the constructors, the allocation
//! and its growth, the copy, the connectivity, the faces' neighbours and centroids, the centring
//! and scaling, the three Euler numbers, the defects' report, the marks and the three
//! smoothings) and `mris_topology.cpp`'s `MRIStoSurface`. The patches, the loops' cuts and the
//! knitting (lines 600-1426) are part 2, but `LoopValid`, `_FaceDistance`, `GetLoopLength` and `IsSurfaceValid` (relay 74).
//!
//! Arithmetic in `double`, in the source's order (GCC 8.4.0 at `-O3` contracts nothing on
//! x86-64: no fused multiply-add); a NaN takes SSE's rules ([`add64`], ...), which differ from
//! plain arithmetic only in which NaN comes out.

use std::io::Write;

use larmorx_freesurfer_core::sse::{add64, div64, mul64, sqrt64, sub64};

use super::classes::{Face, Vertex};

/// `UNKNOWN_TYPE_OF_SURFACE`, `CLOSED_SURFACE`, `OPEN_SURFACE` (`surface.h`).
pub const UNKNOWN_TYPE_OF_SURFACE: i32 = 0;
pub const CLOSED_SURFACE: i32 = 1;
pub const OPEN_SURFACE: i32 = 2;

fn len(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

fn idx(n: i32) -> usize {
    usize::try_from(n).expect("an index outside the surface")
}

/// `Surface` (`surface.h`): the fixer's own triangle surface.
#[derive(Clone, Debug, Default)]
pub struct Surface {
    pub nvertices: i32,
    pub nedges: i32,
    pub nfaces: i32,
    pub euler: i32,
    pub maxvertices: i32,
    /// `maxvertices` long.
    pub vertices: Vec<Vertex>,
    pub maxfaces: i32,
    /// `maxfaces` long.
    pub faces: Vec<Face>,
    pub type_of_surface: i32,
    pub vtrans_to: Option<Vec<i32>>,
    pub ftrans_to: Option<Vec<i32>>,
    pub vtrans_from: Option<Vec<i32>>,
    pub ftrans_from: Option<Vec<i32>>,
}

impl Surface {
    /// `Surface(nv, nf)`: room for `nv` vertices and `nf` faces, none in use.
    pub fn new(nv: i32, nf: i32) -> Surface {
        let mut s = Surface::default();
        s.allocate(nv, nf);
        s
    }

    /// `_Allocate(nv, nf)`.
    fn allocate(&mut self, nv: i32, nf: i32) {
        self.nvertices = 0;
        self.maxvertices = nv;
        self.vertices = vec![Vertex::default(); len(nv)];
        self.nfaces = 0;
        self.maxfaces = nf;
        self.faces = vec![Face::default(); len(nf)];
    }

    /// `Clone()`: a surface of the same capacities with every vertex and face (in use or not)
    /// assigned, the counts and the Euler number copied (the vertex and face maps are not).
    pub fn clone_surface(&self) -> Surface {
        let mut s = Surface::new(self.maxvertices, self.maxfaces);
        s.nvertices = self.nvertices;
        s.nfaces = self.nfaces;
        s.euler = self.euler;
        for (d, v) in s.vertices.iter_mut().zip(&self.vertices) {
            d.assign(v);
        }
        s.faces.copy_from_slice(&self.faces);
        s
    }

    /// `_OverAlloc(nextrav, nextraf)` (`Expand`): the capacities grown to the counts in use plus
    /// the extra ones when they are smaller (every old vertex and face kept).
    pub fn expand(&mut self, nextrav: i32, nextraf: i32) {
        if self.nvertices + nextrav > self.maxvertices {
            let new_max = self.nvertices + nextrav;
            let mut nv = vec![Vertex::default(); len(new_max)];
            for (d, v) in nv.iter_mut().zip(&mut self.vertices) {
                d.assign(v);
                v.clear();
            }
            self.maxvertices = new_max;
            self.vertices = nv;
        }
        if self.nfaces + nextraf > self.maxfaces {
            let new_max = self.nfaces + nextraf;
            let mut nf = vec![Face::default(); len(new_max)];
            let k = self.faces.len().min(nf.len());
            nf[..k].copy_from_slice(&self.faces[..k]);
            self.maxfaces = new_max;
            self.faces = nf;
        }
    }

    /// `InitSurface()`: the connectivity, the faces' neighbours (every one found: a closed
    /// surface, else an open one) and centroids.
    pub fn init_surface(&mut self) {
        self.init_surface_connectivity();
        self.type_of_surface = if self.init_face_connectivity() {
            CLOSED_SURFACE
        } else {
            OPEN_SURFACE
        };
        self.init_face_coordinates();
    }

    /// `_InitSurfaceConnectivity()`: each vertex's faces (in face order, with its position in
    /// each) and its neighbours (in the order its faces' corners first meet them); the marks 0.
    fn init_surface_connectivity(&mut self) {
        let (nv, nf) = (len(self.nvertices), len(self.nfaces));
        for v in &mut self.vertices[..nv] {
            v.fnum = 0;
            v.marked = 0;
        }
        for n in 0..nf {
            for i in 0..3 {
                self.vertices[idx(self.faces[n].v[i])].fnum += 1;
            }
        }
        for v in &mut self.vertices[..nv] {
            let fnum = v.fnum;
            v.allocate_faces(fnum);
        }
        for n in 0..nf {
            for i in 0..3 {
                let v = &mut self.vertices[idx(self.faces[n].v[i])];
                let k = len(v.fnum);
                v.f[k] = n as i32;
                v.n[k] = i as i32;
                v.fnum += 1;
            }
        }
        for n in 0..nv {
            self.vertices[n].vnum = 0;
            let mut count = 0;
            for p in 0..len(self.vertices[n].fnum) {
                let face = self.faces[idx(self.vertices[n].f[p])];
                for &vn in &face.v {
                    if idx(vn) == n || self.vertices[idx(vn)].marked != 0 {
                        continue;
                    }
                    self.vertices[idx(vn)].marked = 1;
                    count += 1;
                }
            }
            self.vertices[n].vnum = count;
            self.vertices[n].allocate_vertices(count);
            for p in 0..len(self.vertices[n].fnum) {
                let face = self.faces[idx(self.vertices[n].f[p])];
                for &vn in &face.v {
                    if idx(vn) == n || self.vertices[idx(vn)].marked == 0 {
                        continue;
                    }
                    self.vertices[idx(vn)].marked = 0;
                    let v = &mut self.vertices[n];
                    let k = len(v.vnum);
                    v.v[k] = vn;
                    v.vnum += 1;
                }
            }
        }
    }

    /// `_InitFaceConnectivity()`: each face's neighbour across each of its edges
    /// ([`Surface::find_face`]); whether every one was found.
    fn init_face_connectivity(&mut self) -> bool {
        let mut is_closed = true;
        for i in 0..len(self.nfaces) {
            for j in 0..3 {
                let n1 = self.faces[i].v[j];
                let n2 = self.faces[i].v[(j + 1) % 3];
                let fno = self.find_face(n1, n2, i as i32);
                self.faces[i].f[j] = fno;
                if fno == -1 {
                    is_closed = false;
                }
            }
        }
        is_closed
    }

    /// `_FindFace(n1, n2, fn)`: the first face of `n1` (in its order) other than `fn` that `n2`
    /// also has, or -1.
    pub fn find_face(&self, n1: i32, n2: i32, fno: i32) -> i32 {
        let (v1, v2) = (&self.vertices[idx(n1)], &self.vertices[idx(n2)]);
        for &f1 in &v1.f[..len(v1.fnum)] {
            if f1 == fno {
                continue;
            }
            if v2.f[..len(v2.fnum)].contains(&f1) {
                return f1;
            }
        }
        -1
    }

    /// `_InitFaceCoordinates()`: each face's centroid, the corners summed in order from 0, each
    /// sum divided by 3.
    fn init_face_coordinates(&mut self) {
        for k in 0..len(self.nfaces) {
            let (mut x, mut y, mut z) = (0.0f64, 0.0f64, 0.0f64);
            for i in 0..3 {
                let v = &self.vertices[idx(self.faces[k].v[i])];
                x = add64(x, v.x);
                y = add64(y, v.y);
                z = add64(z, v.z);
            }
            let f = &mut self.faces[k];
            (f.x, f.y, f.z) = (div64(x, 3.0), div64(y, 3.0), div64(z, 3.0));
        }
    }

    /// `Center()`: the mean position (sums in vertex order) subtracted from every vertex.
    pub fn center(&mut self) {
        let nv = len(self.nvertices);
        let (mut x, mut y, mut z) = (0.0f64, 0.0f64, 0.0f64);
        for v in &self.vertices[..nv] {
            x = add64(x, v.x);
            y = add64(y, v.y);
            z = add64(z, v.z);
        }
        let d = f64::from(self.nvertices);
        (x, y, z) = (div64(x, d), div64(y, d), div64(z, d));
        for v in &mut self.vertices[..nv] {
            v.x = sub64(v.x, x);
            v.y = sub64(v.y, y);
            v.z = sub64(v.z, z);
        }
    }

    /// `scale(scaling_factor)`: every position times `scaling_factor` over the mean distance
    /// from the origin.
    pub fn scale(&mut self, scaling_factor: f64) {
        let nv = len(self.nvertices);
        let mut r = 0.0f64;
        for v in &self.vertices[..nv] {
            r = add64(r, norm(v.x, v.y, v.z));
        }
        r = div64(r, f64::from(self.nvertices));
        r = div64(scaling_factor, r);
        for v in &mut self.vertices[..nv] {
            v.x = mul64(v.x, r);
            v.y = mul64(v.y, r);
            v.z = mul64(v.z, r);
        }
    }

    /// `GetEuler(mark)`: [`Surface::euler_counts`]'s Euler number.
    pub fn get_euler(&mut self, mark: i32) -> i32 {
        self.euler_counts(mark).0
    }

    /// `GetEuler(nv, ne, nf, mark)`: with `mark` below 0 the whole surface's `nv + nf - ne` (the
    /// edges half the neighbour counts' sum), kept in `nedges` and `euler`; otherwise over the
    /// vertices marked `mark`, the faces whose three corners are, and the edges of those faces
    /// (each vertex's edge states reset, then set for its faces' edges). Returns (Euler, nv, ne,
    /// nf).
    pub fn euler_counts(&mut self, mark: i32) -> (i32, i32, i32, i32) {
        let nvx = len(self.nvertices);
        if mark < 0 {
            let mut nedges = 0i32;
            for v in &self.vertices[..nvx] {
                nedges += v.vnum;
            }
            self.nedges = nedges / 2;
            self.euler = self.nvertices + self.nfaces - self.nedges;
            return (self.euler, self.nvertices, self.nedges, self.nfaces);
        }
        let mut nv = 0;
        for v in &mut self.vertices[..nvx] {
            if v.marked != mark {
                continue;
            }
            nv += 1;
            let k = len(v.vnum);
            v.e[..k].fill(0);
        }
        let mut nf = 0;
        for n in 0..len(self.nfaces) {
            let face = self.faces[n];
            if face.v.iter().any(|&c| self.vertices[idx(c)].marked != mark) {
                continue;
            }
            nf += 1;
            for i in 0..3 {
                let v1 = if i == 0 { face.v[2] } else { face.v[i - 1] };
                let v2 = if i == 2 { face.v[0] } else { face.v[i + 1] };
                let v = &mut self.vertices[idx(face.v[i])];
                for p in 0..len(v.vnum) {
                    if v.v[p] == v1 || v.v[p] == v2 {
                        v.e[p] = 1;
                    }
                }
            }
        }
        let mut ne = 0;
        for v in &self.vertices[..nvx] {
            if v.marked != mark {
                continue;
            }
            ne += v.e[..len(v.vnum)].iter().filter(|&&e| e != 0).count() as i32;
        }
        let ne = ne / 2;
        (nv - ne + nf, nv, ne, nf)
    }

    /// `GetEuler(list_of_faces, nfs)`: over the listed faces (each counted once), their corners
    /// (marked 1, the rest 0) and their edges (each counted once, both directions' states set):
    /// `nv - ne + nf`. The faces' marks become 1 for the listed ones, 0 for the others.
    pub fn euler_of_faces(&mut self, list_of_faces: &[i32]) -> i32 {
        for v in &mut self.vertices[..len(self.nvertices)] {
            v.marked = 0;
        }
        let mut nv = 0;
        for &fno in list_of_faces {
            for i in 0..3 {
                let c = self.faces[idx(fno)].v[i];
                let v = &mut self.vertices[idx(c)];
                if v.marked == 0 {
                    nv += 1;
                    v.marked = 1;
                    let k = len(v.vnum);
                    v.e[..k].fill(0);
                }
            }
        }
        for f in &mut self.faces[..len(self.nfaces)] {
            f.marked = 0;
        }
        let (mut nf, mut ne) = (0, 0);
        for &fno in list_of_faces {
            if self.faces[idx(fno)].marked != 0 {
                continue;
            }
            nf += 1;
            self.faces[idx(fno)].marked = 1;
            let fv = self.faces[idx(fno)].v;
            for i in 0..3 {
                let vn0 = fv[i];
                let vn1 = fv[(i + 1) % 3];
                let v0 = &self.vertices[idx(vn0)];
                let Some(p) = (0..len(v0.vnum)).find(|&p| v0.v[p] == vn1 && v0.e[p] == 0) else {
                    continue;
                };
                ne += 1;
                self.vertices[idx(vn0)].e[p] = 1;
                let v1 = &mut self.vertices[idx(vn1)];
                if let Some(m) = (0..len(v1.vnum)).find(|&m| v1.v[m] == vn0) {
                    v1.e[m] = 1;
                }
            }
        }
        nv - ne + nf
    }

    /// `PrintDefectInfo(ndefect)` on standard output (`cout`): for a negative `ndefect`,
    /// `<n> defects in the surface` (the largest mark minus 1) and each defect `1 ... n` in turn;
    /// otherwise `   Defect #<d>:  (<nv>,<ne>,<nf>) -> X = <euler>`.
    pub fn print_defect_info(&mut self, out: &mut dyn Write, ndefect: i32) {
        if ndefect < 0 {
            let nlabels = self.vertices[..len(self.nvertices)]
                .iter()
                .map(|v| v.marked)
                .fold(0, i32::max);
            let _ = writeln!(out, "{} defects in the surface", nlabels - 1);
            for l in 1..nlabels {
                self.print_defect_info(out, l);
            }
        } else {
            let (eul, nv, ne, nf) = self.euler_counts(ndefect);
            let _ = writeln!(out, "   Defect #{ndefect}:  ({nv},{ne},{nf}) -> X = {eul}");
        }
    }

    /// `SetMarks(mark)`: every vertex in use marked.
    pub fn set_marks(&mut self, mark: i32) {
        for v in &mut self.vertices[..len(self.nvertices)] {
            v.marked = mark;
        }
    }

    /// `SetMarks(v, nv, mark)`: the listed vertices marked.
    pub fn set_marks_of(&mut self, list: &[i32], mark: i32) {
        for &k in list {
            self.vertices[idx(k)].marked = mark;
        }
    }

    /// `ExpandMarks(niters, mark)`: `niters` times, every neighbour of a vertex marked `mark`
    /// marked too (through the curvatures, set to 0 first and to `mark` for those neighbours).
    pub fn expand_marks(&mut self, mut niters: i32, mark: i32) {
        let nv = len(self.nvertices);
        while niters != 0 {
            niters -= 1;
            for v in &mut self.vertices[..nv] {
                v.curv = 0.0;
            }
            for n in 0..nv {
                if self.vertices[n].marked != mark {
                    continue;
                }
                for p in 0..len(self.vertices[n].vnum) {
                    let k = idx(self.vertices[n].v[p]);
                    self.vertices[k].curv = f64::from(mark);
                }
            }
            for v in &mut self.vertices[..nv] {
                if v.curv == f64::from(mark) {
                    v.marked = mark;
                }
            }
        }
    }

    /// One smoothing pass's new position of vertex `n`: `0.7 x + 0.3 mean` (`(1 - alpha) * x +
    /// alpha * sum / vnum`, `alpha` 0.3).
    fn smoothed(&self, n: usize) -> (f64, f64, f64) {
        let alpha = 0.3f64;
        let v = &self.vertices[n];
        let (mut x, mut y, mut z) = (0.0f64, 0.0f64, 0.0f64);
        for &p in &v.v[..len(v.vnum)] {
            let q = &self.vertices[idx(p)];
            x = add64(x, q.x);
            y = add64(y, q.y);
            z = add64(z, q.z);
        }
        let k = f64::from(v.vnum);
        let w = sub64(1.0, alpha);
        let f = |c: f64, s: f64| add64(mul64(w, c), div64(mul64(alpha, s), k));
        (f(v.x, x), f(v.y, y), f(v.z, z))
    }

    /// `Smooth(niters, tab, nv)`: `niters` passes over the listed vertices, each new position
    /// from the pass's old ones.
    pub fn smooth_list(&mut self, mut niters: i32, tab: &[i32]) {
        while niters != 0 {
            niters -= 1;
            for &k in tab {
                let t = self.smoothed(idx(k));
                let v = &mut self.vertices[idx(k)];
                (v.tx, v.ty, v.tz) = t;
            }
            for &k in tab {
                let v = &mut self.vertices[idx(k)];
                (v.x, v.y, v.z) = (v.tx, v.ty, v.tz);
            }
        }
    }

    /// `SmoothMarked(niters, mark)`: as [`Surface::smooth_list`] over the vertices marked `mark`.
    pub fn smooth_marked(&mut self, niters: i32, mark: i32) {
        let tab: Vec<i32> = (0..self.nvertices)
            .filter(|&n| self.vertices[idx(n)].marked == mark)
            .collect();
        self.smooth_list(niters, &tab);
    }

    /// `Smooth(niters)`: as [`Surface::smooth_list`] over every vertex in use.
    pub fn smooth(&mut self, niters: i32) {
        let tab: Vec<i32> = (0..self.nvertices).collect();
        self.smooth_list(niters, &tab);
    }
}

impl Surface {
    /// `LoopValid(loop)`: every face of the loop (marked 1, every other face of the capacity 0)
    /// has exactly two neighbours in it.
    pub fn loop_valid(&mut self, l: &super::classes::Loop) -> bool {
        for f in &mut self.faces {
            f.marked = 0;
        }
        let np = len(l.npoints);
        for &p in &l.points[..np] {
            self.faces[idx(p)].marked = 1;
        }
        for &p in &l.points[..np] {
            let nf = self.faces[idx(p)]
                .f
                .iter()
                .filter(|&&f| f != -1 && self.faces[idx(f)].marked == 1)
                .count();
            if nf != 2 {
                return false;
            }
        }
        true
    }

    /// `_FaceDistance(fdst, fsrc)`: the centroids' distance.
    pub fn face_distance(&self, fdst: i32, fsrc: i32) -> f64 {
        let (a, b) = (&self.faces[idx(fdst)], &self.faces[idx(fsrc)]);
        norm(sub64(a.x, b.x), sub64(a.y, b.y), sub64(a.z, b.z))
    }

    /// `GetLoopLength(loop)`: the consecutive faces' distances summed, the last to the first.
    pub fn loop_length(&self, l: &super::classes::Loop) -> f64 {
        let n = len(l.npoints);
        let mut length = 0.0f64;
        for k in 0..n {
            let f1 = if k == n - 1 {
                l.points[0]
            } else {
                l.points[k + 1]
            };
            length = add64(length, self.face_distance(l.points[k], f1));
        }
        length
    }

    /// `IsSurfaceValid(verbose)`: every vertex's edge to each neighbour has a face (else the
    /// vertex marked 2), a second face (else a border: the face marked 1, the vertex 1, and its
    /// neighbours one more than its faces), the other vertices as many neighbours as faces, and
    /// the border faces exactly those with a missing neighbour. With `verbose`, on `out` an empty
    /// line, then `\n we have [<a> , <b/2> , <c> , <d> , <e> , <f> ]   \n` and `pbm` when a count
    /// of neighbours is off. The marks of the vertices and faces are left as set.
    pub fn is_surface_valid(&mut self, out: &mut dyn Write, verbose: bool) -> bool {
        let (mut nbord, mut npbm, mut nfv1, mut nfv2, mut nadd, mut nmiss) = (0, 0, 0, 0, 0, 0);
        let nv = len(self.nvertices);
        for v in &mut self.vertices[..nv] {
            v.marked = 0;
        }
        for f in &mut self.faces[..len(self.nfaces)] {
            f.marked = 0;
        }
        if verbose {
            let _ = writeln!(out);
        }
        for n in 0..nv {
            for p in 0..len(self.vertices[n].vnum) {
                let vp = self.vertices[n].v[p];
                let fno = self.find_face(n as i32, vp, -1);
                if fno == -1 {
                    npbm += 1;
                    self.vertices[n].marked = 2;
                    break;
                }
                if self.find_face(n as i32, vp, fno) == -1 {
                    self.faces[idx(fno)].marked = 1;
                    nbord += 1;
                    let v = &mut self.vertices[n];
                    v.marked = 1;
                    if v.vnum != v.fnum + 1 {
                        nfv2 += 1;
                    }
                }
            }
        }
        for v in &self.vertices[..nv] {
            if v.marked == 0 && v.fnum != v.vnum {
                nfv1 += 1;
            }
        }
        for f in &self.faces[..len(self.nfaces)] {
            let test1 = f.marked != 0;
            let test2 = f.f.contains(&-1);
            if test1 && !test2 {
                nadd += 1;
            }
            if !test1 && test2 {
                nmiss += 1;
            }
        }
        if verbose {
            let _ = write!(
                out,
                "\n we have [{npbm} , {} , {nadd} , {nmiss} , {nfv1} , {nfv2} ]   \n",
                nbord / 2
            );
            if nfv2 != 0 || nfv1 != 0 {
                let _ = write!(out, "pbm");
            }
        }
        !(npbm != 0 || nmiss != 0 || nadd != 0 || nfv1 != 0 || nfv2 != 0)
    }
}

/// `MRIStoSurface(mris)` (`mris_topo_fixer/mris_topology.cpp` 925-951): a surface with the
/// capacities of `mris` (`max_vertices`, `max_faces`), its vertices' current positions (in
/// `double`) and its faces' corners, then [`Surface::init_surface`].
pub fn surface_from_mris(mris: &larmorx_freesurfer_surf::mris::Mris) -> Surface {
    let mut s = Surface::new(mris.max_vertices, mris.max_faces);
    s.nvertices = mris.nvertices;
    s.nfaces = mris.nfaces;
    for n in 0..len(mris.nvertices) {
        let src = mris.vertex(n);
        let d = &mut s.vertices[n];
        (d.x, d.y, d.z) = (f64::from(src.x), f64::from(src.y), f64::from(src.z));
    }
    for n in 0..len(mris.nfaces) {
        s.faces[n].v = mris.face(n).v;
    }
    s.init_surface();
    s
}

/// `__norm(x, y, z)`: `sqrt(x*x + y*y + z*z)`.
pub fn norm(x: f64, y: f64, z: f64) -> f64 {
    sqrt64(add64(add64(mul64(x, x), mul64(y, y)), mul64(z, z)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An octahedron (6 vertices, 8 faces, outward order): closed, Euler number 2.
    fn octahedron() -> Surface {
        let pts = [
            [1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
        ];
        let tris = [
            [0, 2, 4],
            [2, 1, 4],
            [1, 3, 4],
            [3, 0, 4],
            [2, 0, 5],
            [1, 2, 5],
            [3, 1, 5],
            [0, 3, 5],
        ];
        let mut s = Surface::new(6, 8);
        s.nvertices = 6;
        s.nfaces = 8;
        for (v, p) in s.vertices.iter_mut().zip(pts) {
            (v.x, v.y, v.z) = (p[0], p[1], p[2]);
        }
        for (f, t) in s.faces.iter_mut().zip(tris) {
            f.v = t;
        }
        s.init_surface();
        s
    }

    #[test]
    fn octahedron_connectivity_and_euler() {
        let mut s = octahedron();
        assert_eq!(s.type_of_surface, CLOSED_SURFACE);
        assert_eq!(s.get_euler(-1), 2);
        assert_eq!((s.nedges, s.euler), (12, 2));
        // vertex 0: faces 0, 3, 4, 7 in face order; its neighbours in first-meeting order
        assert_eq!(&s.vertices[0].f[..4], &[0, 3, 4, 7]);
        assert_eq!(&s.vertices[0].v[..4], &[2, 4, 3, 5]);
        // face 0 (0, 2, 4): across 0-2 face 4, across 2-4 face 1, across 4-0 face 3
        assert_eq!(s.faces[0].f, [4, 1, 3]);
        assert_eq!(s.faces[0].x, div64(1.0, 3.0));
        // marks: all vertices 1, every face and edge counted
        s.set_marks(1);
        assert_eq!(s.euler_counts(1), (2, 6, 12, 8));
        // the faces of the upper half: a disc (6 - 9 + 4 ... 5 vertices, 8 edges, 4 faces)
        assert_eq!(s.euler_of_faces(&[0, 1, 2, 3]), 1);
        let mut out = Vec::new();
        s.set_marks(2);
        s.print_defect_info(&mut out, -1);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "1 defects in the surface\n   Defect #1:  (0,0,0) -> X = 0\n"
        );
    }

    #[test]
    fn smoothing_and_clone() {
        let mut s = octahedron();
        let c = s.clone_surface();
        s.smooth(1);
        // vertex 0's neighbours 2, 4, 3, 5 average to the origin: 0.7 x
        assert_eq!(s.vertices[0].x, mul64(sub64(1.0, 0.3), 1.0));
        assert_eq!(c.vertices[0].x, 1.0);
        s.center();
        s.scale(2.0);
        assert!((norm(s.vertices[0].x, s.vertices[0].y, s.vertices[0].z) - 2.0).abs() < 1e-12);
    }
}
