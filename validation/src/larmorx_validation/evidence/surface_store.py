# SPDX-License-Identifier: Apache-2.0
"""How a new surface example keeps a mesh in about a third of the room (the published site has a budget): the site's
viewer (``static/js/surface-example.js``, ``unpack``) reads each form back.

- **The faces** (``pack: fan``): their order means nothing, so each is turned to begin with its smallest vertex and
  the faces around one vertex follow each other, the last corner of one the second of the next. What is kept: how
  many faces begin with each vertex (``counts``), which of them start a new run (``starts``, a bit a face), the third
  corner of every face and the second of those that start a run, both less the first (``c``, ``b``).
- **The coordinates** (``pack: near``): to 1/256 mm, each vertex less the mean (rounded down) of those of its neighbours
  that come before it, all x, then all y, then all z.
  The numbers, comparisons and verdicts of a page are computed from the files' own values, never from these.
- **A paint** (``scale``, ``inter``): 255 steps over its range."""

from __future__ import annotations

import numpy as np

#: The step of a stored coordinate, in millimetres.
STEP = 1 / 256


def fan(faces: np.ndarray, vertices: int) -> dict[str, np.ndarray]:
    """The faces' four arrays."""
    first = faces.argmin(1)
    f = np.take_along_axis(faces, (first[:, None] + np.arange(3)) % 3, 1).astype(np.int64)
    f = f[np.lexsort((f[:, 2], f[:, 1], f[:, 0]))]
    counts = np.bincount(f[:, 0], minlength=vertices)
    if counts.max() > 255:
        raise ValueError(f"a vertex begins {counts.max()} faces")
    out, starts = [], []
    ends = np.cumsum(counts)
    rows = f.tolist()
    for v in np.flatnonzero(counts):
        around = rows[ends[v] - counts[v] : ends[v]]
        after = {b: (b, c) for _, b, c in around}
        thirds = {c for _, _, c in around}
        # a run begins at a side no other face of the vertex ends with; a closed one anywhere
        for b0, _ in [(b, c) for _, b, c in around if b not in thirds] + [
            (b, c) for _, b, c in around
        ]:
            b, new = b0, True
            while b in after:
                b, c = after.pop(b)
                out.append((v, b, c))
                starts.append(new)
                b, new = c, False
        if len(out) != ends[v]:
            raise ValueError(f"vertex {v}: a face is there twice")
    done = np.array(out, dtype=np.int64)
    new = np.array(starts, dtype=bool)
    return {
        "counts": counts.astype("u1"),
        "starts": np.packbits(new, bitorder="little"),
        "c": (done[:, 2] - done[:, 0]).astype("<i4"),
        "b": (done[new, 1] - done[new, 0]).astype("<i4"),
    }


def unfan(p: dict[str, np.ndarray]) -> np.ndarray:
    """The faces back (as the viewer reads them): the same ones, in another order."""
    a = np.repeat(np.arange(len(p["counts"])), p["counts"])
    c = a + p["c"]
    new = np.unpackbits(p["starts"], bitorder="little")[: len(a)].astype(bool)
    b = np.concatenate([[0], c[:-1]])
    b[new] = a[new] + p["b"]
    return np.stack([a, b, c], 1)


def _before(faces: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Each face's sides as (vertex, a neighbour before it)."""
    e = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    return e.max(1), e.min(1)


def near(xyz: np.ndarray, faces: np.ndarray) -> np.ndarray:
    """The coordinates' array."""
    q = np.rint(np.asarray(xyz, dtype=np.float64).reshape(-1, 3) / STEP).astype(np.int64)
    if np.abs(q).max() > 32767:
        raise ValueError("a coordinate past 128 mm")
    v, u = _before(faces)
    count = np.maximum(np.bincount(v, minlength=len(q)), 1)
    out = [
        x - np.bincount(v, weights=x[u], minlength=len(q)).astype(np.int64) // count for x in q.T
    ]
    # (a difference past the type's end comes back by the same wrap)
    return np.concatenate(out).astype("<i4").astype("<i2")


def far(p: np.ndarray, faces: np.ndarray) -> np.ndarray:
    """The coordinates back (as the viewer reads them)."""
    d = p.reshape(3, -1).T.astype(np.int64)
    v, u = _before(faces)
    order = np.argsort(v, kind="stable")
    ends = np.searchsorted(v[order], np.arange(len(d)), side="right")
    u, q, a = u[order], np.zeros_like(d), 0
    for i, b in enumerate(ends):
        mean = q[u[a:b]].sum(0) // (b - a) if b > a else 0
        q[i] = (d[i] + mean + 32768) % 65536 - 32768
        a = b
    return (q * STEP).astype("<f4")


def paint(value: np.ndarray, low: float, high: float) -> tuple[np.ndarray, float, float]:
    """A paint's array, its scale and its first value."""
    scale = (high - low) / 255
    v = np.nan_to_num(np.asarray(value, dtype=np.float64), nan=low)
    return np.clip(np.rint((v - low) / scale), 0, 255).astype("u1"), scale, low
