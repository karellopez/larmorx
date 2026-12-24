// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mni152reg`: its command line and what must be there (what it does is `fslregister`'s, which needs
//! FSL's FLIRT). Shared by the test `mni152reg_golden` and the example `fs_mni152reg_golden`.
#![allow(dead_code)]

#[path = "../fslregister_golden/common.rs"]
pub mod fslregister;

use cases::Golden;
pub use fslregister::bbregister::segreg::cases;
use fslregister::bbregister::segreg::split;
use larmorx_freesurfer_cortex::mni152reg::main as program;

/// The script's cases.
pub fn golden() -> Golden {
    Golden {
        run: program::run,
        cases: split(&CASES),
        inputs: fslregister::inputs,
        mask: fslregister::mask,
    }
}

const CASES: [&str; 11] = [
    "",
    "--help",
    "-version",
    "--s x-help",
    "--zz",
    "--s",
    "--s a --o",
    "--1 --2 --sym --save-vol",
    "--s zz",
    // (no FSLDIR)
    "--s a",
    "--s a --1 --sym --o out.dat",
];
