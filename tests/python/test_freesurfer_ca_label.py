# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer.mri_ca_label`` and its command line on a small synthetic atlas (8³ nodes, 16³ prior
points, the labels beside each class) and head (32³ voxels of 1 mm) whose structures are known. Its
labels against FreeSurfer's: ``validation/investigations/freesurfer-cleanroom-calabel/``."""

from __future__ import annotations

import gzip
import os
import struct
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx
from larmorx import _core
from larmorx.freesurfer._run import read_volume, volume

#: the clean rooms, whatever replicas this machine has installed
pytestmark = pytest.mark.usefixtures("no_replica")

#: The conformed axes (left, inferior, anterior), 1 mm, the grid's centre at (0.5, -0.25, 0).
AFFINE = np.array([[-1.0, 0, 0, 16.5], [0, 0, 1, -16.25], [0, -1, 0, 16], [0, 0, 0, 1]])
#: The structures' means in the atlas.
MEANS = {0: 6, 2: 107, 41: 106, 3: 64, 42: 65, 4: 24, 43: 25}
#: How far the head's voxels are from the atlas's.
MOVED = np.array([1.0, -1.0, 2.0])
RECON_ALL = {"align": True, "prior": 0.5, "relabel_unlikely": (9, 0.3)}


def structure(p: np.ndarray) -> np.ndarray:
    """The label at points (voxels of the atlas, the last axis x, y, z)."""
    q = p - 16.0
    r = (q**2).sum(-1)
    left = q[..., 0] > 0
    out = np.where(r < 190, np.where(left, 3, 42), 0)
    out = np.where(r < 100, np.where(left, 2, 41), out)
    inside = (np.abs(q[..., 0]) - 3) ** 2 + (q[..., 1] + 2) ** 2 + q[..., 2] ** 2 / 4 < 6
    return np.where(inside, np.where(left, 4, 43), out)


def points(n: int, step: float = 1.0) -> np.ndarray:
    return np.stack(np.meshgrid(*[np.arange(n) * step] * 3, indexing="ij"), axis=-1)


