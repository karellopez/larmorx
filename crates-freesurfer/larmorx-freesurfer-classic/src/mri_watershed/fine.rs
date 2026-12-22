// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The last template deformation (`mri_watershed/mri_watershed.cpp`): `MRISComputeLocalValues`
//! (8889-9337), `estimateNRG`, `computeGradient`, `computeCOG` (9350-9508), `generateFinalMRI`
//! (9510-9675), `MRISFineSegmentation` (9679-10351), `MRISgoToClosestDarkestPoint` (10354-10538).
//!
//! Each vertex gets its own values of the fluid and the grey matter (from the steepest edge along
//! its normal, or the global ones), averaged over its neighbours and kept on the sphere; the
//! surface is fitted with them, then drawn to the darkest point within 1 mm.
//!
//! `MRISFineSegmentation`'s last ten iterations towards the image's gradient never run: they are
//! asked for in the pass that ends the loop (`graditer = 1`), so that branch is not here.
//! Without `-atlas` the template's fields have weight 0 in the forces: the surface's curvatures,
//! which FreeSurfer computes at every pass for them, are not computed here (the same positions).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::ORIGINAL_VERTICES;
use larmorx_freesurfer_surf::{mp, mp_slow, nbhd, positions, props5, props6, props10, valfilter};
use larmorx_freesurfer_volume::sample::ByteSampler;

use super::fit::{Layers, Motion, layers, move_vertices, pass, samples, tanhf};
use super::geom::{
    NORMAL_PROBLEM, Nbrs, Tension, ToVox, cvt, find_normal, map as par_map, mean, normals, nverts,
    positions as pos_of,
};
use super::main::{Run, copy_new, error};
use super::template::{for_face_points, io, peel_brain};
use super::types::MriVariables;
use super::validate::{Field, distance, distance_to_cog, scale_fields, validation_surface_shape};

/// `MRIsampleVolume(orig, x, y, z, &val)` of the byte input.
struct Sampler<'a> {
    fast: ByteSampler<'a>,
    mri: &'a Mri,
}

