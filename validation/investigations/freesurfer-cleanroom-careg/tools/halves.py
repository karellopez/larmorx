# SPDX-License-Identifier: Apache-2.0
"""Is a candidate's morph shifted against FreeSurfer's in one half of the brain? (relay 39, the left lean)

    python -P halves.py shifts --tags r36,r38 [--heads <heads>]
        per head: the mean SIGNED difference (candidate minus FreeSurfer's run on the same inputs, mm) of the brain
        nodes' positions, in the left and the right half, along three directions (away from the midline, to the front,
        up), over all runs of the tags; beside it the same between FreeSurfer's runs (every pair of recorded, p1..p6);
        then over the heads, with t over the heads.
    python -P halves.py atlas --tags r36,r38 [--blur 2] [--save <file.npz>]
        node by node in the atlas's grid, where the heads lie on each other: per head the mean candidate position minus
        the mean FreeSurfer position (mm), smoothed over the grid (sd <blur> nodes); its mean over the heads and t over
        the heads; by half how many nodes pass |t| (every direction), against every flip of the heads' signs (2^5) and
        against FreeSurfer's own runs split in two groups the same way.
    python -P halves.py steps --cand <tag> [--runs first-n1,first-n2] [--heads <heads>]
        deterministic runs of a few steps (`fs-<run>` or `exp-<run>` against `cand-<tag>-<run>`): the nodes' positions,
        FreeSurfer's against the candidate's, by half: the size of the move, of the difference, its signed mean.

It reads only the open tool's readers (compare.py) and the runs' morphs; no program runs.
"""

import argparse
import itertools
import sys
from pathlib import Path

import numpy as np
from scipy import ndimage

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare as cmp

HEADS = ["ds000005-sub-01", "ds000228-sub-pixar008", "ds002422-sub-02", "ds004173-sub-603309",
         "ds005003-sub-RS001", "ds005454-sub-16"]  # fmt: skip
RUNS = ["recorded", "p1", "p2", "p3", "p4", "p5", "p6"]
NAMES = ["lateral", "front", "up"]


def morph(head: str, variant: str) -> dict:
    if variant == "recorded":
        return cmp.read_m3z(cmp.subject_mri(head) / "transforms" / "talairach.m3z")
    return cmp.read_m3z(cmp.work(head, variant) / "mri" / "transforms" / "talairach.m3z")


class Head:
    """A head's recorded morph: its brain nodes, which half each lies in, the signs of the three directions."""

    def __init__(self, head: str) -> None:
        self.name = head
        ref = morph(head, "recorded")
        mask, sizes, _ = cmp.read_mgz(cmp.subject_mri(head) / "brainmask.mgz")
        self.sizes = np.asarray(sizes)
        self.labels = np.frombuffer(ref["tags"][12], dtype=">i4").reshape(ref["dims"]).astype(int)
        idx = np.rint(ref["pos"]).astype(np.int64)
        inside = np.all((idx >= 0) & (idx < np.array(mask.shape)), axis=-1)
        self.brain = np.zeros(inside.shape, bool)
        sel = np.nonzero(inside)
        self.brain[sel] = mask[idx[sel][:, 0], idx[sel][:, 1], idx[sel][:, 2]] > 0
        # the conformed grid (recon-all's): voxel x grows to the left, y down, z to the front
        gx = np.arange(ref["dims"][0])[:, None, None] * np.ones(ref["dims"])
        lft, rgt = gx[self.labels == 2].mean(), gx[self.labels == 41].mean()
        mid = (lft + rgt) / 2
        self.left = (gx > mid) if lft > rgt else (gx < mid)
        xl, xr = (
            ref["pos"][self.labels == 2][:, 0].mean(),
            ref["pos"][self.labels == 41][:, 0].mean(),
        )
        self.x_left = 1.0 if xl > xr else -1.0

    def directions(self, d: np.ndarray, left: bool) -> np.ndarray:
        """Mean of the vectors ``d`` (voxel axes, mm) as (away from the midline, front, up)."""
        m = d.reshape(-1, 3).mean(0)
        s = self.x_left if left else -self.x_left
        return np.array([s * m[0], m[2], -m[1]])


