# SPDX-License-Identifier: Apache-2.0
"""Left against right: FreeSurfer's own volume differences per homologous pair of structures, and a candidate's
(the spec's §6.4 and §6.5, relay 37; the clean room's item 227).

The clean room's relay-34 runs missed 14 of their 18 volume checks on left structures; FreeSurfer's six band
differences are smaller on the left for some pairs, so the left limits are tighter. This tool measures whether
that asymmetry is FreeSurfer's (the same side on every head, for its band runs and for whole runs whose only change
is the affine's last digit, ``aff<k>``) or chance in six runs, and how a candidate's differences and misses split
between the sides. No program is run: it reads ``band.json`` (``compare.py band --write``) and, with ``--cand``, a
candidate's ``compare.py trial --tag <tag> --json <file>``.

1. **FreeSurfer's band**: per pair and head, the mean absolute difference of the six perturbed runs from the
   recorded run, left and right, and the spread of the six perturbed volumes themselves (their sd, which the
   recorded run does not enter); per pair the heads where the left is smaller and the exact two-sided sign-flip
   probability of the mean log ratio of the spreads over the heads (2^6 sign patterns: no asymmetry means each
   head's ratio is as likely inverted);
2. **FreeSurfer against itself**: each band run judged as a one-run candidate against the other five (rule B for
   five and one): the volume misses on the left, on the right and on the midline;
3. **FreeSurfer's whole runs with the affine's last digit changed** (``aff<k>``, when ``band.json`` holds them):
   their absolute differences from the recorded run per pair, left against right, and each against the band's
   average absolute difference for that structure on that head (above 1: larger than the band);
4. **a candidate** (``--cand``): its mean absolute and signed differences over its seven runs per pair, its misses
   per side, and how often a program as good as FreeSurfer (``trial_rule.py``'s models) would put as large a share
   of its misses on the left.

    python -P asymmetry.py [--cand <trial.json>] [--draws 40000]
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
import trial_rule as tr  # noqa: E402

PAIRS = sorted(tr.HOMOLOGUES.items())


def side(key: str) -> str:
    k = int(key)
    if k in tr.HOMOLOGUES:
        return "left"
    if k in tr.HOMOLOGUES.values():
        return "right"
    return "midline"


def signflip_p(x: np.ndarray) -> float:
    """Exact two-sided sign-flip probability of |mean(x)| (each value's sign flipped at random)."""
    obs = abs(x.mean())
    n = len(x)
    hits = sum(
        abs((x * np.array(s)).mean()) >= obs - 1e-12 for s in itertools.product((1, -1), repeat=n)
    )
    return hits / 2**n


def band_part(per_head: dict) -> None:
    print("1. FreeSurfer's band (six perturbed runs against the recorded run): per pair, per head the mean absolute "
          "difference left / right (mm3) and log(left/right) of the six runs' own spread (sd)")  # fmt: skip
    all_lr = []
    for left, right in PAIRS:
        cells, lr = [], []
        for h in per_head.values():
            if str(left) not in h["keys"] or str(right) not in h["keys"]:
                continue
            i, j = h["keys"].index(str(left)), h["keys"].index(str(right))
            sd_l = max(h["vol_runs"][:, i].std(ddof=1), 0.5)
            sd_r = max(h["vol_runs"][:, j].std(ddof=1), 0.5)
            lr.append(np.log(sd_l / sd_r))
            cells.append(f"{np.abs(h['vol'][:, i]).mean():.0f}/{np.abs(h['vol'][:, j]).mean():.0f} "
                         f"{lr[-1]:+.2f}")  # fmt: skip
        if not lr:
            continue
        x = np.array(lr)
        all_lr += lr
        print(f"  {left:>2}/{right:<2}: " + "; ".join(cells) + f" | left smaller on {int((x < 0).sum())} of "
              f"{len(x)} heads, mean log ratio {x.mean():+.2f}, sign-flip p {signflip_p(x):.3f}")  # fmt: skip
    a = np.array(all_lr)
    print(f"  all pairs and heads ({len(a)}): left smaller {int((a < 0).sum())}, mean log ratio {a.mean():+.3f} "
          f"(a ratio of {np.exp(a.mean()):.2f}); per pair means: " + ", ".join(
              f"{lft}/{rgt} {np.exp(m):.2f}" for (lft, rgt), m in zip(PAIRS, pair_means(per_head), strict=False)
              if m is not None))  # fmt: skip


def pair_means(per_head: dict) -> list[float | None]:
    out = []
    for left, right in PAIRS:
        lr = []
        for h in per_head.values():
            if str(left) in h["keys"] and str(right) in h["keys"]:
                i, j = h["keys"].index(str(left)), h["keys"].index(str(right))
                lr.append(np.log(max(h["vol_runs"][:, i].std(ddof=1), 0.5)
                                 / max(h["vol_runs"][:, j].std(ddof=1), 0.5)))  # fmt: skip
        out.append(float(np.mean(lr)) if lr else None)
    return out


def loo_part(sim: tr.Sim) -> None:
    loo = tr.leave_one_out(sim)
    count = {"left": 0, "right": 0, "midline": 0}
    n = {"left": 0, "right": 0, "midline": 0}
    for hi, h in enumerate(sim.hs):
        for k in h["keys"]:
            s = side(k)
            count[s] += int(loo["vol"][hi, :, sim.col[k]].sum())
            n[s] += 6
    print("2. FreeSurfer against itself (each band run a one-run candidate against the other five): volume misses "
          + ", ".join(f"{s} {count[s]} of {n[s]} checks ({count[s] / n[s]:.3f})" for s in count))  # fmt: skip


def affine_part(band: dict, per_head: dict) -> None:
    rows, z_l, z_r, lr = [], [], [], []
    for head, per in band["heads"].items():
        affs = sorted(k for k in per["variants"] if k.startswith("aff"))
        if not affs or head not in per_head:
            continue
        h = per_head[head]
        for a in affs:
            lab = per["variants"][a]["labels"]
            ref = lab["volume_ref_mm3"]
            cells = []
            for left, right in ((2, 41), (3, 42)):
                d_l = abs(lab["volume_mm3"].get(str(left), 0.0) - ref.get(str(left), 0.0))
                d_r = abs(lab["volume_mm3"].get(str(right), 0.0) - ref.get(str(right), 0.0))
                cells.append(f"{left}/{right} {d_l:.0f}/{d_r:.0f}")
            for left, right in PAIRS:
                if str(left) not in h["keys"] or str(right) not in h["keys"]:
                    continue
                i, j = h["keys"].index(str(left)), h["keys"].index(str(right))
                d_l = abs(lab["volume_mm3"].get(str(left), 0.0) - ref.get(str(left), 0.0))
                d_r = abs(lab["volume_mm3"].get(str(right), 0.0) - ref.get(str(right), 0.0))
                b_l, b_r = np.abs(h["vol"][:, i]).mean(), np.abs(h["vol"][:, j]).mean()
                z_l.append(d_l / max(b_l, 0.5))
                z_r.append(d_r / max(b_r, 0.5))
                lr.append(np.log(max(d_l, 0.5) / max(d_r, 0.5)))
            m = per["variants"][a]["morph"]["brain"]
            rows.append(f"  {head} {a}: displacement mean {m['mean_mm']:.4f} p95 {m['p95_mm']:.4f} mm; "
                        + "; ".join(cells))  # fmt: skip
    if not rows:
        print("3. FreeSurfer's whole runs with the affine's last digit changed: none in band.json")
        return
    print("3. FreeSurfer's whole runs with the affine's last digit changed (against the recorded run; the "
          "white matter's and the cortex's absolute differences left/right, mm3):")  # fmt: skip
    print("\n".join(rows))
    a, zl, zr = np.array(lr), np.array(z_l), np.array(z_r)
    print(f"  all pairs and runs ({len(a)}): left smaller {int((a < 0).sum())}, mean log(left/right) "
          f"{a.mean():+.3f}; against the band's average absolute difference: left median {np.median(zl):.2f}, "
          f"right median {np.median(zr):.2f} (above 1 on the left {int((zl > 1).sum())}, on the right "
          f"{int((zr > 1).sum())})")  # fmt: skip


def cand_part(path: Path, sim: tr.Sim, per_head: dict, draws: int) -> None:
    d = json.loads(path.read_text())
    band = json.loads((HERE / "band.json").read_text())["heads"]
    print(f"4. the candidate ({path.name}): per pair the mean over its seven runs of the absolute and signed "
          "differences, left / right (mm3), and its volume misses per side")  # fmt: skip
    miss = {"left": 0, "right": 0, "midline": 0}
    for head, res in d.items():
        if head not in per_head:
            continue
        h = per_head[head]
        runs = list(res["runs"].values())
        lim = band[head]["band"]["volume"]
        absd, sgn = {}, {}
        for k in h["keys"]:
            vals = [r["labels"]["volume_mm3"].get(k, 0.0) - r["labels"]["volume_ref_mm3"].get(k, 0.0)
                    for r in runs]  # fmt: skip
            absd[k], sgn[k] = float(np.mean(np.abs(vals))), float(np.mean(vals))
            if k in lim and absd[k] > lim[k]["limit"] + 1e-9:
                miss[side(k)] += 1
        cells = [f"{lft}/{rgt} {absd[str(lft)]:.0f}/{absd[str(rgt)]:.0f} ({sgn[str(lft)]:+.0f}/{sgn[str(rgt)]:+.0f})"
                 for lft, rgt in PAIRS[:3] if str(lft) in absd and str(rgt) in absd]  # fmt: skip
        print(f"  {head}: " + "; ".join(cells))
    total = sum(miss.values())
    print("  misses: " + ", ".join(f"{s} {n}" for s, n in miss.items()) + f" (of {total})")
    rng = np.random.default_rng(20261220)
    x = sim.run(rng, draws, "fac")
    left_cols = [sim.col[k] for k in sim.names if side(k) == "left"]
    vol = x["vol"]
    n_left = vol[..., left_cols].sum((-1, -2))
    n_all = vol.sum((-1, -2))
    share = n_left / np.maximum(n_all, 1)
    sel = n_all == total
    obs = miss["left"] / max(total, 1)
    print(f"  a program as good as FreeSurfer (one-factor model, {draws} draws): left share of its volume misses "
          f"mean {share.mean():.3f}; P(left share >= {obs:.3f}) {(share >= obs - 1e-12).mean():.4f}; with "
          f"exactly {total} misses ({int(sel.sum())} draws) P(left >= {miss['left']}) "
          f"{(n_left[sel] >= miss['left']).mean() if sel.any() else float('nan'):.4f}")  # fmt: skip


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--cand", default="")
    ap.add_argument("--draws", type=int, default=40_000)
    a = ap.parse_args()
    band = json.loads((HERE / "band.json").read_text())
    hs = tr.load(HERE / "band.json")
    per_head = {}
    for h in hs:
        per = band["heads"][h["head"]]
        runs = [per["variants"][k] for k in tr.PERT]
        h["vol_runs"] = np.array(
            [[r["labels"]["volume_mm3"].get(k, 0.0) for k in h["keys"]] for r in runs]
        )
        per_head[h["head"]] = h
    sim = tr.Sim(hs, tr.pooled(hs))
    band_part(per_head)
    loo_part(sim)
    affine_part(band, per_head)
    if a.cand:
        cand_part(Path(a.cand), sim, per_head, a.draws)
    print(f"(the sign-flip probability with six heads is at least {2 / 64:.3f})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
