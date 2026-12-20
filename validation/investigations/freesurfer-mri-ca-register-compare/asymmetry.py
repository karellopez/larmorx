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
   of its misses on the left;
5. **the morphs by side** (``--morphs [<tag>]``, reads the morphs: a few minutes): the mean displacement in the
   brain's left and right halves, FreeSurfer's band and ``aff<k>`` runs and a candidate's;
6. **each run as a one-run candidate** against the band's six (rule B for six and one): the volume misses by side of
   FreeSurfer's ``aff<k>`` runs and of the candidate's runs (the decisive comparison: whether FreeSurfer's own
   arithmetic-level changes miss as often on each side as the band says, and whether the candidate does).

    python -P asymmetry.py [--cand <trial.json>] [--draws 40000] [--morphs [<tag>]]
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


def states_part(per_head: dict) -> None:
    """1b. The two halves' white matter and cortex run by run: FreeSurfer's six signed differences from the recorded
    run (mm3), sorted, and the largest step between two neighbours against the median step (a ratio far above 1: the
    runs fall into separate groups, discrete outcomes rather than a spread)."""
    print(
        "1b. FreeSurfer's six signed differences, sorted (mm3), and the largest step / the median step:"
    )
    for head, h in per_head.items():
        cells = []
        for k in ("2", "41", "3", "42"):
            if k not in h["keys"]:
                continue
            x = np.sort(h["vol"][:, h["keys"].index(k)])
            steps = np.diff(x)
            ratio = steps.max() / max(np.median(steps), 1.0)
            cells.append(f"{k}: " + " ".join(f"{v:+.0f}" for v in x) + f" ({ratio:.1f})")
        print(f"  {head}: " + "; ".join(cells))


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
    beyond = {
        "left": 0,
        "right": 0,
    }  # a run's signed difference outside the band's six (below the least, above the most)
    n_pairs = 0
    for head, per in band["heads"].items():
        affs = sorted(k for k in per["variants"] if k.startswith("aff"))
        if not affs or head not in per_head:
            continue
        h = per_head[head]
        for a in affs:
            lab = per["variants"][a]["labels"]
            ref = lab["volume_ref_mm3"]
            cells = []
            for left, right in ((2, 41), (3, 42), (17, 53), (12, 51)):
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
                s_l = lab["volume_mm3"].get(str(left), 0.0) - ref.get(str(left), 0.0)
                s_r = lab["volume_mm3"].get(str(right), 0.0) - ref.get(str(right), 0.0)
                beyond["left"] += not (h["vol"][:, i].min() <= s_l <= h["vol"][:, i].max())
                beyond["right"] += not (h["vol"][:, j].min() <= s_r <= h["vol"][:, j].max())
                n_pairs += 1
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
          f"{int((zr > 1).sum())}); outside the range of the band's six signed differences: left {beyond['left']}, "
          f"right {beyond['right']} of {n_pairs} pairs and runs (for one more run from the band's own distribution "
          f"2/7 of them each)")  # fmt: skip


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
    # per pair and head: the candidate's mean absolute difference over its seven runs against FreeSurfer's band's
    # mean absolute difference (above 1: larger than FreeSurfer's own), left and right
    rl, rr, lc, lb = [], [], [], []
    for head, res in d.items():
        if head not in per_head:
            continue
        h = per_head[head]
        runs = list(res["runs"].values())
        for lft, rgt in PAIRS:
            if str(lft) not in h["keys"] or str(rgt) not in h["keys"]:
                continue
            c = [np.mean([abs(r["labels"]["volume_mm3"].get(str(k), 0.0) - r["labels"]["volume_ref_mm3"].get(str(k), 0.0))
                          for r in runs]) for k in (lft, rgt)]  # fmt: skip
            b = [np.abs(h["vol"][:, h["keys"].index(str(k))]).mean() for k in (lft, rgt)]
            rl.append(c[0] / max(b[0], 0.5))
            rr.append(c[1] / max(b[1], 0.5))
            lc.append(np.log(max(c[0], 0.5) / max(c[1], 0.5)))
            lb.append(np.log(max(b[0], 0.5) / max(b[1], 0.5)))
    print(f"  the candidate's mean absolute difference against the band's ({len(rl)} pairs and heads): left median "
          f"{np.median(rl):.2f} (mean {np.mean(rl):.2f}), right median {np.median(rr):.2f} (mean {np.mean(rr):.2f}); "
          f"mean log(left/right) the candidate {np.mean(lc):+.3f}, the band {np.mean(lb):+.3f}")  # fmt: skip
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


