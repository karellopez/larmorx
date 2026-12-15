# SPDX-License-Identifier: Apache-2.0
"""The distances between every pair of a head's morphs (relay 31): FreeSurfer's recorded morph (`ref`), its band runs
(`p1`..`p3`) and candidate runs (work folders or morph paths), the mean and 95th-percentile displacement difference in
the brain (the brain as compare.py's measures take it: FreeSurfer's reference positions inside its brain mask). It
separates a candidate's own spread (its runs against each other) from its offset to FreeSurfer's runs, which the
spec's §6.3 rule (the mean of four runs against FreeSurfer's recorded morph) sums.

    python -P pairs.py --head ds000005-sub-01 --variants p1,p2,p3,cand-r31a,cand-r31a-p1 [--p95]

It reads only the open tool's files (compare.py's readers) and the recorded outputs.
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
    ap.add_argument("--p95", action="store_true", help="the 95th percentiles instead of the means")
    a = ap.parse_args()
    mri = compare.subject_mri(a.head)
    ref = compare.read_m3z(mri / "transforms" / "talairach.m3z")
    mask, sizes, _ = compare.read_mgz(mri / "brainmask.mgz")
    idx = np.rint(ref["pos"]).astype(np.int64)
    inside = np.all((idx >= 0) & (idx < np.array(mask.shape)), axis=-1)
    brain = np.zeros(ref["pos"].shape[:-1], dtype=bool)
    sel = np.nonzero(inside)
    brain[sel] = mask[idx[sel][:, 0], idx[sel][:, 1], idx[sel][:, 2]] > 0
    names = ["ref", *a.variants.split(",")]
    pos = {}
    for v in names:
        if v == "ref":
            pos[v] = ref["pos"][brain]
            continue
        path = (
            Path(v)
            if "/" in v
            else compare.work(a.head, v) / "mri" / "transforms" / "talairach.m3z"
        )
        pos[v] = compare.read_m3z(path)["pos"][brain]
    short = [Path(v).name[-12:] if "/" in v else v[-12:] for v in names]
    what = "95th percentile" if a.p95 else "mean"
    print(f"{a.head}: {what} displacement difference in the brain (mm), {int(brain.sum())} nodes")
    print(" " * 13 + " ".join(f"{s:>12}" for s in short))
    for i, u in enumerate(names):
        row = []
        for j, v in enumerate(names):
            if j <= i:
                row.append(" " * 12)
                continue
            d = np.linalg.norm((pos[u] - pos[v]) * sizes, axis=-1)
            row.append(f"{(np.percentile(d, 95) if a.p95 else d.mean()):12.3f}")
        print(f"{short[i]:>12} " + " ".join(row))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
