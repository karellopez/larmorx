# SPDX-License-Identifier: Apache-2.0
"""Which good vertices a bad one sees, for `-metric-dilate -linear`.

A region gives the bad vertices, and the metric has a column for each good vertex, with 1000 there and 0
elsewhere. A bad vertex then gets something else than 0 in a column just when it sees that column's vertex (and
one more): one run gives the whole table. The meshes are flat grids with equal edges, where many ways cost the
same, and balls, smooth and rough.

What it showed (2026-12-25), by putting variants of the arithmetic beside the tables: the search takes the
vertex with the least cost plus the straight way that is left; a step adds its length to the cost and then
length * (f1 + f2) * 0.5 * (1 / m), in single precision; between equal ones the queue's own moves decide. Of
9,000 pairs on grids, 17 of the 2,616 seen ones are left (0 on rough balls): ways whose costs are the same
number.

    python hidden.py <the official wb_command> <larmorx> [--meshes 25] [--seed 7] [--kind grid|ball|rough]
"""

import argparse
import subprocess
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np
from reach import ball, save


def grid(rng: np.random.Generator) -> tuple[np.ndarray, np.ndarray]:
    n = int(rng.integers(7, 12))
    at = np.stack(np.meshgrid(np.arange(n), np.arange(n), indexing="ij"), -1).reshape(-1, 2)
    points = np.c_[at * rng.choice([1.0, 0.7, 1.3]), np.zeros(len(at))] + rng.uniform(-20, 20, 3)
    triangles = []
    for a in range(n - 1):
        for b in range(n - 1):
            p, q, r, s = a * n + b, a * n + b + 1, (a + 1) * n + b + 1, (a + 1) * n + b
            triangles += [[p, q, r], [p, r, s]] if rng.random() < 0.5 else [[p, q, s], [q, r, s]]
    return points.astype(np.float32), np.array(triangles, np.int32)


def metric(at: Path, columns: np.ndarray) -> None:
    arrays = [
        nb.gifti.GiftiDataArray(
            np.asarray(c, np.float32), "NIFTI_INTENT_NORMAL", "NIFTI_TYPE_FLOAT32"
        )
        for c in columns
    ]
    nb.save(nb.gifti.GiftiImage(darrays=arrays), at)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("official")
    parser.add_argument("larmorx")
    parser.add_argument("--meshes", type=int, default=25)
    parser.add_argument("--seed", type=int, default=7)
    parser.add_argument("--kind", choices=["grid", "ball", "rough"], default="grid")
    args = parser.parse_args()
    rng = np.random.default_rng(args.seed)
    ours = [*args.larmorx.split(), "--implementation", "clean-room"]
    ours += ["--upstream-defects", "reproduce", "workbench", "wb_command"]
    count = {"pairs": 0, "seen": 0, "others with larmorx": 0}
    for _ in range(args.meshes):
        if args.kind == "grid":
            points, triangles = grid(rng)
            limit = float(rng.uniform(2, 5))
        else:
            points, triangles = ball(rng)
            points = points * rng.uniform(0.5, 1.2)
            if args.kind == "rough":
                points = points + rng.normal(0, 0.3, points.shape)
            points = points.astype(np.float32)
            limit = float(rng.uniform(3, 7))
        middle = points[rng.integers(len(points))]
        bad = np.linalg.norm(points - middle, axis=1) < rng.uniform(1.2, 3.5)
        bad |= rng.random(len(points)) < 0.05
        good = np.flatnonzero(~bad)
        columns = np.zeros((len(good), len(points)), np.float32)
        columns[np.arange(len(good)), good] = 1000
        with tempfile.TemporaryDirectory() as folder:
            at = Path(folder)
            save(at / "s.surf.gii", points, triangles)
            metric(at / "bad.func.gii", bad[None])
            metric(at / "in.func.gii", columns)
            seen = []
            for argv in (args.official.split(), ours):
                line = ["-metric-dilate", at / "in.func.gii", at / "s.surf.gii", repr(limit)]
                line += [at / "out.func.gii", "-linear", "-bad-vertex-roi", at / "bad.func.gii"]
                subprocess.run([*argv, *map(str, line)], check=True, capture_output=True)
                found = nb.load(at / "out.func.gii").darrays
                seen.append(np.array([d.data[bad] != 0 for d in found]))
        count["pairs"] += seen[0].size
        count["seen"] += int(seen[0].sum())
        count["others with larmorx"] += int((seen[0] != seen[1]).sum())
    print(count)


if __name__ == "__main__":
    main()
