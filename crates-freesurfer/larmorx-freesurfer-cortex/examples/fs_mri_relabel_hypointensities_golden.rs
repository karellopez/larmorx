// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mri_relabel_hypointensities` for
//! `validation/probes/fs-cortex/mri_relabel_hypointensities.py --golden` (`tests/shared/golden.rs`,
//! `Golden::example`, says the commands).

#[path = "../tests/mri_relabel_hypointensities_golden/common.rs"]
mod common;

fn main() {
    common::GOLDEN.example();
}
