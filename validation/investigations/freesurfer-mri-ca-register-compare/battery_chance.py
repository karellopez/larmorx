# SPDX-License-Identifier: Apache-2.0
"""How often a program exactly as good as FreeSurfer passes EVERY required check of the trial (the spec's §6.5).

The trial (the spec's §6.3, the user's decisions of 2026-12-16 and 2026-12-17) judges each of the six heads by:
the brain's mean and 95th-percentile displacement (the candidate's mean over seven runs at most FreeSurfer's
six-run average plus 1.1210 x sd, rule B), each judged structure's Dice (the mean over seven at least the smallest
of FreeSurfer's six), each judged structure's volume (the mean absolute difference over seven at most rule B's
limit) and the first steps (within a relative 3e-4 of FreeSurfer's). A program as good as FreeSurfer is one whose
seven runs, each against FreeSurfer's run on the same inputs, scatter as FreeSurfer's six perturbed runs do against
its recorded run. This tool estimates the chance that such a program passes every check of a head and of all six
heads (the rule "every check", which the whole-trial rule of 2026-12-20 replaced as the verdict: ``trial_rule.py``),
three ways (no FreeSurfer program is run; it reads ``band.json``):

1. **independent checks**: each check's own pass chance for normal draws (the displacements' pair drawn with their
   measured correlation; a volume difference as the absolute value of a normal draw, since it is an absolute
   difference), multiplied over the checks;
2. **one common factor**: the checks' statistics drawn from a normal model with one factor per run, whose loadings
   give each family of checks (displacements, Dice, volumes) the average pairwise correlation measured over
   FreeSurfer's band runs (each head's six values centred and scaled, pooled over the heads; the volumes again as
   absolute values);
3. **FreeSurfer against itself** (leave one out, real runs): each band run judged as a one-run candidate against
   the other five (rule B with five runs and one: average + t(0.95, 4) x sqrt(1/5 + 1) x sd; Dice at least the
   smallest of five), the failing checks counted per head.

The first steps are not drawn: a program with FreeSurfer's method differs there only by its arithmetic, which moves
the values far less than the tolerance (the spec's §6.3 item 9, measured on FreeSurfer's runs with the affine's last
digit changed); they count with a chance of 1.

    python -P battery_chance.py [--draws 200000] [--seed 20261217]
"""

from __future__ import annotations

import argparse
import json
from math import comb, sqrt
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
T5, T4 = 2.0150, 2.1318  # t(0.95, 5), t(0.95, 4): compare.py's T_ONE_SIDED_95
FB = T5 * sqrt(1 / 6 + 1 / 7)  # rule B with six band runs and seven candidate runs
FB_LOO = T4 * sqrt(1 / 5 + 1)  # rule B with five band runs and one candidate run
PERT = ("p1", "p2", "p3", "p4", "p5", "p6")


def heads() -> dict[str, dict]:
    """Per head with six band runs: the judged structures and the runs' statistics (rows: p1..p6)."""
    out = {}
    for head, per in json.loads((HERE / "band.json").read_text())["heads"].items():
        runs = [per["variants"][k] for k in PERT if k in per["variants"]]
        if len(runs) < 6 or "judged" not in per:
            continue
        keys = per["judged"]
        out[head] = {
            "keys": keys,
            "disp": np.array(
                [[r["morph"]["brain"]["mean_mm"], r["morph"]["brain"]["p95_mm"]] for r in runs]
            ),
            "dice": np.array([[r["labels"]["dice"].get(k, 1.0) for k in keys] for r in runs]),
            "vol": np.array(
                [[r["labels"]["volume_diff_mm3"].get(k, 0.0) for k in keys] for r in runs]
            ),
        }
    return out


def binom_cdf(c: int, n: int, q: float) -> float:
    """P(at most c of n independent checks fail), each failing with probability q."""
    return float(sum(comb(n, i) * q**i * (1 - q) ** (n - i) for i in range(c + 1)))


def zscores(x: np.ndarray) -> np.ndarray:
    """Each column centred and scaled (columns with no spread left out)."""
    sd = x.std(0, ddof=1)
    keep = sd > 0
    return (x[:, keep] - x[:, keep].mean(0)) / sd[keep]


