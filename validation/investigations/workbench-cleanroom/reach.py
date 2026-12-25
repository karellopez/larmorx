# SPDX-License-Identifier: Apache-2.0
"""From which voxels Workbench asks a half-line (WB-11), where it counts as one: the exact distances alone.

A ball whose vertices stand at round numbers, some of them joined, so that a few triangles have their first
two corners at one place. For every voxel the official program's distance is put beside larmorx's, with
`reproduce`, for several exact limits and in both of the program's ways (many voxels: those near a
vertex are asked, the first way; few: every one).

What it showed (2026-12-25): besides the cells of the search, a vertex decides, in the second way alone. A
voxel is asked for only when some vertex is nearer than the root of (limit squared + a third of the
longest side squared), which no place of a true triangle can fail, and a half-line can. `--limit` measures
that: the least limit from which single points get the half-line's distance, and the nearest vertex's.

    python reach.py <the official wb_command> <larmorx> [--surfaces 40] [--seed 1] [--limit 12]
"""

import argparse
import subprocess
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np


def ball(rng: np.random.Generator) -> tuple[np.ndarray, np.ndarray]:
    """A closed surface of about 500 triangles at whole numbers, a few of its vertices joined."""
    rows, around = int(rng.integers(8, 14)), int(rng.integers(16, 24))
    size = rng.integers(4, 12, 3)
    points = [[0, 0, -size[2]]]
    for i in range(1, rows):
        a = np.pi * i / rows
        for j in range(around):
            b = 2 * np.pi * j / around
            points.append(
                [
                    size[0] * np.sin(a) * np.cos(b),
                    size[1] * np.sin(a) * np.sin(b),
                    -size[2] * np.cos(a),
                ]
            )
    points.append([0, 0, size[2]])
    triangles = []
    for j in range(around):
        k = (j + 1) % around
        triangles.append([0, 1 + k, 1 + j])
        for i in range(rows - 2):
            p, q = 1 + i * around, 1 + (i + 1) * around
            triangles += [[p + j, p + k, q + k], [p + j, q + k, q + j]]
        last = 1 + (rows - 2) * around
        triangles.append([last + j, last + k, len(points) - 1])
    turned = [np.roll(t, rng.integers(3)) for t in triangles]
    return np.round(points).astype(np.float32), np.array(turned, np.int32)


def save(at: Path, points: np.ndarray, triangles: np.ndarray) -> None:
    array = nb.gifti.GiftiDataArray
    nb.save(
        nb.gifti.GiftiImage(
            darrays=[
                array(points, "NIFTI_INTENT_POINTSET", "NIFTI_TYPE_FLOAT32"),
                array(triangles, "NIFTI_INTENT_TRIANGLE", "NIFTI_TYPE_INT32"),
            ]
        ),
        at,
    )


def distances(argv: list[str], at: Path, volume: str, limit: float) -> np.ndarray:
    out = at / "out.nii"
    subprocess.run(
        [
            *argv,
            "-create-signed-distance-volume",
            str(at / "s.surf.gii"),
            str(at / volume),
            str(out),
            "-fill-value",
            "1000",
            "-exact-limit",
            repr(limit),
            "-approx-limit",
            "0",
        ],
        check=True,
        capture_output=True,
    )
    return nb.load(out).get_fdata()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("official")
    parser.add_argument("larmorx")
    parser.add_argument("--surfaces", type=int, default=40)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--limit", type=int, default=0, help="points whose limit is measured")
    args = parser.parse_args()
    rng = np.random.default_rng(args.seed)
    official = args.official.split()
    ours = [*args.larmorx.split(), "--implementation", "clean-room", "--upstream-defects"]
    tail = ["workbench", "wb_command"]
    count = {"voxels": 0, "a half-line's": 0, "wrong": 0}
    for i in range(args.surfaces):
        with tempfile.TemporaryDirectory() as folder:
            at = Path(folder)
            points, triangles = ball(rng)
            save(at / "s.surf.gii", points, triangles)
            step = float(rng.uniform(1.2, 2.5))
            wide = np.abs(points).max(0) + rng.uniform(2, 12, 3)
            small = np.maximum((2 * wide / step).astype(int), 1)
            # (with many voxels beside them the program goes its other way)
            for name, more in (("few.nii", 0), ("many.nii", 40)):
                matrix = np.diag([step, step, step, 1.0])
                matrix[:3, 3] = -wide - more * step
                nb.Nifti1Image(np.zeros(small + 2 * more, np.uint8), matrix).to_filename(at / name)
                for limit in (float(rng.uniform(1.5, 5)), float(rng.uniform(5, 14))):
                    a = distances(official, at, name, limit)
                    b, c = (
                        distances([*ours, mode, *tail], at, name, limit)
                        for mode in ("reproduce", "fix")
                    )
                    wrong = np.abs(a - b) > 1e-4
                    count["voxels"] += a.size
                    count["a half-line's"] += int((np.abs(a - c) > 1e-4).sum())
                    count["wrong"] += int(wrong.sum())
                    if wrong.any():
                        v = np.argwhere(wrong)[0]
                        print(f"surface {i} {name} limit {limit:.3f}: {wrong.sum()} wrong, {v}")
            if i < args.limit:
                measure(official, at, points, triangles, rng)
    print(count)


def measure(official, at, points, triangles, rng) -> None:
    corners = points[triangles].astype(float)
    joined = (corners[:, 0] == corners[:, 1]).all(1) & (corners[:, 0] != corners[:, 2]).any(1)
    sides = max(((corners[:, k] - corners[:, k - 1]) ** 2).sum(1).max() for k in range(3))
    for k in np.flatnonzero(joined)[:1]:
        a, b = corners[k, 0], corners[k, 2]
        for _ in range(4):
            along = (b - a) / np.linalg.norm(b - a)
            p = a + along * rng.uniform(4, 25) + rng.normal(0, 2, 3)
            matrix = np.eye(4)
            matrix[:3, 3] = p
            nb.Nifti1Image(np.zeros((1, 1, 1), np.uint8), matrix).to_filename(at / "one.nii")
            whole = distances(official, at, "one.nii", 1000.0)
            low, high = float(abs(whole).max()), 100.0
            for _ in range(24):
                middle = (low + high) / 2
                if (distances(official, at, "one.nii", middle) == whole).all():
                    high = middle
                else:
                    low = middle
            p = p.astype(np.float32).astype(float)
            vertex = np.linalg.norm(corners.reshape(-1, 3) - p, axis=1).min()
            print(
                f"distance {abs(whole).max():.4f}, from limit {high:.4f}; the vertex says "
                f"{max(vertex**2 - sides / 3, 0) ** 0.5:.4f}"
            )


if __name__ == "__main__":
    main()
