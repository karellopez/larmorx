// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIScomputeMetricProperties` of an ordinary surface, faster (relay 82 of track D; larmorx's own
//! code). Every surface program computes the metric properties, some at every step. FreeSurfer
//! copies the surface into another structure, computes there and copies back; [`crate::mp`] is that
//! way's translation. Here only the positions and the faces are copied, the values are computed from them
//! several faces side by side ([`crate::readfast`]'s), and each record is written once.
//!
//! **The surface ends the same, bit for bit** (`tests/metric_fast.rs` compares whole structures):
//! each value is made by the operations of [`crate::mp`]'s way, in their order. The faces' angles, which
//! that way computes and drops (FS-120), are not computed.
//!
//! **Only an ordinary surface is served**: no ripped vertex or face, every vertex's faces in
//! increasing order and each of them its own, positions of ordinary size, a normal for every vertex, no
//! NaN where FreeSurfer's comparison would tell of one, any status but a plane's. For any other
//! [`run`] changes nothing and says so.

use larmorx_core::thinlist::ThinList;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::fast_approx_atan2f_choice;

use crate::aaa::{
    DistanceFormula, FaceNormCacheEntry, MrisStatus, SurfGlobals, status_distance_formula,
};
use crate::coords::{Io, centre};
use crate::facenorm;
use crate::mp::{
    SphereInfo, bounding_box, orients_as_ellipsoid, romp_partials, romp_total, sphere_area,
    sphere_distance, sphere_info, sqrt64_errno, takes_sphere_area,
};
use crate::mris::{Face, Mris, Vertex, VertexTopology};
use crate::par;
use crate::readfast::{FaceValues, distance, face_values, vertex_values};
use crate::topology::vsize_of;

/// The largest coordinate served, in mm (the products of two edges stay far from the largest
/// `float`).
const FAR: f32 = 1e6;

/// The positions and the faces of a surface.
struct Columns {
    pos: Vec<[f32; 3]>,
    tri: Vec<[i32; 3]>,
    /// Where each vertex's 1-hop distances start in a column of them all.
    near: Vec<u32>,
}

/// The surface's metric properties computed; `false`: nothing done.
pub(crate) fn run(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
) -> Result<bool, Fatal> {
    if sg.metric_by_copy || sg.unitize_normal_face == 0 || sg.fs120_write_face_angles {
        return Ok(false);
    }
    let threads = g.threads;
    let Some(c) = Columns::of(threads, mris) else {
        return Ok(false);
    };
    let Some(vv) = vertex_values(threads, sg, &c.pos, &c.tri) else {
        return Ok(false);
    };
    let formula = status_distance_formula(g, io.out, io.err, mris.status)?;
    sg.metric_at_once += 1;
    // the faces whose original area waits for its first use: computed now, as the copy's load does
    if let Some(d) = mris.faceNormDeferredEntries.as_ref()
        && d[..c.tri.len()].iter().any(|d| d.deferred != 0)
    {
        for fno in 0..c.tri.len() {
            facenorm::get_face_norm(mris, fno);
        }
    }

    let (lo, hi) = bounding_box(c.pos.iter().copied());
    (mris.xlo, mris.ylo, mris.zlo) = (lo[0], lo[1], lo[2]);
    (mris.xhi, mris.yhi, mris.zhi) = (hi[0], hi[1], hi[2]);
    mris.xctr = centre(lo[0], hi[0]);
    mris.yctr = centre(lo[1], hi[1]);
    mris.zctr = centre(lo[2], hi[2]);

    // the vertices: the distances, the normals, the areas
    let spheres: Vec<SphereInfo> = match formula {
        DistanceFormula::Formula0 => Vec::new(),
        DistanceFormula::Formula1 => c.spheres(threads),
    };
    let mut near = vec![0.0f32; *c.near.last().expect("a vertex") as usize];
    c.vertices(threads, mris, &vv.normal, &vv.area, &spheres, &mut near);
    mris.dist_alloced_flags |= 1;
    mris.dist_nsize = mris.nsize;

    // the faces: the areas, the unit normals, which way they point
    let _ = fast_approx_atan2f_choice(g, io.env, io.out);
    let fv = face_values(threads, &c.pos, &c.tri);
    let areas = |f: &dyn Fn(usize, usize) -> f64| -> f64 {
        let sums: Vec<f64> = romp_partials(0, mris.nfaces)
            .iter()
            .map(|&(lo, hi)| f(lo as usize, hi as usize))
            .collect();
        romp_total(0.0, &sums)
    };
    let all = areas(&|lo, hi| fv.area[lo..hi].iter().fold(0.0, |s, &a| f64::from(a) + s));
    mris.total_area = all as f32;
    mris.avg_vertex_area = f64::from(sse::div(mris.total_area, mris.nvertices as f32));
    (mris.neg_area, mris.neg_orig_area) = (0.0, 0.0);
    c.mean_distance(g, &near, mris);
    c.faces(threads, mris, &fv, orients_as_ellipsoid(mris.status));
    if orients_as_ellipsoid(mris.status) {
        let faces = mris.faces.as_deref().expect("checked");
        let cache = mris.faceNormCacheEntries.as_deref().expect("checked");
        // (each term first, as the build adds them: a sum's order of two changes nothing here)
        let sums: Vec<[f64; 3]> = romp_partials(0, mris.nfaces)
            .iter()
            .map(|&(lo, hi)| {
                let mut s = [0.0f64; 3];
                for f in lo as usize..hi as usize {
                    let a = faces[f].area;
                    if a >= 0.0 {
                        s[0] += f64::from(a);
                    } else {
                        s[1] += f64::from(-a);
                        s[2] += f64::from(cache[f].orig_area);
                    }
                }
                s
            })
            .collect();
        let total =
            |k: usize| romp_total(0.0, &sums.iter().map(|s| s[k]).collect::<Vec<_>>()) as f32;
        (mris.total_area, mris.neg_area, mris.neg_orig_area) = (total(0), total(1), total(2));
    }
    if takes_sphere_area(mris.status) {
        mris.total_area = sphere_area(mris.radius);
    }
    Ok(true)
}

