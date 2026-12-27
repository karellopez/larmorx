# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's programs are never started with an option or a variable that shows their work: they may print the
licence file then."""

from collections import Counter
from pathlib import Path

import pytest
from larmorx_validation.parity import freesurfer_file_names as names
from larmorx_validation.parity import freesurfer_lines as lines

WORDS = ["-debug", "--debug", "--DEBUG", "-DEBUG_VOXEL", "--debug-vertex", "--debug-voxel", "--diag", "-Diag_no", "--diag-show", "--diag-verbose", "--gdiagno", "--GDIAGNO", "-v", "--v"]  # fmt: skip


def started(*_args, **_more):
    pytest.fail("FreeSurfer's program was started")


@pytest.mark.parametrize("word", WORDS)
def test_a_watching_word_is_refused_before_the_program_starts(monkeypatch, tmp_path, word):
    monkeypatch.setattr(names.oracle_cache, "run", started)
    monkeypatch.setattr(names, "freesurfer_env", dict)
    with pytest.raises(names.NeverAskedError):
        names.official("mri_info", ["a.mgz", word, "3"], tmp_path, {})


@pytest.mark.parametrize("name", ["DIAG", "DIAG_VERBOSE", "DIAG_NO"])
def test_a_watching_variable_is_refused(monkeypatch, tmp_path, name):
    monkeypatch.setattr(names.oracle_cache, "run", started)
    with pytest.raises(names.NeverAskedError):
        names.official("mri_info", ["a.mgz"], tmp_path, {name: "1"})


def test_other_words_are_not_watching():
    words = ["--vox", "-vol", "--version", "a.mgz", "3", "--dof", "--d", "-vg-thresh", "", "-"]
    assert names.watching("mri_vol2vol", words, {"OMP_NUM_THREADS": "1"}) == ""


def test_v_where_it_is_another_option():
    assert names.watching("mri_make_uchar", ["-v", "ball.mgz", "-V"], {}) == ""
    assert names.watching("mris_calc", ["-v"], {}) == ""
    assert names.watching("mri_make_uchar", ["-debug"], {}) == "-debug"
    assert names.watching("mris_calc", ["--v"], {}) == "--v"
    assert names.watching("mris_fix_topology", ["-verbose_low", "-verbose"], {}) == ""
    assert names.watching("mris_fix_topology", ["-v", "3"], {}) == "-v"
    assert names.watching("mris_fix_topology", ["-verbose_low", "-diagonly"], {}) == "-diagonly"
    assert names.watching("mri_normalize", ["-v", "3", "3", "3"], {}) == "-v"
    # (its words are names of files)
    assert names.watching("getfullpath", ["--v", "-debug"], {}) == ""
    assert names.watching("getfullpath", ["a"], {"DIAG": "1"}) == "DIAG"


def test_such_a_line_is_compared_with_nothing(monkeypatch, tmp_path):
    asked = []
    monkeypatch.setattr(lines, "official", started)
    monkeypatch.setattr(lines, "larmorx", lambda *a: asked.append(a[4]) or ((0, "", ""), []))
    how: Counter[str] = Counter()
    at = lines.Folder(Path(tmp_path))
    assert lines.compare_lines("mri_coreg", ["--debug --mov a.mgz"], at, how) == []
    assert asked == ["reproduce", "fix"]
    assert how == {"not asked of FreeSurfer (--debug)": 1}
