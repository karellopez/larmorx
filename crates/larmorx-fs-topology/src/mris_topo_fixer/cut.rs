// SPDX-License-Identifier: Apache-2.0
//! A piece of surface cut open along a loop of faces, and each side of the cut closed by a disk (`specs/mris_topo_fixer.md` §4). The four
//! disks' triangles were read off surfaces the official program wrote.

use larmorx_fs_core::Process;
use larmorx_fs_surf::mesh::Corner;

use super::cloth::{Cloth, NONE, corner};

/// A disk: how many vertices it has, its triangles, and the vertices around it.
struct Disk {
    vertices: usize,
    faces: &'static [[u32; 3]],
    ring: &'static [u32],
}

const DISKS: [Disk; 4] = [
    Disk {
        vertices: 3,
        faces: &[[0, 2, 1]],
        ring: &[0, 2, 1],
    },
    Disk {
        vertices: 5,
        faces: &[[0, 2, 1], [0, 3, 2], [0, 4, 3], [0, 1, 4]],
        ring: &[2, 1, 4, 3],
    },
    Disk {
        vertices: 21,
        #[rustfmt::skip]
        faces: &[
            [2, 3, 4], [5, 0, 6], [0, 1, 6], [4, 3, 7], [11, 9, 10], [14, 12, 13], [8, 12, 14], [15, 9, 11], [16, 1, 2], [4, 16, 2],
            [17, 5, 6], [16, 18, 17], [16, 17, 6], [16, 6, 1], [19, 18, 16], [19, 16, 4], [19, 4, 7], [8, 19, 7], [10, 5, 17], [17, 18, 20],
            [17, 20, 11], [17, 11, 10], [20, 18, 19], [20, 19, 14], [20, 14, 13], [19, 8, 14], [15, 11, 20], [20, 13, 15],
        ],
        ring: &[2, 3, 7, 8, 12, 13, 15, 9, 10, 5, 0, 1],
    },
    Disk {
        vertices: 33,
        #[rustfmt::skip]
        faces: &[
            [12, 0, 1], [1, 2, 14], [1, 14, 13], [1, 13, 12], [14, 2, 3], [14, 3, 15], [14, 15, 16], [4, 15, 3], [17, 5, 0], [17, 0, 12],
            [17, 12, 18], [12, 13, 18], [16, 15, 19], [4, 6, 20], [4, 20, 19], [4, 19, 15], [7, 5, 17], [7, 17, 22], [7, 22, 21], [23, 21, 22],
            [26, 24, 25], [20, 6, 8], [20, 8, 24], [20, 24, 26], [9, 7, 21], [27, 10, 9], [27, 9, 21], [27, 21, 23], [11, 10, 27], [11, 27, 25],
            [11, 25, 24], [24, 8, 11], [28, 13, 14], [16, 28, 14], [29, 17, 18], [28, 30, 29], [28, 29, 18], [28, 18, 13], [31, 30, 28],
            [31, 28, 16], [31, 16, 19], [20, 31, 19], [22, 17, 29], [29, 30, 32], [29, 32, 23], [29, 23, 22], [32, 30, 31], [32, 31, 26],
            [32, 26, 25], [31, 20, 26], [27, 23, 32], [32, 25, 27],
        ],
        ring: &[0, 1, 2, 3, 4, 6, 8, 11, 10, 9, 7, 5],
    },
];

/// The disk for a loop of `n` faces.
fn disk_for(n: usize, small: bool) -> &'static Disk {
    let steps = if small { [40, 80, 120] } else { [10, 14, 20] };
    &DISKS[steps.iter().filter(|s| n >= **s).count()]
}

/// A point on the edge from `a` to `b`, a third of the way.
fn third(a: &[f64; 3], b: &[f64; 3]) -> [f64; 3] {
    const NEAR: f64 = 2.0 / 3.0;
    std::array::from_fn(|k| NEAR * a[k] + (1.0 - NEAR) * b[k])
}

/// The cut being made.
struct Cut {
    c: Cloth,
    /// 1: a point of the cut's sides, 2 once it is in a ring, 4: a disk's vertex.
    mark: Vec<u8>,
    /// The points on the loop's edges: whose edge, to whom, and the point near the first.
    points: Vec<[u32; 3]>,
}

