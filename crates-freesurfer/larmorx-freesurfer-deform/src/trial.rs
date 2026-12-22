// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The errors along a line, without the surface (relay 79 of track C; speed, for `mris_register`):
//! `mrisLineMinimize` asks for the error at about eight steps along the gradient, each time moving
//! the surface, projecting it onto its sphere, computing every metric property (normals, angles,
//! areas, distances) and putting it back. The error of a registration needs only the faces' areas
//! and the distances between neighbours, so [`Mesh`] keeps what does not change during an
//! integration (the faces, the neighbours with their original distances, the curvatures) in
//! compact arrays and [`Mesh::sse_at`] computes the moved positions, those areas and distances and
//! the error's terms from them: the same operations in the same order as
//! [`crate::linemin::sse_as_though_gradient_applied`], the same bits, the surface untouched.
//!
//! It serves a parameterized sphere whose error has the area, distance, spring and correlation
//! terms of one field only ([`Mesh::of`] gives none otherwise), and it gives no answer (`None`: the
//! caller moves the surface then) where the full computation would do more than compute: a face
//! without an area, a vertex whose normal vanishes (FreeSurfer moves it at random), a position at
//! the origin, a value that is not a number.
//!
//! It also remembers the error of the surface as it stands ([`Known`]), which FreeSurfer computes
//! three times a step.
//!
//! Threads: the positions, areas, distances and samples are computed on the run's threads; every
//! sum is made in FreeSurfer's order (its reproducible ranges, or one after the other), so the
//! result is the same at any thread count.

use larmorx_core::math::{acos, exp_glibc, log_glibc};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::utils::fast_approx_atan2f_choice;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mp::{romp_partials, romp_total};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::mrisp_make::Sampler;
use larmorx_freesurfer_surf::{facenorm, par};

use crate::corr::DEFAULT_STD;
use crate::parms::{INTEGRATE_LINE_MINIMIZE, IntegrationParms};

/// An area (square millimetres) below which a face's corners are looked at one by one.
const SMALL_AREA: f32 = 1e-6;

/// The errors of the surface as it stands: the whole (`MRIScomputeSSE`), the distances' and the
/// correlation's own sums.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    pub sse: f64,
    pub dist: f64,
    pub corr: f64,
}

/// What an integration's errors are computed from.
pub struct Mesh {
    /// Each unripped face's corners and number, in the faces' order; the original areas.
    faces: Vec<[u32; 3]>,
    orig_area: Vec<f32>,
    /// The ranges of [`Mesh::faces`] that are FreeSurfer's ranges of the faces.
    face_ranges: Vec<(i32, i32)>,
    /// Each vertex's unripped neighbours (none for a ripped vertex) with their original distances.
    off: Vec<u32>,
    nbr: Vec<(u32, f32)>,
    rip: Vec<bool>,
    curv: Vec<f32>,
    /// The room of a computation: the positions with their lengths, the faces' areas, a value per
    /// vertex.
    pos: Vec<[f32; 4]>,
    area: Vec<f32>,
    value: Vec<f64>,
    /// `None` when the surface has changed since.
    pub known: Option<Known>,
}

impl std::fmt::Debug for Mesh {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Mesh({} faces)", self.faces.len())
    }
}

/// The surface has moved: its known errors are gone.
pub fn forget(parms: &mut IntegrationParms) {
    if let Some(m) = parms.mesh.as_mut() {
        m.known = None;
    }
}

/// `DZERO(d)`.
fn dzero(d: f64) -> bool {
    d.abs() < 1e-15
}

