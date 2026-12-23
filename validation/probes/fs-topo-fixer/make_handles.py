# SPDX-License-Identifier: Apache-2.0
"""Small closed surfaces of high genus for the loop finder's odd shapes (``cmp_unit.sh --cut``).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it belongs to the replica's probe).

Each surface is an icosahedron divided ``n`` times (``n`` 0 to 3), its vertices moved a little, with
handles added: two triangles without a common vertex (and without an edge between them) taken out
and their borders joined by six triangles. Few vertices and many handles give vertices with many
faces, loops of three or four faces and loops that meet themselves, which the recorded surfaces
hardly have. Seeded: the same surfaces every time.

    python -P validation/probes/fs-topo-fixer/make_handles.py <folder> [--count N] [--seed S] [--divide D]
"""

from __future__ import annotations

import argparse
from pathlib import Path

import nibabel.freesurfer as nfs
import numpy as np


def icosphere(n: int) -> tuple[np.ndarray, list[tuple[int, int, int]]]:
    p = (1 + 5**0.5) / 2
    v = [(-1, p, 0), (1, p, 0), (-1, -p, 0), (1, -p, 0), (0, -1, p), (0, 1, p), (0, -1, -p),
         (0, 1, -p), (p, 0, -1), (p, 0, 1), (-p, 0, -1), (-p, 0, 1)]  # fmt: skip
    f = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4),
         (11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9),
         (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]  # fmt: skip
    v = [np.array(x, float) / np.linalg.norm(x) for x in v]
    for _ in range(n):
        mid: dict[tuple[int, int], int] = {}

        def half(a: int, b: int, mid=mid) -> int:
            key = (min(a, b), max(a, b))
            if key not in mid:
                m = v[a] + v[b]
                v.append(m / np.linalg.norm(m))
                mid[key] = len(v) - 1
            return mid[key]

        g = []
        for a, b, c in f:
            ab, bc, ca = half(a, b), half(b, c), half(c, a)
            g += [(a, ab, ca), (b, bc, ab), (c, ca, bc), (ab, bc, ca)]
        f = g
    return np.array(v), f


def edges(f) -> set[tuple[int, int]]:
    return {
        (min(a, b), max(a, b)) for t in f for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0]))
    }


def add_handle(f: list, rng: np.random.Generator) -> bool:
    e = edges(f)
    for _ in range(200):
        i, j = (int(k) for k in rng.integers(0, len(f), 2))
        if i == j or set(f[i]) & set(f[j]):
            continue
        a, b = f[i], f[j]
        turn = int(rng.integers(0, 3))
        # the second border runs the other way round
        b = tuple(b[(turn - k) % 3] for k in range(3))
        new = []
        for k in range(3):
            m = (k + 1) % 3
            new += [(a[k], a[m], b[k]), (a[m], b[m], b[k])]
        wanted = edges(new) - edges([a]) - edges([b])
        if len(wanted) != 6 or wanted & e:
            continue
        f[:] = [t for k, t in enumerate(f) if k not in (i, j)] + new
        return True
    return False


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folder", type=Path)
    ap.add_argument("--count", type=int, default=400)
    ap.add_argument("--seed", type=int, default=77)
    ap.add_argument("--divide", type=int, help="every surface divided this often (0 to 3)")
    a = ap.parse_args()
    a.folder.mkdir(parents=True, exist_ok=True)
    rng = np.random.default_rng(a.seed)
    for k in range(a.count):
        n = k % 4 if a.divide is None else a.divide
        v, f = icosphere(n)
        handles = 0
        for _ in range(int(rng.integers(1, (3, 8, 24, 60)[n] + 1))):
            handles += add_handle(f, rng)
        order = rng.permutation(len(f))
        faces = np.array([np.roll(f[i], int(rng.integers(0, 3))) for i in order])
        v = 50 * v + rng.normal(0, 1, v.shape)
        number = np.bincount(faces.ravel(), minlength=len(v))
        assert number.min() >= 3
        assert len(v) - len(edges(faces.tolist())) + len(faces) == 2 - 2 * handles
        nfs.write_geometry(str(a.folder / f"lh.handles{k:04d}"), v.astype(">f4"), faces)
    print(f"{a.count} surfaces")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
