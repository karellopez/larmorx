# SPDX-License-Identifier: Apache-2.0
"""How Workbench takes a place in millimetres to voxels, bit for bit, worked out from the official program's
answers (README.md): ``-volume-to-surface-mapping -trilinear`` of volumes whose values are an index gives the
place's own number, exactly in the first cell. Variants of the elimination and of the product are compared."""

import itertools
import subprocess
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation.parity.workbench import official
from larmorx_validation.parity.workbench_files import surface
from larmorx_validation.parity.workbench_mapping_lines import volume

F, D = np.float32, np.float64


def inverse(m: np.ndarray, kind: str) -> np.ndarray:
    """An elimination with the largest of each column as the pivot. ``two``: downwards first, then upwards from the last
    column; ``one``: each column at once (Gauss and Jordan); ``-by``: rows multiplied by the pivot's reciprocal;
    ``double``: in double precision."""
    a = np.hstack([m, np.eye(4)]).astype(D if kind == "double" else F)
    for c in range(4):
        p = c + int(np.argmax(np.abs(a[c:, c])))
        a[[c, p]] = a[[p, c]]
        a[c] = a[c] * (a.dtype.type(1) / a[c, c]) if kind.endswith("-by") else a[c] / a[c, c]
        for r in range(4):
            if r > c or (r < c and not kind.startswith("two")):
                a[r] = a[r] - a[r, c] * a[c]
    if kind.startswith("two"):
        for c in (3, 2, 1):
            for r in range(c):
                a[r] = a[r] - a[r, c] * a[c]
    return a[:, 4:].astype(F)


def product(m: np.ndarray, p: np.ndarray, kind: str) -> np.ndarray:
    """The three rows of ``m`` times each point."""
    p = np.column_stack([p, np.ones(len(p), F)]).astype(F)
    t = m[:3, None, :] * p[None]
    if kind == "single":
        return ((t[..., 0] + t[..., 1]) + t[..., 2] + t[..., 3]).T
    if kind == "sums-double":
        return t.astype(D).sum(-1).astype(F).T
    if kind == "last-first":
        return ((t[..., 3] + t[..., 0]) + t[..., 1] + t[..., 2]).T
    return (m[:3, None, :].astype(D) * p[None].astype(D)).sum(-1).astype(F).T


INVERSES = ("two", "one", "two-by", "one-by", "double")
PRODUCTS = ("single", "sums-double", "last-first", "double")


def main() -> None:
    found = official()
    if found is None:
        raise SystemExit("no official program")
    program, env = found
    rng = np.random.default_rng(3)
    right = dict.fromkeys(itertools.product(INVERSES, PRODUCTS), 0)
    count = 0
    with tempfile.TemporaryDirectory() as folder:
        at = Path(folder)
        n = 6
        ramps = np.stack(np.meshgrid(*[np.arange(float(n))] * 3, indexing="ij"), -1)
        for _ in range(40):
            m = np.eye(4)
            m[:3] = np.column_stack([rng.normal(size=(3, 3)) * 2, rng.normal(size=3) * 80])
            m = m.astype(F)
            places = rng.random((3000, 3)) * 0.98 + 0.01
            points = (places @ m[:3, :3].T.astype(D) + m[:3, 3]).astype(F)
            (at / "v.nii").write_bytes(volume(ramps, form=m))
            (at / "s.surf.gii").write_text(surface(points, np.arange(3000).reshape(-1, 3)))
            line = "-volume-to-surface-mapping v.nii s.surf.gii o.func.gii -trilinear"
            subprocess.run([str(program), *line.split()], cwd=at, env=env, check=True, capture_output=True)  # fmt: skip
            got = np.column_stack(nb.load(at / "o.func.gii").agg_data())
            count += len(got)
            for i, p in right:
                mine = product(inverse(m, i), points, p)
                right[i, p] += int((mine[:, 0] == got[:, 0]).sum())
    for (i, p), n in sorted(right.items(), key=lambda x: -x[1]):
        print(f"{i:12} {p:12} {n / count:.4f}")


if __name__ == "__main__":
    main()
