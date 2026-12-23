// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The deformation loops of `mri_watershed/mri_watershed.cpp`: `FitShape` (10945-11283) with
//! `calcForce1` (10678-10748) and `calcForce2` (10750-10943), the first template smoothing of
//! `-first_temp` (`MRIShighlyTesselatedSmoothedSurface`, 6514-6803), `MRISsmooth_surface`
//! (6829-6883), `MRISshrink_surface` (6886-6893), `MRISshrink_Outer_Skin` (6927-7334).
//!
//! Every loop is the same pass over the vertices ([`pass`]): from the positions the pass began
//! with, the mean vector to the neighbours split along the normal, a displacement, the step kept
//! from pass to pass, the move; then the normals, and the convergence measure of the passes. A
//! vertex reads only what the pass began with and writes only its own step, so the vertices run
//! on the run's threads (FreeSurfer runs them on one) with the one thread's result; the means are
//! summed in vertex order.

use std::io::Write;

use larmorx_core::math::{self, Libm};
use larmorx_freesurfer_core::diag::BUILD_ROOT;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::TMP_VERTICES;
use larmorx_freesurfer_surf::{mp, mp_slow, nbhd, par, positions};

use super::geom::{
    Convergence, NORMAL_PROBLEM, Nbrs, Tension, ToVox, find_normal, init_direction, limit, mean,
    momentum, normals, nverts, positions as pos_of, spread, tension,
};
use super::main::{Run, error};
use super::template::io;
use super::types::MriVariables;

/// `tanh` of a `double` (the run's: glibc's, or correctly rounded with `--rounding exact`).
#[inline]
pub fn tanh(libm: &Libm, x: f64) -> f64 {
    libm.choose64(|| math::tanh(x), || math::tanh_glibc(x))
}

/// `tanh` of a `float` (`tanhf`).
#[inline]
pub fn tanhf(libm: &Libm, x: f32) -> f32 {
    libm.choose32(|| math::tanhf(x), || math::tanhf_glibc(x))
}

/// The state a deformation loop keeps from pass to pass: each vertex's last step (`odx`, ...) and
/// last four positions.
pub struct Motion {
    pub od: Vec<[f32; 3]>,
    pub hist: Vec<[[f32; 3]; 4]>,
    conv: Convergence,
}

impl Motion {
    pub fn new(n: usize) -> Motion {
        Motion {
            od: vec![[0.0; 3]; n],
            hist: vec![[[0.0; 3]; 4]; n],
            conv: Convergence::default(),
        }
    }

    /// The convergence measure after pass `iter`, from its sums over `n` vertices.
    pub fn converge(&mut self, iter: i32, lm: f64, d10: f64, n: usize) -> f32 {
        self.conv.push(iter, lm / n as f64, d10 / n as f64)
    }
}

/// One pass: `delta(k, p, t, n)` gives vertex `k`'s displacement from its position, its tension
/// and its normal (or the message FreeSurfer ends with); the step `0.8 last + 0.9 displacement`,
/// at most 1 mm, is kept in `m.od`. The sums over the vertices of the neighbours' mean distance
/// and of a quarter of the last four positions' spread.
pub fn pass<F>(
    threads: usize,
    nb: &Nbrs,
    pos: &[[f32; 3]],
    nor: &[[f32; 3]],
    m: &mut Motion,
    iter: i32,
    delta: F,
) -> Result<(f64, f64), &'static str>
where
    F: Fn(usize, [f32; 3], &Tension, [f32; 3]) -> Result<[f32; 3], &'static str> + Sync,
{
    let n = pos.len();
    let parts = par::parts(threads, n);
    let items: Vec<_> = par::cut(&mut m.od, &parts)
        .into_iter()
        .zip(par::cut(&mut m.hist, &parts))
        .collect();
    let done = par::run_parts(&parts, items, |lo, hi, (od, hist)| {
        let mut sums = Vec::with_capacity(hi - lo);
        for k in lo..hi {
            let p = pos[k];
            let t = tension(pos, nb.of(k), p, nor[k]);
            let d = delta(k, p, &t, nor[k])?;
            let s = momentum(od[k - lo], d);
            od[k - lo] = s;
            sums.push((t.sd, spread(&mut hist[k - lo], iter, p)));
        }
        Ok(sums)
    });
    let (mut lm, mut d10) = (0.0f64, 0.0f64);
    for part in done {
        for (sd, b) in part? {
            lm += f64::from(sd);
            d10 += b / 4.0;
        }
    }
    Ok((lm, d10))
}

