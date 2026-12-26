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

    /// Every vertex takes part again.
    pub fn release_all(&mut self) {
        self.ripped = None;
    }
}
