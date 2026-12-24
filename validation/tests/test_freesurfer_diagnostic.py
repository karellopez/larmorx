# SPDX-License-Identifier: Apache-2.0
"""No official FreeSurfer program gets a setting that makes its licence check print the licence file."""

from larmorx_validation.freesurfer.diagnostic import found, is_diagnostic


def test_every_way_of_asking_is_found():
    for program, word in (
        ("mri_segment", "-diag_no"),
        ("mri_coreg", "--diag-verbose"),
        ("mris_place_surface", "--debug-vertex"),
        ("mris_place_surface", "--tps-debug"),
        ("mri_mask", "-DEBUG_VOXEL"),
        ("bbregister", "--debug"),
        ("mri_label2label", "--Gdiag_no"),
        ("mris_inflate", "-v"),
        ("/usr/local/bin/mris_inflate", "-V"),
        ("mri_vol2surf", "--v"),
        ("mri_normalize", "-d"),
        ("recon-all", "-fix-diag-only"),
    ):
        assert is_diagnostic(program, word), (program, word)
    assert found("mri_info", ["a.mgz"], {"DIAG_NO": "1", "HOME": "/"}) == ["DIAG_NO"]


def test_other_words_pass():
    for program, word in (
        ("mri_convert", "-d"),
        ("mris_calc", "-v"),
        ("mri_info", "debug.mgz"),
        ("mri_convert", "--no-dwi"),
        ("mri_mask", "-T"),
    ):
        assert not is_diagnostic(program, word), (program, word)
