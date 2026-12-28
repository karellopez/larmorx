// SPDX-License-Identifier: Apache-2.0
//! The transform, the change of type and the resampling onto the template's grid
//! (`specs/mri_convert.md` §4.5, §4.6).

use larmorx_core::defects::{FS_1046, FS_1047, FS_1048, FS_1743, FS_1745};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri, VolGeom};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::VolOut;
use larmorx_fs_core::volume::ltaread::file_type;
use larmorx_fs_core::{Process, Stop};

use super::options::{Options, Resample};
use super::{PROGRAM, failed, grid, no_volume, retype, say, say_all};
use crate::formats::AnyFormat;
use crate::regrid;
use crate::text::floats;
use crate::transform::{self, Kind};

const RULE: &str = "---------------------------------";

impl Resample {
    /// The library's number for it.
    fn code(self) -> i32 {
        match self {
            Resample::Nearest => 0,
            Resample::Trilinear => 1,
            Resample::Cubic => 5,
            Resample::Weighted => 4,
            Resample::Vote => 6,
        }
    }

    /// What is said of it: nothing, not even a line's end, of the B-spline.
    fn said(self) -> &'static str {
        match self {
            Resample::Nearest => "nearest \n",
            Resample::Trilinear => "trilinear interpolation \n",
            Resample::Cubic => "",
            Resample::Weighted => "weighted \n",
            Resample::Vote => "voting \n",
        }
    }
}

/// §4.5 step 1: a linear transform's file; none without one, or for a morph.
pub(super) fn read(p: &mut Process, o: &Options, m: &Mri) -> Result<Option<Lta>, Stop> {
    let Some(asked) = &o.transform else {
        return Ok(None);
    };
    let name = &asked.name;
    say_all(
        p,
        &[b"INFO: Reading transformation from file ", name, b"..."],
    );
    let kind = p.transform_file_name_type(name);
    if !matches!(
        kind,
        file_type::MINC | file_type::LTA | file_type::FSL | file_type::REGISTER_DAT
    ) {
        return Ok(None);
    }
    say(p, "Reading transform with LTAreadEx()");
    let Some(mut lta) = transform::read(p, name, Kind::Named, true)? else {
        return Err(failed(p, &[b"ERROR: Reading transform from file ", name]));
    };
    if kind == file_type::FSL {
        let Some(like) = &o.like else {
            say(
                p,
                "ERROR: fslmat does not have the information on the dst volume",
            );
            say(
                p,
                "ERROR: you must give option '--like volume' to specify the dst volume info",
            );
            return Err(Stop::Exit(1));
        };
        let like = p.read_header(like, ftype::UNKNOWN)?;
        p.lta_modify_src_dst_geom(&mut lta, Some(m), like.as_ref(), 10e-4)?;
        p.lta_change_type(&mut lta, lta_type::LINEAR_VOX_TO_VOX)?;
    }
    if let Some(subject) = &o.devolve {
        devolve(p, subject, &mut lta)?;
    }
    if asked.inverted {
        invert(p, name, &mut lta)?;
    }
    Ok(Some(lta))
}

fn devolve(p: &mut Process, subject: &[u8], lta: &mut Lta) -> Result<(), Stop> {
    say_all(p, &[b"INFO: devolving XFM (", subject, b")"]);
    say(p, "-------- before ---------");
    let matrix = lta.xforms.first().and_then(|t| t.m_l.as_ref());
    p.matrix_print(Some(false), matrix, 5);
    let mut m = lta.xforms.first_mut().and_then(|t| t.m_l.take());
    let done = p.devolve_xfm(subject, m.as_mut(), None)?;
    let failed = matches!(done, larmorx_fs_core::maths::Returned::Nothing);
    if let larmorx_fs_core::maths::Returned::New(new) = done {
        m = Some(new);
    }
    if failed {
        return Err(Stop::Exit(1));
    }
    if let Some(t) = lta.xforms.first_mut() {
        t.m_l = m;
    }
    say(p, "-------- after ---------");
    let matrix = lta.xforms.first().and_then(|t| t.m_l.as_ref());
    p.matrix_print(Some(false), matrix, 5);
    say(p, "-----------------");
    Ok(())
}

