// SPDX-License-Identifier: Apache-2.0
//! The corrected surface (`specs/mris_fix_topology.md` §4 step 1): the surface without its defects first, then with one patch after the
//! other built in.

use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::mesh::Corner;
use larmorx_fs_surf::shape::Four;

use super::bench::Bench;
use super::defects::Defect;
use super::faces::at_corner;
use super::moves::Lay;
use super::options::text;
use super::patch::Patch;

/// A surface that grows.
#[derive(Clone, Debug, Default)]
pub(crate) struct Corrected {
    /// A vertex of the given surface here.
    pub place_of: Vec<u32>,
    /// Its original positions, those on the sphere, and the ones that were current when it was made.
    pub original: Vec<Four>,
    pub sphere: Vec<Four>,
    pub current: Vec<Four>,
    /// Its normals: those of the current positions, until a patch gives its vertices others.
    pub normal: Vec<Four>,
    /// By which number each was reached in the first patch that did (what the third kind of smoothing chooses by).
    pub reached: Vec<u32>,
    /// The given surface's vertex each one was, or the two vertices it was set between (`-add`).
    pub was: Vec<[u32; 2]>,
    /// How many vertices the given surface has.
    pub given: usize,
    /// How many vertices are in no defect: they come first.
    pub outside: usize,
    /// The vertices no longer used.
    pub ripped: Vec<bool>,
    pub near: Vec<Vec<u32>>,
    pub faces: Vec<[u32; 3]>,
    /// The faces around each vertex, in the order they came.
    pub corners: Vec<Vec<Corner>>,
}

/// The given surface's positions and normals a corrected one begins with.
pub(crate) struct Places<'a> {
    pub original: &'a [Four],
    pub sphere: &'a [Four],
    pub current: &'a [Four],
    pub normal: &'a [Four],
}

/// The move FreeSurfer draws from a round, a vertex and a count: a hash (FNV-1a) of the three numbers, as up to a thousandth to either side.
fn shift(round: u32, v: u32, k: u32) -> f32 {
    let bytes = [round, v, k].map(u32::to_le_bytes).concat();
    let hash = bytes.iter().fold(0x811c_9dc5u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(16_777_619)
    });
    let f = (hash % (1 << 32)) as f64 / 4_294_967_295.0;
    (0.002 * f - 0.001) as f32
}

/// A face's number and a vertex's place in it as one.
pub(crate) fn corner(f: usize, k: usize) -> Corner {
    Corner((f as u32) << 2 | k as u32)
}

impl Corrected {
    /// The surface without its defects: the vertices outside them first, in their order, then the defects', which have neither
    /// neighbours nor faces yet; those that may not be used again are ripped, or left out where `only_kept`.
    pub fn new(
        mesh: &Mesh,
        all: &[Defect],
        inside: &[bool],
        at: &Places,
        only_kept: bool,
    ) -> Corrected {
        let mut place_of = vec![u32::MAX; mesh.vertices()];
        let outside = (0..mesh.vertices() as u32).filter(|&v| !inside[v as usize]);
        let own = all.iter().flat_map(|d| d.vertices.iter().zip(&d.kept));
        let list: Vec<u32> = outside
            .chain(own.filter(|(_, k)| **k || !only_kept).map(|(v, _)| *v))
            .collect();
        let n = list.len();
        for (i, &v) in list.iter().enumerate() {
            place_of[v as usize] = i as u32;
        }
        let of = |at: &[Four]| list.iter().map(|&v| at[v as usize]).collect::<Vec<_>>();
        let mut ripped = vec![false; n];
        if !only_kept {
            for (&v, &kept) in all.iter().flat_map(|d| d.vertices.iter().zip(&d.kept)) {
                ripped[place_of[v as usize] as usize] = !kept;
            }
        }
        let mut near = vec![Vec::new(); n];
        let mut corners = vec![Vec::new(); n];
        let whole = |t: &[u32; 3]| !t.iter().any(|&v| inside[v as usize]);
        let faces: Vec<[u32; 3]> = mesh
            .faces()
            .iter()
            .filter(|t| whole(t))
            .map(|t| t.map(|v| place_of[v as usize]))
            .collect();
        for (v, &w) in list.iter().enumerate() {
            if inside[w as usize] {
                break;
            }
            near[v] = mesh
                .neighbours()
                .of(w as usize)
                .iter()
                .filter(|u| !inside[**u as usize])
                .map(|&u| place_of[u as usize])
                .collect();
        }
        for (f, t) in faces.iter().enumerate() {
            for (k, &v) in t.iter().enumerate() {
                corners[v as usize].push(corner(f, k));
            }
        }
        Corrected {
            outside: inside.iter().filter(|d| !**d).count(),
            original: of(at.original),
            sphere: of(at.sphere),
            current: of(at.current),
            normal: of(at.normal),
            reached: vec![0; n],
            given: mesh.vertices(),
            was: list.iter().map(|&v| [v, v]).collect(),
            place_of,
            ripped,
            near,
            faces,
            corners,
        }
    }

