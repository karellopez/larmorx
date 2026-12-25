# SPDX-License-Identifier: Apache-2.0
"""No official FreeSurfer program gets a setting that makes its licence check print the licence file."""

import pytest
from larmorx_validation.freesurfer.diagnostic import found, is_diagnostic, no_licence, refuse
from larmorx_validation.oracle_cache import core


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


def test_an_output_with_the_licence_is_not_kept(tmp_path):
    """The second net, on a made licence: a program that prints a line of it gives nothing to anybody."""
    home = tmp_path / "oracles" / "freesurfer-8.2.0"
    (home / "bin").mkdir(parents=True)
    licence = tmp_path / "license.txt"
    licence.write_text("somebody@example.org\n12345\n *CabcDEFghi12\n FSxyzXYZ12345\n")
    program = home / "bin" / "mri_x"
    program.write_text(
        '#!/bin/sh\nif [ "$1" = tell ]; then cat "$FS_LICENSE" >&2; else echo 12345; fi\n'
    )
    program.chmod(0o755)
    env = {"PATH": "/usr/bin:/bin", "FS_LICENSE": str(licence)}
    assert core._execute([str(program), "quiet"], env, tmp_path, 10).stdout.strip() == "12345"
    with pytest.raises(RuntimeError) as told:
        core._execute([str(program), "tell"], env, tmp_path, 10)
    assert "example" not in str(told.value) and "Cabc" not in str(told.value)
    # by FREESURFER_HOME too; without a licence file there is nothing to look for
    licence.rename(home / "license.txt")
    program.write_text('#!/bin/sh\ncat "$FREESURFER_HOME/license.txt"\n')
    with pytest.raises(RuntimeError):
        core._execute([str(program)], {**env, "FREESURFER_HOME": str(home)}, tmp_path, 10)
    assert no_licence({"PATH": "/bin"}, b"anything", None) is None


def test_refuse_names_the_word():
    refuse("mri_make_uchar", ["-v", "x.mgz"])
    with pytest.raises(ValueError, match="-v"):
        refuse("mris_inflate", ["-v", "12", "a", "b"])
    with pytest.raises(ValueError, match="GDIAG_NO"):
        refuse("mri_info", ["a.mgz"], {"GDIAG_NO": "1"})
