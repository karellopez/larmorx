# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's step SIZES in a run of a few steps, from its final morph alone (relay 39).

A short run (`-levels 1 -N k`) moves the nodes by at most four times k steps, each a size times a direction. The candidate's
own run of the same call gives its positions after every step (`LARMORX_CAREG_DUMP_STEPS=<folder>`), so its moves `m_j`; the
nodes' difference between FreeSurfer's final positions and the candidate's is then, to first order, `sum_j x_j m_j`, and the
least squares `x_j` over all nodes says how much longer (or shorter) FreeSurfer's step j was. What the fit leaves is the
difference in the steps' DIRECTIONS: its size and its signed mean by half of the brain (a term treating one side otherwise
would show there).

    python -P step_sizes.py <folder of a candidate run (steps/, run.err)> --head <head> --run first-n2 [--vertices]

`--vertices` prints, for every searched step whose parabola was fitted, the vertex from the traced pairs under the two orders
of the single-precision products (the spec's §4.7 "The fit's arithmetic" and relay 36's), each with its spread when the
values move by at most one unit of their last single-precision digit, beside FreeSurfer's size from the fit.
"""

import argparse
import re
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import halves

cmp = halves.cmp
F = np.float32


def inv3(m: np.ndarray) -> np.ndarray:
    """VNL's closed-form inverse of a 3 x 3 float matrix, its operations in the crate's order
    (`larmorx_core::vnl_fixed`)."""
    a = m.astype(F)
    s = F(F(F(a[0, 0] * a[1, 1]) * a[2, 2]) - F(F(a[0, 0] * a[2, 1]) * a[1, 2]))
    s = F(s - F(F(a[1, 0] * a[0, 1]) * a[2, 2]))
    s = F(s + F(F(a[2, 1] * a[1, 0]) * a[0, 2]))
    s = F(s + F(F(a[0, 1] * a[2, 0]) * a[1, 2]))
    r = F(F(1) / F(s - F(F(a[1, 1] * a[2, 0]) * a[0, 2])))

    def e(p: tuple, q: tuple, u: tuple, v: tuple) -> np.float32:
        return F(F(F(a[p] * a[q]) - F(a[u] * a[v])) * r)

    return np.array([[e((1, 1), (2, 2), (1, 2), (2, 1)), e((2, 1), (0, 2), (2, 2), (0, 1)), e((1, 2), (0, 1), (1, 1), (0, 2))],
                     [e((1, 2), (2, 0), (2, 2), (1, 0)), e((2, 2), (0, 0), (0, 2), (2, 0)), e((0, 2), (1, 0), (1, 2), (0, 0))],
                     [e((2, 1), (1, 0), (1, 1), (2, 0)), e((2, 0), (0, 1), (2, 1), (0, 0)), e((1, 1), (0, 0), (0, 1), (1, 0))]],
                    F)  # fmt: skip


def vertex(t: np.ndarray, y: np.ndarray, pinv: bool) -> np.ndarray:
    """The vertex for a batch of values ``y`` (n, 5) at the sizes ``t`` (5), in single precision."""
    rows = np.stack([(t * t).astype(F), (2 * t).astype(F), np.ones(5, F)], -1)
    m = np.zeros((3, 3), F)
    v = np.zeros((len(y), 3), F)
    for r in range(5):
        m += rows[r][:, None] * rows[r][None, :]
        v += rows[r] * y[:, r : r + 1]
    iv = inv3(m)
    p = np.zeros((len(y), 2), F)
    for j in range(2):
        if pinv:
            for r in range(5):
                w = F(
                    F(F(iv[j, 0] * rows[r][0]) + F(iv[j, 1] * rows[r][1]))
                    + F(iv[j, 2] * rows[r][2])
                )
                p[:, j] += w * y[:, r]
        else:
            for k in range(3):
                p[:, j] += iv[j, k] * v[:, k]
    with np.errstate(all="ignore"):
        return -p[:, 1].astype(float) / p[:, 0].astype(float)


def trace(path: Path) -> list[dict]:
    """The steps of a run, in order: kind, size, whether undone, the fit's five pairs, the vertex tried."""
    out, pairs, tried, vert = [], [], {}, None
    for s in path.read_text(errors="replace").splitlines():
        if m := re.match(r"trace (try|refine|vertex) (\S+) rms (\S+) neg (\d+)", s):
            t, r = float(m[2]), float(m[3])
            if m[1] == "try":
                tried[t] = (r, int(m[4]))
            elif m[1] == "refine":
                pairs.append((t, r))
            else:
                vert = t
        elif m := re.match(r"trace step (\d+) kind (\w) dt (\S+) .* undone (\w+)", s):
            out.append({"step": int(m[1]), "kind": m[2], "dt": float(m[3]), "undone": m[4] == "true", "pairs": pairs,
                        "tried": tried, "vertex": vert})  # fmt: skip
            pairs, tried, vert = [], {}, None
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("folder", type=Path)
    ap.add_argument("--head", required=True)
    ap.add_argument("--run", required=True)
    ap.add_argument("--vertices", action="store_true")
    ap.add_argument("--averages", type=float, default=256.0, help="the run's first averages (-A)")
    ap.add_argument("--dt", type=float, default=0.05, help="the run's base step (-DT)")
    a = ap.parse_args()
    h = halves.Head(a.head)
    fv = next(v for v in (f"fs-{a.run}", f"exp-{a.run}") if cmp.work(a.head, v).is_dir())
    f = halves.morph(a.head, fv)
    shape = f["pos"].shape
    st = trace(a.folder / "run.err")
    files = sorted((a.folder / "steps").glob("step-*.f64"), key=lambda p: int(p.stem.split("-")[1]))
    assert len(files) == len(st), (len(files), len(st))
    prev = f["orig"].astype(float)
    moves = []
    for p in files:
        x = np.fromfile(p, "<f8").reshape(shape)
        moves.append((x - prev)[h.brain] * h.sizes)
        prev = x
    diff = (f["pos"].astype(float) - prev)[h.brain] * h.sizes
    keep = [j for j, m in enumerate(moves) if np.abs(m).max() > 1e-6]
    m = np.stack([moves[j].ravel() for j in keep], -1)
    x, *_ = np.linalg.lstsq(m.T @ m, m.T @ diff.ravel(), rcond=None)
    rest = diff - (m @ x).reshape(diff.shape)
    left = h.left[h.brain]
    size = np.linalg.norm(diff, axis=-1)
    rs = np.linalg.norm(rest, axis=-1)
    print(f"{a.head} {a.run}: difference left {size[left].mean():.2e} right {size[~left].mean():.2e} mm; after the step "
          f"sizes left {rs[left].mean():.2e} right {rs[~left].mean():.2e}, signed (lateral/front/up) left "
          + "/".join(f"{v:+.1e}" for v in h.directions(rest[left], True)) + " right "
          + "/".join(f"{v:+.1e}" for v in h.directions(rest[~left], False)))  # fmt: skip
    rng = np.random.default_rng(1)
    for j, xj in zip(keep, x, strict=True):
        s = st[j]
        fs = s["dt"] * (1 + xj)
        text = f"  step {j + 1} {s['kind']}: size {s['dt']:.7g}, FreeSurfer's {fs:.9g} ({100 * xj:+.3f} %)"
        if a.vertices and len(s["pairs"]) == 4:
            star = min(s["tried"], key=lambda t: abs(t - s["pairs"][0][0] / 0.8))
            # the scan's sizes exactly: b 4^k with b = (sqrt(a) + 1)^2 dt0 / 2560 (the trace prints seven digits)
            f1 = a.averages**0.5 + 1.0
            b = f1 * (f1 * a.dt) / 2560.0
            d = b * 4.0 ** round(np.log(star / b) / np.log(4.0))
            assert abs(d - star) < 1e-5 * d, (d, star)
            t = np.array([d, d - 0.2 * d, d - 0.4 * d, d + 0.2 * d, d + 0.4 * d])
            y = np.array([s["tried"][star][0], *(p[1] for p in s["pairs"])]).astype(F)
            ulp = np.spacing(y)
            jit = y + ulp * rng.integers(-1, 2, (4000, 5)).astype(F)
            text += f"; sizes to {t.max():.6g}"
            for name, pinv in (("spec order", False), ("relay 36's", True)):
                v = vertex(t, y[None], pinv)[0]
                w = vertex(t, jit, pinv)
                text += f"; {name} {v:.6g} [{np.percentile(w, 5):.6g}, {np.percentile(w, 95):.6g}]"
        print(text)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
