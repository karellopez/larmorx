// SPDX-License-Identifier: Apache-2.0
//! The curvatures of a surface as the polyhedron it is (`specs/freesurfer-surfio.md` §99): the Gaussian one from what the angles around a
//! vertex lack of a full turn, the mean one from the angles its faces are folded by along their edges.
//!
//! FreeSurfer puts the faces around every vertex in order first, one beside the other, and its sums (floats) follow that order. Every vertex
//! is worked out by itself, on every thread; what FreeSurfer prints on its way through them (a bar for each of three passes, the vertices
//! whose faces are no whole turn) is told afterwards, in its order.

use std::f64::consts::PI;
use std::fmt::Write;

use larmorx_core::defects::{FS_118, FS_372, FS_373};
use larmorx_core::math::Libm;
use larmorx_fs_core::process::{Process, Stop, codes};

use crate::fundamental::Curvatures;
use crate::real::{Exact, Real, three};
use crate::shape::Shape;
use crate::threads::{each, pieces};

type E = Exact;

/// The status of a division of whole numbers by 0.
const DIVIDED: i32 = 136;
const PIECE: usize = 512;

/// FreeSurfer's bar of a loop over `n` vertices, as far as vertex `last` (§34).
fn bar(p: &mut Process, message: &str, n: usize, last: usize) -> Result<(), Stop> {
    let part = (0.05 * n as f64) as usize;
    let mut t = format!("{message:>50} [");
    if part == 0 {
        p.put_err(t.as_bytes());
        if p.mode().reproduce() {
            p.note(&FS_118, "FreeSurfer's end by signal 8");
            return Err(Stop::Exit(DIVIDED));
        }
        p.note(&FS_118, "a bar without marks");
        t.clear();
    } else {
        t.extend((0..=last).filter(|v| v % part == part - 1).map(|_| '#'));
    }
    if last + 1 == n {
        t.push_str("] [ ok ]\n");
    }
    p.put_err(t.as_bytes());
    Ok(())
}

/// The vertices of face `a` that face `b` has too, and how many.
fn common(a: &[u32; 3], b: &[u32; 3]) -> ([u32; 3], usize) {
    let mut both = [u32::MAX; 3];
    let mut n = 0;
    for v in a {
        if b.contains(v) {
            both[n] = *v;
            n += 1;
        }
    }
    (both, n)
}

/// The faces around a vertex one beside the other; as far as they go when they are no fan.
fn in_order(faces: &[[u32; 3]], own: impl Fn(usize) -> usize, count: usize, out: &mut Vec<u32>) {
    out.clear();
    out.push(0);
    while out.len() < count {
        let i = out.len() - 1;
        let last = &faces[own(out[i] as usize)];
        let next = (0..count)
            .map(|j| ((i + j) % count) as u32)
            .find(|k| !out.contains(k) && common(last, &faces[own(*k as usize)]).1 == 2);
        match next {
            Some(k) => out.push(k),
            None => return,
        }
    }
}

/// Why a vertex has no curvature, and FreeSurfer's program ends.
#[derive(Clone, Copy, Debug)]
enum Fault {
    /// A face's normal is longer than 1.
    Long([f32; 2]),
    /// Two faces that follow each other have no edge in common.
    Apart,
    /// A face names a vertex twice.
    Twice,
}

/// A vertex's two curvatures, or how many of its pairs of faces were done before the fault.
type Bend = Result<[f32; 2], (usize, Fault)>;

fn long(n: [f32; 3]) -> f32 {
    let [x, y, z] = n.map(|c| E::mul(c, c));
    E::sqrt(E::add(z, E::add(x, y)))
}

impl Shape {
    /// The angle two faces are folded by along their edge (above 0: outwards), and the edge's length (§99.4, §99.6).
    fn fold(&self, maths: &Libm, f: usize, g: usize) -> Result<[f32; 2], Fault> {
        let faces = self.mesh.faces();
        let [i, j] = [f, g].map(|f| three(&self.face[f]));
        let [li, lj] = [long(i), long(j)];
        if f64::from(li) > 1.0001 || f64::from(lj) > 1.0001 {
            return Err(Fault::Long([li, lj]));
        }
        let (edge, n) = common(&faces[f], &faces[g]);
        if n != 2 {
            return Err(Fault::Apart);
        }
        let off = |f: usize| {
            let v = faces[f]
                .iter()
                .find(|v| !edge.contains(v))
                .ok_or(Fault::Twice)?;
            Ok(three(&self.at[*v as usize]))
        };
        let (p, q) = (off(f)?, off(g)?);
        let apart = |op: fn(f32, f32) -> f32| {
            long(std::array::from_fn(|k| {
                E::sub(op(p[k], i[k]), op(q[k], j[k]))
            }))
        };
        let (outside, inside) = (apart(E::add), apart(E::sub));
        let sign = if outside < inside { 1.0 } else { -1.0 };
        let [x, y, z]: [f32; 3] = std::array::from_fn(|k| E::mul(i[k], j[k]));
        let r = E::div(E::add(E::add(x, y), z), E::mul(lj, li));
        let angle = E::mul(maths.acosf(r.clamp(-1.0, 1.0)), sign);
        let [a, b] = [edge[0], edge[1]].map(|v| three(&self.at[v as usize]));
        let length = long(std::array::from_fn(|k| E::sub(b[k], a[k])));
        Ok([angle, length])
    }

