# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer.mri_em_register`` and its command line on a small synthetic atlas (12³ nodes, 24³
prior points) and head (48³ voxels of 1 mm), whose place in the atlas is known. Its transforms
against FreeSurfer's: ``validation/investigations/freesurfer-cleanroom-emreg/``."""

from __future__ import annotations

import os
import struct
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx
from larmorx import _core

#: the clean rooms, whatever replicas this machine has installed
pytestmark = pytest.mark.usefixtures("no_replica")

#: The conformed axes (left, inferior, anterior), 1 mm, the grid's centre at (0.5, -0.25, 0).
AFFINE = np.array([[-1.0, 0, 0, 24.5], [0, 0, 1, -24.25], [0, -1, 0, 24], [0, 0, 0, 1]])
#: The structures' means in the atlas.
MEANS = {0: 6, 2: 107, 41: 106, 3: 64, 42: 65, 4: 24, 24: 38}
#: How far the head's voxels are from the atlas's.
MOVED = np.array([3.0, -2.0, 1.0])


def structure(p: np.ndarray) -> np.ndarray:
    """The label at points (voxels of the atlas, the last axis x, y, z)."""
    q = (p - 24.0) / np.array([20.0, 17.0, 18.5])
    r = np.sqrt((q**2).sum(-1))
    left = q[..., 0] > 0
    out = np.where(r < 1, 24, 0)
    out = np.where(r < 0.86, np.where(left, 3, 42), out)
    out = np.where(r < 0.62, np.where(left, 2, 41), out)
    v = (((p - np.array([24.0, 21, 26])) / np.array([7.0, 4, 8])) ** 2).sum(-1)
    return np.where(v < 1, 4, out)


@pytest.fixture(scope="module")
def atlas(tmp_path_factory: pytest.TempPathFactory) -> Path:
    out = struct.pack(">3f8i", 5, 2, 4, 24, 24, 24, 12, 12, 12, 1, 1)
    node = struct.pack(">2i", len(MEANS), 60)
    for label, mean in MEANS.items():
        node += struct.pack(">i2f", label, mean, 40)
    out += node * 12**3
    points = np.stack(np.meshgrid(*[np.arange(24) * 2.0] * 3, indexing="ij"), axis=-1)
    for label in structure(points).ravel():
        out += struct.pack(">2iif", 1, 20, label, 1.0)
    out += struct.pack(">5i", 0xAB2C, 2, 1, 0, 3)
    out += struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    path = tmp_path_factory.mktemp("atlas ~ folder") / "small.gca"
    path.write_bytes(out + struct.pack(">3i3f", 48, 48, 48, 1, 1, 1))
    return path


@pytest.fixture(scope="module")
def head() -> np.ndarray:
    points = np.stack(np.meshgrid(*[np.arange(48.0)] * 3, indexing="ij"), axis=-1)
    label = structure(points + MOVED)
    x, y, z = np.indices(label.shape)
    v = np.zeros(label.shape)
    for k, mean in MEANS.items():
        v[label == k] = mean
    v += (x * 7 + y * 3 + z * 5) % 7 - 3
    bright = np.isin(label, (2, 41)) & ((x * 5 + y * 11 + z * 3) % 13 == 0)
    v[bright] += 20 + (x * 3 + y * 7 + z * 13)[bright] % 100
    return np.where(label == 0, (x + y + z) % 3, np.clip(v, 0, 255)).astype(np.uint8)


#: A small search, seconds even in a slow build.
SMALL = dict(angle_steps=3, scale_steps=3, spacing=4)


def test_a_head_is_placed(head: np.ndarray, atlas: Path, tmp_path: Path) -> None:
    before = sorted(os.listdir())
    r = lx.freesurfer.mri_em_register((head, AFFINE), atlas, **SMALL)
    assert sorted(os.listdir()) == before  # nothing written
    assert (r.matrix.shape, r.matrix.dtype) == ((4, 4), np.float32)
    middle = np.array([22.0, 25.0, 23.0, 1.0])
    assert np.abs((r.matrix @ middle)[:3] - middle[:3] - MOVED).max() < 2.0
    assert r.samples > 100
    assert -4 < r.log_probability < -1
    assert 0.9 < r.intensity_scale < 1.1
    assert r.files == {}
    assert r.implementation.kind == "clean-room"
    assert "registration took" in r.log
    # written, the folder made; the same numbers at any thread count
    out = tmp_path / "transforms" / "talairach.lta"
    for n in (0, 3):
        w = lx.freesurfer.mri_em_register((head, AFFINE), atlas, out, n_threads=n, **SMALL)
        assert np.array_equal(w.matrix, r.matrix)
    assert w.files == {"transform": str(out), "log": str(out.parent / "talairach.log")}
    assert sorted(os.listdir(out.parent)) == ["talairach.log", "talairach.lta"]
    assert "LINEAR_VOX_TO_VOX" in out.read_text()


