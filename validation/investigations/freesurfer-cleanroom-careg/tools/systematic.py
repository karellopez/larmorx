# SPDX-License-Identifier: Apache-2.0
"""Is a candidate's morph SYSTEMATICALLY apart from FreeSurfer's on a head, or only more (or less) spread? (relay 36)
Per node, D = the mean of the candidate's seven final positions (a trial tag's runs on the recorded inputs and `p1`
to `p6`) minus the mean of FreeSurfer's seven on the same inputs (mm), against the noise of that difference (the two
groups' spreads over sqrt 7). A method difference shows as nodes beyond three noise and a ratio of means above 1;
the groups' own spreads show how much each program moves under the same input perturbations.

    python -P systematic.py nodes  --head <head> --tag <tag> [--top 15]   # the brain, and per node label
    python -P systematic.py shells --head <head> --tag <tag>   # per shell of distance from the brain mask's edge
    python -P systematic.py labels --head <head> --tag <tag> --labels 3,42,2,41   # per run: radial shift, intensity
    python -P systematic.py rough  --tag <tag> [--heads <heads>] [--per-run]      # the morphs' fine-scale roughness

It reads only the open tool's readers (compare.py) and the runs' morphs, labels and inputs.
"""

import argparse
import statistics as st
import sys
from pathlib import Path

import numpy as np
from scipy import ndimage

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare

HEADS = ["ds000005-sub-01", "ds000228-sub-pixar008", "ds002422-sub-02", "ds004173-sub-603309",
         "ds005003-sub-RS001", "ds005454-sub-16"]  # fmt: skip
RUNS = ["recorded", "p1", "p2", "p3", "p4", "p5", "p6"]


def morph_path(head: str, variant: str) -> Path:
    if variant == "recorded":
        return compare.subject_mri(head) / "transforms" / "talairach.m3z"
    return compare.work(head, variant) / "mri" / "transforms" / "talairach.m3z"


def setup(head: str):
    mri = compare.subject_mri(head)
    ref = compare.read_m3z(mri / "transforms" / "talairach.m3z")
    mask, sizes, _ = compare.read_mgz(mri / "brainmask.mgz")
    lab = np.frombuffer(ref["tags"][12], dtype=">i4").reshape(ref["dims"])
    idx = np.rint(ref["pos"]).astype(np.int64)
    inside = np.all((idx >= 0) & (idx < np.array(mask.shape)), axis=-1)
    brain = np.zeros(lab.shape, dtype=bool)
    sel = np.nonzero(inside)
    brain[sel] = mask[idx[sel][:, 0], idx[sel][:, 1], idx[sel][:, 2]] > 0
    return argparse.Namespace(
        ref=ref, mask=mask, sizes=sizes, lab=lab, idx=idx, inside=inside, brain=brain
    )


def groups(head: str, tag: str, use: np.ndarray, sizes) -> tuple[np.ndarray, np.ndarray]:
    def pos(v: str) -> np.ndarray:
        return compare.read_m3z(morph_path(head, v))["pos"][use] * sizes

    f = np.stack([pos(r) for r in RUNS])
    c = np.stack([pos(compare.cand_variant(tag, r)) for r in RUNS])
    return f, c


def measures(f: np.ndarray, c: np.ndarray):
    mf, mc = f.mean(0), c.mean(0)
    d = mc - mf
    n = len(RUNS)
    noise = np.sqrt(
        ((f - mf) ** 2).sum(-1).sum(0) / (n - 1) / n + ((c - mc) ** 2).sum(-1).sum(0) / (n - 1) / n
    )
    spread_f = np.sqrt(((f - mf) ** 2).sum(-1).mean(0))
    spread_c = np.sqrt(((c - mc) ** 2).sum(-1).mean(0))
    return mf, d, noise, spread_f, spread_c


def radial(mf: np.ndarray, centre: np.ndarray) -> np.ndarray:
    r = mf - centre
    return r / np.maximum(np.linalg.norm(r, axis=-1, keepdims=True), 1e-9)


