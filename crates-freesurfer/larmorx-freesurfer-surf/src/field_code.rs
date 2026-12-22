// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! fs.surf's `utils/field_code.cpp` (lines 26-133) and `include/field_code.h`: the fields of the
//! registration templates by number: each one's file name (`ReturnFieldName`; none for the two
//! curvatures computed from a surface) and whether it is a distance (`IsDistanceField`), for
//! `mrisp_paint` (track F; `mris_register` and `mris_make_template` use them too). The field
//! labels (`InitFieldLabel` ...) come with `mris_register`.

use larmorx_freesurfer_core::log::Fatal;

use crate::coords::Io;

/// The fields' file names by number (`*_CORR_FRAME`, `OVERLAY_FRAME`,
/// `DISTANCE_TRANSFORM_FRAME`): `None` for the inflated surface's mean curvature (0) and the
/// curvature (2), which are computed.
const NAMES: [Option<&str>; 16] = [
    None,
    Some("sulc"),
    None,
    Some("graymid"),
    Some("T1mid"),
    Some("T2mid"),
    Some("PDmid"),
    Some("amygdala_dist"),
    Some("hippocampus_dist"),
    Some("pallidum_dist"),
    Some("putamen_dist"),
    Some("caudate_dist"),
    Some("latventricle_dist"),
    Some("inflatventricle_dist"),
    Some("overlay"),
    Some("distance_transform"),
];

/// A number that names no field: `ERROR: unknown field` (after an empty line) on standard error,
/// `exit(-1)`.
fn unknown(io: &mut Io) -> Fatal {
    let _ = io.err.write_all(b"\nERROR: unknown field\n");
    Fatal::Exit(255)
}

/// `ReturnFieldName(which_field)`: the field's file name, `None` for a field computed from a
/// surface; the program's end for a number that names none.
pub fn return_field_name(io: &mut Io, which: i32) -> Result<Option<&'static str>, Fatal> {
    usize::try_from(which)
        .ok()
        .and_then(|n| NAMES.get(n).copied())
        .ok_or_else(|| unknown(io))
}

/// `IsDistanceField(which_field)`: the subcortical distances (7 to 13) and the distance transform
/// (15); the program's end for a number that names no field.
pub fn is_distance_field(io: &mut Io, which: i32) -> Result<bool, Fatal> {
    return_field_name(io, which)?;
    Ok(matches!(which, 7..=13 | 15))
}