/// `mri_watershed/mri_watershed.cpp` under the official build's root (`__FILE__`).
pub fn source_file() -> String {
    format!("{BUILD_ROOT}/mri_watershed/mri_watershed.cpp")
}

/// Every vertex moved by its step (`MRISsetXYZ(mris, k, v->x + dx, ...)`, at line `line`).
pub fn move_vertices(
    g: &mut Globals,
    r: &mut Run,
    mris: &mut Mris,
    pos: &[[f32; 3]],
    od: &[[f32; 3]],
    line: i32,
) -> Result<(), Fatal> {
    let file = source_file();
    for (k, (p, d)) in pos.iter().zip(od).enumerate() {
        coords::set_xyz(
            g,
            io!(r),
            mris,
            k as i32,
            p[0] + d[0],
            p[1] + d[1],
            p[2] + d[2],
            &file,
            line,
        )?;
    }
    Ok(())
}

/// `FitShape(MRI_var, parms, convLimit, maxIter, calcForce)`: the surface moved by the forces
/// `force(k, p, t, n)` gives (along the tangential part of the neighbours' mean vector, at most
/// 1 mm of it, along its normal part and along the normal), until past the 20th pass the
/// convergence measure times 10,000 is under `conv_limit` (or after `max_iter`), then nine
/// passes more; `<n> iterations`.
#[allow(clippy::too_many_arguments)]
pub fn fit_shape<F>(
    g: &mut Globals,
    sg: &SurfGlobals,
    r: &mut Run,
    mris: &mut Mris,
    conv_limit: i32,
    max_iter: i32,
    force: F,
) -> Result<(), Fatal>
where
    F: Fn(usize, [f32; 3], &Tension, [f32; 3]) -> Result<[f64; 3], &'static str> + Sync,
{
    const INT_SMOOTH: i32 = 10;
    mp_slow::compute_normals(g, sg, io!(r), mris);
    let nb = Nbrs::new(mris);
    let n = nverts(mris);
    let mut m = Motion::new(n);
    let mut niter = INT_SMOOTH;
    let mut iter = 0;
    while niter != 0 {
        let (pos, nor) = (pos_of(mris), normals(mris));
        let sums = pass(g.threads, &nb, &pos, &nor, &mut m, iter, |k, p, t, nv| {
            let [f_st, f_sn, f_n] = force(k, p, t, nv)?;
            let st = limit(t.st);
            Ok(std::array::from_fn(|i| {
                (f_st * f64::from(st[i]) + f_sn * f64::from(t.sn[i]) + f_n * f64::from(nv[i]))
                    as f32
            }))
        });
        let (lm, d10) = sums.map_err(|e| error(r.out, e))?;
        move_vertices(g, r, mris, &pos, &m.od, 11166)?;
        let cout = m.converge(iter, lm, d10, n);
        mp_slow::compute_normals(g, sg, io!(r), mris);
        if niter != INT_SMOOTH
            || (iter > 20 && 10000.0 * cout < conv_limit as f32)
            || iter > max_iter
        {
            niter -= 1;
        }
        iter += 1;
    }
    let _ = write!(r.out, "{iter} iterations");
    let _ = r.out.flush();
    Ok(())
}

/// `calcForce1`: along the normal, -0.3 when no voxel of the brain's basins lies in the 10
/// steps outside the vertex and one of the 14 inside is not the brain's, up to 0.9; the
/// tangential and smoothing weights 0.8 and 0.7. `mask` is 1 at the basins' voxels.
pub fn calc_force1(map: &ToVox, mask: &[u8], p: [f32; 3], n: [f32; 3]) -> [f64; 3] {
    let at = |h: i32| {
        let c = |i: usize| (f64::from(p[i]) - f64::from(n[i]) * f64::from(h)) as f32;
        map.voxel(c(0), c(1), c(2)).map(|[i, j, k]| {
            mask[i as usize + map.w as usize * (j as usize + map.h as usize * k as usize)] != 0
        })
    };
    let force2 = if (-10..0).any(|h| at(h) == Some(true)) {
        0.0
    } else {
        -1.0
    };
    let force3 = if (1..15).all(|h| at(h) == Some(true)) {
        1.0
    } else {
        0.0
    };
    [0.8, 0.7, 0.2 * force2 + 1.0 * (force3 - 0.1)]
}