def nodes(a: argparse.Namespace) -> None:
    g = setup(a.head)
    sizes, lab, brain = g.sizes, g.lab, g.brain
    f, c = groups(a.head, a.tag, brain, sizes)
    mf, d, noise, sf, sc = measures(f, c)
    labels = lab[brain]
    cen = mf.mean(0)
    dr = (d * radial(mf, cen)).sum(-1)
    nd = np.linalg.norm(d, axis=-1)
    left = mf[:, 0] > cen[0]
    print(f"{a.head} {a.tag}: {int(brain.sum())} brain nodes; |D| mean {nd.mean():.3f} mm, noise {noise.mean():.3f}, "
          f"ratio of means {nd.mean() / noise.mean():.2f}; nodes with |D| > 3 noise {(nd > 3 * noise).mean():.3f}; "
          f"spread FreeSurfer {sf.mean():.3f}, candidate {sc.mean():.3f} mm")  # fmt: skip
    print(f"  mean D (x y z, mm) left {d[left].mean(0).round(3)} right {d[~left].mean(0).round(3)}; mean radial "
          f"left {dr[left].mean():+.3f} right {dr[~left].mean():+.3f}")  # fmt: skip
    rows = []
    for lb in np.unique(labels):
        m = labels == lb
        if m.sum() < 50:
            continue
        rl = dr[m & left].mean() if (m & left).any() else 0.0
        rr = dr[m & ~left].mean() if (m & ~left).any() else 0.0
        rows.append((int(lb), int(m.sum()), nd[m].mean(), noise[m].mean(), rl, rr, (nd[m] > 3 * noise[m]).mean(),
                     sf[m].mean(), sc[m].mean()))  # fmt: skip
    rows.sort(key=lambda r: -r[1] * (r[2] - r[3]))
    print(
        "  label nodes |D| noise ratio radial-left radial-right share>3noise spread-FS spread-candidate"
    )
    for r in rows[: a.top]:
        print(f"  {r[0]:5d} {r[1]:6d} {r[2]:.3f} {r[3]:.3f} {r[2] / r[3]:5.2f} {r[4]:+.3f} {r[5]:+.3f} {r[6]:.3f} "
              f"{r[7]:.3f} {r[8]:.3f}")  # fmt: skip


SHELLS = [(-60, -30), (-30, -15), (-15, -8), (-8, -4), (-4, -2), (-2, 0), (0, 2), (2, 4), (4, 8), (8, 15),
          (15, 30), (30, 200)]  # fmt: skip


def shells(a: argparse.Namespace) -> None:
    g = setup(a.head)
    ref, mask, sizes, idx, inside = g.ref, g.mask, g.sizes, g.idx, g.inside
    m = mask > 0
    sd = ndimage.distance_transform_edt(m) - ndimage.distance_transform_edt(~m)
    dist = np.full(ref["dims"], np.nan)
    sel = np.nonzero(inside)
    dist[sel] = sd[idx[sel][:, 0], idx[sel][:, 1], idx[sel][:, 2]]
    f, c = groups(a.head, a.tag, inside, sizes)
    mf, d, noise, sf, sc = measures(f, c)
    dd = dist[inside]
    dr = (d * radial(mf, mf[dd > 0].mean(0))).sum(-1)
    nd = np.linalg.norm(d, axis=-1)
    print(f"{a.head} {a.tag}: shell (voxels from the mask's edge, + inside) nodes |D| noise ratio share>3noise "
          "radial(D) spread-FS spread-candidate")  # fmt: skip
    for lo, hi in SHELLS:
        k = (dd >= lo) & (dd < hi)
        if k.sum():
            print(f"  [{lo:4d},{hi:4d}) {int(k.sum()):7d} {nd[k].mean():.3f} {noise[k].mean():.3f} "
                  f"{nd[k].mean() / noise[k].mean():5.2f} {(nd[k] > 3 * noise[k]).mean():.3f} {dr[k].mean():+.3f} "
                  f"{sf[k].mean():.3f} {sc[k].mean():.3f}")  # fmt: skip


