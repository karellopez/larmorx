# SPDX-License-Identifier: Apache-2.0
"""A T1w image with some voxels one intensity unit up or down: FreeSurfer's own spread.

    python -P nudge.py <T1w> <out.nii.gz> [--share 0.01] [--seed 1]

``--share`` of the voxels that are not 0 change by +1 or -1 (an image stored with a scale: by the
whole number of stored steps nearest to 1, at least one step), far below the scanner's noise. A
whole recon-all of the nudged image, compared with the unchanged one's (distance.py), says how far
FreeSurfer's results move by themselves. The file written is read again, and the values a program
reads from it are compared with the given image's: anything but the wanted change is an error.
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
    given = np.asarray(img.dataobj.get_unscaled())
    if given.dtype.kind not in "iu":
        print(f"{a.t1w}: {given.dtype}: not whole numbers")
        return 1
    # one row of numbers of its own: the image's array is in Fortran's order, whose ravel() is a copy
    raw = given.ravel(order="F").copy()
    slope, inter = float(img.dataobj.slope), float(img.dataobj.inter)
    step = max(1, round(1 / abs(slope)))
    rng = np.random.default_rng(a.seed)
    low, high = np.iinfo(raw.dtype).min, np.iinfo(raw.dtype).max
    inside = np.flatnonzero((raw != 0) & (raw >= low + step) & (raw <= high - step))
    chosen = rng.choice(inside, size=max(1, round(a.share * inside.size)), replace=False)
    raw[chosen] += rng.choice(np.array([-step, step]), size=chosen.size).astype(raw.dtype)
    raw = raw.reshape(given.shape, order="F")
    head = img.header.copy()
    out = type(img)(raw, None, head)
    # nibabel keeps the scale beside the header, which says nothing of it
    out.header.set_slope_inter(slope, inter)
    a.out.parent.mkdir(parents=True, exist_ok=True)
    nib.save(out, a.out)
    again = nib.load(a.out)
    before, after = np.asarray(img.dataobj, np.float64), np.asarray(again.dataobj, np.float64)
    size = np.abs(after - before)
    moved = size > abs(slope) / 2
    wanted = step * abs(slope)
    good = (
        int(np.count_nonzero(moved)) == chosen.size
        and bool(np.allclose(size[moved], wanted, rtol=1e-3))
        and float(size[~moved].max(initial=0)) < 1e-3 * abs(slope)
        and np.array_equal(again.affine, img.affine)
    )
    print(
        f"{a.out}: {np.count_nonzero(moved)} of {raw.size} values differ from the image given, by "
        f"{size[moved].min():.6g} to {size[moved].max():.6g} (its values: {before.min():.6g} to "
        f"{before.max():.6g})"
    )
    if not good:
        print(f"WRONG: {chosen.size} values should differ, by {wanted:.6g}, and no other")
    return 0 if good else 1


if __name__ == "__main__":
    sys.exit(main())
