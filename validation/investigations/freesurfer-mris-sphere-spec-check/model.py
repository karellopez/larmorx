# SPDX-License-Identifier: Apache-2.0
"""``specs/freesurfer-mris-sphere.md`` section 4 as a model: recon-all's full call in double precision, whole arrays at a
time, written from the spec's text (README.md: closed to the clean room). Not a candidate and not fast: it shows
whether the text is enough, and what the free choices move.

    python -P model.py --head <head> --hemi lh|rh [--draws apart|sector|random] [--seed 1] --out <file.npy>
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

import numpy as np
from scipy import sparse

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-sphere-compare"))

import sphere as tool  # noqa: E402

R = 100.0
SHORT = 1.09  # an edge path's length over the straight one's


class Mesh:
    """The faces, the immediate neighbours (a table padded with -1) and the averaging matrix."""

    def __init__(self, faces: np.ndarray, n: int) -> None:
        self.f, self.n = faces, n
        e = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
        e = np.concatenate([e, e[:, ::-1]])
        e = np.unique(e, axis=0)
        self.i, self.j = e[:, 0], e[:, 1]
        self.near = sparse.csr_matrix((np.ones(len(e)), (self.i, self.j)), shape=(n, n))
        count = np.diff(self.near.indptr)
        k = np.arange(len(e)) - np.repeat(self.near.indptr[:-1], count)
        self.table = np.full((n, count.max()), -1, dtype=np.int64)
        self.table[self.i, k] = self.j
        inv = sparse.diags(1.0 / (count + 1))
        self.mean = (inv @ (self.near + sparse.identity(n))).tocsr()
        self.count = count


def long_range(mesh: Mesh, y: np.ndarray, normal: np.ndarray, draws: str, seed: int) -> tuple:
    """Every vertex's neighbours and their distances on the original surface (the spec's 4.3): the two
    first rings whole with their straight distances, eight vertices of each ring 3 to 7 with the
    shortest path's length, both directions of a pair averaged."""
    rng = np.random.default_rng(seed)
    n = mesh.n
    out_i, out_j, out_d = [], [], []
    a = np.zeros(3)
    a[0] = 1.0
    e1 = np.cross(
        normal, np.where(np.abs(normal[:, :1]) > 0.9, [[0.0, 1.0, 0.0]], [[1.0, 0.0, 0.0]])
    )
    e1 /= np.sqrt((e1**2).sum(1))[:, None]
    e2 = np.cross(normal, e1)
    chunk = 256
    mark = np.zeros((chunk, n), dtype=np.int8)
    dist = np.zeros((chunk, n))
    for start in range(0, n, chunk):
        src = np.arange(start, min(start + chunk, n))
        row, at = np.arange(len(src)), src.copy()
        mark[row, at] = 1  # the vertex itself; ring r is marked r + 1
        seen = [(row, at)]
        for ring in range(1, 8):
            nb = mesh.table[at]
            ok = nb >= 0
            r2 = np.repeat(row, ok.sum(1))
            v2 = nb[ok]
            new = mark[r2, v2] == 0
            key = np.unique(r2[new] * n + v2[new])
            row, at = key // n, key % n
            mark[row, at] = ring + 1
            # the shortest way from the rings before, then once within the ring
            nb = mesh.table[at]
            ok = nb >= 0
            rr = np.broadcast_to(row[:, None], nb.shape)
            m = np.where(ok, mark[rr, np.where(ok, nb, 0)], 0)
            w = np.sqrt(((y[at][:, None] - y[np.where(ok, nb, 0)]) ** 2).sum(-1)) / (SHORT if ring > 1 else 1.0)  # fmt: skip
            before = np.where(
                ok & (m > 0) & (m < ring + 1), w + dist[rr, np.where(ok, nb, 0)], np.inf
            )
            d = before.min(1)
            if ring <= 2:
                d = np.sqrt(((y[at] - y[src[row]]) ** 2).sum(1))
            dist[row, at] = d
            w1 = w * (1.0 if ring > 1 else 1.0 / SHORT)
            same = np.where(ok & (m == ring + 1), w1 + dist[rr, np.where(ok, nb, 0)], np.inf)
            d = np.minimum(d, same.min(1))
            dist[row, at] = d
            seen.append((row, at))
            if ring <= 3:  # the three first rings whole, with their straight distances
                out_i.append(src[row])
                out_j.append(at)
                out_d.append(np.sqrt(((y[at] - y[src[row]]) ** 2).sum(1)))
            if ring < 3:
                continue
            if draws == "apart":
                keep = apart(row, y[at] - y[src[row]], len(src), rng)
            elif draws == "sector":
                o = y[at] - y[src[row]]
                ang = np.arctan2((o * e2[src[row]]).sum(1), (o * e1[src[row]]).sum(1)) / (2 * np.pi)
                turn = rng.random(len(src))[row]
                pos = (ang + turn) % 1.0 * 8
                sector = np.floor(pos).astype(np.int64)
                off = np.abs(pos - sector - 0.5)
                order = np.lexsort((off, sector, row))
                k = row[order] * 8 + sector[order]
                first = np.r_[True, k[1:] != k[:-1]]
                keep = np.zeros(len(at), dtype=bool)
                keep[order[first]] = True
                small = np.bincount(row, minlength=len(src))[row] <= 8
                keep |= small
            else:
                order = np.lexsort((rng.random(len(at)), row))
                rank = np.arange(len(at)) - np.r_[0, np.cumsum(np.bincount(row, minlength=len(src)))][row[order]]  # fmt: skip
                keep = np.zeros(len(at), dtype=bool)
                keep[order[rank < 8]] = True
            out_i.append(src[row[keep]])
            out_j.append(at[keep])
            out_d.append(d[keep])
        for r, v in seen:
            mark[r, v] = 0
    i, j, d = np.concatenate(out_i), np.concatenate(out_j), np.concatenate(out_d)
    key, back = i * n + j, j * n + i
    order = np.argsort(key, kind="stable")
    key, back, i, j, d = key[order], back[order], i[order], j[order], d[order]
    p = np.searchsorted(key, back)  # the first place of the pair in the other vertex's list
    p[p == len(key)] = 0
    both = key[p] == back
    d = np.where(both, (d + d[p]) / 2, d)
    return i, j, d


