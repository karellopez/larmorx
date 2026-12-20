// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Columns of the vertex records for the loops that read many neighbours (relay 69 of track D,
//! speed; larmorx's own code, no FreeSurfer function): the current positions interleaved and the
//! rip flags, one entry per vertex, so that a neighbour costs one cache line instead of its whole
//! 464-byte record. A loop reads them only while no position or flag changes; the values are the
//! records' bit for bit.

use crate::mris::Mris;

/// The current positions (`x`, `y`, `z`) and the rip flags of every vertex.
pub struct PosRip {
    pub pos: Vec<[f32; 3]>,
    pub rip: Vec<i8>,
}

impl PosRip {
    /// The columns of `mris`'s vertices as they are now.
    pub fn of(mris: &Mris) -> PosRip {
        let vs = mris.vertices.as_deref().unwrap_or(&[]);
        let n = usize::try_from(mris.nvertices).unwrap_or(0).min(vs.len());
        let mut pos = Vec::with_capacity(n);
        let mut rip = Vec::with_capacity(n);
        for v in &vs[..n] {
            pos.push([v.x, v.y, v.z]);
            rip.push(v.ripflag);
        }
        PosRip { pos, rip }
    }
}
