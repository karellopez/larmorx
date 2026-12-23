# SPDX-License-Identifier: Apache-2.0
"""How often a program exactly as good as FreeSurfer passes the whole judging rule (the spec's section 6.3).

``rule_chance.py`` asks it for the displacements alone and draws a candidate's distances from FreeSurfer's distances to
its recorded run. Here every item of the rule but the first is judged at once, and the distances are those the rule measures: a
candidate's run against FreeSurfer's **on the same input**, two programs that each may end in one maximum or another.

FreeSurfer's seven runs per head and call (the recorded input and ``p1`` to ``p6``) stand for the program: on each input
the candidate gives the result FreeSurfer gave on another of the seven inputs, taken at random, and is compared with
FreeSurfer's on this one. All measures of a run come from the same draw (displacement, criterion, the brain mask, the
normalised volume). Two sets of limits:

- ``fixed``: the limits as the rule writes them, or with other margins from the same data;
- ``procedure``: which of the seven runs is "the recorded one" is drawn too, and the limits are computed from that draw,
  so that they carry their own chance.

The labels (four chains of FreeSurfer's, two of the candidate's) are drawn from a normal distribution with the four
chains' means, deviations and correlation, independent of the rest.

    python -P whole_chance.py pairs --write     # every pair of FreeSurfer's runs measured: pairs.json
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
import emreg as em  # noqa: E402

PAIRS_FILE = HERE / "pairs.json"
RUNS = em.REALISATIONS  # recorded, p1 ... p6
CELLS = [(h, c) for h in em.HEADS for c in em.CALLS]
#: one-sided margins: the normal quantile for the pooled averages, Student's t (3 degrees of freedom) for the labels
MARGINS = {
    "95 %": (1.6449, 2.3534),
    "99 %, the labels' 95 % (the rule)": (2.3263, 2.3534),
    "99 %": (2.3263, 4.5407),
}
DISTANCES = ("mean", "p95")
AFTER = {"skull": ("dice", "volume_cm3"), "brain": ("mean_abs",)}


def pairs(args: argparse.Namespace) -> int:
    out: dict = {}
    known = json.loads(em.BAND_FILE.read_text())
    for head, call in CELLS:
        points, sizes = em.brain_points(head)
        lta = {r: em.read_lta(em.reference(head, call, r)[0]) for r in RUNS}
        n = em.NEXT[call]
        made = {}
        for r in RUNS:
            base = em.subject_mri(head) if r == "recorded" else em.work(head, r, f"next-{call}")
            made[r] = em.read_mgz(base / n["out"])[0]
        rows = {}
        for a, b in itertools.combinations(RUNS, 2):
            d = em.displacement(lta[a], lta[b], points, sizes)
            row = {q: d[q] for q in DISTANCES}
            x, y = made[a], made[b]
            if call == "skull":
                x, y = x != 0, y != 0
                row["dice"] = 2 * float((x & y).sum()) / float(x.sum() + y.sum())
                row["volume_cm3"] = abs(float(x.sum()) - float(y.sum())) / 1000
            else:
                brain = x != 0
                row["mean_abs"] = float(
                    np.abs(x[brain].astype(float) - y[brain].astype(float)).mean()
                )
            rows[f"{a} {b}"] = {k: float(f"{v:.6g}") for k, v in row.items()}
        criterion = {
            r: known[head][f"{call}_criterion"]["thinned"]
            if r == "recorded"
            else known[head][call]["runs"][r]["criterion"]
            for r in RUNS
        }
        out[f"{head} {call}"] = {"pairs": rows, "criterion": criterion}
        near = [v["mean"] for k, v in rows.items() if k.startswith("recorded")]
        rest = [v["mean"] for k, v in rows.items() if not k.startswith("recorded")]
        print(f"{head} {call}: mean displacement to the recorded run {np.mean(near):.3f} mm, between the changed runs "
              f"{np.mean(rest):.3f}", flush=True)  # fmt: skip
    if args.write:
        PAIRS_FILE.write_text(json.dumps(out, indent=1, sort_keys=True) + "\n")
    return 0


def table(data: dict, cell: str, name: str) -> np.ndarray:
    """A measure of every two of FreeSurfer's seven runs, both ways (the diagonal: a run with itself)."""
    m = np.full((7, 7), 1.0 if name == "dice" else 0.0)
    for i, j in itertools.combinations(range(7), 2):
        m[i, j] = m[j, i] = data[cell]["pairs"][f"{RUNS[i]} {RUNS[j]}"][name]
    return m


