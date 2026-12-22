# SPDX-License-Identifier: Apache-2.0
"""How often a candidate passes the PROPOSED judging rule (the spec's §6.3), from FreeSurfer's own runs.

FreeSurfer's six runs on changed inputs per head and call (``band.json``) stand for a program as good as
FreeSurfer: a candidate's seven runs are drawn from the same six distances (two ways: from the six themselves,
and from a smooth distribution with their average and spread), and the rule is applied to them. A worse
program: every distance multiplied, or a constant added.

    python -P rule_chance.py [--draws 100000]
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
FLOOR = {"mean": 0.2, "p95": 0.5}
RUNS = 7


def cells() -> list[tuple[str, dict]]:
    band = json.loads((HERE / "band.json").read_text())
    out = []
    for head, calls in sorted(band.items()):
        for call in ("skull", "brain"):
            runs = [r for k, r in sorted(calls[call]["runs"].items()) if k[0] == "p" and k[1:].isdigit()]
            out.append((f"{head} {call}", {q: np.array([r[q] for r in runs]) for q in FLOOR}))
    return out


def limits(values: np.ndarray, floor: float) -> tuple[float, float]:
    """The cell's limit (rule B: average + t(0.95, 5) sqrt(1/6 + 1/7) sd, or the floor) and its wide limit
    (the same with t(0.9995, 5), or the floor)."""
    avg, sd = values.mean(), values.std(ddof=1)
    f = np.sqrt(1 / len(values) + 1 / RUNS)
    return max(floor, avg + 2.0150 * f * sd), max(floor, avg + 6.8688 * f * sd)


def draw(values: np.ndarray, model: str, n: int, rng: np.random.Generator) -> np.ndarray:
    """``n`` candidates' means over their seven runs."""
    if model == "resampled":
        return values[rng.integers(0, len(values), size=(n, RUNS))].mean(axis=1)
    # a gamma distribution with the values' average and spread (never below 0)
    avg, sd = values.mean(), max(values.std(ddof=1), 1e-9)
    shape = (avg / sd) ** 2
    return rng.gamma(shape, avg / shape, size=(n, RUNS)).mean(axis=1)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--draws", type=int, default=100_000)
    args = ap.parse_args()
    rng = np.random.default_rng(1)
    cs = cells()
    for name, c in cs:
        (a, b), (d, e) = (limits(c[q], FLOOR[q]) for q in ("mean", "p95"))
        print(f"{name}: mean {c['mean'].mean():.3f} limit {a:.3f} wide {b:.3f}; p95 {c['p95'].mean():.3f} limit "
              f"{d:.3f} wide {e:.3f} mm")  # fmt: skip
    for model in ("resampled", "gamma"):
        for text, times, plus in (("as good as FreeSurfer", 1.0, 0.0), ("x1.25", 1.25, 0.0), ("x1.5", 1.5, 0.0),
                                  ("x2", 2.0, 0.0), ("+0.5 mm", 1.0, 0.5), ("+1 mm", 1.0, 1.0)):  # fmt: skip
            outside = np.zeros(args.draws, dtype=int)
            wide = np.zeros(args.draws, dtype=bool)
            total = np.zeros(args.draws)
            for _, c in cs:
                miss = np.zeros(args.draws, dtype=bool)
                # one draw for both measures: a run far away on average is far away at its 95th percentile
                ratio = c["p95"].mean() / c["mean"].mean()
                m = times * draw(c["mean"], model, args.draws, rng) + plus
                for q, v in (("mean", m), ("p95", m * ratio)):
                    lo, hi = limits(c[q], FLOOR[q])
                    miss |= v > lo
                    wide |= v > hi
                outside += miss
                total += m
            pooled = total / len(cs) / np.mean([c["mean"].mean() for _, c in cs])
            row = ", ".join(f"at most {k} outside {np.mean((outside <= k) & ~wide):.3f}" for k in range(4))
            print(f"{model} {text}: {row}; pooled ratio 95 % below {np.quantile(pooled, 0.95):.3f}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