def shifts(a: argparse.Namespace) -> None:
    tags = a.tags.split(",")
    per: dict[str, list[np.ndarray]] = {}
    for name in a.heads.split(","):
        h = Head(name)
        halves = [h.brain & h.left, h.brain & ~h.left]
        fs = {r: morph(name, r)["pos"] for r in RUNS}
        fs_m = np.stack([[(p[m] * h.sizes).mean(0) for m in halves] for p in fs.values()])

        def signed(v: np.ndarray, h: Head = h) -> np.ndarray:
            return np.stack([h.directions(v[k][None], k == 0) for k in (0, 1)])

        fpairs = np.stack(
            [signed(fs_m[j] - fs_m[i]) for i, j in itertools.combinations(range(len(RUNS)), 2)]
        )
        sd_fs = fs_m.std(0, ddof=1)
        sd_fs = np.stack([sd_fs[k][[0, 2, 1]] for k in (0, 1)])
        rows = {}
        for t in tags:
            rows[t] = np.stack([signed(np.stack([(morph(name, cmp.cand_variant(t, r))["pos"][m] * h.sizes).mean(0)
                                                 for m in halves]) - fs_m[i]) for i, r in enumerate(RUNS)])  # fmt: skip
        print(f"{name}: signed mean difference (mm), left / right half")
        print("  FreeSurfer's pairs, root mean square: " + "; ".join(
            f"{n} {np.sqrt((fpairs[:, 0, c] ** 2).mean()):.4f} / {np.sqrt((fpairs[:, 1, c] ** 2).mean()):.4f}"
            for c, n in enumerate(NAMES)))  # fmt: skip
        for t, v in rows.items():
            se = v.std(0, ddof=1) / len(v) ** 0.5
            print(f"  {t}, mean over {len(v)} runs (its standard error): " + "; ".join(
                f"{n} {v[:, 0, c].mean():+.4f} ({se[0, c]:.4f}) / {v[:, 1, c].mean():+.4f} ({se[1, c]:.4f})"
                for c, n in enumerate(NAMES)))  # fmt: skip
            per.setdefault(t, []).append(v.mean(0))
        per.setdefault("all", []).append(np.mean([v.mean(0) for v in rows.values()], axis=0))
        del fs
    print("over the heads: mean (t over the heads), left / right half, and left minus right")
    for t, v in per.items():
        x = np.stack(v)
        n = len(x)

        def tt(q: np.ndarray, n: int = n) -> str:
            return f"{q.mean():+.4f} ({q.mean() / max(q.std(ddof=1) / n**0.5, 1e-9):+.1f})"

        print(f"  {t}: " + "; ".join(f"{m} {tt(x[:, 0, c])} / {tt(x[:, 1, c])}, difference "
              f"{tt(x[:, 0, c] - x[:, 1, c])}" for c, m in enumerate(NAMES)))  # fmt: skip


def smooth(d: np.ndarray, sd: float) -> np.ndarray:
    return (
        np.stack([ndimage.gaussian_filter(d[..., c], sd, mode="nearest") for c in range(3)], -1)
        if sd
        else d
    )


