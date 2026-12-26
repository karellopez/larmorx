// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `fslregister` for `validation/probes/fs-blackbox-golden/golden.py`.

#[path = "../tests/fslregister_golden/common.rs"]
mod common;

fn main() {
    common::golden().example();
}
