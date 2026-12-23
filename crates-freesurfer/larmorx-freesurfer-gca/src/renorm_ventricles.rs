// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The lateral ventricles' first alignment in a head whose ventricles are enlarged
//! (`mri_ca_label -bigventricles -align` with a linear transform; queue item 3.6-10, track A's relay
//! 80), from FreeSurfer 8.2.0: `initialize_ventricle_alignment`, `fill_ventricles` and
//! `expand_ventricle` (`utils/gca.cpp` 19693-19853), `MRIpowellAlignImages` with
//! `powell_minimize`, `compute_powell_sse` and `compute_likelihood` (`utils/mrimorph.cpp`
//! 6420-6703), `MRIcomputeOptimalLinearXform` (7231-7489).
//!
//! `MRIcomputeOptimalLinearXform` compares 46,656 transforms in each round, one after the other;
//! each comparison stands alone, so they run on the run's threads, and the best one is looked for in
//! FreeSurfer's order.

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::FS_1804;
use larmorx_freesurfer_core::fs_vnl::FsFunctions;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::{
    X_ROTATION, Y_ROTATION, Z_ROTATION, matrix_alloc_rotation, matrix_inverse,
};
use larmorx_freesurfer_core::numerics::{NrMatrix, open_powell};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_filter::fastmarch::{DTRANS_MODE_SIGNED, mri_distance_transform};
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, Mri};
use larmorx_freesurfer_mri::voxel::{mri_bounding_box, mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::{Pair, mri_binarize, mri_label_val_range, mri_val_range};
use larmorx_freesurfer_volume::cma::Left_Lateral_Ventricle;
use larmorx_freesurfer_volume::coords::center_of_mass;
use larmorx_freesurfer_volume::labels::{mri_count_nonzero_in_nbhd, mri_count_thresh_in_nbhd};
use larmorx_freesurfer_volume::mriset::mri_erode;
use larmorx_freesurfer_volume::sample::{VolumeSampler, sample_volume};
use larmorx_freesurfer_volume::voxlist::vlst_create;
use larmorx_freesurfer_volume::xform::mri_linear_transform;

/// `WSIZE`: the window of [`expand_ventricle`].
const WSIZE: i32 = 7;
/// `TOL` and `NPARMS`: Powell's.
const TOL: f64 = 1e-5;
const NPARMS: usize = 12;

/// A crash's status (SIGSEGV).
fn crash<T>(m: Option<T>) -> Result<T, Fatal> {
    m.ok_or(Fatal::Exit(139))
}

/// `MRIerode(mri, mri)`.
fn erode(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    m: &mut Mri,
) -> Result<(), Fatal> {
    mri_erode(g, out, err, Pair::Same(m)).map(drop)
}

/// `expand_ventricle(mri, mri_image, mri, thresh, 26, xdir)`: a voxel beside the filled ones (49 of
/// the 343 around it filled) with at most 2 of the 343 above `thresh` is filled; passes over the
/// filled voxels' box, one voxel larger (along x on one side only: towards larger x with `xdir`, else
/// towards smaller), while each fills at least as many as the one before.
fn expand_ventricle(
    g: &mut Globals,
    err: &mut dyn Write,
    vent: &mut Mri,
    mri: &Mri,
    thresh: f32,
    xdir: bool,
) -> Result<(), Fatal> {
    let cube = WSIZE * WSIZE * WSIZE;
    let mut nfilled = 0;
    loop {
        let (_, b) = mri_bounding_box(g, err, vent, 0)?;
        let prev = nfilled;
        let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
        let (xmin, xmax) = if xdir {
            (b.x.max(0), (b.x + b.dx).min(w - 1))
        } else {
            ((b.x - 1).max(0), (b.x + b.dx - 1).min(w - 1))
        };
        let (ymin, ymax) = ((b.y - 1).max(0), (b.y + b.dy).min(h - 1));
        let (zmin, zmax) = ((b.z - 1).max(0), (b.z + b.dz).min(d - 1));
        let mut fill = Vec::new();
        for x in xmin..=xmax {
            for y in ymin..=ymax {
                for z in zmin..=zmax {
                    if mri_get_vox_val(g, err, vent, x, y, z, 0, 0)? > 0.0
                        || mri_count_nonzero_in_nbhd(g, err, vent, WSIZE, x, y, z)? < WSIZE * WSIZE
                    {
                        continue;
                    }
                    let above = mri_count_thresh_in_nbhd(g, err, mri, WSIZE, x, y, z, thresh)?;
                    if cube - above >= cube - 2 {
                        fill.push([x, y, z]);
                    }
                }
            }
        }
        nfilled = fill.len();
        for [x, y, z] in fill {
            mri_set_vox_val(g, err, vent, x, y, z, 0, 1.0, 0)?;
        }
        if nfilled == 0 || nfilled < prev {
            return Ok(());
        }
    }
}

/// The voxels of a list, each with its value in the volume compared.
struct Side<'a> {
    xyz: Vec<[f32; 3]>,
    val: Vec<f64>,
    mri: &'a Mri,
}

