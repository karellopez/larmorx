# SPDX-License-Identifier: Apache-2.0
"""``specs/freesurfer-surfio.md`` §40's vertex normals in single precision, beside FreeSurfer's (README.md, "A normal of nothing but rounding").

    python -P remainder.py <first statistics.txt> <surface>

The text file holds a line ``N <vertex> at x y z n x y z`` for each vertex: FreeSurfer's places and normals.
"""

import sys
from pathlib import Path

import nibabel as nib
import numpy as np

F32 = np.float32


def unit(a: list) -> list:
    d = np.sqrt(F32(F32(F32(a[0] * a[0]) + F32(a[1] * a[1])) + F32(a[2] * a[2])))
    return [F32(q / d) for q in a] if d > 0 else a


def corner(p: np.ndarray, face: list[int], c: int) -> list:
    """The unit corner normal of ``face`` at its corner ``c``."""
    q, before, after = p[face[c]], p[face[c - 1]], p[face[(c + 1) % 3]]
    a = unit([F32(q[i] - before[i]) for i in range(3)])
    b = unit([F32(after[i] - q[i]) for i in range(3)])
    return unit(
        [
            F32(F32(a[1] * b[2]) - F32(b[1] * a[2])),
            F32(F32(b[0] * a[2]) - F32(a[0] * b[2])),
            F32(F32(a[0] * b[1]) - F32(b[0] * a[1])),
        ]
    )


def main() -> None:
    lines = Path(sys.argv[1]).read_text(encoding="utf-8").splitlines()
    rows = [w for w in map(str.split, lines) if w[0] == "N"]
    p, want = np.array([w[3:6] for w in rows], F32), np.array([w[7:10] for w in rows], F32)
    faces = nib.freesurfer.read_geometry(sys.argv[2])[1].tolist()
    sums = [[F32(0)] * 3 for _ in rows]
    for face in faces:
        for c, v in enumerate(face):
            sums[v] = [F32(s + m) for s, m in zip(sums[v], corner(p, face, c), strict=True)]
    off = [v for v, s in enumerate(sums) if unit(s) != want[v].tolist()]
    least = min(range(len(sums)), key=lambda v: float(np.linalg.norm(sums[v])))
    print(
        f"{len(off)} of {len(rows)} normals differ; the shortest sum is vertex {least}'s: {[float(x) for x in sums[least]]}"
    )


if __name__ == "__main__":
    main()