def test_the_command_line_is_the_function(head: np.ndarray, atlas: Path, tmp_path: Path) -> None:
    from larmorx.freesurfer._run import volume

    mask = np.where(head > 10, 80, 0).astype(np.uint8)
    r = lx.freesurfer.mri_em_register(
        (head.astype(np.float32), AFFINE),
        atlas,
        mask=(mask, AFFINE),
        unknown_spacing=3,
        angle_steps=2,
        scale_steps=2,
        rigid=True,
        intensity_scale=1.05,
        tolerance=0.01,
        use_variance=False,
    )
    assert r.intensity_scale == 1.05
    (tmp_path / "m").mkdir()
    names = (
        volume((head.astype(np.float32), AFFINE), str(tmp_path)),
        volume((mask, AFFINE), str(tmp_path / "m")),
    )
    argv = [
        "-uns",
        "3",
        "-steps",
        "2",
        "-nscales",
        "2",
        "-rigid",
        "-iscale",
        "1.05",
        "-tol",
        "0.01",
        "-novar",
    ]
    argv += ["-mask", names[1], names[0], str(atlas), str(tmp_path / "c.lta")]
    line = ["larmorx", "--n-threads", "2", "freesurfer", "mri_em_register", *argv]
    here = os.getcwd()
    os.chdir(tmp_path)
    try:
        code, out, _ = _core.cli_main(line, [], None)
    finally:
        os.chdir(here)
    assert code == 0 and "final transform:" in out
    rows = (tmp_path / "c.lta").read_text().split("1 4 4\n")[1].split("\n")[:4]
    assert np.array_equal(np.array([s.split() for s in rows], np.float32), r.matrix)
    assert (tmp_path / "c.log").is_file()


def test_a_start_and_no_search(head: np.ndarray, atlas: Path, tmp_path: Path) -> None:
    first = lx.freesurfer.mri_em_register((head, AFFINE), atlas, tmp_path / "a.lta", **SMALL)
    r = lx.freesurfer.mri_em_register((head, AFFINE), atlas, transform=tmp_path / "a.lta", scales=0)
    assert np.isnan(r.log_probability) and r.samples == 0
    assert np.abs(r.matrix - first.matrix).max() < 0.5


def test_the_other_options(head: np.ndarray, atlas: Path, tmp_path: Path) -> None:
    f = lx.freesurfer.mri_em_register
    image = (head, AFFINE)
    r = f(image, atlas, tmp_path / "a.lta", criterion="robust", ventricle_spacing=3,
          options=("-norm", "norm.mgz", "-write_mean", tmp_path / "mean.mgz"), **SMALL)  # fmt: skip
    assert sorted(os.listdir(tmp_path)) == ["a.log", "a.lta", "mean.mgz", "norm.mgz"]
    plain = f(image, atlas, **SMALL)
    assert not np.array_equal(r.matrix, plain.matrix)
    # one contrast of two, for an atlas of one
    with pytest.raises(RuntimeError, match="input"):
        f([image, image], atlas, **SMALL)
    with pytest.raises(ValueError, match="at least one image"):
        f([], atlas)
    with pytest.raises(ValueError, match="criterion"):
        f(image, atlas, criterion="best")


def test_what_is_refused(head: np.ndarray, atlas: Path, tmp_path: Path) -> None:
    f = lx.freesurfer.mri_em_register
    image = (head, AFFINE)
    with pytest.raises(lx.ReplicaNotFoundError, match="larmorx-freesurfer"):
        f(image, atlas, implementation="replica")
    for wrong in (
        {"n_threads": -1},
        {"angle_steps": 0},
        {"scales": -1},
        {"output": "x.xfm"},
        {"implementation": "best"},
        {"upstream_defects": "maybe"},
    ):
        with pytest.raises(ValueError):
            f(image, atlas, **wrong)
    with pytest.raises(FileNotFoundError, match=r"absent\.gca"):
        f(image, tmp_path / "absent.gca")
    with pytest.raises(FileNotFoundError, match=r"absent\.mgz"):
        f(tmp_path / "absent.mgz", atlas)
    with pytest.raises(FileNotFoundError, match=r"absent\.lta"):
        f(image, atlas, transform=tmp_path / "absent.lta")
    broken = tmp_path / "broken.gca"
    broken.write_bytes(b"not an atlas")
    with pytest.raises(RuntimeError, match="could not open GCA"):
        f(image, broken)