/// `VLSTcreate(mask, low, high, NULL, 0, 0)` with `mri2` `mri`.
fn side<'a>(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    mask: &Mri,
    range: [f32; 2],
    mri: &'a Mri,
) -> Result<Side<'a>, Fatal> {
    let l = vlst_create(g, out, err, mask, range[0], range[1], None, 0, false)?;
    let n = l.nvox.max(0) as usize;
    let (mut xyz, mut val) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..n {
        let (x, y, z) = (l.xi[i], l.yi[i], l.zi[i]);
        xyz.push([x as f32, y as f32, z as f32]);
        val.push(f64::from(mri_get_vox_val(g, err, mri, x, y, z, 0, 0)?));
    }
    Ok(Side { xyz, val, mri })
}

/// The sum of the squared differences of `a`'s values (times `scale`) and `b`'s volume at `m` times `a`'s voxels
/// (clamped into the volume), added to `sse`.
fn add_differences(
    g: &mut Globals,
    err: &mut dyn Write,
    a: &Side,
    b: &Side,
    m: &Matrix,
    sse0: f64,
    scale: f64,
) -> f64 {
    let v = &b.mri.vg;
    let hi = [v.width - 1, v.height - 1, v.depth - 1].map(f64::from);
    let sampler = VolumeSampler::new(b.mri);
    let mut row = [[0.0f32; 4]; 3];
    for (r, row) in row.iter_mut().enumerate() {
        for (c, x) in row.iter_mut().enumerate() {
            *x = m.relt(r as i32 + 1, c as i32 + 1);
        }
    }
    let mut total = sse0;
    for (p, &d1) in a.xyz.iter().zip(&a.val) {
        let q: [f64; 3] = std::array::from_fn(|r| {
            let l = &row[r];
            // MatrixMultiply: a `float` sum
            let mut t = sse::mul(p[0], l[0]);
            t = sse::add(t, sse::mul(p[1], l[1]));
            t = sse::add(t, sse::mul(p[2], l[2]));
            let x = f64::from(sse::add(t, l[3]));
            if x < 0.0 {
                0.0
            } else if x >= hi[r] {
                hi[r]
            } else {
                x
            }
        });
        let d2 = match sampler
            .as_ref()
            .and_then(|s| s.try_sample(b.mri, q[0], q[1], q[2], 0))
        {
            Some(v) => v,
            None => {
                let mut v = 0.0;
                sample_volume(g, err, b.mri, q[0], q[1], q[2], &mut v);
                v
            }
        };
        let e = sse::sub64(sse::mul64(scale, d1), d2);
        total = sse::add64(total, sse::mul64(e, e));
    }
    total
}

/// `compute_likelihood(vl_source, vl_target, m_L, 1, map_both_ways)`: minus the root mean square
/// difference (the mean over both lists' voxels) of the source and the target at `m_L`, and with
/// `both` of the target and the source at its inverse; -10,000 a voxel for a singular `m_L`. The
/// source's values are taken times `scale`.
fn likelihood(
    g: &mut Globals,
    err: &mut dyn Write,
    source: &Side,
    target: &Side,
    m: &Matrix,
    both: bool,
    scale: f64,
) -> Result<f64, Fatal> {
    let n = (source.xyz.len() + target.xyz.len()) as f64;
    let mut sink = Vec::new();
    let Some(inv) = matrix_inverse(g, &mut sink, err, Some(m), None)?.into_new() else {
        return Ok(sse::mul64(-n, 1e4));
    };
    let mut t = add_differences(g, err, source, target, m, 0.0, scale);
    if both {
        t = add_differences(g, err, target, source, &inv, t, 1.0);
    }
    Ok(-sse::sqrt64(sse::div64(t, n)))
}

