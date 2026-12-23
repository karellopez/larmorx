// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `rca_surfreg` for
//! `validation/probes/fs-cortex/rca_surfreg.py --golden` (`tests/shared/golden.rs`,
//! `Golden::example`, says the commands).

#[path = "../tests/rca_surfreg_golden/common.rs"]
mod common;

fn main() {
    common::GOLDEN.example();
}