/// `-ait`: the matrix inverted, the two grids' places changed.
fn invert(p: &mut Process, name: &[u8], lta: &mut Lta) -> Result<(), Stop> {
    let matrix = lta.xforms.first().and_then(|t| t.m_l.as_ref());
    let Some(inverse) = transform::inverse(p, matrix)? else {
        p.put_err(b"ERROR: inverting transform\n");
        p.matrix_print(Some(false), matrix, 5);
        return Err(Stop::Exit(1));
    };
    lta.xforms[0].m_l = Some(inverse);
    if lta.xforms[0].src.valid == 0 {
        p.put_err(b"INFO: Trying to get the source volume information from the transform name\n");
        let folder = larmorx_fs_core::strings::file_name_path(name);
        let volume = [&folder[..], b"/../orig"].concat();
        if volume.len() >= 512 {
            p.note(&FS_1046, "the whole name");
        }
        match p.read_header(&volume, ftype::UNKNOWN)? {
            Some(v) => {
                p.lta_modify_src_dst_geom(lta, Some(&v), None, 10e-4)?;
                p.put_err(b"INFO: Succeeded in retrieving the source volume info.\n");
            }
            None => {
                say_all(
                    p,
                    &[b"INFO: Failed to find ", &volume, b" as a source volume.  "],
                );
                say(p, "      The inverse c_(ras) may not be valid.");
            }
        }
    }
    let t = &mut lta.xforms[0];
    std::mem::swap(&mut t.src, &mut t.dst);
    Ok(())
}

/// FreeSurfer's names of the kinds of transforms.
fn kind_name(kind: i32) -> &'static str {
    match kind {
        lta_type::LINEAR_VOX_TO_VOX => "linear_vox_to_vox",
        lta_type::LINEAR_RAS_TO_RAS => "linear_ras_to_ras",
        lta_type::LINEAR_PHYSVOX_TO_PHYSVOX => "linear_physvox_to_physvox",
        lta_type::TRANSFORM_ARRAY_TYPE => "transform_array",
        lta_type::MORPH_3D_TYPE => "morph_3d",
        lta_type::MNI_TRANSFORM_TYPE => "mni_transform",
        lta_type::MATLAB_ASCII_TYPE => "matlab_ascii",
        lta_type::LINEAR_CORONAL_RAS_TO_CORONAL_RAS => "linear_cor_to_cor",
        lta_type::REGISTER_DAT => "register.dat",
        lta_type::FSLREG_TYPE => "FSL",
        _ => "unknown",
    }
}

/// §4.6: `m` moved by the transform, its type changed, resampled.
pub(super) fn onto(
    p: &mut Process,
    o: &Options,
    m: &mut Mri,
    t: &mut Mri,
    lta: Option<Lta>,
    labels: bool,
    threads: usize,
) -> Result<(), Stop> {
    let how = if labels {
        Resample::Nearest
    } else {
        o.resample
    };
    if let Some(mut lta) = lta {
        linear(p, o, m, t, &mut lta, (how, threads))?;
    } else if let Some(asked) = &o.transform {
        let name = &asked.name;
        if p.transform_file_name_type(name) != file_type::MORPH {
            let text = b"unknown transform type in file ";
            return Err(failed(p, &[text, name]));
        }
        morph(p, name, asked.inverted, m, t, how)?;
    } else if let Some(name) = o.like.as_ref().filter(|_| !o.out_table) {
        say_all(p, &[b"INFO: transform src into the like-volume: ", name]);
        let mut out = like(p, name, m)?;
        let to_ras = place(p, m)?;
        let to_voxel = p.extract_r_to_i(&out.geom)?;
        let a = match p.matrix_multiply(to_voxel.as_ref(), Some(&to_ras), None)? {
            larmorx_fs_core::maths::Returned::New(a) => Some(a),
            _ => None,
        };
        // (a volume that cannot be moved leaves the other's empty)
        regrid::moved(p, m, &mut out, a.as_ref(), how.code(), threads)?;
        several_frames(p, m)?;
        *m = out;
    }
    if m.kind != t.kind && !o.keep_type {
        change_type(p, o, m, t.kind, labels, threads)?;
    }
    let moved = o.transform.as_ref().is_some_and(|t| {
        // (a morph has put the volume on its atlas)
        p.transform_file_name_type(&t.name) == file_type::MORPH
    });
    if o.like.is_none() && !moved && grid::differ(m, t) {
        p.put_out(format!("Reslicing using {}", how.said()).as_bytes());
        let fill = m.outside_val as f32;
        let out = regrid::onto(p, m, t, how.code(), fill, threads)?;
        *m = out.ok_or(Stop::Exit(1))?;
    }
    Ok(())
}