impl<'a> Sampler<'a> {
    fn new(mri: &'a Mri) -> Sampler<'a> {
        Sampler {
            fast: ByteSampler::new(mri).expect("a byte volume"),
            mri,
        }
    }

    /// The trilinear sample (the outside value for a point that is no number or 1e9 away).
    #[inline(always)]
    fn at(&self, p: [f64; 3]) -> f64 {
        self.fast
            .try_sample(self.mri, p[0], p[1], p[2], 0)
            .unwrap_or(self.mri.outside_val)
    }

    /// `MRIsampleVolumeDerivativeScale(mri, x, y, z, dx, dy, dz, &mag, 1)`: the samples at 0.25 to
    /// 2 voxels each way, weighted by `w` (`exp(-d d / 2)`).
    fn derivative(&self, p: [f64; 3], d: [f64; 3], w: &[f64; 8]) -> f64 {
        let dims = [self.mri.vg.width, self.mri.vg.height, self.mri.vg.depth];
        let p: [f64; 3] = std::array::from_fn(|i| {
            let v = if p[i] >= f64::from(dims[i]) {
                f64::from(dims[i]) - 1.0
            } else {
                p[i]
            };
            if v < 0.0 { 0.0 } else { v }
        });
        let (mut ktotal, mut len, mut vp, mut vm) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for (n, &k) in w.iter().enumerate() {
            let dist = 0.25 * (n + 1) as f64;
            ktotal += k;
            len += dist;
            vp += k * self.at(std::array::from_fn(|i| p[i] + dist * d[i]));
            vm += k * self.at(std::array::from_fn(|i| p[i] - dist * d[i]));
        }
        vm /= ktotal;
        vp /= ktotal;
        len /= ktotal;
        (vp - vm) / (2.0 * len)
    }
}

/// The edge [`compute_local_values`] finds along a vertex's normal: the values outside and
/// inside it and its distance from the vertex.
type Edge = (f64, f64, f32);

/// `MRISComputeLocalValues(MRI_var)`: each vertex's fluid and grey matter values (`x`, `z` of the
/// sphere's vertices), their standard deviations (`odx`, `odz`) and the transition between them
/// (`y`): from the steepest edge within 10 mm along the normal that rises inwards from under the
/// fluid's bound to above its value, where the neighbours' edges lie within 3 mm of it on
/// average; the global values elsewhere (with less weight); averaged with the neighbours'. The
/// global values move halfway to the edges' means when under three quarters of the vertices lack
/// an edge.
pub fn compute_local_values(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    v: &mut MriVariables,
    map: &ToVox,
    orig: &Mri,
) -> Result<(), Fatal> {
    let dir = r.dir;
    let bound = {
        let (a, b) = (f64::from(v.csf_intensity) * 2.0, f64::from(v.csf_max[0]));
        if a < b { a } else { b }
    };
    let mut mris = v.mris.take().expect("the surface");
    let nv = nverts(&mris);
    mp_slow::compute_normals(g, sg, io!(r), &mut mris);
    let atlas = v.atlas != 0;
    if atlas {
        nbhd::set_neighborhood_size_and_dist(g, sg, io!(r), &mut mris, 1)?;
        mp::compute_metric_properties(g, sg, io!(r), &mut mris)?;
        distance_to_cog(&mut mris);
        props10::mris_average_curvatures(&mut mris, 20);
        for (k, s) in v.sphere.vertices.iter_mut().enumerate() {
            s.tx = v.fields.dcog[k] - mris.vertex(k).curv;
            s.ty = v.fields.var_dcog[k].sqrt();
            s.tz = s.tx / s.ty;
        }
    }
    let nb = Nbrs::new(&mris);
    let (pos, nor) = (pos_of(&mris), normals(&mris));
    let vol = Sampler::new(orig);
    let libm = Libm::quiet(g.mode());
    let weights: [f64; 8] = std::array::from_fn(|i| {
        let d = 0.25 * (i + 1) as f64;
        libm.exp(-d * d / 2.0)
    });
    let fluid = f64::from(v.csf_intensity);
    let edges: Vec<Option<Edge>> = par_map(g.threads, nv, |k| {
        let (p, n) = (pos[k], nor[k]);
        let at = |d: f32| map.at(p[0] + n[0] * d, p[1] + n[1] * d, p[2] + n[2] * d);
        let here = map.at(p[0], p[1], p[2]);
        let next = map.at(p[0] + n[0], p[1] + n[1], p[2] + n[2]);
        let dn: [f64; 3] = std::array::from_fn(|i| next[i] - here[i]);
        let mut best: Edge = (-10.0, -10.0, 0.0);
        let mut max_mag = 0.0f64;
        let mut dist = 10.0f32;
        while dist > -10.0 {
            let w = at(dist);
            let val = vol.at(w);
            let gm_val = vol.at(at(dist - 1.0));
            let csf_val = vol.at(at(dist + 1.0));
            if csf_val < val && val < gm_val && csf_val < bound && gm_val > fluid {
                let mag = -vol.derivative(w, dn, &weights);
                if mag > max_mag {
                    max_mag = mag;
                    best = (csf_val, gm_val, dist);
                }
            }
            dist -= 0.5;
        }
        (max_mag > 5.0).then_some(best)
    });
    let (mut mean_csf, mut mean_gray, mut total) = (0.0f32, 0.0f32, 0i32);
    for (k, e) in edges.iter().enumerate() {
        let vx = mris.vertex_mut(k);
        vx.marked = i16::from(e.is_some());
        vx.val = 0.0;
        if let Some((csf, gm, d)) = *e {
            vx.val = csf as f32;
            vx.val2 = gm as f32;
            vx.mean = d;
            mean_csf = (f64::from(mean_csf) + csf) as f32;
            mean_gray = (f64::from(mean_gray) + gm) as f32;
            total += 1;
        }
    }
    mean_gray /= total as f32;
    mean_csf /= total as f32;
    let missing = nv as i32 - total;
    if f64::from(missing as f32 / nv as f32) < 0.75 {
        v.csf_intensity = cvt(f64::from(v.csf_intensity as f32 + mean_csf) / 2.0);
        v.gm_intensity[0] = cvt(f64::from(v.gm_intensity[0] as f32 + mean_gray) / 2.0);
    }
    for k in 0..nv {
        let vx = mris.vertex(k);
        let s = &mut v.sphere.vertices[k];
        s.marked = 0;
        let mut kept = false;
        if vx.marked != 0 {
            let (mut d, mut n) = (0.0f32, 0i32);
            for &m in nb.of(k) {
                let o = mris.vertex(m as usize);
                if o.marked == 1 {
                    d += o.mean;
                    n += 1;
                }
            }
            if n != 0 {
                d /= n as f32;
            } else {
                d = 1000.0;
            }
            if f64::from((d - vx.mean).abs()) < 3.0 || n == 0 {
                kept = true;
                s.marked = 1;
                s.x = vx.val;
                s.z = vx.val2;
                s.mean = if n == 0 { 0.5 } else { 1.0 };
            }
        }
        if kept {
            continue;
        }
        s.x = v.csf_intensity as f32;
        s.z = v.gm_intensity[0] as f32;
        s.mean = 0.2;
        if atlas {
            let sse = f64::from(s.tz);
            if sse > 0.0 {
                let val = vol.at(map.at(vx.x, vx.y, vx.z));
                if val > f64::from(mean_csf) && val < f64::from(v.wm_intensity) {
                    s.z = ((val + f64::from(s.z)) / 2.0) as f32;
                    s.mean = if sse * sse < 1.0 { 0.5 } else { 0.25 };
                }
            }
        }
    }
    average_values(v, &nb);
    if atlas {
        nbhd::set_neighborhood_size_and_dist(g, sg, io!(r), &mut mris, 2)?;
        mp::compute_metric_properties(g, sg, io!(r), &mut mris)?;
        props6::compute_second_fundamental_form(g, sg, io!(r), dir, &mut mris)?;
        props5::use_mean_curvature(&mut mris);
    }
    v.mris = Some(mris);
    let _ = r.out.flush();
    Ok(())
}

/// The end of [`compute_local_values`]: the values averaged with the neighbours' by their weights
/// (`mean`) twice, their means and standard deviations (in `[5, 20]`) over the neighbours, five
/// more averages, the transition where the two spreads meet.
fn average_values(v: &mut MriVariables, nb: &Nbrs) {
    let s = &mut v.sphere.vertices;
    let nv = s.len();
    for _ in 0..2 {
        for x in s.iter_mut() {
            (x.tx, x.ty, x.tz) = (x.x, x.mean, x.z);
        }
        for k in 0..nv {
            let list = nb.of(k);
            let o = s[k];
            let mut w1 = f64::from(o.ty);
            let mut csf = f64::from(o.tx) * w1;
            let mut gm = f64::from(o.tz) * w1;
            for &m in list {
                let q = &s[m as usize];
                csf += f64::from(q.tx * q.ty);
                w1 += f64::from(q.ty);
                gm += f64::from(q.tz * q.ty);
            }
            let x = &mut s[k];
            x.x = (csf / w1) as f32;
            x.z = (gm / w1) as f32;
            x.mean = (w1 / (list.len() + 1) as f64) as f32;
        }
    }
    for x in s.iter_mut() {
        (x.tx, x.tz) = (x.x, x.z);
    }
    let spread = |var: f32, mean: f32, n: f32| -> f32 {
        let d = f64::from(var / n - mean * mean);
        let d = (if 0.0 >= d { 0.0 } else { d }) as f32;
        let s = f64::from(d.sqrt());
        let m = if 20.0 < s { 20.0 } else { s };
        (if 5.0 >= m { 5.0 } else { m }) as f32
    };
    for k in 0..nv {
        let list = nb.of(k);
        let (csf, gm) = (f64::from(s[k].tx), f64::from(s[k].tz));
        let (mut mean_csf, mut mean_gray) = (csf as f32, gm as f32);
        let (mut var_csf, mut var_gray) = ((csf * csf) as f32, (gm * gm) as f32);
        for &m in list {
            let q = &s[m as usize];
            let (csf, gm) = (f64::from(q.tx), f64::from(q.tz));
            mean_csf = (f64::from(mean_csf) + csf) as f32;
            mean_gray = (f64::from(mean_gray) + gm) as f32;
            var_csf = (f64::from(var_csf) + csf * csf) as f32;
            var_gray = (f64::from(var_gray) + gm * gm) as f32;
        }
        let n = (list.len() + 1) as f32;
        let x = &mut s[k];
        x.x = mean_csf / n;
        x.z = mean_gray / n;
        x.odx = spread(var_csf, x.x, n);
        x.odz = spread(var_gray, x.z, n);
    }
    for _ in 0..5 {
        for x in s.iter_mut() {
            (x.tx, x.ty, x.tz) = (x.x, x.mean, x.z);
            (x.tdx, x.tdz) = (x.odx, x.odz);
        }
        for k in 0..nv {
            let list = nb.of(k);
            let o = s[k];
            let mut w1 = f64::from(o.ty);
            let mut csf = f64::from(o.tx) * w1;
            let mut gm = f64::from(o.tz) * w1;
            let mut var_csf = (f64::from(o.tdx) * w1) as f32;
            let mut var_gray = (f64::from(o.tdz) * w1) as f32;
            for &m in list {
                let q = &s[m as usize];
                csf += f64::from(q.tx * q.ty);
                w1 += f64::from(q.ty);
                gm += f64::from(q.tz * q.ty);
                var_csf += q.tdx * q.ty;
                var_gray += q.tdz * q.ty;
            }
            let x = &mut s[k];
            x.x = (csf / w1) as f32;
            x.z = (gm / w1) as f32;
            x.odx = (f64::from(var_csf) / w1) as f32;
            x.odz = (f64::from(var_gray) / w1) as f32;
            x.mean = (w1 / (list.len() + 1) as f64) as f32;
        }
    }
    for x in s.iter_mut() {
        let (csf, gm) = (f64::from(x.x), f64::from(x.z));
        x.y = ((csf * f64::from(x.odz) + gm * f64::from(x.odx)) / f64::from(x.odx + x.odz)) as f32;
    }
}

/// `estimateNRG(MRI_var, cx, cy, cz)`: the squared differences between the vertices' distances
/// from a centre and the template's, over its variances, summed.
fn estimate_nrg(pos: &[[f32; 3]], v: &MriVariables, c: &[f64; 3]) -> f64 {
    let mut nrg = 0.0f64;
    for (n, p) in pos.iter().enumerate() {
        let d = distance(p, c) - f64::from(v.fields.dcog[n]);
        nrg += d * d / f64::from(v.fields.var_dcog[n]);
    }
    nrg
}

/// `computeGradient(MRI_var, cx, cy, cz, ...)`.
fn compute_gradient(pos: &[[f32; 3]], v: &MriVariables, c: &[f64; 3]) -> [f64; 3] {
    let mut t = [0.0f64; 3];
    for (n, p) in pos.iter().enumerate() {
        let d = distance(p, c);
        let w = (1.0 - f64::from(v.fields.dcog[n]) / d) / f64::from(v.fields.var_dcog[n]);
        for i in 0..3 {
            t[i] += w * (f64::from(p[i]) - c[i]);
        }
    }
    t.map(|x| x / pos.len() as f64)
}

/// `computeCOG(MRI_var, xCOG, yCOG, zCOG, 1)`: the centre whose distances fit the template's best,
/// from the vertices' mean down the gradient (steps of at most 1 mm, halved until better).
fn compute_cog(r: &mut Run, pos: &[[f32; 3]], v: &MriVariables) -> [f64; 3] {
    let mut c = [0.0f64; 3];
    for p in pos {
        for i in 0..3 {
            c[i] += f64::from(p[i]);
        }
    }
    let mut c = c.map(|x| x / pos.len() as f64);
    let six = |x: f64| cfmt::f(x, 6);
    let mut nrg = estimate_nrg(pos, v, &c);
    let _ = write!(
        r.out,
        "Computing COG for corrected surface\nInitial Configuration: NRG={}, ( {} , {} , {} )",
        six(nrg),
        six(c[0]),
        six(c[1]),
        six(c[2])
    );
    let mut last = nrg + 1.0;
    let len = |d: &[f64; 3]| (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    while nrg < last {
        last = nrg;
        let mut d = compute_gradient(pos, v, &c);
        let l = len(&d);
        if l > 1.0 {
            d = d.map(|x| x / l);
        }
        let mut epsilon = 2.0f64;
        while nrg >= last {
            epsilon /= 2.0;
            nrg = estimate_nrg(pos, v, &std::array::from_fn(|i| c[i] + epsilon * d[i]));
            if epsilon * len(&d) < 0.000_000_000_01 {
                break;
            }
        }
        if nrg < last {
            for i in 0..3 {
                c[i] += epsilon * d[i];
            }
        } else {
            nrg = estimate_nrg(pos, v, &c);
        }
    }
    let _ = write!(
        r.out,
        "\nFinal Minimum found: NRG={}, ( {} , {} , {} )",
        six(estimate_nrg(pos, v, &c)),
        six(c[0]),
        six(c[1]),
        six(c[2])
    );
    let _ = r.out.flush();
    c
}

/// `generateFinalMRI(MRI_var)` (`-atlas`, a shape refused): the input inside the surface, or
/// within the template's reach of it (its distance plus three standard deviations) around the
/// faces with a marked vertex, or where the source is not 0; 0 elsewhere.
fn generate_final_mri(
    g: &mut Globals,
    sg: &SurfGlobals,
    r: &mut Run,
    v: &MriVariables,
    mris: &mut Mris,
    map: &ToVox,
    orig: &Mri,
) -> Result<Mri, Fatal> {
    let mut mri = copy_new(g, r, orig)?;
    mri.chunk.as_mut().expect("voxels").fill(0);
    peel_brain(g, sg, r, map, 0.0, &mut mri, mris, 1)?;
    let pos = pos_of(mris);
    let c = compute_cog(r, &pos, v);
    let data = mri.chunk.as_mut().expect("voxels");
    for f in 0..mris.nfaces.max(0) as usize {
        let t = mris.face(f).v.map(|k| k as usize);
        if t.iter().all(|&k| v.sphere.vertices[k].val == 0.0) {
            continue;
        }
        let mut val = 0.0f32;
        for &k in &t {
            let d = distance(&pos[k], &c) as f32;
            let e = f64::from(v.fields.dcog[k] - d) + 3.0 * f64::from(v.fields.var_dcog[k].sqrt());
            if f64::from(val) < e || e.is_nan() {
                val = e as f32;
            }
        }
        let b = cvt(f64::from(val)).wrapping_add(1) as u8;
        for_face_points([pos[t[0]], pos[t[1]], pos[t[2]]], |x, y, z| {
            if let Some(p) = map.voxel(x, y, z) {
                data[map.off(p)] = b;
            }
        });
    }
    let (w, h, d) = (map.w, map.h, map.d);
    let mut changed = true;
    while changed {
        changed = false;
        for k in 1..d - 1 {
            for j in 1..h - 1 {
                for i in 1..w - 1 {
                    let new = i32::from(data[map.off([i, j, k])]) - 1;
                    if new <= 0 {
                        continue;
                    }
                    for q in [
                        [i - 1, j, k],
                        [i + 1, j, k],
                        [i, j - 1, k],
                        [i, j + 1, k],
                        [i, j, k - 1],
                        [i, j, k + 1],
                    ] {
                        let o = map.off(q);
                        if i32::from(data[o]) < new {
                            changed = true;
                            data[o] = new as u8;
                        }
                    }
                }
            }
        }
    }
    let src = v.src().chunk.as_deref().expect("voxels");
    let input = orig.chunk.as_deref().expect("voxels");
    for (m, (&s, &o)) in data.iter_mut().zip(src.iter().zip(input)) {
        if s != 0 || *m != 0 {
            *m = o;
        }
    }
    let _ = writeln!(r.out, "done");
    let _ = r.out.flush();
    Ok(mri)
}

/// What the force of the image reads in [`fine_segmentation`].
struct Image<'a> {
    map: &'a ToVox,
    data: &'a [u8],
    direction: &'a [[f32; 3]; 26],
    /// `WM_MAX + 25`.
    fmax: f32,
    validation: i32,
}

impl Image<'_> {
    /// The force along the normal of a vertex whose fluid, transition and grey values are `csf`,
    /// `trn` and `grm`.
    fn force(
        &self,
        p: [f32; 3],
        n: [f32; 3],
        csf: i32,
        trn: i32,
        grm: i32,
    ) -> Result<f32, &'static str> {
        let (n1, n2) = find_normal(n[0], n[1], n[2], self.direction).ok_or(NORMAL_PROBLEM)?;
        let samp = samples(self.map, self.data, p, n, n1, n2);
        let (csf, trn, grm) = (csf as f32, trn as f32, grm as f32);
        let mut val = samp[0][4];
        if val == 0.0 {
            return Ok(-0.25);
        }
        if val <= csf {
            return Ok(-0.1);
        }
        if val < trn {
            return Ok(0.0);
        }
        if val > self.fmax {
            return Ok(-0.1);
        }
        for h in 1i32..10 {
            let prev = val;
            let c = |i: usize| p[i] - n[i] * h as f32;
            val = self
                .map
                .byte(self.data, c(0), c(1), c(2))
                .map_or(0.0, f32::from);
            if self.validation == 0 && val < trn && prev < trn {
                return Ok(-0.1);
            }
            if val > self.fmax && prev > self.fmax {
                return Ok(-0.2);
            }
        }
        let m = mean(&samp);
        if m[1] < trn && m[2] < trn {
            if m[0] * 100.0 > m[1] * 90.0 && m[1] * 100.0 > m[2] * 90.0 {
                return Ok(-0.1);
            }
            return Ok(0.0);
        }
        Ok(match layers(&samp, &m, trn, grm, trn) {
            Layers::Transition => -0.2,
            Layers::Grey3 => 0.7,
            Layers::Grey2 => 0.5,
            Layers::NoTransition => 0.3,
            Layers::Count {
                grey,
                trans,
                neither,
            } => {
                if trans >= 18 {
                    -0.3
                } else if grey >= 18 {
                    0.5
                } else if grey >= 15 {
                    0.3
                } else if grey > 9 && trans < 9 {
                    0.5
                } else if neither > 30 {
                    0.15
                } else {
                    0.0
                }
            }
        })
    }
}

