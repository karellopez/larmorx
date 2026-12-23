// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A surface's lists in an order that follows its place in space (relay 79 of track D, speed;
//! larmorx's own code, no FreeSurfer function): [`Layout`].
//!
//! After FreeSurfer's remeshing the vertices' and faces' numbers say nothing of where they are: a
//! vertex's neighbours are tens of thousands of numbers, and as many records, away. The surface
//! placement's loops read every vertex's neighbours, and the faces near it, at every step; here the
//! vertices are taken in the order of a space-filling curve and the faces in that of their first
//! corner, so what one vertex reads, the next one has just read. Each vertex's own lists keep
//! FreeSurfer's order, which decides the bits of the sums over them, and whatever is summed over
//! the vertices is still summed in the order of their numbers.

use larmorx_freesurfer_surf::cols::Ring;
use larmorx_freesurfer_surf::mris::Mris;

/// The surface's lists by place: a vertex's or face's *place* is its rank along the curve. They do
/// not change while a surface is positioned.
#[derive(Debug)]
pub struct Layout {
    /// Each place's vertex, and each vertex's place.
    pub vno: Vec<u32>,
    pub at: Vec<u32>,
    /// Each vertex's 1-hop neighbours (`vnum`) and all its neighbours in use (`vtotal`), by place.
    pub ring: Ring,
    pub all: Ring,
    /// Each vertex's faces (`face_off[i]..face_off[i + 1]` of `faces`), by the faces' places.
    face_off: Vec<u32>,
    faces: Vec<u32>,
    /// Each face's corners, by place, in its own order, and whether it is ripped.
    pub corners: Vec<[u32; 3]>,
    pub face_rip: Vec<bool>,
    /// Each face's place.
    pub face_at: Vec<u32>,
}

/// A coordinate's 10 bits spread to every third.
fn spread(x: u32) -> u64 {
    let mut x = u64::from(x & 0x3ff);
    x = (x | x << 16) & 0x0300_00ff;
    x = (x | x << 8) & 0x0300_f00f;
    x = (x | x << 4) & 0x030c_30c3;
    (x | x << 2) & 0x0924_9249
}

impl Layout {
    /// The lists of `mris`, placed by its current positions; `None` when a list is missing,
    /// shorter than its count or points outside the surface.
    pub fn of(mris: &Mris) -> Option<Layout> {
        let n = usize::try_from(mris.nvertices).ok()?;
        let nf = usize::try_from(mris.nfaces).ok()?;
        let (vs, ts, fs) = (
            mris.vertices.as_deref()?.get(..n)?,
            mris.vertices_topology.as_deref()?.get(..n)?,
            mris.faces.as_deref()?.get(..nf)?,
        );
        // (cells of 1 mm, 512 mm to each side)
        let cell = |x: f32| (x.clamp(-511.0, 511.0) + 512.0) as u32;
        let mut keys: Vec<u64> = vs
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let k = spread(cell(v.x)) | spread(cell(v.y)) << 1 | spread(cell(v.z)) << 2;
                k << 32 | i as u64
            })
            .collect();
        keys.sort_unstable();
        let vno: Vec<u32> = keys.iter().map(|&k| k as u32).collect();
        let mut at = vec![0u32; n];
        for (i, &v) in vno.iter().enumerate() {
            at[v as usize] = i as u32;
        }
        let place = |v: i32| usize::try_from(v).ok().and_then(|v| at.get(v)).copied();
        let mut keys: Vec<(u32, u32)> = Vec::with_capacity(nf);
        for (i, f) in fs.iter().enumerate() {
            let c = [place(f.v[0])?, place(f.v[1])?, place(f.v[2])?];
            keys.push((c[0].min(c[1]).min(c[2]), i as u32));
        }
        keys.sort_unstable();
        let mut face_at = vec![0u32; nf];
        let mut corners = Vec::with_capacity(nf);
        let mut face_rip = Vec::with_capacity(nf);
        for (i, &(_, f)) in keys.iter().enumerate() {
            face_at[f as usize] = i as u32;
            let f = &fs[f as usize];
            corners.push([place(f.v[0])?, place(f.v[1])?, place(f.v[2])?]);
            face_rip.push(f.ripflag != 0);
        }
        let empty = || Ring {
            off: Vec::with_capacity(n + 1),
            nbr: Vec::new(),
        };
        let (mut ring, mut all) = (empty(), empty());
        let mut face_off = Vec::with_capacity(n + 1);
        let mut faces = Vec::with_capacity(3 * nf);
        ring.off.push(0);
        all.off.push(0);
        face_off.push(0u32);
        for &v in &vno {
            let t = &ts[v as usize];
            for (r, k) in [(&mut ring, t.vnum), (&mut all, t.vtotal)] {
                let k = usize::try_from(k).unwrap_or(0);
                if k > 0 {
                    for &u in t.v.as_deref()?.get(..k)? {
                        r.nbr.push(place(u)? as i32);
                    }
                }
                r.off.push(u32::try_from(r.nbr.len()).ok()?);
            }
            let k = usize::from(t.num);
            if k > 0 {
                for &f in t.f.as_deref()?.get(..k)? {
                    faces.push(*face_at.get(usize::try_from(f).ok()?)?);
                }
            }
            face_off.push(u32::try_from(faces.len()).ok()?);
        }
        Some(Layout {
            vno,
            at,
            ring,
            all,
            face_off,
            faces,
            corners,
            face_rip,
            face_at,
        })
    }

    /// The count of vertices.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.vno.len()
    }

    /// Whether the surface has no vertex.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.vno.is_empty()
    }

    /// The faces of the vertex at place `i`.
    #[inline]
    #[must_use]
    pub fn faces_of(&self, i: usize) -> &[u32] {
        &self.faces[self.face_off[i] as usize..self.face_off[i + 1] as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::spread;

    #[test]
    fn spread_takes_every_third_bit() {
        assert_eq!(spread(1), 1);
        assert_eq!(spread(2), 8);
        assert_eq!(spread(0x3ff), 0x0924_9249);
    }
}
