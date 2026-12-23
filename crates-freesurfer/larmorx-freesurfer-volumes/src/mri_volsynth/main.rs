// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_volsynth`'s `main` (`mri_volsynth.cpp` 132-553), `fMRIsqrt` and `fMRIhsynth` (1121-1208): the
//! entry point [`run`] (registered as `mri_volsynth` in the crate's `PROGRAMS`).
//!
//! The options and their report ([`super::options`]); the template's header (its size and voxels
//! replaced by `--dim`, `--res`, `--vox-size`); `Synthesizing`: the volume of `--pdf`
//! ([`synthesize`]); its geometry, the template's or the options'; `--fwhm` (in space, or `--fft`),
//! then `--rescale`; `--hsc`; `--offset`; `--spike`; `--abs`; `--precision`; `--ctab`; `Saving`: a
//! volume of the name's format, or `--curv`'s curvature file; `--sum2`.

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{
    FS_1997, FS_2000, FS_2001, FS_2002, FS_2003, FS_2004, FS_2008, FS_2009, FS_2010,
};
use larmorx_core::ranlux::DrawError;
use larmorx_freesurfer_core::diag::diag_init;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::matrix_inverse;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::sse::{add64, div64, mul64};
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_filter::conv::mri_gaussian_smooth;
use larmorx_freesurfer_filter::fft::mri_fft_gaussian;
use larmorx_freesurfer_filter::fmri::{fmri_covariance, fmri_frame};
use larmorx_freesurfer_io::colortab::ctab_read_ascii;
use larmorx_freesurfer_io::identify::{MRI_VOLUME_TYPE_UNKNOWN, string_to_type};
use larmorx_freesurfer_io::mriio::{mri_read_header, mri_read_volume, mri_write, mri_write_type};
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_FLOAT, Mri, mri_alloc_sequence, mri_copy_header,
};
use larmorx_freesurfer_mri::tkreg::xfm_crs2xyz_tkreg;
use larmorx_freesurfer_mri::vol_geom::{p0_to_cras, xfm_crs2xyz};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::curvfile::write_curvature;
use larmorx_freesurfer_surf::surfmri::copy_mri;
use larmorx_freesurfer_volume::arith::{Pair, Tri, mri_abs, mri_divide, mri_scalar_mul};
use larmorx_freesurfer_volume::frames::{mri_const, mri_randn};
use larmorx_freesurfer_volume::mri2ops::mri_index_no;
use larmorx_freesurfer_volume::resize::mri_seq_change_type;
use larmorx_freesurfer_volume::synth::{self, Field};

use super::options::{self, Options, fail, needs, usage_exit};
use crate::program::{self, Run};

/// The program's name as `argv[0]` gives it (`fscalc` runs it by name).
pub const NAME: &str = "mri_volsynth";

/// `mri_volsynth`'s entry point: its original arguments (without the program's name), the settings,
/// the two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// `(int)round(x)`.
fn round(x: f64) -> i32 {
    larmorx_freesurfer_core::cstd::double_to_int_x86(x.round())
}