def apart(row: np.ndarray, offset: np.ndarray, groups: int, rng: np.random.Generator) -> np.ndarray:
    """Eight of each source's vertices drawn at random, each at least 40.5 degrees from those already
    drawn as seen from the source; the angle a quarter smaller after more refusals than the ring has vertices."""
    count = np.bincount(row, minlength=groups)
    first = np.r_[0, np.cumsum(count)][:-1]
    keep = count[row] <= 8
    unit = offset / np.maximum(np.sqrt((offset**2).sum(1)), 1e-30)[:, None]
    todo = np.nonzero(count > 8)[0]
    have = np.zeros(groups, dtype=np.int64)
    refused = np.zeros(groups, dtype=np.int64)
    angle = np.full(groups, 0.9 * 2 * np.pi / 8)
    taken = np.zeros((groups, 8, 3))
    while len(todo):
        i = first[todo] + np.floor(rng.random(len(todo)) * count[todo]).astype(np.int64)
        fresh = ~keep[i]
        g, i = todo[fresh], i[fresh]
        cosine = np.einsum("gkq,gq->gk", taken[g], unit[i])
        cosine[np.arange(8)[None] >= have[g][:, None]] = -1.0
        near = np.arccos(np.clip(cosine, -1, 1)).min(1)
        near[have[g] == 0] = np.inf
        good = near >= angle[g]
        h, k = g[good], i[good]
        keep[k] = True
        taken[h, have[h]] = unit[k]
        have[h] += 1
        refused[h] = 0
        bad = g[~good]
        refused[bad] += 1
        tired = bad[refused[bad] > count[bad]]
        angle[tired] *= 0.75
        refused[tired] = 0
        todo = todo[have[todo] < 8]
    return keep


