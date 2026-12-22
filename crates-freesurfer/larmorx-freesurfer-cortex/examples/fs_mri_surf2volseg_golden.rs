// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mri_surf2volseg` for
//! `validation/probes/fs-cortex/mri_surf2volseg.py --golden` (`tests/shared/golden.rs`,
//! `Golden::example`, says the commands).

#[path = "../tests/mri_surf2volseg_golden/common.rs"]
mod common;

fn main() {
    common::GOLDEN.example();
}
