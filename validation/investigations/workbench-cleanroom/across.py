# SPDX-License-Identifier: Apache-2.0
"""How long Workbench's step across an edge is, bit for bit, worked out from the official program's answers
(README.md): ``-metric-dilate -nearest`` takes the nearer of two vertices, so the length of an edge to a second
one, halved again and again, finds the length of the step; thousands of pairs of triangles at once."""

from __future__ import annotations

import argparse
import subprocess
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation.parity.workbench import official
from larmorx_validation.parity.workbench_files import array, gifti, surface

F, D = np.float32, np.float64


def drawn(rng: np.random.Generator, n: int, kind: str) -> np.ndarray:
    """The edge's two ends and the vertex behind it, for a first vertex at the origin."""
    p, q, s = (rng.normal(size=(n, 3)) * 3 for _ in range(3))
    if kind != "any":
        # a pair of triangles that lie nearly in one plane, the edge between their two far corners
        p, q = rng.normal(size=(n, 3)) * 2, rng.normal(size=(n, 3)) * 2
        t = rng.random((n, 1)) * 0.8 + 0.1
        s = (p * t + q * (1 - t)) * (1 + rng.random((n, 1))) + rng.normal(size=(n, 3)) * 0.3
    if kind == "whole":
        p, q, s = (np.rint(v * 1.5) for v in (p, q, s))
    if kind == "line":
        # the vertex behind the edge lies on its line; whole numbers, so that it does exactly
        p = np.rint(rng.normal(size=(n, 3)) * 2)
        d = np.rint(rng.normal(size=(n, 3)) * 1.5)
        k = rng.integers(2, 5, (n, 1))
        q, s = p + d * k, p + d * rng.integers(1, 4, (n, 1))
    if kind == "first":
        # the first vertex lies on the edge's line
        d = np.rint(rng.normal(size=(n, 3)) * 2)
        p, q = -d * rng.integers(1, 4, (n, 1)), d * rng.integers(1, 4, (n, 1))
        s = np.rint(rng.normal(size=(n, 3)) * 3)
    if kind == "end":
        # the straight line goes through one of the edge's ends, or passes it closely
        t = -rng.random((n, 1)) * 2
        s = (p if rng.random() < 0.5 else q) * t
        if rng.random() < 0.5:
            p, q, s = np.rint(p * 2), np.rint(q * 2), np.rint(s * 2)
    if kind == "joined":
        # the first vertex is at the place of one of the edge's ends
        s = (p + q) * rng.random((n, 1)) + rng.normal(size=(n, 3)) * 0.5
        if rng.random() < 0.7:
            p, q, s = np.rint(p * 2), np.rint(q * 2), np.rint(s * 2)
        ends = rng.random((n, 1)) < 0.5
        p, q = np.where(ends, 0, p), np.where(ends, q, 0)
        apart = p.any(1) | q.any(1)
        return np.stack([p, q, s], 1).astype(F)[apart & s.any(1)]
    v = np.stack([p, q, s], 1).astype(F)
    a, b, c = v[:, 0], v[:, 1], v[:, 2]
    apart = (a != b).any(1) & (a != c).any(1) & (b != c).any(1) & a.any(1) & b.any(1) & c.any(1)
    return v[apart]


def lengths(v: np.ndarray, turned: bool) -> np.ndarray:
    """The nearest way from the origin to each last vertex, as the official program has it. ``turned``: the triangle
    behind the edge stands first."""
    found = official()
    if found is None:
        raise SystemExit("no official program")
    program, env = found
    n = len(v)
    each = np.arange(n)[:, None] * 6
    near, far = np.array([[0, 1, 2]]), np.array([[1, 3, 2]])
    pair = (far, near) if turned else (near, far)
    triangles = np.concatenate([each + t for t in (*pair, np.array([[0, 4, 5]]))])
    values = np.tile([0, 0, 0, 1, 2, 0], n).astype(F)
    low, high = np.zeros(n, np.int64), np.full(n, F(100).view(np.int32), np.int64)
    with tempfile.TemporaryDirectory() as folder:
        at = Path(folder)
        (at / "m.func.gii").write_text(gifti(array(values)))
        while (high - low > 1).any():
            middle = (low + high) // 2
            points = np.zeros((n, 6, 3), F)
            points[:, 1:4] = v
            points[:, 4, 2] = middle.astype(np.int32).view(F)
            points[:, 5, 1] = 1e3
            (at / "s.surf.gii").write_text(surface(points.reshape(-1, 3), triangles))
            line = "-metric-dilate m.func.gii s.surf.gii 1000 o.func.gii -nearest"
            subprocess.run([str(program), *line.split()], cwd=at, env=env, check=True, capture_output=True)  # fmt: skip
            nearer = nb.load(at / "o.func.gii").darrays[0].data.reshape(n, 6)[:, 0] == 2
            low, high = np.where(nearer, middle, low), np.where(nearer, high, middle)
    # (the longest edge that is still taken for nearer; where equal ones are, one step more or less)
    return high.astype(np.int32).view(F)


