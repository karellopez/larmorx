# SPDX-License-Identifier: Apache-2.0
"""`mri_surf2surf --conv`'s Gaussian on a sphere in NumPy beside FreeSurfer's own output: how its arithmetic was found (black box).

    PYTHONPATH=python:validation/src python -P gaussian.py

- the weights, one by one (every vertex a frame of its own that is 1 there): products of two places in single precision, the radius the
  first vertex', the distance along the sphere, a height without a division by the sum, the reach 3.5 deviations (its cosine times 1.0001);
- the vertices within reach, and the order they are added in (the sums are single precision): from a vertex to its first neighbour that
  counts, from there on, and back for the next. A surface that is no sphere shows which ones are not reached.
"""

from __future__ import annotations

import sys
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np
from larmorx_validation.parity.freesurfer_file_names import official
from larmorx_validation.parity.freesurfer_surf2surf import fill

F = np.float32


def neighbours(faces: np.ndarray, n: int) -> list[list[int]]:
    """Each vertex' neighbours: around its faces in order, the corner before it, then the one after."""
    near: list[list[int]] = [[] for _ in range(n)]
    for f in faces:
        for c in range(3):
            for u in (f[(c + 2) % 3], f[(c + 1) % 3]):
                if u not in near[f[c]]:
                    near[f[c]].append(int(u))
    return near


def walk(v: int, near: list[list[int]], counts: np.ndarray) -> list[int]:
    if not counts[v]:
        return []
    seen, order = {v}, []

    def go(u: int) -> None:
        order.append(u)
        for x in near[u]:
            if x not in seen and counts[x]:
                seen.add(x)
                go(x)

    go(v)
    return order


def model(folder: Path, surface: str, width: float, values: np.ndarray) -> np.ndarray:
    at, faces = nib.freesurfer.read_geometry(folder / f"s1/surf/lh.{surface}")
    at = at.astype(F)
    parts = [np.outer(at[:, k], at[:, k]).astype(F) for k in range(3)]
    product = ((parts[0] + parts[1]) + parts[2]).astype(float)
    x, y, z = at[0]
    radius = np.sqrt(float(F(F(x * x) + F(y * y)) + F(z * z)))
    std = width / np.sqrt(np.log(256.0))
    twice = 2 * (std * std)
    counts = product >= radius * radius * np.cos(3.5 * std / radius) * 1.0001
    far = radius * np.arccos(np.clip(product / (radius * radius), -1, 1))
    weight = np.exp(-(far * far) / twice) / (np.pi * twice)
    near = neighbours(faces, len(at))
    out = np.zeros(values.shape, F)
    for v in range(len(at)):
        for u in walk(v, near, counts[v]):
            out[v] += (weight[v, u] * values[u].astype(float)).astype(F)
    return out


def main() -> int:
    sys.setrecursionlimit(100_000)
    wrong = 0
    with tempfile.TemporaryDirectory() as made:
        folder = Path(made)
        fill(folder)
        one = np.eye(642, dtype=F).reshape(642, 1, 1, 642)
        nib.save(nib.MGHImage(one, np.eye(4)), folder / "each.mgh")
        env = {"SUBJECTS_DIR": str(folder)}
        for surface, width in (("sphere.reg", 25), ("white", 5)):
            for name in ("each", "v1"):
                line = f"--s s1 --hemi lh --sval {name}.mgh --tval out.mgh --conv --fwhm {width} --surfreg {surface}"
                code, out, err = official("mri_surf2surf", line.split(), folder, env)
                assert code == 0, out + err
                load = lambda f: np.asarray(nib.load(folder / f).dataobj)[:, 0, 0].astype(F)  # noqa: E731
                mine, theirs = model(folder, surface, width, load(f"{name}.mgh")), load("out.mgh")
                differ = int((mine != theirs).sum())
                wrong += differ
                print(f"{surface}, {name}: {differ} of {theirs.size} values differ")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
