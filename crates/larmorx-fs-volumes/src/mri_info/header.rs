// SPDX-License-Identifier: Apache-2.0
//! A volume's header as numbers, with `mri_info`'s report of it, from one reading of the file.

use larmorx_fs_core::io::format::type_to_string;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::volume::intent_name;
use larmorx_fs_core::{Process, Stop};

use super::answers::precision;
use super::report::{self, orientation};
use super::{Answers, INTENT_WARP};
use crate::formats::AnyFormat;
use crate::input::is_conformed;

/// What `mri_info` says of a volume.
#[derive(Clone, Debug)]
pub struct Header {
    /// Columns, rows, slices and frames.
    pub shape: [i32; 4],
    /// The voxels' type (`uchar`, `float`, ...); none for a type without a name.
    pub data_type: Option<&'static str>,
    /// Columns, rows and slices, in mm.
    pub voxel_size: [f32; 3],
    /// Milliseconds.
    pub tr: f32,
    pub te: f32,
    pub ti: f32,
    /// Radians.
    pub flip_angle: f64,
    pub fov: f32,
    pub dof: i32,
    pub field_strength: f32,
    pub phase_encoding: Option<Vec<u8>>,
    pub intent: &'static str,
    /// Whether the file gives the volume's place in the scanner.
    pub ras_good: bool,
    /// Voxel to scanner RAS, and to tkregister's RAS, row by row.
    pub vox2ras: [[f32; 4]; 4],
    pub vox2ras_tkr: [[f32; 4]; 4],
    pub orientation: [u8; 3],
    pub slice_direction: &'static str,
    pub conformed: bool,
    pub talairach: Vec<u8>,
    pub command_lines: Vec<Vec<u8>>,
}

fn rows(m: &Matrix) -> [[f32; 4]; 4] {
    [1, 2, 3, 4].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)))
}

/// The header of the volume `name`, or none after the reader's message; its report, as
/// `mri_info <name>` prints it, goes to the process's standard output.
pub fn header(p: &mut Process, name: &[u8]) -> Result<Option<Header>, Stop> {
    let kind = p.mri_identify(name);
    let Some(m) = p.read_header(name, kind)? else {
        return Ok(None);
    };
    let g = &m.geom;
    let vox2ras = rows(&p.extract_i_to_r(g)?);
    let vox2ras_tkr = rows(&p.vox2ras_tkreg(g)?);
    let format = type_to_string(kind);
    if m.intent == INTENT_WARP {
        report::warp(p, &m, name, format)?;
    } else {
        report::volume(p, &m, name, format, &mut Answers::Standard)?;
    }
    Ok(Some(Header {
        shape: [g.width, g.height, g.depth, m.nframes],
        data_type: precision(m.kind, true),
        voxel_size: [g.xsize, g.ysize, g.zsize],
        tr: m.tr,
        te: m.te,
        ti: m.ti,
        flip_angle: m.flip_angle,
        fov: m.fov,
        dof: m.dof,
        field_strength: m.field_strength,
        phase_encoding: m.pedir.clone(),
        intent: intent_name(m.intent),
        ras_good: g.ras_good_flag != 0,
        vox2ras,
        vox2ras_tkr,
        orientation: orientation(p, g),
        slice_direction: p.slice_direction_name(g),
        conformed: is_conformed(p, g),
        talairach: m.transform_fname.clone(),
        command_lines: m.cmdlines.clone(),
    }))
}
