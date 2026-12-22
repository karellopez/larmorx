# SPDX-License-Identifier: Apache-2.0
"""compare_mgz.py <a.mgz> <b.mgz>: exit 0 when both volumes exist and have the same voxels (bit
for bit, with their type), shape and voxel-to-RAS matrix; else the differences on standard output
and exit 1. Run with the workspace's Python (`python -I`)."""

import sys

import nibabel as nb
import numpy as np


def main() -> int:
    a, b = sys.argv[1], sys.argv[2]
    try:
        x, y = nb.load(a), nb.load(b)
    except Exception as e:  # noqa: BLE001 (a missing or unreadable file is the answer)
        print(f"cannot read: {e}")
        return 1
    xa, ya = np.asarray(x.dataobj), np.asarray(y.dataobj)
    bad = []
    if xa.dtype != ya.dtype or xa.shape != ya.shape:
        bad.append(f"type/shape {xa.dtype}{xa.shape} vs {ya.dtype}{ya.shape}")
    elif xa.tobytes() != ya.tobytes():
        n = int(np.count_nonzero(xa != ya))
        bad.append(f"{n} voxels differ")
    if not np.array_equal(x.affine, y.affine):
        bad.append("voxel-to-RAS differs")
    for line in bad:
        print(line)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
