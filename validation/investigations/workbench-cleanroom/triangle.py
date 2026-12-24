# SPDX-License-Identifier: Apache-2.0
"""The nearest place of a triangle as Workbench computes it, worked out from the official program's answers alone
(README.md): ``-surface-resample ... BARYCENTRIC -bypass-sphere-check`` of a surface whose vertices are the unit
vectors gives a triangle's three shares for any point. The arithmetic below, in single precision, is what
``crates/larmorx-workbench/src/nearest.rs`` does; this script asks the official program for thousands of triangles
and counts where the two differ in any bit."""

import argparse
import base64
import re
import subprocess
import tempfile
import zlib
from collections import Counter
from pathlib import Path

import numpy as np
from larmorx_validation.parity import workbench
from larmorx_validation.parity.workbench_files import array, ball, gifti, surface

F = np.float32
#: The edges in the order they are asked.
EDGES = ((2, 0), (0, 1), (1, 2))


def dot(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    out = a[..., 0] * b[..., 0]
    for k in range(1, a.shape[-1]):
        out = out + a[..., k] * b[..., k]
    return out


def unit(a: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    length = np.sqrt(dot(a, a))
    return np.where(length[..., None] > 0, a / length[..., None], F(0)), length


def cross(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    return np.stack([a[..., (k + 1) % 3] * b[..., (k + 2) % 3] - a[..., (k + 2) % 3] * b[..., (k + 1) % 3] for k in range(3)], -1)  # fmt: skip


def share(at: np.ndarray, a: np.ndarray, b: np.ndarray) -> np.ndarray:
    """The share of an edge's first corner at a place on it."""
    along, side = unit(b - a)
    return dot(b - at, along) / side


def nearest(t: np.ndarray, p: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """For triangles ``t`` (n x 3 corners) and a point each, the shares and the squared distance."""
    c = [t[:, k] for k in range(3)]
    n = len(p)
    along, _ = unit(c[1] - c[0])
    third = c[2] - c[0]
    across, height = unit(third - along * dot(third, along)[:, None])

    def place(v: np.ndarray) -> np.ndarray:
        return np.stack([dot(v, along), dot(v, across)], -1)

    def point(q: np.ndarray) -> np.ndarray:
        return c[0] + (along * q[:, :1] + across * q[:, 1:])

    corners = [np.zeros((n, 2), F), place(c[1] - c[0]), place(third)]
    x = place(p - c[0])
    shares, at = np.full((n, 3), np.nan, F), c[0].copy()
    done, best = np.zeros(n, bool), np.full(n, np.inf, F)
    outside = np.zeros(n, bool)
    edges, on, least = np.full((n, 3), np.nan, F), c[0].copy(), np.full(n, np.inf, F)
    for i, j in EDGES:
        k = 3 - i - j
        # in the triangle's frame: edges the point is on the outer side of; the first one its foot is on, else the
        # nearest end
        direction, side = unit(corners[i] - corners[j])
        to, opposite = x - corners[j], corners[k] - corners[j]
        outer = dot(to, opposite - direction * dot(opposite, direction)[:, None]) < 0
        outside |= outer
        s = dot(to, direction)
        low, high = s <= 0, s >= side
        inner = ~low & ~high
        q = np.where(
            low[:, None],
            corners[j],
            np.where(high[:, None], corners[i], corners[j] + direction * s[:, None]),
        )
        there = np.where(low[:, None], c[j], np.where(high[:, None], c[i], point(q)))
        first = np.where(low, F(0), np.where(high, F(1), share(there, c[i], c[j])))
        far = dot(x - q, x - q)
        take = outer & ~done & (inner | (far < best))
        done |= outer & inner
        best = np.where(take, far, best)
        at = np.where(take[:, None], there, at)
        own = np.zeros((n, 3), F)
        own[:, i], own[:, j] = first, 1 - first
        shares = np.where(take[:, None], own, shares)
        # as its edges alone, from the point itself
        direction, side = unit(c[i] - c[j])
        s = dot(p - c[j], direction)
        low, high = s <= 0, s >= side
        there = np.where(
            low[:, None], c[j], np.where(high[:, None], c[i], c[j] + direction * s[:, None])
        )
        first = np.where(low, F(0), np.where(high, F(1), share(there, c[i], c[j])))
        far = dot(p - there, p - there)
        take = far < least
        least = np.where(take, far, least)
        on = np.where(take[:, None], there, on)
        own = np.zeros((n, 3), F)
        own[:, i], own[:, j] = first, 1 - first
        edges = np.where(take[:, None], own, edges)
    foot = point(x)
    to = [v - foot for v in c]
    areas = np.stack(
        [
            np.sqrt(dot(a, a))
            for a in (cross(to[1], to[2]), cross(to[0], to[2]), cross(to[0], to[1]))
        ],
        -1,
    )
    areas = areas / (areas[:, 0] + areas[:, 1] + areas[:, 2])[:, None]
    shares = np.where(outside[:, None], shares, areas)
    at = np.where(outside[:, None], at, foot)
    flat = (height == 0) | (np.abs(dot(along, across)) > 0.01)
    shares, at = np.where(flat[:, None], edges, shares), np.where(flat[:, None], on, at)
    return np.where(shares > 0, shares, np.where(np.isnan(shares), shares, F(0))), dot(
        p - at, p - at
    )


def answer(command: str, inputs: dict[str, str], line: str) -> np.ndarray:
    """The first array (``-surface-resample``) or all columns of what the official program writes."""
    program, env = workbench.official()  # type: ignore[misc]
    with tempfile.TemporaryDirectory() as folder:
        for name, text in inputs.items():
            (Path(folder) / name).write_text(text)
        subprocess.run([str(program), command, *line.split(), "-bypass-sphere-check"], cwd=folder, env=env, check=True, capture_output=True)  # fmt: skip
        text = (Path(folder) / line.split()[4]).read_bytes()
    arrays = [
        np.frombuffer(zlib.decompress(base64.b64decode(m)), "<f4")
        for m in re.findall(rb"<Data>([^<]*)", text)
    ]
    return arrays[0].reshape(-1, 3) if command == "-surface-resample" else np.stack(arrays, 1)


def threes(n: int) -> np.ndarray:
    return np.arange(n // 3 * 3).reshape(-1, 3)


def single(t: np.ndarray, p: np.ndarray) -> np.ndarray:
    """The official shares of a point each in triangles far apart from each other."""
    corners = t.reshape(-1, 3)
    faces = threes(len(corners))
    units = np.tile(np.eye(3), (len(t), 1))
    files = {
        "in.surf.gii": surface(units, faces),
        "now.surf.gii": surface(corners, faces),
        "new.surf.gii": surface(p, threes(len(p))),
    }
    return answer(
        "-surface-resample", files, "in.surf.gii now.surf.gii new.surf.gii BARYCENTRIC out.surf.gii"
    )


def triangles(rng: np.random.Generator, n: int, thin: float | None) -> np.ndarray:
    """Triangles of some 8 mm, 20,000 mm apart; ``thin``: so high (mm)."""
    grid = np.stack(np.meshgrid(*[np.arange(22.0)] * 3), -1).reshape(-1, 3)
    middles = (grid[rng.permutation(len(grid))[:n]] - 11) * 1000
    t = middles[:, None] / 10 + rng.normal(size=(n, 3, 3)) * 8
    if thin is not None:
        k, r, a = rng.integers(0, 3, n), np.arange(n), rng.uniform(0.1, 0.9, (n, 1))
        t[r, k] = (
            t[r, (k + 1) % 3] * a + t[r, (k + 2) % 3] * (1 - a) + rng.normal(size=(n, 3)) * thin
        )
    return t.astype(F)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    np.seterr(all="ignore")
    rng, count = np.random.default_rng(1), Counter()
    n = 3000
    for _ in range(args.rounds):
        for thin in (None, 1e-1, 1e-2, 1e-3, 1e-4, 1e-5):
            t = triangles(rng, n, thin)
            s = rng.uniform(0, 1, n)[:, None]
            asked = {"around": t.mean(1) + rng.normal(size=(n, 3)) * 10}
            if thin is None:
                asked |= {f"corner {k}": t[:, k] for k in range(3)}
                asked |= {f"edge {i}{j}": t[:, i] * (1 - s) + t[:, j] * s for i, j in EDGES}
            for what, p in asked.items():
                p = p.astype(F)
                same = (single(t, p) == nearest(t, p)[0]).all(1)
                count[f"{what}, {'any' if thin is None else f'{thin} mm high'}: the same bits"] += (
                    int(same.sum())
                )
                count[f"{what}, {'any' if thin is None else f'{thin} mm high'}: others"] += int(
                    (~same).sum()
                )
    for k, v in count.items():
        print(f"{v:7} {k}")
    # which of the triangles around a vertex is taken for a point on it, all being at one distance: the weights of
    # the other corners, some 1e-7, tell (a column for each colour of the vertices, 0 at that colour's own)
    points, faces = ball(24)
    points = (points * 100).astype(F)
    around: list[set[int]] = [set() for _ in points]
    for f in faces:
        for a in f:
            around[a] |= set(map(int, f)) - {int(a)}
    colour: list[int] = []
    for v in range(len(points)):
        used = {colour[u] for u in around[v] if u < v}
        colour.append(next(k for k in range(99) if k not in used))
    colours, values = np.array(colour), rng.uniform(1, 2, len(points)).astype(F)
    columns = [array(np.where(colours == k, 0, values)) for k in range(colours.max() + 1)]
    files = {"in.func.gii": gifti(*columns), "s.surf.gii": surface(points, faces)}
    given = answer(
        "-metric-resample", files, "in.func.gii s.surf.gii s.surf.gii BARYCENTRIC out.func.gii"
    )
    given = given[np.arange(len(points)), colours]
    right = 0
    for v in range(len(points)):
        near = np.flatnonzero((faces == v).any(1))
        shares, far = nearest(points[faces[near]], np.repeat(points[v][None], len(near), 0))
        first = int(far.argmin())
        own = np.where(faces[near[first]] == v, 0, values[faces[near[first]]])
        right += abs(float((shares[first].astype(float) * own).sum()) - given[v]) <= 1e-6 * abs(
            given[v]
        )
    print(
        f"{right:7} of {len(points)} vertices of a sphere asked on itself: the first of the nearest triangles"
    )


if __name__ == "__main__":
    main()
