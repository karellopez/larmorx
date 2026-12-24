// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Volumes made from nothing or from a grid alone (`mri_volsynth`, which `fscalc` runs; wave 3.5's
//! track F), translated from FreeSurfer 8.2.0: `MRIdrand48` (`utils/mri.cpp` 13802),
//! `MRIsphereMask` (`utils/mriset.cpp` 3308), `MRIsetBoundingBox` (3360), `MRIsum2All`
//! (`utils/mri2.cpp` 2378), `MRIchecker` (2499), `MRIgrid` (2546), `MRIsliceNo` (3746), `MRIcrs`
//! (3799), `fMRIaddOffset` (`utils/fmriutils.cpp` 2331) and, of `utils/randomfields.cpp`,
//! `RFsynth` (165), `RFdrawVal` (348), `RFrescale` (283), `RFglobalStats` (313) with the expected
//! means and deviations (464-522).
//!
//! The random numbers of `RFdrawVal` come from `larmorx_core::ranlux`, larmorx's clean room of
//! RANLUX389 and of the distributions FreeSurfer draws from (its own `sc_rng_*` and `sc_ran_*`
//! transcribe GSL, whose code never enters this crate: `docs/freesurfer/third-party.md` TP-03).

use std::io::Write;

use larmorx_core::defects::{FS_2005, FS_2135, Notices};
use larmorx_core::ranlux::{DrawError, Ranlux};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::pdf::pdf_tod_seed;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse::{add64, div64, mul64, sub64};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc, mri_alloc_sequence, mri_copy_header};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};

use crate::arith::mri_clone_by_space;
use crate::combine::mri_dim_mismatch;
use crate::frames::mri_const;
use crate::rows::{self, Num};

/// Every voxel of a new `float` volume `m` as `value(c, r, s, f)`.
pub fn fill_float(m: &mut Mri, value: impl Fn(i32, i32, i32, i32) -> f32) {
    let (w, h, d, nf) = (m.vg.width, m.vg.height, m.vg.depth, m.nframes);
    let Some(chunk) = m.chunk.as_mut() else {
        return;
    };
    let mut voxels = chunk.as_chunks_mut::<4>().0.iter_mut();
    for f in 0..nf {
        for s in 0..d {
            for r in 0..h {
                for c in 0..w {
                    if let Some(v) = voxels.next() {
                        *v = value(c, r, s, f).to_le_bytes();
                    }
                }
            }
        }
    }
}

/// `MRIconst(ncols, nrows, nslices, nframes, value, NULL)` ([`mri_const`]), the voxels written as a
/// block (track F relay 6: 16 million of them one by one took two thirds of `mri_volsynth --pdf
/// const`).
pub fn constant(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    dims: [i32; 4],
    value: f32,
) -> Result<Mri, Fatal> {
    if dims.iter().any(|&n| n <= 0) {
        return Ok(mri_const(g, out, err, dims, value, None)?.unwrap_new());
    }
    let [w, h, d, nf] = dims;
    let mut m = mri_alloc_sequence(g, out, err, w, h, d, MRI_FLOAT, nf)?;
    // (a new volume's voxels are zeros)
    if value.to_bits() != 0
        && let Some(chunk) = m.chunk.as_mut()
    {
        chunk.as_chunks_mut::<4>().0.fill(value.to_le_bytes());
    }
    Ok(m)
}

/// `MRIdrand48(ncols, nrows, nslices, nframes, min, max, NULL)`: a new `float` volume of
/// `(max - min) * drand48() + min` (frames outermost, then slices, rows, columns).
pub fn mri_drand48(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    dims: [i32; 4],
    min: f32,
    max: f32,
) -> Result<Mri, Fatal> {
    let [w, h, d, nf] = dims;
    let mut m = mri_alloc_sequence(g, out, err, w, h, d, MRI_FLOAT, nf)?;
    let range = max - min;
    let rng = std::cell::RefCell::new(&mut g.drand48);
    fill_float(&mut m, |_, _, _, _| {
        let u = rng.borrow_mut().drand48();
        (f64::from(range) * u + f64::from(min)) as f32
    });
    Ok(m)
}