/// What `calcForce2` reads: the source's bytes, the 26 directions and, for each region (from -1,
/// which FreeSurfer reads one place before its tables, to 5), the bounds of the fluid, the
/// transition and the grey matter.
pub struct Force2<'a> {
    pub libm: Libm,
    pub map: ToVox,
    pub src: &'a [u8],
    pub direction: &'a [[f32; 3]; 26],
    pub csf_max: [i32; 7],
    pub transition: [i32; 7],
    pub gm: [i32; 7],
}

impl<'a> Force2<'a> {
    pub fn new(
        g: &Globals,
        v: &'a MriVariables,
        map: &ToVox,
        direction: &'a [[f32; 3]; 26],
    ) -> Force2<'a> {
        // the member before each table in `MRI_variables`: another table's last entry
        let shift = |before: i32, t: &[i32; 6]| -> [i32; 7] {
            std::array::from_fn(|i| if i == 0 { before } else { t[i - 1] })
        };
        Force2 {
            libm: g.libm_quiet(),
            map: *map,
            src: v.src().chunk.as_deref().expect("voxels"),
            direction,
            csf_max: shift(v.csf_half_max[5], &v.csf_max),
            transition: shift(v.gm_intensity[5], &v.transition_intensity),
            gm: shift(v.gm_min[5], &v.gm_intensity),
        }
    }

    /// `calcForce2` for a vertex of region `label`.
    pub fn force(
        &self,
        label: i32,
        p: [f32; 3],
        t: &Tension,
        n: [f32; 3],
    ) -> Result<[f64; 3], &'static str> {
        const RMIN: f64 = 3.33;
        const RMAX: f64 = 10.0;
        let e = (1.0 / RMIN + 1.0 / RMAX) / 2.0;
        let f = 6.0 / (1.0 / RMIN - 1.0 / RMAX);
        let d = |a: [f32; 3]| [f64::from(a[0]), f64::from(a[1]), f64::from(a[2])];
        let (s, nd, pd) = (d(t.s), d(n), d(p));
        let nc = s[0] * nd[0] + s[1] * nd[1] + s[2] * nd[2];
        if nc == 0.0 {
            return Err("\n Problem with the normal component being zero");
        }
        let mut q = if nc > 0.0 { nc } else { -nc };
        let sd = f64::from(t.sd);
        q = sd * sd / (2.0 * q);
        let force1 = (1.0 + tanh(&self.libm, f * (1.0 / q - e))) / 2.0;
        let (n1, n2) = find_normal(n[0], n[1], n[2], self.direction).ok_or(NORMAL_PROBLEM)?;
        let mut samp = [[0.0f32; 9]; 4];
        for (h, layer) in samp.iter_mut().enumerate() {
            for a in -1i32..2 {
                for b in -1i32..2 {
                    let c = |i: usize| {
                        (pd[i] - nd[i] * h as f64
                            + f64::from(n1[i] * a as f32)
                            + f64::from(n2[i] * b as f32)) as f32
                    };
                    layer[(3 * b + a + 4) as usize] = self
                        .map
                        .byte(self.src, c(0), c(1), c(2))
                        .map_or(0.0, f32::from);
                }
            }
        }
        let at = (label + 1) as usize;
        let force = image_force(&samp, self.csf_max[at], self.transition[at], self.gm[at]);
        Ok([0.8, force1, force + tanh(&self.libm, nc * 0.1)])
    }
}

/// `calcForce2`'s force of the image: pushed in where the vertex is in the background or the
/// fluid, out where its four layers inside look like grey matter.
fn image_force(samp: &[[f32; 9]; 4], csf_max: i32, trans: i32, gm: i32) -> f64 {
    let val = samp[0][4];
    if val == 0.0 {
        return -0.25;
    }
    if val <= csf_max as f32 {
        return -0.1;
    }
    if val < trans as f32 {
        return 0.0;
    }
    let m = mean(samp);
    let (trans, gm) = (trans as f32, gm as f32);
    if m[1] < trans && m[2] < trans {
        if m[0] * 100.0 > m[1] * 90.0 && m[1] * 100.0 > m[2] * 90.0 {
            return -0.1;
        }
        return 0.0;
    }
    match layers(samp, &m, trans, gm, trans) {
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
                0.1
            } else {
                0.0
            }
        }
    }
}

/// How the four layers inside a vertex compare with the transition and the grey matter's value:
/// by their means, or, where these do not decide, by their 36 samples.
pub enum Layers {
    /// Three or four layers under the transition.
    Transition,
    /// Three or four layers of grey matter, the first above its bound.
    Grey3,
    /// Two layers of grey matter, the first above its bound.
    Grey2,
    /// No layer under the transition.
    NoTransition,
    /// The samples of grey matter, under the transition, and neither.
    Count { grey: i32, trans: i32, neither: i32 },
}