/// The transform of Powell's 12 numbers: the translations, then the 3 x 3 part row by row.
fn powell_matrix(p: &[f32]) -> Matrix {
    let mut m = Matrix::real(4, 4);
    for r in 1..=3i32 {
        m.set_relt(r, 4, p[r as usize]);
        for c in 1..=3i32 {
            m.set_relt(r, c, p[(3 * r + c) as usize]);
        }
    }
    m.set_relt(4, 4, 1.0);
    m
}

/// `compute_powell_sse`. FS-1804: it reads a 13th number, the intensities' scale, which this caller
/// does not search for: the minimizer's array has 12, and the place after them is never written. In
/// the official program it holds 0 (observed), so the source's distances count as 0; by default the
/// scale is 1, the value the caller set.
struct Cost<'a> {
    g: Globals,
    scale: f64,
    source: &'a Side<'a>,
    target: &'a Side<'a>,
    fatal: Option<Fatal>,
}

impl FsFunctions for Cost<'_> {
    fn function(&mut self, p: &[f32]) -> f32 {
        let mut e = Vec::new();
        let m = powell_matrix(p);
        match likelihood(
            &mut self.g,
            &mut e,
            self.source,
            self.target,
            &m,
            true,
            self.scale,
        ) {
            Ok(v) => -v as f32,
            Err(f) => {
                self.fatal = Some(f);
                0.0
            }
        }
    }

    fn ended(&self) -> bool {
        self.fatal.is_some()
    }
}

/// `powell_minimize(vl_source, vl_target, mat, NULL, NULL, 1)`: Powell's method from `m` along the 12
/// axes, again from its end (each time along the axes) while the cost falls by more than `TOL` of
/// itself.
fn powell_minimize(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    source: &Side,
    target: &Side,
    m: &mut Matrix,
) -> Result<(), Fatal> {
    let mut p = vec![0.0f32; NPARMS + 2];
    for r in 1..=3i32 {
        p[r as usize] = m.relt(r, 4);
        for c in 1..=3i32 {
            p[(3 * r + c) as usize] = m.relt(r, c);
        }
    }
    p[NPARMS + 1] = 1.0;
    g.notices.add(
        &FS_1804,
        "MRIpowellAlignImages: the scale of the ventricles' distances",
    );
    let mut cost = Cost {
        g: g.clone(),
        scale: if g.notices.reproduce() { 0.0 } else { 1.0 },
        source,
        target,
        fatal: None,
    };
    let mut run = |g: &mut Globals, p: &mut [f32]| -> Result<f32, Fatal> {
        let n = NPARMS as i64 + 1;
        let mut xi = NrMatrix::new(1, n, 1, n);
        for i in 1..=n {
            xi[(i, i)] = 1.0;
        }
        let (mut iter, mut fret) = (0, 0.0f32);
        open_powell(
            g,
            out,
            err,
            p,
            Some(&mut xi),
            NPARMS as i32,
            TOL as f32,
            &mut iter,
            &mut fret,
            &mut cost,
        )?;
        match cost.fatal.take() {
            Some(f) => Err(f),
            None => Ok(fret),
        }
    };
    let mut fret = run(g, &mut p)?;
    loop {
        let fstart = fret;
        fret = run(g, &mut p)?;
        *m = powell_matrix(&p);
        let gain = sse::div(sse::sub(fstart, fret), fstart);
        if f64::from(gain) < TOL || fret.partial_cmp(&fstart) != Some(std::cmp::Ordering::Less) {
            return Ok(());
        }
    }
}

/// The range one of the search's three quantities is looked for in, and how many places.
#[derive(Clone, Copy)]
struct Span {
    min: f32,
    max: f32,
    steps: f32,
}

impl Span {
    /// `(max - min) / (steps - 1)`, a `float` kept as a `double`.
    fn delta(self) -> f64 {
        f64::from(sse::div(
            sse::sub(self.max, self.min),
            sse::sub(self.steps, 1.0),
        ))
    }

    /// The places from `min`, `delta` added each time (in `double`), up to `max`.
    fn places(self, delta: f64) -> Vec<f64> {
        let mut v = Vec::new();
        let mut x = f64::from(self.min);
        while x <= f64::from(self.max) {
            v.push(x);
            x = sse::add64(x, delta);
        }
        v
    }