/// `mri_volsynth`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    g.progname = NAME.to_owned();
    diag_init(g, r.env, r.out);
    if args.is_empty() {
        return Err(usage_exit(g, r));
    }
    let mut o = options::parse(g, r, args)?;
    let mut surf = options::check(g, r, &mut o)?;
    options::dump(g, r, &o);
    let mut template = template(g, r, &mut o)?;
    check_spike(g, r, &o, template.as_ref())?;
    let points = crs_points(g, r, &o, template.as_ref())?;
    let _ = writeln!(r.out, "Synthesizing");
    g.drand48.srand48(o.seed);
    if template.is_none() && o.dim.contains(&0) && !matches!(o.pdfname.as_str(), "cube" | "checker")
    {
        g.notices.add(
            &FS_2009,
            format!("mri_volsynth: a volume of {:?} voxels and frames", o.dim),
        );
        if !g.notices.reproduce() {
            return Err(fail(
                r,
                "ERROR: the volume has no voxels: give its size (--dim nc nr ns nf) or a template",
            ));
        }
    }
    let mut made = synthesize(g, r, &mut o, &mut template, &points)?;
    geometry(g, r, &o, template.as_ref(), &mut made.vol)?;
    smooth(g, r, &o, &mut made)?;
    let mut mri = made.vol;
    if let Some([low, high]) = o.hsc {
        heteroscedastic(g, r, &o, &mut mri, low, high)?;
    }
    if o.add_offset {
        offset(g, r, &mut o, &mut mri)?;
    }
    if o.spike_tp > 0 || o.spike_tp == 0 && !g.notices.reproduce() {
        spike(g, r, &mut mri, o.spike_tp)?;
    }
    if o.do_abs {
        let _ = writeln!(r.out, "Computing absolute value");
        mri_abs(g, r.out, r.err, Pair::Same(&mut mri))?;
    }
    if let Some(p) = &o.precision {
        let _ = writeln!(r.out, "Changing precision to {p} (no rescale)");
        match mri_seq_change_type(g, r.out, r.err, r.env, &mut mri, o.mritype, 0.0, 0.999, 1)? {
            Some(m) => mri = m,
            None => return Err(fail(r, "ERROR: MRISeqchangeType")),
        }
    }
    if let Some(f) = &o.colortablefile {
        let _ = writeln!(r.out, "Embedding ctab from {f}");
        mri.ct = ctab_read_ascii(g, r.out, r.err, r.dir, f);
        if mri.ct.is_none() {
            return Err(Fatal::Exit(1));
        }
    }
    if !o.no_output {
        let _ = writeln!(r.out, "Saving");
        let volid = o.volid.clone().unwrap_or_default();
        let failed = match surf.as_mut() {
            None => write_any_format(g, r, &mut mri, &volid, o.volfmt.as_deref())?,
            Some(surf) => {
                let _ = writeln!(r.out, "Saving in curv format");
                let dir = r.dir;
                if copy_mri(g, &mut r.io(), surf, &mri, 0, "curv")? != 0 {
                    skipped(g, r, "--curv: the thickness file is another surface's")?;
                }
                write_curvature(g, &mut r.io(), dir, surf, &volid, None)? != 0
            }
        };
        if failed {
            return Err(Fatal::Exit(1));
        }
    }
    if let Some(name) = &o.sum2file {
        let val = synth::mri_sum2_all(g, r.err, &mri)?;
        let Some(mut file) = program::OutFile::open(g, r.dir, name, false) else {
            return Err(fail(r, &format!("ERROR: opening {name}")));
        };
        let wide = |x: f64| cfmt::pad(&cfmt::f(x, 10), 20);
        let _ = writeln!(r.out, "sum2all: {}", wide(val));
        let _ = writeln!(r.out, "vrf: {}", wide(div64(1.0, val)));
        let _ = writeln!(file.text, "{}", wide(val));
        file.close(false);
    }
    Ok(())
}

