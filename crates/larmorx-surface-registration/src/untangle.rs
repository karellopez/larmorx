// SPDX-License-Identifier: Apache-2.0
//! The last pass, on the person's own mesh: no triangle of the result lies turned over.
//!
//! The movement itself cannot fold, but a person's mesh has narrow triangles that cross a border of
//! the movement's last mesh, where its movement changes, and a sphere may arrive with triangles
//! already turned over or squeezed so flat that a file's single precision cannot say which way
//! they lie (often a thin spike of the cortex: a chain of dozens of rings of three or four
//! vertices, pressed into a point). Around each of those places the vertices are laid out anew in
//! the plane that touches the sphere there, where great circles are straight lines and a triangle
//! seen from the centre keeps its side. The patch's border stays. First every vertex inside goes to
//! the middle of its neighbours (Tutte, *How to draw a graph*, Proceedings of the London
//! Mathematical Society 13, 1963), which gives an order without folds where the border bulges
//! outwards. Then the triangles are brought towards one size and shape by the price of
//! [`crate::energy`], a vertex at a time, with the area in its denominator replaced by a positive
//! number near it while some triangle is still turned over (Escobar, Rodriguez, Montenegro,
//! Montero and Gonzalez-Yuste, *Simultaneous untangling and smoothing of tetrahedral meshes*,
//! Computer Methods in Applied Mechanics and Engineering 192, 2003). When none is, the patch is
//! relaxed by the same price, which now lets nothing turn over again: a sound triangle takes its own
//! shape and size back as well as it can, a flat one becomes as large as single precision needs and
//! no larger (a spike is most often a fault of the surface: it shall not take room from the cortex
//! beside it). A patch that does not open grows by a ring of vertices and is tried again.

use rayon::prelude::*;

use crate::vec3::{V3, cross, dot, frame, scale, sub, unit};

/// A triangle whose smallest height (mm on the sphere of radius 100) is not above this counts as
/// turned over: about a dozen steps of single precision, so that a file and a turn keep its side.
const FLAT: f64 = 1e-4;
/// The height (mm) a flat triangle is given, when there is room.
const OPEN: f64 = 1e-2;
/// A patch grows at most this many rings.
const RINGS: usize = 12;
/// At most this many vertices are laid out at once.
const LARGEST: usize = 4000;
/// What a patch surrounds is taken in when it has at most this many vertices (and at most a quarter
/// of the mesh's).
const ISLAND: usize = 1000;
/// At most this many times each vertex of a patch is moved.
const SWEEPS: usize = 400;

/// What the pass did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Untangled {
    /// Triangles turned over (or flat) before it.
    pub found: usize,
    /// The vertices it moved.
    pub moved: usize,
    /// Triangles still turned over (or flat) after it: in a place with a handle (a surface whose
    /// topology was never corrected), which no drawing on a sphere can show without a fold.
    pub left: usize,
}

type P2 = [f64; 2];

/// As a file of single-precision numbers holds a point.
fn held(p: V3) -> V3 {
    p.map(|v| f64::from(v as f32))
}

/// Whether a triangle lies turned over, or so flat that single precision cannot tell.
fn over(points: &[V3], face: [u32; 3]) -> bool {
    let [a, b, c] = face.map(|v| held(points[v as usize]));
    let n = cross(sub(b, a), sub(c, a));
    let edges = [sub(b, a), sub(c, b), sub(a, c)];
    let longest = edges.iter().map(|&e| dot(e, e)).fold(0.0, f64::max).sqrt();
    dot(a, cross(b, c)) <= 0.0 || dot(n, n).sqrt() <= FLAT * longest
}

/// Each vertex's triangles.
struct Around {
    first: Vec<u32>,
    triangle: Vec<u32>,
}

impl Around {
    fn new(vertices: usize, faces: &[[u32; 3]]) -> Around {
        let mut first = vec![0u32; vertices + 1];
        for &v in faces.iter().flatten() {
            first[v as usize + 1] += 1;
        }
        for v in 0..vertices {
            first[v + 1] += first[v];
        }
        let mut place = first.clone();
        let mut triangle = vec![0u32; faces.len() * 3];
        for (f, face) in faces.iter().enumerate() {
            for &v in face {
                triangle[place[v as usize] as usize] = f as u32;
                place[v as usize] += 1;
            }
        }
        Around { first, triangle }
    }

