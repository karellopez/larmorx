# SPDX-License-Identifier: Apache-2.0
"""Two morphs' displacement fields (`pos - orig` per node) compared (relay 32): over the nodes whose first morph's
position falls inside the brain mask, their mean lengths, their correlation, the second's best scale onto the first
and the mean difference; then the same per shell of signed distance from the mask's edge (voxels: negative outside),
which shows where two programs' steps differ (FreeSurfer's first steps against the candidate's with `first_steps.py`:
deep inside alike, apart at the mask's edge where the blurred input is nearly flat).

    python -P fields.py <first.m3z> <second.m3z> <brainmask.mgz>

It reads only the open tool's readers.
"""

import sys
from pathlib import Path

import numpy as np
from scipy import ndimage

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare

SHELLS = [(-200, -60), (-60, -30), (-30, -15), (-15, -6), (-6, 0), (0, 3), (3, 6), (6, 10), (10, 15), (15, 25),
          (25, 40), (40, 200)]  # fmt: skip


def line(x: np.ndarray, y: np.ndarray) -> str:
    n1 = np.linalg.norm(x, axis=1)
    n2 = np.linalg.norm(y, axis=1)
    k = (x * y).sum() / max((y * y).sum(), 1e-30)
    c = (x * y).sum() / max(np.sqrt((x * x).sum() * (y * y).sum()), 1e-30)
    r = np.linalg.norm(x - y, axis=1).mean()
    return f"n {len(x):>7} |d1| {n1.mean():.4f} |d2| {n2.mean():.4f} corr {c:.5f} scale {k:.4f} |d1-d2| {r:.4f}"


def main() -> int:
    a = compare.read_m3z(Path(sys.argv[1]))
    b = compare.read_m3z(Path(sys.argv[2]))
    mask, _, _ = compare.read_mgz(Path(sys.argv[3]))
    d1 = (a["pos"] - a["orig"]).reshape(-1, 3)
    d2 = (b["pos"] - b["orig"]).reshape(-1, 3)
    signed = ndimage.distance_transform_edt(mask > 0) - ndimage.distance_transform_edt(mask == 0)
    idx = np.clip(np.rint(a["pos"].reshape(-1, 3)).astype(np.int64), 0, np.array(mask.shape) - 1)
    depth = signed[idx[:, 0], idx[:, 1], idx[:, 2]]
    print("brain: " + line(d1[depth > 0], d2[depth > 0]))
    for lo, hi in SHELLS:
        m = (depth >= lo) & (depth < hi)
        if m.sum() >= 10:
            print(f"  signed depth {lo:>4}..{hi:<4} " + line(d1[m], d2[m]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