impl Mesh {
    /// The mesh of a surface about to be integrated with `parms`; `None` where the errors need
    /// more than it holds.
    pub fn of(g: &mut Globals, io: &Io, mris: &mut Mris, parms: &IntegrationParms) -> Option<Mesh> {
        let others = [
            parms.l_nldist,
            parms.l_tspring,
            parms.l_curv,
            parms.l_sphere,
            parms.l_lap,
            parms.l_pcorr,
            parms.l_nlspring,
        ];
        if mris.status != MrisStatus::PARAMETERIZED_SPHERE
            || mris.patch != 0
            || mris.noscale != 0
            || parms.projection != 3
            || parms.integration_type != INTEGRATE_LINE_MINIMIZE
            || others.iter().any(|&w| w != 0.0)
            || parms.flags & crate::corr::IP_USE_MULTIFRAMES != 0
            || parms.vsmoothness.is_some()
            || parms.geometry_error.is_some()
            || parms.external_sse.is_some()
            || parms.abs_norm != 0
            || (!fzero(f64::from(parms.l_corr)) && parms.mrisp_template.is_none())
            || io.env.get("FREESURFER_logSSE").is_some()
            || io.env.get("FS_FASTER_MP").is_some()
            || io
                .env
                .get("FREESURFER_OLD_MRIScomputeMetricProperties")
                .is_some()
            || g.gdiag & larmorx_freesurfer_core::diag::DIAG_SHOW != 0
                && larmorx_freesurfer_core::diag::verbose_on(g)
        {
            return None;
        }
        let nv = usize::try_from(mris.nvertices).ok()?;
        let nf = usize::try_from(mris.nfaces).ok()?;
        let rip: Vec<bool> = (0..nv).map(|v| mris.vertex(v).ripflag != 0).collect();
        let mut faces = Vec::with_capacity(nf);
        let mut orig_area = Vec::with_capacity(nf);
        let mut face_ranges = Vec::new();
        for (lo, hi) in romp_partials(0, mris.nfaces) {
            let first = faces.len() as i32;
            for fno in lo as usize..hi as usize {
                if mris.face(fno).ripflag != 0 {
                    continue;
                }
                orig_area.push(facenorm::get_face_norm(mris, fno).orig_area);
                let v = mris.face(fno).v;
                faces.push([
                    u32::try_from(v[0]).ok()?,
                    u32::try_from(v[1]).ok()?,
                    u32::try_from(v[2]).ok()?,
                ]);
            }
            face_ranges.push((first, faces.len() as i32));
        }
        let mut off = Vec::with_capacity(nv + 1);
        let mut nbr = Vec::with_capacity(6 * nv + 12);
        off.push(0u32);
        for vno in 0..nv {
            let (v, vt) = (mris.vertex(vno), mris.topology(vno));
            if vt.vtotal != vt.vnum {
                return None;
            }
            if !rip[vno] {
                let n = usize::try_from(vt.vtotal).ok()?;
                let list = vt.v.as_deref().unwrap_or(&[]).get(..n)?;
                let orig = v.dist_orig.as_deref();
                for (k, &j) in list.iter().enumerate() {
                    let j = usize::try_from(j).ok()?;
                    if rip[j] {
                        continue;
                    }
                    let o = match orig {
                        Some(o) => *o.get(k)?,
                        None => return None,
                    };
                    // (a distance never found is left out, one of 0 tells of itself)
                    if !(o < 1_000_000.0) || dzero(f64::from(o)) {
                        return None;
                    }
                    nbr.push((j as u32, o));
                }
            }
            off.push(u32::try_from(nbr.len()).ok()?);
        }
        let curv = (0..nv).map(|v| mris.vertex(v).curv).collect();
        Some(Mesh {
            area: vec![0.0; faces.len()],
            pos: vec![[0.0; 4]; nv],
            value: vec![0.0; nv],
            faces,
            orig_area,
            face_ranges,
            off,
            nbr,
            rip,
            curv,
            known: None,
        })
    }

    /// The error with every vertex moved by `dt` times its gradient and projected
    /// (`MRIScomputeSSE_asThoughGradientApplied`); `None` where the surface must be moved.
    pub fn sse_at(
        &mut self,
        g: &mut Globals,
        sg: &SurfGlobals,
        io: &mut Io,
        mris: &Mris,
        parms: &IntegrationParms,
        dt: f64,
    ) -> Result<Option<f64>, Fatal> {
        let r = mris.radius;
        let ok = self.place(g.threads, mris, |v| {
            let t = |x: f32, d: f32| (f64::from(d) * dt + f64::from(x)) as f32;
            let p = [t(v.x, v.dx), t(v.y, v.dy), t(v.z, v.dz)].map(f64::from);
            let dist = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            let d = if dist.abs() < f64::from(f32::EPSILON) {
                0.0
            } else {
                1.0 - r / dist
            };
            p.map(|c| (c - c * d) as f32)
        });
        if !ok {
            return Ok(None);
        }
        Ok(self.sse(g, sg, io, mris, parms)?.map(|k| k.sse))
    }

    /// The errors of the surface as it stands, its metric properties computed since it moved.
    pub fn sse_here(
        &mut self,
        g: &mut Globals,
        sg: &SurfGlobals,
        io: &mut Io,
        mris: &Mris,
        parms: &IntegrationParms,
    ) -> Result<Option<Known>, Fatal> {
        if !self.place(g.threads, mris, |v| [v.x, v.y, v.z]) {
            return Ok(None);
        }
        self.sse(g, sg, io, mris, parms)
    }