/// [`Layers`] of the samples `samp` with their layers' means `m`; `first` is what the first
/// layer's mean must pass for the grey answers.
#[inline]
pub fn layers(samp: &[[f32; 9]; 4], m: &[f32; 4], trans: f32, gm: f32, first: f32) -> Layers {
    let nb_gm = m.iter().filter(|&&x| x >= gm).count();
    let nb_tr = m.iter().filter(|&&x| x < trans).count();
    if nb_tr >= 3 {
        return Layers::Transition;
    }
    if nb_gm >= 3 && m[0] > first {
        return Layers::Grey3;
    }
    if nb_gm == 2 && m[0] > first {
        return Layers::Grey2;
    }
    if nb_tr == 0 {
        return Layers::NoTransition;
    }
    let (mut grey, mut tr, mut neither) = (0, 0, 0);
    for &x in samp.iter().flatten() {
        if x >= gm {
            grey += 1;
        } else if x < trans {
            tr += 1;
        } else {
            neither += 1;
        }
    }
    Layers::Count {
        grey,
        trans: tr,
        neither,
    }
}

/// A loop of passes that stops one pass after the measure is met: past pass `min` with 10,000
/// times the convergence measure under 1, or past pass `max`. The number of passes.
#[allow(clippy::too_many_arguments)]
fn relax<F>(
    g: &mut Globals,
    sg: &SurfGlobals,
    r: &mut Run,
    mris: &mut Mris,
    min: i32,
    max: i32,
    line: i32,
    delta: F,
) -> Result<i32, Fatal>
where
    F: Fn(usize, [f32; 3], &Tension, [f32; 3]) -> Result<[f32; 3], &'static str> + Sync,
{
    let nb = Nbrs::new(mris);
    let n = nverts(mris);
    let mut m = Motion::new(n);
    let mut iter = 0;
    loop {
        let (pos, nor) = (pos_of(mris), normals(mris));
        let (lm, d10) =
            pass(g.threads, &nb, &pos, &nor, &mut m, iter, &delta).map_err(|e| error(r.out, e))?;
        move_vertices(g, r, mris, &pos, &m.od, line)?;
        let cout = m.converge(iter, lm, d10, n);
        mp_slow::compute_normals(g, sg, io!(r), mris);
        let stop = (iter > min && 10000.0 * cout < 1.0) || iter > max;
        iter += 1;
        if stop {
            return Ok(iter);
        }
    }
}

/// `MRIShighlyTesselatedSmoothedSurface(MRI_var)` (`-first_temp`): the finer sphere pushed out
/// (0.25) where the source is not 0 and in where it is, 0.8 of the tangential and half of the
/// normal part of its tension.
pub fn highly_tesselated_smoothed_surface(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    v: &mut MriVariables,
    map: &ToVox,
) -> Result<(), Fatal> {
    let mut mris = v.mris.take().expect("the surface");
    nbhd::set_neighborhood_size_and_dist(g, sg, io!(r), &mut mris, 1)?;
    mp_slow::compute_normals(g, sg, io!(r), &mut mris);
    let src = v.src().chunk.as_deref().expect("voxels");
    relax(g, sg, r, &mut mris, 10, 60, 6719, |_, p, t, n| {
        let force = match map.byte(src, p[0], p[1], p[2]) {
            None | Some(0) => -0.25f32,
            _ => 0.25,
        };
        Ok(pull(t, n, 0.5, force))
    })?;
    mp_slow::compute_normals(g, sg, io!(r), &mut mris);
    v.mris = Some(mris);
    Ok(())
}

/// `sxt * 0.8 + force1 * sxn + v->nx * force` (the first product in `double`, the others in
/// `float`).
#[inline(always)]
pub fn pull(t: &Tension, n: [f32; 3], force1: f32, force: f32) -> [f32; 3] {
    std::array::from_fn(|i| {
        (f64::from(t.st[i]) * 0.8 + f64::from(force1 * t.sn[i]) + f64::from(n[i] * force)) as f32
    })
}