impl Columns {
    /// The columns of a surface this is for.
    fn of(threads: usize, mris: &Mris) -> Option<Columns> {
        let n = usize::try_from(mris.nvertices).ok().filter(|&n| n > 0)?;
        let nf = usize::try_from(mris.nfaces)
            .ok()
            .filter(|&n| n > 0 && n < 1 << 29)?;
        let status = mris.status;
        if status == MrisStatus::PLANE
            || !(0..=MrisStatus::PIAL_SURFACE.0).contains(&status.0)
            || !(1..=3).contains(&mris.nsize)
            || mris.radius.is_nan()
        {
            return None;
        }
        let verts: &[Vertex] = mris.vertices.as_ref()?.get(..n)?;
        let tops: &[VertexTopology] = mris.vertices_topology.as_ref()?.get(..n)?;
        let faces: &[Face] = mris.faces.as_ref()?.get(..nf)?;
        mris.dist_storage.as_ref()?.get(..n)?;
        mris.faceNormCacheEntries.as_ref()?.get(..nf)?;
        mris.faceNormDeferredEntries.as_ref()?.get(..nf)?;
        let freed = mris.dist_alloced_flags & 1 != 0;

        let mut tri = vec![[0i32; 3]; nf];
        let ps = par::parts(threads, nf);
        let ok = par::run_parts(&ps, par::cut(&mut tri, &ps), |lo, hi, out| {
            let mut good = true;
            for (o, f) in out.iter_mut().zip(&faces[lo..hi]) {
                *o = f.v;
                good &= f.ripflag == 0 && f.v.iter().all(|&v| (v as u32 as usize) < n);
            }
            good
        });
        if ok.contains(&false) {
            return None;
        }
        let mut pos = vec![[0.0f32; 3]; n];
        let ps = par::parts(threads, n);
        let read = &tri;
        let ok = par::run_parts(&ps, par::cut(&mut pos, &ps), |lo, hi, out| {
            let (mut good, mut some, mut corners) = (true, false, 0usize);
            for ((o, v), (vno, t)) in out
                .iter_mut()
                .zip(&verts[lo..hi])
                .zip((lo..hi).zip(&tops[lo..hi]))
            {
                *o = [v.x, v.y, v.z];
                some |= v.x != 0.0;
                // (a NaN is not at most anything; an infinite sum of the others does no harm)
                good &= o.iter().all(|c| c.abs() <= FAR)
                    && v.ripflag == 0
                    && ![
                        v.whitex, v.whitey, v.whitez, v.pialx, v.pialy, v.pialz, v.wnx, v.wny,
                        v.wnz,
                    ]
                    .iter()
                    .fold(false, |any, x| any | x.is_nan())
                    && (freed || v.dist.is_none())
                    && own_faces(read, t, vno)
                    && lists_fit(t, n);
                corners += usize::from(t.num);
                if !good {
                    break;
                }
            }
            (good, some, corners)
        });
        let corners: usize = ok.iter().map(|r| r.2).sum();
        if !ok.iter().all(|r| r.0) || !ok.iter().any(|r| r.1) || corners != 3 * nf {
            return None;
        }
        let mut near = Vec::with_capacity(n + 1);
        let mut at = 0u32;
        near.push(0);
        for t in tops {
            at = at.checked_add(t.vnum as u32)?;
            near.push(at);
        }
        Some(Columns { pos, tri, near })
    }