/// A step that failed, after which FreeSurfer goes on (FS-2010): an error by default.
fn skipped(g: &mut Globals, r: &mut Run, what: &str) -> Result<(), Fatal> {
    g.notices.add(
        &FS_2010,
        format!("mri_volsynth: {what}: FreeSurfer goes on without the step, status 0"),
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    let _ = writeln!(r.err, "ERROR: {what}");
    Err(Fatal::Exit(1))
}

/// The template: its header (`--curv`: the thickness file, read whole), its size and voxels
/// replaced by the options', and the volume's size and voxels from it.
fn template(g: &mut Globals, r: &mut Run, o: &mut Options) -> Result<Option<Mri>, Fatal> {
    let Some(name) = o.tempid.clone() else {
        return Ok(None);
    };
    let _ = writeln!(r.out, "INFO: reading template header");
    let read = if o.curv.is_none() {
        mri_read_header(g, r.out, r.err, r.env, r.dir, &name, o.tempfmtid)?
    } else {
        mri_read_volume(g, r.out, r.err, r.env, r.dir, &name)?
    };
    let Some(mut t) = read else {
        return Err(fail(r, &format!("ERROR: reading {name} header")));
    };
    if o.new_vox_size_speced {
        let size = |n: i32, was: f32, is: f32| round(f64::from((n as f32 * was / is).round()));
        o.dim = [
            size(t.vg.width, t.vg.xsize, o.res[0]),
            size(t.vg.height, t.vg.ysize, o.res[1]),
            size(t.vg.depth, t.vg.zsize, o.res[2]),
            t.nframes,
        ];
        o.res[3] = t.tr;
        o.dim_speced = true;
    }
    if o.dim_speced {
        let [w, h, d, n] = o.dim;
        let mut m = mri_alloc_sequence(g, r.out, r.err, w, h, d, MRI_FLOAT, n)?;
        mri_copy_header(g, r.out, r.err, &t, Some(&mut m))?;
        t = m;
    }
    if o.res_speced {
        [t.vg.xsize, t.vg.ysize, t.vg.zsize, t.tr] = o.res;
    } else {
        o.res[..3].copy_from_slice(&[t.vg.xsize, t.vg.ysize, t.vg.zsize]);
    }
    let frames = if o.nframes > 0 { o.nframes } else { t.nframes };
    o.dim = [t.vg.width, t.vg.height, t.vg.depth, frames];
    t.nframes = frames;
    Ok(Some(t))
}

/// `--spike` against the frames: FreeSurfer checks a template's only (FS-2002), and leaves time
/// point 0 out (FS-2001).
fn check_spike(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    template: Option<&Mri>,
) -> Result<(), Fatal> {
    if o.spike_tp == 0 {
        g.notices.add(
            &FS_2001,
            "mri_volsynth --spike 0: FreeSurfer leaves time point 0 as it is",
        );
    }
    // (a distribution's own number of frames, voxcrs' three)
    let frames = match template {
        Some(t) => t.nframes,
        None if o.pdfname == "voxcrs" => 3,
        None if o.pdfname == "boundingbox" => 1,
        None => o.dim[3],
    };
    if o.spike_tp < frames || o.spike_tp < 0 {
        return Ok(());
    }
    if template.is_none() {
        if o.spike_tp == 0 {
            return Ok(());
        }
        g.notices.add(
            &FS_2002,
            format!(
                "mri_volsynth: time point {} of a volume of {frames} frames",
                o.spike_tp
            ),
        );
        if g.notices.reproduce() {
            // (FreeSurfer gets there after the volume is made: its messages are lost with the crash)
            return Err(r.crash());
        }
    }
    Err(fail(
        r,
        &format!(
            "ERROR: SpikeTP = {} >= mritemp->nframes = {frames}",
            o.spike_tp
        ),
    ))
}

/// `ControlPoints2Vox`: `--cp`'s points in the template's voxels.
fn crs_points(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    template: Option<&Mri>,
) -> Result<Vec<[f64; 3]>, Fatal> {
    if o.ctrpoints.is_empty() {
        return Ok(Vec::new());
    }
    let _ = writeln!(r.out, "Converting control points to voxel space");
    let Some(t) = template else {
        return Err(needs(g, r, "--cp needs a template (--template)"));
    };
    let vox2ras = if o.cp_use_real_ras != 0 {
        xfm_crs2xyz(g, r.out, r.err, &t.vg, 0, false)?
    } else {
        xfm_crs2xyz_tkreg(g, r.out, r.err, &t.vg)?
    };
    let Some(ras2vox) = matrix_inverse(g, r.out, r.err, Some(&vox2ras), None)?.into_new() else {
        return Err(needs(g, r, "the template's geometry has no inverse"));
    };
    let mut points = Vec::with_capacity(o.ctrpoints.len());
    for p in &o.ctrpoints {
        let mut ras = Matrix::real(4, 1);
        for (k, x) in [p.x, p.y, p.z, 1.0].into_iter().enumerate() {
            ras.set_relt(k as i32 + 1, 1, x as f32);
        }
        let crs = matrix_multiply(g, r.out, r.err, Some(&ras2vox), Some(&ras), None)?.unwrap_new();
        points.push([1, 2, 3].map(|k| f64::from(crs.relt(k, 1))));
    }
    Ok(points)
}

/// The volume with the distribution it was drawn from and FreeSurfer's last (`--rescale`).
struct Made {
    vol: Mri,
    fields: Option<(Field, Field)>,
}

/// A draw that gives no number (`specs/ranlux.md` section 8): where FreeSurfer's never returns.
fn drawn(r: &mut Run, d: Result<(), DrawError>) -> Result<(), Fatal> {
    d.map_err(|e| {
        let _ = writeln!(r.err, "ERROR: mri_volsynth: {e}");
        Fatal::Exit(1)
    })
}

/// The volume of `--pdf`.
fn synthesize(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    template: &mut Option<Mri>,
    points: &[[f64; 3]],
) -> Result<Made, Fatal> {
    let dims = o.dim;
    let constant = |g: &mut Globals, r: &mut Run, dims: [i32; 4], v: f64| {
        mri_const(g, r.out, r.err, dims, v as f32, None).map(|m| m.unwrap_new())
    };
    let pdf = o.pdfname.clone();
    // the grid of the distributions made on one: the template's, else the options'
    if template.is_none() && matches!(pdf.as_str(), "boundingbox" | "grid" | "cube") {
        let mut t = constant(g, r, dims, 0.0)?;
        if pdf != "boundingbox" {
            [t.vg.xsize, t.vg.ysize, t.vg.zsize, t.tr] = o.res;
        }
        if pdf != "cube" {
            *template = Some(t);
        }
    }
    let on_grid = |g: &mut Globals, r: &mut Run, what: &str| -> Fatal {
        if what == "checker" {
            return needs(g, r, "--checker needs a template (--template)");
        }
        fail(r, &format!("ERROR: need --temp with {what}"))
    };
    let (num, den) = (f64::from(o.numdof), f64::from(o.dendof));
    let mut fields = None;
    let vol = match pdf.as_str() {
        "gaussian" => mri_randn(
            g,
            r.out,
            r.err,
            dims,
            o.gausmean as f32,
            o.gausstd as f32,
            None,
        )?
        .unwrap_new(),
        "uniform" => synth::mri_drand48(g, r.out, r.err, dims, 0.0, 1.0)?,
        "const" => constant(g, r, dims, o.value_a)?,
        "sphere" => sphere(g, r, o)?,
        "delta" => delta(g, r, o)?,
        "chi2" | "z" | "t" | "F" => {
            let (line, field) = match pdf.as_str() {
                "chi2" => (
                    format!("Synthesizing chi2 with dof={}", o.dendof),
                    Field::Chi2(den),
                ),
                "z" => ("Synthesizing z ".to_owned(), Field::Gaussian(0.0, 1.0)),
                "t" => (
                    format!("Synthesizing t with dof={}", o.dendof),
                    Field::T(den),
                ),
                _ => (
                    format!("Synthesizing F with num={} den={}", o.numdof, o.dendof),
                    Field::F(num, den),
                ),
            };
            let mut m = if pdf == "chi2" {
                let m = constant(g, r, dims, 0.0)?;
                let _ = writeln!(r.out, "{line}");
                m
            } else {
                let _ = writeln!(r.out, "{line}");
                constant(g, r, dims, 0.0)?
            };
            let mut rng = synth::rf_generator(g, o.seed as u64);
            let d = synth::rf_synth(g, r.err, &mut m, &mut rng, field)?;
            drawn(r, d)?;
            fields = Some((field, field));
            m
        }
        "tr" | "Fr" => {
            let (top, own, scale) = if pdf == "tr" {
                let _ = writeln!(
                    r.out,
                    "Synthesizing t with dof={} as ratio of z/sqrt(chi2)",
                    o.dendof
                );
                (Field::Gaussian(0.0, 1.0), Field::T(den), den.sqrt())
            } else {
                let _ = writeln!(
                    r.out,
                    "Synthesizing F with num={} den={} as ratio of two chi2",
                    o.numdof, o.dendof
                );
                (Field::Chi2(num), Field::F(num, den), div64(den, num))
            };
            let mut rng = synth::rf_generator(g, o.seed as u64);
            let mut m = constant(g, r, dims, 0.0)?;
            let d = synth::rf_synth(g, r.err, &mut m, &mut rng, top)?;
            drawn(r, d)?;
            let mut below = constant(g, r, dims, 0.0)?;
            let d = synth::rf_synth(g, r.err, &mut below, &mut rng, Field::Chi2(den))?;
            drawn(r, d)?;
            if pdf == "tr" {
                sqrt(g, r, &mut below)?;
            }
            mri_divide(g, r.out, r.err, Tri::First(&mut m, &below))?;
            mri_scalar_mul(g, r.out, r.err, Pair::Same(&mut m), scale as f32)?;
            fields = Some((own, Field::Chi2(den)));
            m
        }
        "voxcrs" => {
            let _ = writeln!(r.out, "Filling with vox CRS");
            let mut m = constant(g, r, [dims[0], dims[1], dims[2], 3], 0.0)?;
            synth::fill_float(&mut m, |c, r, s, f| [c, r, s][f as usize % 3] as f32);
            m
        }
        "boundingbox" => {
            let _ = writeln!(r.out, "Setting bounding box ");
            let t = template.as_ref().expect("made above");
            match synth::mri_set_bounding_box(
                g,
                r.out,
                r.err,
                t,
                &mut o.boundingbox,
                o.value_a,
                o.value_b,
            )? {
                Some(m) => m,
                None => return Err(Fatal::Exit(1)),
            }
        }
        "checker" => {
            let _ = writeln!(r.out, "Checker ");
            match template.as_ref() {
                Some(t) => synth::mri_checker(g, r.out, r.err, t)?,
                None => return Err(on_grid(g, r, "checker")),
            }
        }
        "grid" => {
            let [dc, dr, ds] = o.gridspace;
            let _ = writeln!(r.out, "Grid {dc} {dr} {ds}");
            if o.gridspace.iter().any(|&d| d <= 0) {
                g.notices.add(
                    &FS_2004,
                    format!("mri_volsynth: a grid of spacings {dc}, {dr} and {ds}"),
                );
                if g.notices.reproduce() && o.gridspace.iter().all(|&d| d != 0) {
                    return Err(r.crash());
                }
                return Err(fail(r, "ERROR: --grid needs spacings above 0"));
            }
            let t = template.as_ref().expect("made above");
            synth::mri_grid(g, r.out, r.err, t, o.gridspace, o.value_a as f32)?
        }
        "cube" => cube(g, r, o)?,
        "sliceno" | "indexno" | "crs" => {
            let _ = writeln!(
                r.out,
                "{} ",
                match pdf.as_str() {
                    "sliceno" => "SliceNo",
                    "indexno" => "IndexNo",
                    _ => "CRS",
                }
            );
            let Some(t) = template.as_ref() else {
                return Err(on_grid(g, r, &pdf));
            };
            match pdf.as_str() {
                "sliceno" => synth::mri_slice_no(g, r.out, r.err, t)?,
                "indexno" => mri_index_no(g, r.out, r.err, t, None)?.unwrap_new(),
                _ => synth::mri_crs(g, r.out, r.err, t)?,
            }
        }
        "cp" => {
            let _ = writeln!(r.out, "Synthesizing control points volume ");
            let mut m = constant(g, r, dims, 0.0)?;
            for p in points {
                let [c, row, s] = p.map(round);
                synth::add_at(g, "mri_volsynth --cp", &mut m, [c, row, s, 0], 1.0);
            }
            m
        }
        _ => {
            return Err(fail(
                r,
                &format!(
                    "ERROR: pdf {pdf} unrecognized, must be gaussian, uniform,\nconst, delta, checker"
                ),
            ));
        }
    };
    Ok(Made { vol, fields })
}

/// `--pdf sphere`.
fn sphere(g: &mut Globals, r: &mut Run, o: &Options) -> Result<Mri, Fatal> {
    let half = |k: usize| f64::from(o.dim[k]) / 2.0;
    let mut radius = o.voxradius;
    if o.mmradius > 0.0 {
        radius = o.mmradius / f64::from((o.res[0] + o.res[1] + o.res[2]) / 3.0);
    }
    if radius < 0.0 {
        let square = |x: f64| mul64(x, x);
        radius = add64(add64(square(half(0)), square(half(1))), square(half(2))).sqrt() / 2.0;
    }
    let _ = writeln!(r.out, "voxradius = {}", cfmt::f(radius, 6));
    let centre = o
        .spherecenter
        .unwrap_or_else(|| [half(0), half(1), half(2)].map(|x| x as i32));
    synth::mri_sphere_mask(g, r.out, r.err, o.dim, centre, radius, o.value_a)
}

/// `--pdf delta` (FS-2003).
fn delta(g: &mut Globals, r: &mut Run, o: &Options) -> Result<Mri, Fatal> {
    let mut m = mri_const(g, r.out, r.err, o.dim, o.delta_off_value as f32, None)?.unwrap_new();
    let at = o.delta_crsf.unwrap_or(o.dim.map(|d| d / 2));
    let _ = writeln!(
        r.out,
        "delta set to {} at {} {} {} {}",
        cfmt::g(o.delta_value, 6),
        at[0],
        at[1],
        at[2],
        at[3]
    );
    let inside = at.iter().zip(&o.dim).all(|(&x, &n)| (0..n).contains(&x));
    if !inside && o.delta_crsf.is_some() {
        g.notices.add(
            &FS_2003,
            format!(
                "mri_volsynth: the delta at {at:?} of a volume of {:?}",
                o.dim
            ),
        );
        if !g.notices.reproduce() {
            return Err(fail(r, "ERROR: --delta-crsf is outside the volume"));
        }
    }
    synth::set_at(
        g,
        "mri_volsynth --pdf delta",
        &mut m,
        at,
        o.delta_value as f32,
    );
    Ok(m)
}

/// `--cube`: the centre and the corners of a cube of `cubeedgemm`; a corner outside ends the
/// program without a word.
fn cube(g: &mut Globals, r: &mut Run, o: &Options) -> Result<Mri, Fatal> {
    let n = |k: usize| f64::from(o.dim[k]);
    let edge = |k: usize| div64(o.cubeedgemm, f64::from(o.res[k]));
    let middle: [i32; 3] = std::array::from_fn(|k| round(n(k) / 2.0));
    let low: [i32; 3] = std::array::from_fn(|k| round((n(k) - edge(k)) / 2.0));
    let high: [i32; 3] = std::array::from_fn(|k| round((n(k) + edge(k)) / 2.0));
    let _ = writeln!(
        r.out,
        "Cube {} ({} {} {}) {} {} {} {} {} {}",
        cfmt::f(o.cubeedgemm, 6),
        middle[0],
        middle[1],
        middle[2],
        low[0],
        high[0],
        low[1],
        high[1],
        low[2],
        high[2]
    );
    let f6 = |x: f32| cfmt::f(f64::from(x), 6);
    let _ = writeln!(
        r.out,
        "dim {} {} {}, res = {} {} {}",
        o.dim[0],
        o.dim[1],
        o.dim[2],
        f6(o.res[0]),
        f6(o.res[1]),
        f6(o.res[2])
    );
    for k in 0..3 {
        if [low[k], high[k]].iter().any(|&x| x <= 0 || x >= o.dim[k]) {
            return Err(Fatal::Exit(1));
        }
    }
    let mut m = mri_const(g, r.out, r.err, o.dim, 0.0, None)?.unwrap_new();
    [m.vg.xsize, m.vg.ysize, m.vg.zsize, m.tr] = o.res;
    let v = o.value_a as f32;
    let mut set = |c: i32, row: i32, s: i32| mri_set_vox_val(g, r.err, &mut m, c, row, s, 0, v, 0);
    set(middle[0], middle[1], middle[2])?;
    for c in [low[0], high[0]] {
        for row in [low[1], high[1]] {
            for s in [low[2], high[2]] {
                set(c, row, s)?;
            }
        }
    }
    Ok(m)
}

/// The volume's geometry: the template's header (and `--nframes`, FS-2000), or the options'; the
/// repetition time (FS-1997).
fn geometry(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    template: Option<&Mri>,
    mri: &mut Mri,
) -> Result<(), Fatal> {
    if o.tempid.is_some() {
        if let Some(t) = template {
            mri_copy_header(g, r.out, r.err, t, Some(mri))?;
        }
        mri.mtype = MRI_FLOAT;
        if o.nframes > mri.nframes {
            g.notices.add(
                &FS_2000,
                format!(
                    "mri_volsynth: --pdf {} makes {} frames, --nframes asks for {}",
                    o.pdfname, mri.nframes, o.nframes
                ),
            );
            if g.notices.reproduce() {
                return Err(r.crash());
            }
            return Err(fail(
                r,
                &format!(
                    "ERROR: --pdf {} makes {} frames, fewer than --nframes {}",
                    o.pdfname, mri.nframes, o.nframes
                ),
            ));
        }
        if o.nframes > 0 {
            keep_frames(mri, o.nframes);
        }
    } else {
        [mri.vg.xsize, mri.vg.ysize, mri.vg.zsize, mri.tr] = o.res;
        [mri.vg.x_r, mri.vg.x_a, mri.vg.x_s] = o.cdircos;
        [mri.vg.y_r, mri.vg.y_a, mri.vg.y_s] = o.rdircos;
        [mri.vg.z_r, mri.vg.z_a, mri.vg.z_s] = o.sdircos;
        match o.p0 {
            None => [mri.vg.c_r, mri.vg.c_a, mri.vg.c_s] = o.cras,
            Some(p) => {
                let [a, b, c] = p.map(f64::from);
                p0_to_cras(g, r.out, r.err, &mut mri.vg, a, b, c)?;
            }
        }
    }
    if o.tr > 0.0 && mri.tr != o.tr as f32 {
        g.notices.add(
            &FS_1997,
            format!(
                "mri_volsynth --tr {}: FreeSurfer leaves {}",
                cfmt::g(o.tr, 6),
                cfmt::g(f64::from(mri.tr), 6)
            ),
        );
        if !g.notices.reproduce() {
            mri.tr = o.tr as f32;
        }
    }
    Ok(())
}

/// `mri->nframes = n` for no more frames than the volume has: the first `n`.
fn keep_frames(mri: &mut Mri, n: i32) {
    if n < mri.nframes {
        let voxels = [mri.vg.width, mri.vg.height, mri.vg.depth, n]
            .iter()
            .map(|&x| x.max(0) as usize)
            .product::<usize>();
        let size = mri.bytes_per_vox;
        if let Some(c) = mri.chunk.as_mut() {
            c.truncate(voxels * size);
        }
        mri.nframes = n;
    }
}

/// `--fwhm`, then `--rescale`.
fn smooth(g: &mut Globals, r: &mut Run, o: &Options, made: &mut Made) -> Result<(), Fatal> {
    // (a width that is no number: not above 0)
    if o.gstd.is_nan() || o.gstd <= 0.0 {
        return Ok(());
    }
    if o.use_fft {
        let _ = writeln!(r.out, "Smoothing with FFT ");
        mri_fft_gaussian(g, r.out, r.err, &mut made.vol, o.gstd, o.gmnnorm)?;
    } else {
        let _ = writeln!(r.out, "Smoothing");
        let std = f64::from(o.gstd);
        let done = mri_gaussian_smooth(g, r.out, r.err, Pair::Same(&mut made.vol), std, o.gmnnorm)?;
        if done.is_null() {
            skipped(g, r, "--nogmnnorm smooths with --fft only")?;
        }
    }
    if o.rescale {
        let _ = writeln!(r.out, "Rescaling");
        if let Some((own, last)) = made.fields {
            synth::rf_rescale(g, r.err, &mut made.vol, own, last)?;
        }
    }
    Ok(())
}

/// `--hsc`: each frame multiplied by a uniform random number between the two.
fn heteroscedastic(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    mri: &mut Mri,
    low: f64,
    high: f64,
) -> Result<(), Fatal> {
    let _ = writeln!(
        r.out,
        "Applying HSC {} {}",
        cfmt::f(low, 6),
        cfmt::f(high, 6)
    );
    for f in 0..mri.nframes {
        let u = g.drand48.drand48();
        let factor = (high - low) * u + low;
        if o.debug {
            let _ = writeln!(r.out, "{f:>3} {}", cfmt::f(factor, 6));
        }
        for s in 0..mri.vg.depth {
            for row in 0..mri.vg.height {
                for c in 0..mri.vg.width {
                    let v = f64::from(mri_get_vox_val(g, r.err, mri, c, row, s, f, 0)?);
                    let v = mul64(factor, v) as f32;
                    mri_set_vox_val(g, r.err, mri, c, row, s, f, v, 0)?;
                }
            }
        }
    }
    Ok(())
}

/// `--offset`, `--offset-mid`: a frame of the template added.
fn offset(g: &mut Globals, r: &mut Run, o: &mut Options, mri: &mut Mri) -> Result<(), Fatal> {
    let _ = writeln!(r.out, "Adding offset");
    let Some(name) = o.tempid.clone() else {
        return Err(needs(g, r, "--offset needs a template (--template)"));
    };
    let Some(vol) = mri_read_volume(g, r.out, r.err, r.env, r.dir, &name)? else {
        return Err(Fatal::Exit(1));
    };
    if o.offset_frame == -1 {
        o.offset_frame = nint(g, f64::from(vol.nframes / 2));
    }
    let _ = writeln!(r.out, "Offset frame {}", o.offset_frame);
    let Some(frame) = fmri_frame(g, r.out, r.err, &vol, o.offset_frame, None)?.into_new() else {
        return Err(Fatal::Exit(1));
    };
    if synth::fmri_add_offset(g, r.out, r.err, mri, &frame)?.is_null() {
        skipped(g, r, "--offset: the template is of another size")?;
    }
    Ok(())
}

/// `--spike`.
fn spike(g: &mut Globals, r: &mut Run, mri: &mut Mri, tp: i32) -> Result<(), Fatal> {
    let _ = writeln!(r.out, "Spiking time point {tp}");
    for s in 0..mri.vg.depth {
        for row in 0..mri.vg.height {
            for c in 0..mri.vg.width {
                mri_set_vox_val(g, r.err, mri, c, row, s, tp, 1e9, 0)?;
            }
        }
    }
    Ok(())
}

/// `fMRIsqrt(mri, mri)`: every voxel's square root, 0 for a negative one.
fn sqrt(g: &mut Globals, r: &mut Run, m: &mut Mri) -> Result<(), Fatal> {
    for f in 0..m.nframes {
        for s in 0..m.vg.depth {
            for row in 0..m.vg.height {
                for c in 0..m.vg.width {
                    let v = f64::from(mri_get_vox_val(g, r.err, m, c, row, s, f, 0)?);
                    let v = if v < 0.0 { 0.0 } else { v.sqrt() };
                    mri_set_vox_val(g, r.err, m, c, row, s, f, v as f32, 0)?;
                }
            }
        }
    }
    Ok(())
}

/// `MRIwriteAnyFormat(mri, volid, volfmt, -1, NULL)`; whether it failed.
fn write_any_format(
    g: &mut Globals,
    r: &mut Run,
    mri: &mut Mri,
    name: &str,
    format: Option<&str>,
) -> Result<bool, Fatal> {
    if format.is_some_and(|f| matches!(f, "paint" | "w" | "wfile")) {
        let _ = writeln!(
            r.out,
            "ERROR: MRIwriteAnyFormat: need surf with paint format"
        );
        return Ok(true);
    }
    let failed = match format {
        Some(f) => {
            let id = string_to_type(g, f);
            if id == MRI_VOLUME_TYPE_UNKNOWN {
                let _ = writeln!(r.out, "ERROR: format string {f} unrecognized");
                return Ok(true);
            }
            mri_write_type(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                mri,
                name,
                id,
                MGZ_INTENT_UNKNOWN,
            )?
        }
        None => mri_write(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            mri,
            name,
            None,
            MGZ_INTENT_UNKNOWN,
        )?,
    } != 0;
    if failed {
        let _ = writeln!(r.out, "ERROR: MRIwriteAnyFormat: could not write to {name}");
    }
    Ok(failed)
}

/// `--hsynth <residuals> <mask> <DoTNorm> <output>`: the end of the program after `fMRIhsynth`:
/// Gaussian noise whose frames have the residuals' relative variances (each voxel's residual
/// divided by its deviation over time first when `DoTNorm` is not 0).
pub fn hsynth(g: &mut Globals, r: &mut Run, v: &[String]) -> Result<Fatal, Fatal> {
    if v.len() < 4 && !g.notices.reproduce() {
        return Err(needs(
            g,
            r,
            "--hsynth needs an output name after its three arguments",
        ));
    }
    let res = mri_read_volume(g, r.out, r.err, r.env, r.dir, &v[0])?;
    let mask = mri_read_volume(g, r.out, r.err, r.env, r.dir, &v[1])?;
    let norm = larmorx_core::cscan::sscanf_i32(v[2].as_bytes()).unwrap_or(0) != 0;
    let Some(res) = res else {
        return Err(needs(g, r, "--hsynth: the residuals do not read"));
    };
    if mask.is_none() {
        g.notices.add(
            &FS_2008,
            "mri_volsynth --hsynth: the mask does not read: FreeSurfer goes on without one",
        );
        if !g.notices.reproduce() {
            return Err(fail(r, "ERROR: --hsynth: the mask does not read"));
        }
    }
    let Some(mut noise) = scaled_noise(g, r, &res, mask.as_ref(), norm)? else {
        return Err(needs(
            g,
            r,
            "--hsynth: the residuals have no variance over time",
        ));
    };
    let Some(name) = v.get(3) else {
        return Err(needs(
            g,
            r,
            "--hsynth needs an output name after its three arguments",
        ));
    };
    let failed = mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        &mut noise,
        name,
        None,
        MGZ_INTENT_UNKNOWN,
    )? != 0;
    if failed {
        g.notices.add(
            &FS_2008,
            "mri_volsynth --hsynth: the output cannot be written: FreeSurfer ends with status 0",
        );
        if !g.notices.reproduce() {
            return Ok(Fatal::Exit(1));
        }
    }
    Ok(Fatal::Exit(0))
}

