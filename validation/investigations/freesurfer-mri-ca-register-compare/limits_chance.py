# SPDX-License-Identifier: Apache-2.0
"""How often a candidate exactly as good as FreeSurfer passes the trial's displacement limits.

The spec's §6.3 item 5 (the user's decision of 2026-12-16): per head and measure (the brain's mean and 95th
percentile displacement) the limit is the average of FreeSurfer's six perturbed runs plus t(0.95, 5) x sd / sqrt 6
(t = 2.0150, sd with divisor 5), and the candidate passes when its mean over seven runs is at most that limit.
Draws of one normal spread stand for a candidate as good as FreeSurfer (its seven runs scatter like FreeSurfer's
six). The two measures are drawn with their correlation over FreeSurfer's band runs (``band.json``, each head's six
values centred and scaled). It prints the probability of passing one measure (the exact value: Student's t with
5 degrees of freedom), both together, and, for comparison, the rule until 2026-12-16 (the mean of seven at most
the largest of six). No FreeSurfer program is run.

    python -P limits_chance.py [--draws 2000000] [--seed 20261216]
"""

from __future__ import annotations

import argparse
import json
from math import sqrt
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
T = 2.0150  # t(0.95, 5): compare.py's T_ONE_SIDED_95[5]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--draws", type=int, default=2_000_000)
    ap.add_argument("--seed", type=int, default=20261216)
    a = ap.parse_args()
    rng = np.random.default_rng(a.seed)
    x = rng.standard_normal((a.draws, 13))
    fs, cand = x[:, :6], x[:, 6:]
    lim = fs.mean(1) + T * fs.std(1, ddof=1) / sqrt(6)
    one = float((cand.mean(1) <= lim).mean())
    ratio = T / sqrt(6) / sqrt(1 / 7 + 1 / 6)
    print(f"one measure: P = {one:.4f} (exact: Student's t, 5 degrees of freedom, at {ratio:.4f})")
    zs: list[list[float]] = [[], []]
    for per in json.loads((HERE / "band.json").read_text())["heads"].values():
        runs = [
            per["variants"][k] for k in ("p1", "p2", "p3", "p4", "p5", "p6") if k in per["variants"]
        ]
        if len(runs) < 2:
            continue
        for i, q in enumerate(("mean_mm", "p95_mm")):
            v = np.array([r["morph"]["brain"][q] for r in runs])
            zs[i] += list((v - v.mean()) / v.std(ddof=1))
    r = float(np.corrcoef(zs[0], zs[1])[0, 1])
    y = r * x + sqrt(1 - r * r) * rng.standard_normal((a.draws, 13))
    lim2 = y[:, :6].mean(1) + T * y[:, :6].std(1, ddof=1) / sqrt(6)
    both = float(((cand.mean(1) <= lim) & (y[:, 6:].mean(1) <= lim2)).mean())
    print(f"both measures (correlation {r:.3f} over {len(zs[0])} band runs): P = {both:.4f}")
    print(
        f"the rule until 2026-12-16 (mean of seven <= largest of six): P = {(cand.mean(1) <= fs.max(1)).mean():.4f}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
