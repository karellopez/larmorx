// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The topology fixer's disks (relay 74 of track D, `mris_topo_fixer`):
//! `mris_topo_fixer/patchdisk.{h,cpp}` (`PatchDisk`): four triangulated disks of 3, 5, 21 and 33
//! vertices that close a cut loop, each with its border ring found once. The faces' corners are the
//! source's tables (`_Alloc`); the vertices have no positions until a patch is knitted (FreeSurfer's
//! memory as it was: zeros here).

use super::classes::Loop;
use super::surface::Surface;

/// `MAX_EXTRA_VERTICES`, `MAX_EXTRA_FACES`.
pub const MAX_EXTRA_VERTICES: i32 = 100;
pub const MAX_EXTRA_FACES: i32 = 150;

/// Patch 0's faces (3 vertices, 1 faces).
const PATCH0: [[i32; 3]; 1] = [[0, 2, 1]];

/// Patch 1's faces (5 vertices, 4 faces).
const PATCH1: [[i32; 3]; 4] = [[0, 2, 1], [0, 3, 2], [0, 4, 3], [0, 1, 4]];

/// Patch 2's faces (21 vertices, 28 faces).
const PATCH2: [[i32; 3]; 28] = [
    [2, 3, 4],
    [5, 0, 6],
    [0, 1, 6],
    [4, 3, 7],
    [11, 9, 10],
    [14, 12, 13],
    [8, 12, 14],
    [15, 9, 11],
    [16, 1, 2],
    [4, 16, 2],
    [17, 5, 6],
    [16, 18, 17],
    [16, 17, 6],
    [16, 6, 1],
    [19, 18, 16],
    [19, 16, 4],
    [19, 4, 7],
    [8, 19, 7],
    [10, 5, 17],
    [17, 18, 20],
    [17, 20, 11],
    [17, 11, 10],
    [20, 18, 19],
    [20, 19, 14],
    [20, 14, 13],
    [19, 8, 14],
    [15, 11, 20],
    [20, 13, 15],
];

/// Patch 3's faces (33 vertices, 52 faces).
const PATCH3: [[i32; 3]; 52] = [
    [12, 0, 1],
    [1, 2, 14],
    [1, 14, 13],
    [1, 13, 12],
    [14, 2, 3],
    [14, 3, 15],
    [14, 15, 16],
    [4, 15, 3],
    [17, 5, 0],
    [17, 0, 12],
    [17, 12, 18],
    [12, 13, 18],
    [16, 15, 19],
    [4, 6, 20],
    [4, 20, 19],
    [4, 19, 15],
    [7, 5, 17],
    [7, 17, 22],
    [7, 22, 21],
    [23, 21, 22],
    [26, 24, 25],
    [20, 6, 8],
    [20, 8, 24],
    [20, 24, 26],
    [9, 7, 21],
    [27, 10, 9],
    [27, 9, 21],
    [27, 21, 23],
    [11, 10, 27],
    [11, 27, 25],
    [11, 25, 24],
    [24, 8, 11],
    [28, 13, 14],
    [16, 28, 14],
    [29, 17, 18],
    [28, 30, 29],
    [28, 29, 18],
    [28, 18, 13],
    [31, 30, 28],
    [31, 28, 16],
    [31, 16, 19],
    [20, 31, 19],
    [22, 17, 29],
    [29, 30, 32],
    [29, 32, 23],
    [29, 23, 22],
    [32, 30, 31],
    [32, 31, 26],
    [32, 26, 25],
    [31, 20, 26],
    [27, 23, 32],
    [32, 25, 27],
];

/// `PatchDisk`.
#[derive(Clone, Debug, Default)]
pub struct PatchDisk {
    pub disk: Surface,
    pub ring: Loop,
    pub init_ring: Loop,
    pub vtrans: Vec<i32>,
    pub ftrans: Vec<i32>,
}

impl PatchDisk {
    /// `PatchDisk(which_patch)` (`Create`): patch 0, 1, 2, or 3 for any other number.
    pub fn new(which_patch: i32) -> PatchDisk {
        let mut p = PatchDisk::default();
        p.alloc(which_patch);
        p.init_ring_of_disk();
        p
    }

    /// `_Alloc(which_patch)`.
    fn alloc(&mut self, which_patch: i32) {
        let (nv, faces): (i32, &[[i32; 3]]) = match which_patch {
            0 => (3, &PATCH0),
            1 => (5, &PATCH1),
            2 => (21, &PATCH2),
            _ => (33, &PATCH3),
        };
        let nf = faces.len() as i32;
        self.disk.expand(nv, nf);
        self.disk.nvertices = nv;
        self.disk.nfaces = nf;
        for (f, v) in self.disk.faces.iter_mut().zip(faces) {
            f.v = *v;
        }
        self.disk.init_surface();
        self.vtrans = vec![0; nv as usize];
        self.ftrans = vec![0; nf as usize];
    }

    /// `_Init()`: the border's vertices (those of the faces' edges with no neighbour) marked 1,
    /// the ring from the first border edge's two corners along marked neighbours (each marked 2
    /// once in the ring); `ring` of the same count (its points set by [`PatchDisk::init`]).
    fn init_ring_of_disk(&mut self) {
        let d = &mut self.disk;
        for v in &mut d.vertices[..d.nvertices as usize] {
            v.marked = 0;
        }
        let (mut first_v1, mut first_v2) = (-1, -1);
        for n in 0..d.nfaces as usize {
            for i in 0..3 {
                if d.faces[n].f[i] == -1 {
                    let a = d.faces[n].v[i];
                    let b = d.faces[n].v[(i + 1) % 3];
                    d.vertices[a as usize].marked = 1;
                    if first_v1 == -1 {
                        first_v1 = a;
                    }
                    d.vertices[b as usize].marked = 1;
                    if first_v2 == -1 {
                        first_v2 = b;
                    }
                }
            }
        }
        self.init_ring.add_point(first_v1);
        d.vertices[first_v1 as usize].marked = 2;
        self.init_ring.add_point(first_v2);
        d.vertices[first_v2 as usize].marked = 2;
        let mut current = first_v2;
        loop {
            let v = &d.vertices[current as usize];
            let next = v.v[..v.vnum as usize]
                .iter()
                .copied()
                .find(|&p| d.vertices[p as usize].marked == 1);
            let Some(p) = next else { break };
            current = p;
            self.init_ring.add_point(p);
            d.vertices[p as usize].marked = 2;
        }
        self.ring.alloc(self.init_ring.npoints);
        self.ring.npoints = self.init_ring.npoints;
    }

    /// `Init()`: the ring's points from the initial ring.
    pub fn init(&mut self) {
        let n = self.ring.npoints as usize;
        self.ring.points[..n].copy_from_slice(&self.init_ring.points[..n]);
    }
}
