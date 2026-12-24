// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_fuse_segmentations -a <asegs> -c <asegs without the corpus callosum> -n <norms> [-t
//! <transforms>] [-s <sigma>] <input> <output>` (`mri_fuse_segmentations.cpp`; Sabuncu et al.,
//! MICCAI 2009): the first segmentation of a longitudinal run from those of all time points
//! ([`super::fuse`]). Each list holds one file per time point; the volumes of a time point whose
//! transform is not `identity.nofile` are first brought into the input's space (labels to the
//! nearest voxel, intensities linearly as floats), through the transform or its inverse,
//! whichever fits the volumes' geometries.
//!
//! recon-all: `-long` (`mri_fuse_segmentations -a <tp>/mri/aseg.mgz ... -c <tp>/mri/aseg.auto_noCCseg.mgz ...
//! -n <tp>/mri/norm.mgz ... -t <tp>_to_<base>.m3z ... norm.mgz aseg.fused.mgz`).
//!
//! Defects (`larmorx_core::defects`; `docs/findings/freesurfer-longitudinal.md`): FS-2088 (an
//! unwritten output), FS-2093 (volumes of another size than the input), FS-2094 (labels past
//! the table), FS-2095 (labels above 255).

use std::io::Write;

use larmorx_core::defects::{FS_2088, FS_2093};
use larmorx_freesurfer_core::cstd::{atof, atoi};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::get_vm_peak;
use larmorx_freesurfer_gca::transform::{
    Transform, Xform, transform_apply_type, transform_get_dst_vol_geom, transform_get_src_vol_geom,
    transform_invert_replace, transform_read,
};
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_FLOAT, Mri, SAMPLE_NEAREST, SAMPLE_TRILINEAR,
};
use larmorx_freesurfer_mri::vol_geom::VolGeom;
use larmorx_freesurfer_volume::ltaops::lta_reduce;
use larmorx_freesurfer_volume::resize::mri_change_type;
use larmorx_freesurfer_volume::vgeom::{get_vol_geom, vg_is_equal};

use super::fuse::{TimePoint, fuse};
use crate::program::{self, Run, start_plain};

/// The program's name as `argv[0]` gives it.
pub const NAME: &str = "mri_fuse_segmentations";
const HELP_XML: &[u8] = include_bytes!("mri_fuse_segmentations.help.xml");

/// The entry point ([`program::run`]).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// `struct Parameters`.
struct Options {
    asegs: Vec<String>,
    noccs: Vec<String>,
    norms: Vec<String>,
    transforms: Vec<String>,
    sigma: f64,
    input: String,
    output: String,
}

fn bad(g: &mut Globals, r: &mut Run, message: &str) -> Fatal {
    log::error_exit(g, r.err, ERROR_BADPARM, message)
        .err()
        .unwrap_or(Fatal::Exit(0))
}

/// The words of a list, up to the next one with a dash.
fn list(args: &[String], i: &mut usize, to: &mut Vec<String>) {
    *i += 1;
    while let Some(a) = args.get(*i).filter(|a| !a.starts_with('-')) {
        to.push(a.clone());
        *i += 1;
    }
}

