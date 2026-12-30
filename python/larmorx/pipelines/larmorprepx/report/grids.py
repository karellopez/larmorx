# SPDX-License-Identifier: Apache-2.0
"""Images and transforms as numpy arrays: the arithmetic of the report.

Every place of a report is a point of the T1w's own space, in scanner millimetres (RAS+). An image keeps its own grid; what
lays it there is a 4 x 4 matrix, so nothing is resampled that need not be.
"""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import numpy as np

from larmorx import ndimage
from larmorx.pipelines.larmorprepx._images import read
from larmorx.transforms import load_itk_linear

__all__ = [
    "Grid", "apply", "blurred", "grown", "itk_affine", "load", "sample", "shrunk", "voxel_sizes",
]  # fmt: skip

#: The most points sampled at once.
_BLOCK = 1 << 21


@dataclass(frozen=True)
class Grid:
    """An image: its ``data`` and the matrix from voxels to millimetres."""

    data: np.ndarray
    affine: np.ndarray

    @property
    def sizes(self) -> np.ndarray:
        return voxel_sizes(self.affine)

    @property
    def voxel(self) -> float:
        """A voxel's volume in mm³."""
        return float(abs(np.linalg.det(self.affine[:3, :3])))

    def like(self, data: Any) -> Grid:
        return Grid(np.asarray(data), self.affine)


def voxel_sizes(affine: np.ndarray) -> np.ndarray:
    return np.sqrt((np.asarray(affine)[:3, :3] ** 2).sum(axis=0))


def load(path: Path, dtype: Any = np.float32, n_threads: int = 1) -> Grid:
    """An image; a volume of one time point as a volume."""
    image = read(path, n_threads=n_threads)
    data = np.asarray(image.data)
    if data.ndim == 4 and data.shape[3] == 1:
        data = data[..., 0]
    if dtype is not None and data.dtype != dtype:
        data = np.rint(data).astype(dtype) if np.issubdtype(dtype, np.integer) else data.astype(dtype)  # fmt: skip
    return Grid(data, np.asarray(image.affine, np.float64))


def itk_affine(path: Path) -> np.ndarray:
    """The matrix of a transform file of ITK's that is linear: from the points (RAS+) of the image it resamples *to* to
    those of the image it resamples. ``from-boldref_to-T1w`` gives the way from the T1w's points to the run's."""
    return np.asarray(load_itk_linear(path).matrix, np.float64).reshape(4, 4)


def apply(matrix: np.ndarray, points: np.ndarray) -> np.ndarray:
    """``points`` (n x 3) moved."""
    return points @ matrix[:3, :3].T + matrix[:3, 3]


def sample(
    image: Grid,
    points: np.ndarray,
    to_image: np.ndarray | None = None,
    *,
    order: int = 1,
    outside: float = 0.0,
    n_threads: int = 1,
) -> np.ndarray:
    """The image's values at ``points`` (n x 3, millimetres); ``to_image``: the matrix that carries them into its space."""
    way = np.linalg.inv(image.affine)
    if to_image is not None:
        way = way @ to_image
    values = image.data.astype(np.float32 if order else image.data.dtype, copy=False)
    out = np.empty(len(points), values.dtype)
    for i in range(0, len(points), _BLOCK):
        at = apply(way, np.asarray(points[i : i + _BLOCK], np.float64))
        out[i : i + _BLOCK] = ndimage.map_coordinates(
            values, at.T, order=order, mode="constant", cval=outside, prefilter=False, n_threads=n_threads
        )  # fmt: skip
    return out


def centres(shape: Sequence[int], affine: np.ndarray, where: np.ndarray | None = None) -> np.ndarray:  # fmt: skip
    """The voxels' centres in millimetres (n x 3), those of the mask ``where``."""
    index = np.argwhere(np.ones(shape, bool) if where is None else where)
    return apply(np.asarray(affine), index.astype(np.float64))


def onto(image: Grid, target: Grid, to_image: np.ndarray | None = None, *, order: int = 1, n_threads: int = 1) -> np.ndarray:  # fmt: skip
    """``image`` on ``target``'s grid."""
    points = centres(target.data.shape[:3], target.affine)
    return sample(image, points, to_image, order=order, n_threads=n_threads).reshape(target.data.shape[:3])  # fmt: skip


def _step(mask: np.ndarray, axis: int, *, grow: bool) -> np.ndarray:
    """The mask with its neighbours along one axis (grown), or without its border (shrunk)."""
    out = mask.copy()
    ahead, back = [slice(None)] * 3, [slice(None)] * 3
    ahead[axis], back[axis] = slice(1, None), slice(None, -1)
    a, b = tuple(ahead), tuple(back)
    if grow:
        out[a] |= mask[b]
        out[b] |= mask[a]
    else:
        out[a] &= mask[b]
        out[b] &= mask[a]
    return out


def _by(mask: np.ndarray, sizes: Sequence[float], distance: float, *, grow: bool) -> np.ndarray:
    """The mask grown or shrunk by about ``distance`` mm: steps to the six neighbours and to the twenty-six in turn, which leave
    a ball nearly round, each axis as often as its voxels' size asks."""
    out, done = mask.astype(bool), np.zeros(3)
    step = float(min(sizes))
    for k in range(round(distance / step)):
        now = [a for a in range(3) if done[a] + sizes[a] / 2 <= (k + 1) * step]
        if k % 2:
            for a in now:
                out = _step(out, a, grow=grow)
        else:
            parts = [_step(out, a, grow=grow) for a in now]
            for p in parts:
                out = out | p if grow else out & p
        for a in now:
            done[a] += sizes[a]
    return out


def grown(mask: np.ndarray, sizes: Sequence[float], distance: float) -> np.ndarray:
    return _by(mask, sizes, distance, grow=True)


def shrunk(mask: np.ndarray, sizes: Sequence[float], distance: float) -> np.ndarray:
    return _by(mask, sizes, distance, grow=False)


def blurred(data: np.ndarray, sigma: Sequence[float]) -> np.ndarray:
    """Smoothed with a Gaussian of ``sigma`` voxels along each axis (zeros outside)."""
    out = np.asarray(data, np.float32)
    for axis, s in enumerate(sigma):
        if s <= 0:
            continue
        n = max(1, int(np.ceil(3 * s)))
        kernel = np.exp(-0.5 * (np.arange(-n, n + 1) / s) ** 2)
        kernel = (kernel / kernel.sum()).astype(np.float32)
        moved = np.moveaxis(out, axis, 0)
        padded = np.concatenate([np.zeros((n, *moved.shape[1:]), np.float32), moved, np.zeros((n, *moved.shape[1:]), np.float32)])  # fmt: skip
        total = np.zeros_like(moved)
        for i, w in enumerate(kernel):
            total += w * padded[i : i + moved.shape[0]]
        out = np.moveaxis(total, 0, axis)
    return out
