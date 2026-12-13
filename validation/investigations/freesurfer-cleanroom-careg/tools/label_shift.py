# SPDX-License-Identifier: Apache-2.0
"""The mean displacement vector (voxels, x y z) of a morph's nodes of given labels against FreeSurfer's reference,
for the current positions and the file's original positions (the start of the last level), per variant.

    python -P label_shift.py --head ds000005-sub-01 --variants p1,cand-r28a --labels 10,49,17,53
"""

import argparse
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--head", required=True)
    ap.add_argument("--variants", required=True)
    ap.add_argument("--labels", required=True)
    a = ap.parse_args()
    ref = compare.read_m3z(compare.subject_mri(a.head) / "transforms" / "talairach.m3z")
    lab = np.frombuffer(ref["tags"][12], dtype=">i4").reshape(ref["dims"])
    for v in a.variants.split(","):
        path = (
            Path(v)
            if "/" in v
            else compare.work(a.head, v) / "mri" / "transforms" / "talairach.m3z"
        )
        m = compare.read_m3z(path)
        for lb in (int(x) for x in a.labels.split(",")):
            sel = lab == lb
            dp = (m["pos"] - ref["pos"])[sel].mean(axis=0)
            do = (m["orig"] - ref["orig"])[sel].mean(axis=0)
            print(
                f"{Path(v).name[-14:]:14s} label {lb:3d} nodes {int(sel.sum()):6d} pos {dp[0]:+.3f} {dp[1]:+.3f} {dp[2]:+.3f}"
                f"  orig {do[0]:+.3f} {do[1]:+.3f} {do[2]:+.3f}"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