class Problem:
    """The energy, its gradient and the descent of the spec's section 4."""

    def __init__(
        self, mesh: Mesh, area0: np.ndarray, total0: float, pairs: tuple, say=print
    ) -> None:
        self.m, self.a0, self.total0 = mesh, area0, total0
        self.i, self.j, self.d0 = pairs
        self.nbrs = len(self.i) / mesh.n
        self.k = 10.0
        self.wd = self.wa = self.wn = 0.0
        self.say = say
        self.step_before = None
        self.t = 0
        self.evals = 0

    def metric(self, p: np.ndarray) -> None:
        a, b, c = (p[self.m.f[:, q]] for q in range(3))
        self.ea, self.eb = b - a, c - a
        x = np.cross(self.ea, self.eb)
        length = np.sqrt((x**2).sum(1))
        side = np.where((x * (a + b + c)).sum(1) < 0, -1.0, 1.0)
        self.area = length / 2 * side
        self.fn = x / np.where(length == 0, 1, length)[:, None] * side[:, None]
        self.pos = 4 * np.pi * R * R  # the sphere's own area, whatever the faces' sum
        self.neg = -float(self.area[self.area < 0].sum())

    def distances(self, p: np.ndarray) -> np.ndarray:
        u = p / R
        c = u[self.i] - u[self.j]
        return R * 2 * np.arcsin(np.minimum(np.sqrt(np.einsum("ij,ij->i", c, c)) / 2, 1.0))

    def sse(self, p: np.ndarray) -> float:
        self.evals += 1
        self.metric(p)
        s2 = self.total0 / self.pos
        total = 0.0
        if self.wa:
            low = self.area < 0
            total += self.wa * float(((s2 * self.area[low] - self.a0[low]) ** 2).sum())
        if self.wn:
            r = np.clip(s2 * self.area, -400 / self.k, 400 / self.k)
            total += self.wn * float((np.log1p(np.exp(self.k * r)) / self.k - r).sum())
        if self.wd:
            e = np.sqrt(s2) * self.distances(p) - self.d0
            total += self.wd * float(e @ e)
        return total

    def gradient(self, p: np.ndarray, averages: int) -> np.ndarray:
        self.metric(p)
        n = self.m.n
        g = np.zeros((n, 3))
        s2 = self.total0 / self.pos
        if self.wd:
            e = self.distances(p) - self.d0 / np.sqrt(s2)
            y = p[self.j] - p[self.i]
            w = e / np.maximum(np.sqrt(np.einsum("ij,ij->i", y, y)), 1e-12)
            for q in range(3):
                g[:, q] = np.bincount(self.i, w * y[:, q], minlength=n)
            g *= self.wd / self.nbrs
            u = p / R
            g -= (g * u).sum(1)[:, None] * u
        if self.wa or self.wn:
            a = s2 * self.area
            delta = np.zeros(len(a))
            if self.wn:
                r = np.clip(a, -400 / self.k, 400 / self.k)
                delta += self.wn / (1 + np.exp(self.k * r)) * (a - self.a0)
            if self.wa:
                delta += np.where(a <= 0, self.wa * (a - self.a0), 0.0)
            hit = np.nonzero(delta)[0]
            ax, bx = np.cross(self.ea[hit], self.fn[hit]), np.cross(self.eb[hit], self.fn[hit])
            t = delta[hit][:, None]
            for v, move in ((0, (bx - ax) * t), (1, -bx * t), (2, ax * t)):
                for q in range(3):
                    g[:, q] += np.bincount(self.m.f[hit, v], move[:, q], minlength=n)
        for _ in range(averages):
            g = self.m.mean @ g
        return g

    @staticmethod
    def project(p: np.ndarray) -> np.ndarray:
        return p * (R / np.sqrt(np.einsum("ij,ij->i", p, p)))[:, None]

    def line(self, p: np.ndarray, g: np.ndarray) -> tuple[np.ndarray, float]:
        length = np.sqrt((g**2).sum(1))
        if length.max() < 1.2e-7:
            return p, 0.0
        low, high = 0.001 / length.mean(), 12.2 / length.mean()
        s0 = best = self.sse(p)
        t, at = low, 0.0
        while t < high:
            s = self.sse(self.project(p + t * g))
            if s <= best:
                best, at = s, t
            t *= 10
        if at == 0.0:
            at = low / 10
            best = self.sse(self.project(p + at * g))
        points = [(at / 2, None), (at, best), (1.5 * at, None)]
        points = [(x, self.sse(self.project(p + x * g)) if s is None else s) for x, s in points]
        x = np.array([q[0] for q in points])
        fit = np.stack([x**2, 2 * x, np.ones(3)], axis=1)
        try:
            c = np.linalg.solve(fit, np.array([q[1] for q in points]))
            points.append((0.0, s0))
            if c[0] != 0 and np.isfinite(c).all():
                x = -c[1] / c[0]
                if at / 10 < x < 10 * at:
                    points.append((x, self.sse(self.project(p + x * g))))
        except np.linalg.LinAlgError:
            points.append((0.0, s0))
        at = min(points, key=lambda q: q[1])[0]
        return (self.project(p + at * g) if at else p), at

    def momentum(self, p: np.ndarray, g: np.ndarray, averages: int) -> tuple[np.ndarray, float]:
        dt = 0.05 * np.sqrt(averages + 1)
        o = dt * g + (0.9 * self.step_before if self.step_before is not None else 0.0)
        length = np.sqrt((o**2).sum(1))
        o *= np.where(length > 1, 1 / np.maximum(length, 1e-30), 1.0)[:, None]
        self.step_before = o
        return self.project(p + o), dt

    def integrate(self, p: np.ndarray, averages: int, steps: int, tol: float, line: bool) -> tuple:
        tau = tol * np.sqrt((averages + 1) / 1024)
        s = self.sse(p)
        done = 0
        for _ in range(steps):
            g = self.gradient(p, averages)
            p, t = self.line(p, g) if line else self.momentum(p, g, averages)
            new = self.sse(p)
            done += 1
            if new == 0 or 100 * (s - new) / new < tau or t == 0:
                s = new
                break
            s = new
        self.t += done
        return p, s

    def epoch(self, p: np.ndarray, averages: int, steps: int, tol: float, momentum: bool) -> np.ndarray:  # fmt: skip
        a = averages
        while True:
            p, s = self.integrate(p, a, steps, tol, True)
            if a == 0:
                break
            if momentum:
                p, s = self.integrate(p, a, 10, tol, False)
                p, s = self.integrate(p, a, steps, tol, True)
            a //= 4
        self.say(
            f"  epoch: {self.t} steps, {self.evals} energies, sse {s:.6g}, folded {(self.area < 0).sum()}"
        )
        return p

    def unfold_negative(self, p: np.ndarray, averages: int, steps: int, tol: float, how: str) -> np.ndarray:  # fmt: skip
        self.metric(p)
        if 100 * self.neg / (self.neg + self.pos) <= 0.005:
            self.say(f"  negative area {100 * self.neg / (self.neg + self.pos):.5f} %: nothing")
            return p
        self.say(f"  negative area {100 * self.neg / (self.neg + self.pos):.4f} %")
        self.wa, self.wn = (1.0, 0.0) if how == "area" else (0.0, 1.0)
        for wd in (1e-6, 1e-5, 1e-3, 1e-2, 1e-1):
            self.wd = wd
            a = averages
            while True:
                p, _ = self.integrate(p, a, steps, tol, True)
                if a == 0:
                    break
                a //= 4
        self.say(f"  after: {self.t} steps, folded {(self.area < 0).sum()}")
        return p

    def error(self, p: np.ndarray) -> float:
        self.metric(p)
        s = np.sqrt(self.total0 / self.pos)
        return 100 * float(np.abs(s * self.distances(p) - self.d0).sum() / self.d0.sum())