    fn spheres(&self, threads: usize) -> Vec<SphereInfo> {
        let mut out = Vec::with_capacity(self.pos.len());
        par::extend(
            threads,
            &mut out,
            self.pos.len(),
            || (),
            |(), v| sphere_info(false, self.pos[v]),
        );
        out
    }

    /// Each vertex's distances to its neighbours in use (`spheres`: the sphere's formula), its normal,
    /// its area, its original area where it has none yet; the distances to its 1-hop neighbours into
    /// `near` too.
    fn vertices(
        &self,
        threads: usize,
        mris: &mut Mris,
        normal: &[[f32; 4]],
        area: &[f32],
        spheres: &[SphereInfo],
        near: &mut [f32],
    ) {
        let n = self.pos.len();
        let ps = par::parts(threads, n);
        let Mris {
            vertices,
            vertices_topology,
            dist_storage,
            ..
        } = mris;
        let tops = &vertices_topology.as_deref().expect("checked")[..n];
        let ends: Vec<(usize, usize)> = ps
            .iter()
            .map(|&(lo, hi)| (self.near[lo] as usize, self.near[hi] as usize))
            .collect();
        let items: Vec<_> = par::cut(&mut vertices.as_mut().expect("checked")[..n], &ps)
            .into_iter()
            .zip(par::cut(
                &mut dist_storage.as_mut().expect("checked")[..n],
                &ps,
            ))
            .zip(par::cut(near, &ends))
            .collect();
        par::run_parts(&ps, items, |lo, _, ((verts, slots), mut near)| {
            for (k, (v, slot)) in verts.iter_mut().zip(slots).enumerate() {
                let vno = lo + k;
                let t = &tops[vno];
                let size = vsize_of(t);
                // the vertex's own room for its distances (`MRISfreeDistsButNotOrig`,
                // `mrisStealDistStore`, `mrisSetDist`)
                let mut d: ThinList<f32> =
                    v.dist.take().or_else(|| slot.take()).unwrap_or_default();
                *slot = None;
                d.resize(size as usize, 0.0);
                let list = &t.v.as_deref().expect("checked")[..t.vtotal as usize];
                let p = self.pos[vno];
                if spheres.is_empty() {
                    distances(&self.pos, p, list, &mut d);
                } else {
                    let own = &spheres[vno];
                    for (o, &w) in d.iter_mut().zip(list) {
                        *o = sphere_distance(own, &spheres[w as usize]);
                    }
                }
                let (mine, rest) = std::mem::take(&mut near).split_at_mut(t.vnum as usize);
                mine.copy_from_slice(&d[..mine.len()]);
                near = rest;
                v.dist = Some(d);
                v.dist_capacity = size;
                let [x, y, z, share] = normal[vno];
                (v.nx, v.ny, v.nz) = (x, y, z);
                v.area = area[vno];
                if v.origarea < 0.0 {
                    v.origarea = share;
                }
            }
        });
    }