impl Cut {
    /// The point near `a` on its edge to `b`, made where there is none yet.
    fn point(&mut self, a: u32, b: u32) -> u32 {
        if let Some(p) = self.points.iter().find(|p| p[0] == a && p[1] == b) {
            return p[2];
        }
        let at = third(&self.c.at[a as usize], &self.c.at[b as usize]);
        let new = self.add(at, 1);
        self.c.near[new as usize].push(a);
        self.points.push([a, b, new]);
        new
    }

    fn add(&mut self, at: [f64; 3], mark: u8) -> u32 {
        self.c.at.push(at);
        self.c.own.push(Vec::with_capacity(6));
        self.c.near.push(Vec::with_capacity(6));
        self.mark.push(mark);
        self.c.at.len() as u32 - 1
    }

    fn link(&mut self, a: u32, b: u32) {
        self.c.near[a as usize].push(b);
        self.c.near[b as usize].push(a);
    }

    fn face(&mut self, t: [u32; 3]) -> usize {
        self.c.faces.push(t);
        self.c.faces.len() - 1
    }

    fn hold(&mut self, v: u32, face: usize, place: usize) {
        self.c.own[v as usize].push(corner(face, place));
    }

    fn moved(&mut self, v: u32, from: usize, to: Corner) {
        if let Some(c) = self.c.own[v as usize].iter_mut().find(|c| c.face() == from) {
            *c = to;
        }
    }

    /// One of the loop's faces cut in three; its four points.
    fn open(&mut self, f: usize, inside: &[bool]) -> Option<[u32; 4]> {
        let t = self.c.faces[f];
        let k = (0..3).find(|&k| {
            let (b, c) = (t[k], t[(k + 1) % 3]);
            let own = self.c.own[b as usize].iter().map(|q| q.face());
            let mut beside = own.filter(|&g| g != f && self.c.faces[g].contains(&c));
            // (a face that is cut already is one of the loop's, whatever is left of it)
            beside
                .next()
                .is_none_or(|g| g >= inside.len() || !inside[g])
        })?;
        Some([t[(k + 2) % 3], t[k], t[(k + 1) % 3], k as u32])
    }

    /// The points of one side of the cut one after the other, from two of them.
    fn ring(&mut self, first: [u32; 2]) -> Vec<u32> {
        let mut ring = first.to_vec();
        first.iter().for_each(|&v| self.mark[v as usize] = 2);
        let mut at = first[1];
        while let Some(&next) =
            (self.c.near[at as usize].iter()).find(|&&w| self.mark[w as usize] == 1)
        {
            self.mark[next as usize] = 2;
            ring.push(next);
            at = next;
        }
        ring
    }

    /// A side closed by a disk.
    fn knit(&mut self, ring: &[u32], disk: &Disk) {
        let mut middle = [0f64; 3];
        for &v in ring {
            (0..3).for_each(|k| middle[k] += self.c.at[v as usize][k]);
        }
        let middle = middle.map(|c| c / ring.len() as f64);
        let base = self.c.at.len() as u32;
        let (own, near) = super::cloth::lists(disk.vertices, disk.faces);
        let first = self.c.faces.len();
        for (own, near) in own.into_iter().zip(near) {
            let v = self.add(middle, 4) as usize;
            self.c.own[v].extend(own.iter().map(|c| corner(first + c.face(), c.place())));
            self.c.near[v].extend(near.iter().map(|w| base + w));
        }
        for t in disk.faces {
            self.c.faces.push(t.map(|v| base + v));
        }
        let (l, r) = (ring.len(), disk.ring.len());
        let of = |j: usize| base + disk.ring[j % r];
        let (mut i, mut j) = (0, 0);
        while i < l || j < r {
            let (li, lj) = (l as i64, r as i64);
            let along_disk = i >= l || {
                let (i, j) = (i as i64, j as i64);
                (j as usize) < r && (lj * i - li * (j + 1)).abs() < (lj * (i + 1) - li * j).abs()
            };
            let t = if along_disk {
                j += 1;
                [of(j), of(j - 1), ring[i % l]]
            } else {
                i += 1;
                [of(j), ring[i - 1], ring[i % l]]
            };
            let f = self.face(t);
            for (k, &v) in t.iter().enumerate() {
                self.hold(v, f, k);
            }
            self.link(t[0], t[2]);
        }
    }

