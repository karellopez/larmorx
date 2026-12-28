# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer.mri_ca_register`` and its command line on a small synthetic atlas (4³ nodes, 8³
prior points) and head (16³ voxels of 1 mm). How close its morphs are to FreeSurfer's:
``docs/validation/freesurfer-mri-ca-register-clean-room.md``."""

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
AFFINE = np.array([[-1.0, 0, 0, 8.5], [0, 0, 1, -8.25], [0, -1, 0, 8], [0, 0, 0, 1]])


@pytest.fixture(scope="module")
def atlas(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """A ``.gca`` file (version 5; 4³ nodes, 8³ prior points, which the morph's grid follows): grey matter over white matter over cortex in a cube, background
    around it."""
    out = struct.pack(">3f8i", 5, 2, 4, 8, 8, 8, 4, 4, 4, 1, 1)
    for node in np.ndindex(4, 4, 4):
        out += struct.pack(">2i", 4, 40)
        for label, mean in ((0, 2), (2, 105), (3, 62), (17, 76)):
            out += struct.pack(">i2f", label, mean, 20 + sum(node))
    for x, y, z in np.ndindex(8, 8, 8):
        inside = all(1 <= v < 7 for v in (x, y, z))
        label = (17 if y == 2 else 2 if y in (3, 4) else 3) if inside else 0
        out += struct.pack(">2i", 2, 30)
        out += struct.pack(">if", label, 0.9) + struct.pack(">if", 0 if label else 3, 0.1)
    out += struct.pack(">5i", 0xAB2C, 2, 1, 0, 3)
    out += struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    path = tmp_path_factory.mktemp("atlas ~ folder") / "small.gca"
    path.write_bytes(out + struct.pack(">3i3f", 16, 16, 16, 1, 1, 1))
    return path


@pytest.fixture(scope="module")
def head() -> np.ndarray:
    x, y, z = np.indices((16, 16, 16))
    v = np.where(y < 7, 76, np.where(y < 10, 105, 62)) + (x * 7 + y * 3 + z * 5) % 5
    edge = np.minimum.reduce([x, y, z, 15 - x, 15 - y, 15 - z]) < 2
    return np.where(edge, 0, v).astype(np.uint8)


def _same(a: lx.freesurfer.CaRegisterResult, b: lx.freesurfer.CaRegisterResult) -> bool:
    return (
        np.array_equal(a.positions, b.positions)
        and np.array_equal(a.labels, b.labels)
        and a.label_intensities == b.label_intensities
    )


def test_recon_alls_call(head: np.ndarray, atlas: Path, tmp_path: Path) -> None:
    before = sorted(os.listdir())
    mask = (head > 0).astype(np.uint8)
    call = dict(mask=(mask, AFFINE), align_after=True, levels=2)
    r = lx.freesurfer.mri_ca_register((head, AFFINE), atlas, **call)
    assert sorted(os.listdir()) == before  # nothing written
    assert r.positions.shape == r.original.shape == (8, 8, 8, 3)
    assert r.positions.dtype == np.float32
    assert (r.labels.shape, r.spacing) == ((8, 8, 8), 2)
    assert set(np.unique(r.labels)) <= {0, 2, 3, 17}
    assert not np.array_equal(r.positions, r.original)
    assert np.abs(r.positions - r.original).max() < 8
    assert r.files == {}
    assert r.implementation.kind == "clean-room"
    assert r.label_intensities[2].name == "Left_Cerebral_White_Matter"
    assert 0.5 < r.label_intensities[2].scale < 2
    assert "mri_ca_register took" in r.log
    # written beside the morph, the folder made; the same numbers at any thread count
    out = tmp_path / "transforms" / "talairach.m3z"
    for n in (0, 3):
        w = lx.freesurfer.mri_ca_register((head, AFFINE), atlas, out, n_threads=n, **call)
        assert _same(w, r)
    assert w.files == {
        "morph": str(out),
        "label_intensities": str(out.parent / "talairach.label_intensities.txt"),
    }
    assert sorted(os.listdir(out.parent)) == ["talairach.label_intensities.txt", "talairach.m3z"]
    assert out.read_bytes()[:2] == b"\x1f\x8b"


def test_the_command_line_is_the_function(head: np.ndarray, atlas: Path, tmp_path: Path) -> None:
    nifti = tmp_path / "head.nii.gz"
    lx.save(lx.Image(head, AFFINE), nifti)
    options = dict(levels=1, iterations=3, averages=4, folds=0, blur=0.7, smoothness=1.5)
    r = lx.freesurfer.mri_ca_register(
        nifti, atlas, tmp_path / "f.m3d", hemisphere="left", **options
    )
    from larmorx.freesurfer._run import volume

    mgh = volume((head, AFFINE), str(tmp_path))
    argv = [
        "-levels",
        "1",
        "-N",
        "3",
        "-A",
        "4",
        "-NONEG",
        "0",
        "-B",
        "0.7",
        "-SMOOTH",
        "1.5",
        "-LH",
    ]
    argv += [mgh, str(atlas), str(tmp_path / "c.m3d")]
    line = ["larmorx", "--n-threads", "2", "freesurfer", "mri_ca_register", *argv]
    code, out, _ = _core.cli_main(line, [], None)
    assert code == 0 and "GCAMwrite" in out
    a, b = ((tmp_path / n).read_bytes() for n in ("f.m3d", "c.m3d"))
    n = 24 + 36 * 512  # (the names of the head's file differ after the nodes)
    assert a[:n] == b[:n] and len(a) == len(b)
    nodes = np.frombuffer(a, ">f4", 512 * 9, 24).reshape(8, 8, 8, 9)
    assert np.array_equal(nodes[..., 3:6], r.positions)
    assert r.label_intensities == {}
    assert not set(np.unique(r.labels)) & {41, 42, 53}


def test_other_files(head: np.ndarray, atlas: Path, tmp_path: Path) -> None:
    scales = tmp_path / "scales.txt"
    scales.write_text("2 WM 1.10 2.0 110\n", encoding="utf-8")
    r = lx.freesurfer.mri_ca_register(
        (head.astype(np.float64), AFFINE),
        atlas,
        align_after=True,
        levels=1,
        iterations=1,
        intensity_scales=[scales],
        atlas_output=tmp_path / "matched.gca",
        vector_field=tmp_path / "field.txt",
    )
    assert sorted(r.files) == ["atlas", "vector_field"]
    field = np.loadtxt(r.files["vector_field"]).reshape(8, 8, 8, 4)
    assert np.allclose(field[..., :3], r.positions - r.original, atol=1e-5)
    assert (tmp_path / "matched.gca").stat().st_size > 1000


def test_the_options_recon_all_leaves_out(head: np.ndarray, atlas: Path, tmp_path: Path) -> None:
    f, image = lx.freesurfer.mri_ca_register, (head, AFFINE)
    first = f(image, atlas, tmp_path / "first.m3z", levels=1, iterations=2)
    assert sorted(first.files) == ["morph"]
    # an earlier morph to start from, with the terms recon-all does not weigh
    again = f(
        image,
        atlas,
        tmp_path / "again.m3z",
        previous=tmp_path / "first.m3z",
        levels=1,
        iterations=2,
        distance=1,
        area=0.5,
        prior_likelihood=0.2,
        likelihood=0.1,
        relabel=True,
        uncompress=True,
    )
    assert sorted(again.files) == ["invalid", "morph", "status"]
    assert not np.array_equal(again.positions, first.positions)
    # the atlas's brightness matched before the registration, each structure moved by its own transform
    before = f(
        image,
        atlas,
        tmp_path / "before.m3z",
        align_before=True,
        same_start=True,
        second_pass=True,
        atlas_smoothing=2,
        levels=1,
        iterations=1,
    )
    assert "2nd pass renormalization" in before.log
    assert "label_intensities" in before.files and before.label_intensities[2].scale > 0
    # ... and the nodes drawn to where the structures were found
    drawn = f(image, atlas, align_before=True, levels=1, iterations=1)
    assert "det of total affine transform updated to be" in drawn.log
    tissues = f(
        image, atlas, renormalize="tissues", white_matter_first=True, levels=1, iterations=1
    )
    assert "peak at" in tissues.log and tissues.files == {}
    # a mask by a T2 image, a structure put into the atlas
    t2 = np.where(head > 0, 80, 0).astype(np.uint8)
    masked = f(
        image,
        atlas,
        t2_mask=((t2, AFFINE), 200),
        insertions=[(17, 80, 8, 8, 8, 1)],
        levels=1,
        iterations=1,
    )
    assert "inserting label 17" in masked.log


def test_what_is_refused(head: np.ndarray, atlas: Path, tmp_path: Path) -> None:
    f = lx.freesurfer.mri_ca_register
    image = (head, AFFINE)
    with pytest.raises(lx.ReplicaNotFoundError, match="larmorx-freesurfer"):
        f(image, atlas, implementation="replica")
    for wrong in (
        {"n_threads": -1},
        {"integration": "none"},
        {"hemisphere": "top"},
        {"atlas_output": "x.gca"},
        {"align_after": True, "align_before": True},
        {"previous_transform": "x.lta"},
        {"renormalize": "all"},
        {"output": "x.mgz"},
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
    with pytest.raises(FileNotFoundError, match=r"absent\.m3z"):
        f(image, atlas, previous=tmp_path / "absent.m3z")
    broken = tmp_path / "broken.gca"
    broken.write_bytes(b"not an atlas")
    with pytest.raises(RuntimeError, match="could not open GCA"):
        f(image, broken)
