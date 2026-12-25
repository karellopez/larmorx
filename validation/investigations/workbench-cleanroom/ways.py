# SPDX-License-Identifier: Apache-2.0
"""The approximate distances of `-create-signed-distance-volume`, where the order of the way shows.

Small volumes of equal voxels around a folded surface, an exact limit of a voxel or two and an approximate
one not far above: many voxels wait with equal values, and which of them leaves the queue first decides what
others get. The official program's values are put beside larmorx's, with `reproduce`.

What it showed (2026-12-25): the queue is the binary heap that the specification describes for the search's
cells, with its moves, and a voxel whose value gets less moves up from where it stands; the steps from a voxel
are taken by the first index, then the second, then the third.

    python ways.py <the official wb_command> <larmorx> [--volumes 100] [--seed 1]
"""

import argparse
import subprocess
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np
from reach import ball, save


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("official")
    parser.add_argument("larmorx")
    parser.add_argument("--volumes", type=int, default=100)
    parser.add_argument("--seed", type=int, default=1)
    args = parser.parse_args()
    rng = np.random.default_rng(args.seed)
    ours = [*args.larmorx.split(), "--implementation", "clean-room"]
    ours += ["--upstream-defects", "reproduce", "workbench", "wb_command"]
    count = {"voxels": 0, "approximate": 0, "wrong": 0, "volumes with a wrong one": 0}
    for i in range(args.volumes):
        points, triangles = ball(rng)
        points = points * rng.uniform(0.2, 1.2) + rng.normal(0, rng.uniform(0, 3), points.shape)
        with tempfile.TemporaryDirectory() as folder:
            at = Path(folder)
            save(at / "s.surf.gii", points.astype(np.float32), triangles)
            sizes = rng.choice([1.0, 1.5, 2.0, 3.0], 3) if i % 2 else np.full(3, rng.uniform(1, 3))
            matrix = np.diag([*sizes, 1.0])
            dims = rng.integers(3, 22, 3)
            matrix[:3, 3] = -sizes * dims / 2 + rng.uniform(-6, 6, 3)
            nb.Nifti1Image(np.zeros(dims, np.uint8), matrix).to_filename(at / "v.nii")
            exact = rng.uniform(0.3, 2.5) * sizes.max()
            options = ["-exact-limit", f"{exact:.3f}"]
            options += ["-approx-limit", f"{exact * rng.uniform(1.05, 8):.3f}"]
            options += ["-approx-neighborhood", str(rng.integers(1, 4))]
            options += ["-winding", str(rng.choice(["EVEN_ODD", "NEGATIVE", "NONZERO"]))]
            found = []
            for argv in (args.official.split(), ours):
                line = ["-create-signed-distance-volume", at / "s.surf.gii", at / "v.nii"]
                line += [at / "o.nii", *options, "-fill-value", "999", "-roi-out", at / "r.nii"]
                subprocess.run([*argv, *map(str, line)], capture_output=True, check=True)
                found.append(
                    (nb.load(at / "o.nii").get_fdata(), nb.load(at / "r.nii").get_fdata())
                )
            (a, r), (b, t) = found
            wrong = (np.abs(a - b) > 1e-4) | (r != t)
            count["voxels"] += a.size
            count["approximate"] += int(((r > 0) & (np.abs(a) > exact)).sum())
            count["wrong"] += int(wrong.sum())
            count["volumes with a wrong one"] += bool(wrong.any())
            if wrong.any():
                v = np.argwhere(wrong)[0]
                print(f"volume {i} {options}: {wrong.sum()} wrong, {v}")
    print(count)


if __name__ == "__main__":
    main()