/// The smoothing weight of [`fine_segmentation`]: `(1 + tanh(F (1 / r - E))) / 2` for the local
/// radius `r = sd sd / (2 (|nc| + 0.00001))`, in `float`.
#[inline(always)]
fn smoothing(libm: &Libm, t: &Tension) -> f32 {
    const RMIN: f32 = 3.33;
    const RMAX: f32 = 10.0;
    let e = (1.0 / RMIN + 1.0 / RMAX) / 2.0;
    let f = 6.0 / (1.0 / RMIN - 1.0 / RMAX);
    let r = if t.nc != 0.0 {
        let r = if t.nc > 0.0 { t.nc } else { -t.nc };
        (f64::from(r) + 0.00001) as f32
    } else {
        0.00001
    };
    let r = t.sd * t.sd / (2.0 * r);
    (1.0 + tanhf(libm, f * (1.0 / r - e))) / 2.0
}

/// `MRISFineSegmentation(MRI_var)`: the surface fitted with its vertices' own values, with
/// `-atlas` also drawn to the template's distance and curvature (and every tenth pass the
/// template scaled to the surface and the local values computed again; at the 30th a refused
/// shape checked again); `<n> iterations`.
#[allow(clippy::too_many_arguments)]
pub fn fine_segmentation(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    v: &mut MriVariables,
    map: &ToVox,
    direction: &[[f32; 3]; 26],
    orig: &Mri,
) -> Result<(), Fatal> {
    let dir = r.dir;
    let mut mris = v.mris.take().expect("the surface");
    nbhd::set_neighborhood_size_and_dist(g, sg, io!(r), &mut mris, 2)?;
    mp_slow::compute_normals(g, sg, io!(r), &mut mris);
    let atlas = v.atlas != 0;
    let coeff = match (atlas, v.validation) {
        (false, _) => 0.0f32,
        (true, 0) => 1.0,
        (true, _) => 0.25,
    };
    let fmax = v.wm_max as f32 + 25.0;
    let made = if v.validation != 0 || !atlas {
        None
    } else {
        Some(generate_final_mri(g, sg, r, v, &mut mris, map, orig)?)
    };
    let nb = Nbrs::new(&mris);
    let n = nverts(&mris);
    let libm = Libm::quiet(g.mode());
    let mut m = Motion::new(n);
    let mut iter = 0i32;
    loop {
        let pos = pos_of(&mris);
        if atlas {
            let mut c = [0.0f64; 3];
            for p in &pos {
                for i in 0..3 {
                    c[i] += f64::from(p[i]);
                }
            }
            let c = c.map(|x| x / n as f64);
            mp::compute_metric_properties(g, sg, io!(r), &mut mris)?;
            mp_slow::compute_normals(g, sg, io!(r), &mut mris);
            props6::compute_second_fundamental_form(g, sg, io!(r), dir, &mut mris)?;
            props5::use_mean_curvature(&mut mris);
            props10::mris_average_curvatures(&mut mris, 20);
            for (k, p) in pos.iter().enumerate() {
                let f = &v.fields;
                let dcog = distance(p, &c);
                let vx = mris.vertex_mut(k);
                vx.val = (f64::from(coeff) * 0.25 * (f64::from(f.dcog[k]) - dcog)
                    / f64::from(f.var_dcog[k])) as f32;
                vx.val2 = (f64::from(-coeff) * 0.0002 * f64::from(f.curv[k] - vx.curv)
                    / f64::from(f.var_curv[k])) as f32;
            }
            valfilter::average_vals(&mut mris, 2);
        } else {
            mp_slow::compute_normals(g, sg, io!(r), &mut mris);
        }
        let nor = normals(&mris);
        let pulls: Vec<(f32, f32)> = if atlas {
            (0..n)
                .map(|k| (mris.vertex(k).val, mris.vertex(k).val2))
                .collect()
        } else {
            Vec::new()
        };
        let image = Image {
            map,
            data: made
                .as_ref()
                .unwrap_or(v.src())
                .chunk
                .as_deref()
                .expect("voxels"),
            direction,
            fmax,
            validation: v.validation,
        };
        let sphere = &v.sphere.vertices;
        let sums = pass(g.threads, &nb, &pos, &nor, &mut m, iter, |k, p, t, nv| {
            let s = &sphere[k];
            let whole = |x: f32| cvt(f64::from(x));
            let force1 = smoothing(&libm, t);
            let force = image.force(p, nv, whole(s.x), whole(s.y), whole(s.z))?;
            let (f3, f4) = pulls.get(k).copied().unwrap_or((0.0, 0.0));
            Ok(std::array::from_fn(|i| {
                (f64::from(t.st[i]) * 0.8
                    + f64::from(force1 * t.sn[i])
                    + f64::from(nv[i] * force)
                    + f64::from(nv[i] * f3)
                    + f64::from(nv[i] * f4)) as f32
            }))
        });
        let (lm, d10) = sums.map_err(|e| error(r.out, e))?;
        move_vertices(g, r, &mut mris, &pos, &m.od, 10216)?;
        let cout = m.converge(iter, lm, d10, n);
        if atlas && iter != 0 && iter % 10 == 0 {
            v.mris = Some(mris);
            if iter == 30 && v.validation == 0 {
                let _ = write!(
                    r.out,
                    "\n      The shape of the surface was incorrect,\n      hence we rigidly \
                     realign the surface with the template"
                );
                let _ = r.out.flush();
                v.validation = validation_surface_shape(g, sg, r, v)?;
            }
            positions::save_vertex_positions(g, io!(r), v.mris_mut(), ORIGINAL_VERTICES)?;
            scale_fields(g, sg, r, v, Field::Distance)?;
            scale_fields(g, sg, r, v, Field::Curvature)?;
            compute_local_values(g, sg, r, v, map, orig)?;
            mris = v.mris.take().expect("the surface");
        }
        let stop = (iter > 10 && 10000.0 * cout < 1.0) || iter > 100;
        iter += 1;
        if stop {
            break;
        }
    }
    let _ = writeln!(r.out, "{iter} iterations");
    let _ = r.out.flush();
    mp_slow::compute_normals(g, sg, io!(r), &mut mris);
    v.mris = Some(mris);
    Ok(())
}

