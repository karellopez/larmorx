# SPDX-License-Identifier: Apache-2.0
"""Where a morph differs from FreeSurfer's reference: the displacement difference (mm) per node label, in the
brain, for runs of the open tool's work folders (the band's p1..p3 and candidates), side by side.

    python -P by_label.py --head ds000005-sub-01 --variants p1,p2,p3,cand-r28a [--top 20]

(a variant holding a "/" is a morph file's path).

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
    ap.add_argument("--top", type=int, default=20)
    ap.add_argument("--labels", default="", help="these labels only, in this order")
    a = ap.parse_args()
    mri = compare.subject_mri(a.head)
    ref = compare.read_m3z(mri / "transforms" / "talairach.m3z")
    mask, sizes, _ = compare.read_mgz(mri / "brainmask.mgz")
    lab = np.frombuffer(ref["tags"][12], dtype=">i4").reshape(ref["dims"])
    idx = np.rint(ref["pos"]).astype(np.int64)
    inside = np.all((idx >= 0) & (idx < np.array(mask.shape)), axis=-1)
    brain = np.zeros(lab.shape, dtype=bool)
    sel = np.nonzero(inside)
    brain[sel] = mask[idx[sel][:, 0], idx[sel][:, 1], idx[sel][:, 2]] > 0
    names = a.variants.split(",")
    short = [Path(v).name if "/" in v else v for v in names]
    dists = {}
    for v in names:
        path = (
            Path(v)
            if "/" in v
            else compare.work(a.head, v) / "mri" / "transforms" / "talairach.m3z"
        )
        m = compare.read_m3z(path)
        dists[v] = np.linalg.norm((m["pos"] - ref["pos"]) * sizes, axis=-1)
    labels, counts = np.unique(lab[brain], return_counts=True)
    rows = []
    for lab_, c in zip(labels, counts, strict=True):
        m = brain & (lab == lab_)
        rows.append((int(lab_), int(c), [float(dists[v][m].mean()) for v in names]))
    rows.sort(key=lambda r: -r[1] * (r[2][-1] - max(r[2][:-1] or [0.0])))
    print("label nodes " + " ".join(f"{v[-10:]:>10}" for v in short) + "   (mean mm in the brain)")
    print(
        "  all "
        + f"{int(brain.sum()):6d} "
        + " ".join(f"{float(dists[v][brain].mean()):10.3f}" for v in names)
    )
    print(
        "  p95 "
        + f"{int(brain.sum()):6d} "
        + " ".join(f"{float(np.percentile(dists[v][brain], 95)):10.3f}" for v in names)
    )
    if a.labels:
        want = [int(x) for x in a.labels.split(",")]
        rows = sorted((r for r in rows if r[0] in want), key=lambda r: want.index(r[0]))
    for lb, c, ms in rows[: a.top]:
        print(f"{lb:5d} {c:6d} " + " ".join(f"{x:10.3f}" for x in ms))
    # where along the row axis (y) the last variant's differences lie for the worst label
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
