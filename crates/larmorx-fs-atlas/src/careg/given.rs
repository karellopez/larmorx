// SPDX-License-Identifier: Apache-2.0
//! `-L <morph> <transform>` and `-X <morph>`: the registration starts from a morph that an earlier run made
//! (recon-all's longitudinal stream gives a time point the base's). Found by running FreeSurfer's program:
//!
//! - the nodes' positions and starts are the file's, its grid too; its spacing, labels and image are not used: the
//!   labels are the atlas's, the volumes the barrier measures against are the file's spacing cubed over its
//!   affine's determinant, one for all (each node's own where that is 0);
//! - a node on a face of the grid is area-invalid: no barrier energy and no fold is counted there;
//! - `<base>.invalid.mgz` and `<base>.status.mgz` are written;
//! - the second file's inverse moves the positions (not the starts), as a transform between the images' voxels.

use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Mri, VolGeom, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use crate::cli::From;
use crate::em::cli::Rows;
use crate::em::program::{End, fatal, file_name, line};
use crate::mgh::Place;
use crate::reg::{P3, PLACE_INVALID};

/// A morph that a registration starts from.
pub(crate) struct Given {
    pub dims: [usize; 3],
    pub pos: Vec<P3>,
    pub orig: Vec<P3>,
    /// The nodes' validity ([`crate::reg::Reg::given`]).
    pub invalid: Vec<u8>,
    /// The parallelepipeds' volume at the start; `None`: each its own.
    pub volume: Option<f32>,
    /// The affine the file holds, which the output holds too, and the type of its positions.
    pub affine: Option<Rows>,
    pub kind: i32,
    /// The fields that hold the image's and the atlas's names: the output's are written over them.
    pub names: [Vec<u8>; 2],
}

/// Reads the morph `name`, moves it by the inverse of the transform `by`, and writes the two volumes.
pub(crate) fn read(
    p: &mut Process,
    (name, by): (&[u8], Option<&[u8]>),
    (base, place): (&[u8], &Place),
) -> Result<Given, End> {
    let Some(m) = p.gcam_read(&file_name(name, place))? else {
        let text = [b"mri_ca_register: could not read transform from ", name].concat();
        return Err(fatal(p, codes::NO_FILE, &text));
    };
    let n = m.len();
    let nodes: Vec<_> = (0..n).map(|i| m.node(i)).collect();
    let mut given = Given {
        dims: m.grid().map(|v| v.max(0) as usize),
        pos: nodes.iter().map(|v| v.now).collect(),
        orig: nodes.iter().map(|v| v.orig).collect(),
        invalid: nodes.iter().map(|v| v.invalid).collect(),
        volume: (m.det.abs() >= f64::from(f32::EPSILON)).then(|| {
            let cube = f64::from(m.spacing).powi(3);
            if m.det > 0.0 {
                (cube / m.det) as f32
            } else {
                0.0
            }
        }),
        affine: m
            .affine
            .as_ref()
            .map(|a| [0, 1, 2, 3].map(|r| [0, 1, 2, 3].map(|c| a.at(r + 1, c + 1)))),
        kind: m.kind,
        names: [&m.image, &m.atlas].map(|g| g.name.0[..512].to_vec()),
    };
    if let Some(by) = by.filter(|&b| !is_identity(b)) {
        move_back(p, &mut given, by, place)?;
    }
    let space = m.atlas.to_vol_geom();
    for (what, value) in [("invalid", true), ("status", false)] {
        let file = [base, format!(".{what}.mgz").as_bytes()].concat();
        let mut text = b"writing ".to_vec();
        text.extend_from_slice(&file);
        line(p, text);
        let of = |i: usize| {
            if value {
                f32::from(given.invalid[i])
            } else {
                0.0
            }
        };
        volume(
            p,
            &given.dims,
            (&space, m.spacing),
            of,
            &file_name(&file, place),
        )?;
    }
    Ok(given)
}

/// Whether a transform's name is the one that stands for no transform.
fn is_identity(name: &[u8]) -> bool {
    let at = larmorx_fs_core::files::last_separator(name).map_or(0, |i| i + 1);
    &name[at..] == b"identity.nofile"
}

/// The positions moved by the inverse of the transform in the file `by`.
fn move_back(p: &mut Process, given: &mut Given, by: &[u8], place: &Place) -> Result<(), End> {
    let Some(mut lta) = p.lta_read_ex(by, &mut From(place))? else {
        let text = [
            b"mri_ca_register: could not read longitudinal registration file ",
            by,
        ]
        .concat();
        return Err(fatal(p, codes::NO_FILE, &text));
    };
    if lta.kind != lta_type::LINEAR_VOX_TO_VOX {
        line(p, "Converting to LTA type LINEAR_VOXEL_TO_VOXEL...");
        p.lta_change_type(&mut lta, lta_type::LINEAR_VOX_TO_VOX)?;
        line(p, "After conversion:");
        for m in lta.xforms.iter().filter_map(|x| x.m_l.as_ref()) {
            let mut text = b"1 4 4\n".to_vec();
            for r in 1..=4 {
                for c in 1..=4 {
                    text.extend_from_slice(&sprintf_f64(b"%+f  ", f64::from(m.at(r, c))));
                }
                text.push(b'\n');
            }
            p.put_out(&text);
        }
    }
    let Some(m) = lta.xforms.first().and_then(|x| x.m_l.as_ref()) else {
        return Ok(());
    };
    let inverse = crate::ca::moved::made(p.matrix_inverse(Some(m), None)?);
    let Some(l) = inverse.map(|m| crate::ca::moved::rows(&m)) else {
        return Ok(());
    };
    for (v, &k) in given.pos.iter_mut().zip(&given.invalid) {
        if k != PLACE_INVALID {
            *v = crate::em::affine::single::place(&l, v.map(|c| c as f32)).map(f64::from);
        }
    }
    Ok(())
}

/// A number of each node written as a volume of the nodes' grid in the space of the file's atlas.
fn volume(
    p: &mut Process,
    dims: &[usize; 3],
    (space, step): (&VolGeom, i32),
    of: impl Fn(usize) -> f32,
    name: &[u8],
) -> Result<(), Stop> {
    let [w, h, d] = *dims;
    let mut m = p.mri_alloc_sequence(w as i32, h as i32, d as i32, types::FLOAT, 1)?;
    let v = &mut m.geom;
    (v.x, v.y, v.z, v.c) = (space.x, space.y, space.z, space.c);
    let step = step as f32;
    p.mri_set_resolution(
        &mut m,
        space.xsize * step,
        space.ysize * step,
        space.zsize * step,
    )?;
    let mut bytes = vec![0u8; 4 * w * h * d];
    for (o, b) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y, z) = (o % w, o / w % h, o / (w * h));
        *b = of((x * h + y) * d + z).to_le_bytes();
    }
    m.voxels = Some(bytes);
    let m: &mut Mri = &mut m;
    p.mri_write(m, name, 0)?;
    Ok(())
}
