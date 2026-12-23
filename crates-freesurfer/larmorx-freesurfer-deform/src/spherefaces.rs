// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The face of the sphere a point falls in, found fast (relay 6 of track G, speed, for
//! [`crate::thickness`]; larmorx's own arrangement of `utils/mrishash.cpp`'s
//! `MHTfindClosestFaceGeneric` with a projection into the face): [`Finder`].
//!
//! FreeSurfer looks through the voxels around the point, first the 8 nearest, then the 27 around its
//! own, then shells, for the face whose centroid is closest among those the point projects into,
//! and stops once the closest found is as near as what it has looked at surely covers. Here the
//! faces of a voxel lie side by side with their centroids, everything of a face that does not depend
//! on the point is worked out once, and the face of the last search is tried first, so the others
//! need only be nearer to be looked at. A search that would go past the 27 voxels, two faces equally
//! near, a face without area or a table out of the ordinary are left to the table itself: the answers
//! are its own.

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_surf::mht::{Mht, TABLE_CENTER, triangle_voxels};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::par;

/// More voxels than this in the box around the sphere: no finder.
const MAX_CELLS: usize = 1 << 26;
/// The table's voxels along an axis.
const TABLE: i32 = 2 * TABLE_CENTER;
/// `MinDistSq`'s start.
const FAR_SQ: f64 = 1e6;
/// The widest voxels the stopping rule here is right for (the searches' own limits are 4 mm and
/// more).
const WIDEST: f32 = 4.0;

type D3 = [f64; 3];

/// What `face_barycentric_coords` works out of a face alone.
#[derive(Clone, Copy, Debug, Default)]
struct Flat {
    v0: D3,
    e1: D3,
    e2: D3,
    x3: f64,
    y3: f64,
    y23: f64,
    x32: f64,
    y31: f64,
    x13: f64,
    /// 0 for a face left to the general function.
    det: f64,
    /// Its centroid, as the table keeps it.
    c: [f32; 3],
}

