# SPDX-License-Identifier: Apache-2.0
"""Does a trial lean to one side of the brain, or does the yardstick? (relay 39)

The open tool's limits for a head's volumes come from ONE set of six FreeSurfer runs (`p1` to `p6` against the recorded
run, `band.json`), and every trial is judged by the same limits: two trials that miss more left structures than right
are independent runs, but not independent evidence if FreeSurfer itself misses more on the left by these limits. So
this tool judges FreeSurfer by them in the same way:

1. the limits of left and right homologues beside each other;
2. FreeSurfer's runs against each other as one-run candidates: the pairs of its runs (recorded, `p1` to `p6`, `aff1`,
   `aff2`) that do not make the band (30 of 36), the volume checks missed by side; the same with each run in turn as the
   reference, the limits made from the other six against it (every choice of the yardstick);
3. FreeSurfer as a whole trial: per head each of the trial's seven reference runs against another FreeSurfer run drawn
   for it, their mean absolute difference per structure against the trial's limits, the misses by side: how often
   FreeSurfer leans as far to the left as a trial does (beside it, seven of those 30 pairs drawn freely). Its nine runs are
   taken as all there is, so a rare lean here is only a hint: 4b is the test;
4. trials (json files of `compare.py trial`): the misses by side of whole trials and of single runs, the left-right
   difference of a run's misses with its sign-flip probability over runs and over heads, the spread of the candidate's
   own volumes by side against FreeSurfer's, and the SIGNED mean differences of the volumes by side (a method error on one
   side would show there on every head); 4b: the chance of the trials' lean when all runs are shuffled together.

    python -P lean.py [<trial.json> ...] [--draws 20000]

It reads only `band.json` and the trials' json files; no program runs.
"""

import argparse
import itertools
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"
sys.path.insert(0, str(HERE))
import trial_rule as tr  # noqa: E402

T5 = 2.0150  # the one-sided 95 % point of t with 5 degrees of freedom (rule B's)
ONE = T5 * (1 / 6 + 1) ** 0.5  # rule B's factor for one candidate run
SEVEN = T5 * (1 / 6 + 1 / 7) ** 0.5  # and for a trial's seven
LEFT = {str(k): str(v) for k, v in tr.HOMOLOGUES.items()}
RIGHT = {v: k for k, v in LEFT.items()}
RUNS = ["recorded", "p1", "p2", "p3", "p4", "p5", "p6"]


def side(k: str) -> str:
    return "left" if k in LEFT else "right" if k in RIGHT else "midline"


def signflip(x: np.ndarray, rng: np.random.Generator, draws: int = 200_000) -> float:
    """The two-sided sign-flip probability of |mean x| (exact up to 16 values)."""
    n, obs = len(x), abs(x.mean()) - 1e-12
    if n <= 16:
        s = np.array(list(itertools.product((1, -1), repeat=n)))
    else:
        s = rng.choice((1, -1), size=(draws, n))
    return float((np.abs(s @ x / n) >= obs).mean())


def by_side(keys: list[str], miss: np.ndarray) -> dict[str, tuple[int, int]]:
    """Misses and checks per side; `miss`: checks by structure in the last axis."""
    out = {}
    for s in ("left", "midline", "right"):
        cols = [i for i, k in enumerate(keys) if side(k) == s]
        out[s] = (int(miss[..., cols].sum()), int(miss[..., cols].size))
    return out


def show(c: dict[str, tuple[int, int]]) -> str:
    return ", ".join(f"{s} {m}/{n} ({m / max(n, 1):.3f})" for s, (m, n) in c.items())


def add(a: dict, b: dict) -> dict:
    return {s: (a[s][0] + b[s][0], a[s][1] + b[s][1]) for s in a} if a else b


