# SPDX-License-Identifier: Apache-2.0
"""The mean signed displacement by side (relay 35, the left-sided difference): per run of a head, the candidate's
morph minus FreeSurfer's on the same inputs (voxels, x y z), averaged over the brain's nodes in the left and the
right half, and its lateral part (+ away from the midline); then FreeSurfer's band runs against its recorded run the
same way. A method error that treats the sides differently would show as a mean shift of one half.

    python -P side_shift.py --head ds000228-sub-pixar008 --tag r35b
"""

import argparse
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare as cmp


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--head", required=True)
    ap.add_argument("--tag", required=True)
    a = ap.parse_args()
    lab = cmp.read_mgz(cmp.reference_files(a.head)[1])[0]
    xl, xr = np.nonzero(lab == 2)[0].mean(), np.nonzero(lab == 41)[0].mean()
    mid, left_high = (xl + xr) / 2, xl > xr
    mask = cmp.read_mgz(cmp.subject_mri(a.head) / "brainmask.mgz")[0]
    pairs = [(cmp.cand_variant(a.tag, r), r) for r in cmp.REALISATIONS]
    pairs += [(f"p{k}", "recorded") for k in range(1, 7)]
    for variant, against in pairs:
        ref = cmp.read_m3z(cmp.reference_files(a.head, against)[0])
        run = cmp.read_m3z(cmp.work(a.head, variant) / "mri" / "transforms" / "talairach.m3z")
        idx = np.rint(ref["pos"]).astype(np.int64)
        inside = np.all((idx >= 0) & (idx < np.array(mask.shape)), axis=-1)
        brain = np.zeros(inside.shape, dtype=bool)
        sel = np.nonzero(inside)
        brain[sel] = mask[idx[sel][:, 0], idx[sel][:, 1], idx[sel][:, 2]] > 0
        on_left = (ref["pos"][..., 0] > mid) if left_high else (ref["pos"][..., 0] < mid)
        d = run["pos"] - ref["pos"]
        lateral = np.where(on_left, 1.0, -1.0) * (1.0 if left_high else -1.0)
        out = []
        for name, m in (("L", brain & on_left), ("R", brain & ~on_left)):
            v = d[m].mean(axis=0)
            lat = (d[m][:, 0] * lateral[m]).mean()
            out.append(f"{name} ({v[0]:+.3f}, {v[1]:+.3f}, {v[2]:+.3f}) lateral {lat:+.3f}")
        print(f"{variant:>14} against {against:>8}: " + "; ".join(out))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
