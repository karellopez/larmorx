# SPDX-License-Identifier: Apache-2.0
"""The sides that `-create-signed-distance-volume -winding NORMALS` gives, on small folded surfaces.

Eight triangles over six vertices at multiples of 3 mm, folded through each other: most voxels are nearest to
a vertex, where the rule is the longest one, and many triangles stand along an axis. The official program's
values are put beside larmorx's.

What it showed (2026-12-25): the way from the point to the centre of the vertex's most parallel triangle
does not meet a triangle in which the axis lies that the way mostly goes along, though it crosses it. Each
of three wrong voxels of drawn surfaces could be reduced to two triangles that show it.

    python signs.py <the official wb_command> <larmorx> [--surfaces 100] [--seed 1] [--step 3]
"""

import argparse
import shutil
import subprocess
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np
from reach import save

EIGHT = [
    [0, 2, 4],
    [2, 1, 4],
    [1, 3, 4],
    [3, 0, 4],
    [2, 0, 5],
    [1, 2, 5],
    [3, 1, 5],
    [0, 3, 5],
]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("official")
    parser.add_argument("larmorx")
    parser.add_argument("--surfaces", type=int, default=100)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--step", type=float, default=3, help="0: vertices anywhere")
    parser.add_argument("--keep", type=Path, help="copies the files of a wrong surface here")
    args = parser.parse_args()
    rng = np.random.default_rng(args.seed)
    ours = [*args.larmorx.split(), "--implementation", "clean-room"]
    ours += ["--upstream-defects", "reproduce", "workbench", "wb_command"]
    count = {"voxels": 0, "inside": 0, "wrong": 0}
    for i in range(args.surfaces):
        points = rng.uniform(-9, 9, (6, 3))
        for k in range(6):
            points[k, k // 2] += 6 if k % 2 == 0 else -6
        if args.step:
            points = np.round(points / args.step) * args.step
        triangles = np.array([np.roll(EIGHT[k], rng.integers(3)) for k in rng.permutation(8)])
        with tempfile.TemporaryDirectory() as folder:
            at = Path(folder)
            save(at / "s.surf.gii", points.astype(np.float32), triangles.astype(np.int32))
            step = rng.uniform(2, 4)
            matrix = np.diag([step, step, step, 1.0])
            matrix[:3, 3] = -8 * step + rng.uniform(-1, 1, 3)
            nb.Nifti1Image(np.zeros((16, 16, 16), np.uint8), matrix).to_filename(at / "v.nii")
            found = []
            for argv in (args.official.split(), ours):
                line = ["-create-signed-distance-volume", at / "s.surf.gii", at / "v.nii"]
                line += [at / "o.nii", "-winding", "NORMALS", "-exact-limit", "500"]
                run = subprocess.run([*argv, *map(str, line)], capture_output=True, check=False)
                found.append(nb.load(at / "o.nii").get_fdata() if run.returncode == 0 else None)
            if found[0] is None or found[1] is None:
                continue
            a, b = found
            wrong = np.abs(a - b) > 1e-4
            count["voxels"] += a.size
            count["inside"] += int((a < 0).sum())
            count["wrong"] += int(wrong.sum())
            if wrong.any() and args.keep:
                shutil.copytree(at, args.keep / f"{args.seed}-{i}", dirs_exist_ok=True)
            if wrong.any():
                v = np.argwhere(wrong)[0]
                print(f"surface {i}: {wrong.sum()} wrong, {v}: {a[tuple(v)]:.4f} {b[tuple(v)]:.4f}")
    print(count)


if __name__ == "__main__":
    main()
