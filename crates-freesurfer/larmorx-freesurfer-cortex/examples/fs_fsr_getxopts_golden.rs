// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `fsr-getxopts` for `validation/probes/fs-cortex/fsr_getxopts.py --golden`
//! (`tests/shared/golden.rs`, `Golden::example`, says the commands).

#[path = "../tests/scripts_golden/common.rs"]
mod common;

fn main() {
    common::FSR_GETXOPTS.example();
}