fn options(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<Options, Fatal> {
    if args.is_empty() {
        output_help_xml(g, r.out, r.err, Some(HELP_XML));
        return Err(Fatal::Exit(1));
    }
    let n = args.len();
    if n < 2 || args[n - 1].starts_with('-') || args[n - 2].starts_with('-') {
        return Err(bad(g, r, "ERROR: positional arguments not specified"));
    }
    let mut o = Options {
        asegs: Vec::new(),
        noccs: Vec::new(),
        norms: Vec::new(),
        transforms: Vec::new(),
        sigma: 3.0,
        input: args[n - 2].clone(),
        output: args[n - 1].clone(),
    };
    let _ = writeln!(r.out, "Input volume: {}", o.input);
    let _ = r.out.flush();
    let _ = writeln!(r.out, "Output aseg: {}", o.output);
    let _ = r.out.flush();
    let args = &args[..n - 2];
    let mut i = 0;
    let value = |i: usize| args.get(i).filter(|a| !a.starts_with('-'));
    while i < args.len() {
        match args[i].as_str() {
            "--aseg" | "-a" => list(args, &mut i, &mut o.asegs),
            "--nocc" | "-c" => list(args, &mut i, &mut o.noccs),
            "--norm" | "-n" => list(args, &mut i, &mut o.norms),
            "--trx" | "-t" => list(args, &mut i, &mut o.transforms),
            "--sigma" | "-s" => {
                let Some(v) = value(i + 1) else {
                    return Err(bad(g, r, "ERROR: no cross-time sigma specified"));
                };
                o.sigma = atof(v.as_bytes());
                i += 2;
            }
            "--debug" | "-d" => {
                let mut at = [0; 3];
                for (k, to) in at.iter_mut().enumerate() {
                    let Some(v) = value(i + 1 + k) else {
                        return Err(bad(g, r, "ERROR: no debug voxel specified"));
                    };
                    *to = atoi(v.as_bytes());
                }
                // (`Gx`, `Gy`, `Gz`: a place for a debugger to stop at)
                [g.gx, g.gy, g.gz] = at;
                i += 4;
            }
            a => return Err(bad(g, r, &format!("ERROR: unknown argument {a}"))),
        }
    }
    let n = o.asegs.len();
    let wrong = if n == 0 {
        "ERROR: no asegs specified"
    } else if o.norms.len() != n {
        "ERROR: number of asegs and norm volumes do not match"
    } else if o.noccs.len() != n {
        "ERROR: number of asegs and no-CC-label asegs do not match"
    } else if !o.transforms.is_empty() && o.transforms.len() != n {
        "ERROR: number of asegs and transforms do not match"
    } else {
        return Ok(o);
    };
    Err(bad(g, r, wrong))
}

/// `readMriOrError(path)`.
fn read(g: &mut Globals, r: &mut Run, name: &str) -> Result<Mri, Fatal> {
    mri_read_volume(g, r.out, r.err, r.env, r.dir, name)?.ok_or(Fatal::Exit(1))
}

/// `warpReplace(trx, mri_src, mri_dst, interp)`: the volume in the input's space. A linear array
/// is first made one transform; the transform is inverted when its geometries are the volumes' the
/// other way round, and refused when they are neither.
fn warp(
    g: &mut Globals,
    r: &mut Run,
    t: &mut Transform,
    from: &Mri,
    to: &Mri,
    interp: i32,
) -> Result<Mri, Fatal> {
    if let Xform::Lta(l) = &t.xform {
        let Some(one) = lta_reduce(g, r.out, r.err, l)? else {
            return Err(r.crash());
        };
        t.xform = Xform::Lta(one);
    }
    g.vg_is_equal_threshold = 10e-4;
    let (mut from_vg, mut to_vg) = (VolGeom::default(), VolGeom::default());
    get_vol_geom(&from.vg, &mut from_vg);
    get_vol_geom(&to.vg, &mut to_vg);
    let src = transform_get_src_vol_geom(g, r.err, t)?;
    let dst = transform_get_dst_vol_geom(g, r.err, t)?;
    if vg_is_equal(g, &from_vg, &src) == 0 || vg_is_equal(g, &to_vg, &dst) == 0 {
        if vg_is_equal(g, &from_vg, &dst) != 0 && vg_is_equal(g, &to_vg, &src) != 0 {
            let _ = r
                .out
                .write_all(b"Inverting transform to match MRI geometries\n");
            transform_invert_replace(g, r.out, r.err, r.env, r.dir, t, Some(to))?;
        } else {
            return Err(bad(g, r, "ERROR: transform geometry does not match"));
        }
    }
    match transform_apply_type(g, r.out, r.err, r.env, t, from, None, interp)?.into_new() {
        Some(m) => Ok(m),
        None => Err(r.crash()),
    }
}

/// FS-2093: every volume must have the input's size (FreeSurfer goes over the input's voxels in
/// all of them: other voxels, or memory outside a smaller one).
fn same_size(g: &mut Globals, r: &mut Run, to: &Mri, points: &[TimePoint]) -> Result<(), Fatal> {
    let size = |m: &Mri| [m.vg.width, m.vg.height, m.vg.depth];
    let other = points.iter().enumerate().find_map(|(i, p)| {
        let m = [&p.aseg, &p.nocc, &p.norm]
            .into_iter()
            .find(|m| size(m) != size(to))?;
        Some((i + 1, size(m)))
    });
    let Some((k, [w, h, d])) = other else {
        return Ok(());
    };
    let [x, y, z] = size(to);
    g.notices.add(
        &FS_2093,
        format!("{NAME}: time point {k} has a volume of {w} x {h} x {d} voxels, the input {x} x {y} x {z}: FreeSurfer takes other voxels, or memory outside the volume"),
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    let _ = writeln!(
        r.err,
        "{NAME}: time point {k} has a volume of {w} x {h} x {d} voxels, the input {x} x {y} x {z}: give its transform (--trx)"
    );
    Err(Fatal::Exit(1))
}

fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let args = start_plain(g, r, NAME, args)?;
    let timer = Timer::new();
    let o = options(g, r, &args)?;
    if o.transforms.is_empty() {
        let _ = r
            .out
            .write_all(b"No transforms: assuming images are in same space\n");
    }
    let input = read(g, r, &o.input)?;
    let mut points = Vec::with_capacity(o.asegs.len());
    for (i, aseg) in o.asegs.iter().enumerate() {
        let k = i + 1;
        let _ = writeln!(r.out, "Loading data for TP {k}");
        let _ = r.out.flush();
        let mut p = TimePoint {
            aseg: read(g, r, aseg)?,
            nocc: read(g, r, &o.noccs[i])?,
            norm: read(g, r, &o.norms[i])?,
        };
        if let Some(name) = o.transforms.get(i) {
            if name == "identity.nofile" {
                let _ = writeln!(r.out, "Passing on identity.nofile for TP {k}");
                let _ = r.out.flush();
            } else {
                let _ = writeln!(r.out, "Resampling data for TP {k}");
                let _ = r.out.flush();
                let Some(mut t) = transform_read(g, r.out, r.err, r.env, r.dir, name)? else {
                    let m = format!("ERROR: could not read transform {name}");
                    log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
                    unreachable!("ErrorExit returns only for code 0");
                };
                p.aseg = warp(g, r, &mut t, &p.aseg, &input, SAMPLE_NEAREST)?;
                p.nocc = warp(g, r, &mut t, &p.nocc, &input, SAMPLE_NEAREST)?;
                let norm =
                    mri_change_type(g, r.out, r.err, r.env, &p.norm, MRI_FLOAT, 0.0, 0.0, 0)?;
                let Some(norm) = norm else {
                    return Err(r.crash());
                };
                p.norm = warp(g, r, &mut t, &norm, &input, SAMPLE_TRILINEAR)?;
            }
        }
        points.push(p);
    }
    same_size(g, r, &input, &points)?;
    let _ = r.out.write_all(b"Fusing...\n");
    let mut fused = fuse(g, r, &input, &points, o.sigma)?;
    let _ = writeln!(r.out, "Writing fused segmentation to {}", o.output);
    let _ = r.out.flush();
    let written = mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        &mut fused,
        &o.output,
        None,
        MGZ_INTENT_UNKNOWN,
    )?;
    if written != 0 {
        g.notices.add(
            &FS_2088,
            format!(
                "{NAME}: {} is not written, and FreeSurfer ends as if it were (status 0)",
                o.output
            ),
        );
        if g.notices.fix() {
            return Err(Fatal::Exit(1));
        }
    }
    // `nint((float)msec / 1000.0f)`, never negative
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let sec = (f64::from(timer.milliseconds() as f32 / 1000.0) + 0.5) as i32;
    let _ = writeln!(
        r.out,
        "Fusing took {} minutes and {} seconds",
        sec / 60,
        sec % 60
    );
    drop(points);
    let _ = writeln!(r.out, "#VMPC# {NAME} VmPeak  {}", get_vm_peak(g));
    let _ = writeln!(r.out, "{NAME} done");
    Ok(())
}