    /// The middle half.
    fn halve(&mut self) {
        let mean = f64::from(sse::div(sse::add(self.max, self.min), 2.0));
        let delta = f64::from(sse::div(sse::sub(self.max, self.min), 4.0));
        self.min = sse::sub64(mean, delta) as f32;
        self.max = sse::add64(mean, delta) as f32;
    }
}

/// `MatrixMultiply(a, b, NULL)` of two 4 x 4 matrices.
fn times(g: &mut Globals, a: &Matrix, b: &Matrix) -> Result<Matrix, Fatal> {
    let (mut o, mut e) = (Vec::new(), Vec::new());
    crash(matrix_multiply(g, &mut o, &mut e, Some(a), Some(b), None)?.into_new())
}

/// The scale and the rotation of [`compute_optimal_linear_xform`], each about the source's
/// centre.
struct Centred {
    origin: Matrix,
    inverse: Matrix,
}

impl Centred {
    /// `m` about the centre.
    fn about(&self, g: &mut Globals, m: &Matrix) -> Result<Matrix, Fatal> {
        let t = times(g, m, &self.inverse)?;
        times(g, &self.origin, &t)
    }

    fn scale(&self, g: &mut Globals, s: [f64; 3]) -> Result<Matrix, Fatal> {
        let mut m = Matrix::real(4, 4);
        for (i, x) in s.into_iter().enumerate() {
            m.set_relt(i as i32 + 1, i as i32 + 1, x as f32);
        }
        m.set_relt(4, 4, 1.0);
        self.about(g, &m)
    }
}

/// `MatrixReallocRotation(4, angle, which, m)`.
fn rotation(g: &mut Globals, angle: f64, which: i32) -> Result<Matrix, Fatal> {
    let (mut o, mut e) = (Vec::new(), Vec::new());
    crash(matrix_alloc_rotation(g, &mut o, &mut e, 4, angle as f32, which)?.into_new())
}

/// `DIAG_WRITE`'s volumes of a search: the source moved by the transform so far.
struct Snapshot<'a> {
    env: &'a Environment,
    dir: Option<&'a Path>,
    base: String,
}

impl Snapshot<'_> {
    fn write(
        &self,
        g: &mut Globals,
        out: &mut dyn Write,
        err: &mut dyn Write,
        source: &Mri,
        m: &Matrix,
        what: &str,
    ) -> Result<(), Fatal> {
        let mut moved =
            crash(mri_linear_transform(g, out, err, source, None, Some(m))?.into_new())?;
        let name = format!("{}_{what}.mgz", self.base);
        let _ = writeln!(out, "writing snapshot to {name}");
        let intent = MGZ_INTENT_UNKNOWN;
        mri_write(
            g, out, err, self.env, self.dir, &mut moved, &name, None, intent,
        )?;
        Ok(())
    }
}

