# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer``'s small programs of volumes and transforms: a status that is an answer, an output that a run may not have, errors
that stay errors. (Their numbers: the golden cases and the parity suites.)"""

from __future__ import annotations

from pathlib import Path

import numpy as np
import pytest

import larmorx as lx

fs = lx.freesurfer
ROOM = {"implementation": "clean-room", "n_threads": 1}
AFFINE = np.array([[-1.0, 0, 0, 3], [0, 0, 1, -4], [0, -1, 0, 5], [0, 0, 0, 1]])


def volume(add: int = 0) -> tuple[np.ndarray, np.ndarray]:
    v = np.arange(6 * 7 * 5, dtype=np.uint8).reshape(6, 7, 5) % 90 + 2
    v[2, 3, 1] += add
    return v.astype(np.uint8), AFFINE


def test_that_two_volumes_differ_is_an_answer() -> None:
    same = fs.mri_diff(volume(), volume(), **ROOM)
    assert same.status == 0
    assert same.diff is None
    r = fs.mri_diff(volume(), volume(9), diff=True, ssd=True, **ROOM)
    assert r.status == 106
    assert "81.000000 sum of squared differences" in r.log
    assert np.argwhere(np.asarray(r.diff.data)).tolist() == [[2, 3, 1]]
    v, affine = volume()
    assert fs.mri_diff((v[:5], affine), volume(), **ROOM).status == 101


def test_what_cannot_be_read_is_an_error(tmp_path: Path) -> None:
    (tmp_path / "x.mgz").write_text("no volume\n")
    with pytest.raises(RuntimeError, match="exit code 1"):
        fs.mri_diff(tmp_path / "x.mgz", volume(), **ROOM)


def test_a_subject_without_edits_has_no_volume_of_them(tmp_path: Path) -> None:
    mri = tmp_path / "sub-01/mri"
    mri.mkdir(parents=True)
    lx.save(lx.Image(*volume()), mri / "brain.mgz")
    r = fs.mri_compile_edits("sub-01", subjects_dir=tmp_path, **ROOM)
    assert r.output is None
    assert r.log.endswith("0 mri_compile_edits_found\n")
    v, affine = volume()
    v[1, 2, 3] = 255
    lx.save(lx.Image(v, affine), mri / "brain.mgz")
    with pytest.warns(lx.UpstreamDefectWarning, match="FS-04"):
        r = fs.mri_compile_edits("sub-01", subjects_dir=tmp_path, **ROOM)
    assert np.argwhere(np.asarray(r.output.data) == 4).tolist() == [[1, 2, 3]]
    assert "brain-ON" in r.table.read_text()


def test_transforms_in_memory(tmp_path: Path) -> None:
    turn = np.array([[0.0, -1, 0, 5], [1, 0, 0, 0], [0, 0, 1, -2], [0, 0, 0, 1]])
    r = fs.mri_concatenate_lta(turn, turn, out_type=1, **ROOM)
    np.testing.assert_allclose(r.output.matrix, turn @ turn, atol=1e-6)


def test_a_run_knows_where_temporary_files_go(monkeypatch: pytest.MonkeyPatch) -> None:
    """The variables that FreeSurfer's programs look at for a temporary folder reach a clean room started from Python: its
    last choice is ``/tmp``, which a Windows drive need not have."""
    from larmorx.freesurfer import _run

    names = ("FS_TMPDIR", "TMPDIR", "TMP", "TEMP", "TEMPDIR")
    for name in names:
        monkeypatch.setenv(name, f"folder of {name}")
    given = dict(_run.environment("fix"))
    assert [given.get(name) for name in names] == [f"folder of {name}" for name in names]
