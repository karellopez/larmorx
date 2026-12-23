# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer.mri_info``. Its answers against FreeSurfer's:
``docs/validation/freesurfer-mri-info.md``."""

from __future__ import annotations

import gzip
import struct
import warnings
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx

#: the clean rooms, whatever replicas this machine has installed
pytestmark = pytest.mark.usefixtures("no_replica")

COSINES = ((0.0, 0.0, 1.0), (-1.0, 0.0, 0.0), (0.0, 1.0, 0.0))


def write(path: Path, *, kind: int = 0, size: int = 1) -> Path:
    """A volume of 3 × 4 × 5 voxels of 2, 1 and 0.5 mm, one command line in its header."""
    head = struct.pack(">7ih", 1, 3, 4, 5, 1, kind, 9, 1)
    head += struct.pack(">15f", 2, 1, 0.5, *[v for a in COSINES for v in a], 10, 20, 30)
    line = b"mri_convert a b \0"
    tags = struct.pack(">iq", 3, len(line)) + line
    after = struct.pack(">5f", 2300, 0.5, 2.5, 900, 0)
    content = head.ljust(284, b"\0") + bytes(60 * size) + after + tags
    path.write_bytes(gzip.compress(content) if path.suffix == ".mgz" else content)
    return path


def quiet(image: object) -> lx.freesurfer.MriInfo:
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", lx.UpstreamDefectWarning)
        return lx.freesurfer.mri_info(image)


def test_a_header(tmp_path: Path) -> None:
    info = quiet(write(tmp_path / "a.mgz"))
    assert info.shape == (3, 4, 5, 1) and info.voxel_size == (2, 1, 0.5)
    assert (info.data_type, info.dof, info.intent) == ("uchar", 9, "MRI")
    assert (info.tr, info.flip_angle, info.te, info.ti) == (2300, 0.5, 2.5, 900)
    assert (info.orientation, info.slice_direction, info.conformed) == ("SLA", "coronal", False)
    assert info.phase_encoding is None and info.talairach_xfm == ""
    assert info.command_lines == ("mri_convert a b ",)
    want = np.eye(4)
    want[:3, :3] = np.array(COSINES).T * (2, 1, 0.5)
    want[:3, 3] = np.array((10, 20, 30)) - want[:3, :3] @ (1.5, 2, 2.5)
    np.testing.assert_allclose(info.vox2ras, want, atol=1e-5)
    np.testing.assert_allclose(info.vox2ras_tkr[:3, 3], (3, -1.25, 2))
    assert info.report.startswith(f"Volume information for {tmp_path / 'a.mgz'}\n")
    assert "Primary Slice Direction: coronal\n" in info.report


def test_other_images(tmp_path: Path) -> None:
    affine = np.diag([-1.0, 1.0, 2.0, 1.0])
    info = quiet((np.zeros((4, 5, 6), np.int16), affine))
    assert (info.shape, info.data_type, info.orientation) == ((4, 5, 6, 1), "short", "LAS")
    np.testing.assert_allclose(info.vox2ras, affine, atol=1e-6)


@pytest.mark.parametrize("name", ["a.nii", "a.nii.gz", "a.img"])
def test_nifti_files_keep_their_header(tmp_path: Path, name: str) -> None:
    affine = np.array([[0, 0, 2.0, -5], [-1.0, 0, 0, 4], [0, 1.5, 0, 0], [0, 0, 0, 1]])
    head = bytearray(352 if name != "a.img" else 348)
    struct.pack_into("<i", head, 0, 348)
    struct.pack_into("<8h", head, 40, 4, 2, 3, 4, 2, 1, 1, 1)
    struct.pack_into("<2h", head, 70, 4, 16)
    struct.pack_into("<8f", head, 76, 1, 1, 1.5, 2, 2.5, 0, 0, 0)
    struct.pack_into("<f", head, 108, 352 if name != "a.img" else 0)
    head[123] = 2 | 8
    struct.pack_into("<2h", head, 252, 0, 1)
    struct.pack_into("<12f", head, 280, *affine[:3].ravel())
    head[344:348] = b"n+1\0" if name != "a.img" else b"ni1\0"
    voxels = np.arange(48, dtype="<i2").tobytes()
    if name == "a.img":
        (tmp_path / "a.hdr").write_bytes(head)
        head = bytearray()
    content = bytes(head) + voxels
    (tmp_path / name).write_bytes(gzip.compress(content) if name.endswith("gz") else content)
    info = quiet(tmp_path / name)
    assert (info.shape, info.data_type, info.tr) == ((2, 3, 4, 2), "short", 2500)
    np.testing.assert_allclose(info.vox2ras, affine, atol=1e-5)
    named = tmp_path / name.replace(".img", ".hdr")
    assert info.report.startswith(f"Volume information for {named}\n")


def test_failures(tmp_path: Path) -> None:
    (tmp_path / "cut.mgz").write_bytes(b"no volume")
    with (
        warnings.catch_warnings(),
        pytest.raises(RuntimeError, match=r"mri_info failed with exit code 1:\nerror: mghRead"),
    ):
        warnings.simplefilter("ignore", lx.UpstreamDefectWarning)
        lx.freesurfer.mri_info(tmp_path / "cut.mgz")
    with pytest.raises(FileNotFoundError):
        lx.freesurfer.mri_info(tmp_path / "missing.mgz")
    with pytest.raises(lx.ReplicaNotFoundError, match="larmorx-freesurfer"):
        lx.freesurfer.mri_info(tmp_path / "cut.mgz", implementation="replica")
