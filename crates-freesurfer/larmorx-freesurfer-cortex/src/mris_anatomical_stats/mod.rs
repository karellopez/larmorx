// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_anatomical_stats` (queue item 3.5-20, track F): FreeSurfer 8.2.0's
//! `mris_anatomical_stats/mris_anatomical_stats.cpp`, the area, gray matter volume, thickness and
//! curvature statistics of a surface, a label or each structure of an annotation (recon-all:
//! `mris_anatomical_stats -no-th3 -mgz -cortex ../label/lh.cortex.label -f ../stats/lh.aparc.stats -b
//! -a ../label/lh.aparc.annot -c ../label/aparc.annot.ctab <subject> lh white`, and the same for the
//! pial surface, the other atlases and the exvivo labels).
//!
//! - [`main`] holds the program (`main`) and its entry point [`main::run`];
//! - [`options`] the command line (`get_option`, `print_usage`, `print_help`);
//! - [`table`] the table file (`-f`) and the lines of a structure.
//! - The vertex volumes (`MRISvolumeTH3`), the smoothing and the brain volume statistics are
//!   fs.surf's (`surfvol`, `brainvol`).

pub mod main;
pub mod options;
pub mod table;