    /// Each face's area and unit normal; with `orient`, both negated where the normal points to
    /// the origin's side (`mrisOrientEllipsoid`).
    fn faces(&self, threads: usize, mris: &mut Mris, fv: &FaceValues, orient: bool) {
        let nf = self.tri.len();
        let ps = par::parts(threads, nf);
        let items: Vec<_> = par::cut(&mut mris.faces.as_mut().expect("checked")[..nf], &ps)
            .into_iter()
            .zip(par::cut(
                &mut mris.faceNormCacheEntries.as_mut().expect("checked")[..nf],
                &ps,
            ))
            .collect();
        par::run_parts(&ps, items, |lo, _, (faces, cache)| {
            for (k, (f, e)) in faces.iter_mut().zip(cache).enumerate() {
                let (mut a, mut n) = (fv.area[lo + k], fv.cache[lo + k]);
                if orient {
                    let p = self.tri[lo + k].map(|v| self.pos[v as usize]);
                    let c = |k: usize| (p[0][k] + p[1][k]) + p[2][k];
                    if (c(0) * n.nx + c(1) * n.ny) + c(2) * n.nz < 0.0 {
                        a = -a;
                        (n.nx, n.ny, n.nz) = (-n.nx, -n.ny, -n.nz);
                    }
                }
                f.area = a;
                *e = FaceNormCacheEntry {
                    orig_area: e.orig_area,
                    ..n
                };
            }
        });
    }

    /// `MRIScomputeAvgInterVertexDist` from the 1-hop distances, summed range by range.
    fn mean_distance(&self, g: &mut Globals, near: &[f32], mris: &mut Mris) {
        let parts: Vec<(f64, f64, f64)> = romp_partials(0, mris.nvertices)
            .iter()
            .map(|&(lo, hi)| {
                let d = &near[self.near[lo as usize] as usize..self.near[hi as usize] as usize];
                let (mut sum, mut sum2) = (0.0f64, 0.0f64);
                for &d in d {
                    let d = f64::from(d);
                    sum += d;
                    sum2 += d * d;
                }
                (sum, sum2, d.len() as f64)
            })
            .collect();
        let total = |f: fn(&(f64, f64, f64)) -> f64| {
            romp_total(0.0, &parts.iter().map(f).collect::<Vec<_>>())
        };
        let (sum, sum2, n) = (total(|p| p.0), total(|p| p.1), total(|p| p.2));
        let avg = sse::div64(sum, n);
        let arg = sse::div64(
            sse::mul64(n, sse::sub64(sse::div64(sum2, n), sse::mul64(avg, avg))),
            sse::sub64(n, 1.0),
        );
        mris.avg_vertex_dist = avg;
        mris.std_vertex_dist = sqrt64_errno(&mut g.errno, arg);
    }
}

/// Whether a vertex's list of faces is in increasing order, each face having the vertex at the
/// corner the list says.
#[inline]
fn own_faces(tri: &[[i32; 3]], t: &VertexTopology, vno: usize) -> bool {
    let num = usize::from(t.num);
    let (Some(f), Some(c)) = (t.f.as_deref(), t.n.as_deref()) else {
        return false;
    };
    let (Some(f), Some(c)) = (f.get(..num), c.get(..num)) else {
        return false;
    };
    let mut last = -1i32;
    let mut good = num > 0;
    for (&f, &c) in f.iter().zip(c) {
        good &= f > last
            && tri
                .get(f as u32 as usize)
                .is_some_and(|t| t.get(usize::from(c)) == Some(&(vno as i32)));
        last = f;
    }
    good
}

/// Whether a vertex has neighbours in use, all of them vertices, and those of 1 hop among them.
#[inline]
fn lists_fit(t: &VertexTopology, n: usize) -> bool {
    t.vnum > 0
        && t.vtotal >= t.vnum
        && t.v
            .as_deref()
            .and_then(|v| v.get(..t.vtotal as usize))
            .is_some_and(|v| {
                v.iter()
                    .fold(true, |good, &w| good & ((w as u32 as usize) < n))
            })
}

/// The straight distances from `p` to the vertices of `list`, a few at a time.
#[inline(always)]
fn distances(pos: &[[f32; 3]], p: [f32; 3], list: &[i32], out: &mut [f32]) {
    const AT_ONCE: usize = 8;
    for (part, out) in list.chunks(AT_ONCE).zip(out.chunks_mut(AT_ONCE)) {
        let mut q = [[0.0f32; AT_ONCE]; 3];
        for (i, &w) in part.iter().enumerate() {
            let [x, y, z] = pos[w as usize];
            (q[0][i], q[1][i], q[2][i]) = (x, y, z);
        }
        let mut d = [0.0f32; AT_ONCE];
        for i in 0..AT_ONCE {
            d[i] = distance(p, [q[0][i], q[1][i], q[2][i]]);
        }
        out[..part.len()].copy_from_slice(&d[..part.len()]);
    }
}
