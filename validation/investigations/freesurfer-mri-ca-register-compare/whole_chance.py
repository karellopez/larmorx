# SPDX-License-Identifier: Apache-2.0
"""The whole-trial rule of ``mri_ca_register`` (the spec's section 6.3 item 11) tried on FreeSurfer's own runs, each
against FreeSurfer's run **on another input**: a check of ``trial_rule.py``'s assumption.

``trial_rule.py`` draws a program exactly as good as FreeSurfer from the scatter of FreeSurfer's six changed runs
against its recorded run. The trial measures a candidate's run against FreeSurfer's on the same input, two runs that
each may lie anywhere in the spread. Here the seven runs of each head (recorded, ``p1`` to ``p6``) stand for both: on
each input the candidate gives what FreeSurfer gave on another of the seven, taken at random, and is measured against
FreeSurfer's on this one. No model, no program run; the rule changes nothing by it (its trials are judged).

    python -P whole_chance.py pairs --write    # every two of FreeSurfer's runs measured: pairs.json
    python -P whole_chance.py chance [--draws 20000]
"""

from __future__ import annotations

import argparse
import itertools
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import compare as cp  # noqa: E402

PAIRS_FILE = HERE / "pairs.json"
RUNS = cp.REALISATIONS


def pairs(args: argparse.Namespace) -> int:
    out: dict = json.loads(PAIRS_FILE.read_text()) if PAIRS_FILE.is_file() else {}
    for head in cp.TRIAL_HEADS:
        judged = cp.judged_structures(head)
        mask, sizes, _ = cp.read_mgz(cp.subject_mri(head) / "brainmask.mgz")
        labels, voxel = {}, 1.0
        for r in RUNS:
            labels[r], s, _ = cp.read_mgz(cp.reference_files(head, r)[1])
            voxel = float(np.prod(s))
        rows = {}
        for a in RUNS[:-1]:
            ref = cp.read_m3z(cp.reference_files(head, a)[0])
            for b in RUNS[RUNS.index(a) + 1 :]:
                brain = cp.morph_measures(
                    ref, cp.read_m3z(cp.reference_files(head, b)[0]), mask, sizes
                )["brain"]
                m = cp.label_measures(labels[a], labels[b], voxel)
                rows[f"{a} {b}"] = {
                    "mean": float(f"{brain['mean_mm']:.6g}"),
                    "p95": float(f"{brain['p95_mm']:.6g}"),
                    "dice": [round(m["dice"].get(k, 1.0), 5) for k in judged],
                    "volume": [m["volume_diff_mm3"].get(k, 0.0) for k in judged],
                }
        out[head] = {"judged": judged, "pairs": rows}
        near = [v["mean"] for k, v in rows.items() if k.startswith("recorded")]
        rest = [v["mean"] for k, v in rows.items() if not k.startswith("recorded")]
        print(f"{head}: mean displacement to the recorded run {np.mean(near):.3f} mm, between the changed runs "
              f"{np.mean(rest):.3f}", flush=True)  # fmt: skip
        if args.write:
            PAIRS_FILE.write_text(json.dumps(out, sort_keys=True).replace('}, "', '},\n "') + "\n")
    return 0


def tables(data: dict, head: str) -> dict[str, np.ndarray]:
    """Per measure a 7 x 7 table (the structures behind) of every two of FreeSurfer's runs."""
    n = len(data[head]["judged"])
    out = {"mean": np.zeros((7, 7)), "p95": np.zeros((7, 7)), "dice": np.ones((7, 7, n)), "volume": np.zeros((7, 7, n))}  # fmt: skip
    for i, j in itertools.combinations(range(7), 2):
        for k, v in data[head]["pairs"][f"{RUNS[i]} {RUNS[j]}"].items():
            out[k][i, j] = out[k][j, i] = v
    return out


def chance(args: argparse.Namespace) -> int:
    data = json.loads(PAIRS_FILE.read_text())
    rule = cp.WHOLE_RULE
    rng = np.random.default_rng(1)
    names = sorted({k for h in data.values() for k in h["judged"]}, key=int)
    f = cp.limit_factor(6)
    wide = cp.T_ONE_SIDED_9995_5 * float(np.sqrt(1 / 6 + 1 / 7))
    for kind in ("the limits as set", "the recorded run drawn too"):
        outside, beyond = np.zeros(args.draws, int), np.zeros(args.draws, bool)
        crowded, heads_of = np.zeros(args.draws, bool), np.zeros((args.draws, len(names)), int)
        count = []
        for head in data:
            t = tables(data, head)
            centre = (
                np.zeros(args.draws, int)
                if kind.startswith("the limits")
                else rng.integers(0, 7, args.draws)
            )
            six = np.array([np.delete(np.arange(7), c) for c in range(7)])
            mine = (np.arange(7) + rng.integers(1, 7, size=(args.draws, 7))) % 7
            bad = np.zeros(args.draws, bool)
            for q, floor in (("mean", cp.FLOOR["disp_mean_mm"]), ("p95", cp.FLOOR["disp_p95_mm"])):
                v = np.array([t[q][c][six[c]] for c in range(7)])
                avg, sd = v.mean(axis=1)[centre], v.std(axis=1, ddof=1)[centre]
                x = t[q][np.arange(7), mine].mean(axis=1)
                bad |= x > np.maximum(floor, avg + f * sd)
                beyond |= x > np.maximum(floor, avg + wide * sd)
            outside += bad
            dice = np.array([t["dice"][c][six[c]].min(axis=0) for c in range(7)])[centre]
            v = np.array([t["volume"][c][six[c]] for c in range(7)])
            vol = v.mean(axis=1)[centre] + f * v.std(axis=1, ddof=1)[centre]
            miss = t["dice"][np.arange(7), mine].mean(axis=1) < np.minimum(cp.FLOOR["dice"], dice)
            miss |= t["volume"][np.arange(7), mine].mean(axis=1) > vol + 1e-9
            crowded |= miss.sum(axis=1) > rule["misses_per_head"]
            count.append(miss.sum(axis=1).mean())
            heads_of[:, [names.index(k) for k in data[head]["judged"]]] += miss
        repeated = (heads_of >= rule["repeat_heads"]).any(axis=1)
        many = outside > rule["heads_outside_rule_b"]
        ok = ~(many | beyond | crowded | repeated)
        print(f"{kind}: the whole trial passes {ok.mean():.3f}; more than {rule['heads_outside_rule_b']} heads outside rule B "
              f"{many.mean():.3f}, a head outside the wide limit {beyond.mean():.3f}, more than {rule['misses_per_head']} "
              f"structures with a miss on a head {crowded.mean():.3f}, one with a miss on {rule['repeat_heads']} heads "
              f"{repeated.mean():.3f}; structures with a miss per head {np.mean(count):.2f}")  # fmt: skip
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("pairs")
    p.add_argument("--write", action="store_true")
    p.set_defaults(func=pairs)
    p = sub.add_parser("chance")
    p.add_argument("--draws", type=int, default=20_000)
    p.set_defaults(func=chance)
    args = ap.parse_args()
    return args.func(args)


if __name__ == "__main__":
    raise SystemExit(main())
