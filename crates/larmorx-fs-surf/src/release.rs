// SPDX-License-Identifier: Apache-2.0
//! Vertices that were taken out put back.

use crate::shape::Shape;

impl Shape {
    /// Vertex `v` takes part again.
    pub fn release(&mut self, v: usize) {
        if let Some(r) = &mut self.ripped {
            r[v] = false;
        }
    }

    /// The vertices that do not take part, or none.
    pub fn left_out(&self) -> Option<Vec<bool>> {
        self.ripped.clone()
    }

    /// These vertices, and no others, do not take part.
    pub fn leave_out(&mut self, out: Option<Vec<bool>>) {
        self.ripped = out;
    }

    /// Every vertex takes part again.
    pub fn release_all(&mut self) {
        self.ripped = None;
    }

    /// The corners of every face that does not take part are marked as a border.
    pub fn mark_border_of_left_out(&mut self) {
        if let Some(out) = &self.ripped_faces {
            for (f, _) in self.mesh.faces().iter().zip(out).filter(|(_, o)| **o) {
                f.iter().for_each(|&v| self.border[v as usize] = true);
            }
        }
    }

    /// Every face takes part again.
    pub fn release_faces(&mut self) {
        self.ripped_faces = None;
    }
}
