# SPDX-License-Identifier: Apache-2.0
"""The whole-trial rule (the user's decision of 2026-12-17 evening; the spec's §6.3 item 11 and §6.5): its
pass chance for a program as good as FreeSurfer and its power against clearly worse programs.

The user chose: a program as good as FreeSurfer passes the WHOLE six-head trial about 95 % of the time; every
check stays and is shown; the verdict allows only the misses chance gives; a structure that misses on most heads
still fails. The checks are §6.3's (items 5, 9 and 10: per head the two displacement measures by rule B, each
judged structure's Dice and volume, the first steps); this tool decides how many misses the verdict allows.

**The models** (no FreeSurfer program is run; the tool reads ``band.json``, FreeSurfer's six perturbed runs per
head against its recorded run):

- **as good as FreeSurfer**: a program whose seven runs, each against FreeSurfer's run on the same inputs, scatter
  as FreeSurfer's six perturbed runs do against its recorded run. Per head and check, FreeSurfer's six values give
  a normal model (each displacement measure, each structure's Dice, each structure's SIGNED volume difference: its
  average and sd over the six runs; the volume checks judge the absolute value, so a structure whose six signed
  differences straddle 0 gives the lopsided absolute values of a folded normal, one whose six lie on one side the
  nearly normal ones); each draw makes a new band of six runs and seven candidate runs from it and applies §6.3's
  checks exactly (rule B's limits, the Dice limit min(0.95, smallest of six), the absolute volume differences);
  ``--shape folded`` instead draws every volume difference as a folded normal centred on 0 (the least favourable
  shape: each volume check passes with 0.910);
  - **independent**: the checks independent, but for the two displacement measures (their correlation over the
    band's runs, each head's centred and scaled, pooled);
  - **one factor**: one common factor per run and head, its loadings from the average pairwise correlation of each
    family over the band's runs (displacements, Dice, volumes; as ``battery_chance.py``);
- **FreeSurfer against itself** (real runs, no model): each head's band run ``p<j>`` a one-run candidate against
  the other five (rule B for five runs and one: ``t(0.95, 4) x sqrt(1/5 + 1)``; Dice against the smallest of five
  or 0.95), one left-out run per head, all 6^6 = 46,656 choices: the fraction of choices the rule passes, beside
  the models' prediction for that same one-against-five configuration (which checks the models on real runs);
- **clearly worse programs** (the power: how often such a program still passes), the same draws with the
  candidate's seven runs changed: ``scale`` x1.25, x1.5 and x2 (every difference from FreeSurfer: the displacements,
  one minus the Dice, the signed volume differences, that many times FreeSurfer's own); ``displacement`` x1.25 and
  x1.5 (the morphs alone; Dice and volumes as good); ``bias`` +2 and +3 (one structure's volume, on every head,
  moved by that many times FreeSurfer's own average absolute difference for it on that head, in the direction of
  its band's average signed difference; each structure judged on all six heads in turn, the chance averaged, the
  smallest and largest given); ``left`` x1.5 (every left-hemisphere structure's Dice and volume differences 1.5
  times FreeSurfer's: one hemisphere worse).

**The designs** (``--design`` takes one; with none the tool prints a short table of designs and the chosen one in
full): ``Dq:<level>`` both displacement measures within their limit at that one-sided level on every head (the
limit average + ``t(level, 5) x sqrt(1/6 + 1/7) x sd``; 0.95 is rule B); ``Dk:<n>:<level>`` both within rule B on
all heads but at most ``n`` and within the ``level`` limit on every head; ``S:<c>:<r>`` on every head at most
``c`` judged structures with a miss (Dice below its limit or volume outside it, a structure counted once), and no
structure with a miss on ``r`` or more of the six heads.

    python -P trial_rule.py [--draws 100000] [--seed 20261220] [--design 'Dk:2:0.995 S:7:4'] [--shape folded]
"""

from __future__ import annotations

import argparse
import itertools
import json
from math import sqrt
from pathlib import Path

