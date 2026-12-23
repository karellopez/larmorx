// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mris_convert` for
//! `validation/probes/fs-cortex/mris_convert.py --golden` (`tests/shared/golden.rs`,
//! `Golden::example`, says the commands).

#[path = "../tests/mris_convert_golden/common.rs"]
mod common;

fn main() {
    common::GOLDEN.example();
}