    /// The positions `at` gives (a ripped vertex's own) with their lengths; `false` when one has
    /// no length or is not a number.
    fn place(
        &mut self,
        threads: usize,
        mris: &Mris,
        at: impl Fn(&larmorx_freesurfer_surf::mris::Vertex) -> [f32; 3] + Sync,
    ) -> bool {
        let n = self.pos.len();
        let ps = par::parts(threads.max(1), n);
        let verts = &mris.vertices.as_deref().unwrap_or(&[])[..n];
        let rip = &self.rip;
        par::run_parts(&ps, par::cut(&mut self.pos, &ps), |lo, hi, out| {
            let mut ok = true;
            for ((o, v), &rip) in out.iter_mut().zip(&verts[lo..hi]).zip(&rip[lo..hi]) {
                let [x, y, z] = if rip { [v.x, v.y, v.z] } else { at(v) };
                let p = [x, y, z].map(f64::from);
                let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt() as f32;
                ok &= rip || len >= f32::EPSILON;
                *o = [x, y, z, len];
            }
            ok
        })
        .into_iter()
        .all(|ok| ok)
    }

    /// The errors at [`Mesh::pos`].
    fn sse(
        &mut self,
        g: &mut Globals,
        sg: &SurfGlobals,
        io: &mut Io,
        mris: &Mris,
        parms: &IntegrationParms,
    ) -> Result<Option<Known>, Fatal> {
        let threads = g.threads.max(1);
        if !self.areas(threads, sg, mris) {
            return Ok(None);
        }
        // `orig_area / total_area` in `float`: a parameterized sphere's total is the sphere's
        let total = sphere_area(mris.radius);
        let scale_f = mris.orig_area / total;
        let scale = f64::from(scale_f);
        let w = |x: f32| f64::from(x);
        let (mut area, mut neg) = (0.0f64, 0.0f64);
        if !fzero(w(parms.l_angle)) || !fzero(w(parms.l_area)) || !fzero(w(parms.l_parea)) {
            for (&a, &o) in self.area.iter().zip(&self.orig_area) {
                let delta = scale * f64::from(a) - f64::from(o);
                let sq = delta * delta;
                if a < 0.0 {
                    neg += sq;
                }
                area += sq;
            }
        }
        let nonlinear = if fzero(w(parms.l_nlarea)) {
            0.0
        } else {
            self.nonlinear_area(threads, scale, sg.neg_area_k)
        };
        let spring = !dzero(w(parms.l_spring));
        let dist = if dzero(w(parms.l_dist)) && !spring {
            0.0
        } else {
            self.distances(threads, f64::from(scale_f.sqrt()), spring)
        };
        let mut springs = 0.0f64;
        if spring {
            for (&v, &rip) in self.value.iter().zip(&self.rip) {
                if !rip {
                    springs += scale * v;
                }
            }
        }
        let dist = if dzero(w(parms.l_dist)) { 0.0 } else { dist };
        let corr = if fzero(w(parms.l_corr)) {
            0.0
        } else {
            match self.correlation(g, io, mris, parms)? {
                Some(c) => c,
                None => return Ok(None),
            }
        };
        // `SSE_TERMS`' order; the terms left out are 0
        let mut sse = 0.0f64;
        for t in [
            w(parms.l_parea) * area,
            w(parms.l_area) * neg,
            w(parms.l_nlarea) * nonlinear,
            w(parms.l_dist) * dist,
            w(parms.l_spring) * springs,
            w(parms.l_corr) * corr,
        ] {
            sse += t;
        }
        Ok((area.is_finite() && !sse.is_nan()).then_some(Known { sse, dist, corr }))
    }