/// `MRIcomputeOptimalLinearXform(mri_source, mri_target, m_L, <the spans>, nreductions, base, 0)`:
/// every combination of the spans' scales, rotations and translations before `m`, the best one
/// (the first with the largest [`likelihood`] so far) multiplied into `m`; again until no better one is
/// found, then in halved spans, `nreductions` times. `diag`: the volumes `DIAG_WRITE` leaves.
#[allow(clippy::too_many_arguments)]
fn compute_optimal_linear_xform(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    [mri_source, mri_target]: [&Mri; 2],
    m: &mut Matrix,
    [mut angle, mut scale, mut trans]: [Span; 3],
    nreductions: i32,
    diag: Option<&Snapshot>,
) -> Result<(), Fatal> {
    let (_, centre) = center_of_mass(g, err, mri_source, 0)?;
    let mut c = Centred {
        origin: Matrix::real(4, 4),
        inverse: Matrix::real(4, 4),
    };
    for i in 1..=4 {
        c.origin.set_relt(i, i, 1.0);
        c.inverse.set_relt(i, i, 1.0);
    }
    for (i, &x) in centre.iter().enumerate() {
        c.origin.set_relt(i as i32 + 1, 4, x as f32);
        c.inverse.set_relt(i as i32 + 1, 4, -(x as f32));
    }
    let (_, _, fmax) = mri_val_range(g, err, mri_source)?;
    let source = side(
        g,
        out,
        err,
        mri_source,
        [1.0, sse::add(fmax, 1.0)],
        mri_source,
    )?;
    let (_, _, fmax) = mri_val_range(g, err, mri_target)?;
    let target = side(
        g,
        out,
        err,
        mri_target,
        [1.0, sse::add(fmax, 1.0)],
        mri_target,
    )?;
    let mut best = likelihood(g, err, &source, &target, m, false, 1.0)?;
    if let Some(s) = diag {
        s.write(g, out, err, mri_source, m, "init")?;
    }
    let (mut nreduced, mut round) = (0, 0);
    let nt = g.threads.max(1);
    while nreduced <= nreductions {
        let mut d = scale.delta();
        if d.abs() < f64::from(f32::EPSILON) {
            d = f64::from(scale.max);
        }
        let scales = scale.places(d);
        let angles = angle.places(angle.delta());
        let shifts = trans.places(trans.delta());
        // `R L` of every rotation is the same for every scale; the scales' and rotations' jobs in
        // FreeSurfer's order
        let mut rotations = Vec::new();
        for &x in &angles {
            let rx = rotation(g, x, X_ROTATION)?;
            for &y in &angles {
                let ry = rotation(g, y, Y_ROTATION)?;
                let ryx = times(g, &ry, &rx)?;
                for &z in &angles {
                    let rz = rotation(g, z, Z_ROTATION)?;
                    let r = times(g, &rz, &ryx)?;
                    rotations.push(([x, y, z], c.about(g, &r)?));
                }
            }
        }
        let mut jobs = Vec::new();
        for &x in &scales {
            for &y in &scales {
                for &z in &scales {
                    let s = [x, y, z];
                    let ms = c.scale(g, s)?;
                    for r in 0..rotations.len() {
                        jobs.push((s, ms.clone(), r, g.clone()));
                    }
                }
            }
        }
        let found = {
            let (source, target, l, rotations, shifts) =
                (&source, &target, &*m, &rotations, &shifts);
            team::map(nt, jobs, |(s, ms, r, mut g)| {
                let sr = times(&mut g, &ms, &rotations[r].1)?;
                let srl = times(&mut g, &sr, l)?;
                let mut top: Option<(f64, [f64; 3])> = None;
                let mut t = Matrix::real(4, 4);
                (1..=4).for_each(|i| t.set_relt(i, i, 1.0));
                for &x in shifts {
                    t.set_relt(1, 4, x as f32);
                    for &y in shifts {
                        t.set_relt(2, 4, y as f32);
                        for &z in shifts {
                            t.set_relt(3, 4, z as f32);
                            let m = times(&mut g, &t, &srl)?;
                            let mut e = Vec::new();
                            let p = likelihood(&mut g, &mut e, source, target, &m, false, 1.0)?;
                            // the first of the largest: what FreeSurfer's running maximum keeps
                            if !p.is_nan() && top.is_none_or(|(q, _)| p > q) {
                                top = Some((p, [x, y, z]));
                            }
                        }
                    }
                }
                Ok::<_, Fatal>((s, r, top))
            })
        };
        let mut won = ([1.0f64; 3], [0.0f64; 3], [0.0f64; 3]);
        let mut better = false;
        for f in found {
            let (s, r, top) = f?;
            if let Some((p, t)) = top
                && p > best
            {
                better = true;
                best = p;
                won = (s, rotations[r].0, t);
            }
        }
        let (s, r, t) = won;
        let ms = c.scale(g, s)?;
        let [rx, ry, rz] = [
            rotation(g, r[0], X_ROTATION)?,
            rotation(g, r[1], Y_ROTATION)?,
            rotation(g, r[2], Z_ROTATION)?,
        ];
        let ryx = times(g, &ry, &rx)?;
        let mr = times(g, &rz, &ryx)?;
        let mr = c.about(g, &mr)?;
        let sr = times(g, &ms, &mr)?;
        let srl = times(g, &sr, m)?;
        let mut mt = Matrix::real(4, 4);
        (1..=4).for_each(|i| mt.set_relt(i, i, 1.0));
        for (i, x) in t.into_iter().enumerate() {
            mt.set_relt(i as i32 + 1, 4, x as f32);
        }
        *m = times(g, &mt, &srl)?;
        if let Some(s) = diag {
            s.write(g, out, err, mri_source, m, &format!("iter{round}"))?;
        }
        round += 1;
        if better {
            continue;
        }
        nreduced += 1;
        if nreduced <= nreductions {
            let _ = writeln!(
                out,
                "no new mimimum found, reduction {nreduced} of {nreductions}"
            );
        } else {
            let _ = writeln!(out, "terminating search");
        }
        let mean = f64::from(sse::div(sse::add(scale.max, scale.min), 2.0));
        let delta = f64::from(sse::div(sse::sub(scale.max, scale.min), 4.0));
        if sse::sub64(mean, delta) < 1.0 {
            scale.min = sse::sub64(mean, delta) as f32;
        }
        if sse::add64(mean, delta) > 1.0 {
            scale.max = sse::add64(mean, delta) as f32;
        }
        trans.halve();
        angle.halve();
    }
    Ok(())
}

