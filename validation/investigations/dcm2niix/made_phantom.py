# SPDX-License-Identifier: Apache-2.0
"""A made phantom as a Philips scanner of release 11 exports it: coronal slices called transverse (DCM-109).

    python -P validation/investigations/dcm2niix/made_phantom.py FOLDER

Three dynamic scans of 32 coronal slices of 80 x 80 pixels, turned by 10 degrees. The phantom is a formula: a
large ellipsoid with a small one in front of it, a bar at its top, one ball at its left and two at its right,
so that any wrong turn shows. Every pixel holds the formula's value at the place its line tells.
"""

from __future__ import annotations

import random
import sys
from pathlib import Path

import numpy as np

sys.path.append(str(Path(__file__).resolve().parent))
import made_foreign

NAME = "phantom_coronal"


def phantom(at: np.ndarray) -> np.ndarray:
    """The phantom at ``at`` (..., 3): mm to the left, to the back, up."""
    x, y, z = np.moveaxis(at, -1, 0)

    def ball(x0: float, y0: float, z0: float, rx: float, ry: float, rz: float) -> np.ndarray:
        return ((x - x0) / rx) ** 2 + ((y - y0) / ry) ** 2 + ((z - z0) / rz) ** 2 < 1

    out = np.zeros(x.shape)
    out[ball(0, -92, -5, 9, 14, 12)] = 300  # in front
    out[ball(0, 0, 0, 70, 88, 75)] = 420
    out[ball(0, 0, 0, 63, 80, 68)] = 220
    out[ball(0, 45, -35, 30, 22, 18)] = 340  # low at the back
    out[ball(35, -15, 20, 13, 13, 13)] = 800  # left
    for up in (32, 0):  # right, twice
        out[ball(-34, -15, up, 9, 9, 9)] = 650
    out[(abs(x) < 6) & (abs(y) < 6) & (z > 30) & (z < 62)] = 950  # up
    return out


def scan() -> made_foreign.Scan:
    s = made_foreign.Scan(random.Random(11), True)
    s.version, s.v = "4.2", 4.2
    s.slices, s.dynamics, s.echoes, s.cardiac, s.labels = 32, 3, 1, 1, 1
    s.b_values, s.gradients, s.kinds, s.sequences = 1, 1, [0], [1]
    s.x, s.y, s.bits, s.orient, s.mm = 80, 80, 16, 3, [2.5, 2.5]
    s.angles, s.centre = [0.0, 0.0, 10.0], [-6.0, 4.0, 3.0]
    s.thick, s.gap, s.tr, s.te, s.down = 5.0, 0.5, 2000.0, 30.0, False
    s.changes = {"wrong orient"}
    return s


def write(folder: Path) -> Path:
    """The two files; the PAR file."""
    folder.mkdir(parents=True, exist_ok=True)
    s = scan()
    text, voxels, n = made_foreign.top(s, NAME), [], 0
    turn = s.turn()
    i, j = np.meshgrid(np.arange(s.x), np.arange(s.y))
    for dynamic in range(1, s.dynamics + 1):
        for k in range(s.slices):
            ap, fh, rl = s.position(k)
            at = np.array([rl, ap, fh]) + (
                (i - (s.x - 1) / 2)[..., None] * s.mm[0] * turn[:, 0]
                + (j - (s.y - 1) / 2)[..., None] * s.mm[1] * turn[:, 1]
            )
            values = phantom(at)
            values[values > 0] += 5 * (dynamic - 1)
            voxels.append(values.astype("<i2"))
            text += made_foreign.row(s, n, k, (0, 1, 1, 1, 1, 1, 1, dynamic), (0.0, 1.0, 1.0))
            n += 1
    par = folder / f"{NAME}.PAR"
    par.write_text(text + "\n# === END OF DATA DESCRIPTION FILE ====\n", encoding="utf-8")
    (folder / f"{NAME}.REC").write_bytes(np.stack(voxels).tobytes())
    return par


if __name__ == "__main__":
    print(write(Path(sys.argv[1])))