/// `fMRIhsynth(res, mask, DoTNorm)`; `None` where `fMRIcovariance` gives nothing.
fn scaled_noise(
    g: &mut Globals,
    r: &mut Run,
    res: &Mri,
    mask: Option<&Mri>,
    norm: bool,
) -> Result<Option<Mri>, Fatal> {
    let mut tvar = None;
    if norm {
        tvar = fmri_covariance(g, r.out, r.err, res, 0, -1.0, mask, None)?.into_new();
        if tvar.is_none() {
            return Ok(None);
        }
    }
    let (w, h, d, nf) = (res.vg.width, res.vg.height, res.vg.depth, res.nframes);
    let outside = |g: &mut Globals, r: &mut Run, c: i32, row: i32, s: i32| match mask {
        Some(m) => Ok(mri_get_vox_val(g, r.err, m, c, row, s, 0, 0)? == 0.0),
        None => Ok::<bool, Fatal>(false),
    };
    let mut svar = vec![0.0f64; nf.max(0) as usize];
    let mut sum = 0.0f64;
    for (f, var) in svar.iter_mut().enumerate() {
        let mut nvox = 0i32;
        for c in 0..w {
            for row in 0..h {
                for s in 0..d {
                    if outside(g, r, c, row, s)? {
                        continue;
                    }
                    let mut v = f64::from(mri_get_vox_val(g, r.err, res, c, row, s, f as i32, 0)?);
                    if let Some(t) = &tvar {
                        let t = f64::from(mri_get_vox_val(g, r.err, t, c, row, s, 0, 0)?.sqrt());
                        v = div64(v, t);
                    }
                    *var = add64(*var, mul64(v, v));
                    nvox += 1;
                }
            }
        }
        *var = div64(*var, f64::from(nvox));
        sum = add64(sum, *var);
    }
    let mean = div64(sum, f64::from(nf));
    for (f, var) in svar.iter_mut().enumerate() {
        *var = div64(*var, mean);
        let _ = writeln!(r.out, "{f:>2} {}", cfmt::g(*var, 6));
    }
    let mut noise = mri_randn(g, r.out, r.err, [w, h, d, nf], 0.0, 1.0, None)?.unwrap_new();
    mri_copy_header(g, r.out, r.err, res, Some(&mut noise))?;
    for (f, var) in svar.iter().enumerate() {
        let f = f as i32;
        for s in 0..d {
            for row in 0..h {
                for c in 0..w {
                    let v = if outside(g, r, c, row, s)? {
                        0.0
                    } else {
                        let v = f64::from(mri_get_vox_val(g, r.err, &noise, c, row, s, f, 0)?);
                        mul64(v, var.sqrt()) as f32
                    };
                    mri_set_vox_val(g, r.err, &mut noise, c, row, s, f, v, 0)?;
                }
            }
        }
    }
    Ok(Some(noise))
}
