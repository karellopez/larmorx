// SPDX-License-Identifier: Apache-2.0
//! The options of `mri_binarize` that are programs of their own (`specs/mri_binarize.md` §1.2):
//! each ends the program where it stands.

use larmorx_core::cscan::sscanf_f64;
use larmorx_core::defects::FS_1024;
use larmorx_fs_core::clib::atoi;
use larmorx_fs_core::messages::exit_status;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::strings::stricmp;
use larmorx_fs_core::{Process, Stop};

use super::options::{no_number, number_or_end};
use crate::input::Reader;
use crate::transform::{self, Kind};

fn write(p: &mut Process, m: &mut Mri, name: &[u8]) -> Stop {
    match p.mri_write(m, name, -1) {
        Ok(status) => Stop::Exit(exit_status(status)),
        Err(stop) => stop,
    }
}

/// `--ohe`: a segmentation's labels as frames of 0 and 1.
pub(super) fn one_hot(p: &mut Process, seg: &[u8], out: &[u8], labels: &[Vec<u8>]) -> Stop {
    let labels: Vec<i32> = labels.iter().map(|w| atoi(w)).collect();
    let made = Reader::default().read_named(p, seg).and_then(|seg| {
        let seg = seg.ok_or(Stop::Exit(1))?;
        p.mri_one_hot_encode(&seg, &labels, 1)
    });
    match made {
        Ok(mut m) => write(p, &mut m, out),
        Err(stop) => stop,
    }
}

/// `--crop-around-ras`: a box around a point of the scanner's space.
pub(super) fn crop_around(p: &mut Process, words: &[Vec<u8>]) -> Stop {
    crop(p, words).unwrap_or_else(|stop| stop)
}

fn crop(p: &mut Process, words: &[Vec<u8>]) -> Result<Stop, Stop> {
    const OPTION: &[u8] = b"--crop-around-ras";
    let [out, input, lta, centre @ ..] = words else {
        return Err(Stop::Exit(1));
    };
    let mut reader = Reader::default();
    let Some(mut m) = reader.read_named(p, input)? else {
        return Err(Stop::Exit(1));
    };
    let lta = if stricmp(lta, b"nolta") == 0 {
        None
    } else {
        Some(transform::read(p, lta, Kind::Named, false)?.ok_or(Stop::Exit(1))?)
    };
    let ras = if stricmp(&centre[0], b"cras") == 0 {
        p.put_out(&[b"Getting cras from ", &centre[1][..], b"\n"].concat());
        let of = reader.read_named(p, &centre[1])?.ok_or(Stop::Exit(1))?;
        of.geom.c.map(f64::from)
    } else {
        let mut ras = [0.0; 3];
        for (v, w) in ras.iter_mut().zip(centre) {
            *v = sscanf_f64(w).ok_or_else(|| no_number(p, OPTION, w))?;
        }
        ras
    };
    let mut fov = [0; 3];
    for (v, w) in fov.iter_mut().zip(&centre[3..]) {
        *v = number_or_end(p, OPTION, w)?;
    }
    let mut keep = Vec::new();
    for w in &centre[6..] {
        keep.push(number_or_end(p, OPTION, w)?);
    }
    let cropped = p.mri_crop_around_ras(&mut m, ras, fov, lta.as_ref(), &keep)?;
    let mut cropped = cropped.ok_or(Stop::Exit(1))?;
    Ok(write(p, &mut cropped, out))
}

/// `--dilate-vertex` and `--dilate-vertex-sum`: the usage of too few arguments (FS-1024); the
/// rest needs FreeSurfer's surfaces, which larmorx does not read yet.
pub(super) fn dilate_vertex(p: &mut Process, option: &[u8], after: &[Vec<u8>]) -> Stop {
    let sum = stricmp(option, b"--dilate-vertex-sum") == 0;
    if after.len() < if sum { 5 } else { 4 } {
        let what = if sum {
            "--dilate-vertex-sum vno surf measure target outmask"
        } else if p.mode().fix() {
            p.note(&FS_1024, "the usage of --dilate-vertex");
            "--dilate-vertex vno surf radius outmask"
        } else {
            p.note(&FS_1024, "the usage of --dilate-vertex-sum");
            "--dilate-vertex-sum vno surf radius outmask"
        };
        p.put_out(format!("USAGE: {what}\n").as_bytes());
        return Stop::Exit(1);
    }
    super::not_yet(
        p,
        "read FreeSurfer's surfaces (mri_binarize --dilate-vertex)",
    )
}