/// `MRISsmooth_surface(mris, niter)`: `niter` times, the metric properties computed, then every
/// vertex moved half way to its neighbours' mean.
pub fn smooth_surface(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    mris: &mut Mris,
    niter: i32,
) -> Result<(), Fatal> {
    let nb = Nbrs::new(mris);
    let file = source_file();
    for _ in 0..niter {
        mp::compute_metric_properties(g, sg, io!(r), mris)?;
        let pos = pos_of(mris);
        for (k, p) in pos.iter().enumerate() {
            let list = nb.of(k);
            let mut s = [0.0f32; 3];
            for &m in list {
                let q = pos[m as usize];
                for i in 0..3 {
                    s[i] += q[i];
                }
            }
            let c = list.len() as f32;
            let x: [f32; 3] = std::array::from_fn(|i| (p[i] + s[i] / c) / 2.0);
            coords::set_xyz(g, io!(r), mris, k as i32, x[0], x[1], x[2], &file, 6870)?;
        }
    }
    Ok(())
}

/// `MRISshrink_surface(mris, h)`: the surface moved in by `h` mm along its normals (out for a
/// negative `h`), its normals computed again.
pub fn shrink_surface(
    g: &mut Globals,
    sg: &SurfGlobals,
    r: &mut Run,
    mris: &mut Mris,
    h: i32,
) -> Result<(), Fatal> {
    positions::save_vertex_positions(g, io!(r), mris, TMP_VERTICES)?;
    coords::blend_xyz_and_nxyz(mris, -(h as f32));
    mp_slow::compute_normals(g, sg, io!(r), mris);
    Ok(())
}

/// `MRISshrink_Outer_Skin(MRI_var, mri_src)`: the sphere around the head shrunk onto the skin of
/// the input volume (`orig`): pushed in through the background, out where the layers inside are
/// above the transition; `<n> iterations`.
pub fn shrink_outer_skin(
    g: &mut Globals,
    sg: &SurfGlobals,
    r: &mut Run,
    v: &mut MriVariables,
    map: &ToVox,
    orig: &[u8],
) -> Result<(), Fatal> {
    let mut mris = v.mris.take().expect("the surface");
    let fzero = (v.wm_intensity / 3).min(v.csf_max[0]) as f32;
    let trans = v.transition_intensity[0] as f32;
    let direction = init_direction();
    let iter = relax(g, sg, r, &mut mris, 20, 200, 7251, |_, p, t, n| {
        let (n1, n2) = find_normal(n[0], n[1], n[2], &direction).ok_or(NORMAL_PROBLEM)?;
        let samp = samples(map, orig, p, n, n1, n2);
        Ok(pull(t, n, 0.5, skin_force(&samp, fzero, trans)))
    })?;
    let _ = write!(r.out, "{iter} iterations");
    mp_slow::compute_normals(g, sg, io!(r), &mut mris);
    v.mris = Some(mris);
    Ok(())
}

/// The 36 samples inside a vertex in four layers 1 mm apart, three by three across the normal
/// (0 outside the volume), the points in `float` (`x - nx h + n1 a + n2 b`).
#[inline]
pub fn samples(
    map: &ToVox,
    data: &[u8],
    p: [f32; 3],
    n: [f32; 3],
    n1: [f32; 3],
    n2: [f32; 3],
) -> [[f32; 9]; 4] {
    let mut samp = [[0.0f32; 9]; 4];
    for (h, layer) in samp.iter_mut().enumerate() {
        for a in -1i32..2 {
            for b in -1i32..2 {
                let c = |i: usize| p[i] - n[i] * h as f32 + n1[i] * a as f32 + n2[i] * b as f32;
                layer[(3 * b + a + 4) as usize] =
                    map.byte(data, c(0), c(1), c(2)).map_or(0.0, f32::from);
            }
        }
    }
    samp
}

/// `MRISshrink_Outer_Skin`'s force of the image.
fn skin_force(samp: &[[f32; 9]; 4], fzero: f32, trans: f32) -> f32 {
    let val = samp[0][4];
    if val == 0.0 {
        return -0.25;
    }
    if val <= fzero / 2.0 {
        return -0.1;
    }
    let m = mean(samp);
    if m[0] < fzero && m[1] < fzero {
        return -0.2;
    }
    match layers(samp, &m, fzero, trans, trans) {
        Layers::Transition => -0.2,
        Layers::Grey3 => 0.7,
        Layers::Grey2 => 0.5,
        Layers::NoTransition => 0.3,
        Layers::Count {
            grey,
            trans,
            neither,
        } => {
            if trans >= 25 {
                -0.3
            } else if grey >= 18 {
                0.5
            } else if grey >= 15 {
                0.3
            } else if grey > 9 && trans < 9 {
                0.5
            } else if neither > 30 {
                0.1
            } else {
                0.0
            }
        }
    }
}
