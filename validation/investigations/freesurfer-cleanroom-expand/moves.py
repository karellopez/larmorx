# SPDX-License-Identifier: Apache-2.0
"""Where on the sphere the outer point of each vertex was taken, read from a surface expanded by half the thickness.

    python -P moves.py <folder> <lh|rh> <expanded>

``<folder>`` holds ``<hemi>.white``, ``.pial`` and ``.sphere``; ``<expanded>`` is FreeSurfer's (or larmorx's) answer to ``mris_expand
-thickness <hemi>.white 0.5 <expanded>``. A vertex halfway to its outer point tells that point; the point's place in the outer surface's
face is the place in the sphere's face it was read at, so how far and which way the vertex was moved over the sphere. Prints the lengths' quantiles
and the points read in the middle of a face; ``--save <file.npy>`` keeps the moves (mm on the sphere of 100 mm).
"""

from __future__ import annotations

import argparse
from pathlib import Path

import nibabel.freesurfer as nf
import numpy as np


def moves(
    white: np.ndarray, pial: np.ndarray, sphere: np.ndarray, faces: np.ndarray, out: np.ndarray
) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Each vertex's move, how badly its point lies in the outer surface (mm), its weights in the face."""
    sphere = sphere / np.linalg.norm(sphere, axis=1)[:, None] * 100
    point = 2 * out - white
    near: list[list[int]] = [[] for _ in white]
    for f, corners in enumerate(faces):
        for v in corners:
            near[v].append(f)
    moved, off, weights = np.zeros_like(white), np.zeros(len(white)), np.zeros((len(white), 3))
    for v, own in enumerate(near):
        best = (np.inf, 0, np.zeros(3))
        for f in own:
            a = pial[faces[f]]
            sides = np.stack([a[1] - a[0], a[2] - a[0]], 1)
            s = np.linalg.lstsq(sides, point[v] - a[0], rcond=None)[0]
            w = np.array([1 - s.sum(), *s])
            beside = max(0.0, -w.min()) * np.linalg.norm(sides, axis=0).max()
            bad = beside + np.linalg.norm(sides @ s - (point[v] - a[0]))
            if bad < best[0]:
                best = (bad, f, w)
        place = best[2] @ sphere[faces[best[1]]]
        moved[v] = place / np.linalg.norm(place) * 100 - sphere[v]
        off[v], weights[v] = best[0], best[2]
    return moved, off, weights


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("folder", type=Path)
    p.add_argument("side", choices=("lh", "rh"))
    p.add_argument("expanded", type=Path)
    p.add_argument("--save", type=Path)
    o = p.parse_args()
    white, faces = nf.read_geometry(o.folder / f"{o.side}.white")
    pial, sphere = (nf.read_geometry(o.folder / f"{o.side}.{n}")[0] for n in ("pial", "sphere"))
    out = nf.read_geometry(o.expanded)[0]
    moved, off, weights = moves(*(x.astype(float) for x in (white, pial, sphere)), faces, out.astype(float))  # fmt: skip
    middle = np.abs(weights - 1 / 3).max(1) < 1e-2
    good = (off < 1e-3) & ~middle
    long = np.linalg.norm(moved, axis=1)
    print(f"{len(white)} vertices, {middle.sum()} points in the middle of a face, {(off >= 1e-3).sum()} not in the outer surface")  # fmt: skip
    print("moves of the others, mm, quantiles 0 .25 .5 .75 .99 1:", np.quantile(long[good], [0, 0.25, 0.5, 0.75, 0.99, 1]).round(4))  # fmt: skip
    if o.save:
        np.save(o.save, moved)


if __name__ == "__main__":
    main()
