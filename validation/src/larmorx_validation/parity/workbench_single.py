# SPDX-License-Identifier: Apache-2.0
"""Two of ``wb_command``'s decisions bit for bit, in single precision, written down from the specifications alone:

- the triangle a point belongs to and the shares of its corners (``specs/wb-surface-sphere-project-unproject.md`` §5);
- the points of a voxel inside a vertex's solid (``specs/wb-volume-to-surface-mapping.md`` §4.1).

Open to clean-room implementers. It is made to be read, not to be fast; the proof of ties (``workbench_ties.py``) asks it
where a decision of the original's is one of rounding. ``validation/investigations/workbench/bits.py`` puts it beside the
official program's answers."""

from __future__ import annotations

import numpy as np

F = np.float32


def dot(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    """The product of directions, added from left to right."""
    p = a * b
    total = p[..., 0]
    for k in range(1, p.shape[-1]):
        total = total + p[..., k]
    return total


def direction(v: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """A vector's direction and length."""
    length = np.sqrt(dot(v, v))
    return np.where((length == 0)[..., None], v, v / length[..., None]), length


# ---- the nearest triangle (§5) -------------------------------------------------------------------

EDGES = ((0, 2), (1, 0), (2, 1))
INSIDE = 3


class Triangles:
    """§5.1 and §5.2 for all triangles of a surface at once."""

    def __init__(self, points: np.ndarray, triangles: np.ndarray) -> None:
        self.triangles = triangles
        self.t = t = points.astype(F)[triangles]
        x, _ = direction(t[:, 1] - t[:, 0])
        d = t[:, 2] - t[:, 0]
        y, height = direction(d - x * dot(x, d)[:, None])
        self.flat = (height == 0) | (np.abs(dot(x, y)) > F(0.01))
        self.axes = np.stack([x, y], 1)
        self.corners = np.stack([self.in_frame(t[:, k]) for k in range(3)], 1)

    def in_frame(self, q: np.ndarray) -> np.ndarray:
        away = q - self.t[:, 0]
        return np.stack([dot(self.axes[:, 0], away), dot(self.axes[:, 1], away)], 1)

    def nearest(self, p: np.ndarray) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
        """The distance of a point to each triangle, the place, and what the place is on: a corner (0 to 2), the inside
        (3), an edge (4 to 6)."""
        n, rows = len(self.t), np.arange(len(self.t))
        c, q = self.corners, self.in_frame(np.broadcast_to(p, (len(self.t), 3)))
        found, waits = np.full(n, -1), np.full(n, -1)
        squared = np.zeros(n, F)
        place = np.zeros((n, 2), F)
        for k, (i, j) in enumerate(EDGES):
            e, length = direction(c[:, j] - c[:, i])
            inwards = c[:, 3 - i - j] - c[:, i]
            inwards = np.where((length == 0)[:, None], inwards, inwards - e * dot(inwards, e)[:, None])  # fmt: skip
            away = q - c[:, i]
            outside = (dot(away, inwards) < 0) & (found < 0)
            along = dot(away, e)
            found[outside & (length == 0)] = i
            outside &= length != 0
            corner = np.where(along <= 0, i, np.where(along >= length, j, -1))
            on = outside & (corner < 0)
            found[on] = 4 + k
            place[on] = (c[:, i] + e * along[:, None])[on]
            some = outside & (corner >= 0)
            far = dot(q - c[rows, corner], q - c[rows, corner])
            second = some & (waits >= 0)
            found[second] = np.where(far < squared, corner, waits)[second]
            first = some & (waits < 0)
            waits[first], squared[first] = corner[first], far[first]
        found = np.where(found < 0, np.where(waits >= 0, waits, INSIDE), found)
        place = np.where((found == INSIDE)[:, None], q, place)
        x, y = self.axes[:, 0], self.axes[:, 1]
        where = (x * place[:, :1] + y * place[:, 1:]) + self.t[:, 0]
        where = np.where((found < 3)[:, None], self.t[rows, np.minimum(found, 2)], where)
        if self.flat.any():
            other, on = self._on_edges(p)
            where = np.where(self.flat[:, None], other, where)
            found = np.where(self.flat, on, found)
        return np.sqrt(dot(p - where, p - where)), where, found

    def _on_edges(self, p: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
        best = None
        for k, (i, j) in enumerate(EDGES):
            start, end = self.t[:, i], self.t[:, j]
            e, length = direction(end - start)
            along = dot(e, p - start)
            at_start = ~(length > 0) | (along <= 0)
            on = np.where(at_start, i, np.where(along >= length, j, 4 + k))
            where = np.where((on == i)[:, None], start, np.where((on == j)[:, None], end, start + e * along[:, None]))  # fmt: skip
            far = dot(p - where, p - where)
            if best is None:
                best = [far, where, on]
                continue
            less = far < best[0]
            best = [
                np.where(less, far, best[0]),
                np.where(less[:, None], where, best[1]),
                np.where(less, on, best[2]),
            ]
        return best[1], best[2]

    def shares(self, k: int, q: np.ndarray, on: int) -> np.ndarray:
        """§5.2: the shares of triangle ``k``'s corners at its place ``q``."""
        t = self.t[k]
        if on < 3:
            return np.eye(3, dtype=F)[on]
        if on == INSIDE:
            a = t - q
            of = np.array([direction(cross(a[1], a[2]))[1], direction(cross(a[0], a[2]))[1], direction(cross(a[0], a[1]))[1]])  # fmt: skip
            w = of / ((of[0] + of[1]) + of[2])
        else:
            i, j = EDGES[on - 4]
            e, length = direction(t[j] - t[i])
            w = np.zeros(3, F)
            w[j] = dot(e, q - t[i]) / length
            w[i] = F(1) - w[j]
        return np.where(w < 0, F(0), w)


def cross(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    return np.array([a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]])  # fmt: skip


class Cells:
    """§5.3: the cells of a surface, and its search."""

    def __init__(self, points: np.ndarray, triangles: np.ndarray) -> None:
        self.of = Triangles(points, triangles)
        t = self.of.t
        low, high = t[:, 0].copy(), t[:, 0].copy()
        for k in (1, 2):
            low = np.where(t[:, k] < low, t[:, k], low)
            high = np.where(t[:, k] > high, t[:, k], high)
        self.low, self.high = low, high
        used = t.reshape(-1, 3)
        self.box = np.stack([np.nanmin(used, 0), np.nanmax(used, 0)])
        self.whole = self._divided(self.box, np.arange(len(t)))

    def _divided(self, box: np.ndarray, some: np.ndarray):
        """A cell: its box and its triangles, or its box and its eight parts."""
        middle = (box[0] + box[1]) * F(0.5)
        low, high = self.low[some], self.high[some]
        takes = np.where((low < middle) != (high < middle), 2, 1).prod(1)
        for n in range(50, len(some) + 1, 50):
            if (takes[:n] != 8).any() and takes[:n].sum() < 3 * n:
                break
        else:
            return box, some, None
        lower, upper = ~(low > middle), ~(high < middle)
        parts = []
        for k in range(8):
            half = np.array([k >> 2 & 1, k >> 1 & 1, k & 1], bool)
            part = np.stack([np.where(half, middle, box[0]), np.where(half, box[1], middle)])
            parts.append(self._divided(part, some[np.where(half, upper, lower).all(1)]))
        return box, None, parts

    def search(self, p: np.ndarray, limit: float | None = None) -> tuple[int, np.ndarray, int, float]:  # fmt: skip
        """The nearest triangle (-1: none), its place, what that is on, and its distance."""
        distances, places, on = self.of.nearest(p)
        asked = np.zeros(len(distances), bool)
        best, which = limit, -1
        heap = Heap()
        heap.add(0.0, self.whole)
        while heap.items:
            far, (_, some, parts) = heap.take()
            if best is not None and not far < best:
                continue
            for part in parts or ():
                far = self._distance(part[0], p)
                if best is None or far < best:
                    heap.add(far, part)
            for k in some if parts is None else ():
                if not asked[k] and (best is None or distances[k] < best):
                    best, which = distances[k], int(k)
                asked[k] = True
        return which, places[which], int(on[which]), float("nan") if which < 0 else float(best)

    @staticmethod
    def _distance(box: np.ndarray, p: np.ndarray) -> np.ndarray:
        away = np.where(p < box[0], box[0] - p, np.where(p > box[1], box[1] - p, F(0)))
        return np.sqrt(dot(away, away))


class Heap:
    """The order in which equally near cells come."""

    def __init__(self) -> None:
        self.items: list[tuple] = []

    def add(self, key: float, item: object) -> None:
        self.items.append((key, item))
        n = len(self.items) - 1
        while n and self.items[n][0] < self.items[(n - 1) // 2][0]:
            above = (n - 1) // 2
            self.items[n], self.items[above] = self.items[above], self.items[n]
            n = above

    def take(self) -> tuple:
        first, last = self.items[0], self.items.pop()
        if self.items:
            self.items[0], n = last, 0
            while 2 * n + 1 < len(self.items):
                below = 2 * n + 1
                if below + 1 < len(self.items) and self.items[below + 1][0] < self.items[below][0]:
                    below += 1
                if not self.items[below][0] < self.items[n][0]:
                    break
                self.items[n], self.items[below] = self.items[below], self.items[n]
                n = below
        return first


# ---- the ribbon's points (§4.1) ------------------------------------------------------------------


def planes(t: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """A, B and C of each triangle's plane, and whether they are numbers."""
    n, rows = len(t), np.arange(len(t))
    m = np.stack([t[..., 0], t[..., 1], np.ones(t.shape[:2], F), t[..., 2]], 2).astype(F)
    done = np.zeros(n, int)
    for k in range(4):
        size = np.where(np.arange(3) >= done[:, None], np.nan_to_num(np.abs(m[:, :, k]), nan=0, posinf=np.inf), -1)  # fmt: skip
        pivot = size.argmax(1)
        has = (done < 3) & (size[rows, pivot] > 0)
        r, at, to = rows[has], pivot[has], done[has]
        m[r, at], m[r, to] = m[r, to], m[r, at]
        m[r, to, k:] /= m[r, to, k][:, None]
        for row in range(3):
            other = to != row
            of = m[r[other], to[other]]
            m[r[other], row, k:] -= m[r[other], row, k][:, None] * of[:, k:]
        done[has] += 1
    abc = m[:, :, 3]
    return abc, np.isfinite((abc[:, 0] + abc[:, 1]) + abc[:, 2])


def under(points: np.ndarray, t: np.ndarray) -> np.ndarray:
    """Which points are under which triangles."""
    abc, there = planes(t)
    x, y, z = (points[:, k, None] for k in range(3))
    odd = np.zeros((len(points), len(t)), bool)
    for i, j in ((0, 1), (1, 2), (2, 0)):
        turned = (t[:, i, 0] < t[:, j, 0])[:, None]
        a, b = np.where(turned, t[:, i], t[:, j]), np.where(turned, t[:, j], t[:, i])
        across = (a[:, 0] < x) != (b[:, 0] < x)
        height = (a[:, 1] - b[:, 1]) / (a[:, 0] - b[:, 0]) * (x - b[:, 0]) + b[:, 1]
        odd ^= across & (height > y)
    return odd & there & ~(z >= (x * abc[:, 0] + y * abc[:, 1]) + abc[:, 2])


def solid(tri: np.ndarray, inner: np.ndarray, outer: np.ndarray, v: int, thin: bool) -> tuple[np.ndarray, np.ndarray]:  # fmt: skip
    """The caps of a vertex's solid and its side faces, two cuts of two triangles each."""
    caps, sides = [], []
    for one in tri:
        k = int(np.flatnonzero(one == v)[0])
        p, a, b = (np.stack([s[one[(k + n) % 3]] for s in (inner, outer)]) for n in range(3))
        if thin:
            u, v_, w = (np.stack([s[c] for s in (inner, outer)]) for c in one)
            h, g, m = (p + a) / F(2), (b + p) / F(2), ((u + v_) + w) / F(3)
            caps += [[p[0], g[0], m[0]], [p[0], m[0], h[0]], [p[1], h[1], m[1]], [p[1], m[1], g[1]]]
            faces = [(h[0], m[0], m[1], h[1]), (m[0], g[0], g[1], m[1])]
        else:
            caps += [[p[0], b[0], a[0]], [p[1], a[1], b[1]]]
            faces = [(a[0], b[0], b[1], a[1])]
        sides += [[[[c, d, e], [c, e, f]], [[c, d, f], [d, e, f]]] for c, d, e, f in faces]
    return np.array(caps, F).reshape(-1, 3, 3), np.array(sides, F).reshape(-1, 3, 3)


def inverse(form: np.ndarray) -> np.ndarray:
    """The inverse matrix (``specs/wb-command.md`` §9)."""
    m = np.concatenate([form.astype(F), np.eye(4, dtype=F)], 1)
    for k in range(4):
        at = k + int(np.abs(m[k:, k]).argmax())
        m[[k, at]] = m[[at, k]]
        m[k, k:] /= m[k, k]
        for row in range(k + 1, 4):
            m[row, k:] -= m[row, k] * m[k, k:]
    for k in range(3, 0, -1):
        for row in range(k):
            m[row, 4:] -= m[row, k] * m[k, 4:]
    return m[:, 4:]


def placed(form: np.ndarray, p: np.ndarray) -> np.ndarray:
    """A matrix's image of places: three products and the offset, from left to right."""
    return np.stack([dot(p, form[k, :3]) + form[k, 3] for k in range(3)], -1)


def inside(tri: np.ndarray, inner: np.ndarray, outer: np.ndarray, v: int, thin: bool, points: np.ndarray) -> np.ndarray:  # fmt: skip
    """How far each point is inside a vertex's solid: 2, 1 between the two cuts of a side face, 0."""
    caps, sides = solid(tri, inner, outer, v, thin)
    cuts = under(points, sides).reshape(len(points), -1, 2, 2).sum(3) & 1
    odd = (under(points, caps).sum(1) + cuts[:, :, 0].sum(1)) & 1
    return np.where((cuts[:, :, 0] != cuts[:, :, 1]).any(1), 1, 2 * odd)


def counted(tri: np.ndarray, inner: np.ndarray, outer: np.ndarray, v: int, thin: bool, form: np.ndarray, back: np.ndarray, shape: tuple[int, ...], n: int) -> dict[tuple[int, ...], float]:  # fmt: skip
    """The voxels of a vertex with the share of each that is inside its solid."""
    around = np.unique(tri) if len(tri) else np.array([v])
    index = placed(back, np.concatenate([inner[around], outer[around], inner[[v]], outer[[v]]]))
    low = np.maximum(np.ceil(index.min(0) - F(0.5)), 0).astype(int)
    high = np.minimum(np.floor(index.max(0) + F(0.5)), np.array(shape) - 1).astype(int)
    if (high < low).any():
        return {}
    voxels = np.stack(np.meshgrid(*map(np.arange, low, high + 1), indexing="ij"), -1).reshape(-1, 3)  # fmt: skip
    s = (form[:3, :3] / F(n)).T
    corner = placed(form, voxels.astype(F) - F(0.5)) + ((s[0] * F(0.5) + s[1] * F(0.5)) + s[2] * F(0.5))  # fmt: skip
    steps = np.stack(np.meshgrid(*[np.arange(n, dtype=F)] * 3, indexing="ij"), -1).reshape(-1, 3)
    points = corner[:, None]
    for k in range(3):
        points = points + steps[:, k, None] * s[k]
    count = inside(tri, inner, outer, v, thin, points.reshape(-1, 3)).reshape(len(voxels), -1).sum(1)  # fmt: skip
    return {tuple(map(int, x)): c / (2 * n**3) for x, c in zip(voxels, count, strict=True) if c}
