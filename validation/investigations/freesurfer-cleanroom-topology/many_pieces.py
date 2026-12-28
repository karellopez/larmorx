# SPDX-License-Identifier: Apache-2.0
"""``mris_extract_main_component`` on surfaces of more than 32,767 pieces (FS-1397): FreeSurfer's official program beside larmorx's clean room in
both modes. FreeSurfer needs about a minute for one of them, so the suite ``freesurfer-first-surface`` leaves them out.

    PYTHONPATH=python:validation/src scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-cleanroom-topology/many_pieces.py
"""

from __future__ import annotations

from collections import Counter
from pathlib import Path

import numpy as np
from larmorx_validation.parity import freesurfer_first_surface as suite
from larmorx_validation.parity.freesurfer_lines import compare_lines, folder

PROGRAM = "mris_extract_main_component"


def fill(where: Path) -> None:
    corner = np.array([[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]], float)
    faces = np.array([[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]])
    n = np.arange(32769)
    many = (corner[None] + n[:, None, None] / 8).reshape(-1, 3)
    eight = np.array([[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]], float)
    around = np.array([[0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4], [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5]])  # fmt: skip
    every = (faces[None] + 4 * n[:, None, None]).reshape(-1, 3)
    # 32,769 tetrahedra, then an octahedron: the largest piece comes after the last number FreeSurfer's marks hold
    suite.write_surface(where / "lh.many", np.concatenate([many, eight + 9]), np.concatenate([every, around + len(many)]).tolist())  # fmt: skip
    solid = np.ones((6, 6, 6), bool)
    at, cube = suite.boundary(solid)
    lone = np.arange(3 * 65700, dtype=float).reshape(-1, 3) / 64
    # a cube, then 65,700 vertices without a face: the marks come round to the cube's
    suite.write_surface(where / "lh.more", np.concatenate([at, lone]), cube)
    small = suite.boundary(np.ones((1, 1, 1), bool))
    suite.write_surface(where / "lh.later", *suite.join(small, (lone, []), (at, cube)))


def main() -> None:
    how: Counter[str] = Counter()
    with folder(fill) as at:
        wrong = compare_lines(PROGRAM, ["lh.many x", "lh.more x", "lh.later x"], at, how, mask=suite.mask)  # fmt: skip
    print(dict(how), *wrong, sep="\n")
    raise SystemExit(bool(wrong))


if __name__ == "__main__":
    main()
