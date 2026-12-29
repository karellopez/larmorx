# SPDX-License-Identifier: Apache-2.0
"""The unfolding of ``specs/freesurfer-mri-ca-register.md`` §4.7 on a morph's file, round by round, as after ``-L`` or
``-X`` (FS-2465): the nodes on the grid's faces have volumes of 0 and an original volume above 0, so each is in the mask.

    python -P unfolding.py <morph.m3z> [--without-faces]

Prints the folds left after each round, the rounds and the neighbourhood's size. Closed to the clean room of
``mri_ca_register``.
"""

import gzip
import sys
from pathlib import Path

import numpy as np
from scipy import ndimage

NODE = np.dtype([("orig", ">f4", 3), ("pos", ">f4", 3), ("node", ">i4", 3)])
CUBE = np.ones((3, 3, 3))


def positions(path: Path) -> np.ndarray:
    data = gzip.decompress(path.read_bytes())
    w, h, d = np.frombuffer(data, ">i4", 3, 4)
    return np.frombuffer(data, NODE, w * h * d, 24)["pos"].reshape(w, h, d, 3).astype("f8")


def volumes(p: np.ndarray, face: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """A node's two volumes: of the cell after it and of the one before it; 0 on the grid's faces."""
    a, b = np.zeros(p.shape[:3]), np.zeros(p.shape[:3])
    o = p[:-1, :-1, :-1]
    x, y, z = p[1:, :-1, :-1] - o, p[:-1, 1:, :-1] - o, p[:-1, :-1, 1:] - o
    a[:-1, :-1, :-1] = (np.cross(y, z) * x).sum(-1)
    o = p[1:, 1:, 1:]
    x, y, z = o - p[:-1, 1:, 1:], o - p[1:, :-1, 1:], o - p[1:, 1:, :-1]
    b[1:, 1:, 1:] = (np.cross(y, z) * x).sum(-1)
    a[face] = b[face] = 0
    return a, b


def mean(p: np.ndarray, who: np.ndarray) -> np.ndarray:
    """The mean of the positions of ``who`` around each node, the window clipped to the grid."""
    count = ndimage.convolve(who.astype(float), CUBE, mode="constant")
    total = [ndimage.convolve(p[..., k] * who, CUBE, mode="constant") for k in range(3)]
    return np.stack(total, -1) / np.maximum(count, 1e-30)[..., None], count > 0.5


def unfold(p: np.ndarray, with_faces: bool = True) -> tuple[list[int], int, np.ndarray]:
    single = lambda q: q.astype("f4").astype("f8")  # noqa: E731
    p = single(p)
    face = np.ones(p.shape[:3], bool)
    face[1:-1, 1:-1, 1:-1] = False
    a, b = volumes(p, face)
    left = [int((((a <= 0) | (b <= 0)) & ~face).sum())]
    fewest, size, stale = left[0], 0, 0
    while left[-1] and len(left) < 1000:
        mask = (a <= 0) | (b <= 0)
        if not with_faces:
            mask &= ~face
        for _ in range(size):
            mask = ndimage.binary_dilation(mask, CUBE)
        near, some = mean(p, ~face)
        faces = ndimage.binary_dilation(mask, CUBE) & face & some
        copy = p.copy()
        copy[faces] = near[faces]
        copy = single(copy)
        chosen = mask | (a < 0) | (b < 0)
        p = copy.copy()
        p[chosen] = mean(copy, np.ones_like(face))[0][chosen]
        p = single(p)
        a, b = volumes(p, face)
        n = int((((a <= 0) | (b <= 0)) & ~face).sum())
        left.append(n)
        stale = 0 if n < fewest else stale + 1
        fewest = min(n, fewest)
        if stale == 6:
            size, fewest, stale = size + 1 if size < 15 else 1, n + 1, 0
    return left, size, p


if __name__ == "__main__":
    folds, size, _ = unfold(positions(Path(sys.argv[1])), "--without-faces" not in sys.argv)
    print("folds", folds)
    print(f"after {len(folds) - 2} iterations, nbhd size={size}, neg = {folds[-1]}")