/// `MRIsphereMask(ncols, nrows, nslices, nframes, c0, r0, s0, voxradius, val, NULL)`: `val` in
/// every frame of a voxel whose squared distance (in `int`) from the centre is not above
/// `voxradius` squared, 0 elsewhere.
#[allow(clippy::too_many_arguments)]
pub fn mri_sphere_mask(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    dims: [i32; 4],
    centre: [i32; 3],
    voxradius: f64,
    val: f64,
) -> Result<Mri, Fatal> {
    let [w, h, d, nf] = dims;
    let mut m = mri_alloc_sequence(g, out, err, w, h, d, MRI_FLOAT, nf)?;
    let r2 = voxradius * voxradius;
    let square = |x: i32, x0: i32| x.wrapping_sub(x0).wrapping_mul(x.wrapping_sub(x0));
    fill_float(&mut m, |c, r, s, _| {
        let d2 = square(c, centre[0])
            .wrapping_add(square(r, centre[1]))
            .wrapping_add(square(s, centre[2]));
        // (a radius that is no number: not above it, so inside)
        if f64::from(d2) > r2 { 0.0 } else { val as f32 }
    });
    Ok(m)
}

/// An `MRI_REGION`: its first voxel and its extent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Box3 {
    pub at: [i32; 3],
    pub size: [i32; 3],
}

/// `MRIsetBoundingBox(template, region, InVal, OutVal)`: a one-frame `float` volume of the
/// template's grid, `InVal` from the region's first voxel to its first plus its extent (that voxel
/// included), `OutVal` elsewhere. A negative first voxel is 0, a negative extent the template's.
/// `None` after `ERROR: MRIsegBoundingBox: region <x|x2> >= <width>` (standard output) for a
/// region that starts or ends outside.
pub fn mri_set_bounding_box(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    template: &Mri,
    region: &mut Box3,
    in_val: f64,
    out_val: f64,
) -> Result<Option<Mri>, Fatal> {
    let dims = [template.vg.width, template.vg.height, template.vg.depth];
    const NAMES: [(&str, &str); 3] = [("x", "width"), ("y", "height"), ("z", "depth")];
    for ((at, size), dim) in region.at.iter_mut().zip(&mut region.size).zip(dims) {
        *at = (*at).max(0);
        if *size < 0 {
            *size = dim;
        }
    }
    for k in 0..3 {
        if region.at[k] >= dims[k] {
            let (x, w) = NAMES[k];
            let _ = writeln!(out, "ERROR: MRIsegBoundingBox: region {x} >= {w}");
            return Ok(None);
        }
    }
    let last: [i32; 3] = std::array::from_fn(|k| region.at[k].wrapping_add(region.size[k]));
    for k in 0..3 {
        if last[k] >= dims[k] {
            let (x, w) = NAMES[k];
            let _ = writeln!(out, "ERROR: MRIsegBoundingBox: region {x}2 >= {w}");
            return Ok(None);
        }
    }
    let mut m = mri_clone_by_space(g, out, err, template, MRI_FLOAT, 1)?;
    let at = region.at;
    fill_float(&mut m, |c, r, s, _| {
        let inside = [c, r, s]
            .iter()
            .enumerate()
            .all(|(k, &x)| x >= at[k] && x <= last[k]);
        (if inside { in_val } else { out_val }) as f32
    });
    Ok(Some(m))
}

/// `MRIsum2All(mri)`: the sum of every voxel's square (columns outermost, frames innermost).
pub fn mri_sum2_all(g: &mut Globals, err: &mut dyn Write, m: &Mri) -> Result<f64, Fatal> {
    let mut sum = 0.0f64;
    for c in 0..m.vg.width {
        for r in 0..m.vg.height {
            for s in 0..m.vg.depth {
                for f in 0..m.nframes {
                    let v = f64::from(mri_get_vox_val(g, err, m, c, r, s, f, 0)?);
                    sum = add64(sum, mul64(v, v));
                }
            }
        }
    }
    Ok(sum)
}

/// A new `float` volume of `nframes` frames on `src`'s grid with its header.
fn like(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    nframes: i32,
) -> Result<Mri, Fatal> {
    let v = &src.vg;
    let mut m = mri_alloc_sequence(g, out, err, v.width, v.height, v.depth, MRI_FLOAT, nframes)?;
    mri_copy_header(g, out, err, src, Some(&mut m))?;
    m.mtype = MRI_FLOAT;
    Ok(m)
}

/// `MRIchecker(mri, NULL)`: a checkerboard on `mri`'s grid and frames: 1 in even columns and 2 in
/// odd ones, 2 more in odd rows, negative in odd slices, ten times as much in odd frames.
pub fn mri_checker(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
) -> Result<Mri, Fatal> {
    let mut m = like(g, out, err, src, src.nframes)?;
    fill_float(&mut m, |c, r, s, f| {
        let v = 1.0 + (c % 2) as f32 + 2.0 * (r % 2) as f32;
        let v = if s % 2 == 0 { v } else { -v };
        if f % 2 == 0 { v } else { 10.0 * v }
    });
    Ok(m)
}