def labels_(a: argparse.Namespace) -> None:
    g = setup(a.head)
    sizes, lab, brain = g.sizes, g.lab, g.brain
    mri = compare.subject_mri(a.head)
    data = {}
    for side in ("FS", "candidate"):
        for r in RUNS:
            v = r if side == "FS" else compare.cand_variant(a.tag, r)
            p = compare.read_m3z(morph_path(a.head, v))["pos"][brain]
            if v == "recorded":
                norm = mri / "norm.mgz"
            else:
                w = compare.work(a.head, v)
                norm = next(
                    x
                    for x in (w / "label" / "mri" / "norm.mgz", w / "mri" / "norm.mgz")
                    if x.is_file()
                )
            data[(side, r)] = (p, compare.read_mgz(norm)[0].astype(np.float64))
    mf = np.mean([data[("FS", r)][0] for r in RUNS], axis=0)
    rad = radial(mf, mf.mean(0))
    labels = lab[brain]
    for lb in (int(x) for x in a.labels.split(",")):
        k = labels == lb
        res = {"FS": [], "candidate": []}
        for (side, _), (p, img) in data.items():
            shift = (((p[k] - mf[k]) * sizes) * rad[k]).sum(-1).mean()
            inten = ndimage.map_coordinates(img, p[k].T, order=1, mode="nearest").mean()
            res[side].append((shift, inten))

        def t(x: list[float], y: list[float]) -> float:
            return (st.mean(y) - st.mean(x)) / np.sqrt(
                st.variance(x) / len(x) + st.variance(y) / len(y)
            )

        fr, cr = [x[0] for x in res["FS"]], [x[0] for x in res["candidate"]]
        fi, ci = [x[1] for x in res["FS"]], [x[1] for x in res["candidate"]]
        print(f"label {lb} ({int(k.sum())} nodes): radial shift FS {st.mean(fr):+.4f} (sd {st.stdev(fr):.4f}), "
              f"candidate {st.mean(cr):+.4f} (sd {st.stdev(cr):.4f}), t {t(fr, cr):+.2f}; intensity at the nodes FS "
              f"{st.mean(fi):.3f} (sd {st.stdev(fi):.3f}), candidate {st.mean(ci):.3f} (sd {st.stdev(ci):.3f}), "
              f"t {t(fi, ci):+.2f}")  # fmt: skip


def rough(a: argparse.Namespace) -> None:
    for h in a.heads.split(",") if a.heads else HEADS:
        g = setup(h)
        core = g.brain.copy()
        for ax in range(3):
            sl = [slice(None)] * 3
            for end in (0, -1):
                sl[ax] = end
                core[tuple(sl)] = False

        def meas(v: str, h: str = h, sizes=g.sizes, core=core) -> tuple[float, float, float]:
            p = compare.read_m3z(morph_path(h, v))["pos"] * sizes
            lap = -6 * p.copy()
            for ax in range(3):
                lap += np.roll(p, 1, axis=ax) + np.roll(p, -1, axis=ax)
            vx, vy, vz = (np.roll(p, -1, ax) - p for ax in range(3))
            vol = (np.cross(vy, vz) * vx).sum(-1)[core]
            q = vol / np.median(np.abs(vol))
            return (
                float((lap[core] ** 2).sum(-1).mean()),
                float((q < 0.3).mean() * 1e3),
                float(np.percentile(q, 0.1)),
            )

        out = []
        for side, names in (
            ("FS", RUNS),
            ("candidate", [compare.cand_variant(a.tag, r) for r in RUNS]),
        ):
            m = [meas(v) for v in names]
            if a.per_run:
                for v, x in zip(names, m, strict=True):
                    print(f"   {v:16} laplacian^2 {x[0]:.4f}, ratio < 0.3 per mille {x[1]:.2f}, 0.1th percentile "
                          f"{x[2]:.3f}")  # fmt: skip
            out.append(f"{side}: laplacian^2 {st.mean(x[0] for x in m):.4f} [{min(x[0] for x in m):.4f}-"
                       f"{max(x[0] for x in m):.4f}], ratio < 0.3 per mille {st.mean(x[1] for x in m):.2f}, "
                       f"0.1th percentile {st.mean(x[2] for x in m):.3f}")  # fmt: skip
        print(h[:8], " | ".join(out))


def main() -> int:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name, fn in (("nodes", nodes), ("shells", shells), ("labels", labels_)):
        p = sub.add_parser(name)
        p.add_argument("--head", required=True)
        p.add_argument("--tag", required=True)
        p.set_defaults(fn=fn)
        if name == "nodes":
            p.add_argument("--top", type=int, default=15)
        if name == "labels":
            p.add_argument("--labels", required=True)
    p = sub.add_parser("rough")
    p.add_argument("--tag", required=True)
    p.add_argument("--heads", default="")
    p.add_argument("--per-run", action="store_true")
    p.set_defaults(fn=rough)
    a = ap.parse_args()
    a.fn(a)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