import numpy as np
from scipy import stats

HERE = Path(__file__).resolve().parent
PERT = ("p1", "p2", "p3", "p4", "p5", "p6")
FLOOR_DICE = 0.95  # PLAN.md §11.3's segmentation row (compare.py's FLOOR["dice"])
#: The left-hemisphere labels among the judged structures (FreeSurfer's colour table: Left-*), their right homologues.
HOMOLOGUES = {2: 41, 3: 42, 4: 43, 5: 44, 7: 46, 8: 47, 10: 49, 11: 50, 12: 51, 13: 52, 17: 53, 18: 54, 26: 58,
              28: 60, 30: 62, 31: 63}  # fmt: skip
LEFT = set(HOMOLOGUES)


def load(path: Path) -> list[dict]:
    """Per head with six band runs: the judged structures and FreeSurfer's six values of every check."""
    out = []
    for head, per in json.loads(path.read_text())["heads"].items():
        runs = [per["variants"][k] for k in PERT if k in per["variants"]]
        if len(runs) < 6 or "judged" not in per:
            continue
        keys = per["judged"]
        ref = runs[0]["labels"]["volume_ref_mm3"]
        out.append({
            "head": head,
            "keys": keys,
            "disp": np.array([[r["morph"]["brain"]["mean_mm"], r["morph"]["brain"]["p95_mm"]] for r in runs]),
            "dice": np.array([[r["labels"]["dice"].get(k, 1.0) for k in keys] for r in runs]),
            "vol": np.array([[r["labels"]["volume_mm3"].get(k, 0.0) - ref.get(k, 0.0) for k in keys]
                             for r in runs]),
        })  # fmt: skip
    return out


def zscores(x: np.ndarray) -> np.ndarray:
    sd = x.std(0, ddof=1)
    keep = sd > 0
    return (x[:, keep] - x[:, keep].mean(0)) / sd[keep]


def mean_corr(a: np.ndarray) -> tuple[float, int]:
    c = np.corrcoef(a, rowvar=False)
    iu = np.triu_indices(c.shape[0], 1)
    return float(np.nanmean(c[iu])), len(iu[0])


def pooled(hs: list[dict]) -> dict[str, float]:
    """Each family's average pairwise correlation over the band runs, pooled over the heads (the volumes as
    absolute values, the Dice signed so that larger is worse)."""
    acc: dict[str, list[tuple[float, int]]] = {}
    for h in hs:
        for f, x in (("disp", h["disp"]), ("dice", -h["dice"]), ("vol", np.abs(h["vol"]))):
            acc.setdefault(f, []).append(mean_corr(zscores(x)))
    return {k: sum(m * n for m, n in v) / sum(n for _, n in v) for k, v in acc.items()}


def factor(n_band: int, n_cand: int) -> float:
    """Rule B's factor: t(0.95, n - 1) x sqrt(1/n + 1/m)."""
    return float(stats.t.ppf(0.95, n_band - 1)) * sqrt(1 / n_band + 1 / n_cand)


