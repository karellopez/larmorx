# SPDX-License-Identifier: Apache-2.0
"""Whether the clean room's matrices are Workbench's bit for bit (README.md): ``-surface-apply-affine -flirt``
between two volumes whose headers are drawn at random (a quaternion or a matrix, sizes, a unit), at the
coordinates it gives."""

import argparse
import subprocess
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation.parity.workbench import candidate, official
from larmorx_validation.parity.workbench_files import ball, nifti, surface


def drawn(rng: np.random.Generator) -> bytes:
    """A volume's header."""
    sizes = rng.uniform(0.3, 4, 3).tolist()
    units = int(rng.choice([0, 1, 2, 3]))
    shape = rng.integers(2, 90, 3).tolist()
    if rng.random() < 0.7:
        q = rng.normal(size=4)
        q /= np.sqrt((q**2).sum())
        if rng.random() < 0.2:
            q = np.array([0, *(q[1:] / np.sqrt((q[1:] ** 2).sum()) * rng.uniform(1, 1.004))])
        return nifti(shape, qform=(*q[1:], *rng.normal(size=3) * 90), qfac=float(rng.choice([-1, 1])), sizes=sizes, units=units, data=False)  # fmt: skip
    form = np.column_stack([rng.normal(size=(3, 3)) * 2, rng.normal(size=3) * 80])
    return nifti(shape, sform=form, sizes=sizes, units=units, data=False)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--volumes", type=int, default=200)
    args = parser.parse_args()
    found, larmorx = official(), candidate(clean_room=True)
    if found is None or larmorx is None:
        raise SystemExit("no official program, or no larmorx program")
    program, env = found
    rng = np.random.default_rng(12)
    points, triangles = ball(4)
    same = 0
    with tempfile.TemporaryDirectory() as folder:
        at = Path(folder)
        (at / "s.surf.gii").write_text(surface(points * 70, triangles))
        for _ in range(args.volumes):
            for name in "ab":
                (at / f"{name}.nii.gz").write_bytes(drawn(rng))
            affine = np.eye(4)
            affine[:3] += rng.normal(size=(3, 4)) * 0.3
            np.savetxt(at / "m.txt", affine, fmt="%.9f")
            both = []
            for argv in ([str(program)], larmorx):
                line = "-surface-apply-affine s.surf.gii m.txt o.surf.gii -flirt a.nii.gz b.nii.gz"
                subprocess.run([*argv, *line.split()], cwd=at, env=env, check=True, capture_output=True)  # fmt: skip
                both.append(nb.load(at / "o.surf.gii").agg_data("pointset"))
            same += np.array_equal(*both)
    print(f"{same} of {args.volumes} pairs of volumes: every coordinate the same")


if __name__ == "__main__":
    main()
