# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer.lta_convert``. Its answers against FreeSurfer's:
``docs/validation/freesurfer-lta-convert.md``."""

from __future__ import annotations

from pathlib import Path

import numpy as np
import pytest

import larmorx as lx

#: the clean rooms, whatever replicas this machine has installed
pytestmark = pytest.mark.usefixtures("no_replica")

TURN = np.array(
    [[0.98, 0.17, -0.1, 4.5], [-0.18, 0.97, 0.12, -7.25], [0.11, -0.1, 0.99, 12], [0, 0, 0, 1]]
)
SRC = (
    np.zeros((8, 9, 10), np.uint8),
    np.array([[-1.0, 0, 0, 4], [0, 1.5, 0, -5], [0, 0, 2, 6], [0, 0, 0, 1]]),
)
TRG = (
    np.zeros((12, 10, 9), np.uint8),
    np.array([[-1.0, 0, 0, 6], [0, 0, 1, -5], [0, -1, 0, 5], [0, 0, 0, 1]]),
)


@pytest.mark.parametrize("kind", ["lta", "fsl", "register.dat", "niftyreg", "itk", "vox", "mni"])
def test_there_and_back(tmp_path: Path, kind: str) -> None:
    out = lx.freesurfer.lta_convert(TURN, {kind: tmp_path / "t"}, src=SRC, trg=TRG)
    np.testing.assert_allclose(out.matrix, TURN, atol=1e-6)
    assert out.outputs == {kind: tmp_path / "t"}
    back = lx.freesurfer.lta_convert(tmp_path / "t", kind=kind, src=SRC, trg=TRG)
    np.testing.assert_allclose(back.matrix, TURN, atol=2e-5)


def test_conventions(tmp_path: Path) -> None:
    files = {k: tmp_path / k for k in ("itk", "vox", "niftyreg")}
    lx.freesurfer.lta_convert(TURN, files, src=SRC, trg=TRG)
    # from the target to the source; ITK's in LPS
    back = np.linalg.inv(TURN)
    lines = files["itk"].read_text().splitlines()
    numbers = np.array([float(v) for v in lines[3].split()[1:]])
    flip = np.diag([-1.0, -1, 1])
    np.testing.assert_allclose(numbers[:9].reshape(3, 3), flip @ back[:3, :3] @ flip, atol=1e-6)
    np.testing.assert_allclose(numbers[9:], flip @ back[:3, 3], atol=1e-5)
    np.testing.assert_allclose(np.loadtxt(files["niftyreg"]), back, atol=1e-5)
    voxels = np.linalg.inv(SRC[1]) @ back @ SRC[1]
    np.testing.assert_allclose(np.loadtxt(files["vox"]), voxels, atol=1e-5)


def test_options(tmp_path: Path) -> None:
    out = lx.freesurfer.lta_convert(
        "identity",
        {"lta": tmp_path / "a.lta"},
        src=SRC,
        trg=TRG,
        src_grid="conformed",
        subject="bert",
    )
    np.testing.assert_array_equal(out.matrix, np.eye(4))
    text = (tmp_path / "a.lta").read_text()
    assert "volume = 256 256 256" in text and text.endswith("subject bert\nfscale 0.100000\n")
    there = lx.freesurfer.lta_convert(TURN, src=SRC, trg=TRG, invert=True)
    np.testing.assert_allclose(there.matrix, np.linalg.inv(TURN), atol=1e-5)
    lx.freesurfer.lta_convert(
        TURN, {"lta": tmp_path / "v.lta"}, src=SRC, trg=TRG, lta_type="vox2vox"
    )
    assert (tmp_path / "v.lta").read_text().startswith("type      = 0 ")


def test_errors(tmp_path: Path) -> None:
    singular = np.ones((4, 4))
    singular[3] = (0, 0, 0, 1)
    with (
        pytest.warns(lx.UpstreamDefectWarning, match="FS-1164"),
        pytest.raises(RuntimeError, match="the matrix cannot be inverted"),
    ):
        lx.freesurfer.lta_convert(singular, src=SRC, trg=TRG, invert=True)
    with pytest.raises(RuntimeError, match="cannot read"):
        lx.freesurfer.lta_convert(tmp_path / "none.lta")
    with pytest.raises(ValueError, match="format is one of"):
        lx.freesurfer.lta_convert("identity", {"xyz": "a"})
    with pytest.raises(lx.ReplicaNotFoundError, match="larmorx-freesurfer"):
        lx.freesurfer.lta_convert("identity", implementation="replica")