class Sim:
    """Draws of the checks' outcomes for every head: per draw and head the two displacement measures'
    standardised excess ``z`` (Student's t with n - 1 degrees of freedom for normal draws; rule B passes for
    z <= t(0.95, n - 1)) and, per structure (the heads' structures on one common list), a miss (Dice below its
    limit or volume outside rule B's)."""

    def __init__(self, hs: list[dict], rho: dict[str, float]):
        self.hs, self.rho = hs, rho
        self.names = sorted({k for h in hs for k in h["keys"]}, key=int)
        self.col = {k: i for i, k in enumerate(self.names)}
        self.r_disp = float(
            np.corrcoef(np.vstack([zscores(h["disp"]) for h in hs]), rowvar=False)[0, 1]
        )

    def run(self, rng: np.random.Generator, draws: int, model: str = "ind", worse: tuple = (),
            n_band: int = 6, n_cand: int = 7, shape: str = "param", chunk: int = 4000,
            pool: frozenset[str] = frozenset(), pool_model: frozenset[str] = frozenset(),
            fixed_band: bool = False) -> dict:  # fmt: skip
        hn, g = len(self.hs), len(self.names)
        dz = np.empty((draws, hn, 2), dtype=np.float32)
        dice_miss = np.zeros((draws, hn, g), dtype=bool)
        vol_miss = np.zeros((draws, hn, g), dtype=bool)
        fb = factor(n_band, n_cand)
        se = sqrt(1 / n_band + 1 / n_cand)
        lam = {f: sqrt(max(self.rho[f], 0.0)) for f in ("disp", "dice", "vol")}
        n = n_band + n_cand
        for at in range(0, draws, chunk):
            d = min(chunk, draws - at)
            for hi, h in enumerate(self.hs):
                k = len(h["keys"])
                cols = [self.col[x] for x in h["keys"]]
                f = rng.standard_normal((d, n, 1)) if model == "fac" else None

                def noise(m: int, fam: str, f: np.ndarray | None = f, d: int = d) -> np.ndarray:
                    e = rng.standard_normal((d, n, m))
                    if f is None:
                        return e
                    return lam[fam] * f + sqrt(1 - lam[fam] ** 2) * e

                # displacements: the pair with its correlation (in the factor model the factor's loading
                # gives it), larger z worse
                if f is None:
                    e = rng.standard_normal((d, n, 2))
                    e[:, :, 1] = self.r_disp * e[:, :, 0] + sqrt(1 - self.r_disp**2) * e[:, :, 1]
                else:
                    e = noise(2, "disp")
                mu, sd = h["disp"].mean(0), h["disp"].std(0, ddof=1)
                x = mu + sd * e
                # Dice: smaller worse (the noise's sign turned), capped at 1
                cm, cs = h["dice"].mean(0), h["dice"].std(0, ddof=1)
                c = np.minimum(cm - cs * noise(k, "dice"), 1.0)
                # signed volume differences
                if shape == "folded":
                    v = np.abs(h["vol"]).mean(0) / sqrt(2 / np.pi) * noise(k, "vol")
                else:
                    vm, vs = h["vol"].mean(0), h["vol"].std(0, ddof=1)
                    # ``pool_model``: a pair's two structures drawn alike, from their twelve band values together
                    # (the model in which a jump FreeSurfer's six runs showed on one side can happen on the other)
                    for key in pool_model:
                        pair = [h["keys"].index(x) for x in pair_of(key) if x in h["keys"]]
                        if len(pair) == 2:
                            both = np.concatenate([h["vol"][:, pair[0]], h["vol"][:, pair[1]]])
                            vm[pair], vs[pair] = both.mean(), both.std(ddof=1)
                    v = vm + vs * noise(k, "vol")
                if (
                    fixed_band
                ):  # the band as measured (the limits of the trial itself), the candidate drawn
                    x[:, :n_band], c[:, :n_band], v[:, :n_band] = h["disp"], h["dice"], h["vol"]
                xc, cc, vc = x[:, n_band:], c[:, n_band:], v[:, n_band:]
                for w in worse:
                    xc, cc, vc = w(h, xc, cc, vc)
                band_x, band_c, band_v = x[:, :n_band], c[:, :n_band], np.abs(v[:, :n_band])
                sd_x = band_x.std(1, ddof=1)
                with np.errstate(divide="ignore", invalid="ignore"):
                    z = (xc.mean(1) - band_x.mean(1)) / (sd_x * se)
                z = np.where(
                    sd_x > 0, z, np.where(xc.mean(1) > band_x.mean(1) + 1e-12, np.inf, -np.inf)
                )
                dz[at : at + d, hi] = z
                lim_c = np.minimum(FLOOR_DICE, band_c.min(1))
                dice_miss[at : at + d, hi, cols] = cc.mean(1) < lim_c - 1e-12
                lim_v = band_v.mean(1) + fb * band_v.std(1, ddof=1)
                # ``pool``: a structure's volume limit from its own and its homologue's band values together
                # (rule B with twice the band's runs), the structures named and their homologues
                for key in pool:
                    pair = [h["keys"].index(k) for k in pair_of(key) if k in h["keys"]]
                    if len(pair) == 2:
                        both = np.concatenate(
                            [band_v[:, :, pair[0]], band_v[:, :, pair[1]]], axis=1
                        )
                        lim = both.mean(1) + factor(2 * n_band, n_cand) * both.std(1, ddof=1)
                        lim_v[:, pair[0]] = lim
                        lim_v[:, pair[1]] = lim
                vol_miss[at : at + d, hi, cols] = np.abs(vc).mean(1) > lim_v + 1e-9
        return {"dz": dz, "dice": dice_miss, "vol": vol_miss, "df": n_band - 1}


