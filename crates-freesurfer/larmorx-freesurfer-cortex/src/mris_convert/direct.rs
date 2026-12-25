// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_convert`'s options that do their work at once and end the program with their writer's status:
//! `--label2mask`, `--area`, `--max-edge-stat`, `--angle` (`computeAngles`), `--volume`
//! (`ComputeMRISvolumeTH3`, `utils/mrisutils.cpp`), `--volume2`, `--to-curv`.

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::math;
use larmorx_freesurfer_core::fsenv::{fsenv_getenv, goes_without, var};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix_ops::matrix_inverse;
use larmorx_freesurfer_io::colortab::ctab_read_ascii;
use larmorx_freesurfer_io::identify::id_extension_from_name;
use larmorx_freesurfer_io::label::label_read;
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc_sequence};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::curvfile::write_curvature;
use larmorx_freesurfer_surf::discrete::acosf;
use larmorx_freesurfer_surf::labelsurf::mris_label2mask;
use larmorx_freesurfer_surf::look::read_to_look;
use larmorx_freesurfer_surf::mp_slow::compute_normals;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::props10::mris_max_edge_stat_to_overlay;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::surfmri::{copy_mri, copy_mris};
use larmorx_freesurfer_surf::surfvol::volume_th3;
use larmorx_freesurfer_volume::arith::{Pair, mri_scalar_mul};
use larmorx_freesurfer_volume::vgeom::vg_i_to_r;

use super::options::{fail, needs};
use crate::cmdline::scan_d;
use crate::program::Run;

/// `computeAngles`' warning.
const CAUTION: &str = "\
************************************* CAUTION **************************************
If you are running \"mris_convert --angle\" on an original surface (i.e. has not
been transformed by mris_surf2surf), then you can ignore this message.
However, if you need to calculate orientation angles of a TRANSFOMRED surface you 
will need to convert the .lta/.dat registration file first and force the original 
volume as the source. Otherwise important header information will be lost and the 
angles will be incorrect (do not be fooled, they might appear close, but they won't
be exact). A detailed description and example can be found on the freesurfer wiki.
************************************************************************************
";

fn surface(g: &mut Globals, sg: &mut SurfGlobals, r: &mut Run, name: &str) -> Result<Mris, Fatal> {
    let dir = r.dir;
    readwrite::read(g, sg, &mut r.io(), dir, name, true)?.ok_or(Fatal::Exit(1))
}

/// [`surface`] without its areas and distances, for the volumes between two.
fn look(g: &mut Globals, sg: &mut SurfGlobals, r: &mut Run, name: &str) -> Result<Mris, Fatal> {
    let dir = r.dir;
    read_to_look(g, sg, &mut r.io(), dir, name, true)?.ok_or(Fatal::Exit(1))
}

fn write(g: &mut Globals, r: &mut Run, m: &mut Mri, name: &str) -> Result<Fatal, Fatal> {
    let s = mri_write(g, r.out, r.err, r.env, r.dir, m, name, None, 0)?;
    Ok(Fatal::Exit(s))
}

/// A mask of the label's vertices on the surface (`LabelRead`, `MRISlabel2Mask`).
fn mask(g: &mut Globals, r: &mut Run, surf: &Mris, name: &str) -> Result<Mri, Fatal> {
    let dir = r.dir;
    let label = label_read(g, r.env, r.out, r.err, dir, None, name)?.ok_or(Fatal::Exit(1))?;
    mris_label2mask(g, &mut r.io(), surf, &label, None, 0, false)?
        .into_new()
        .ok_or(Fatal::Exit(1))
}

