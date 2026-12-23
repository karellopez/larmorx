// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mri_surf2surf` for `validation/probes/fs-blackbox-golden/golden.py`.

#[path = "../tests/mri_surf2surf_golden/common.rs"]
mod common;

fn main() {
    common::GOLDEN.example();
}