    fn of(&self, v: u32) -> &[u32] {
        let v = v as usize;
        &self.triangle[self.first[v] as usize..self.first[v + 1] as usize]
    }

    /// `patch` with everything it surrounds: the vertices beside it from where the rest of the mesh
    /// is not reached. `seen` is as long as the mesh and all 0 before and after.
    fn filled(&self, faces: &[[u32; 3]], patch: Vec<u32>, seen: &mut [u32]) -> Vec<u32> {
        let most = ISLAND.min(seen.len() / 4);
        patch.iter().for_each(|&v| seen[v as usize] = 1);
        let mut touched = patch.clone();
        let mut all = patch.clone();
        for &v in &patch {
            for u in self.of(v).iter().flat_map(|&t| faces[t as usize]) {
                if seen[u as usize] != 0 {
                    continue;
                }
                // walk on from here, away from the patch, until it ends or is no island
                seen[u as usize] = 1;
                let mut island = vec![u];
                let mut next = 0;
                while next < island.len() && island.len() <= most {
                    for w in self
                        .of(island[next])
                        .iter()
                        .flat_map(|&t| faces[t as usize])
                    {
                        if seen[w as usize] == 0 {
                            seen[w as usize] = 1;
                            island.push(w);
                        }
                    }
                    next += 1;
                }
                touched.extend(&island);
                // (a walk that ran into one that reached the rest is no island either)
                let ran = |&w: &u32| {
                    let near = self.of(w).iter().flat_map(|&t| faces[t as usize]);
                    near.into_iter().any(|x| seen[x as usize] == 2)
                };
                if next < island.len() || island.iter().any(ran) {
                    island.iter().for_each(|&w| seen[w as usize] = 2);
                } else {
                    all.extend(&island);
                }
            }
        }
        touched.iter().for_each(|&v| seen[v as usize] = 0);
        sorted(all)
    }

    /// The triangles that touch any of `patch`, in order.
    fn touching(&self, patch: &[u32]) -> Vec<u32> {
        sorted(patch.iter().flat_map(|&v| self.of(v)).copied().collect())
    }
}

/// In order, each once.
fn sorted(mut v: Vec<u32>) -> Vec<u32> {
    v.sort_unstable();
    v.dedup();
    v
}

/// The corners of `triangles`, in order.
fn corners(faces: &[[u32; 3]], triangles: &[u32]) -> Vec<u32> {
    sorted(triangles.iter().flat_map(|&t| faces[t as usize]).collect())
}

/// Whether the piece of surface `triangles` (hanging together, everything it surrounds taken in) has
/// a handle: its vertices less its edges and its triangles is then below 1, Euler's number of a
/// disc (a border that meets itself in a vertex counts as open there and gives a disc less, so a
/// place beside a handle may be given up too).
fn handle(faces: &[[u32; 3]], triangles: &[u32]) -> bool {
    let mut sides: Vec<[u32; 2]> = triangles
        .iter()
        .flat_map(|&t| {
            let [a, b, c] = faces[t as usize];
            [[a, b], [b, c], [c, a]].map(|[u, v]| [u.min(v), u.max(v)])
        })
        .collect();
    sides.sort_unstable();
    sides.dedup();
    corners(faces, triangles).len() + triangles.len() < sides.len() + 1
}

