// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mri_mergelabels` for `validation/probes/fs-cortex/mri_mergelabels.py --golden`
//! (`tests/shared/golden.rs`, `Golden::example`, says the commands).

#[path = "../tests/scripts_golden/common.rs"]
mod common;

fn main() {
    common::MRI_MERGELABELS.example();
}
