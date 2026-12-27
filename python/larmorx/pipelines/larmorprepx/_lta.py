# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's LTA files of one transform, read and written as nitransforms does: its numbers go through a text file
between fMRIPrep's steps, so their digits are part of the result.

Ported from nitransforms 25.1.0's ``io/lta.py`` (MIT, the NiPreps developers). A *way* here is what ITK's and
nitransforms' files hold: from a point of the target (scanner coordinates) to one of the moving image.
"""

from __future__ import annotations

import gzip
import os
from pathlib import Path

import numpy as np

from larmorx.io import load_nibabel
from larmorx.io.mgh import is_mgh
from larmorx.transforms._linalg import inv, matmul

__all__ = ["read_way", "write_way"]

PathLike = str | os.PathLike[str]


def _affine(lines: list[str]) -> np.ndarray:
    """The axes of a volume from the eight lines of its geometry."""
    words = {k.strip(): v.split() for k, v in (line.split("=", 1) for line in lines)}
    volume = np.array(words["volume"], dtype=np.int32)
    size = np.array(words["voxelsize"], dtype=np.float32)
    axes = np.stack([np.array(words[k], dtype=np.float64) for k in ("xras", "yras", "zras")], axis=1)  # fmt: skip
    way = np.eye(4)
    way[:3, :3] = axes * size
    way[:3, 3] = np.array(words["cras"], dtype=np.float64) - way[:3, :3] @ volume / 2
    return way


def read_way(path: PathLike) -> np.ndarray:
    """The way an LTA file holds."""
    lines = [line.split("#")[0].strip() for line in Path(path).read_text("utf-8").splitlines()]
    lines = [line for line in lines if line]
    if not lines or not lines[0].startswith("type"):
        raise ValueError(f"{path}: not an LTA file")
    if lines[1].split("=")[1].strip() != "1":
        raise ValueError(f"{path}: more than one transform")
    kind = int(lines[0].split("=")[1])
    if kind not in (0, 1):
        raise ValueError(f"{path}: transforms of the type {kind} are not read")
    # nitransforms reads the matrix in 32 bits
    matrix = np.array([line.split() for line in lines[5:9]], dtype=np.float32).astype(np.float64)
    if kind == 0:  # from voxel to voxel
        moving, target = _affine(lines[10:18]), _affine(lines[19:27])
        matrix = matmul(matmul(target, matrix), inv(moving))
    way = np.array(inv(matrix))
    way[3] = (0, 0, 0, 1)  # (32 bits may have left 0.99999994 there)
    return way


def _grid(path: PathLike) -> tuple[tuple[int, ...], np.ndarray]:
    """The size and the axes of a volume, a NIfTI or an MGH file, as nibabel reads them."""
    if not is_mgh(path):
        image = load_nibabel(path)
        return image.shape[:3], np.asarray(image.affine, dtype=np.float64)
    with gzip.open(path) if os.fspath(path).endswith("z") else open(path, "rb") as f:
        head = f.read(90)
    shape = np.frombuffer(head, ">i4", 3, 4)
    turn = np.frombuffer(head, ">f4", 15, 30).astype(np.float32)
    axes = turn[3:12].reshape(3, 3).T * turn[:3]
    affine = np.eye(4, dtype=np.float32)
    affine[:3, :3] = axes
    affine[:3, 3] = turn[12:].astype(np.float64) - axes.astype(np.float64) @ shape / 2
    return tuple(int(n) for n in shape), affine.astype(np.float64)


def _geometry(path: PathLike) -> list[str]:
    shape, affine = _grid(path)
    size = np.sqrt((affine[:3, :3] ** 2).sum(axis=0)).astype(np.float32)
    axes = affine[:3, :3] / size
    centre = affine[:3, 3] + affine[:3, :3] @ np.array(shape, dtype=np.int32) / 2

    def row(values: np.ndarray) -> str:
        return " ".join(f"{v:.15e}" for v in values)

    return [
        "valid = 1  # volume info valid",
        "filename = ",
        "volume = {:d} {:d} {:d}".format(*shape),
        f"voxelsize = {row(size)}",
        *(f"{name}   = {row(axes[:, i])}" for i, name in enumerate(("xras", "yras", "zras"))),
        f"cras   = {row(centre)}",
    ]


def write_way(way: np.ndarray, path: PathLike, *, moving: PathLike, target: PathLike) -> Path:
    """``way`` as an LTA file from scanner to scanner coordinates, between two volumes (their files). nitransforms writes ``target`` as the source and
    ``moving`` as the destination; FreeSurfer's programs do not mind."""
    lines = [
        "# LTA file created by NiTransforms",
        "type      = 1",
        "nxforms   = 1",
        "mean      = 0.0000 0.0000 0.0000",
        "sigma     = 1.0000",
        "1 4 4",
        *(" ".join(f"{v:18.15e}" for v in row) for row in inv(way)),
        "src volume info",
        *_geometry(target),
        "dst volume info",
        *_geometry(moving),
        "",
    ]
    p = Path(path)
    p.write_text("\n".join(lines), encoding="utf-8", newline="\n")
    return p