def taken(v: np.ndarray, turned: bool) -> np.ndarray:
    """Whether the step from the first of each four vertices over the edge between the next two to the last one is
    there: areas make every other way long."""
    found = official()
    if found is None:
        raise SystemExit("no official program")
    program, env = found
    n = len(v)
    each = np.arange(n)[:, None] * 4
    near, far = np.array([[0, 1, 2]]), np.array([[1, 3, 2]])
    triangles = np.concatenate([each + t for t in ((far, near) if turned else (near, far))])
    areas = np.full((n, 4), 1e10)
    for k in (0, 3):
        sides = [(v[:, i] - v[:, k]).astype(D) for i in (1, 2)]
        areas[:, k] = np.linalg.norm(np.cross(*sides), axis=1) / 6
    with tempfile.TemporaryDirectory() as folder:
        at = Path(folder)
        (at / "m.func.gii").write_text(gifti(array(np.tile([0, 0, 0, 1], n).astype(F))))
        (at / "a.func.gii").write_text(gifti(array(areas.ravel().astype(F))))
        (at / "s.surf.gii").write_text(surface(v.reshape(-1, 3), triangles))
        line = "-metric-dilate m.func.gii s.surf.gii 400 o.func.gii -nearest -corrected-areas a.func.gii"
        subprocess.run([str(program), *line.split()], cwd=at, env=env, check=True, capture_output=True)  # fmt: skip
        return nb.load(at / "o.func.gii").darrays[0].data.reshape(n, 4)[:, 0] == 1


def through_ends(rng: np.random.Generator, n: int) -> np.ndarray:
    """Four vertices in general places, the line from the first to the last one through an end of the edge."""
    p, q = (np.rint(rng.normal(size=(n, 3)) * 3) for _ in range(2))
    s = -np.where(rng.random((n, 1)) < 0.5, p, q) * rng.choice([0.5, 1, 1.5, 2, 3], (n, 1))
    whole = (s == np.rint(s)).all(1)
    high = [np.linalg.norm(np.cross(p - x, q - x), axis=1) > 0 for x in (0 * s, s)]
    v = np.stack([0 * s, p, q, s], 1) + np.rint(rng.normal(size=(n, 1, 3)) * 12)
    return v[whole & high[0] & high[1]].astype(F)


def model(v: np.ndarray, turned: bool) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """The step's length worked out in single precision, whether it crosses the edge, and the way over edges; ``v``: the
    first vertex, the edge's ends and the last vertex."""
    r, p, q, s = v[:, 0], v[:, 1], v[:, 2], v[:, 3]
    # the vertex opposite the edge in its first triangle, and in the second
    a, b = (s, r) if turned else (r, s)

    def dot(x: np.ndarray, y: np.ndarray) -> np.ndarray:
        return (x[:, 0] * y[:, 0] + x[:, 1] * y[:, 1]) + x[:, 2] * y[:, 2]

    def size(x: np.ndarray) -> np.ndarray:
        return np.sqrt(dot(x, x))

    def unit(x: np.ndarray) -> np.ndarray:
        n = size(x)[:, None]
        return np.where(n == 0, F(0), x / n)

    with np.errstate(all="ignore"):
        along, length = unit(q - p), size(q - p)
        beside = (a - p) - dot(a - p, along)[:, None] * along
        foot = p + dot(b - p, along)[:, None] * along
        ha, hb = size(beside), size(b - foot)
        laid = foot - hb[:, None] * unit(beside)
        crossing = dot((a - p) + (laid - a) * (ha / (ha + hb))[:, None], along)
        over = np.minimum(size(p - r) + size(s - p), size(q - r) + size(s - q))
        return size(a - laid), ~((crossing <= 0) | (crossing >= length)), over


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pairs", type=int, default=4000)
    parser.add_argument("--save", type=Path)
    parser.add_argument(
        "--kinds", nargs="+", default=["any", "flat", "whole", "line", "first", "end"]
    )
    args = parser.parse_args()
    rng = np.random.default_rng(4)
    out = {}
    for kind in args.kinds:
        v = drawn(rng, args.pairs, kind)
        for turned in (False, True):
            got = out[f"{kind}-{int(turned)}"] = lengths(v, turned)
            step, crosses, over = model(np.concatenate([np.zeros((len(v), 1, 3), F), v], 1), turned)
            mine = np.where(crosses, np.fmin(step, over), over)
            # (equal lengths may go either way; squares below 1e-45 are 0)
            same = (got == mine) | (np.nextafter(got, F(0)) == mine) | ((mine == 0) & (got < 1e-20))
            print(
                f"{kind}, triangle behind the edge {'first' if turned else 'second'}: {len(v)} pairs, {int(crosses.sum())} crossings, {int((~same).sum())} not the same"
            )
        out[f"{kind}-v"] = v
    for turned in (False, True):
        v = np.concatenate([through_ends(rng, args.pairs) for _ in range(4)])
        wrong = int((taken(v, turned) != model(v, turned)[1]).sum())
        print(f"through an end, in general places: {len(v)} pairs, {wrong} judged otherwise")
    if args.save:
        np.savez(args.save, **out)


if __name__ == "__main__":
    main()