    /// Vertices at the coordinates' origin without a neighbour or a face behind the others, as many as the given surface has more.
    pub fn fill_up(&mut self) {
        let n = self.given;
        for at in [
            &mut self.original,
            &mut self.sphere,
            &mut self.current,
            &mut self.normal,
        ] {
            at.resize(n, [0.0; 4]);
        }
        self.reached.resize(n, 0);
        self.was.resize(n, [0, 0]);
        self.ripped.resize(n, false);
        self.near.resize(n, Vec::new());
        self.corners.resize(n, Vec::new());
    }

    /// A defect's patch built in for good, its vertices where they were moved to; the kept ones it does not reach are ripped.
    pub fn build(&mut self, b: &Bench, p: &Patch, lay: &Lay) {
        let here = |v: u32| b.global[v as usize];
        for (((&g, q), reached), moved) in b
            .global
            .iter()
            .zip(&lay.at)
            .zip(&p.reached)
            .zip(&lay.memory.moved)
        {
            let g = g as usize;
            self.ripped[g] = !reached;
            self.original[g] = *q;
            // (a vertex that was moved stands where it came to in both: observed with -wi)
            if let Some(q) = moved {
                self.current[g] = *q;
            }
        }
        for (&g, &r) in b.global.iter().zip(&lay.memory.reached) {
            self.reached[g as usize] = r;
        }
        for v in p.vertices(b) {
            self.normal[here(v) as usize] = lay.normal[v as usize];
            self.near[here(v) as usize] = p.near[v as usize].iter().map(|&w| here(w)).collect();
        }
        for t in &p.faces {
            let f = self.faces.len();
            self.faces.push(t.map(here));
            for (k, &v) in t.iter().enumerate() {
                self.corners[here(v) as usize].push(corner(f, k));
            }
        }
    }

    /// The positions `at` after FreeSurfer's measures of this surface (`specs/freesurfer-surfio.md` §40): a vertex whose faces' directions
    /// cancel is moved by up to a thousandth of a millimetre on each axis, its neighbours with it in the order of their list, up to five times.
    pub fn settled(&self, mut at: Vec<Four>) -> Vec<Four> {
        let mut left: Vec<usize> = (0..at.len()).filter(|&v| !self.ripped[v]).collect();
        for round in 0..5 {
            left.retain(|&v| {
                let mut n = [0f32; 3];
                for c in &self.corners[v] {
                    let q = self.faces[c.face()].map(|v| &at[v as usize]);
                    let own = at_corner(q, c.place());
                    let l = ((own[0] * own[0] + own[1] * own[1]) + own[2] * own[2]).sqrt();
                    for (n, c) in n.iter_mut().zip(own) {
                        *n += if l > 0.0 { c / l } else { c };
                    }
                }
                let l = ((n[0] * n[0] + n[1] * n[1]) + n[2] * n[2]).sqrt();
                !self.corners[v].is_empty() && (l <= 0.0 || l.is_nan())
            });
            for &v in &left {
                let mut k = 0;
                for u in std::iter::once(v as u32).chain(self.near[v].iter().copied()) {
                    for c in &mut at[u as usize][..3] {
                        *c += shift(round, v as u32, k);
                        k += 1;
                    }
                }
            }
        }
        at
    }

