// SPDX-License-Identifier: Apache-2.0
//! The mask moved onto the volume by a transform (`specs/mri_mask.md` §2.5).

use larmorx_core::defects::FS_1134;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri, VolGeom};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::volume::VolOut;
use larmorx_fs_core::volume::ltachain::LtaInto;
use larmorx_fs_core::volume::ltaread::file_type;
use larmorx_fs_core::{Process, Stop};

use super::{CRASHED, Options, PROGRAM, singular};
use crate::regrid;
use crate::transform::{self, Kind};

/// How far two geometries' numbers may be apart, from here to the end of the program.
const TOLERANCE: f64 = 10e-4;

/// The mask resampled by the transform `name`, the nearest voxel's value; none: FS-1135.
pub(super) fn by_transform(
    p: &mut Process,
    o: &Options,
    name: &[u8],
    m: &Mri,
    mut mask: Mri,
) -> Result<Option<Mri>, Stop> {
    p.put_out(b"Applying transform to the mask volume\n");
    let file = larmorx_fs_core::strings::file_name_only(name);
    if file != b"identity.nofile" && p.transform_file_name_type(name) == file_type::MORPH {
        return by_morph(p, name, m, mask);
    }
    // (`-xform` has written its line on standard error)
    let Some(read) = transform::read(p, name, Kind::Named, false)? else {
        return Err(unread(p, name)?);
    };
    let Some(mut lta) = p.lta_reduce(&read)? else {
        return Err(no_chain(p, name));
    };
    ends(p, o, &mut lta)?;
    p.lta_change_type(&mut lta, lta_type::LINEAR_VOX_TO_VOX)?;

    let lt = &lta.xforms[0];
    let ends = (lt.src.clone(), lt.dst.clone());
    if turned(p, &mask, m, ends)? {
        p.lta_invert(&mut lta, LtaInto::Itself)?;
    }
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    match regrid::by_array(p, &mut mask, None, &mut lta, 0, threads)? {
        VolOut::New(moved) => Ok(Some(moved)),
        VolOut::Src => Ok(Some(mask)),
        _ => {
            singular(p, name)?;
            Ok(None)
        }
    }
}

/// The mask resampled by a morph: onto the atlas, or by the morph's inverse onto the image.
fn by_morph(p: &mut Process, name: &[u8], m: &Mri, mut mask: Mri) -> Result<Option<Mri>, Stop> {
    let Some(mut morph) = p.transform_read(name)? else {
        return Err(unread(p, name)?);
    };
    let ends = (
        p.transform_src_geometry(&morph)?,
        p.transform_dst_geometry(&morph)?,
    );
    if turned(p, &mask, m, ends)? {
        let (done, out, err) =
            transform::apart(p, |q| q.transform_invert_replace(&mut morph, Some(m)));
        p.put_out(&out);
        // (the library's line about the inverse to be made has no end yet)
        if out.ends_with(b"explicitely! ") {
            p.put_out(b"\n");
        }
        p.put_err(&err);
        done?;
    }
    let out = p.transform_apply_type(&mut morph, &mut mask, None, 0)?;
    let VolOut::New(mut moved) = out else {
        return Ok(None);
    };
    // (a crop asks where its voxels lie: on their new grid)
    p.reinit_cache(&mut moved.geom)?;
    Ok(Some(moved))
}

/// The transform's file gives none.
fn unread(p: &mut Process, name: &[u8]) -> Result<Stop, Stop> {
    let text = format!("{PROGRAM}: could not read transform file ");
    p.error_exit(codes::NO_FILE, &[text.as_bytes(), name].concat())?;
    Ok(Stop::Exit(1))
}

/// Whether the transform, whose ends are given, goes from the volume to the mask: it is to be
/// inverted then. An error where it links other grids.
fn turned(p: &mut Process, mask: &Mri, m: &Mri, ends: (VolGeom, VolGeom)) -> Result<bool, Stop> {
    let meets = |p: &mut Process, mask_end: &VolGeom, input_end: &VolGeom| {
        let mut equal = |v: &Mri, end: &VolGeom| {
            let mut g = VolGeom::default();
            p.get_vol_geom(&v.geom, &mut g);
            p.vg_is_equal(&g, end, TOLERANCE) != 0
        };
        equal(mask, mask_end) && equal(m, input_end)
    };
    let (src, dst) = ends;
    if meets(p, &src, &dst) {
        return Ok(false);
    }
    if !meets(p, &dst, &src) {
        p.error_exit(codes::BAD_PARM, b"ERROR: transform geometry does not match")?;
    }
    p.put_out(b"Inverting transform to match MRI geometries\n");
    Ok(true)
}

/// FS-1134: transforms that do not follow one another.
fn no_chain(p: &mut Process, name: &[u8]) -> Stop {
    if p.mode().reproduce() {
        p.note(&FS_1134, "FreeSurfer's crash");
        return CRASHED;
    }
    p.note(&FS_1134, "an error");
    let tail = b" do not chain into one\n";
    p.put_err(&[b"mri_mask: ERROR: the transforms of ", name, tail].concat());
    Stop::Exit(1)
}

/// The geometries of the transform's two ends: its own, or the volumes' given for them.
fn ends(p: &mut Process, o: &Options, lta: &mut Lta) -> Result<(), Stop> {
    let bail = |p: &mut Process, text: &str| {
        p.put_err(text.as_bytes());
        p.error_exit(codes::BAD_PARM, b"Bailing out...\n")
    };
    if lta.xforms[0].src.valid == 0 {
        match &o.from {
            Some(v) => {
                p.lta_modify_src_dst_geom(lta, Some(v), None, TOLERANCE)?;
            }
            None => bail(
                p,
                "The transform does not have the valid src volume info.\n\
                 Either you give src volume info by option -lta_src or\n\
                 make the transform to have the valid src info.\n",
            )?,
        }
    }
    if lta.xforms[0].dst.valid == 0 {
        match &o.to {
            Some(v) => {
                p.lta_modify_src_dst_geom(lta, None, Some(v), TOLERANCE)?;
            }
            None => bail(
                p,
                "The transform does not have the valid dst volume info.\n\
                 Either you give src volume info by option -lta_dst or\n\
                 make the transform to have the valid dst info.\n\
                 If the dst was average_305, then you can set\n\
                 environmental variable USE_AVERAGE305 true\n\
                 without giving the dst volume for RAS-to-RAS transform.\n",
            )?,
        }
    }
    Ok(())
}
