// SPDX-License-Identifier: Apache-2.0
//! The links across a quadrangle (`specs/freesurfer-surfio.md` §144.2): a file of quadrangles is read as pairs of triangles,
//! and the edge that parts a pair joins two vertices that are no neighbours in the file.

use std::sync::Arc;

use larmorx_fs_core::mri::geom::DIAG_SHOW;
use larmorx_fs_core::process::{DIAG_VERBOSE, Process};

use crate::rings::Rings;
use crate::shape::Shape;

/// Whether a quadrangle is parted between its second and its fourth vertex, by the numbers of its first two (§4).
pub(crate) fn parted_across(p: &mut Process, a: u32, b: u32) -> bool {
    p.nint((1.9 * f64::from(a)).sqrt() + (3.5 * f64::from(b)).sqrt()) % 2 == 0
}

impl Shape {
    /// `MRISremoveTriangleLinks` of a surface of quadrangles: the edge that parts each pair of faces is no link any more; the
    /// lists of the other neighbours stay as they are but for it.
    pub fn remove_triangle_links(&mut self, p: &mut Process) {
        if p.gdiag & DIAG_SHOW != 0 && p.gdiag & DIAG_VERBOSE != 0 {
            p.put_out(b"removing non-quadrangular links.\n");
        }
        let mut gone: Vec<[u32; 2]> = Vec::new();
        for (f, &[a, b, c]) in self.mesh.faces().iter().enumerate().step_by(2) {
            if self.is_face_ripped(f) {
                continue;
            }
            let pair = if parted_across(p, a, b) {
                [b, c]
            } else {
                [a, c]
            };
            gone.push(pair);
            gone.push([pair[1], pair[0]]);
        }
        self.mesh = Arc::new(self.mesh.without_links(&gone));
        let rings = Arc::make_mut(&mut self.rings);
        for [v, w] in gone {
            rings.remove_link(v as usize, w);
        }
        self.forget_distances();
    }
}

impl Rings {
    /// `mrisRemoveVertexLink(v, w)`: `w` taken from the first ring of `v`, the neighbours in use after it one place down.
    fn remove_link(&mut self, v: usize, w: u32) {
        let at = self.start[v] as usize;
        let near = usize::from(self.count[v][0]);
        let Some(k) = self.items[at..at + near].iter().position(|&x| x == w) else {
            return;
        };
        let used = usize::from(self.used[v]).saturating_sub(1).min(2);
        let end = usize::from(self.count[v][used]).max(near);
        self.items.copy_within(at + k + 1..at + end, at + k);
        self.count[v][0] -= 1;
        if used > 0 {
            self.count[v][used] -= 1;
        }
    }
}
