// SPDX-License-Identifier: Apache-2.0
//! The corrected surface (`specs/mris_fix_topology.md` §4 step 1): the surface without its defects first, then with one patch after the
//! other built in.

use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::mesh::Corner;
use larmorx_fs_surf::shape::Four;

use super::bench::Bench;
use super::defects::Defect;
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
    /// How many vertices are in no defect: they come first.
    pub outside: usize,
    /// The vertices no longer used.
    pub ripped: Vec<bool>,
    pub near: Vec<Vec<u32>>,
    pub faces: Vec<[u32; 3]>,
    /// The faces around each vertex, in the order they came.
    pub corners: Vec<Vec<Corner>>,
}

/// A face's number and a vertex's place in it as one.
pub(crate) fn corner(f: usize, k: usize) -> Corner {
    Corner((f as u32) << 2 | k as u32)
}

impl Corrected {
    /// The surface without its defects: the vertices outside them first, in their order, then the defects', which have neither
    /// neighbours nor faces yet; those that may not be used again are ripped.
    pub fn new(
        mesh: &Mesh,
        all: &[Defect],
        inside: &[bool],
        original: &[Four],
        sphere: &[Four],
        current: &[Four],
    ) -> Corrected {
        let n = mesh.vertices();
        let mut place_of = vec![u32::MAX; n];
        let outside = (0..n as u32).filter(|&v| !inside[v as usize]);
        let list: Vec<u32> = outside
            .chain(all.iter().flat_map(|d| d.vertices.iter().copied()))
            .collect();
        for (i, &v) in list.iter().enumerate() {
            place_of[v as usize] = i as u32;
        }
        let of = |at: &[Four]| list.iter().map(|&v| at[v as usize]).collect::<Vec<_>>();
        let mut ripped = vec![false; n];
        for d in all {
            for (&v, &kept) in d.vertices.iter().zip(&d.kept) {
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
            original: of(original),
            sphere: of(sphere),
            current: of(current),
            place_of,
            ripped,
            near,
            faces,
            corners,
        }
    }

    /// A defect's patch built in for good, its vertices where they were moved to; the kept ones it does not reach are ripped.
    pub fn build(&mut self, b: &Bench, p: &Patch, at: &[Four]) {
        let here = |v: u32| b.global[v as usize];
        for ((&g, q), reached) in b.global.iter().zip(at).zip(&p.reached) {
            let g = g as usize;
            self.ripped[g] = !reached;
            self.original[g] = *q;
            // (a patch's vertices lie where they were moved to in both: observed with -wi)
            self.current[g] = *q;
        }
        for v in p.vertices(b) {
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

    /// The lines about its edges' lengths and its faces' areas on the original positions.
    pub fn spacing(&self) -> String {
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
        // (the areas are measured in units of an area nobody has set: FreeSurfer's line for every surface)
        format!(
            "vertex spacing {} +- {} ({}-->{}) (max @ vno {} --> {})\nface area -nan +- -nan (1000.00-->-1.00)\n",
            two(mean),
            two(spread),
            two(low),
            two(high),
            at.0,
            at.1
        )
    }

    /// The vertices no longer used taken out, the others moved up; how many went.
    pub fn renumber(&mut self) -> usize {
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
        let mut stays = self.ripped.iter().map(|r| !r);
        self.original.retain(|_| stays.next().unwrap_or(false));
        let mut stays = self.ripped.iter().map(|r| !r);
        self.current.retain(|_| stays.next().unwrap_or(false));
        self.ripped.len() - n as usize
    }
}