def smooth_folds(m: Mesh, p: np.ndarray, say, limit: int = 1000) -> np.ndarray:
    """The last folds (the spec's 4.6): the corners of folded faces moved to their neighbours' mean."""
    f = m.f
    around = sparse.diags(1.0 / m.count) @ m.near
    dt, wide, best, best_at, changed = 0.99, 0, None, 0, 0
    same, before = 0, None
    for step in range(limit + 1):
        a, b, c = (p[f[:, q]] for q in range(3))
        folded = (np.cross(b - a, c - a) * (a + b + c)).sum(1) < 0
        count = int(folded.sum())
        if step == 0:
            say(f"  folds {count}")
        if count == 0:
            say(f"  no fold after {step} steps")
            return p
        if best is None or count < best:
            best, best_at = count, step
        elif (step - best_at) % 10 == 0 and dt > 0.01:
            dt *= 0.95
        if ((step - best_at > 50 and step - changed > 25) or same >= 27) and wide == 0:
            wide, dt, changed, same = 1, 0.99, step, 0
        same = same + 1 if count == before else 0
        before = count
        mark = np.zeros(m.n, dtype=bool)
        mark[f[folded].ravel()] = True
        for _ in range(wide):
            mark |= (m.near @ mark.astype(float)) > 0
        v = np.nonzero(mark)[0]
        p = p.copy()
        p[v] += dt * (around[v] @ p - p[v])
        p[v] = Problem.project(p[v])
    say(f"  {count} folds left")
    return p