/// The input's voxel-to-RAS matrix for `--like`. FS-1745: FreeSurfer's is the one made when the file was
/// read.
fn place(p: &mut Process, m: &Mri) -> Result<Matrix, Stop> {
    let now = p.extract_i_to_r(&m.geom)?;
    let Some(read) = m.geom.i_to_r else {
        return Ok(now);
    };
    let read = VolGeom::cache_matrix(&read);
    let numbers =
        |m: &Matrix| -> Vec<f32> { (0..12).map(|k| m.at(k / 4 + 1, k % 4 + 1)).collect() };
    if numbers(&read) == numbers(&now) {
        return Ok(now);
    }
    let reproduce = p.mode().reproduce();
    p.note(
        &FS_1745,
        if reproduce {
            "the file's"
        } else {
            "the command line's"
        },
    );
    Ok(if reproduce { read } else { now })
}

/// A volume on the grid of `--like`, of the input's type and frames (FS-1743).
fn like(p: &mut Process, name: &[u8], m: &Mri) -> Result<Mri, Stop> {
    let Some(like) = p.read_header(name, ftype::UNKNOWN)? else {
        p.note(&FS_1047, "an error");
        let head = format!("{PROGRAM}: the --like volume ");
        let end = b" could not be read (FreeSurfer crashes here)";
        return Err(failed(p, &[head.as_bytes(), name, end]));
    };
    let g = &like.geom;
    let mut out = p.mri_alloc_sequence(g.width, g.height, g.depth, m.kind, m.nframes)?;
    p.mri_copy_header(&like, Some(&mut out))?;
    Ok(out)
}

/// FS-1743: FreeSurfer's volume on the grid of `--like` has one frame, and it writes the others past it.
fn several_frames(p: &mut Process, m: &Mri) -> Result<(), Stop> {
    if m.nframes <= 1 {
        return Ok(());
    }
    if p.mode().reproduce() {
        p.note(&FS_1743, "FreeSurfer's crash");
        return Err(Stop::Exit(139));
    }
    p.note(&FS_1743, "every frame");
    Ok(())
}

/// A linear transform.
fn linear(
    p: &mut Process,
    o: &Options,
    m: &mut Mri,
    t: &Mri,
    lta: &mut Lta,
    (how, threads): (Resample, usize),
) -> Result<(), Stop> {
    let name = o.transform.as_ref().map_or(&[][..], |t| &t.name);
    say_all(
        p,
        &[b"INFO: Applying transformation from file ", name, b"..."],
    );
    say(p, RULE);
    let kind = kind_name(lta.kind);
    say(p, &format!("INFO: Transform Matrix ({kind})"));
    let matrix = lta.xforms.first().and_then(|t| t.m_l.as_ref());
    p.matrix_print(Some(false), matrix, 5);
    say(p, RULE);
    let code = how.code();
    if let Some(name) = &o.like {
        say(
            p,
            &format!("INFO: transform dst into the like-volume (resample_type {code})"),
        );
        let mut out = like(p, name, m)?;
        let v = regrid::by_array(p, m, Some(&mut out), lta, code, threads)?;
        if matches!(v, VolOut::Nothing) {
            return Err(failed(p, &[b"ERROR: applying transform to volume"]));
        }
        several_frames(p, m)?;
        *m = out;
        return Ok(());
    }
    if o.to.centre.is_some() {
        let voxels = p.mri_ras_xform_to_voxel_xform(m, None, matrix)?;
        let resample = p.mri_get_resample_matrix(t, m)?;
        let product = p.matrix_multiply(resample.as_ref(), voxels.as_ref(), None)?;
        if let (larmorx_fs_core::maths::Returned::New(new), Some(t)) =
            (product, lta.xforms.first_mut())
        {
            t.m_l = Some(new);
        }
        lta.kind = lta_type::LINEAR_VOX_TO_VOX;
    }
    say(
        p,
        &format!("Applying LTAtransformInterp (resample_type {code})"),
    );
    if p.gdiag_no > 0 {
        dump(p, lta);
    }
    match regrid::by_array_in_place(p, m, lta, code, threads)? {
        VolOut::New(new) => *m = new,
        _ => return Err(failed(p, &[b"ERROR: applying transform to volume"])),
    }
    if o.to.centre.is_some() {
        m.geom.c = t.geom.c;
    }
    Ok(())
}

