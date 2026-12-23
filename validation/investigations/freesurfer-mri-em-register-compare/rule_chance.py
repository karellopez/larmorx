# SPDX-License-Identifier: Apache-2.0
"""How often a candidate passes the judging rule (the spec's section 6.3), from FreeSurfer's own runs.

The rule's displacement part: (1) pooled, the average over the twelve cells (six heads, two calls) of the
candidate's mean over its seven runs is at most FreeSurfer's own average plus a one-sided 99 % margin; (2) per
cell, that mean is at most the wide limit (FreeSurfer's average plus 3.8215 standard deviations, t(0.9995, 5)
sqrt(1/6 + 1/7)), or PLAN.md's row where that is wider. Both for the mean and for the 95th percentile.

FreeSurfer's six runs on changed inputs per cell (``band.json``) stand for a program as good as FreeSurfer: a
candidate's seven runs are drawn from the cell's six (with replacement), whole runs, and in a second model each
of FreeSurfer's six runs is left out in turn (its limits from the other five). Worse programs: every distance
multiplied, or a constant added.

    python -P rule_chance.py [--draws 100000] [--margin 1.6449]

The whole rule at once, and distances between two of FreeSurfer's runs: ``whole_chance.py``.
"""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
FLOOR = {"mean": 0.2, "p95": 0.5}
RUNS = 7
WIDE = 6.8688  # t(0.9995, 5)
Z = 2.3263  # the pooled average's margin, one-sided 99 % (95 %, 1.6449, until 2026-12-23): twelve cells, close to normal


def cells(path: Path = HERE / "band.json") -> dict[str, np.ndarray]:
    """Per cell the six runs' distances, rows (mean, p95)."""
    out = {}
    for head, calls in sorted(json.loads(path.read_text()).items()):
        for call in ("skull", "brain"):
            runs = [r for k, r in sorted(calls[call]["runs"].items()) if re.fullmatch(r"p\d+", k)]
            out[f"{head} {call}"] = np.array([[r[q] for r in runs] for q in FLOOR])
    return out


def limits(cs: dict[str, np.ndarray], z: float = Z) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """The pooled averages and limits (mean, p95) and the cells' wide limits (one row per cell)."""
    avg = np.array([v.mean(axis=1) for v in cs.values()])
    var = np.array([v.var(axis=1, ddof=1) for v in cs.values()])
    n = next(iter(cs.values())).shape[1]
    f = 1 / n + 1 / RUNS
    pooled = avg.mean(axis=0) + z * np.sqrt((var * f).sum(axis=0)) / len(cs)
    wide = np.maximum(avg + WIDE * np.sqrt(f * var), np.array(list(FLOOR.values())))
    return avg.mean(axis=0), pooled, wide


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--draws", type=int, default=100_000)
    ap.add_argument("--margin", type=float, default=Z)
    args = ap.parse_args()
    rng = np.random.default_rng(1)
    cs = cells()
    avg, pooled, wide = limits(cs, args.margin)
    print(
        f"FreeSurfer's own: average {avg[0]:.4f} / {avg[1]:.4f} mm, pooled limit {pooled[0]:.4f} / {pooled[1]:.4f} mm"
    )
    for (name, v), w in zip(cs.items(), wide, strict=True):
        print(f"  {name:28s} average {v[0].mean():.3f} / {v[1].mean():.3f}, largest {v[0].max():.3f} / {v[1].max():.3f}, "
              f"wide limit {w[0]:.3f} / {w[1]:.3f}")  # fmt: skip
    worse = [("as good as FreeSurfer", 1, 0), ("x1.25", 1.25, 0), ("x1.5", 1.5, 0), ("x2", 2, 0),
             ("x0.5", 0.5, 0), ("+0.5 / +1 mm", 1, 0.5), ("+1 / +2 mm", 1, 1.0)]  # fmt: skip
    for text, times, plus in worse:
        means = []
        for v in cs.values():
            i = rng.integers(0, v.shape[1], size=(args.draws, RUNS))
            means.append(times * v[:, i].mean(axis=2) + plus * np.array([[1.0], [2.0]]))
        m = np.array(means)  # cell, measure, draw
        a = (m.mean(axis=0) <= pooled[:, None]).all(axis=0)
        b = (m <= wide[:, :, None]).all(axis=(0, 1))
        print(
            f"{text:24s} pooled {a.mean():.3f}, every cell within its wide limit {b.mean():.3f}, both {(a & b).mean():.3f}"
        )
    n = next(iter(cs.values())).shape[1]
    ok = []
    for _ in range(min(args.draws, 20_000)):
        # one of FreeSurfer's runs per cell is left out: the limits come from the others, the "candidate" repeats it and
        # draws its other runs from all six
        out = rng.integers(0, n, size=len(cs))
        rest = {k: np.delete(v, o, axis=1) for (k, v), o in zip(cs.items(), out, strict=True)}
        _, p, w = limits(rest, args.margin)
        m = np.array([np.concatenate([v[:, [o]], v[:, rng.integers(0, n, RUNS - 1)]], axis=1).mean(axis=1)
                      for v, o in zip(cs.values(), out, strict=True)])  # fmt: skip
        ok.append(bool((m.mean(axis=0) <= p).all() and (m <= w).all()))
    print(f"one of FreeSurfer's runs left out per cell: both {np.mean(ok):.3f}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
