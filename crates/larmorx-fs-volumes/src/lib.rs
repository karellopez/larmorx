// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's volume programs and the small helpers its scripts call, clean rooms.
//!
//! Each program is a module written from its spec (`specs/<program>.md`) and from black-box runs of
//! the official program, on the services of [`larmorx_fs_core`]. [`PROGRAMS`] lists them, [`run`]
//! runs one with FreeSurfer's arguments: a program is a function of a [`Process`] (its streams,
//! environment and defects' mode) and its arguments, and ends with an exit status.
//!
//! | Program | Spec | Module |
//! |---|---|---|
//! | `AntsDenoiseImageFs` | `specs/AntsDenoiseImageFs.md` | [`ants_denoise`] |
//! | `AntsN4BiasFieldCorrectionFs` | `specs/AntsN4BiasFieldCorrectionFs.md` | [`ants_n4`] |
//! | `avi2talxfm` | `specs/freesurfer-classic-small.md` §4 | [`avi2talxfm`] |
//! | `fs_temp_file` | `specs/fs_temp_file.md` | [`fs_temp_file`] |
//! | `getfullpath` | `specs/getfullpath.md` | [`getfullpath`] |
//! | `lta_convert` | `specs/lta_convert.md` | [`lta_convert`] |
//! | `mri_add_new_tp` | `specs/freesurfer-small-scripts.md` §5 | [`mri_add_new_tp`] |
//! | `mri_add_xform_to_header` | `specs/mri_add_xform_to_header.md` | [`mri_add_xform_to_header`] |
//! | `mri_binarize` | `specs/mri_binarize.md` | [`mri_binarize`] |
//! | `mri_cc` | `specs/mri_cc.md` | [`mri_cc`] |
//! | `mri_compile_edits` | `specs/freesurfer-longitudinal.md` §4 | [`mri_compile_edits`] |
//! | `mri_concat` | `specs/mri_concat.md` | [`mri_concat`] |
//! | `mri_concatenate_lta` | `specs/freesurfer-longitudinal.md` §1 | [`mri_concatenate_lta`] |
//! | `mri_convert` | `specs/mri_convert.md` | [`mri_convert`] |
//! | `mri_coreg` | `specs/mri_coreg.md` | [`mri_coreg`] |
//! | `mri_diff` | `specs/freesurfer-longitudinal.md` §5 | [`mri_diff`] |
//! | `mri_edit_wm_with_aseg` | `specs/mri_edit_wm_with_aseg.md` | [`mri_edit_wm_with_aseg`] |
//! | `mri_fill` | `specs/mri_fill.md` | [`mri_fill`] |
//! | `mri_fuse_segmentations` | `specs/freesurfer-longitudinal.md` §3 | [`mri_fuse_segmentations`] |
//! | `mri_info` | `specs/mri_info.md` | [`mri_info`] |
//! | `mri_make_uchar` | `specs/mri_make_uchar.md` | [`mri_make_uchar`] |
//! | `mri_map_cpdat` | `specs/freesurfer-longitudinal.md` §2 | [`mri_map_cpdat`] |
//! | `mri_mask` | `specs/mri_mask.md` | [`mri_mask`] |
//! | `mri_matrix_multiply` | `specs/freesurfer-classic-small.md` §2 | [`mri_matrix_multiply`] |
//! | `mri_normalize` | `specs/mri_normalize.md` | [`mri_normalize`] |
//! | `mri_nu_correct.mni` | `specs/mri_nu_correct.mni.md` | [`mri_nu_correct`] |
//! | `mri_pretess` | `specs/mri_pretess.md` | [`mri_pretess`] |
//! | `mri_robust_register` | `specs/mri_robust_register.md` | [`mri_robust_register`] |
//! | `mri_robust_template` | `specs/mri_robust_template.md` | [`mri_robust_template`] |
//! | `mri_seg_diff` | `specs/freesurfer-small-scripts.md` §15 | [`mri_seg_diff`] |
//! | `mri_segment` | `specs/mri_segment.md` | [`mri_segment`] |
//! | `mri_segstats` | `specs/mri_segstats.md` | [`mri_segstats`] |
//! | `mri_vol2vol` | `specs/mri_vol2vol.md` | [`mri_vol2vol`] |
//! | `mri_watershed` (in work, not in the list of programs yet) | `specs/mri_watershed.md` | [`mri_watershed`] |
//! | `mris_calc` | `specs/mris_calc.md` | [`mris_calc`] |
//! | `talairach_afd` | `specs/freesurfer-classic-small.md` §1 | [`talairach_afd`] |
#![forbid(unsafe_code)]