def shuffled(heads: dict, trials: list[dict], draws: int, rng: np.random.Generator) -> None:
    """4b. The chance of the trials' lean when a candidate's runs and FreeSurfer's are interchangeable: per head all
    of them shuffled together, FreeSurfer's nine and each trial's seven drawn anew, the limits made again from the new
    six, the misses by side. The misses come in clusters (a run's white matter, cortex and neighbours together) and
    every trial shares the band and the seven reference runs: this keeps both, a coin per check keeps neither."""
    sets = []
    for h, x in heads.items():
        c = [np.array([[t[h]["runs"][r]["labels"]["volume_mm3"].get(k, 0.0) for k in x["keys"]] for r in RUNS])
             for t in trials]  # fmt: skip
        s = np.array([{"left": 1, "right": -1, "midline": 0}[side(k)] for k in x["keys"]])
        sets.append((x["v"], c, s))

    def leans(f: np.ndarray, cs: list[np.ndarray], s: np.ndarray) -> np.ndarray:
        d = np.abs(f[1:7] - f[0])
        lim = d.mean(0) + SEVEN * d.std(0, ddof=1) + 1e-9
        own = [np.abs(c - f[:7]).mean(0) > lim for c in cs]
        every = [np.abs(c[:, None] - f[None, :7]).mean((0, 1)) > lim for c in cs]
        return np.array([sum((m * (s > 0)).sum() for m in own), sum((m * (s < 0)).sum() for m in own),
                         sum((m * s).sum() for m in own), sum((m * s).sum() for m in every)])  # fmt: skip

    obs = sum(leans(*x) for x in sets)
    null = np.zeros((draws, 4))
    for q in range(draws):
        for f, cs, s in sets:
            pool = np.concatenate([f, *cs])[rng.permutation(len(f) + 7 * len(cs))]
            n = len(f)
            null[q] += leans(pool[:n], [pool[n + 7 * i : n + 7 * i + 7] for i in range(len(cs))], s)
    print(f"4b. {len(trials)} trials together against {draws} shuffles of all runs of each head")
    for what, o, x in zip(("left misses", "right misses", "left minus right", "left minus right, every pairing of the runs"),
                          obs, null.T, strict=True):  # fmt: skip
        print(f"  {what}: {o:+.0f}; shuffled {x.mean():+.1f} (sd {x.std():.1f}), as many or more in {(x >= o).mean():.3f}, as "
              f"few or fewer in {(x <= o).mean():.3f}")  # fmt: skip


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("trials", nargs="*", type=Path)
    ap.add_argument("--draws", type=int, default=20_000)
    a = ap.parse_args()
    rng = np.random.default_rng(20261223)
    band = json.loads((HERE / "band.json").read_text())["heads"]
    heads = {}
    for h, per in band.items():
        if "band" not in per or not per.get("judged"):
            continue
        keys = [k for k in per["judged"] if k in per["band"]["volume"]]
        var = per["variants"]
        names = [*RUNS, *(k for k in ("aff1", "aff2") if k in var)]
        ref = var["p1"]["labels"]["volume_ref_mm3"]
        v = np.array([[(ref if r == "recorded" else var[r]["labels"]["volume_mm3"]).get(k, 0.0) for k in keys]
                      for r in names])  # fmt: skip
        d = np.abs(v[1:7] - v[0])
        m, sd = d.mean(0), d.std(0, ddof=1)
        heads[h] = {"keys": keys, "v": v, "names": names, "one": m + ONE * sd, "seven": m + SEVEN * sd,
                    "limit": np.array([per["band"]["volume"][k]["limit"] for k in keys])}  # fmt: skip
        assert np.allclose(heads[h]["seven"], heads[h]["limit"], rtol=1e-3, atol=0.6), h

    print(
        "1. The limits of a trial's mean absolute volume difference, left / right (log ratio over the pairs)"
    )
    ratios = []
    for h, x in heads.items():
        col = {k: i for i, k in enumerate(x["keys"])}
        r = np.array([np.log(max(x["limit"][col[k]], 1) / max(x["limit"][col[q]], 1)) for k, q in LEFT.items()
                      if k in col and q in col])  # fmt: skip
        ratios.append(r.mean())
        print(
            f"  {h}: mean log ratio {r.mean():+.3f}, left tighter on {int((r < 0).sum())} of {len(r)} pairs"
        )
    print(f"  over the heads: {np.mean(ratios):+.3f} (ratio {np.exp(np.mean(ratios)):.2f}), sign-flip p "
          f"{signflip(np.array(ratios), rng):.3f}")  # fmt: skip

    print("2. FreeSurfer against FreeSurfer, one run at a time (volume checks missed by side)")
    pairs_all: dict = {}
    pools = {}
    for h, x in heads.items():
        n = len(x["names"])
        ij = [(i, j) for i, j in itertools.combinations(range(n), 2) if not (i == 0 and j < 7)]
        diff = np.abs(np.array([x["v"][i] - x["v"][j] for i, j in ij]))
        pools[h] = diff
        c = by_side(x["keys"], diff > x["one"] + 1e-9)
        pairs_all = add(pairs_all, c)
        print(f"  {h}: {len(ij)} pairs outside the band: {show(c)}")
    print(f"  all heads: {show(pairs_all)}")
    turn: dict = {}
    for x in heads.values():
        for r in range(7):
            others = [i for i in range(7) if i != r]
            d = np.abs(x["v"][others] - x["v"][r])
            lim = d.mean(0) + ONE * d.std(0, ddof=1)
            rest = [np.abs(x["v"][i] - x["v"][r]) for i in range(7, len(x["names"]))]
            if rest:
                turn = add(turn, by_side(x["keys"], np.array(rest) > lim + 1e-9))
    print(f"  aff1 and aff2 judged with each of the seven runs as the reference: {show(turn)}")

    print(f"3. FreeSurfer as a whole trial ({a.draws} draws)")
    cols = {h: {s: [i for i, k in enumerate(x["keys"]) if side(k) == s] for s in ("left", "midline", "right")}
            for h, x in heads.items()}  # fmt: skip

    def draw(references: bool) -> np.ndarray:
        """Whole trials made of FreeSurfer's runs: the misses (left, midline, right). With ``references`` each head's
        seven reference runs are the trial's own (recorded, p1..p6), each against another FreeSurfer run drawn for it
        (none of the band's six pairs), as a candidate's runs are; else seven of the other pairs, drawn freely."""
        out = np.zeros((a.draws, 3), int)
        for h, x in heads.items():
            if references:
                n = len(x["names"])
                d = np.zeros((a.draws, len(x["keys"])))
                for i in range(7):
                    others = list(range(7, n)) if i == 0 else [j for j in range(1, n) if j != i]
                    d += np.abs(x["v"][others] - x["v"][i])[rng.integers(0, len(others), a.draws)]
                miss = d / 7 > x["limit"] + 1e-9
            else:
                miss = (
                    pools[h][rng.integers(0, len(pools[h]), (a.draws, 7))].mean(1)
                    > x["limit"] + 1e-9
                )
            for c, s in enumerate(cols[h]):
                out[:, c] += miss[:, cols[h][s]].sum(1)
        return out

    lean = np.zeros(0)
    for what, refs in (("seven of its other pairs per head, drawn freely", False),
                       ("each of the trial's seven reference runs against another run of FreeSurfer's", True)):  # fmt: skip
        totals = draw(refs)
        lean = totals[:, 0] - totals[:, 2]
        print(f"  {what}: misses per trial, mean: left {totals[:, 0].mean():.2f}, midline {totals[:, 1].mean():.2f}, "
              f"right {totals[:, 2].mean():.2f}; left minus right: mean {lean.mean():+.2f}, sd {lean.std():.2f}, 5 to "
              f"95 % {np.percentile(lean, 5):+.0f} to {np.percentile(lean, 95):+.0f}")  # fmt: skip

    signed: dict[str, dict[str, np.ndarray]] = {}
    for path in a.trials:
        t = json.loads(path.read_text())
        tag = path.stem
        print(f"4. {tag}")
        whole, single, runs_lr, heads_lr = {}, {}, [], []
        spread = {"left": [], "right": [], "midline": []}
        for h, x in heads.items():
            if h not in t:
                continue
            runs = t[h]["runs"]
            c = np.array(
                [[runs[r]["labels"]["volume_mm3"].get(k, 0.0) for k in x["keys"]] for r in runs]
            )
            f = np.array(
                [[runs[r]["labels"]["volume_ref_mm3"].get(k, 0.0) for k in x["keys"]] for r in runs]
            )
            d = c - f
            whole = add(whole, by_side(x["keys"], np.abs(d).mean(0) > x["limit"] + 1e-9))
            one = np.abs(d) > x["one"] + 1e-9
            single = add(single, by_side(x["keys"], one))
            lr = one[:, cols[h]["left"]].mean(1) - one[:, cols[h]["right"]].mean(1)
            runs_lr += list(lr)
            heads_lr.append(lr.mean())
            sd_f = np.maximum(x["v"].std(0, ddof=1), 2.0)
            for s in spread:
                spread[s].append(
                    np.log(np.maximum(c.std(0, ddof=1), 2.0) / sd_f)[cols[h][s]].mean()
                )
            signed.setdefault(tag, {})[h] = np.array(
                [(d.mean(0) / sd_f)[i] for i in range(len(x["keys"]))]
            )
        w = whole["left"][0] - whole["right"][0]
        print(f"  whole trial: {show(whole)}; FreeSurfer leans at least as far to the left in {(lean >= w).mean():.3f} "
              "of its own trials")  # fmt: skip
        rl, hl = np.array(runs_lr), np.array(heads_lr)
        print(f"  one run at a time: {show(single)}; left minus right rate {rl.mean():+.4f}, sign-flip p over "
              f"{len(rl)} runs {signflip(rl, rng):.3f}, over {len(hl)} heads {signflip(hl, rng):.3f} "
              f"({' '.join(f'{v:+.3f}' for v in hl)})")  # fmt: skip
        print("  the candidate's own spread against FreeSurfer's (log ratio of the sd over seven runs): "
              + ", ".join(f"{s} {np.mean(v):+.3f}" for s, v in spread.items()))  # fmt: skip
    if a.trials:
        shuffled(heads, [json.loads(p.read_text()) for p in a.trials], 2000, rng)
    if signed:
        print("5. The signed volume differences (candidate minus FreeSurfer on the same inputs), the mean of the trials' "
              "runs over FreeSurfer's sd")  # fmt: skip
        z: dict[str, list[float]] = {}
        for h, x in heads.items():
            m = np.mean([v[h] for v in signed.values() if h in v], axis=0)
            for k, q in zip(x["keys"], m, strict=True):
                z.setdefault(k, []).append(float(q))
        rows = []
        for k, v in z.items():
            q = np.array(v)
            rows.append(
                (
                    abs(q.mean()) / max(q.std(ddof=1) / len(q) ** 0.5, 1e-9) if len(q) > 2 else 0,
                    k,
                    q,
                )
            )
        for s in ("left", "right", "midline"):
            q = np.array([r[2].mean() for r in rows if side(r[1]) == s])
            print(
                f"  {s}: mean over the structures {q.mean():+.3f}, mean absolute {np.abs(q).mean():.3f}"
            )
        print(
            "  the structures furthest from 0 for their scatter over the heads (t over the heads):"
        )
        for t_, k, q in sorted(rows, reverse=True)[:12]:
            print(f"    {k:>3} {side(k):7} t {t_:5.2f}  mean {q.mean():+.2f}  per head "
                  + " ".join(f"{v:+.2f}" for v in q))  # fmt: skip
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
