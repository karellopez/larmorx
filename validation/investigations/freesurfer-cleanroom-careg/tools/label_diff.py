# SPDX-License-Identifier: Apache-2.0
"""Where a candidate's labels differ from FreeSurfer's for one structure (relay 35, the left-sided misses): the
voxels where one of the two labellings (``mri_ca_label`` on the candidate's morph and on FreeSurfer's, the same
inputs) holds the structure and the other does not, grouped into 26-connected pieces; for the largest pieces their
size, centre and extent (voxels, x y z), what each side labelled them, and the two morphs there: the mean
displacement (voxels) of the nodes whose FreeSurfer positions fall in the piece, candidate minus FreeSurfer.

    python -P label_diff.py --head ds000228-sub-pixar008 --tag r33b --realisation recorded --label 2 [--top 5]
"""

import argparse
import sys
from collections import Counter
from pathlib import Path

import numpy as np
from scipy import ndimage

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--head", required=True)
    ap.add_argument("--tag", required=True)
    ap.add_argument("--realisation", default="recorded")
    ap.add_argument("--label", type=int, required=True)
    ap.add_argument("--top", type=int, default=5)
    a = ap.parse_args()
    ref_morph, ref_aseg, _ = compare.reference_files(a.head, a.realisation)
    var = compare.work(a.head, compare.cand_variant(a.tag, a.realisation))
    fs = compare.read_mgz(ref_aseg)[0]
    cd = compare.read_mgz(var / "label" / "mri" / "aseg.auto_noCCseg.mgz")[0]
    m_fs = compare.read_m3z(ref_morph)
    m_cd = compare.read_m3z(var / "mri" / "transforms" / "talairach.m3z")
    lab = a.label
    gain = (cd == lab) & (fs != lab)
    loss = (fs == lab) & (cd != lab)
    print(f"{a.head} {a.realisation} label {lab}: candidate {int((cd == lab).sum())}, FreeSurfer "
          f"{int((fs == lab).sum())}; candidate only {int(gain.sum())}, FreeSurfer only {int(loss.sum())}")  # fmt: skip
    pos = m_fs["pos"]
    d = m_cd["pos"] - m_fs["pos"]
    idx = np.rint(pos).astype(np.int64)
    ok = np.all((idx >= 0) & (idx < np.array(fs.shape)), axis=-1)
    for name, mask in (("candidate only", gain), ("FreeSurfer only", loss)):
        comp, n = ndimage.label(mask, structure=np.ones((3, 3, 3)))
        if n == 0:
            continue
        sizes = np.bincount(comp.ravel())[1:]
        order = np.argsort(-sizes)[: a.top]
        print(f" {name}: {n} pieces; largest {', '.join(str(int(sizes[i])) for i in order)}")
        for i in order:
            sel = comp == i + 1
            xyz = np.array(np.nonzero(sel))
            c = xyz.mean(axis=1)
            lo, hi = xyz.min(axis=1), xyz.max(axis=1)
            other = Counter(
                (fs[sel] if name == "candidate only" else cd[sel]).tolist()
            ).most_common(3)
            nodes = np.zeros(ok.shape, dtype=bool)
            w = np.nonzero(ok)
            nodes[w] = sel[idx[w][:, 0], idx[w][:, 1], idx[w][:, 2]]
            dm = d[nodes].mean(axis=0) if nodes.any() else np.zeros(3)
            dn = np.linalg.norm(d[nodes], axis=-1).mean() if nodes.any() else 0.0
            print(f"  {int(sizes[i])} voxels at ({c[0]:.1f}, {c[1]:.1f}, {c[2]:.1f}), x {lo[0]}-{hi[0]} y "
                  f"{lo[1]}-{hi[1]} z {lo[2]}-{hi[2]}; the other side's labels {other}; {int(nodes.sum())} nodes, "
                  f"mean displacement ({dm[0]:+.2f}, {dm[1]:+.2f}, {dm[2]:+.2f}), mean length {dn:.2f}")  # fmt: skip
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