#[inline]
fn less(a: D3, b: D3) -> D3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn dot(a: D3, b: D3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The squared distance from a centroid to `p`.
#[inline]
fn away(c: [f32; 3], p: D3) -> f64 {
    let d = less(c.map(f64::from), p);
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

impl Flat {
    /// `project_point_to_plane`'s and `face_barycentric_coords`' first halves.
    fn of(v: [D3; 3]) -> Flat {
        let small = |x: f64| x.is_nan() || x.abs() < 1e-15;
        let mut e1 = less(v[1], v[0]);
        let n1 = dot(e1, e1).sqrt();
        let mut e2 = less(v[2], v[0]);
        let n2 = dot(e2, e2).sqrt();
        if small(n1) || small(n2) {
            return Flat::default();
        }
        e1 = e1.map(|x| x / n1);
        e2 = e2.map(|x| x / n2);
        let d = dot(e1, e2);
        for k in 0..3 {
            e2[k] -= e1[k] * d;
        }
        let n = dot(e2, e2).sqrt();
        if small(n) {
            return Flat::default();
        }
        e2 = e2.map(|x| x / n);
        let [x1, x2, x3] = v.map(|p| dot(p, e1));
        let [y1, y2, y3] = v.map(|p| dot(p, e2));
        let det = (x1 - x3) * (y2 - y3) - (y1 - y3) * (x2 - x3);
        if small(det) {
            return Flat::default();
        }
        Flat {
            v0: v[0],
            e1,
            e2,
            x3,
            y3,
            y23: y2 - y3,
            x32: x3 - x2,
            y31: y3 - y1,
            x13: x1 - x3,
            det,
            c: [0.0; 3],
        }
    }

    /// The barycentric coordinates of the projection of `p`, and whether it falls in the face
    /// (`face_barycentric_coords` at least 0).
    #[inline]
    fn weights(&self, p: D3) -> (bool, D3) {
        let q = less(p, self.v0);
        let (d1, d2) = (dot(self.e1, q), dot(self.e2, q));
        let r: D3 = std::array::from_fn(|k| (self.e2[k] * d2 + self.e1[k] * d1) + self.v0[k]);
        let (x, y) = (dot(r, self.e1) - self.x3, dot(r, self.e2) - self.y3);
        let l1 = (self.x32 * y + self.y23 * x) / self.det;
        let l2 = (self.y31 * x + self.x13 * y) / self.det;
        let l3 = (1.0 - l1) - l2;
        let out = |l: f64| {
            let one = 1.0 - l;
            let d = (if l < one { l } else { one }) as f32;
            d < 0.0 && d.abs() >= f32::EPSILON
        };
        (!(out(l1) || out(l2) || out(l3)), [l1, l2, l3])
    }
}

/// A face listed in a voxel, with its centroid.
#[derive(Clone, Copy, Debug, Default)]
struct Entry {
    c: [f32; 3],
    fno: u32,
}

/// The faces of a surface at one set of positions by voxel, and their own numbers.
#[derive(Debug)]
pub(crate) struct Finder {
    res: f64,
    lo: [i32; 3],
    dims: [usize; 3],
    off: Vec<u32>,
    list: Vec<Entry>,
    flat: Vec<Flat>,
}

/// One search: the closest so far.
struct Best {
    fno: u32,
    sq: f64,
    /// It is listed in a voxel looked at (the face tried first may not be).
    seen: bool,
    /// Faces the point does not project into, met before.
    failed: [u32; 8],
    n: usize,
}

const NONE: u32 = u32::MAX;

impl Finder {
    /// The unripped faces of `mris` at the positions `sphere` (by vertex), as `mht` lists them;
    /// `None` when the table is left alone.
    pub(crate) fn of(
        g: &Globals,
        mris: &Mris,
        mht: &Mht,
        sphere: &(impl Fn(usize) -> [f32; 3] + Sync),
    ) -> Option<Finder> {
        let res = mht.vres();
        // (a NaN is refused too)
        if !(res > 1e-3 && res <= WIDEST) {
            return None;
        }
        let nf = usize::try_from(mris.nfaces).ok()?;
        let faces = mris.faces.as_deref()?.get(..nf)?;
        let ps = par::parts(g.threads, nf);
        type Voxels = Vec<(u32, [i32; 3])>;
        let own: Vec<Globals> = ps.iter().map(|_| g.clone()).collect();
        let done = par::run_parts(&ps, own, |a, b, mut g| -> Option<(Voxels, Vec<Flat>)> {
            let mut sink = std::io::sink();
            let mut vox = Vec::new();
            let mut flat = Vec::with_capacity(b - a);
            for (k, face) in faces[a..b].iter().enumerate() {
                let p = face.v.map(|v| sphere(v as usize));
                if p.iter().flatten().any(|x| !x.is_finite()) {
                    return None;
                }
                let d = p.map(|p| p.map(f64::from));
                flat.push(Flat::of(d));
                if face.ripflag != 0 {
                    continue;
                }
                let l: Result<Vec<[i32; 3]>, Fatal> = triangle_voxels(&mut g, &mut sink, res, d);
                for v in l.ok()? {
                    if v.iter().any(|x| !(1..TABLE - 1).contains(x)) {
                        return None;
                    }
                    vox.push(((a + k) as u32, v));
                }
            }
            Some((vox, flat))
        });
        let mut parts = Vec::new();
        let mut flat = Vec::with_capacity(nf);
        for d in done {
            let (v, f) = d?;
            parts.push(v);
            flat.extend(f);
        }
        let all = || parts.iter().flatten();
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        for (_, v) in all() {
            for k in 0..3 {
                lo[k] = lo[k].min(v[k]);
                hi[k] = hi[k].max(v[k]);
            }
        }
        if lo[0] > hi[0] {
            return None;
        }
        // (a border of empty voxels: no search meets the box's end)
        let lo = lo.map(|x| x - 2);
        let dims: [usize; 3] = std::array::from_fn(|k| (hi[k] + 3 - lo[k]) as usize);
        let cells = dims[0].checked_mul(dims[1])?.checked_mul(dims[2])?;
        if cells > MAX_CELLS {
            return None;
        }
        let at = |v: &[i32; 3]| {
            let c: [usize; 3] = std::array::from_fn(|k| (v[k] - lo[k]) as usize);
            (c[0] * dims[1] + c[1]) * dims[2] + c[2]
        };
        let mut off = vec![0u32; cells + 1];
        for (_, v) in all() {
            off[at(v) + 1] += 1;
        }
        for i in 0..cells {
            off[i + 1] += off[i];
        }
        let mut list = vec![Entry::default(); off[cells] as usize];
        // (the parts' faces in the order of their numbers, as the table lists them)
        for (f, v) in all() {
            let i = at(v);
            let c = mht.f[*f as usize];
            list[off[i] as usize] = Entry {
                c: [c.cx, c.cy, c.cz],
                fno: *f,
            };
            off[i] += 1;
        }
        for i in (1..=cells).rev() {
            off[i] = off[i - 1];
        }
        off[0] = 0;
        for (f, c) in flat.iter_mut().zip(&mht.f) {
            f.c = [c.cx, c.cy, c.cz];
        }
        Some(Finder {
            res: f64::from(res),
            lo,
            dims,
            off,
            list,
            flat,
        })
    }

    /// The barycentric coordinates of `p` in the face `fno`, and what `face_barycentric_coords`
    /// returns made to its sign (0 or more: inside); `None` for a face left to it.
    #[inline]
    pub(crate) fn weights(&self, fno: i32, p: [f32; 3]) -> Option<(bool, D3)> {
        let f = &self.flat[fno as usize];
        (f.det != 0.0).then(|| f.weights(p.map(f64::from)))
    }

    /// The face the table's search gives for `p` when that is settled within the 27 voxels around
    /// it; `hint`: a face to try first (-1: none).
    #[inline]
    pub(crate) fn find(&self, p: [f32; 3], hint: i32) -> Option<i32> {
        let p = p.map(f64::from);
        let mut c = [0usize; 3];
        let mut near = [0usize; 3];
        for k in 0..3 {
            let vol = p[k] / self.res + f64::from(TABLE_CENTER);
            // (a NaN is refused too)
            if !(vol > 0.0 && vol < f64::from(TABLE)) {
                return None;
            }
            let v = vol as i32;
            let i = v - self.lo[k];
            if i < 1 || i as usize + 1 >= self.dims[k] {
                return None;
            }
            c[k] = i as usize;
            // (the voxel before or its own is the first of the two)
            near[k] = if vol - f64::from(v) <= 0.5 {
                c[k] - 1
            } else {
                c[k]
            };
        }
        if hint >= 0
            && let Some(answer) = self.search(p, c, near, hint as u32)
        {
            return answer;
        }
        self.search(p, c, near, NONE).flatten()
    }

    /// The search with a face tried first; `None` when that face is the best but listed in none of
    /// the voxels looked at (the search is then made without it), `Some(None)` when the table must
    /// answer.
    fn search(&self, p: D3, c: [usize; 3], near: [usize; 3], hint: u32) -> Option<Option<i32>> {
        let mut b = Best {
            fno: hint,
            sq: FAR_SQ,
            seen: false,
            failed: [NONE; 8],
            n: 0,
        };
        if hint != NONE {
            let f = &self.flat[hint as usize];
            if f.det == 0.0 || !f.weights(p).0 {
                return None;
            }
            b.sq = away(f.c, p);
        }
        // the 8 nearest voxels
        for x in near[0]..=near[0] + 1 {
            for y in near[1]..=near[1] + 1 {
                if !self.scan(p, x, y, near[2], near[2] + 1, &mut b) {
                    return Some(None);
                }
            }
        }
        if b.fno != NONE && b.sq.sqrt() <= 0.5 * self.res {
            return if b.seen {
                Some(Some(b.fno as i32))
            } else {
                None
            };
        }
        // then the others around its own (those looked at give the same answers again)
        for x in c[0] - 1..=c[0] + 1 {
            for y in c[1] - 1..=c[1] + 1 {
                if !self.scan(p, x, y, c[2] - 1, c[2] + 1, &mut b) {
                    return Some(None);
                }
            }
        }
        if b.fno != NONE && b.sq.sqrt() <= self.res {
            return if b.seen {
                Some(Some(b.fno as i32))
            } else {
                None
            };
        }
        Some(None)
    }

    /// The faces of the voxels `z0..=z1` of a column; `false` when two are equally near or one is
    /// left to the general function.
    #[inline]
    fn scan(&self, p: D3, x: usize, y: usize, z0: usize, z1: usize, b: &mut Best) -> bool {
        let row = (x * self.dims[1] + y) * self.dims[2];
        let (from, to) = (self.off[row + z0] as usize, self.off[row + z1 + 1] as usize);
        for e in &self.list[from..to] {
            let sq = away(e.c, p);
            if sq > b.sq {
                continue;
            }
            if e.fno == b.fno {
                b.seen = true;
                continue;
            }
            if b.failed[..b.n].contains(&e.fno) {
                continue;
            }
            let f = &self.flat[e.fno as usize];
            if f.det == 0.0 {
                return false;
            }
            if !f.weights(p).0 {
                if b.n < b.failed.len() {
                    b.failed[b.n] = e.fno;
                    b.n += 1;
                }
                continue;
            }
            if sq == b.sq {
                return false;
            }
            (b.fno, b.sq, b.seen) = (e.fno, sq, true);
        }
        true
    }
}