/// Lays out anew every place of the mesh `points`, `faces` (on the sphere of radius 100) where a
/// triangle lies turned over.
pub fn untangle(points: &mut [V3], faces: &[[u32; 3]]) -> Untangled {
    let bad: Vec<u32> = (0..faces.len() as u32)
        .into_par_iter()
        .with_min_len(4096)
        .filter(|&f| over(points, faces[f as usize]))
        .collect();
    let mut done = Untangled {
        found: bad.len(),
        ..Untangled::default()
    };
    if bad.is_empty() {
        return done;
    }
    let around = Around::new(points.len(), faces);
    let mut moved = vec![false; points.len()];
    let mut seen = vec![0; points.len()];
    // a closed surface without a handle has two vertices more than half its triangles
    let used = around.first.windows(2).filter(|w| w[0] < w[1]).count();
    let handles = 2 * used != faces.len() + 4;
    // the vertices of the places that did not open
    let mut given_up = vec![false; points.len()];
    // (a patch laid out may have taken in the triangles after it)
    for &f in &bad {
        let corner = faces[f as usize];
        if corner.iter().any(|&v| given_up[v as usize]) || !over(points, corner) {
            continue;
        }
        // the turned triangles that hang together with this one
        let mut patch = sorted(faces[f as usize].to_vec());
        loop {
            let mut turned = around.touching(&patch);
            turned.retain(|&t| over(points, faces[t as usize]));
            let mut all = corners(faces, &turned);
            all.extend(&patch);
            let all = sorted(all);
            if all.len() == patch.len() {
                break;
            }
            patch = all;
        }
        // the first ring is part of the patch from the start: it makes room
        let place = around.filled(faces, patch, &mut seen);
        patch = corners(faces, &around.touching(&place));
        let mut opened = false;
        for _ in 0..RINGS {
            patch = around.filled(faces, patch, &mut seen);
            let near = around.touching(&patch);
            if patch.len() > LARGEST || (handles && handle(faces, &near)) {
                break;
            }
            if let Some(drawing) = Drawing::new(points, faces, &patch, &near)
                && let Some(new) = drawing.open()
            {
                let old: Vec<V3> = patch.iter().map(|&v| points[v as usize]).collect();
                for (&v, &p) in patch.iter().zip(&new) {
                    points[v as usize] = p;
                }
                if !near.iter().any(|&t| over(points, faces[t as usize])) {
                    patch.iter().for_each(|&v| moved[v as usize] = true);
                    opened = true;
                    break;
                }
                for (&v, &p) in patch.iter().zip(&old) {
                    points[v as usize] = p;
                }
            }
            patch = corners(faces, &near);
        }
        if !opened {
            place.iter().for_each(|&v| given_up[v as usize] = true);
        }
    }
    done.moved = moved.iter().filter(|&&m| m).count();
    done.left = (0..faces.len())
        .into_par_iter()
        .with_min_len(4096)
        .filter(|&f| over(points, faces[f]))
        .count();
    done
}

/// What a triangle of a drawing should be.
#[derive(Clone, Copy)]
struct Aim {
    /// Of each corner's opposite side: the sum of the squared stretches is these times the sides'
    /// squares.
    side: [f64; 3],
    /// Twice its area.
    twice: f64,
}

/// A patch in the plane that touches the sphere at its middle.
struct Drawing {
    middle: V3,
    axes: [V3; 2],
    /// The patch's vertices (the first `inside`), then those of its border.
    at: Vec<P2>,
    inside: usize,
    faces: Vec<[u32; 3]>,
    aims: Vec<Aim>,
    /// Each inside vertex's triangles, and which corner it is.
    around: Vec<Vec<(u32, u8)>>,
}