def pair_of(key: str) -> tuple[str, str]:
    """A left structure and its right homologue (either given)."""
    k = int(key)
    left = k if k in HOMOLOGUES else next(a for a, b in HOMOLOGUES.items() if b == k)
    return str(left), str(HOMOLOGUES[left])


# ---------------------------------------------------------------- the worse programs


def w_scale(s: float, disp: bool = True, labels: bool = True, only: set[int] | None = None):
    def apply(h, xc, cc, vc):
        if disp:
            xc = s * xc
        if labels:
            m = np.array([only is None or int(k) in only for k in h["keys"]])
            cc = np.where(m, 1 - s * (1 - cc), cc)
            vc = np.where(m, s * vc, vc)
        return xc, cc, vc

    return apply


def w_bias(key: str, b: float):
    def apply(h, xc, cc, vc):
        if key not in h["keys"]:
            return xc, cc, vc
        j = h["keys"].index(key)
        sign = 1.0 if h["vol"][:, j].mean() >= 0 else -1.0
        vc = vc.copy()
        vc[..., j] += sign * b * np.abs(h["vol"][:, j]).mean()
        return xc, cc, vc

    return apply


# ---------------------------------------------------------------- the designs


def parse(design: str) -> dict:
    out = {"Dq": None, "Dk": None, "S": None}
    for part in design.split():
        name, *vals = part.split(":")
        out[name] = [float(v) for v in vals]
    return out


def verdict(dz: np.ndarray, dice: np.ndarray, vol: np.ndarray, df: int, design: dict) -> np.ndarray:
    """Whether each draw (first axis) passes the design: ``dz`` (..., heads, 2), the misses (..., heads, g)."""
    ok = np.ones(dz.shape[0], dtype=bool)
    worst = dz.max(-1)  # a head's displacement passes when both measures do
    if design["Dq"] is not None:
        ok &= np.all(worst <= stats.t.ppf(design["Dq"][0], df), axis=-1)
    if design["Dk"] is not None:
        n_out, level = int(design["Dk"][0]), design["Dk"][1]
        ok &= (worst > stats.t.ppf(0.95, df)).sum(-1) <= n_out
        ok &= np.all(worst <= stats.t.ppf(level, df), axis=-1)
    if design["S"] is not None:
        c, r = int(design["S"][0]), int(design["S"][1])
        miss = dice | vol
        ok &= np.all(miss.sum(-1) <= c, axis=-1)
        ok &= np.all(miss.sum(-2) < r, axis=-1)
    return ok


def every_check(sim: dict) -> np.ndarray:
    """§6.3's rule until now: every check of every head passes (rule B at 0.95, no miss)."""
    return verdict(sim["dz"], sim["dice"], sim["vol"], sim["df"], parse("Dq:0.95 S:0:1"))


# ---------------------------------------------------------------- FreeSurfer against itself


