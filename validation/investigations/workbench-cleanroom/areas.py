# SPDX-License-Identifier: Apache-2.0
"""A triangle's area and a vertex's, bit for bit, by the official program's own `-surface-vertex-areas`.

Triangles that share no vertex show the area alone: Heron's formula from the squares of the three sides, in
single precision each, a = |1 - 2|, b = |2 - 3|, c = |3 - 1|: the root of 4 a b - (a + b - c) squared in double
precision, a quarter of it in single; a third of that goes to each corner. A mesh shows the adding: single
precision, in the order of the triangles. (How it was found: the official areas err by thousands of last places on
thin triangles, in the same way for each of the three corners.)

    python areas.py <the official wb_command> [--triangles 20000] [--surface <a surface> ...]
"""

import argparse
import subprocess
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np
from reach import ball, save


def areas(points: np.ndarray, triangles: np.ndarray) -> np.ndarray:
    corners = points[triangles]

    def square(i: int, j: int) -> np.ndarray:
        d = corners[:, i] - corners[:, j]
        return ((d[:, 0] * d[:, 0] + d[:, 1] * d[:, 1]) + d[:, 2] * d[:, 2]).astype(np.float64)

    a, b, c = square(0, 1), square(1, 2), square(2, 0)
    rest = 4 * a * b - (a + b - c) ** 2
    area = (np.sqrt(np.maximum(rest, 0)) / 4).astype(np.float32) / np.float32(3)
    out = np.zeros(len(points), np.float32)
    np.add.at(out, triangles.ravel(), np.repeat(area, 3))
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("official")
    parser.add_argument("--triangles", type=int, default=20000)
    parser.add_argument("--surface", type=Path, action="append", default=[])
    parser.add_argument("--seed", type=int, default=1)
    args = parser.parse_args()
    rng = np.random.default_rng(args.seed)
    n = args.triangles
    apart = rng.uniform(-80, 80, (n, 1, 3)) + rng.normal(0, 1.2, (n, 3, 3))
    meshes = {"triangles apart": (apart.reshape(-1, 3), np.arange(3 * n).reshape(-1, 3))}
    flat = apart.copy()
    flat[:, 2] = flat[:, 0] + rng.uniform(-1, 2, (n, 1)) * (flat[:, 1] - flat[:, 0])
    flat[: n // 4, 2] = flat[: n // 4, 0]
    flat[n // 4 : n // 2] = np.round(flat[n // 4 : n // 2])
    meshes["flat ones"] = (flat.reshape(-1, 3), np.arange(3 * n).reshape(-1, 3))
    points, triangles = ball(rng)
    meshes["a ball"] = (points * 1.37 + rng.normal(0, 0.3, points.shape), triangles)
    for name in args.surface:
        surface = nb.load(name)
        meshes[name.name] = (surface.agg_data("pointset"), surface.agg_data("triangle"))
    with tempfile.TemporaryDirectory() as folder:
        at = Path(folder)
        for name, (points, triangles) in meshes.items():
            points, triangles = points.astype(np.float32), triangles.astype(np.int32)
            save(at / "s.surf.gii", points, triangles)
            line = ["-surface-vertex-areas", at / "s.surf.gii", at / "o.func.gii"]
            subprocess.run([*args.official.split(), *map(str, line)], check=True)
            found = nb.load(at / "o.func.gii").darrays[0].data
            mine = areas(points, triangles)
            other = (found != mine) & ~(np.isnan(found) & np.isnan(mine))
            print(
                f"{name}: {len(found)} vertices, {other.sum()} differ, {np.isnan(found).sum()} NaN"
            )
            if other.any():
                print("   ", found[other][:5], mine[other][:5])


if __name__ == "__main__":
    main()