    /// Its vertices in use, its faces and its edges.
    pub fn counts(&self) -> [i64; 3] {
        let (mut v, mut e) = (0, 0);
        for (near, &r) in self.near.iter().zip(&self.ripped) {
            if !r && !near.is_empty() {
                v += 1;
                e += near.len();
            }
        }
        [v, self.faces.len() as i64, e as i64 / 2]
    }

    /// The lines about its edges' lengths and its faces' areas on the original positions. FreeSurfer's has no areas: it takes them for
    /// parts of an area nobody has set (FS-2208).
    pub fn spacing(&self, areas: bool) -> String {
        let (mut sum, mut square, mut count) = (0f64, 0f64, 0f64);
        let (mut low, mut high, mut at) = (1000f64, -1f64, (0, 0));
        for (v, near) in self.near.iter().enumerate() {
            if self.ripped[v] {
                continue;
            }
            for &w in near {
                let (a, b) = (self.original[v], self.original[w as usize]);
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let l = f64::from((d[2] * d[2] + (d[0] * d[0] + d[1] * d[1])).sqrt());
                sum += l;
                square += l * l;
                count += 1.0;
                low = low.min(l);
                if l > high {
                    (high, at) = (l, (v, w));
                }
            }
        }
        let mean = sum / count;
        let spread = (square / count - mean * mean).sqrt();
        let two = |v: f64| text("%2.2f", v);
        let area = if areas {
            self.areas()
        } else {
            "-nan +- -nan (1000.00-->-1.00)".into()
        };
        format!(
            "vertex spacing {} +- {} ({}-->{}) (max @ vno {} --> {})\nface area {area}\n",
            two(mean),
            two(spread),
            two(low),
            two(high),
            at.0,
            at.1
        )
    }

    /// The faces' areas: their mean, their spread, the least and the largest.
    fn areas(&self) -> String {
        let (mut sum, mut square) = (0f64, 0f64);
        let (mut low, mut high) = (1000f64, -1f64);
        for t in &self.faces {
            let [a, b, c] = t.map(|v| self.original[v as usize].map(f64::from));
            let (x, y): ([f64; 3], [f64; 3]) = (
                std::array::from_fn(|k| b[k] - a[k]),
                std::array::from_fn(|k| c[k] - a[k]),
            );
            let n = [
                x[1] * y[2] - x[2] * y[1],
                x[2] * y[0] - x[0] * y[2],
                x[0] * y[1] - x[1] * y[0],
            ];
            let area = ((n[0] * n[0] + n[1] * n[1]) + n[2] * n[2]).sqrt() / 2.0;
            sum += area;
            square += area * area;
            (low, high) = (low.min(area), high.max(area));
        }
        let n = self.faces.len().max(1) as f64;
        let mean = sum / n;
        let two = |v: f64| text("%2.2f", v);
        let spread = (square / n - mean * mean).max(0.0).sqrt();
        format!(
            "{} +- {} ({}-->{})",
            two(mean),
            two(spread),
            two(low),
            two(high)
        )
    }

    /// The vertices no longer used taken out, the others moved up; how many went.
    pub fn renumber(&mut self) -> usize {
        fn retain<T>(list: &mut Vec<T>, ripped: &[bool]) {
            let mut gone = ripped.iter();
            list.retain(|_| !gone.next().copied().unwrap_or(false));
        }
        let mut to = vec![u32::MAX; self.ripped.len()];
        let mut n = 0;
        for (to, r) in to.iter_mut().zip(&self.ripped) {
            if !r {
                *to = n;
                n += 1;
            }
        }
        for t in &mut self.faces {
            *t = t.map(|v| to[v as usize]);
        }
        for w in self.near.iter_mut().flatten() {
            *w = to[*w as usize];
        }
        for p in &mut self.place_of {
            if *p != u32::MAX {
                *p = to[*p as usize];
            }
        }
        let ripped = std::mem::take(&mut self.ripped);
        retain(&mut self.original, &ripped);
        retain(&mut self.sphere, &ripped);
        retain(&mut self.current, &ripped);
        retain(&mut self.normal, &ripped);
        retain(&mut self.reached, &ripped);
        retain(&mut self.was, &ripped);
        retain(&mut self.near, &ripped);
        retain(&mut self.corners, &ripped);
        self.ripped = vec![false; n as usize];
        ripped.len() - n as usize
    }
}