def leave_one_out(sim: Sim) -> dict:
    """Per head and left-out run ``j``: the one-run candidate ``p<j>`` against the other five (rule B for five
    and one; Dice against min(0.95, smallest of five))."""
    hn, g = len(sim.hs), len(sim.names)
    dz = np.empty((hn, 6, 2))
    dice = np.zeros((hn, 6, g), dtype=bool)
    vol = np.zeros((hn, 6, g), dtype=bool)
    fb, se = factor(5, 1), sqrt(1 / 5 + 1)
    for hi, h in enumerate(sim.hs):
        cols = [sim.col[x] for x in h["keys"]]
        for j in range(6):
            rest = [i for i in range(6) if i != j]
            x = h["disp"][rest]
            sd = x.std(0, ddof=1)
            dz[hi, j] = (h["disp"][j] - x.mean(0)) / (sd * se)
            lim_c = np.minimum(FLOOR_DICE, h["dice"][rest].min(0))
            dice[hi, j, cols] = h["dice"][j] < lim_c - 1e-12
            a = np.abs(h["vol"])
            lim_v = a[rest].mean(0) + fb * a[rest].std(0, ddof=1)
            vol[hi, j, cols] = a[j] > lim_v + 1e-9
    return {"dz": dz, "dice": dice, "vol": vol, "df": 4}


def loo_pass(loo: dict, design: dict) -> float:
    """The fraction of the 6^6 choices of one left-out run per head that the design passes."""
    hn = loo["dz"].shape[0]
    choice = np.array(list(itertools.product(range(6), repeat=hn)))
    idx = np.arange(hn)
    dz = loo["dz"][idx, choice]  # (choices, heads, 2)
    dice = loo["dice"][idx, choice]
    vol = loo["vol"][idx, choice]
    return float(verdict(dz, dice, vol, loo["df"], design).mean())


# ---------------------------------------------------------------- the report


def p_pass(sim: dict, design: dict) -> float:
    return float(verdict(sim["dz"], sim["dice"], sim["vol"], sim["df"], design).mean())