    /// Each face's area, negative where it points inwards; `false` where the full computation
    /// would do more: a face without an area, a vertex whose normal vanishes.
    fn areas(&mut self, threads: usize, sg: &SurfGlobals, mris: &Mris) -> bool {
        let ps = par::parts(threads, self.faces.len());
        let (faces, pos) = (&self.faces, &self.pos);
        let found = par::run_parts(&ps, par::cut(&mut self.area, &ps), |lo, hi, out| {
            let mut ok = true;
            let mut look: Vec<u32> = Vec::new();
            for (o, f) in out.iter_mut().zip(&faces[lo..hi]) {
                let [p0, p1, p2] = f.map(|v| pos[v as usize]);
                let a = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                let b = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                let n = [
                    b[2] * a[1] - a[2] * b[1],
                    a[2] * b[0] - a[0] * b[2],
                    a[0] * b[1] - a[1] * b[0],
                ];
                let len = (n[2] * n[2] + (n[0] * n[0] + n[1] * n[1])).sqrt();
                let s = if len < f32::EPSILON { 1.0 } else { 1.0 / len };
                let c = |k: usize| (p0[k] + p1[k]) + p2[k];
                let dot = c(0) * (n[0] * s) + c(1) * (n[1] * s) + c(2) * (n[2] * s);
                let area = len * 0.5;
                *o = if dot < 0.0 { -area } else { area };
                // (false for a NaN too)
                ok &= area > 0.0;
                if !(dot > 0.0 && area >= SMALL_AREA) {
                    look.extend(f);
                }
            }
            (ok, look)
        });
        let mut look: Vec<u32> = Vec::new();
        for (ok, l) in found {
            if !ok {
                return false;
            }
            look.extend(l);
        }
        look.sort_unstable();
        look.dedup();
        look.iter()
            .all(|&v| self.rip[v as usize] || has_normal(sg, mris, v as usize, &self.pos))
    }

    /// `mrisComputeNonlinearAreaSSE` ([`crate::areaterms::nonlinear_area_sse`]) of the areas.
    fn nonlinear_area(&self, threads: usize, scale: f64, k: f64) -> f64 {
        let m = crate::areaterms::max_neg_ratio(k);
        let partials = par::map_ranges(threads, &self.face_ranges, &self.area, |area, lo, hi| {
            let mut sse = 0.0f64;
            for &a in &area[lo..hi] {
                let x = scale * f64::from(a);
                let x = if -m < x { x } else { -m };
                let ratio = if m < x { m } else { x };
                let e = exp_glibc(k * ratio);
                sse += log_glibc(1.0 + e) / k - ratio;
            }
            sse
        });
        romp_total(0.0, &partials)
    }

    /// `mrisComputeDistanceError` of the distances at the positions (the sphere's: the angle
    /// between two vertices times the first's radius); with `spring` each vertex's sum of the
    /// squares of its distances (`float`) in [`Mesh::value`].
    fn distances(&mut self, threads: usize, dist_scale: f64, spring: bool) -> f64 {
        let n = self.pos.len();
        let ranges = romp_partials(0, n as i32);
        let (pos, off, nbr, rip) = (&self.pos, &self.off, &self.nbr, &self.rip);
        let near = f64::from(0.99f32);
        let one = |vno: usize, squares: &mut f64| -> f64 {
            let [x, y, z, len] = pos[vno];
            let inv = 1.0 / len;
            let nrm = [x * inv, y * inv, z * inv].map(f64::from);
            let mut v_sse = 0.0f64;
            for &(j, orig) in &nbr[off[vno] as usize..off[vno + 1] as usize] {
                let [x2, y2, z2, len2] = pos[j as usize];
                let dot = ((nrm[0] * f64::from(x2) + nrm[1] * f64::from(y2))
                    + f64::from(z2) * nrm[2]) as f32;
                let norm = if dot.abs() > len2 { dot.abs() } else { len2 };
                let c = f64::from(dot / norm);
                let angle = if c < near {
                    acos(c) as f32
                } else {
                    (2.0 * (1.0 - c)).sqrt() as f32
                };
                let d = angle.abs() * len;
                let delta = dist_scale * f64::from(d) - f64::from(orig);
                v_sse += delta * delta;
                if spring {
                    *squares += f64::from(d * d);
                }
            }
            v_sse
        };
        // each range's own part of the vertices' values
        let ps: Vec<(usize, usize)> = ranges
            .iter()
            .map(|&(lo, hi)| (lo as usize, hi as usize))
            .collect();
        let nt = if n < par::MIN_PARALLEL { 1 } else { threads };
        let groups: Vec<(usize, usize)> = (0..nt.min(ps.len()).max(1))
            .map(|k| {
                let t = nt.min(ps.len()).max(1);
                (k * ps.len() / t, (k + 1) * ps.len() / t)
            })
            .collect();
        let bounds: Vec<(usize, usize)> = groups
            .iter()
            .map(|&(a, b)| {
                if a < b {
                    (ps[a].0, ps[b - 1].1)
                } else {
                    (0, 0)
                }
            })
            .collect();
        let views = par::cut(&mut self.value, &bounds);
        let items: Vec<_> = groups.iter().copied().zip(views).collect();
        let sums = par::run_parts(&bounds, items, |lo, _, ((a, b), value)| {
            let mut sums = Vec::with_capacity(b - a);
            for &(from, to) in &ps[a..b] {
                let mut sum = 0.0f64;
                for vno in from..to {
                    if rip[vno] {
                        continue;
                    }
                    let mut squares = 0.0f64;
                    sum += one(vno, &mut squares);
                    if spring {
                        value[vno - lo] = squares;
                    }
                }
                sums.push(sum);
            }
            sums
        });
        let sums: Vec<f64> = sums.into_iter().flatten().collect();
        romp_total(0.0, &sums)
    }