/// The option `name` (without its first dash, in small letters) of `args`: the program's end.
pub fn run(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    name: &str,
    args: &[String],
) -> Result<Fatal, Fatal> {
    let dir = r.dir;
    match name {
        "-label2mask" => {
            let [s, label, out] = needs(g, r, args, "a surface, a label and an output")?;
            let surf = surface(g, sg, r, &s)?;
            let mut m = mask(g, r, &surf, &label)?;
            write(g, r, &mut m, &out)
        }
        "-area" => {
            let [s, out] = needs(g, r, args, "a surface and an output")?;
            let surf = surface(g, sg, r, &s)?;
            let mut m = copy_mris(g, &mut r.io(), None, &surf, 0, "area")?
                .into_new()
                .ok_or(Fatal::Exit(1))?;
            if surf.group_avg_surface_area > 0.0 {
                let by = f64::from(surf.group_avg_surface_area / surf.total_area);
                let _ = writeln!(r.out, "group surface, scaling area by {}", cfmt::g(by, 6));
                mri_scalar_mul(g, r.out, r.err, Pair::Same(&mut m), by as f32)?;
            }
            let _ = writeln!(r.out, "Writing vertex area to {out}");
            write(g, r, &mut m, &out)
        }
        "-max-edge-stat" => {
            let [s, metric, out] = needs(g, r, args, "a surface, a metric and an output")?;
            let mut surf = surface(g, sg, r, &s)?;
            let metric = scan_d(g, &metric).unwrap_or(0);
            let m = mris_max_edge_stat_to_overlay(g, sg, &mut r.io(), &mut surf, metric, None)?;
            let _ = writeln!(r.out, "Writing vertex max edge stat to {out}");
            write(g, r, &mut m.ok_or(Fatal::Exit(1))?, &out)
        }
        "-angle" => {
            let [s, out] = needs(g, r, args, "a surface and an output")?;
            let mut surf = surface(g, sg, r, &s)?;
            let mut m = angles(g, sg, r, &mut surf)?;
            write(g, r, &mut m, &out)
        }
        "-volume" => {
            if args.len() < 4 && g.notices.reproduce() {
                // (FS-1962: a missing hemisphere is printed as `(null)`, one after it is the first
                // variable of the environment: `(null)` too here; a missing output crashes last)
                g.notices.add(
                    &larmorx_core::defects::FS_1962,
                    format!("{}: --volume without its three values", super::main::NAME),
                );
                let null = || "(null)".to_owned();
                let subject = args.get(1).cloned().unwrap_or_else(null);
                let hemi = args.get(2).cloned().unwrap_or_else(null);
                return volume(g, sg, r, &subject, &hemi, None);
            }
            let [subject, hemi, out] = needs(g, r, args, "a subject, a hemisphere and an output")?;
            volume(g, sg, r, &subject, &hemi, Some(&out))
        }
        "-volume2" => {
            let [w, p, label, out] = needs(
                g,
                r,
                args,
                "two surfaces, a label or nolabel, and an output",
            )?;
            let mut w = look(g, sg, r, &w)?;
            let p = look(g, sg, r, &p)?;
            let mut inside = None;
            if label != "nolabel" {
                let _ = write!(r.out, "Loading label {label}");
                inside = Some(mask(g, r, &w, &label)?);
            }
            let (m, total) =
                volume_th3(g, &mut r.io(), &w, &p, inside.as_ref())?.ok_or(Fatal::Exit(1))?;
            let _ = writeln!(r.out, "#@# mris_convert totalvol {}", cfmt::g(total, 6));
            copy_mri(g, &mut r.io(), &mut w, &m, 0, "curv")?;
            let s = write_curvature(g, &mut r.io(), dir, &mut w, &out, None)?;
            Ok(Fatal::Exit(s))
        }
        _ => {
            let [overlay, s, out] = needs(g, r, args, "an overlay, a surface and an output")?;
            let m =
                mri_read_volume(g, r.out, r.err, r.env, dir, &overlay)?.ok_or(Fatal::Exit(1))?;
            let mut surf = surface(g, sg, r, &s)?;
            if surf.nvertices != m.vg.width {
                return Err(fail(
                    r,
                    &format!("ERROR: dim mismatch {} {}", surf.nvertices, m.vg.width),
                ));
            }
            for v in 0..surf.nvertices {
                let x = mri_get_vox_val(g, r.err, &m, v, 0, 0, 0, 0)?;
                surf.vertex_mut(v as usize).curv = x;
            }
            let s = write_curvature(g, &mut r.io(), dir, &mut surf, &out, None)?;
            Ok(Fatal::Exit(s))
        }
    }
}