pub mod annotation;
pub mod ants_denoise;
pub mod ants_n4;
pub mod apart;
pub mod argparse;
pub mod atlas;
pub mod avi2talxfm;
pub mod bits;
pub mod clusters;
pub mod cxx;
pub mod ends;
pub mod formats;
pub mod fs_temp_file;
pub mod getfullpath;
pub mod input;
pub mod interior;
pub mod itk_image;
pub mod labels;
pub mod lta_convert;
pub mod mri_add_new_tp;
pub mod mri_add_xform_to_header;
pub mod mri_binarize;
pub mod mri_cc;
pub mod mri_compile_edits;
pub mod mri_concat;
pub mod mri_concatenate_lta;
pub mod mri_convert;
pub mod mri_coreg;
pub mod mri_diff;
pub mod mri_edit_wm_with_aseg;
pub mod mri_fill;
pub mod mri_fuse_segmentations;
pub mod mri_info;
pub mod mri_make_uchar;
pub mod mri_map_cpdat;
pub mod mri_mask;
pub mod mri_matrix_multiply;
pub mod mri_normalize;
pub mod mri_nu_correct;
pub mod mri_pretess;
pub mod mri_robust_register;
pub mod mri_robust_template;
pub mod mri_seg_diff;
pub mod mri_segment;
pub mod mri_segstats;
pub mod mri_vol2vol;
// (in work: not in the list of programs yet)
#[allow(dead_code)]
pub mod mri_watershed;
pub mod mris_calc;
mod of_freesurfer;
pub mod regrid;
pub mod removals;
pub mod robust;
pub mod script;
pub mod segmentation;
pub mod series;
pub mod small;
pub mod spline;
pub mod surface;
pub mod surface_move;
pub mod surface_text;
pub mod talairach_afd;
pub mod tessellation;
pub mod text;
pub mod transform;
pub mod voxels;

use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Environment, Process, Stop};

/// A program's body: its arguments, the program's name first, to its exit status (or the call that
/// ended it).
pub type Body = fn(&mut Process, &[Vec<u8>]) -> Result<i32, Stop>;

/// The programs, by FreeSurfer's names.
pub const PROGRAMS: &[(&str, Body)] = &[
    ("AntsDenoiseImageFs", ants_denoise::program),
    ("AntsN4BiasFieldCorrectionFs", ants_n4::program),
    ("avi2talxfm", avi2talxfm::program),
    ("fs_temp_file", fs_temp_file::program),
    ("getfullpath", getfullpath::program),
    ("lta_convert", lta_convert::program),
    ("mri_add_new_tp", mri_add_new_tp::program),
    ("mri_add_xform_to_header", mri_add_xform_to_header::program),
    ("mri_binarize", mri_binarize::program),
    ("mri_cc", mri_cc::program),
    ("mri_compile_edits", mri_compile_edits::program),
    ("mri_concat", mri_concat::program),
    ("mri_concatenate_lta", mri_concatenate_lta::program),
    ("mri_convert", mri_convert::program),
    ("mri_coreg", mri_coreg::program),
    ("mri_diff", mri_diff::program),
    ("mri_edit_wm_with_aseg", mri_edit_wm_with_aseg::program),
    ("mri_fill", mri_fill::program),
    ("mri_fuse_segmentations", mri_fuse_segmentations::program),
    ("mri_info", mri_info::program),
    ("mri_make_uchar", mri_make_uchar::program),
    ("mri_map_cpdat", mri_map_cpdat::program),
    ("mri_mask", mri_mask::program),
    ("mri_matrix_multiply", mri_matrix_multiply::program),
    ("mri_normalize", mri_normalize::program),
    ("mri_nu_correct.mni", mri_nu_correct::program),
    ("mri_pretess", mri_pretess::program),
    ("mri_robust_register", mri_robust_register::program),
    ("mri_robust_template", mri_robust_template::program),
    ("mri_seg_diff", mri_seg_diff::program),
    ("mri_segment", mri_segment::program),
    ("mri_segstats", mri_segstats::program),
    ("mri_vol2vol", mri_vol2vol::program),
    ("mri_watershed", mri_watershed::program),
    ("mris_calc", mris_calc::program),
    ("talairach_afd", talairach_afd::program),
];

/// Runs the program `name` with FreeSurfer's arguments: its exit status, `None` for a program this
/// crate does not have. The notices of the defects met are written on standard error at the end.
pub fn run(
    name: &str,
    args: &[Vec<u8>],
    env: Environment,
    mode: UpstreamDefects,
    out: Box<dyn Write + Send>,
    err: Box<dyn Write + Send>,
) -> Option<i32> {
    let (_, body) = PROGRAMS.iter().find(|(n, _)| *n == name)?;
    let mut argv = vec![name.as_bytes().to_vec()];
    argv.extend_from_slice(args);
    let mut process = Process::new(env, mode, out, err);
    process.progname = argv[0].clone();
    process.set_io_threads(thread_count(process.env.get("OMP_NUM_THREADS")));
    let status = body(&mut process, &argv).unwrap_or_else(Stop::status);
    let notices = process.take_notices();
    notices.print(process.err());
    process.flush();
    Some(status)
}
