# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_fix_topology`` (the clean room of crate larmorx-fs-topology, written from ``specs/mris_fix_topology.md`` and
``specs/freesurfer-mris-fix-topology.md``) with FreeSurfer 8.2.0's program, which is run, never opened."""

from __future__ import annotations

import struct
from pathlib import Path

import numpy as np

SUITE = "freesurfer-fix-topology"
PROGRAM = "mris_fix_topology"


def ball(side: int) -> tuple[np.ndarray, list[list[int]]]:
    """An octahedron of ``side`` edges a side cut into triangles and blown up to a ball of 100 mm."""
    number: dict[tuple[int, ...], int] = {}
    at: list[np.ndarray] = []

    def of(p: tuple[int, ...]) -> int:
        if p not in number:
            q = np.array(p, float)
            at.append(q * (100 / np.sqrt(q @ q)))
            number[p] = len(at) - 1
        return number[p]

    faces = []
    for octant in range(8):
        s = [-1 if octant >> k & 1 else 1 for k in range(3)]
        turned = s[0] * s[1] * s[2] < 0
        for i in range(side):
            for j in range(side - i):

                def p(i: int, j: int, s: list[int] = s) -> int:
                    return of((s[0] * i, s[1] * j, s[2] * (side - i - j)))

                three = [(p(i, j), p(i + 1, j), p(i, j + 1))]
                if i + j < side - 1:
                    three.append((three[0][1], p(i + 1, j + 1), three[0][2]))
                faces += [[a, c, b] if turned else [a, b, c] for a, b, c in three]
    return np.array(at), faces


def write_surface(path: Path, at: np.ndarray, faces: list[list[int]]) -> None:
    head = b"\xff\xff\xfecreated by larmorx\n\n" + struct.pack(">2i", len(at), len(faces))
    path.write_bytes(
        head + at.astype(">f4").tobytes() + np.array(faces, ">i4").tobytes()
    )


def write_volume(path: Path, voxels: np.ndarray) -> None:
    """A volume of 1 mm, its middle at 0; ``voxels[z, y, x]``."""
    deep, high, wide = voxels.shape
    kind = {np.dtype("u1"): 0, np.dtype(">f4"): 3}[voxels.dtype]
    head = struct.pack(">7ih", 1, wide, high, deep, 1, kind, 0, 1)
    head += struct.pack(">15f", 1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    path.write_bytes(head.ljust(284, b"\0") + voxels.tobytes())


def make(
    folder: Path,
    side: int = 9,
    tubes: int = 1,
    folds: int = 1,
    radius: float = 10.0,
    dent: float = 0.5,
    seed: int = 1,
    bright: float = 1.0,
    hemi: str = "lh",
    holes: int = 0,
) -> None:
    """A subject's folder: a ball with ``tubes`` between faces near each other (handles), ``folds`` pairs of neighbours in each other's
    place on the sphere and ``holes`` faces left out; its first surface dented, the brain bright inside it."""
    rng = np.random.default_rng(seed)
    sphere, faces = ball(side)
    used: set[int] = set()
    fresh = [f for f in rng.permutation(len(faces))]
    drop, more = set(), []
    for _ in range(tubes):
        one = next(f for f in fresh if f not in drop and not used & set(faces[f]))
        middle = sphere[faces[one]].mean(0)
        far = [
            np.inf
            if f in drop or (used | set(faces[one])) & set(faces[f])
            else ((sphere[faces[f]].mean(0) - middle) ** 2).sum()
            for f in range(len(faces))
        ]
        other = int(np.argmin(far))
        a, b = faces[one], faces[other]
        used |= set(a) | set(b)
        drop |= {one, other}
        b = [b[0], b[2], b[1]]
        for k in range(3):
            j = (k + 1) % 3
            more += [[a[k], a[j], b[k]], [a[j], b[j], b[k]]]
    for _ in range(holes):
        drop.add(next(f for f in fresh if f not in drop and not used & set(faces[f])))
    faces = [t for f, t in enumerate(faces) if f not in drop] + more
    size = 1 + dent / radius * (rng.integers(-5, 6, len(sphere)) / 5)
    original = sphere * (radius / 100) * size[:, None]
    inflated = sphere * (1.35 * radius / 100)
    for _ in range(folds):
        t = faces[int(rng.integers(len(faces) - len(more)))]
        sphere[[t[0], t[1]]] = sphere[[t[1], t[0]]]
    for d in ("surf/out", "mri"):
        (folder / d).mkdir(parents=True)
    write_surface(folder / f"surf/{hemi}.qsphere.nofix", sphere, faces)
    write_surface(folder / f"surf/{hemi}.orig.nofix", original, faces)
    write_surface(folder / f"surf/{hemi}.inflated.nofix", inflated, faces)
    z, y, x = np.meshgrid(*[np.arange(32.0)] * 3, indexing="ij")
    r = np.sqrt((16 - x) ** 2 + (z - 16) ** 2 + (16 - y) ** 2)
    brain = np.where(r < radius, 110, np.maximum(110 - 14 * (r - radius), 0))
    brain = brain + rng.integers(0, 9, brain.shape)
    kind = "u1" if bright == 1 else ">f4"
    write_volume(folder / "mri/brain.mgh", (brain * bright).astype(kind))
    write_volume(folder / "mri/wm.mgh", np.where(r < radius, 110, 0).astype("u1"))