/// `--diag`: the transform's parts.
fn dump(p: &mut Process, lta: &Lta) {
    say(
        p,
        "Dumping LTA ---------++++++++++++-----------------------",
    );
    say(p, &format!("num_xforms {}", lta.num_xforms()));
    say(p, &format!("type {}", lta.kind));
    say(p, &format!("typename {}", kind_name(lta.kind)));
    for (k, t) in lta.xforms.iter().enumerate() {
        say(
            p,
            &format!("nthxform {k} ====================================="),
        );
        for (name, v) in [("x0", t.x0), ("y0", t.y0), ("z0", t.z0), ("sigma", t.sigma)] {
            p.put_out(&floats(&format!("{name} %f\n"), &[v]));
        }
        say(p, &format!("type {}", t.kind));
        say(p, &format!("typename {}", kind_name(t.kind)));
        say(p, &format!("label {}", t.label));
        say(p, "m_L Matrix ----------");
        p.matrix_print(Some(false), t.m_l.as_ref(), 5);
        say(p, "---------------------");
        say(p, "Source Geometry ----------");
        p.lta_dump_vol_geom(&t.src);
        say(p, "Destination Geometry ----------");
        p.lta_dump_vol_geom(&t.dst);
    }
    say(
        p,
        "========-------------++++++++++++-------------------=====",
    );
}

/// A morph, or its inverse.
fn morph(
    p: &mut Process,
    name: &[u8],
    inverted: bool,
    m: &mut Mri,
    t: &mut Mri,
    how: Resample,
) -> Result<(), Stop> {
    say_all(
        p,
        &[b"INFO: Applying transformation from file ", name, b"..."],
    );
    say(p, "Applying morph_3d ...");
    let Some(mut morph) = p.transform_read(name)? else {
        let text = [
            PROGRAM.as_bytes(),
            b": could not read xform from ",
            name,
            b"\n",
        ]
        .concat();
        p.error_exit(codes::NO_FILE, &text)?;
        return Err(Stop::Exit(1));
    };
    let code = how.code();
    let v = if inverted {
        say(p, &format!("morphing from atlas with resample type {code}"));
        p.transform_apply_inverse_type(&mut morph, m, None, code)?
    } else {
        say(p, &format!("morphing to atlas with resample type {code}"));
        p.transform_apply_type(&mut morph, m, None, code)?
    };
    let VolOut::New(new) = v else {
        return Err(no_volume(p, "the morph"));
    };
    *m = new;
    if inverted && p.mode().reproduce() {
        p.note(&FS_1048, "t.mgz written");
        p.mri_write(m, b"t.mgz", -1)?;
    } else if inverted {
        p.note(&FS_1048, "no t.mgz");
    }
    if !inverted {
        let atlas = p.transform_dst_geometry(&morph)?;
        p.use_vol_geom(&atlas, t)?;
    }
    Ok(())
}

/// The voxels in the template's type.
fn change_type(
    p: &mut Process,
    o: &Options,
    m: &mut Mri,
    to: i32,
    labels: bool,
    threads: usize,
) -> Result<(), Stop> {
    let no_scale = if labels { 1 } else { o.no_scale };
    let (from, into) = (grid::kind_name(m.kind), grid::kind_name(to));
    say(
        p,
        &format!("changing data type from {from} to {into} (noscale = {no_scale})..."),
    );
    retype::change(p, m, to, no_scale, threads)
}