    /// The disks' surroundings smoothed: 150 times seven tenths of a vertex and three of its neighbours' middle.
    fn smooth(&mut self) {
        for _ in 0..2 {
            let marked: Vec<usize> = (0..self.mark.len())
                .filter(|&v| self.mark[v] == 4)
                .collect();
            for v in marked {
                for k in 0..self.c.near[v].len() {
                    self.mark[self.c.near[v][k] as usize] = 4;
                }
            }
        }
        let list: Vec<usize> = (0..self.mark.len())
            .filter(|&v| self.mark[v] == 4 && self.c.near[v].len() == self.c.own[v].len())
            .collect();
        const PART: f64 = 0.3;
        let mut next = vec![[0f64; 3]; list.len()];
        for _ in 0..150 {
            for (to, &v) in next.iter_mut().zip(&list) {
                let mut sum = [0f64; 3];
                for &w in &self.c.near[v] {
                    (0..3).for_each(|k| sum[k] += self.c.at[w as usize][k]);
                }
                let n = self.c.near[v].len() as f64;
                *to = std::array::from_fn(|k| (1.0 - PART) * self.c.at[v][k] + PART * sum[k] / n);
            }
            for (&v, q) in list.iter().zip(&next) {
                self.c.at[v] = *q;
            }
        }
    }
}

/// `cloth` cut open along a loop of its faces; nothing where the loop does not split it as it should (FreeSurfer says `e`).
pub(crate) fn along(p: &mut Process, cloth: &Cloth, list: &[u32], small: bool) -> Option<Cloth> {
    let mut inside = vec![false; cloth.faces.len()];
    list.iter().for_each(|&f| inside[f as usize] = true);
    let mut cut = Cut {
        c: cloth.clone(),
        mark: vec![0; cloth.at.len()],
        points: Vec::with_capacity(2 * list.len()),
    };
    // which way each face of the loop is cut, before any is
    let ways: Vec<[u32; 4]> = list
        .iter()
        .filter_map(|&f| cut.open(f as usize, &inside))
        .collect();
    let mut sides = Vec::with_capacity(2);
    let mut replaced = Vec::with_capacity(4 * list.len());
    for (&f, &[a, b, c, k]) in list.iter().zip(&ways) {
        let f = f as usize;
        let k = k as usize;
        let p1 = cut.point(a, b);
        let p2 = cut.point(a, c);
        let p3 = cut.point(b, a);
        let p4 = cut.point(c, a);
        if sides.is_empty() {
            sides = vec![[p2, p1], [p3, p4]];
        }
        cut.link(p1, p2);
        cut.link(p3, p4);
        cut.link(p3, c);
        let _ = k;
        cut.c.faces[f] = [a, p1, p2];
        let g = cut.face([b, c, p3]);
        let h = cut.face([c, p4, p3]);
        cut.moved(a, f, corner(f, 0));
        cut.moved(b, f, corner(g, 0));
        cut.moved(c, f, corner(g, 1));
        cut.hold(c, h, 0);
        cut.hold(p1, f, 1);
        cut.hold(p2, f, 2);
        cut.hold(p3, g, 2);
        cut.hold(p3, h, 2);
        cut.hold(p4, h, 1);
        replaced.extend([[a, b, p1], [a, c, p2], [b, a, p3], [c, a, p4]]);
    }
    for [v, was, is] in replaced {
        if let Some(w) = cut.c.near[v as usize].iter_mut().find(|w| **w == was) {
            *w = is;
        }
    }
    let disk = disk_for(list.len(), small);
    for side in sides {
        let ring = cut.ring(side);
        if ring.len() != list.len() {
            p.put_out(b"e");
        }
        cut.knit(&ring, disk);
    }
    cut.smooth();
    let _ = NONE;
    Some(Cloth::new(cut.c.at, cut.c.faces))
}
