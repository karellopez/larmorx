# SPDX-License-Identifier: Apache-2.0
"""No tool of the clean rooms' atlas programs gives an official FreeSurfer program an option of debugging."""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

import pytest
from larmorx_validation.oracle_cache import core
from larmorx_validation.parity import freesurfer_words as words

INVESTIGATIONS = Path(__file__).resolve().parents[1] / "investigations"


@pytest.mark.parametrize("word", ["-debug_voxel", "-DEBUG_VOXEL", "--debug", "--debug-vertex", "-debug_node", "-debug_label",
                                  "-diag", "--diag-show", "--gdiagno", "-v", "-V", "--watch-voxel"])  # fmt: skip
def test_refused(word):
    with pytest.raises(ValueError, match="licence"):
        words.refuse(["-n", "1", word, "3"])


@pytest.mark.parametrize("name", ["DIAG", "DIAG_VERBOSE", "diag"])
def test_refused_variables(name):
    with pytest.raises(ValueError, match="licence"):
        words.refuse(["in.mgz"], {"PATH": "/usr/bin", name: "1"})


@pytest.mark.parametrize(
    "call", ["bin/mri_info --debug x.mgz", "bin/recon-all -s x -debug", "bin/mri_x x.mgz"]
)
def test_the_oracle_cache_starts_no_such_call(call, tmp_path):
    """The one place every original program is started from: refused before it starts, also through a link."""
    home = (
        tmp_path
        / "oracles"
        / "freesurfer-8.2.0"
        / "root"
        / "usr"
        / "local"
        / "freesurfer"
        / "8.2.0"
    )
    (home / "bin").mkdir(parents=True)
    program, *rest = call.split()
    started = home / program
    started.write_text("#!/bin/sh\necho started\n")
    started.chmod(0o755)
    link = tmp_path / "link"
    link.symlink_to(started)
    env = {
        "PATH": "/usr/bin:/bin",
        **({"DIAG_NO": "2"} if not rest[1:] and "--debug" not in rest else {}),
    }
    for path in (started, link):
        with pytest.raises(ValueError, match="licence"):
            core._execute([str(path), *rest], env, tmp_path, 10)
        assert (
            "started"
            in core._execute([str(path), "x.mgz"], {"PATH": "/usr/bin:/bin"}, tmp_path, 10).stdout
        )
    # another package's program keeps its own words
    other = tmp_path / "bet"
    other.write_text("#!/bin/sh\necho started\n")
    other.chmod(0o755)
    assert "started" in core._execute([str(other), "in", "-v"], env, tmp_path, 10).stdout


def test_let_through():
    words.refuse(["-novar", "-vent-fix", "-dilate", "2", "-1", "in.mgz", Path("v.gca")], {"SUBJECTS_DIR": "x"})  # fmt: skip


@pytest.mark.parametrize("tool, file", [("emreg", "small.py"), ("calabel", "small.py"), ("calabel", "heads.py"),
                                        ("canorm", "small.py"), ("canorm", "heads.py")])  # fmt: skip
def test_the_cases(tool, file, monkeypatch):
    path = INVESTIGATIONS / f"freesurfer-cleanroom-{tool}" / file
    monkeypatch.syspath_prepend(str(path.parent))
    for other in ("small", "heads", "probe"):  # (every folder has files of these names)
        monkeypatch.delitem(sys.modules, other, raising=False)
    spec = importlib.util.spec_from_file_location(f"words_{tool}_{path.stem}", path)
    module = importlib.util.module_from_spec(spec)
    monkeypatch.setitem(sys.modules, spec.name, module)
    spec.loader.exec_module(module)
    calls = {k: v if isinstance(v, str) else " ".join(map(str, v)) for k, v in module.CASES.items()}
    assert calls and not {k for k, v in calls.items() if words.watching(v.split())}
    for other in ("small", "heads", "probe"):
        sys.modules.pop(other, None)


def test_the_lines_of_mri_nu_correct():
    from larmorx_validation.parity import freesurfer_nu_correct as suite

    lines = [line for _, group in suite.LINES.values() for line in group]
    assert lines and [suite.allowed(line) for line in lines] == lines
    with pytest.raises(ValueError, match="licence"):
        suite.allowed("--i in.mgz --o out.mgz --ants-n4 --debug")
