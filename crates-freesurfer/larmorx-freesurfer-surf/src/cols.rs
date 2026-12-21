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

    /// [`PosRip::of`] filled by parts of the vertices on `threads` threads (relay 74 of track D,
    /// the surface read's normals): the same columns.
    pub fn of_threads(mris: &Mris, threads: usize) -> PosRip {
        let vs = mris.vertices.as_deref().unwrap_or(&[]);
        let n = usize::try_from(mris.nvertices).unwrap_or(0).min(vs.len());
        let mut pos = vec![[0.0f32; 3]; n];
        let mut rip = vec![0i8; n];
        let ps = crate::par::parts(threads, n);
        let items: Vec<(&mut [[f32; 3]], &mut [i8])> = crate::par::cut(&mut pos, &ps)
            .into_iter()
            .zip(crate::par::cut(&mut rip, &ps))
            .collect();
        crate::par::run_parts(&ps, items, |lo, hi, (p, r)| {
            for (k, v) in vs[lo..hi].iter().enumerate() {
                p[k] = [v.x, v.y, v.z];
                r[k] = v.ripflag;
            }
        });
        PosRip { pos, rip }
    }
}

/// Every vertex's first `vnum` neighbours (its 1-hop list) in one array (relay 73 of track D,
/// speed): the lists one after another in vertex order, read straight through by the loops that
/// visit every vertex's neighbours, instead of one allocation per vertex. A loop reads it only
/// while no 1-hop list changes; the values are the lists' own.
#[derive(Debug)]
pub struct Ring {
    /// Where each vertex's list starts in `nbr` (`n + 1` entries).
    pub off: Vec<u32>,
    /// The lists.
    pub nbr: Vec<i32>,
}

impl Ring {
    /// The 1-hop lists of `mris` as they are now; `None` when a vertex's `vnum` passes its list
    /// (or the list is missing), where the loops' own reads would fail as they do without it.
    pub fn of(mris: &Mris) -> Option<Ring> {
        let n = usize::try_from(mris.nvertices).unwrap_or(0);
        let tops = mris.vertices_topology.as_deref().unwrap_or(&[]);
        if tops.len() < n {
            return None;
        }
        let mut off = Vec::with_capacity(n + 1);
        let mut nbr = Vec::with_capacity(6 * n);
        off.push(0u32);
        for t in &tops[..n] {
            let k = usize::try_from(t.vnum).unwrap_or(0);
            if k > 0 {
                let l = t.v.as_deref()?;
                nbr.extend_from_slice(l.get(..k)?);
            }
            off.push(u32::try_from(nbr.len()).ok()?);
        }
        Some(Ring { off, nbr })
    }

    /// Vertex `vno`'s 1-hop list.
    #[inline]
    #[must_use]
    pub fn list(&self, vno: usize) -> &[i32] {
        &self.nbr[self.off[vno] as usize..self.off[vno + 1] as usize]
    }
}
