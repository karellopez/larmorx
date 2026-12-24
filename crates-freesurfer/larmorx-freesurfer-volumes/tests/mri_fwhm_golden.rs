// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mri_fwhm` on every platform (`mri_fwhm_golden/common.rs`): the SHA-256 of
//! every case's status, streams and files, against the value FreeSurfer 8.2.0's program gives on the
//! same inputs (`validation/probes/fs-blackbox-golden/golden.py`, Linux x64) with `reproduce`, and
//! against the port's own Linux x64 value with the default, on three threads.

#[path = "mri_fwhm_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

const OFFICIAL_SHA256: &str = "63f9a99df17e81809b470a63e2d8983ef2b025bbfdb097b5e7aa2fb8a20f7e45";
const FIX_SHA256: &str = "f387228f2ccf8887b02a1d089b35cccba178a04db9e8a411d5f677f4e6d093ce";

#[test]
fn reproduce_gives_the_official_answers() {
    assert_eq!(
        common::golden().digest(UpstreamDefects::Reproduce, 1),
        OFFICIAL_SHA256
    );
}

#[test]
fn fix_gives_the_recorded_answers_on_threads() {
    assert_eq!(common::golden().digest(UpstreamDefects::Fix, 3), FIX_SHA256);
}