DESIGNS = (
    "Dq:0.995 S:9:4", "Dk:2:0.995 S:9:4", "Dk:2:0.999 S:9:4", "Dk:2:0.999 S:10:4", "Dk:2:0.999 S:11:4",
    "Dk:2:0.9995 S:10:4", "Dk:2:0.9995 S:11:4", "Dk:2:0.9995 S:12:4", "Dq:0.9995 S:11:4", "Dk:1:0.9995 S:11:4",
    "Dk:2:0.9995 S:11:3", "Dk:2:0.9995 S:11:5",
)  # fmt: skip


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--draws", type=int, default=100_000)
    ap.add_argument("--power-draws", type=int, default=20_000)
    ap.add_argument("--seed", type=int, default=20261220)
    ap.add_argument("--design", default="")
    ap.add_argument("--shape", choices=("param", "folded"), default="param")
    ap.add_argument("--band", default=str(HERE / "band.json"))
    ap.add_argument(
        "--pool", default="", help="left structures whose volume limit pools the homologue's (2,3)"
    )
    ap.add_argument(
        "--pool-model", default="", help="left structures drawn alike with their homologue (2,3)"
    )
    ap.add_argument(
        "--fixed-band",
        action="store_true",
        help="the band as measured; only the candidate's runs drawn",
    )
    a = ap.parse_args()
    rng = np.random.default_rng(a.seed)
    hs = load(Path(a.band))
    rho = pooled(hs)
    sim = Sim(hs, rho)
    if a.pool or a.pool_model or a.fixed_band:
        pool = frozenset(a.pool.split(",")) if a.pool else frozenset()
        pm = frozenset(a.pool_model.split(",")) if a.pool_model else frozenset()
        run0 = sim.run

        def run1(*x, **k):  # the options for every simulation of the six-against-seven trial
            if k.get("n_band", 6) == 6:
                k = dict(k, pool=pool, pool_model=pm, fixed_band=a.fixed_band)
            return run0(*x, **k)

        sim.run = run1  # type: ignore[method-assign]
    print(f"heads {len(hs)}; structures judged {sum(len(h['keys']) for h in hs)}; pooled correlations "
          + ", ".join(f"{k} {v:.3f}" for k, v in rho.items())
          + f"; the displacements' pair {sim.r_disp:.3f}; volume shape: {a.shape}; draws {a.draws} (as good), "
          f"{a.power_draws} (worse)")  # fmt: skip
    h0 = {m: sim.run(rng, a.draws, m, shape=a.shape) for m in ("ind", "fac")}
    loo = leave_one_out(sim)
    m_loo = {
        m: sim.run(rng, a.draws // 2, m, n_band=5, n_cand=1, shape=a.shape) for m in ("ind", "fac")
    }
    t95 = stats.t.ppf(0.95, 5)
    for m, x in h0.items():
        miss = (x["dice"] | x["vol"]).sum(-1)
        print(f"[as good, {m}] per head: structures with a miss mean {miss.mean():.2f} (sd {miss.std():.2f}; "
              f"Dice {x['dice'].sum(-1).mean():.2f}, volumes {x['vol'].sum(-1).mean():.2f}); displacements "
              f"outside rule B {(x['dz'].max(-1) > t95).mean():.3f}; every check of the six heads passes "
              f"{every_check(x).mean():.2e}")  # fmt: skip
    lm = (loo["dice"] | loo["vol"]).sum(-1)
    print(f"[FreeSurfer against itself, one run against five] per head and run: structures with a miss mean "
          f"{lm.mean():.2f} (sd {lm.std():.2f}; Dice {loo['dice'].sum(-1).mean():.2f}, volumes "
          f"{loo['vol'].sum(-1).mean():.2f}); the models for that configuration: "
          + ", ".join(f"{m} {(x['dice'] | x['vol']).sum(-1).mean():.2f} (sd {(x['dice'] | x['vol']).sum(-1).std():.2f})"
                      for m, x in m_loo.items()))  # fmt: skip
    worse = {
        "scale x1.25": (w_scale(1.25),), "scale x1.5": (w_scale(1.5),), "scale x2": (w_scale(2.0),),
        "displacement x1.25": (w_scale(1.25, labels=False),),
        "displacement x1.5": (w_scale(1.5, labels=False),),
        "left x1.5": (w_scale(1.5, disp=False, only=LEFT),),
        "left x1.25": (w_scale(1.25, disp=False, only=LEFT),),
    }  # fmt: skip
    pw = {name: sim.run(rng, a.power_draws, "fac", w, shape=a.shape) for name, w in worse.items()}
    common = [k for k in sim.names if all(k in h["keys"] for h in hs)]
    bias = {b: {k: sim.run(rng, max(1000, a.power_draws // 10), "ind", (w_bias(k, b),), shape=a.shape)
                for k in common} for b in (2.0, 3.0)}  # fmt: skip
    designs = [a.design] if a.design else list(DESIGNS)
    print("design | as good: independent, one factor | FreeSurfer against itself: real (models) | worse, "
          "P(pass): " + ", ".join(worse) + ", bias +2 and +3 in one structure (mean over the "
          f"{len(common)} structures judged on every head; smallest-largest)")  # fmt: skip
    for ds in designs:
        d = parse(ds)
        b = {x: [p_pass(s, d) for s in bias[x].values()] for x in bias}
        print(f"  {ds:<18} | {p_pass(h0['ind'], d):.4f} {p_pass(h0['fac'], d):.4f} | {loo_pass(loo, d):.4f} "
              f"({p_pass(m_loo['ind'], d):.4f} {p_pass(m_loo['fac'], d):.4f}) | "
              + " ".join(f"{p_pass(s, d):.3f}" for s in pw.values())
              + "".join(f" {np.mean(v):.3f} ({min(v):.3f}-{max(v):.3f})" for v in b.values()))  # fmt: skip
        if a.design:
            print("  bias +2 / +3, P(pass) per structure: " + ", ".join(
                f"{k} {b[2.0][i]:.2f}/{b[3.0][i]:.2f}" for i, k in enumerate(common)))  # fmt: skip
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