def inflate(m: Mesh, x: np.ndarray, area0: float, steps: int = 300) -> np.ndarray:
    """The quick call's inflation (the spec's 4.7)."""
    f, mean = m.f, sparse.diags(1.0 / m.count) @ m.near
    before = np.zeros_like(x)
    for _ in range(steps):
        a, b, c = (x[f[:, q]] for q in range(3))
        cross = np.cross(b - a, c - a)
        length = np.sqrt((cross**2).sum(1))
        unit = cross / np.where(length == 0, 1, length)[:, None]
        normal = np.stack(
            [np.bincount(f.ravel(), np.repeat(unit[:, q], 3), minlength=m.n) for q in range(3)], 1
        )
        normal /= np.maximum(np.sqrt((normal**2).sum(1)), 1e-30)[:, None]
        centre = (x.max(0) + x.min(0)) / 2
        o = x - centre
        r = np.sqrt((o**2).sum(1))
        g = 0.025 * ((200 - r) / 200 / r)[:, None] * o
        mu = mean @ x - x
        sigma = np.sqrt(area0 / (length.sum() / 2)) * mu
        g += sigma
        g -= (sigma * normal).sum(1).mean() * normal
        g += np.maximum((mu * normal).sum(1), 0)[:, None] * normal
        before = 0.9 * g + 0.9 * before
        size = np.sqrt((before**2).sum(1))
        before *= np.where(size > 1, 1 / np.maximum(size, 1e-30), 1.0)[:, None]
        x = x + before
    centre = (x.max(0) + x.min(0)) / 2
    r = np.sqrt(((x - centre) ** 2).sum(1))
    inflate.radial = float(np.sqrt(((200 - r) ** 2).mean()))
    return x


def run_quick(x: np.ndarray, faces: np.ndarray, say=print) -> np.ndarray:
    """Recon-all's quick call (the spec's 4.7 and 4.8)."""
    m = Mesh(faces, len(x))
    far = max(x.max(0) - x.min(0))
    x = x * (75 / far) if far > 75 else x
    x = x - (x.max(0) + x.min(0)) / 2
    area0, _ = tool.face_areas(x, faces)
    x = inflate(m, x, float(area0.sum()))
    say(f"  inflated: radial error {inflate.radial:.3f}")
    x = x / 2
    p = Problem.project(x - (x.max(0) + x.min(0)) / 2)
    q = Problem(
        m, area0, float(area0.sum()), (np.zeros(0, int), np.zeros(0, int), np.zeros(0)), say
    )
    q.nbrs, q.wn = 1.0, 1.0
    tol = 0.1 * 1024 / np.sqrt(129)
    for k in (10.0, 40.0, 160.0, 640.0):
        q.k = k
        say(f"  K {k:g}: sse {q.sse(p):.2f}")
        t = q.t
        p = q.epoch(p, 128, 25, tol, True)
        say(f"  {q.t - t} steps, sse {q.sse(p):.2f}, folded {(q.area < 0).sum()}")
    return p


