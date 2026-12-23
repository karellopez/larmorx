# SPDX-License-Identifier: Apache-2.0
"""A T1w image with some voxels one unit up or down: FreeSurfer's own spread.

    python -P nudge.py <T1w> <out.nii.gz> [--share 0.01] [--seed 1]

``--share`` of the voxels that are not 0 change by +1 or -1 of the image's own whole numbers (the
scanner's), far below its noise. A whole recon-all of the nudged image, compared with the
unchanged one's (distance.py), says how far FreeSurfer's results move by themselves.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

import nibabel as nib
import numpy as np


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("t1w", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--share", type=float, default=0.01)
    p.add_argument("--seed", type=int, default=1)
    a = p.parse_args()
    img = nib.load(a.t1w)
    raw = np.array(img.dataobj.get_unscaled())
    if raw.dtype.kind not in "iu":
        print(f"{a.t1w}: {raw.dtype}: not whole numbers")
        return 1
    rng = np.random.default_rng(a.seed)
    low, high = np.iinfo(raw.dtype).min, np.iinfo(raw.dtype).max
    inside = np.flatnonzero((raw.ravel() != 0) & (raw.ravel() > low) & (raw.ravel() < high))
    chosen = rng.choice(inside, size=max(1, round(a.share * inside.size)), replace=False)
    raw.ravel()[chosen] += rng.choice(np.array([-1, 1]), size=chosen.size).astype(raw.dtype)
    head = img.header.copy()
    out = type(img)(raw, None, head)
    out.header.set_slope_inter(*img.header.get_slope_inter())
    a.out.parent.mkdir(parents=True, exist_ok=True)
    nib.save(out, a.out)
    again = nib.load(a.out)
    same = np.array_equal(np.array(again.dataobj.get_unscaled()), raw)
    print(f"{a.out}: {chosen.size} of {raw.size} voxels moved by one unit; read back: {same}")
    return 0 if same and np.array_equal(again.affine, img.affine) else 1


if __name__ == "__main__":
    sys.exit(main())