/// `MRIgrid(mri, dc, dr, ds, val, NULL)`: `val` at every `dc`-th column, `dr`-th row and `ds`-th
/// slice of `mri`'s grid (spacings above 0) in every frame, 0 elsewhere.
pub fn mri_grid(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    spacing: [i32; 3],
    val: f32,
) -> Result<Mri, Fatal> {
    let mut m = like(g, out, err, src, src.nframes)?;
    let [dc, dr, ds] = spacing.map(|d| d.max(1));
    fill_float(&mut m, |c, r, s, _| {
        if c % dc == 0 && r % dr == 0 && s % ds == 0 {
            val
        } else {
            0.0
        }
    });
    Ok(m)
}

/// `MRIsliceNo(in, NULL)`: a one-frame `float` volume of each voxel's slice number.
pub fn mri_slice_no(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
) -> Result<Mri, Fatal> {
    let v = &src.vg;
    let mut m = mri_alloc(g, out, err, v.width, v.height, v.depth, MRI_FLOAT)?;
    mri_copy_header(g, out, err, src, Some(&mut m))?;
    fill_float(&mut m, |_, _, s, _| s as f32);
    Ok(m)
}

/// `MRIcrs(in, NULL)`: a `float` volume of three frames: each voxel's column, row and slice.
pub fn mri_crs(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
) -> Result<Mri, Fatal> {
    let mut m = like(g, out, err, src, 3)?;
    fill_float(&mut m, |c, r, s, f| [c, r, s][f as usize % 3] as f32);
    Ok(m)
}

/// `fMRIaddOffset(in, offset, NULL, in)`: frame 0 of `offset` added to every frame in place. An
/// offset of another extent: `ERROR: fMRIaddOffset: input/offset dim mismatch` (standard output)
/// and `Null`.
pub fn fmri_add_offset(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    vol: &mut Mri,
    offset: &Mri,
) -> Result<Ret<Mri>, Fatal> {
    if mri_dim_mismatch(vol, offset, false) != 0 {
        let _ = writeln!(out, "ERROR: fMRIaddOffset: input/offset dim mismatch");
        return Ok(Ret::Null);
    }
    for f in 0..vol.nframes {
        for s in 0..vol.vg.depth {
            for r in 0..vol.vg.height {
                for c in 0..vol.vg.width {
                    let o = f64::from(mri_get_vox_val(g, err, offset, c, r, s, 0, 0)?);
                    let v = f64::from(mri_get_vox_val(g, err, vol, c, r, s, f, 0)?);
                    mri_set_vox_val(g, err, vol, c, r, s, f, add64(v, o) as f32, 0)?;
                }
            }
        }
    }
    Ok(Ret::Given)
}

/// A distribution `RFdrawVal` draws from (`RFS`' name and parameters).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    /// `gaussian`: mean, standard deviation.
    Gaussian(f64, f64),
    /// `t`: degrees of freedom.
    T(f64),
    /// `F`: numerator's and denominator's degrees of freedom.
    F(f64, f64),
    /// `chi2`: degrees of freedom.
    Chi2(f64),
}

/// `RFspecInit(seed)`'s generator: RANLUX389 seeded with `seed`, or with `PDFtodSeed`'s for 0
/// (FS-29).
pub fn rf_generator(g: &mut Globals, seed: u64) -> Ranlux {
    let seed = if seed == 0 { pdf_tod_seed(g) } else { seed };
    Ranlux::new(seed, g.mode())
}

/// `RFsynth(rf, rfs, NULL)`: every voxel of the `float` volume a draw (columns outermost, frames
/// innermost: `RFdrawVal`). A draw that gives no number ends it (the spec's texts). The
/// generator's notices join the run's.
pub fn rf_synth(
    g: &mut Globals,
    err: &mut dyn Write,
    rf: &mut Mri,
    rng: &mut Ranlux,
    field: Field,
) -> Result<Result<(), DrawError>, Fatal> {
    let mut end = Ok(());
    'voxels: for c in 0..rf.vg.width {
        for r in 0..rf.vg.height {
            for s in 0..rf.vg.depth {
                for f in 0..rf.nframes {
                    let v = match field {
                        Field::Gaussian(mean, std) => rng.gaussian(std).map(|v| add64(v, mean)),
                        Field::T(dof) => rng.tdist(dof),
                        Field::F(num, den) => rng.fdist(num, den),
                        Field::Chi2(dof) => rng.chisq(dof),
                    };
                    match v {
                        Ok(v) => {
                            if !rf.put_voxel_bits(c, r, s, f, (v as f32).to_bits()) {
                                mri_set_vox_val(g, err, rf, c, r, s, f, v as f32, 0)?;
                            }
                        }
                        Err(e) => {
                            end = Err(e);
                            break 'voxels;
                        }
                    }
                }
            }
        }
    }
    take_notices(&mut g.notices, rng);
    Ok(end)
}