    /// `mrisComputeCorrelationError` ([`crate::corr::correlation_error`]) at the positions; `None`
    /// for a vertex without an angle.
    fn correlation(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        mris: &Mris,
        parms: &IntegrationParms,
    ) -> Result<Option<f64>, Fatal> {
        let atan2f = fast_approx_atan2f_choice(g, io.env, io.out);
        let Some(map) = &parms.mrisp_template else {
            return Ok(None);
        };
        let what = "mrisComputeCorrelationError";
        let s = Sampler::new(g, io, what, &map.0, parms.frame_no, true, atan2f)?;
        let radius = mris.radius as f32;
        let ps = par::parts(g.threads.max(1), self.pos.len());
        let (pos, rip, curv) = (&self.pos, &self.rip, &self.curv);
        let ok = par::run_parts(&ps, par::cut(&mut self.value, &ps), |lo, hi, out| {
            for (o, vno) in out.iter_mut().zip(lo..hi) {
                if rip[vno] {
                    continue;
                }
                let [x, y, z, _] = pos[vno];
                let Ok((target, var)) = s.function_vals(radius, [x, y, z]) else {
                    return false;
                };
                let mut std = var.sqrt();
                if fzero(std) {
                    std = DEFAULT_STD;
                }
                let delta = (f64::from(curv[vno]) - target) / std;
                *o = delta * delta;
            }
            true
        });
        if ok.contains(&false) {
            return Ok(None);
        }
        let mut sse = 0.0f64;
        for (&v, &rip) in self.value.iter().zip(&self.rip) {
            if !rip {
                sse += v;
            }
        }
        Ok(Some(sse))
    }
}

/// `4 pi radius^2` in `double`, as `float` (a parameterized sphere's `total_area`).
fn sphere_area(radius: f64) -> f32 {
    (((std::f64::consts::PI * radius) * radius) * 4.0) as f32
}

/// Whether a vertex's normal (`MRIScomputeNormals`: the sum over its unripped faces of the cross
/// products of the two edges at it, each made unit length, the product too with
/// `UnitizeNormalFace`) has a length; `false` for a NaN too.
fn has_normal(sg: &SurfGlobals, mris: &Mris, vno: usize, pos: &[[f32; 4]]) -> bool {
    let unit = |v: [f32; 3]| {
        let d = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if d > 0.0 { v.map(|c| c / d) } else { v }
    };
    let vt = mris.topology(vno);
    let (Some(fl), Some(nl)) = (vt.f.as_deref(), vt.n.as_deref()) else {
        return vt.num == 0;
    };
    let mut sum = [0.0f32; 3];
    let mut count = 0;
    for (&f, &corner) in fl.iter().zip(nl).take(usize::from(vt.num)) {
        let face = mris.face(usize::try_from(f).expect("a face number"));
        if face.ripflag != 0 {
            continue;
        }
        count += 1;
        let c = usize::from(corner);
        let at = |k: usize| pos[usize::try_from(face.v[k]).expect("a face's vertex")];
        let (p0, p1, p2) = (at((c + 2) % 3), at((c + 1) % 3), at(c));
        let a = unit([p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]]);
        let b = unit([p1[0] - p2[0], p1[1] - p2[1], p1[2] - p2[2]]);
        let mut n = [
            a[1] * b[2] - b[1] * a[2],
            b[0] * a[2] - a[0] * b[2],
            a[0] * b[1] - b[0] * a[1],
        ];
        if sg.unitize_normal_face != 0 {
            n = unit(n);
        }
        for (s, n) in sum.iter_mut().zip(n) {
            *s += n;
        }
    }
    count == 0 || (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt() > 0.0
}