@pytest.fixture(scope="module")
def atlas(tmp_path_factory: pytest.TempPathFactory) -> Path:
    heads = [structure(points(32) + np.array(by)) for by in ((0, 0, 0), (1, 0, -1), (0, -1, 1))]
    padded = [np.pad(h, 1, mode="edge") for h in heads]
    steps = [(0, 0, 0), (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]

    def shares(labels: np.ndarray, *more: int) -> bytes:
        seen, n = np.unique(labels, return_counts=True)
        rows = (struct.pack(">if", int(k), c / labels.size) for k, c in zip(seen, n, strict=True))
        return struct.pack(f">{1 + len(more)}i", len(seen), *more) + b"".join(rows)

    out = struct.pack(">3f8i", 5, 2, 4, 16, 16, 16, 8, 8, 8, 1, 0)
    for node in np.ndindex(8, 8, 8):
        own, *beside = (
            np.stack([p[tuple(slice(4 * v + 1 + d, 4 * v + 5 + d) for v, d in zip(node, s, strict=True))] for p in padded])
            for s in steps
        )  # fmt: skip
        labels = np.unique(own).tolist()
        out += struct.pack(">2i", len(labels), own.size)
        for label in labels:
            out += struct.pack(">i2f", label, MEANS[label], 40)
            out += b"".join(shares(b[own == label]) for b in beside)
    for at in np.ndindex(16, 16, 16):
        block = np.stack([h[tuple(slice(2 * v, 2 * v + 2) for v in at)] for h in heads])
        out += shares(block, block.size)
    out += struct.pack(">5i", 0xAB2C, 2, 1, 0, 3)
    out += struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    path = tmp_path_factory.mktemp("atlas ~ folder") / "small.gca"
    path.write_bytes(out + struct.pack(">3i3f", 32, 32, 32, 1, 1, 1))
    return path


@pytest.fixture(scope="module")
def head() -> tuple[np.ndarray, np.ndarray]:
    """The head and its structures."""
    label = structure(points(32) + MOVED)
    x, y, z = np.indices(label.shape)
    v = np.zeros(label.shape)
    for k, mean in MEANS.items():
        v[label == k] = mean
    v += (x * 7 + y * 3 + z * 5) % 9 - 4
    return np.where(label == 0, 0, np.clip(v, 1, 255)).astype(np.uint8), label


@pytest.fixture(scope="module")
def morph(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """The atlas's grid laid into the head, as ``mri_ca_register`` writes it (uncompressed)."""
    nodes = np.zeros((16, 16, 16), [("p", ">f4", 6), ("node", ">i4", 3)])
    nodes["p"][..., :3] = points(16, 2.0)
    nodes["p"][..., 3:] = points(16, 2.0) - MOVED
    nodes["node"] = points(16)
    grid = struct.pack(">4i15f", 1, 32, 32, 32, 1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0.5, -0.25, 0)
    tags = struct.pack(">i", 10) + 2 * (grid + b"small.gca".ljust(512, b"\0"))
    path = tmp_path_factory.mktemp("morph") / "head.m3d"
    path.write_bytes(struct.pack(">f4if", 1, 16, 16, 16, 2, 0) + nodes.tobytes() + tags)
    return path


def dice(a: np.ndarray, b: np.ndarray, label: int) -> float:
    return 2 * ((a == label) & (b == label)).sum() / ((a == label).sum() + (b == label).sum())


def test_a_head_is_labelled(head, atlas: Path, morph: Path, tmp_path: Path) -> None:
    image, truth = head
    before = sorted(os.listdir())
    r = lx.freesurfer.mri_ca_label((image, AFFINE), morph, atlas, **RECON_ALL)
    assert sorted(os.listdir()) == before  # nothing written
    labels = np.asarray(r.labels.data)
    assert labels.shape == (32, 32, 32)
    assert np.allclose(r.labels.affine, AFFINE)
    for label in (2, 41, 3, 42, 4, 43):
        assert dice(labels, truth, label) > 0.75, label
    assert r.label_intensities[2].name == "Left_Cerebral_White_Matter"
    assert 0.9 < r.label_intensities[2].scale < 1.1
    assert r.files == {}
    assert r.implementation.kind == "clean-room"
    assert "pass 1: " in r.log
    # written, the folder made; the same labels at any thread count
    out = tmp_path / "mri" / "aseg.mgz"
    for n in (0, 3):
        w = lx.freesurfer.mri_ca_label((image, AFFINE), morph, atlas, out, n_threads=n, **RECON_ALL)
        assert np.array_equal(np.asarray(w.labels.data), labels)
    text = out.parent / "aseg.label_intensities.txt"
    assert w.files == {"labels": str(out), "label_intensities": str(text)}
    assert sorted(os.listdir(out.parent)) == ["aseg.label_intensities.txt", "aseg.mgz"]
    assert np.array_equal(np.asarray(read_volume(str(out)).data), labels)
    # the label intensities given back
    again = lx.freesurfer.mri_ca_label((image, AFFINE), morph, atlas, label_intensities=[text])
    assert "reading label scales and offsets from" in again.log


def test_the_options_reach_the_program(head, atlas: Path, morph: Path) -> None:
    image, truth = head
    f = lx.freesurfer.mri_ca_label
    given = ((image.astype(np.float32), AFFINE), morph, atlas)
    left = np.asarray(f(*given, hemisphere="left").labels.data)
    assert set(np.unique(left)) == {0, 2, 3, 4}
    right = np.asarray(f(*given, hemisphere="right").labels.data)
    assert set(np.unique(right)) == {0, 41, 42, 43}
    alone = f(*given, neighbours=False, hippocampus=False, hypointensities=False, cerebellum=False)
    for text in ("gibbs priors", "auto-editting", "WMSA labels", "cerebellum from atlas"):
        assert text in alone.log, text
    assert alone.label_intensities == {}
    mask = (np.where(truth == 2, 0, 1).astype(np.uint8), AFFINE)
    one = f(*given, mask=mask, max_passes=1)
    assert "setting max iterations to 0..." in one.log  # (after the first pass)
    assert not np.asarray(one.labels.data)[truth == 2].any()
    # no transform: the head lies on the atlas's grid
    label = structure(points(32))
    there = np.where(label == 0, 0, np.vectorize(MEANS.get)(label)).astype(np.uint8)
    straight = np.asarray(f((there, AFFINE), None, atlas).labels.data)
    assert dice(straight, label, 2) > 0.75


def test_the_other_options(head, atlas: Path, morph: Path, tmp_path: Path) -> None:
    image, _ = head
    out = tmp_path / "labels" / "a.mgz"
    options = ("-write_probs", "p", "-write_likelihood", tmp_path / "l.mgz", "-expand")
    r = lx.freesurfer.mri_ca_label((image, AFFINE), morph, atlas, out, options=options)
    assert {"a.mgz", "p.mgz", "p000.mgz"} <= set(os.listdir(out.parent))
    labels = np.asarray(r.labels.data)
    data = gzip.decompress((out.parent / "p.mgz").read_bytes())
    extent = struct.unpack(">4i", data[4:20])
    assert extent == (*labels.shape, 6)
    images = np.frombuffer(data, ">f4", int(np.prod(extent)), 284).reshape(extent, order="F")
    # the likeliest label is the voxel's own nearly everywhere, and the shares add up to at most one
    known = images[..., 0] >= 0
    assert (images[..., 0] == labels)[known].mean() > 0.95
    assert images[..., 1::2].sum(-1).max() < 1.00001
    assert (tmp_path / "l.mgz").is_file()


def test_the_command_line_is_the_function(head, atlas: Path, morph: Path, tmp_path: Path) -> None:
    image, _ = head
    r = lx.freesurfer.mri_ca_label((image, AFFINE), morph, atlas, **RECON_ALL)
    argv = ["-relabel_unlikely", "9", ".3", "-prior", "0.5", "-align"]
    argv += [volume((image, AFFINE), str(tmp_path)), str(morph), str(atlas), "out.mgz"]
    here = os.getcwd()
    os.chdir(tmp_path)
    try:
        line = ["larmorx", "--n-threads", "2", "freesurfer", "mri_ca_label", *argv]
        code, out, _ = _core.cli_main(line, [], None)
    finally:
        os.chdir(here)
    assert code == 0 and "mri_ca_label done" in out
    labels = np.asarray(read_volume(str(tmp_path / "out.mgz")).data)
    assert np.array_equal(labels, np.asarray(r.labels.data))
    assert (tmp_path / "out.label_intensities.txt").is_file()


def test_what_is_refused(head, atlas: Path, morph: Path, tmp_path: Path) -> None:
    f = lx.freesurfer.mri_ca_label
    image = (head[0], AFFINE)
    with pytest.raises(lx.ReplicaNotFoundError, match="larmorx-freesurfer"):
        f(image, morph, atlas, implementation="replica")
    for wrong in (
        {"n_threads": -1},
        {"max_passes": 0},
        {"hemisphere": "both"},
        {"output": "x.nii.gz"},
        {"implementation": "best"},
        {"upstream_defects": "maybe"},
    ):
        with pytest.raises(ValueError):
            f(image, morph, atlas, **wrong)
    with pytest.raises(FileNotFoundError, match=r"absent\.gca"):
        f(image, morph, tmp_path / "absent.gca")
    with pytest.raises(FileNotFoundError, match=r"absent\.m3z"):
        f(image, tmp_path / "absent.m3z", atlas)
    with pytest.raises(FileNotFoundError, match=r"absent\.mgz"):
        f(tmp_path / "absent.mgz", morph, atlas)
    with pytest.raises(FileNotFoundError, match=r"absent\.txt"):
        f(image, morph, atlas, label_intensities=[tmp_path / "absent.txt"])
    broken = tmp_path / "broken.gca"
    broken.write_bytes(b"not an atlas")
    with pytest.raises(RuntimeError, match="could not read classifier array"):
        f(image, morph, broken)
