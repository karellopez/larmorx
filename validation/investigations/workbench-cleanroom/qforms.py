# SPDX-License-Identifier: Apache-2.0
"""When Workbench writes a qform for a grid whose axes lean, by the headers of its volumes.

Matrices drawn with angles above and below 90 degrees between their axes; `-create-signed-distance-volume` of
a small surface gives each one a header. What it showed (2026-12-25, 400 matrices): none when a product of two
directions is above 1e-4 (one below -1e-4 is not seen, WB-13), with the third axis turned where the matrix is
left-handed; and none when the box of the three directions has less than nine tenths of a cube's volume. The
rule is put beside the official answers.

    python qforms.py <the official wb_command> [--matrices 400] [--seed 5]
"""

import argparse
import subprocess
import tempfile
from collections import Counter
from pathlib import Path

import nibabel as nb
import numpy as np
from reach import ball, save


def written(matrix: np.ndarray) -> bool:
    axes = matrix / np.linalg.norm(matrix, axis=0)
    if np.linalg.det(axes) < 0:
        axes[:, 2] *= -1
    products = axes.T @ axes
    return (
        max(products[0, 1], products[0, 2], products[1, 2]) <= 1e-4 and np.linalg.det(axes) >= 0.9
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("official")
    parser.add_argument("--matrices", type=int, default=400)
    parser.add_argument("--seed", type=int, default=5)
    args = parser.parse_args()
    rng = np.random.default_rng(args.seed)
    count: Counter[str] = Counter()
    with tempfile.TemporaryDirectory() as folder:
        at = Path(folder)
        save(at / "s.surf.gii", *ball(rng))
        for _ in range(args.matrices):
            turn, _ = np.linalg.qr(rng.normal(size=(3, 3)))
            turn *= rng.choice([-1, 1])
            lean = np.eye(3)
            lean[[0, 0, 1], [1, 2, 2]] = rng.uniform(-0.4, 0.4, 3) * (rng.random(3) < 0.6)
            matrix = np.eye(4)
            matrix[:3, :3] = turn @ (lean * rng.uniform(0.8, 3, 3))
            image = nb.Nifti1Image(np.zeros((2, 2, 2), np.uint8), matrix)
            image.header.set_sform(matrix, 4)
            image.header["qform_code"] = 0
            image.to_filename(at / "v.nii")
            line = ["-create-signed-distance-volume", at / "s.surf.gii", at / "v.nii", at / "o.nii"]
            subprocess.run(
                [*args.official.split(), *map(str, line)], check=True, capture_output=True
            )
            found = int(nb.load(at / "o.nii").header["qform_code"]) != 0
            mine = written(nb.load(at / "v.nii").affine[:3, :3].astype(float))
            left = np.linalg.det(matrix[:3, :3]) < 0
            count[
                f"{'left' if left else 'right'}-handed, {'a qform' if found else 'none'}, "
                f"{'as the rule says' if found == mine else 'WRONG'}"
            ] += 1
    print(dict(count))


if __name__ == "__main__":
    main()