def morph_sides(tag: str) -> None:
    """5. The morphs by side: per head, the mean displacement over the brain's nodes in the left half and the right
    half (the side of a node's reference position against the midway point between the recorded labels' left and
    right cerebral white matter): FreeSurfer's band runs and ``aff<k>`` runs against its recorded run, the
    candidate's seven runs (``--morphs <tag>``) against FreeSurfer's run on the same inputs."""
    import compare as cmp  # the comparison tool beside this file (its readers)

    print(
        f"5. the morphs by side (mean displacement in the brain, left / right, mm; candidate {tag or 'none'})"
    )
    tot: dict[str, list[tuple[float, float]]] = {}
    for head in cmp.HEADS:
        aseg = cmp.reference_files(head)[1]
        if not aseg.is_file():
            continue
        lab = cmp.read_mgz(aseg)[0]
        xl, xr = np.nonzero(lab == 2)[0].mean(), np.nonzero(lab == 41)[0].mean()
        mid, left_high = (xl + xr) / 2, xl > xr
        mask, sizes, _ = cmp.read_mgz(cmp.subject_mri(head) / "brainmask.mgz")
        rows = []
        pairs = [(f"p{k}", "recorded", f"p{k}") for k in range(1, 7)]
        pairs += [(f"aff{k}", "recorded", f"aff{k}") for k in (1, 2)]
        if tag:
            pairs += [(cmp.cand_variant(tag, r), r, f"c-{r}") for r in cmp.REALISATIONS]
        for variant, against, name in pairs:
            morph = cmp.work(head, variant) / "mri" / "transforms" / "talairach.m3z"
            ref = cmp.reference_files(head, against)[0]
            if not (morph.is_file() and ref.is_file()):
                continue
            a, b = cmp.read_m3z(ref), cmp.read_m3z(morph)
            valid = np.any(a["pos"] != 0, axis=-1) | np.any(a["orig"] != 0, axis=-1)
            dist = np.linalg.norm((b["pos"] - a["pos"]) * sizes, axis=-1)
            idx = np.rint(a["pos"]).astype(np.int64)
            inside = np.all((idx >= 0) & (idx < np.array(mask.shape)), axis=-1) & valid
            brain = np.zeros(valid.shape, dtype=bool)
            sel = np.nonzero(inside)
            brain[sel] = mask[idx[sel][:, 0], idx[sel][:, 1], idx[sel][:, 2]] > 0
            on_left = (a["pos"][..., 0] > mid) if left_high else (a["pos"][..., 0] < mid)
            m_l, m_r = float(dist[brain & on_left].mean()), float(dist[brain & ~on_left].mean())
            kind = (
                "candidate"
                if name.startswith("c-")
                else "affine"
                if name.startswith("aff")
                else "band"
            )
            tot.setdefault(kind, []).append((m_l, m_r))
            rows.append(f"{name} {m_l:.3f}/{m_r:.3f}")
        print(f"  {head}: " + "; ".join(rows))
    for kind, v in tot.items():
        x = np.array(v)
        print(
            f"  {kind}: {len(x)} runs, left smaller in {int((x[:, 0] < x[:, 1]).sum())}, mean left / right "
            f"{x[:, 0].mean():.3f} / {x[:, 1].mean():.3f} mm"
        )


def one_run_misses(band: dict, cand: Path | None) -> None:
    """6. Each run as a one-run candidate against the band's six (rule B for six and one, ``t(0.95, 5) x sqrt(1/6 +
    1)``): the volume checks it misses on the left, the right and the midline; FreeSurfer's ``aff<k>`` runs (its own
    arithmetic-level changes) and a candidate's runs (each against FreeSurfer's run on the same inputs)."""
    f = 2.0150 * (1 / 6 + 1) ** 0.5
    res = json.loads(cand.read_text()) if cand else {}
    count = {"FreeSurfer aff": {}, "candidate": {}}
    for head, per in band["heads"].items():
        if "band" not in per:
            continue
        runs = {"FreeSurfer aff": [m for v, m in per["variants"].items() if v.startswith("aff")],
                "candidate": list(res.get(head, {}).get("runs", {}).values())}  # fmt: skip
        for k in per["judged"]:
            vals = per["band"]["volume"][k]["values_mm3"]
            lim = float(np.mean(vals) + f * np.std(vals, ddof=1))
            for who, rr in runs.items():
                for m in rr:
                    lab = m["labels"]
                    d = abs(lab["volume_mm3"].get(k, 0.0) - lab["volume_ref_mm3"].get(k, 0.0))
                    c = count[who].setdefault(side(k), [0, 0])
                    c[0] += d > lim + 1e-9
                    c[1] += 1
    print(
        "6. each run as a one-run candidate against the band's six (rule B for six and one), volume misses by side:"
    )
    for who, c in count.items():
        if c:
            print(f"  {who}: " + ", ".join(f"{s} {m}/{n} ({m / n:.3f})" for s, (m, n) in c.items()))


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--cand", default="")
    ap.add_argument("--draws", type=int, default=40_000)
    ap.add_argument(
        "--morphs", nargs="?", const="", default=None, help="the morphs by side (a candidate tag)"
    )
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
    states_part(per_head)
    loo_part(sim)
    affine_part(band, per_head)
    if a.cand:
        cand_part(Path(a.cand), sim, per_head, a.draws)
    one_run_misses(band, Path(a.cand) if a.cand else None)
    if a.morphs is not None:
        morph_sides(a.morphs)
    print(f"(the sign-flip probability with six heads is at least {2 / 64:.3f})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