def mean_corr(a: np.ndarray, b: np.ndarray | None = None) -> tuple[float, int]:
    """The average correlation between the columns of ``a`` (pairs within it) or of ``a`` and ``b``."""
    if b is None:
        c = np.corrcoef(a, rowvar=False)
        iu = np.triu_indices(c.shape[0], 1)
        return float(np.nanmean(c[iu])), len(iu[0])
    c = np.corrcoef(np.hstack([a, b]), rowvar=False)[: a.shape[1], a.shape[1] :]
    return float(np.nanmean(c)), c.size


def pooled(hs: dict[str, dict]) -> dict[str, float]:
    """The families' average pairwise correlations over the band runs, pooled over the heads (Dice signed so
    that larger is worse, as for the displacements and the volume differences)."""
    acc: dict[str, list[tuple[float, int]]] = {}
    for h in hs.values():
        z = {"disp": zscores(h["disp"]), "dice": zscores(-h["dice"]), "vol": zscores(h["vol"])}
        for f in z:
            acc.setdefault(f + "-" + f, []).append(mean_corr(z[f]))
        for f, g in (("disp", "dice"), ("disp", "vol"), ("dice", "vol")):
            acc.setdefault(f + "-" + g, []).append(mean_corr(z[f], z[g]))
    return {k: sum(m * n for m, n in v) / sum(n for _, n in v) for k, v in acc.items()}


def per_check(rng: np.random.Generator, draws: int, r_disp: float) -> dict[str, float]:
    """Each check's pass chance for normal draws of one spread (six band runs, seven candidate runs)."""
    x = rng.standard_normal((draws, 13))
    fs, cand = x[:, :6], x[:, 6:]
    lim = fs.mean(1) + FB * fs.std(1, ddof=1)
    one = float((cand.mean(1) <= lim).mean())
    y = r_disp * x + sqrt(1 - r_disp**2) * rng.standard_normal((draws, 13))
    lim2 = y[:, :6].mean(1) + FB * y[:, :6].std(1, ddof=1)
    pair = float(((cand.mean(1) <= lim) & (y[:, 6:].mean(1) <= lim2)).mean())
    dice = float((cand.mean(1) >= fs.min(1)).mean())  # mean of seven at least the smallest of six
    a = np.abs(x)  # the volume differences as absolute values of normal draws
    vol_folded = float((a[:, 6:].mean(1) <= a[:, :6].mean(1) + FB * a[:, :6].std(1, ddof=1)).mean())
    return {
        "disp_one": one,
        "disp_pair": pair,
        "dice": dice,
        "vol_normal": one,
        "vol_folded": vol_folded,
    }


def factor_model(
    rng: np.random.Generator, draws: int, k: int, rho: dict[str, float], r_disp: float
) -> float:
    """The chance that every check of one head passes, the checks' statistics drawn with one common factor per
    run (loadings from the families' pooled correlations; the displacements' pair with its own correlation)."""
    lam = {f: sqrt(max(rho[f + "-" + f], 0.0)) for f in ("dice", "vol")}
    lam["disp"] = sqrt(max(rho["disp-disp"], 0.0))
    ok = 0
    chunk = max(1, min(draws, 20000))
    done = 0
    while done < draws:
        n = min(chunk, draws - done)
        f = rng.standard_normal((n, 13, 1))

        def fam(m: int, key: str, f: np.ndarray = f, n: int = n) -> np.ndarray:
            return lam[key] * f + sqrt(1 - lam[key] ** 2) * rng.standard_normal((n, 13, m))

        d = fam(2, "disp")
        dice = fam(k, "dice")  # larger is worse (Dice signed as in ``pooled``)
        vol = np.abs(fam(k, "vol"))
        good = np.ones(n, dtype=bool)
        for s in (d, vol):
            lim = s[:, :6].mean(1) + FB * s[:, :6].std(1, ddof=1)
            good &= np.all(s[:, 6:].mean(1) <= lim, axis=1)
        good &= np.all(dice[:, 6:].mean(1) <= dice[:, :6].max(1), axis=1)
        ok += int(good.sum())
        done += n
    return ok / draws