fn take_notices(notices: &mut Notices, rng: &mut Ranlux) {
    for n in rng.take_notices() {
        notices.add(n.defect, n.detail);
    }
}

/// `RFglobalStats(rf, NULL, ...)`'s mean and standard deviation over every voxel and frame.
fn global_stats(g: &mut Globals, err: &mut dyn Write, m: &Mri) -> Result<(f64, f64), Fatal> {
    let (mut sum, mut sumsq, mut nv) = (0.0f64, 0.0f64, 0i64);
    for c in 0..m.vg.width {
        for r in 0..m.vg.height {
            for s in 0..m.vg.depth {
                for f in 0..m.nframes {
                    let v = f64::from(mri_get_vox_val(g, err, m, c, r, s, f, 0)?);
                    sum = add64(sum, v);
                    sumsq = add64(sumsq, mul64(v, v));
                    nv += 1;
                }
            }
        }
    }
    let mean = div64(sum, nv as f64);
    let var = sub64(div64(sumsq, nv as f64), mul64(mean, mean));
    Ok((mean, var.sqrt()))
}

/// The mean and the standard deviation of the distribution.
fn expected(field: Field) -> (f64, f64) {
    match field {
        Field::Gaussian(mean, std) => (mean, std),
        Field::T(dof) => (0.0, div64(dof, sub64(dof, 2.0)).sqrt()),
        Field::F(n, d) => {
            let e = d - 2.0;
            let var = 2.0 * (d * d) * (n + d - 2.0) / (n * (e * e) * (d - 4.0));
            (d / e, var.sqrt())
        }
        Field::Chi2(dof) => (dof, mul64(2.0, dof).sqrt()),
    }
}

/// `RFrescale(rf, rfs, NULL, rf)`: the volume shifted and scaled in place to the mean and standard
/// deviation of a distribution: `drawn`'s; with `reproduce` those FreeSurfer takes, `rfs`' (the
/// last distribution drawn from, of a ratio its denominator's), and for `F` the t distribution's
/// of the numerator's degrees of freedom (FS-2005, noted where the two differ).
pub fn rf_rescale(
    g: &mut Globals,
    err: &mut dyn Write,
    m: &mut Mri,
    drawn: Field,
    rfs: Field,
) -> Result<(), Fatal> {
    if !m.cmdlines.is_empty() {
        g.notices.add(
            &FS_2135,
            format!("RFrescale: the {} command lines kept", m.cmdlines.len()),
        );
    }
    let theirs = expected(match rfs {
        Field::F(n, _) => Field::T(n),
        other => other,
    });
    let ours = expected(drawn);
    if theirs != ours {
        g.notices.add(
            &FS_2005,
            format!(
                "RFrescale: the mean and standard deviation {} and {} (FreeSurfer's), {} and {} (the distribution's)",
                theirs.0, theirs.1, ours.0, ours.1
            ),
        );
    }
    let (mean, std) = if g.notices.reproduce() { theirs } else { ours };
    let (gmean, gstd) = global_stats(g, err, m)?;
    let scale = div64(std, gstd);
    for f in 0..m.nframes {
        for s in 0..m.vg.depth {
            for r in 0..m.vg.height {
                for c in 0..m.vg.width {
                    let v = f64::from(mri_get_vox_val(g, err, m, c, r, s, f, 0)?);
                    let v = add64(mul64(sub64(v, gmean), scale), mean);
                    mri_set_vox_val(g, err, m, c, r, s, f, v as f32, 0)?;
                }
            }
        }
    }
    Ok(())
}

/// `MRIFseq_vox(m, c, r, s, f) = v` (`at`: column, row, slice, frame) of a `float` volume, through
/// its row pointers (FS-289, FS-290 for a voxel outside).
pub fn set_at(g: &mut Globals, what: &str, m: &mut Mri, at: [i32; 4], v: f32) {
    let [c, r, sl] = place(m, at);
    rows::write(g, what, m, sl, r, c, MRI_FLOAT, Num::F(v));
}

/// `MRIFseq_vox(m, c, r, s, f) += v`, as [`set_at`].
pub fn add_at(g: &mut Globals, what: &str, m: &mut Mri, at: [i32; 4], v: f32) {
    let [c, r, sl] = place(m, at);
    let was = rows::read(g, what, m, sl, r, c, MRI_FLOAT).f();
    rows::write(g, what, m, sl, r, c, MRI_FLOAT, Num::F(was + v));
}

/// The column, the row and the slice of the row pointers (`s + f depth`).
fn place(m: &Mri, at: [i32; 4]) -> [i64; 3] {
    let [c, r, s, f] = at.map(i64::from);
    [c, r, s + f * i64::from(m.vg.depth)]
}
