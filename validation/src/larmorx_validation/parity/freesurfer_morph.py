# SPDX-License-Identifier: Apache-2.0
"""Small GCA morphs (``.m3z``, ``.m3d``) for the suites of FreeSurfer's programs, written as
``specs/freesurfer-io.md`` §142 describes the file: a grid of nodes over an atlas, each with its
place there and its place in an image, then the tags.
"""

from __future__ import annotations

import gzip
import struct
from collections.abc import Callable, Sequence

import numpy as np

#: A volume's grid: its size, its voxels' size, the directions of its axes, its centre.
Geometry = tuple[Sequence[int], Sequence[float], Sequence[Sequence[float]], Sequence[float]]


def geometry(g: Geometry | None, name: str = "x.mgz") -> bytes:
    """A geometry as the morph's tag 10 holds it (none: not valid)."""
    shape, voxel, axes, centre = g or (
        (256, 256, 256),
        (1, 1, 1),
        ((-1, 0, 0), (0, 0, -1), (0, 1, 0)),
        (0, 0, 0),
    )
    numbers = [*voxel, *(v for axis in axes for v in axis), *centre]
    return (
        struct.pack(">4i", int(g is not None), *shape[:3])
        + struct.pack(">15f", *numbers)
        + name.encode().ljust(512, b"\0")
    )


def matrix_to(image: Geometry, atlas: Geometry) -> np.ndarray:
    """From the atlas's voxels to the image's, by their coordinates."""

    def to_ras(g: Geometry) -> np.ndarray:
        shape, voxel, axes, centre = g
        m = np.eye(4)
        m[:3, :3] = np.array(axes, float).T * np.array(voxel, float)
        m[:3, 3] = np.array(centre, float) - m[:3, :3] @ (np.array(shape[:3], float) / 2)
        return m

    return np.linalg.inv(to_ras(image)) @ to_ras(atlas)


def morph(
    image: Geometry | None,
    atlas: Geometry | None,
    spacing: int = 1,
    moved: Callable[[np.ndarray], np.ndarray] | None = None,
    labels: np.ndarray | None = None,
    kind: int | None = 2,
    affine: np.ndarray | None = None,
    size: Sequence[int] | None = None,
    version: float = 1.0,
    packed: bool = True,
) -> bytes:
    """A morph's file. ``moved`` gives the nodes' places in the image from their places in the atlas
    (an array of rows): by default where the two grids' coordinates agree."""
    grid = size or [max(1, n // spacing) for n in (atlas or ((8, 8, 8),))[0][:3]]
    index = np.stack(np.meshgrid(*[np.arange(n) for n in grid], indexing="ij"), -1).reshape(-1, 3)
    at = index * spacing + (spacing - 1) / 2
    if moved is not None:
        to = moved(at)
    elif image and atlas:
        m = matrix_to(image, atlas)
        to = at @ m[:3, :3].T + m[:3, 3]
    else:
        to = at
    nodes = np.zeros(len(at), dtype=[("place", ">f4", 6), ("own", ">i4", 3)])
    nodes["place"] = np.concatenate([at, to], 1)
    nodes["own"] = index
    out = struct.pack(">f4if", version, *grid, spacing, 20.0) + nodes.tobytes()
    if labels is not None:
        out += struct.pack(">i", 12) + np.asarray(labels).reshape(-1).astype(">i4").tobytes()
    if image or atlas:
        out += struct.pack(">i", 10) + geometry(image) + geometry(atlas, "atlas.mgz")
    if kind is not None:
        out += struct.pack(">2i", 11, kind)
    if affine is not None:
        text = "Matrix " + " ".join(f"{v:.10f}" for v in np.asarray(affine).reshape(-1))
        out += struct.pack(">iq", 31, 1600) + text.encode().ljust(1600, b"\0")
    return gzip.compress(out, 6, mtime=0) if packed else out