/// Twice a triangle's area in the plane, below 0 when it is turned over.
fn twice([a, b, c]: [P2; 3]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// A triangle with equal sides and twice this area.
fn even(twice: f64) -> Aim {
    // each cotangent is 1 / sqrt(3)
    let side = [1.0 / (3.0f64.sqrt() * twice); 3];
    Aim { side, twice }
}

/// What a triangle that lies like this should be: itself (the right way round), or, when it is flat, a
/// small one with equal sides.
fn aim(p: [P2; 3]) -> Aim {
    let sides: [P2; 3] =
        std::array::from_fn(|k| [0, 1].map(|x| p[(k + 2) % 3][x] - p[(k + 1) % 3][x]));
    let dot = |a: P2, b: P2| a[0] * b[0] + a[1] * b[1];
    let area = twice(p).abs();
    let longest = sides.iter().map(|&s| dot(s, s)).fold(0.0, f64::max).sqrt();
    // (the plane is that of a sphere of radius 1)
    let height = OPEN / 100.0;
    if area <= 0.1 * height * longest || longest <= height {
        // (its side is 2 h / sqrt(3))
        return even(2.0 * height * height / 3.0f64.sqrt());
    }
    Aim {
        // the cotangent of the corner's angle over twice the area
        side: std::array::from_fn(|k| -dot(sides[(k + 1) % 3], sides[(k + 2) % 3]) / (area * area)),
        twice: area,
    }
}

impl Drawing {
    /// `None` when a vertex lies too far from the middle to be seen in that plane.
    fn new(points: &[V3], faces: &[[u32; 3]], patch: &[u32], near: &[u32]) -> Option<Drawing> {
        let middle = unit(patch.iter().fold([0.0; 3], |s, &v| {
            let p = points[v as usize];
            [s[0] + p[0], s[1] + p[1], s[2] + p[2]]
        }));
        let axes = frame(middle);
        let border: Vec<u32> = corners(faces, near)
            .into_iter()
            .filter(|v| patch.binary_search(v).is_err())
            .collect();
        let at = patch
            .iter()
            .chain(&border)
            .map(|&v| {
                let p = points[v as usize];
                let d = dot(p, middle);
                // (60 degrees; the middle of points that cancel is not a number)
                (d > 50.0).then(|| axes.map(|e| dot(p, e) / d))
            })
            .collect::<Option<Vec<P2>>>()?;
        let index = |v: u32| match patch.binary_search(&v) {
            Ok(i) => i as u32,
            Err(_) => (patch.len() + border.binary_search(&v).unwrap_or(0)) as u32,
        };
        let faces: Vec<[u32; 3]> = near.iter().map(|&t| faces[t as usize].map(index)).collect();
        let aims = faces
            .iter()
            .map(|f| aim(f.map(|v| at[v as usize])))
            .collect();
        let mut around = vec![Vec::new(); patch.len()];
        for (t, f) in faces.iter().enumerate() {
            for (k, &v) in f.iter().enumerate() {
                if let Some(a) = around.get_mut(v as usize) {
                    a.push((t as u32, k as u8));
                }
            }
        }
        Some(Drawing {
            middle,
            axes,
            at,
            inside: patch.len(),
            faces,
            aims,
            around,
        })
    }

    /// The lowest of the triangles' areas over the ones they should have.
    fn lowest(&self) -> f64 {
        let ratio = |(f, a): (&[u32; 3], &Aim)| twice(f.map(|v| self.at[v as usize])) / a.twice;
        let each = self.faces.iter().zip(&self.aims).map(ratio);
        each.fold(f64::INFINITY, f64::min)
    }

    /// The inside vertices' new places on the sphere, or `None` when the patch does not open.
    fn open(mut self) -> Option<Vec<V3>> {
        // (what the vertices inside do does not change this sum)
        let whole: f64 = self
            .faces
            .iter()
            .map(|f| twice(f.map(|v| self.at[v as usize])))
            .sum();
        if whole.is_nan() || whole <= 0.0 {
            return None;
        }
        // every triangle of one size with equal sides, until none is turned over
        let own = self.aims.clone();
        self.aims.fill(even(whole / own.len() as f64));
        self.middles();
        for sweep in 0..SWEEPS {
            let low = self.lowest();
            if low >= 0.02 && sweep > 0 {
                break;
            }
            let near = if low > 0.0 { 0.0 } else { 0.5 * (0.01 - low) };
            (0..self.inside).for_each(|v| {
                self.step(v, near);
            });
        }
        if self.lowest() <= 0.0 {
            return None;
        }
        // each triangle what it should be, until nothing changes much
        self.aims = own;
        let mut before = f64::INFINITY;
        for _ in 0..SWEEPS {
            let price: f64 = (0..self.inside).map(|v| self.step(v, 0.0)).sum();
            if before - price < 1e-3 * price {
                break;
            }
            before = price;
        }
        let (m, [e0, e1]) = (self.middle, self.axes);
        let on = |p: &P2| {
            let q: V3 = std::array::from_fn(|k| m[k] + p[0] * e0[k] + p[1] * e1[k]);
            scale(unit(q), 100.0)
        };
        Some(self.at[..self.inside].iter().map(on).collect())
    }

    /// Every inside vertex to the middle of its neighbours: conjugate gradients with the diagonal
    /// as preconditioner, one coordinate after the other.
    fn middles(&mut self) {
        let n = self.inside;
        // (each neighbour is met once for every triangle it shares with the vertex)
        let next: Vec<Vec<u32>> = self
            .around
            .iter()
            .map(|a| {
                a.iter()
                    .flat_map(|&(t, k)| {
                        let f = self.faces[t as usize];
                        [f[(k as usize + 1) % 3], f[(k as usize + 2) % 3]]
                    })
                    .collect()
            })
            .collect();
        for k in 0..2 {
            // `own x - sum of the neighbours`, those of the border counted when `all`
            let row = |x: &dyn Fn(usize) -> f64, i: usize, all: bool| {
                next[i]
                    .iter()
                    .filter(|&&j| all || (j as usize) < n)
                    .fold(next[i].len() as f64 * x(i), |s, &j| s - x(j as usize))
            };
            let mut x: Vec<f64> = self.at.iter().map(|p| p[k]).collect();
            let mut r: Vec<f64> = (0..n).map(|i| -row(&|j| x[j], i, true)).collect();
            let mut p = vec![0.0; n];
            let mut q = vec![0.0; n];
            let mut rho = 0.0;
            for step in 0..4 * n + 20 {
                let new: f64 = (0..n).map(|i| r[i] * r[i] / next[i].len() as f64).sum();
                if new <= 1e-32 {
                    break;
                }
                let beta = if step == 0 { 0.0 } else { new / rho };
                rho = new;
                (0..n).for_each(|i| p[i] = r[i] / next[i].len() as f64 + beta * p[i]);
                (0..n).for_each(|i| q[i] = row(&|j| p[j], i, false));
                let curve: f64 = p.iter().zip(&q).map(|(p, q)| p * q).sum();
                if curve <= 0.0 {
                    break;
                }
                let length = rho / curve;
                for i in 0..n {
                    x[i] += length * p[i];
                    r[i] -= length * q[i];
                }
            }
            self.at.iter_mut().zip(x).for_each(|(p, x)| p[k] = x);
        }
    }

    /// The price of the triangles about `v` with `v` at `p`, its slope and its (never negative)
    /// matrix. `near`: how far below 0 areas are still given a finite price.
    fn price(&self, v: usize, p: P2, near: f64) -> (f64, P2, [f64; 3]) {
        let (mut e, mut g, mut h) = (0.0, [0.0; 2], [0.0; 3]);
        for &(t, k) in &self.around[v] {
            let f = self.faces[t as usize];
            let Aim { side, twice: one } = self.aims[t as usize];
            let k = usize::from(k);
            let (wa, wb, wc) = (side[k], side[(k + 1) % 3], side[(k + 2) % 3]);
            let (b, c) = (
                self.at[f[(k + 1) % 3] as usize],
                self.at[f[(k + 2) % 3] as usize],
            );
            let (pb, pc, bc) = (
                [p[0] - b[0], p[1] - b[1]],
                [p[0] - c[0], p[1] - c[1]],
                [c[0] - b[0], c[1] - b[1]],
            );
            let square = |d: P2| d[0] * d[0] + d[1] * d[1];
            // the area ratio and its slope
            let j = (pb[0] * pc[1] - pb[1] * pc[0]) / one;
            let n = [-bc[1] / one, bc[0] / one];
            let r = (j * j + 4.0 * near * near).sqrt();
            let x = 0.5 * (j + r);
            if x <= 0.0 {
                return (f64::INFINITY, g, h);
            }
            let x1 = x / r;
            let m = wc * square(pb) + wb * square(pc) + wa * square(bc) + j * j + 1.0;
            let m1 = [0, 1].map(|x| 2.0 * (wc * pb[x] + wb * pc[x]) + 2.0 * j * n[x]);
            let size = 2.0 * (wb + wc);
            let i = 0.5 / x;
            let s = [x1 * n[0] / x, x1 * n[1] / x];
            e += i * m;
            g[0] += i * (m1[0] - m * s[0]);
            g[1] += i * (m1[1] - m * s[1]);
            h[0] += i * (size + 2.0 * n[0] * n[0] - 2.0 * m1[0] * s[0] + 2.0 * m * s[0] * s[0]);
            h[1] += i * (2.0 * n[0] * n[1] - m1[0] * s[1] - m1[1] * s[0] + 2.0 * m * s[0] * s[1]);
            h[2] += i * (size + 2.0 * n[1] * n[1] - 2.0 * m1[1] * s[1] + 2.0 * m * s[1] * s[1]);
        }
        (e, g, h)
    }

    /// One Newton step of vertex `v`, halved until the price falls; the price of its triangles then.
    fn step(&mut self, v: usize, near: f64) -> f64 {
        let p = self.at[v];
        let (e, g, h) = self.price(v, p, near);
        let det = h[0] * h[2] - h[1] * h[1];
        if !(e.is_finite() && det > 0.0) {
            return e;
        }
        let d = [
            -(h[2] * g[0] - h[1] * g[1]) / det,
            -(h[0] * g[1] - h[1] * g[0]) / det,
        ];
        let fall = d[0] * g[0] + d[1] * g[1];
        let mut length = 1.0;
        for _ in 0..30 {
            let q = [p[0] + length * d[0], p[1] + length * d[1]];
            let lower = self.price(v, q, near).0;
            if lower <= e + 1e-4 * length * fall {
                self.at[v] = q;
                return lower;
            }
            length *= 0.5;
        }
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icosphere::Icosphere;
    use crate::vec3::add;

    fn count(points: &[V3], faces: &[[u32; 3]]) -> usize {
        faces.iter().filter(|&&f| over(points, f)).count()
    }

    fn sphere() -> (Vec<V3>, Vec<[u32; 3]>, Icosphere) {
        let ico = Icosphere::new(4);
        let points = ico.points.iter().map(|&p| scale(p, 100.0)).collect();
        (points, ico.levels[4].faces.clone(), ico)
    }

    #[test]
    fn a_sound_mesh_stays_as_it_is() {
        let (mut points, faces, _) = sphere();
        let before = points.clone();
        assert_eq!(untangle(&mut points, &faces), Untangled::default());
        assert_eq!(points, before);
    }

    #[test]
    fn a_vertex_pushed_over_its_neighbours_comes_back() {
        let (mut points, faces, ico) = sphere();
        let ring = ico.levels[4].ring[700];
        points[700] = scale(
            unit(add(
                scale(points[ring[0] as usize], 1.4),
                scale(points[700], -0.4),
            )),
            100.0,
        );
        let found = count(&points, &faces);
        assert!(found > 0);
        let done = untangle(&mut points, &faces);
        assert_eq!((done.found, done.left), (found, 0));
        assert!(done.moved > 0 && count(&points, &faces) == 0);
        assert!(
            points
                .iter()
                .all(|&p| (dot(p, p).sqrt() - 100.0).abs() < 1e-9)
        );
    }

    /// On a mesh of large triangles too: one vertex after the other pushed over each neighbour, near
    /// and far.
    #[test]
    fn every_vertex_pushed_over_comes_back() {
        let ico = Icosphere::new(3);
        let faces = &ico.levels[3].faces;
        for v in (12..642usize).step_by(5) {
            for k in 0..6 {
                for far in [1.1, 1.5, 2.5] {
                    let mut points: Vec<V3> = ico.points.iter().map(|&p| scale(p, 100.0)).collect();
                    let ring = ico.levels[3].ring[v];
                    points[v] = add(
                        scale(points[ring[k] as usize], far),
                        scale(points[v], 1.0 - far),
                    );
                    let done = untangle(&mut points, faces);
                    assert!(done.found > 0 && done.left == 0, "{v} {k} {far} {done:?}");
                }
            }
        }
    }

    /// Everything within a region pressed to one point, and next to it a patch turned inside out.
    #[test]
    fn a_place_squeezed_to_a_point_opens_again() {
        let (mut points, faces, _) = sphere();
        let before = points.clone();
        let (a, b) = (points[900], points[1500]);
        for p in &mut points {
            if dot(*p, a) > 100.0 * 100.0 * 0.985 {
                *p = a;
            } else if dot(*p, b) > 100.0 * 100.0 * 0.99 {
                // half a turn about b
                let along = scale(b, 2.0 * dot(*p, b) / (100.0 * 100.0));
                *p = sub(along, *p);
            }
        }
        assert!(count(&points, &faces) > 20);
        let done = untangle(&mut points, &faces);
        assert_eq!(done.left, 0, "{done:?}");
        let far = |i: usize| dot(before[i], a) < 9000.0 && dot(before[i], b) < 9000.0;
        assert!((0..points.len()).all(|i| !far(i) || points[i] == before[i]));
    }

    /// Two triangles taken out and joined by a tube: a handle, which cannot be drawn. The fold in it
    /// stays; one elsewhere is still laid out.
    #[test]
    fn a_handle_is_given_up_and_the_rest_is_not() {
        let (mut points, mut faces, ico) = sphere();
        // the nearest triangle none of whose corners is a corner of the first or beside one
        let f = 1000usize;
        let centre = |t: usize| {
            faces[t]
                .iter()
                .fold([0.0; 3], |s, &v| add(s, points[v as usize]))
        };
        let apart = |t: usize| dot(centre(t), centre(f));
        let g = (0..f)
            .filter(|&t| {
                let beside = |v: &u32| {
                    faces[f]
                        .iter()
                        .any(|u| ico.levels[4].ring[*u as usize].contains(v))
                };
                !faces[t].iter().any(|v| faces[f].contains(v) || beside(v))
            })
            .max_by(|&a, &b| apart(a).total_cmp(&apart(b)))
            .unwrap();
        let ([a, b, c], [d, e, h]) = (faces[f], faces[g]);
        faces.swap_remove(g);
        faces.swap_remove(f);
        faces.extend([
            [a, b, d],
            [b, h, d],
            [b, c, h],
            [c, e, h],
            [c, a, e],
            [a, d, e],
        ]);
        let all: Vec<u32> = (0..faces.len() as u32).collect();
        assert!(handle(&faces, &all));
        let ring = ico.levels[4].ring[2000];
        points[2000] = scale(
            unit(add(
                scale(points[ring[0] as usize], 1.4),
                scale(points[2000], -0.4),
            )),
            100.0,
        );
        let done = untangle(&mut points, &faces);
        assert!(done.found > done.left && done.left > 0, "{done:?}");
        let near = |t: &[u32; 3]| t.contains(&2000);
        assert!(faces.iter().filter(|t| near(t)).all(|&t| !over(&points, t)));
    }

    /// A spike: a chain of thirty rings of three vertices in place of one triangle, all at a point.
    #[test]
    fn a_long_spike_opens() {
        let (mut points, mut faces, _) = sphere();
        let [mut a, mut b, mut c] = faces[777];
        let tip = points[a as usize];
        let first = faces.swap_remove(777);
        assert_eq!(first, [a, b, c]);
        for _ in 0..30 {
            let n = points.len() as u32;
            points.extend([tip; 3]);
            let [x, y, z] = [n, n + 1, n + 2];
            // x between a and b, y between b and c, z between c and a
            faces.extend([
                [a, b, x],
                [b, y, x],
                [b, c, y],
                [c, z, y],
                [c, a, z],
                [a, x, z],
            ]);
            [a, b, c] = [x, y, z];
        }
        faces.push([a, b, c]);
        assert!(count(&points, &faces) > 170);
        let done = untangle(&mut points, &faces);
        assert_eq!(done.left, 0, "{done:?}");
    }
}