def leave_one_out(h: dict) -> dict[str, float]:
    """Each band run judged as a one-run candidate against the other five: the failing checks per family."""
    fails = {"disp": [], "dice": [], "vol": [], "all_pass": []}
    for j in range(6):
        rest = [i for i in range(6) if i != j]
        nd = 0
        for col in range(2):
            v = h["disp"][rest, col]
            nd += h["disp"][j, col] > v.mean() + FB_LOO * v.std(ddof=1)
        dv = h["dice"][rest]
        ndice = int((h["dice"][j] < dv.min(0)).sum())
        vv = h["vol"][rest]
        nv = int((h["vol"][j] > vv.mean(0) + FB_LOO * vv.std(0, ddof=1)).sum())
        fails["disp"].append(nd)
        fails["dice"].append(ndice)
        fails["vol"].append(nv)
        fails["all_pass"].append(nd + ndice + nv == 0)
    return {k: float(np.mean(v)) for k, v in fails.items()}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--draws", type=int, default=200_000)
    ap.add_argument("--seed", type=int, default=20261217)
    a = ap.parse_args()
    rng = np.random.default_rng(a.seed)
    hs = heads()
    rho = pooled(hs)
    p = per_check(rng, 2_000_000, rho["disp-disp"])
    print(f"heads with six band runs: {len(hs)}; judged structures per head: "
          + ", ".join(f"{h} {len(v['keys'])}" for h, v in hs.items()))  # fmt: skip
    print("pooled average correlations over the band runs: "
          + ", ".join(f"{k} {v:.3f}" for k, v in rho.items()))  # fmt: skip
    print(
        f"per check (normal draws): displacement one measure {p['disp_one']:.4f}, both {p['disp_pair']:.4f}; "
        f"Dice (mean of seven >= smallest of six) {p['dice']:.4f}; volume (absolute differences of normal "
        f"draws) {p['vol_folded']:.4f} (normal draws themselves: {p['vol_normal']:.4f})"
    )
    total_ind = total_fac = 1.0
    exp_fail = 0.0
    print(
        "head: checks; independent checks P(all pass); one factor P(all pass); expected failing checks "
        "(independent)"
    )
    for head, h in hs.items():
        k = len(h["keys"])
        ind = p["disp_pair"] * p["dice"] ** k * p["vol_folded"] ** k
        fac = factor_model(rng, a.draws, k, rho, rho["disp-disp"])
        ef = 2 * (1 - p["disp_one"]) + k * (1 - p["dice"]) + k * (1 - p["vol_folded"])
        exp_fail += ef
        total_ind *= ind
        total_fac *= fac
        print(
            f"  {head}: {2 + 2 * k + 1} (2 displacements, {k} Dice, {k} volumes, the first steps); "
            f"{ind:.2e}; {fac:.2e}; {ef:.2f}"
        )
    print(
        f"all {len(hs)} heads: independent checks {total_ind:.2e}; one factor {total_fac:.2e}; expected "
        f"failing checks {exp_fail:.1f}"
    )
    disp_only = p["disp_pair"] ** len(hs)
    dice_all = float(np.prod([p["dice"] ** len(h["keys"]) for h in hs.values()]))
    vol_all = float(np.prod([p["vol_folded"] ** len(h["keys"]) for h in hs.values()]))
    print(
        f"independent checks by family on all {len(hs)} heads: the displacements {disp_only:.4f}, the Dice "
        f"{dice_all:.2e}, the volumes {vol_all:.2e}"
    )
    # For information (not the rule): how many structures per head and family a count rule would have to allow
    # for the battery to pass such a program with a given chance (independent checks, binomial counts).
    print(
        "for information, a count rule (at most c structures per head below their Dice limit and at most c "
        "outside their volume limit; the displacements and first steps as now), P(all heads pass), "
        "independent checks:"
    )
    for c in range(0, 9):
        tot = disp_only
        for h in hs.values():
            k = len(h["keys"])
            tot *= binom_cdf(c, k, 1 - p["dice"]) * binom_cdf(c, k, 1 - p["vol_folded"])
        print(f"  c = {c}: {tot:.4f}")
    z = np.abs(rng.standard_normal((2_000_000, 6)))
    rest = z[:, :5]
    vol_loo = float((z[:, 5] > rest.mean(1) + FB_LOO * rest.std(1, ddof=1)).mean())
    print(
        "FreeSurfer against itself (each band run a one-run candidate against the other five; mean failing "
        "checks per run; expected for independent checks: displacements 0.10, Dice k/6 (the smallest of five), "
        f"volumes {vol_loo:.4f} k for absolute values of normal draws, 0.05 k for normal draws):"
    )
    for head, h in hs.items():
        lo = leave_one_out(h)
        k = len(h["keys"])
        print(
            f"  {head}: displacements {lo['disp']:.2f}, Dice {lo['dice']:.2f} (expected {k / 6:.2f}), volumes "
            f"{lo['vol']:.2f} (expected {vol_loo * k:.2f}, or {0.05 * k:.2f}); runs passing every check "
            f"{lo['all_pass']:.2f}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