/// `MRISgoToClosestDarkestPoint(MRI_var)`: `dark_iter` passes, each vertex drawn to the darkest of
/// five points within 1 mm along its normal (the first of the darkest, from inside; at most half a
/// millimetre of it), averaged with its neighbours' twice.
pub fn go_to_closest_darkest_point(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    v: &mut MriVariables,
    map: &ToVox,
    orig: &Mri,
) -> Result<(), Fatal> {
    let mut mris = v.mris.take().expect("the surface");
    nbhd::set_neighborhood_size_and_dist(g, sg, io!(r), &mut mris, 1)?;
    mp_slow::compute_normals(g, sg, io!(r), &mut mris);
    let nb = Nbrs::new(&mris);
    let n = nverts(&mris);
    let vol = Sampler::new(orig);
    let mut m = Motion::new(n);
    for iter in 0..v.dark_iter {
        mp_slow::compute_normals(g, sg, io!(r), &mut mris);
        let (pos, nor) = (pos_of(&mris), normals(&mris));
        let near = par_map(g.threads, n, |k| {
            let (p, nv) = (pos[k], nor[k]);
            let (mut least, mut distance) = (10000.0f64, 0.0f64);
            for h in -2i32..3 {
                let dist = 0.5 * f64::from(h);
                let q: [f32; 3] =
                    std::array::from_fn(|i| (f64::from(p[i]) + dist * f64::from(nv[i])) as f32);
                let w = map.at(q[0], q[1], q[2]);
                let out = w[2] < 0.0
                    || w[2] >= f64::from(map.d)
                    || w[0] < 0.0
                    || w[0] >= f64::from(map.w)
                    || w[1] < 0.0
                    || w[1] >= f64::from(map.h);
                let val = if out { 1000.0 } else { vol.at(w) };
                if val < least {
                    least = val;
                    distance = dist;
                }
            }
            if least >= 1000.0 {
                distance = 0.0;
            }
            distance as f32
        });
        for (k, d) in near.into_iter().enumerate() {
            mris.vertex_mut(k).val = d;
        }
        valfilter::average_vals(&mut mris, 2);
        let val: Vec<f32> = (0..n).map(|k| mris.vertex(k).val).collect();
        pass(g.threads, &nb, &pos, &nor, &mut m, iter, |k, _, t, nv| {
            let f = f64::from(val[k]);
            let force = if f < 0.0 {
                if -0.5 >= f { -0.5 } else { f }
            } else if 0.5 < f {
                0.5
            } else {
                f
            } as f32;
            Ok(super::fit::pull(t, nv, 0.5, force))
        })
        .map_err(|e| error(r.out, e))?;
        move_vertices(g, r, &mut mris, &pos, &m.od, 10528)?;
    }
    mp_slow::compute_normals(g, sg, io!(r), &mut mris);
    v.mris = Some(mris);
    let _ = r.out.flush();
    Ok(())
}