def atlas(a: argparse.Namespace) -> None:
    tags = a.tags.split(",")
    diffs, nulls, brains, left, lab = [], [], [], None, None
    for name in a.heads.split(","):
        h = Head(name)
        fs = [morph(name, r)["pos"].astype(np.float32) * h.sizes.astype(np.float32) for r in RUNS]
        mf = np.mean(fs, 0)
        mc = np.zeros_like(mf)
        for t in tags:
            for r in RUNS:
                mc += morph(name, cmp.cand_variant(t, r))["pos"].astype(
                    np.float32
                ) * h.sizes.astype(np.float32)
        mc /= len(tags) * len(RUNS)
        diffs.append(smooth(mc - mf, a.blur))
        # FreeSurfer against itself: three runs against four, scaled to the noise of the comparison above
        half = np.mean(fs[1:4], 0) - np.mean([fs[0], *fs[4:]], 0)
        nulls.append(smooth(half, a.blur))
        brains.append(h.brain)
        left, lab = h.left, h.labels if lab is None else lab
        print(f"  {name}: read", flush=True)
    brain = np.mean(brains, 0) >= 0.99
    use = np.nonzero(brain)
    on_left = left[use]
    d = np.stack([x[use] for x in diffs])  # heads, nodes, 3
    z = np.stack([x[use] for x in nulls])
    n = len(d)
    signs = np.array([(1, *s) for s in itertools.product((1, -1), repeat=n - 1)], float)

    def tstat(x: np.ndarray, s: np.ndarray) -> np.ndarray:
        y = x * s[:, None, None]
        return y.mean(0) / np.maximum(y.std(0, ddof=1) / n**0.5, 1e-4)

    print(f"{len(on_left)} nodes in every head's brain ({int(on_left.sum())} left); mean over the heads of the mean "
          f"difference (mm), smoothed sd {a.blur} nodes")  # fmt: skip
    for what, x in (("candidate minus FreeSurfer", d), ("FreeSurfer, 3 runs minus 4", z)):
        m = x.mean(0)
        length = np.linalg.norm(m, axis=-1)
        print(f"  {what}: length mean left {length[on_left].mean():.4f} right {length[~on_left].mean():.4f}; signed "
              + "; ".join(f"axis {c}: left {m[on_left, c].mean():+.4f} right {m[~on_left, c].mean():+.4f}"
                          for c in range(3)))  # fmt: skip
        for lim in (4.0, 6.0, 10.0):
            counts = np.array([[(np.abs(tstat(x, s))[k] > lim).any(-1).mean() for k in (on_left, ~on_left)]
                               for s in signs])  # fmt: skip
            print(f"    nodes with |t| > {lim:g} in a direction: left {counts[0, 0]:.4f}, right {counts[0, 1]:.4f}; the "
                  f"{len(signs) - 1} other sign patterns: left {counts[1:, 0].mean():.4f} (at most {counts[1:, 0].max():.4f}), "
                  f"right {counts[1:, 1].mean():.4f} (at most {counts[1:, 1].max():.4f})")  # fmt: skip
    m, t = d.mean(0), tstat(d, signs[0])
    score = (np.linalg.norm(m, axis=-1)) * (np.abs(t).max(-1) > 4)
    labels = lab[use]
    print("  labels with the most mean difference at |t| > 4: label, nodes, share passing, mean difference there (voxel "
          "axes, mm)")  # fmt: skip
    rows = []
    for k in np.unique(labels):
        q = labels == k
        if q.sum() >= 100:
            p = q & (score > 0)
            rows.append(
                (
                    score[q].mean(),
                    k,
                    int(q.sum()),
                    p.sum() / q.sum(),
                    m[p].mean(0) if p.any() else m[q].mean(0),
                )
            )
    for r in sorted(rows, key=lambda r: -r[0])[:14]:
        print(f"    {r[1]:4d} {r[2]:6d} {r[3]:.3f} {np.round(r[4], 3)}")
    if a.save:
        np.savez_compressed(
            a.save, use=np.array(use), d=d.astype(np.float32), left=on_left, labels=labels
        )


def steps(a: argparse.Namespace) -> None:
    for name in a.heads.split(","):
        h = Head(name)
        for run in a.runs.split(","):
            fv = next((v for v in (f"fs-{run}", f"exp-{run}") if cmp.work(name, v).is_dir()), None)
            cv = next(
                (
                    v
                    for v in (f"cand-{a.cand}-{run}", f"cand-{a.cand}-exp-{run}")
                    if cmp.work(name, v).is_dir()
                ),
                None,
            )
            if fv is None or cv is None:
                continue
            f, c = morph(name, fv), morph(name, cv)
            fp, cp, fo = f["pos"] * h.sizes, c["pos"] * h.sizes, f["orig"] * h.sizes
            out = [f"{name} {run}:"]
            for k, m in (("left", h.brain & h.left), ("right", h.brain & ~h.left)):
                move, diff = fp[m] - fo[m], cp[m] - fp[m]
                ln = np.linalg.norm(diff, axis=-1)
                out.append(f"{k} move {np.linalg.norm(move, axis=-1).mean():.4f} difference mean {ln.mean():.2e} 99% "
                           f"{np.percentile(ln, 99):.2e} largest {ln.max():.2e} signed "
                           + "/".join(f"{v:+.1e}" for v in h.directions(diff, k == "left")))  # fmt: skip
            print("; ".join(out), flush=True)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("mode", choices=["shifts", "atlas", "steps"])
    ap.add_argument("--tags", default="r36,r38")
    ap.add_argument("--heads", default=",".join(HEADS))
    ap.add_argument("--blur", type=float, default=2.0)
    ap.add_argument("--save", default="")
    ap.add_argument("--cand", default="r38")
    ap.add_argument("--runs", default="first-n1,first-n2")
    a = ap.parse_args()
    {"shifts": shifts, "atlas": atlas, "steps": steps}[a.mode](a)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