def chance(args: argparse.Namespace) -> int:
    data = json.loads(PAIRS_FILE.read_text())
    rng = np.random.default_rng(1)
    draws = args.draws
    cells = [f"{h} {c}" for h, c in CELLS]
    # the candidate's result on input k is FreeSurfer's on input other[k], another of the seven
    shift = rng.integers(1, 7, size=(draws, len(cells), 7))
    other = (np.arange(7) + shift) % 7
    centre = rng.integers(0, 7, size=(draws, len(cells)))  # "the recorded run" of the procedure

    measures, far = (
        {},
        {k: np.zeros(draws, bool) for k in ("fixed", "procedure")},
    )  # item 3: a pair far off
    for name in ("mean", "p95", "dice", "volume_cm3", "mean_abs"):
        where = [i for i, c in enumerate(cells) if name in DISTANCES or name in AFTER[c.split()[1]]]
        mine, avg, var, fixed_avg, fixed_var = [], [], [], [], []
        for i in where:
            m = table(data, cells[i], name)
            mine.append(m[np.arange(7), other[:, i]].mean(axis=1))
            six = np.array([np.delete(m[r], r) for r in range(7)])
            avg.append(six.mean(axis=1)[centre[:, i]])
            var.append(six.var(axis=1, ddof=1)[centre[:, i]])
            fixed_avg.append(six[0].mean())
            fixed_var.append(six[0].var(ddof=1))
            if name in DISTANCES:
                for kind, a, v in (
                    ("fixed", fixed_avg[-1], fixed_var[-1]),
                    ("procedure", avg[-1], var[-1]),
                ):
                    far[kind] |= mine[-1] > np.maximum(a + em.WIDE * np.sqrt(v), em.FLOOR[name])
        n = len(where)
        f = 1 / 6 + 1 / 7
        measures[name] = {
            "mine": np.mean(mine, axis=0),
            "procedure": (np.mean(avg, axis=0), np.sqrt(np.sum(var, axis=0) * f) / n),
            "fixed": (np.mean(fixed_avg), np.sqrt(np.sum(fixed_var) * f) / n),
        }
    gain = []
    for i, c in enumerate(cells):
        s = np.array([data[c]["criterion"][r] for r in RUNS])
        gain.append((s[other[:, i]] - s).mean(axis=1))
    gain = np.mean(gain, axis=0)

    chains = [em.label_run(h, v) for h, v in em.LABEL_CHAINS.items()]
    lab = np.array([[m["dice_mean"], m["agree"]] for m in chains])
    cov = np.cov(lab.T)
    theirs = rng.multivariate_normal(lab.mean(axis=0), cov, size=(draws, 4))
    two = rng.multivariate_normal(lab.mean(axis=0), cov, size=(draws, 2)).mean(axis=1)

    print("averages over the pairs of head and call: FreeSurfer's six to its recorded run, then what the rule measures "
          "for a program as good as FreeSurfer (each run against FreeSurfer's on the same input)")  # fmt: skip
    for name, q in measures.items():
        print(
            f"  {name:11s} {q['fixed'][0]:.4f}   {q['mine'].mean():.4f} (sd {q['mine'].std():.4f})"
        )
    print(f"  criterion   {gain.mean():+.4f} (sd {gain.std():.4f})")
    for text, (z, t) in MARGINS.items():
        for kind in ("fixed", "procedure"):
            ok = {}
            for name, q in measures.items():
                a, s = q[kind]
                ok[name] = q["mine"] >= a - z * s if name == "dice" else q["mine"] <= a + z * s
            ok["no pair far off"] = ~far[kind]
            ok["criterion"] = gain >= em.CRITERION
            g = t * np.sqrt(1 / 4 + 1 / 2)
            for i, name in enumerate(("labels: dice", "labels: agree")):
                low = (
                    lab[:, i].mean() - g * lab[:, i].std(ddof=1)
                    if kind == "fixed"
                    else theirs[..., i].mean(axis=1) - g * theirs[..., i].std(axis=1, ddof=1)
                )
                ok[name] = two[:, i] >= low
            if kind == "fixed":
                print(f"\nmargins {text}: limits "
                      + ", ".join(f"{n} {q[kind][0] + (-1 if n == 'dice' else 1) * z * q[kind][1]:.5f}" for n, q in measures.items())
                      + ", labels " + ", ".join(f"{lab[:, i].mean() - g * lab[:, i].std(ddof=1):.5f}" for i in (0, 1)))  # fmt: skip
            whole = np.all(list(ok.values()), axis=0)
            print(f"  {kind:9s} whole rule {whole.mean():.3f}; one by one: "
                  + ", ".join(f"{n} {v.mean():.3f}" for n, v in ok.items()))  # fmt: skip
        worse = []
        for factor in (1.1, 1.25, 1.5, 2.0):
            keep = np.ones(draws, bool)
            for name, q in measures.items():
                a, s = q["fixed"]
                x = 1 - factor * (1 - q["mine"]) if name == "dice" else factor * q["mine"]
                keep &= x >= a - z * s if name == "dice" else x <= a + z * s
            worse.append(f"{factor:g} times {keep.mean():.3f}")
        print(
            "  every distance from FreeSurfer multiplied, the pooled limits as set: "
            + ", ".join(worse)
        )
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