    /// The Gaussian and the mean curvature at a vertex (§99.7).
    fn discrete_at(&self, maths: &Libm, v: usize, order: &mut Vec<u32>) -> Bend {
        let faces = self.mesh.faces();
        let own = self.faces_of(v);
        let angle = self.angle.as_ref().expect("the faces' angles");
        in_order(faces, |k| own[k] as usize, own.len(), order);
        let (mut turn, mut area, mut sum) = (0f32, 0f32, 0f32);
        for (k, &place) in order.iter().enumerate() {
            let f = own[place as usize] as usize;
            let g = own[order[(k + 1) % order.len()] as usize] as usize;
            let [fold, edge] = self.fold(maths, f, g).map_err(|e| (k, e))?;
            area = E::add(area, self.face[f][3]);
            let corner = faces[f].iter().rposition(|&w| w as usize == v);
            turn = E::add(turn, angle[f][corner.expect("a corner of its face")]);
            sum = E::add(E::mul(fold, edge), sum);
        }
        let gauss = E::mul64(
            E::wide(E::div(3.0, area)),
            E::sub64(2.0 * PI, E::wide(turn)),
        );
        let mean = E::mul64(E::wide(sum), E::div64(0.75, E::wide(area)));
        Ok([E::narrow(gauss), E::narrow(mean)])
    }

    /// Vertex `v`'s faces that are there.
    fn faces_of(&self, v: usize) -> Vec<u32> {
        let own = self.mesh.corners().of(v).iter().map(|c| c.face() as u32);
        own.collect()
    }

    /// `MRIScomputeSecondFundamentalFormDiscrete(surface, signed)` (§99.8) and its lines on standard error. The faces' areas, normals and
    /// angles are measured first. `signed`: the first principal curvature is the greater one, else the one of greater size.
    pub fn discrete_curvatures(
        &mut self,
        p: &mut Process,
        signed: bool,
    ) -> Result<Curvatures, Stop> {
        self.measure_triangles(p);
        let n = self.vertices();
        let marked = self.tell_order(p)?;
        // the curvatures
        let maths = Libm::of(p.mode().reproduce(), !p.glibc07_noted());
        let mut bends: Vec<Bend> = vec![Ok([0.0; 2]); n];
        each(self.threads, pieces(&mut bends, PIECE), |(first, to)| {
            let mut order = Vec::new();
            for (k, to) in to.iter_mut().enumerate() {
                if !marked[first + k] {
                    *to = self.discrete_at(&maths, first + k, &mut order);
                }
            }
        });
        const FIRST: &str = "Determining KH curvatures...";
        if let Some((v, &Err((k, fault)))) = bends.iter().enumerate().find(|(_, b)| b.is_err()) {
            bar(p, FIRST, n, v)?;
            let before = (0..v).filter(|&v| !marked[v]);
            let calls = k + before
                .map(|v| self.mesh.corners().of(v).len())
                .sum::<usize>();
            let t = match fault {
                Fault::Long([i, j]) => {
                    format!(
                        "FACES_angleNormal_find: face normal not unit length -- Ni: {i:.6}, Nj: {j:.6}\n"
                    )
                }
                Fault::Apart => format!(
                    "FACES_Hcurvature_determineSign: During call {calls}, the passed faces do not share an edge"
                ),
                Fault::Twice => {
                    p.note(&FS_373, "refused");
                    "FACES_Hcurvature_determineSign: a face has no vertex off the shared edge (a vertex named twice)".to_owned()
                }
            };
            p.error_exit(codes::BAD_PARM, t.as_bytes())?;
            return Err(Stop::Exit(codes::BAD_PARM & 255));
        }
        if maths.differed() {
            p.note_glibc07("acosf");
        }
        if n > 0 {
            bar(p, FIRST, n, n - 1)?;
        }
        let mut c = Curvatures {
            first: vec![0.0; n],
            second: vec![0.0; n],
            ..Curvatures::default()
        };
        let whole = |v: usize| bends[v].unwrap_or_default();
        (c.gauss, c.mean) = (0..n).map(|v| (whole(v)[0], whole(v)[1])).unzip();
        let mut none = 0;
        for v in 0..n {
            let (k, h) = (c.gauss[v], c.mean[v]);
            let mut d = E::sub(E::mul(h, h), k);
            if d < 0.0 {
                none += 1;
                d = 0.0;
            }
            let s = E::sqrt(d);
            let (a, b) = (E::add(h, s), E::sub(h, s));
            let (x, y) = if signed { (a, b) } else { (a.abs(), b.abs()) };
            c.first[v] = if x >= y { a } else { b };
            c.second[v] = if x <= y { a } else { b };
        }
        if n > 0 {
            bar(p, "Determining k1k2 curvatures...", n, n - 1)?;
        }
        if none > 0 {
            let number = format!(" [ {none} ]\n");
            p.put_err(format!("{:>50}{number:>30}", "deltaViolations").as_bytes());
        }
        Ok(c)
    }