/// `ComputeMRISvolumeTH3(subject, hemi, 1, outfile)`: the vertices' volumes between the subject's
/// white and pial surfaces inside its cortex's label, as a volume for a name with an extension of
/// one, else as a curvature file.
fn volume(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    subject: &str,
    hemi: &str,
    out: Option<&str>,
) -> Result<Fatal, Fatal> {
    let dir = r.dir;
    let err: &mut dyn Write = &mut *r.err;
    let subjects = if goes_without(g, r.env) {
        Some(var(r.env, "SUBJECTS_DIR"))
    } else {
        fsenv_getenv(g, r.env, dir, &mut *r.out, |g, o, file| {
            ctab_read_ascii(g, o, err, dir, file)
        })
        .map(|e| e.subjects_dir)
    };
    let Some(subjects) = subjects else {
        // (FS-416: FreeSurfer crashes after FSENVgetenv's message)
        g.notices.add(
            &larmorx_core::defects::FS_416,
            format!(
                "{}: --volume without FreeSurfer's environment",
                super::main::NAME
            ),
        );
        return Ok(if g.notices.reproduce() {
            r.crash()
        } else {
            Fatal::Exit(1)
        });
    };
    let base = format!("{}/{subject}", subjects.as_deref().unwrap_or("(null)"));
    let white = format!("{base}/surf/{hemi}.white");
    let mut w = look(g, sg, r, &white)?;
    let p = look(g, sg, r, &format!("{base}/surf/{hemi}.pial"))?;
    let label = format!("{base}/label/{hemi}.cortex.label");
    let _ = writeln!(r.out, "masking with {label}");
    let inside = mask(g, r, &w, &label)?;
    let (mut m, total) =
        volume_th3(g, &mut r.io(), &w, &p, Some(&inside))?.ok_or(Fatal::Exit(1))?;
    let _ = writeln!(r.out, "#@# {subject} {hemi} {}", cfmt::g(total, 6));
    drop(p);
    let Some(out) = out else {
        return Ok(r.crash());
    };
    if id_extension_from_name(g, out).is_some() {
        return write(g, r, &mut m, out);
    }
    copy_mri(g, &mut r.io(), &mut w, &m, 0, "curv")?;
    let s = write_curvature(g, &mut r.io(), dir, &mut w, out, None)?;
    Ok(Fatal::Exit(s))
}

/// `computeAngles(surf)`: each vertex's angles (degrees) between its normal (made of face normals that
/// are not unit vectors: `UnitizeNormalFace` 0) and the volume's three axes, then the three of
/// space.
fn angles(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    surf: &mut Mris,
) -> Result<Mri, Fatal> {
    const PI: f64 = std::f64::consts::PI;
    let _ = r.out.write_all(CAUTION.as_bytes());
    sg.unitize_normal_face = 0;
    compute_normals(g, sg, &mut r.io(), surf);
    sg.unitize_normal_face = 1;
    let vox2ras = vg_i_to_r(g, r.out, r.err, &surf.vg)?;
    let back = matrix_inverse(g, r.out, r.err, Some(&vox2ras), None)?.into_new();
    let Some(back) = back else {
        // FS-1970: FreeSurfer reads the inverse it could not make
        g.notices.add(
            &larmorx_core::defects::FS_1970,
            format!(
                "{}: --angle: the surface's volume has no geometry that can be inverted",
                super::main::NAME
            ),
        );
        return Err(if g.notices.reproduce() {
            r.crash()
        } else {
            fail(r, "ERROR: the surface's volume geometry cannot be inverted")
        });
    };
    let axes: [[f64; 3]; 3] = std::array::from_fn(|c| {
        let v: [f64; 3] = std::array::from_fn(|k| f64::from(back.relt(k as i32 + 1, c as i32 + 1)));
        let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|x| x / len)
    });
    let mut m = mri_alloc_sequence(g, r.out, r.err, surf.nvertices, 1, 1, MRI_FLOAT, 6)?;
    for vno in 0..surf.nvertices {
        let v = surf.vertex(vno as usize);
        let n = [v.nx, v.ny, v.nz];
        let d = n.map(f64::from);
        for (f, a) in axes.iter().enumerate() {
            let x = math::acos(a[0] * d[0] + a[1] * d[1] + a[2] * d[2]) * 180.0 / PI;
            mri_set_vox_val(g, r.err, &mut m, vno, 0, 0, f as i32, x as f32, 0)?;
        }
        for (f, x) in n.into_iter().enumerate() {
            // (the C++ `acos` of a `float`)
            let x = f64::from(acosf(g, x) * 180.0) / PI;
            mri_set_vox_val(g, r.err, &mut m, vno, 0, 0, f as i32 + 3, x as f32, 0)?;
        }
    }
    Ok(m)
}