/// `initialize_ventricle_alignment(mri_seg, mri, m_L, base, border, label)`: `m`, the transform a
/// lateral ventricle's alignment starts from. The atlas's ventricle eroded `border` times and the
/// image's, grown from the atlas's core ([`expand_ventricle`]), are compared by their distance maps
/// (`MRIpowellAlignImages`), then the structure's volume and the image by two searches (20 degrees,
/// scales 0.75 to 1.5, 10 voxels; then 5 degrees, 0.8 to 1.2, 5 voxels). The two ventricles and their
/// distance maps stay in the run's folder (`gv.mgz`, `v.mgz`, `gvd.mgz`, `vd.mgz`), as FreeSurfer
/// leaves them.
#[allow(clippy::too_many_arguments)]
pub(crate) fn initialize_ventricle_alignment(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    seg: &Mri,
    mri: &Mri,
    m: &mut Matrix,
    border: i32,
    label: i32,
    diag_base: Option<&str>,
) -> Result<(), Fatal> {
    let _ = writeln!(
        out,
        "Handling expanded ventricles... (gca::initialize_ventricle_alignment)"
    );
    let mut atlas = crash(mri_binarize(g, out, err, Pair::New(seg), 1.0, 0.0, 1.0)?.into_new())?;
    for _ in 0..border {
        erode(g, out, err, &mut atlas)?;
    }
    // fill_ventricles: `border` is -1 by now, one erosion
    let mut vent = crash(mri_erode(g, out, err, Pair::New(seg))?.into_new())?;
    mri_binarize(g, out, err, Pair::Same(&mut vent), 1.0, 0.0, 1.0)?;
    let (_, _, fmax) = mri_label_val_range(g, err, mri, &vent, 1)?;
    let left = label == Left_Lateral_Ventricle;
    expand_ventricle(g, err, &mut vent, mri, fmax, left)?;
    let mut dist = |g: &mut Globals, v: &Mri| -> Result<Mri, Fatal> {
        let far = v.vg.width as f32;
        let mode = DTRANS_MODE_SIGNED;
        crash(mri_distance_transform(g, out, err, env, v, None, 1, far, mode, None)?.into_new())
    };
    let mut vent_dist = dist(g, &vent)?;
    let mut atlas_dist = dist(g, &atlas)?;
    for (v, name) in [
        (&mut atlas, "gv.mgz"),
        (&mut vent, "v.mgz"),
        (&mut atlas_dist, "gvd.mgz"),
        (&mut vent_dist, "vd.mgz"),
    ] {
        mri_write(g, out, err, env, dir, v, name, None, MGZ_INTENT_UNKNOWN)?;
    }
    {
        let target = side(g, out, err, &vent, [1.0, 2.0], &vent_dist)?;
        let source = side(g, out, err, &atlas, [1.0, 2.0], &atlas_dist)?;
        powell_minimize(g, out, err, &source, &target, m)?;
    }
    drop((atlas, vent, atlas_dist, vent_dist));
    let rad = |d: f64| {
        let pi2 = sse::mul64(2.0, std::f64::consts::PI);
        sse::div64(sse::mul64(pi2, d), 360.0) as f32
    };
    let diag = diag_base.map(|b| Snapshot {
        env,
        dir,
        base: format!("{b}_label{label}"),
    });
    let span = |min: f32, max: f32, steps: f32| Span { min, max, steps };
    for (a, scale, t) in [(20.0, [0.75, 1.5], 10.0), (5.0, [0.8, 1.2], 5.0)] {
        let (n, k) = if a > 10.0 { (4.0, 4) } else { (3.0, 3) };
        compute_optimal_linear_xform(
            g,
            out,
            err,
            [seg, mri],
            m,
            [
                span(-rad(a), rad(a), 3.0),
                span(scale[0], scale[1], n),
                span(-t, t, 3.0),
            ],
            k,
            diag.as_ref(),
        )?;
    }
    Ok(())
}
