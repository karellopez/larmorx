# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer.getfullpath`` and ``lx.freesurfer.fs_temp_file``. Their answers against
FreeSurfer's: ``docs/validation/freesurfer-file-names.md``."""

from __future__ import annotations

import os
import re
import stat
import warnings
from pathlib import Path

import pytest

import larmorx as lx

#: the clean rooms, whatever replicas this machine has installed
pytestmark = pytest.mark.usefixtures("no_replica")

VARIABLES = ("FS_TMPDIR", "TMPDIR", "TMP", "TEMP", "TEMPDIR")


@pytest.fixture
def folder(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    for name in VARIABLES:
        monkeypatch.delenv(name, raising=False)
    monkeypatch.chdir(tmp_path)
    return tmp_path.resolve()


def test_getfullpath_is_the_physical_folder_and_the_last_component(folder: Path) -> None:
    (folder / "sub").mkdir()
    for name in ("sub/new file.mgz", Path("sub") / "new file.mgz", folder / "sub" / "new file.mgz"):
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            got = lx.freesurfer.getfullpath(name)
        assert [w.message.entry for w in caught] == ([] if os.name == "nt" else ["FS-1173"])
        assert got == f"{(folder / 'sub').as_posix()}/new file.mgz"
    assert lx.freesurfer.getfullpath("x.mgz") == f"{folder.as_posix()}/x.mgz"


@pytest.mark.skipif(os.name == "nt", reason="the script's reading is a Unix shell's")
def test_getfullpath_reproduces_the_script(folder: Path) -> None:
    (folder / "x.mgz").touch()
    with pytest.warns(lx.UpstreamDefectWarning, match="FS-1173"):
        got = lx.freesurfer.getfullpath("x*", upstream_defects="reproduce")
    assert got == f"{folder}/x.mgz"
    (folder / "link").symlink_to("x.mgz")
    assert lx.freesurfer.getfullpath("link") == f"{folder}/link"


def test_getfullpath_of_a_folder_that_does_not_exist(folder: Path) -> None:
    with pytest.raises(RuntimeError, match="ERROR: cannot find nosuch"):
        lx.freesurfer.getfullpath("nosuch/x.mgz")


def test_fs_temp_file_makes_a_file(folder: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    (folder / "a").mkdir()
    (folder / "b").mkdir()
    monkeypatch.setenv("TMPDIR", str(folder / "b"))
    monkeypatch.setenv("FS_TMPDIR", str(folder / "a"))
    first = lx.freesurfer.fs_temp_file()
    second = lx.freesurfer.fs_temp_file(".mgz", base=folder / "b")
    assert re.fullmatch(r"tmp\.[A-Za-z0-9]{6}", os.path.basename(first))
    assert re.fullmatch(r"tmp\.[A-Za-z0-9]{6}\.mgz", os.path.basename(second))
    assert Path(first).parent == folder / "a" and Path(second).parent == folder / "b"
    assert os.path.getsize(first) == os.path.getsize(second) == 0
    if os.name != "nt":
        assert stat.S_IMODE(os.stat(first).st_mode) == 0o600


def test_fs_temp_file_with_a_base_that_cannot_be_used(
    folder: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (folder / "there").mkdir()
    monkeypatch.setenv("TMPDIR", str(folder / "there"))
    with pytest.warns(lx.UpstreamDefectWarning, match="FS-1171"), pytest.raises(RuntimeError, match="nosuch"):  # fmt: skip
        lx.freesurfer.fs_temp_file(base=folder / "nosuch")
    with pytest.warns(lx.UpstreamDefectWarning, match="FS-1171"):
        made = lx.freesurfer.fs_temp_file(base=folder / "nosuch", upstream_defects="reproduce")
    assert Path(made).parent == folder / "there"


def test_without_the_replica_s_package() -> None:
    with pytest.raises(lx.ReplicaNotFoundError, match="larmorx-freesurfer"):
        lx.freesurfer.getfullpath("x", implementation="replica")
    with pytest.raises(lx.ReplicaNotFoundError, match="larmorx-freesurfer"):
        lx.freesurfer.fs_temp_file(implementation="replica")
