# SPDX-License-Identifier: Apache-2.0
"""A head whose left surfaces have their vertices and faces numbered along Hilbert's curve through space: what a program costs when the numbers
of its files follow space. FreeSurfer's do not: two vertices with numbers next to each other may lie 50 mm apart.

    python -P renumbered.py <a subject's folder> <a new one>

Surfaces, maps, labels and annotations of `surf/lh.*` and `label/lh.*` are written over in the copy. A placement of it is another surface (the vertices have
their turns in another order), so only its times say something."""

from __future__ import annotations

import shutil
import struct
import sys
from pathlib import Path

import numpy as np

BITS = 10


def surface(f: Path) -> tuple[bytes, np.ndarray, np.ndarray, bytes]:
    r = f.read_bytes()
    at = r.index(b"\n\n", 3) + 2
    n, m = (int(x) for x in np.frombuffer(r, ">i4", 2, at))
    x = np.frombuffer(r, ">f4", 3 * n, at + 8).reshape(-1, 3)
    t = np.frombuffer(r, ">i4", 3 * m, at + 8 + 12 * n).reshape(-1, 3)
    return r[: at + 8], x, t, r[at + 8 + 12 * (n + m) :]


def along_curve(p: np.ndarray) -> np.ndarray:
    """Each place's number along the curve through a cube of 512 mm, in steps of half a millimetre (Skilling 2004)."""
    x = [np.minimum(((p[:, k].astype(float) + 256) * 2).astype(np.int64), 2**BITS - 1) for k in range(3)]  # fmt: skip
    for q in range(BITS - 1, 0, -1):
        low = (1 << q) - 1
        x[0] = np.where((x[0] >> q) & 1 == 1, x[0] ^ low, x[0])
        for i in (1, 2):
            on, t = (x[i] >> q) & 1 == 1, (x[0] ^ x[i]) & low
            x[0], x[i] = np.where(on, x[0] ^ low, x[0] ^ t), np.where(on, x[i], x[i] ^ t)
    x[1] = x[1] ^ x[0]
    x[2] = x[2] ^ x[1]
    t = np.zeros_like(x[0])
    for q in range(1, BITS):
        t = np.where((x[2] >> q) & 1 == 1, t ^ ((1 << q) - 1), t)
    key = np.zeros_like(x[0])
    for q in range(BITS - 1, -1, -1):
        for c in x:
            key = key << 1 | (((c ^ t) >> q) & 1)
    return key


def main() -> None:
    source, to = map(Path, sys.argv[1:3])
    shutil.copytree(source, to)
    first = next(f for f in (to / "surf/lh.white", to / "surf/lh.orig") if f.is_file())
    _, x, t, _ = surface(first)
    n = len(x)
    old = np.argsort(along_curve(x), kind="stable")
    new = np.empty(n, int)
    new[old] = np.arange(n)
    order = np.argsort(along_curve(x[t].mean(1)), kind="stable")
    for f in sorted((to / "surf").glob("lh.*")):
        r = f.read_bytes()
        if r[:3] == b"\xff\xff\xff":
            f.write_bytes(r[:15] + np.frombuffer(r, ">f4", n, 15)[old].tobytes())
        elif r[:3] == b"\xff\xff\xfe":
            head, y, faces, end = surface(f)
            faces = new[faces][order].astype(">i4")
            f.write_bytes(head + y[old].tobytes() + faces.tobytes() + end)
    for f in sorted((to / "label").glob("lh.*.label")):
        lines = f.read_text().splitlines()
        rows = [w.split() for w in lines[2:]]
        rows = [" ".join([str(new[int(w[0])]), *w[1:]]) for w in rows]
        f.write_text("\n".join([*lines[:2], *rows]) + "\n")
    for f in sorted((to / "label").glob("lh.*.annot")):
        r = f.read_bytes()
        (m,) = struct.unpack(">i", r[:4])
        pairs = np.frombuffer(r, ">i4", 2 * m, 4).reshape(-1, 2).copy()
        pairs[:, 0] = new[pairs[:, 0]]
        f.write_bytes(r[:4] + pairs.astype(">i4").tobytes() + r[4 + 8 * m :])


if __name__ == "__main__":
    main()
