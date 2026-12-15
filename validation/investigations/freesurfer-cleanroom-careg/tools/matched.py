# SPDX-License-Identifier: Apache-2.0
"""A candidate's four trial runs measured against FreeSurfer's run on the SAME inputs (relay 31, a diagnostic beside
the spec's §6.3 rule, which measures every run against FreeSurfer's recorded run): the run on the recorded inputs
against FreeSurfer's recorded morph and labels, the run on the perturbed `p<k>` against FreeSurfer's band run `p<k>`
(its morph and its `mri_ca_label` labels). The means over the four runs against the same limits as the rule (the
band's largest displacements, its smallest Dice per structure, PLAN.md's floors). Then all 16 pairs of a candidate
run and a FreeSurfer run (mean displacement in the brain) against FreeSurfer's own 6 pairs.

    python -P matched.py --tag r31a [--heads ds000005-sub-01,...]

It reads only the open tool's files (compare.py's readers and measures) and the recorded outputs.
"""

import argparse
import itertools
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare

SEEDS = ("p1", "p2", "p3")


def morph_of(head: str, variant: str) -> Path:
    if variant == "ref":
        return compare.subject_mri(head) / "transforms" / "talairach.m3z"
    return compare.work(head, variant) / "mri" / "transforms" / "talairach.m3z"


def labels_of(head: str, variant: str) -> Path:
    return compare.work(head, variant) / "label" / "mri" / "aseg.auto_noCCseg.mgz"


def dist(pos: dict, sizes: np.ndarray, u: str, v: str) -> float:
    return float(np.linalg.norm((pos[u] - pos[v]) * sizes, axis=-1).mean())


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--tag", required=True)
    ap.add_argument("--heads", default=",".join(compare.TRIAL_HEADS))
    a = ap.parse_args()
    for head in a.heads.split(","):
        mask, sizes, _ = compare.read_mgz(compare.subject_mri(head) / "brainmask.mgz")
        b = compare.head_band(head)
        lim_mean = max(compare.FLOOR["disp_mean_mm"], b["disp_mean_mm"] if b else 0.0)
        lim_p95 = max(compare.FLOOR["disp_p95_mm"], b["disp_p95_mm"] if b else 0.0)
        pairs = [("ref", f"cand-{a.tag}")] + [(s, f"cand-{a.tag}-{s}") for s in SEEDS]
        print(f"{head} (cand-{a.tag}, each run against FreeSurfer's on the same inputs):")
        means, p95s, dices = [], [], []
        for fs, cand in pairs:
            ref = compare.read_m3z(morph_of(head, fs))
            m = compare.morph_measures(ref, compare.read_m3z(morph_of(head, cand)), mask, sizes)
            lab = compare.label_measures(
                compare.read_mgz(labels_of(head, fs))[0], compare.read_mgz(labels_of(head, cand))[0]
            )
            means.append(m["brain"]["mean_mm"])
            p95s.append(m["brain"]["p95_mm"])
            dices.append(lab["dice"])
            print(f"  {cand} against {'recorded' if fs == 'ref' else fs}: mean {means[-1]:.4f} p95 "
                  f"{p95s[-1]:.4f} mm; agree {lab['agree']:.5f}")  # fmt: skip
        keys = sorted(set().union(*dices), key=int)
        dice = {k: float(np.mean([d.get(k, 1.0) for d in dices])) for k in keys}
        below = []
        for k, x in dice.items():
            lim = min(compare.FLOOR["dice"], b["dice"].get(k, 1.0) if b else 1.0)
            if x < lim:
                below.append(f"{k}: {x:.4f} < {lim:.4f}")
        mm, mp = float(np.mean(means)), float(np.mean(p95s))
        print(f"  mean of the 4: displacement mean {mm:.4f} mm (limit {lim_mean:.4f}) "
              f"{'ok' if mm <= lim_mean else 'OUTSIDE'}; p95 {mp:.4f} mm (limit {lim_p95:.4f}) "
              f"{'ok' if mp <= lim_p95 else 'OUTSIDE'}; structures below their limit {len(below)}"
              + (f" ({'; '.join(below)})" if below else ""))  # fmt: skip
        # all pairs: candidate x FreeSurfer against FreeSurfer x FreeSurfer (the brain as the reference gives it)
        ref = compare.read_m3z(morph_of(head, "ref"))
        idx = np.rint(ref["pos"]).astype(np.int64)
        inside = np.all((idx >= 0) & (idx < np.array(mask.shape)), axis=-1)
        brain = np.zeros(ref["pos"].shape[:-1], dtype=bool)
        sel = np.nonzero(inside)
        brain[sel] = mask[idx[sel][:, 0], idx[sel][:, 1], idx[sel][:, 2]] > 0
        fs_runs = ["ref", *SEEDS]
        pos = {v: compare.read_m3z(morph_of(head, v))["pos"][brain] for v in fs_runs}
        cands = [c for _, c in pairs]
        pos.update({c: compare.read_m3z(morph_of(head, c))["pos"][brain] for c in cands})

        cross = [dist(pos, sizes, c, f) for c in cands for f in fs_runs]
        own = [dist(pos, sizes, u, v) for u, v in itertools.combinations(fs_runs, 2)]
        print(f"  pairs: candidate x FreeSurfer {np.mean(cross):.4f} mm (16), FreeSurfer x FreeSurfer "
              f"{np.mean(own):.4f} mm (6)")  # fmt: skip
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