def full(head: str, hemi: str, draws: str, seed: int, say=print) -> np.ndarray:
    surf = tool.recorded(head) / "surf"
    x, faces = tool.read_surface(surf / f"{hemi}.inflated")
    y, _ = tool.read_surface(surf / f"{hemi}.smoothwm")
    return run(x, y, faces, draws, seed, say)


def run(
    x: np.ndarray, y: np.ndarray, faces: np.ndarray, draws: str, seed: int, say=print
) -> np.ndarray:
    t0 = time.time()
    m = Mesh(faces, len(x))
    total0 = float(tool.face_areas(x, faces)[0].sum())
    area0, cross = tool.face_areas(y, faces)
    normal = np.zeros_like(y)
    for q in range(3):
        np.add.at(normal, faces[:, q], cross)
    normal /= np.maximum(np.sqrt((normal**2).sum(1)), 1e-30)[:, None]
    pairs = long_range(m, y, normal, draws, seed)
    say(f"  pairs {len(pairs[0])} ({len(pairs[0]) / m.n:.1f} per vertex), {time.time() - t0:.0f} s")
    far = max(x.max(0) - x.min(0))
    x = x * (75 / far) if far > 75 else x
    p = Problem.project(x - (x.max(0) + x.min(0)) / 2)
    q = Problem(m, area0, total0, pairs, say)
    q.wa = 1.0
    p = q.unfold_negative(p, 1024, 30, 0.5, "area")
    q.wa, q.wn = 1.0, 0.0
    for wd in (0.1, 1.0):
        q.wd, q.wa = wd, 1.0
        say(f"  distance error {q.error(p):.2f}")
        p = q.epoch(p, 1024, 25, 0.5, False)
    say(f"  distance error {q.error(p):.2f}, {time.time() - t0:.0f} s")
    # the small folds: immediate neighbours only, the count per vertex kept
    near = np.sqrt(((y[m.i] - y[m.j]) ** 2).sum(1))
    kept = q.nbrs
    q.i, q.j, q.d0 = m.i, m.j, near
    q.nbrs = kept
    p = q.unfold_negative(p, 32, 25, 0.01, "nlarea")
    p = smooth_folds(m, p, say)
    say(f"  {q.t} steps, {q.evals} energies, {time.time() - t0:.0f} s")
    return p


def main() -> int:
    a = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    a.add_argument("--head", required=True)
    a.add_argument("--hemi", required=True)
    a.add_argument("--call", choices=("full", "quick"), default="full")
    a.add_argument("--draws", choices=("apart", "sector", "random"), default="apart")
    a.add_argument("--seed", type=int, default=1)
    a.add_argument("--out", required=True)
    o = a.parse_args()
    if o.call == "quick":
        x, faces = tool.read_surface(tool.recorded(o.head) / "surf" / f"{o.hemi}.inflated.nofix")
        p = run_quick(x, faces)
    else:
        p = full(o.head, o.hemi, o.draws, o.seed)
    np.save(o.out, p)
    out = tool.CALLS[o.call]["out"]
    ref, faces = tool.read_surface(tool.recorded(o.head) / "surf" / f"{o.hemi}.{out}")
    fa, fb = tool.folded(ref, faces), tool.folded(p, faces)
    print(f"folded: FreeSurfer {fa.sum()}, the model {fb.sum()}, in both {(fa & fb).sum()}")
    print("against FreeSurfer's:", {k: round(v, 3) for k, v in tool.displacement(ref, p).items()})
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