    /// The faces put in order around every vertex (§99.3), what FreeSurfer says of it, and the vertices it leaves out for it: those whose
    /// faces are no fan, and their neighbours.
    fn tell_order(&self, p: &mut Process) -> Result<Vec<bool>, Stop> {
        let n = self.vertices();
        let faces = self.mesh.faces();
        let mut placed = vec![0usize; n];
        each(self.threads, pieces(&mut placed, PIECE), |(first, to)| {
            let mut order = Vec::new();
            for (k, to) in to.iter_mut().enumerate() {
                let own = self.faces_of(first + k);
                if !own.is_empty() {
                    in_order(faces, |k| own[k] as usize, own.len(), &mut order);
                    *to = order.len();
                }
            }
        });
        p.put_err(b"\n");
        const WHAT: &str = "Determining geometric order for vno faces...";
        let shown = p.env.is_set("BEVIN_TESTING_dumpFacesAroundVertex");
        let mut limit = 1;
        let mut marked = vec![false; n];
        let own = |v: usize| self.mesh.corners().of(v);
        let dump = |p: &mut Process, v: usize| {
            let mut t = format!("Dumping faces around vno:{v}\n");
            for c in own(v) {
                let [a, b, d] = faces[c.face()];
                let _ = writeln!(t, "  vi:{v} is face:{} with vertices {a} {b} {d}", c.face());
            }
            p.put_out(t.as_bytes());
        };
        let mut told = false;
        for v in 0..n {
            let count = own(v).len();
            if count == 0 {
                bar(p, WHAT, n, v)?;
                p.put_err(format!("\n\nFATAL ERROR encountered in function ''FACES_aroundVertex_reorder'.\nMesh structural error. Vertex {v} has no faces.\n\n").as_bytes());
                return Err(Stop::Exit(1));
            }
            if shown && v == limit {
                limit *= 2;
                dump(p, v);
            }
            if placed[v] < count {
                p.note(&FS_372, "the vertex and its neighbours left out");
                dump(p, v);
                marked[v] = true;
                told = true;
            }
        }
        if !told {
            if n > 0 {
                bar(p, WHAT, n, n - 1)?;
            }
            return Ok(marked);
        }
        // (the errors stand in the bar, each where its vertex's turn is)
        self.bar_with_errors(p, WHAT, &marked, &placed)?;
        let spread = |v: usize| {
            marked[v]
                || (!self.is_ripped(v)
                    && self.rings.within(v, 1).iter().any(|&w| marked[w as usize]))
        };
        Ok((0..n).map(spread).collect())
    }

    fn bar_with_errors(
        &self,
        p: &mut Process,
        what: &str,
        marked: &[bool],
        placed: &[usize],
    ) -> Result<(), Stop> {
        let n = marked.len();
        let part = (0.05 * n as f64) as usize;
        if part == 0 {
            // (FreeSurfer ends at the first vertex)
            bar(p, what, n, n.saturating_sub(2))?;
        } else {
            p.put_err(format!("{what:>50} [").as_bytes());
        }
        for v in 0..n {
            if part > 0 && v % part == part - 1 {
                p.put_err(b"#");
            }
            if v + 1 == n {
                p.put_err(b"] [ ok ]\n");
            }
            if marked[v] {
                let t = format!(
                    "FACES_aroundVertex_reorder: packed / faces mismatch; vertex = {v}, faces = {}, packed = {}",
                    self.mesh.corners().of(v).len(),
                    placed[v]
                );
                p.error_printf(codes::BAD_PARM, t.as_bytes());
            }
        }
        Ok(())
    }
}
