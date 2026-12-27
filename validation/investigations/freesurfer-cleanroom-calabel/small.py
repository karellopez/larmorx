# SPDX-License-Identifier: Apache-2.0
"""`mri_ca_label` on a small atlas and small heads, FreeSurfer's official program beside a candidate:
the options and the short command lines, some seconds a run (README.md).

    python -P small.py --candidate '<command line>' [--only <names>] [--show <n>] [--threads 2] [--jobs 1]

The atlas (64^3 voxels, a prior point every 2 and a node every 4, with the labels beside each class), the heads
and the transforms are made here from seeded random numbers and plain arithmetic: the atlas counts ten
heads whose structures lie a little apart. FreeSurfer runs through the oracle-output cache; every file
written, both streams (times and memory masked) and the exit status must be equal.
"""

from __future__ import annotations

import argparse
import difflib
import fcntl
import gzip
import hashlib
import os
import re
import shlex
import struct
import subprocess
import sys
import threading
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mri-ca-label-compare"))
import calabel  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.parity import freesurfer_words  # noqa: E402

N = 64
#: The labels of a head: mean and variance in the atlas.
CLASSES = {0: (6.0, 30.0), 2: (107.0, 40.0), 41: (106.0, 42.0), 3: (64.0, 70.0), 42: (65.0, 66.0), 4: (24.0, 60.0),
           43: (25.0, 55.0), 5: (30.0, 80.0), 44: (31.0, 75.0), 17: (72.0, 40.0), 53: (73.0, 45.0), 18: (69.0, 38.0),
           54: (70.0, 36.0), 24: (38.0, 90.0), 12: (88.0, 35.0), 51: (87.0, 33.0), 13: (98.0, 30.0), 52: (97.0, 28.0),
           10: (92.0, 44.0), 49: (91.0, 40.0), 16: (90.0, 50.0), 7: (96.0, 42.0), 46: (95.0, 40.0), 8: (62.0, 60.0),
           47: (61.0, 58.0), 31: (45.0, 110.0), 63: (46.0, 100.0), 77: (78.0, 60.0), 80: (58.0, 120.0), 14: (26.0, 50.0)}  # fmt: skip


def label(p: np.ndarray) -> np.ndarray:
    """The label at points (voxels, the last axis x, y, z; y down, z forward): shells of an ellipsoid, a left
    (larger x) and a right half, and the structures inside."""
    p = p / 2.0  # (the shapes are given in a head of 32 voxels)
    left = p[..., 0] > 16.0
    side = np.abs(p[..., 0] - 16.0)

    def ball(c: tuple[float, float, float], r: tuple[float, float, float]) -> np.ndarray:
        q = np.stack([side, p[..., 1], p[..., 2]], axis=-1)
        return (((q - np.array(c)) / np.array(r)) ** 2).sum(-1) < 1.0

    q = (p - np.array([16.0, 15.0, 16.0])) / np.array([13.0, 11.5, 12.5])
    r = np.sqrt((q**2).sum(-1))
    out = np.zeros(p.shape[:-1], dtype=np.int32)
    out[r < 1.0] = 24
    pairs = [
        (r < 0.9, 3, 42),
        (r < 0.68, 2, 41),
        (ball((5.0, 23.0, 8.0), (4.5, 3.4, 4.4)), 8, 47),
        (ball((4.5, 23.0, 8.5), (2.6, 1.7, 2.6)), 7, 46),
        (ball((3.0, 15.0, 15.5), (2.2, 2.4, 3.4)), 10, 49),
        (ball((5.4, 14.5, 18.5), (1.5, 2.2, 2.6)), 13, 52),
        (ball((7.2, 14.4, 18.5), (1.4, 2.6, 3.4)), 12, 51),
        (ball((2.6, 10.8, 16.0), (2.2, 2.0, 5.0)), 4, 43),
        (ball((3.0, 11.6, 14.0), (0.8, 0.8, 1.8)), 31, 63),
        (ball((6.6, 20.2, 14.0), (2.3, 1.6, 3.8)), 17, 53),
        (ball((6.6, 18.7, 13.0), (1.7, 0.8, 2.6)), 5, 44),
        (ball((6.2, 20.0, 19.2), (2.0, 1.7, 1.7)), 18, 54),
    ]
    for where, a, b in pairs:
        out = np.where(where, np.where(left, a, b), out)
    out = np.where((side < 0.7) & ball((0.0, 14.0, 17.0), (0.9, 2.6, 3.0)), 14, out)
    return np.where(ball((0.0, 21.5, 12.0), (2.2, 5.0, 2.2)), 16, out)


def grid(n: int, step: float) -> np.ndarray:
    a = np.arange(n) * step
    return np.stack(np.meshgrid(a, a, a, indexing="ij"), axis=-1)


def spotted(rng: np.random.Generator, k: np.ndarray, few: int) -> np.ndarray:
    """Hypointensities in the white matter and beside it."""
    spots = rng.integers(0, 1000, size=k.shape)
    out = np.where(np.isin(k, (2, 41)) & (spots < few), 77, k)
    return np.where(np.isin(k, (3, 42, 17)) & (spots < few // 3), 80, out)


def training() -> list[np.ndarray]:
    rng = np.random.default_rng(5)
    out = []
    for _ in range(10):
        move = rng.integers(-12, 13, size=3) / 10.0
        size = 1.0 + rng.integers(-40, 41, size=3) / 1000.0
        out.append(spotted(rng, label((grid(N, 1.0) - 32.0) * size + 32.0 + move), 12))
    return out


def images_of(m: float, v: float, how: str) -> list[float]:
    """A class's means and the upper triangle of its covariance in an atlas of several images: ``two``, ``three``,
    ``thin`` (three, the last one's variance about a ten thousandth of the others'), ``pair`` (two) and ``x``, ``xyz``
    (one or two and their derivatives)."""
    if how == "two":
        return [m, 230 - 1.5 * m, v, -0.4 * v, 1.5 * v]
    if how == "three":
        return [m, 230 - 1.5 * m, 30 + m, v, -0.4 * v, 0.3 * v, 1.5 * v, -0.2 * v, 0.8 * v]
    if how == "thin":
        return [m, 230 - 1.5 * m, 30 + m, v, -0.4 * v, 0, 1.5 * v, 0, v * 0.00012 + (m % 1) * 0.004]
    if how == "x":
        return [m, 0.5 - m / 200, v, 0.1 * v, 9 + v / 10]
    # one image's or two images' three derivatives
    k = {"xyz": 1, "pairs": 2}[how]
    n = 4 * k
    means = [m, 230 - 1.5 * m][:k] + [(i - 2) * m / 300 for i in range(3 * k)]
    tri = []
    for r in range(n):
        for c in range(r, n):
            if r == c:
                tri.append(v * (1 + r / 2) if r < k else 8 + v / (8 + r))
            else:
                tri.append(((r + 2 * c) % 5 - 2) * 0.4)
    return means + tri


def atlas_bytes(
    tissue: bool = False,
    named: dict[int, int] | None = None,
    sided: bool = False,
    how: str | None = None,
    flags: int = 0,
) -> bytes:
    """Version 5.0 with the labels beside each class; ``tissue``: each class's T1 and proton density in place of
    its intensity; ``named``: some labels under other numbers; ``sided``: the hypointensities by their side; ``how``:
    of several images (:func:`images_of`); ``flags``: the file's."""
    heads = training()
    if sided:
        left = np.arange(N)[:, None, None] > N // 2
        heads = [np.where(h == 77, np.where(left, 78, 79), h) for h in heads]
    for old, new in (named or {}).items():
        heads = [np.where(h == old, new, h) for h in heads]
    known = (
        CLASSES
        | {78: CLASSES[77], 79: CLASSES[77]}
        | {new: CLASSES[old] for old, new in (named or {}).items()}
    )
    inputs = 2 if tissue else {None: 1, "two": 2, "x": 2, "xyz": 4, "pairs": 8}.get(how, 3)
    b = [struct.pack(">fff3i3i2i", 5.0, 2.0, 4.0, 32, 32, 32, 16, 16, 16, inputs, flags)]
    steps = ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))
    padded = [np.pad(h, 1, mode="edge") for h in heads]
    for x in range(16):
        for y in range(16):
            for z in range(16):
                cut = (
                    slice(4 * x + 1, 4 * x + 5),
                    slice(4 * y + 1, 4 * y + 5),
                    slice(4 * z + 1, 4 * z + 5),
                )
                own = np.stack([p[cut] for p in padded])
                beside = [np.stack([p[tuple(slice(c.start + d, c.stop + d) for c, d in zip(cut, s, strict=True))] for p in padded])
                          for s in steps]  # fmt: skip
                labels = list(dict.fromkeys(own.ravel().tolist()))
                b.append(struct.pack(">2i", len(labels), own.size))
                for k in labels:
                    m, v = known[k]
                    m, v = m + ((x + 2 * y + 3 * z + k) % 5) / 2.0, v + (x + y * z) % 7
                    if tissue:
                        b.append(struct.pack(">i5f", k, 3600 - 26 * m, 1400 - 3 * m, 90 * v, 5 * v, 40 * v))  # fmt: skip
                    elif how:
                        of = images_of(m, v, how)
                        b.append(struct.pack(f">i{len(of)}f", k, *of))
                    else:
                        b.append(struct.pack(">iff", k, m, v))
                    here = own == k
                    for side in beside:
                        seen, count = np.unique(side[here], return_counts=True)
                        b.append(struct.pack(">i", len(seen)))
                        b.extend(
                            struct.pack(">if", int(a), float(c) / here.sum())
                            for a, c in zip(seen, count, strict=True)
                        )
    for x in range(32):
        for y in range(32):
            for z in range(32):
                own = np.stack([h[2 * x : 2 * x + 2, 2 * y : 2 * y + 2, 2 * z : 2 * z + 2] for h in heads])  # fmt: skip
                seen, count = np.unique(own, return_counts=True)
                b.append(struct.pack(">2i", len(seen), own.size))
                b.extend(
                    struct.pack(">if", int(a), float(c) / own.size)
                    for a, c in zip(seen, count, strict=True)
                )
    b.append(struct.pack(">5i", 0xAB2C, 2, 1, 2 if tissue else 0, 3))
    b.append(struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0))
    b.append(struct.pack(">3i3f", N, N, N, 1.0, 1.0, 1.0))
    return b"".join(b)


#: From a head's voxels to the atlas's: turn about x, sizes, shift.
TURN, SIZES, SHIFT = 0.06, (1.03, 0.98, 1.01), (1.3, -2.1, 0.8)


def affine() -> np.ndarray:
    m = np.eye(4)
    m[:3, :3] = np.array([[1, 0, 0], [0, 1, TURN], [0, -TURN, 1]]) @ np.diag(SIZES)
    m[:3, 3] = np.array(SHIFT) + 32.0 - m[:3, :3] @ np.full(3, 32.0)
    return m


def head(seed: int, gain: float, few: int = 30) -> tuple[np.ndarray, np.ndarray]:
    """A head (its values and labels) that :func:`affine` takes to the atlas, with noise."""
    rng = np.random.default_rng(seed)
    m = affine()
    k = label(grid(N, 1.0) @ m[:3, :3].T + m[:3, 3])
    k = spotted(rng, k, few)
    v = np.zeros(k.shape)
    for name, (mean, _) in CLASSES.items():
        v[k == name] = mean
    # (sums of whole numbers: a bell without a transcendental function)
    v = np.floor(v * gain) + rng.integers(-4, 5, size=(3, *k.shape)).sum(axis=0)
    v[k == 0] = 0
    return np.clip(v, 0, 255), k


def lines_bytes(lines: list[str]) -> bytes:
    """An MGH file's tags that keep command lines."""
    return b"".join(struct.pack(">iq", 3, len(s) + 1) + s.encode() + b"\0" for s in lines)


def volume_bytes(
    v: np.ndarray,
    kind: int = 0,
    sequence: tuple[float, float, float] = (2000.0, 0.15, 3.0),
    axes: tuple[float, ...] = (1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0),
) -> bytes:
    """An MGH file of the values as bytes (0), numbers of 32 bits (1), shorts (4) or floats (3); ``axes``: the
    voxels' sizes and directions."""
    w, h, d = v.shape
    b = struct.pack(">7ih", 1, w, h, d, 1, kind, 0, 1)
    b += struct.pack(">15f", *axes, 0.5, -0.25, 0.0)
    b = b.ljust(284, b"\0")
    b += v.transpose(2, 1, 0).astype({0: ">u1", 1: ">i4", 4: ">i2", 3: ">f4"}[kind]).tobytes()
    return b + struct.pack(">4f", *sequence, 0.0)


def stem(gap: int = 0) -> tuple[np.ndarray, np.ndarray]:
    """Labels of a brain stem with the fourth ventricle behind it, a canal of the ventricle up through it, and the
    third ventricle above; and an image of them, with some black voxels. ``gap``: slices of the canal left out (below 0: none, and
    the ventricle's upper end open)."""
    p = grid(N, 1.0)

    def ball(c: tuple[float, float, float], r: tuple[float, float, float]) -> np.ndarray:
        return (((p - np.array(c)) / np.array(r)) ** 2).sum(-1) < 1.0

    k = np.where(ball((32, 40, 28), (8, 15, 8)), 16, 0)
    k = np.where(ball((32, 46, 20), (5, 7, 6)), 15, k)
    canal = (
        (np.abs(p[..., 0] - 32) + np.abs(p[..., 2] - 25) < 2.5)
        & (p[..., 1] > 33)
        & (p[..., 1] < 46)
    )
    k = np.where(canal & ((p[..., 1] < 37) | (p[..., 1] > 36 + gap)), 15, k)
    if gap < 0:  # the ventricle open to the outside above its canal
        k = np.where(ball((30, 31, 21), (3, 3, 5)), 15, k)
    k = np.where(ball((32, 21, 31), (2.5, 5, 7)), 14, k)
    k = np.where(ball((14, 20, 32), (6, 6, 12)), 41, k)
    rng = np.random.default_rng(23)
    v = np.where(k == 16, 90, np.where(k == 41, 107, np.where(k > 0, 30, 0)))
    v = np.where(v > 0, v + rng.integers(-6, 7, size=k.shape), 0)
    return k, np.where(rng.integers(0, 4, size=k.shape) == 0, 1, v)


def geometry(name: str) -> bytes:
    b = struct.pack(">4i", 1, N, N, N)
    b += struct.pack(">15f", 1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0.5, -0.25, 0.0)
    return b + name.encode().ljust(512, b"\0")


def morph_bytes(wider: float = 1.0) -> bytes:
    """The affine's morph, its nodes pulled about by whole tenths of a voxel; ``wider``: spread out from the
    image's middle, the outer nodes past its faces."""
    m = np.linalg.inv(affine())
    p = grid(32, 2.0)
    q = p @ m[:3, :3].T + m[:3, 3]
    rng = np.random.default_rng(3)
    q = q + rng.integers(-3, 4, size=q.shape) / 10.0
    q = 32.0 + wider * (q - 32.0)
    nodes = np.zeros(
        (32, 32, 32), dtype=[("orig", ">f4", 3), ("pos", ">f4", 3), ("node", ">i4", 3)]
    )
    nodes["orig"], nodes["pos"] = p, q
    nodes["node"] = grid(32, 1.0)
    text = "Matrix" + "".join(f" {v:10f}" for v in affine().ravel())
    b = struct.pack(">f3iif", 1.0, 32, 32, 32, 2, 0.0) + nodes.tobytes()
    b += struct.pack(">i", 10) + geometry("h.mgh") + geometry("a.gca")
    b += struct.pack(">ii", 11, 2)
    return b + struct.pack(">iiq", 31, 31, 1600) + text.encode().ljust(1600, b"\0")


def lta(m: np.ndarray) -> str:
    text = "type      = 0\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n"
    return text + "".join(" ".join(f"{v:.6f}" for v in r) + "\n" for r in m)


def lta_ras() -> str:
    """The affine between scanner coordinates, with the two geometries it goes between."""
    to = np.array([[-1, 0, 0, 0.5], [0, 0, 1, -0.25], [0, -1, 0, 0], [0, 0, 0, 1.0]])
    to[:3, 3] -= to[:3, :3] @ np.full(3, 32.0)
    text = lta(to @ affine() @ np.linalg.inv(to)).replace("type      = 0", "type      = 1")
    space = "".join(
        f"{what} volume info\nvalid = 1  # volume info valid\nfilename = {name}\nvolume = {N} {N} {N}\nvoxelsize = 1 1 1\n"
        "xras   = -1 0 0\nyras   = 0 0 -1\nzras   = 0 1 0\ncras   = 0.5 -0.25 0\n"
        for what, name in (("src", "h.mgh"), ("dst", "a.gca"))
    )
    return text + space


def surface_bytes(
    seed: int,
    centre: tuple[float, float, float],
    radii: tuple[float, float, float],
    away: tuple[int, int, int] | None = None,
) -> bytes:
    """A closed surface around a hemisphere, given in the head's voxels: an octahedron's faces cut in four four
    times, put on an ellipsoid with bumps. ``away``: with the geometry of a volume whose centre lies elsewhere."""
    points = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
    faces = [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)]
    points = [tuple(16 * c for c in p) for p in points]
    for _ in range(4):
        middle: dict[tuple[int, int], int] = {}

        def between(a: int, b: int, middle: dict = middle) -> int:
            key = (min(a, b), max(a, b))
            if key not in middle:
                middle[key] = len(points)
                points.append(
                    tuple((p + q) // 2 for p, q in zip(points[a], points[b], strict=True))
                )
            return middle[key]

        cut = []
        for a, b, c in faces:
            x, y, z = between(a, b), between(b, c), between(c, a)
            cut += [(a, x, z), (b, y, x), (c, z, y), (x, y, z)]
        faces = cut
    p = np.array(points, dtype=float)
    p /= np.sqrt((p**2).sum(1))[:, None]
    rng = np.random.default_rng(seed)
    p *= 1.0 + rng.integers(-4, 5, size=len(p))[:, None] / 100.0
    v = p * np.array(radii) + np.array(centre)
    # (voxels to the surface's coordinates; the axes' turn keeps the faces' sides)
    v = np.stack([N / 2 - v[:, 0], v[:, 2] - N / 2, N / 2 - v[:, 1]], axis=1)
    out = b"\xff\xff\xfemade by small.py\n\n" + struct.pack(">2i", len(v), len(faces))
    out += v.astype(">f4").tobytes() + np.array(faces, dtype=">i4").tobytes()
    if away:
        out += struct.pack(">3i", 2, 0, 20)
        out += (f"valid = 1  # volume info valid\nfilename = made.mgz\nvolume = {N} {N} {N}\n"
                "voxelsize = 1.0000 1.0000 1.0000\nxras   = -1.0000 0.0000 0.0000\nyras   = 0.0000 0.0000 -1.0000\n"
                f"zras   = 0.0000 1.0000 0.0000\ncras   = {away[0]}.0000 {away[1]}.0000 {away[2]}.0000\n").encode()  # fmt: skip
    return out


#: The files made for the runs: those every case has beside it, and those that only the cases that name them have
#: (the other cases' stored runs do not depend on them).
COMMON = (
    "a.gca",
    "h.mgh",
    "g.mgh",
    "f.mgh",
    "s.mgh",
    "k.mgh",
    "c.mgh",
    "seg.mgh",
    "m.mgh",
    "h.m3z",
    "h.lta",
    "i.txt",
    "j.txt",
)
RARE = (
    "ras.lta",
    "aq.mgh",
    "aqb.mgh",
    "aqv.mgh",
    "aqgap.mgh",
    "aqopen.mgh",
    "aqopenv.mgh",
    "aqrow.mgh",
    "aqrowv.mgh",
    "aqup.mgh",
    "aqupv.mgh",
    "p.m3z",
    "wm.mgh",
    "wi.mgh",
    "pons.gca",
    "sides.gca",
    "pd.gca",
    "t.mgh",
    "n.mgh",
    "kb.mgh",
    "dark.mgh",
    "x.mgh",
    "dim.mgh",
    "neg.mgh",
    "lh.in",
    "rh.in",
    "lh.moved",
    "rh.moved",
    "lh.off",
    "rh.off",
    "h2.mgh",
    "h2f.mgh",
    "h2s.mgh",
    "h3.mgh",
    "h3f.mgh",
    "small.mgh",
    "two.gca",
    "three.gca",
    "thin.gca",
    "twopons.gca",
    "twosides.gca",
    "x.gca",
    "y.gca",
    "z.gca",
    "xyz.gca",
    "pairs.gca",
    "r.txt",
    "fp.txt",
)
#: How each is made, and the bytes of those made so far.
_HOW: dict[str, Callable[[], bytes]] = {}
_HAVE: dict[str, bytes] = {}
_LOCK = threading.Lock()


def _make() -> None:
    if not _HOW:
        v, k = head(1, 0.95)
        w, _ = head(2, 1.06)
        seg = np.where(np.isin(k, (7, 8, 46, 47)), np.where(k == 7, 8, k), k)
        seg = np.where(np.isin(np.roll(k, 1, 1), (8, 47)), np.roll(k, 1, 1), seg)
        _HOW.update({
            "a.gca": lambda: atlas_bytes(),
            "h.mgh": lambda: volume_bytes(v),
            "g.mgh": lambda: volume_bytes(w),
            "f.mgh": lambda: volume_bytes(v + 0.25 * (v > 3), 3),
            "s.mgh": lambda: volume_bytes(v, 4),
            "k.mgh": lambda: volume_bytes(k, 1),
            "c.mgh": lambda: volume_bytes(v) + lines_bytes(["first a b", "second c"]),
            "seg.mgh": lambda: volume_bytes(seg, 1),
            "m.mgh": lambda: volume_bytes(np.where(v > 60, 1, 0)),
            "h.m3z": lambda: gzip.compress(morph_bytes(), 4, mtime=0),
            "h.lta": lambda: lta(affine()).encode(),
            "i.txt": lambda: b"2 Left_Cerebral_White_Matter 1.04 0.0 107\n3 Left_Cerebral_Cortex 0.95 1.0 61\n17 Left_Hippocampus 0.97 0.0 70\n",
            "j.txt": lambda: b"2 Left_Cerebral_White_Matter 1.02 0.0 107\n3 Left_Cerebral_Cortex 0.99 0.0 61\n17 Left_Hippocampus 0.99 2.0 70\n",
        })  # fmt: skip
        rng = np.random.default_rng(17)
        # balls of dark white matter, as large as its hypointensities are in the old
        dark = v.copy()
        for _ in range(60):
            c = rng.integers(8, 56, size=3)
            ball = ((grid(N, 1.0) - c) ** 2).sum(-1) < rng.integers(4, 26)
            dark = np.where(
                ball & np.isin(k, (2, 41, 77)), rng.integers(68, 90, size=k.shape), dark
            )
        # the labels with holes beside the ventricles: small ones and a tunnel into the image's border
        holes = np.isin(k, (3, 42, 2, 41)) & (
            np.roll(np.isin(k, (4, 43)), 1, 2) | np.roll(np.isin(k, (4, 43)), 2, 1)
        )
        holed = np.where(holes & (rng.integers(0, 3, size=k.shape) > 0), 0, k)
        # a segmentation of the white matter that takes some of the voxels around it, by its values
        white = np.where(np.isin(k, (2, 41)), 110, 0)
        near = np.isin(k, (3, 42, 17, 53, 18, 54)) & (rng.integers(0, 6, size=k.shape) == 0)
        white = np.where(near, rng.integers(0, 256, size=k.shape), white)
        aq, aqv = stem()
        gap, _ = stem(6)
        opened, openedv = stem(-1)
        v2 = np.clip(
            np.where(
                k > 0,
                230 - np.floor(1.5 * v) + rng.integers(-6, 7, size=(2, *k.shape)).sum(axis=0),
                0,
            ),
            0,
            255,
        )
        v3 = np.clip(np.where(k > 0, 30 + v + rng.integers(-4, 5, size=k.shape), 0), 0, 255)
        upright = (1, 1, 1.5, 1, 0, 0, 0, 1, 0, 0, 0, 1)

        def up(a: np.ndarray) -> np.ndarray:
            """Columns to the right, rows to the front, slices to the top; fewer columns."""
            return a.transpose(0, 2, 1)[::-1, :, ::-1][6:58]

        _HOW.update({
            "ras.lta": lambda: lta_ras().encode(),
            "aq.mgh": lambda: volume_bytes(aq, 1),
            "aqb.mgh": lambda: volume_bytes(aq),
            "aqv.mgh": lambda: volume_bytes(aqv),
            "aqgap.mgh": lambda: volume_bytes(gap, 1),
            "aqopen.mgh": lambda: volume_bytes(opened, 4),
            "aqopenv.mgh": lambda: volume_bytes(openedv, 4),
            "aqrow.mgh": lambda: volume_bytes(aq[8:56], 1),
            "aqrowv.mgh": lambda: volume_bytes(aqv[8:56], 3),
            "aqup.mgh": lambda: volume_bytes(up(aq), 1, axes=upright),
            "aqupv.mgh": lambda: volume_bytes(up(aqv), axes=upright),
            "p.m3z": lambda: gzip.compress(morph_bytes(1.15), 4, mtime=0),
            "wm.mgh": lambda: volume_bytes(white),
            "wi.mgh": lambda: volume_bytes(white, 1),
            # (the brain stem as the pons, a label above 100, which FreeSurfer's loop over the labels needs)
            "pons.gca": lambda: atlas_bytes(named={16: 174}),
            # (the putamen as the caudate, which -wmsa asks for)
            "sides.gca": lambda: atlas_bytes(named={12: 11, 51: 50}, sided=True),
            "pd.gca": lambda: atlas_bytes(tissue=True),
            "t.mgh": lambda: volume_bytes(v, sequence=(20.0, 0.5, 3.0)),
            "n.mgh": lambda: volume_bytes(holed, 1),
            "kb.mgh": lambda: volume_bytes(k),
            "dark.mgh": lambda: volume_bytes(dark),
            "x.mgh": lambda: volume_bytes(np.clip(v * 2, 0, 255)),
            "neg.mgh": lambda: volume_bytes(np.where(v > 0, v - 100.0, 0), 3),
            "dim.mgh": lambda: volume_bytes(np.floor(v * 0.35)),
            # (surfaces for -wmsa -surf: around the halves, with another volume's geometry, beside the volume)
            "lh.in": lambda: surface_bytes(3, (44.0, 30.0, 32.0), (12.0, 20.0, 22.0)),
            "rh.in": lambda: surface_bytes(4, (20.0, 30.0, 32.0), (12.0, 20.0, 22.0)),
            "lh.moved": lambda: surface_bytes(5, (46.0, 32.0, 30.0), (10.0, 16.0, 20.0), (2, -3, 1)),
            "rh.moved": lambda: surface_bytes(6, (18.0, 30.0, 32.0), (11.5, 18.0, 21.0)),
            "lh.off": lambda: surface_bytes(7, (144.0, 30.0, 32.0), (5.0, 5.0, 5.0)),
            "rh.off": lambda: surface_bytes(8, (20.0, 30.0, 32.0), (12.0, 20.0, 22.0)),
            # (several images: a second one with the first one's values turned over, a third one)
            "h2.mgh": lambda: volume_bytes(v2),
            "h2f.mgh": lambda: volume_bytes(v2 + 0.375 * (v2 > 3), 3),
            "h2s.mgh": lambda: volume_bytes(v2, 4),
            "h3.mgh": lambda: volume_bytes(v3),
            "h3f.mgh": lambda: volume_bytes(v3 * 0.9 + 0.1, 3),
            "small.mgh": lambda: volume_bytes(v2[4:60]),
            "two.gca": lambda: atlas_bytes(how="two"),
            "three.gca": lambda: atlas_bytes(how="three"),
            "thin.gca": lambda: atlas_bytes(how="thin"),
            "twopons.gca": lambda: atlas_bytes(named={16: 174}, how="two"),
            "twosides.gca": lambda: atlas_bytes(named={12: 11, 51: 50}, sided=True, how="two"),
            "x.gca": lambda: atlas_bytes(how="x", flags=2),
            "y.gca": lambda: atlas_bytes(how="x", flags=4),
            "z.gca": lambda: atlas_bytes(how="x", flags=8),
            "xyz.gca": lambda: atlas_bytes(how="xyz", flags=14),
            "pairs.gca": lambda: atlas_bytes(how="pairs", flags=14),
            "r.txt": lambda: b"# label, intensity\n2 112\n41 109.5\n3 60\n42 61\n17 0\n53 78\n4 28\n\n",
            "fp.txt": lambda: b"2 790 1050\n41 790 1050\n3 1250 980\n42 1250 980\n4 2900 1100\n43 2900 1100\n",
        })  # fmt: skip


def call(name: str) -> tuple[dict[str, str], list[str]]:
    """A case's environment (its first words with ``=``) and its arguments."""
    words = CASES[name].split()
    n = next((i for i, w in enumerate(words) if not re.fullmatch(r"[A-Z_]+=.*", w)), len(words))
    return dict(w.split("=", 1) for w in words[:n]), words[n:]


def names(argv: list[str]) -> list[str]:
    """The made files a run may depend on: the common ones, and those its arguments name."""
    sides = [f"{side}.{name}" for side in ("lh", "rh") for name in argv]
    return [*COMMON, *(n for n in RARE if n in argv or n in sides)]


def named(d: Path, argv: list[str]) -> list[Path]:
    return [d / n for n in names(argv)]


def kept() -> Path:
    """Where the made files stay: a folder for each text of the part of this module that makes them."""
    text = Path(__file__).read_text(encoding="utf-8").split("\n#: Each case's arguments")[0]
    name = hashlib.sha256(text.encode()).hexdigest()[:16]
    return calabel.ws() / "oracles" / "inputs" / "fs-ca-label-small" / f"made-{name}"


def data_of(name: str) -> bytes:
    """A made file's bytes (an atlas takes seconds: kept)."""
    with _LOCK:
        if name not in _HAVE:
            path = kept() / name
            if not path.is_file():
                _make()
                path.parent.mkdir(parents=True, exist_ok=True)
                part = path.with_name(f"{name}.{os.getpid()}")
                part.write_bytes(_HOW[name]())
                part.replace(path)
            _HAVE[name] = path.read_bytes()
        return _HAVE[name]


def inputs(d: Path, argv: list[str]) -> None:
    """The made files that ``argv`` may read, in ``d``."""
    d.mkdir(parents=True, exist_ok=True)
    for name in names(argv):
        (d / name).write_bytes(data_of(name))


CALL = "-relabel_unlikely 9 .3 -prior 0.5 -align"
END = "h.mgh h.m3z a.gca o.mgh"
TWO = "h.mgh h2.mgh h.m3z two.gca o.mgh"
THREE = "h.mgh h2.mgh h3.mgh h.m3z three.gca o.mgh"
#: Each case's arguments (after the environment's variables it sets).
CASES = {
    "recon-all": f"{CALL} {END}",
    "other-head": f"{CALL} g.mgh h.m3z a.gca o.mgh",
    "plain": END,
    "short": f"{CALL} s.mgh h.m3z a.gca o.mgh",
    "float": f"{CALL} f.mgh h.m3z a.gca o.mgh",
    "past-the-faces": f"{CALL} h.mgh p.m3z a.gca o.mgh",
    "steps": f"-w 1 step {CALL} -write_renorm r.gca -save_gca q.gca {END}",
    "nogibbs": f"-nogibbs {CALL} {END}",
    "pregibbs": f"-pregibbs p.mgh {CALL} {END}",
    "lh": f"-lh {CALL} {END}",
    "rh": f"-rh {CALL} {END}",
    "nocerebellum": f"-nocerebellum {CALL} {END}",
    "nowmsa": f"-nowmsa {CALL} {END}",
    "lh-atlas": f"-lh -save_gca q.gca {CALL} {END}",
    "rh-atlas": f"-rh -save_gca q.gca {CALL} {END}",
    "lh-steps": f"-w 1 step -lh {CALL} {END}",
    "rh-steps": f"-w 1 step -rh {CALL} {END}",
    "nocerebellum-atlas": f"-nocerebellum -save_gca q.gca {END}",
    "nowmsa-atlas": f"-nowmsa -save_gca q.gca {CALL} {END}",
    "topology": f"-vent_topo_dist 1 -vent_topo_volume_thresh1 5 -vent_topo_volume_thresh2 40 {CALL} {END}",
    "prior": f"-prior 2 {END}",
    "window-5": f"-relabel_unlikely 5 .1 {END}",
    "insert": f"-insert-from-seg seg.mgh 8 47 {CALL} {END}",
    "cerebellum-from": f"-cblum-from-seg seg.mgh {CALL} {END}",
    "putamen": f"-insert-wm-bet-putctx 1 {CALL} {END}",
    "putamen-3": f"-insert-wm-bet-putctx 3 {END}",
    "putamen-lines": "-insert-wm-bet-putctx 1 c.mgh h.m3z a.gca o.mgh",
    "lines": "c.mgh h.m3z a.gca o.mgh",
    "previous-lines": "-r k.mgh c.mgh h.m3z a.gca o.mgh",
    "intensities": f"-ri i.txt {END}",
    "intensities-2": f"-ri i.txt -read_intensities j.txt {END}",
    "novar": f"-novar {END}",
    "lscale": f"-lscale 3 1.05 {END}",
    "lscale-align": f"-lscale 3 1.05 -write_renorm r.gca {CALL} {END}",
    "lscale-2": f"-lscale 3 1.05 -lscale 17 0.9 {END}",
    "regularize": f"-regularize 0.3 -regularize_mean 0.2 {END}",
    "smooth": f"-a 3 {END}",
    "nohippo": f"-nohippo {CALL} {END}",
    "previous": f"-r k.mgh {END}",
    "previous-align": f"-r k.mgh {CALL} {END}",
    "previous-bytes": f"-r kb.mgh -w 1 step {END}",
    "mask": f"-m m.mgh {CALL} {END}",
    "passes": f"-n 1 {CALL} {END}",
    "snapshots": f"-w 2 snap {END}",
    "affine": "h.mgh h.lta a.gca o.mgh",
    "affine-align": f"{CALL} h.mgh h.lta a.gca o.mgh",
    "affine-align-lh": f"-lh {CALL} -write_renorm r.gca h.mgh h.lta a.gca o.mgh",
    "affine-align-float": f"{CALL} f.mgh h.lta a.gca o.mgh",
    "affine-align-short": f"-nocerebellum {CALL} s.mgh h.lta a.gca o.mgh",
    "affine-align-ventricles": f"-bigventricles {CALL} h.mgh h.lta a.gca o.mgh",
    "affine-ras": "h.mgh ras.lta a.gca o.mgh",
    "affine-ras-align": f"-w 1 step {CALL} h.mgh ras.lta a.gca o.mgh",
    "identity": "h.mgh none a.gca o.mgh",
    "threads": f"-threads 3 {END}",
    "nothing": f"-pthresh 0.5 -niter 3 -no_old_renormalize -nobigventricles -tr 20 -te 3 -alpha 30 {END}",
    "example": f"-example g.mgh k.mgh -save_gca q.gca {END}",
    "example-align": f"-example g.mgh k.mgh -write_renorm r.gca {CALL} {END}",
    "renormalize": f"-renormalize r.txt {END}",
    "renormalize-align": f"-RENORM r.txt -write_renorm r.gca {CALL} {END}",
    "renormalize-missing": f"-renormalize none.txt {END}",
    "flash-no-tissue": f"-flash {END}",
    "flash": "-flash -save_gca q.gca t.mgh h.m3z pd.gca o.mgh",
    "flash-align": f"-flash -write_renorm r.gca {CALL} t.mgh h.m3z pd.gca o.mgh",
    "tissue-atlas": "t.mgh h.m3z pd.gca o.mgh",
    "histogram": f"-h {END}",
    "histogram-align": f"-h -write_renorm r.gca {CALL} {END}",
    "iterate": "-renormalize_iter 9 1 -save_gca q.gca -w 1 step h.mgh h.m3z pons.gca o.mgh",
    "iterate-crash": f"-renormalize_iter 9 2 {END}",
    "iterate-float": "-renormalize_iter 0 1 -save_gca q.gca -relabel_unlikely 5 .1 f.mgh h.lta pons.gca o.mgh",
    "cross-sequence": "-cross-sequence -save_gca q.gca g.mgh h.m3z pons.gca o.mgh",
    "cross-sequence-new": f"-cross-sequence-new -save_gca q.gca -w 1 step {END}",
    "cross-sequence-new-dark": "-cross_sequence_new -save_gca q.gca x.mgh h.m3z pons.gca o.mgh",
    "heq-align": f"-heq g.mgh {CALL} {END}",
    "heq-missing": f"-heq none.mgh {END}",
    "wm-window": f"-wm wm.mgh -relabel_unlikely 5 .1 -w 1 step {END}",
    "fwm-steps": f"-fwm wm.mgh -w 1 step {CALL} {END}",
    "wm-integers": f"-wm wi.mgh {END}",
    "fwm-integers": f"-fwm wi.mgh {END}",
    "wm-missing": f"-wm none.mgh {END}",
    "example-missing": f"-example none.mgh k.mgh {END}",
    "mri-tissue": f"-flash_parms fp.txt -mri ml.mgh -tr 25 -te 4 -alpha 20 {END}",
    "mri-flash": "-flash -mri ml.mgh t.mgh h.m3z pd.gca o.mgh",
    "mri-lh-smooth": f"-lh -nowmsa -a 1 -mri ml.mgh -example g.mgh k.mgh {END}",
    "mri-other": "-mri ml.mgh k.mgh h.m3z a.gca o.mgh",
    "temporal-lobe": f"-tl a.gca -w 1 step {END}",
    "temporal-lobe-missing": f"-tl none.gca {END}",
    "fcd": f"-fcd {CALL} {END}",
    "fcd-plain": f"-fcd {END}",
    "big-ventricles": f"-bigventricles {CALL} {END}",
    "big-ventricles-plain": f"-bigventricles {END}",
    "vent-fix": f"-vent-fix 5 1000 1 {CALL} {END}",
    "vent-fix-plain": f"-vent-fix -1 100000 3 {END}",
    "vent-fix-few": f"-vent-fix 0 3 2 {END}",
    "alone-vent-fix": "-sa-vent-fix 3 1000 1 n.mgh m.mgh o.mgh",
    "alone-vent-fix-all": "-sa-vent-fix -1 100000 3 n.mgh h.mgh o.mgh",
    "alone-aqueduct": "-sa-aqueduct k.mgh h.mgh o.mgh",
    "aqueduct": "-sa-aqueduct aq.mgh aqv.mgh o.mgh",
    "aqueduct-bytes": "-sa-aqueduct aqb.mgh aqv.mgh o.mgz",
    "aqueduct-gap": "-sa-aqueduct aqgap.mgh aqv.mgh o.mgh",
    "aqueduct-open": "-sa-aqueduct aqopen.mgh aqopenv.mgh o.mgh",
    "aqueduct-uneven": "-sa-aqueduct aqrow.mgh aqrowv.mgh o.mgh",
    "aqueduct-upright": "-sa-aqueduct aqup.mgh aqupv.mgh o.mgh",
    "aqueduct-sizes": "-sa-aqueduct aq.mgh aqrowv.mgh o.mgh",
    "aqueduct-missing": "-sa-aqueduct aq.mgh none.mgh o.mgh",
    "edges": f"-e 1 {CALL} {END}",
    "edges-plain": f"-e 2 {END}",
    "edges-all": f"-e 1 -w 1 step -save_gca q.gca {CALL} {END}",
    "edges-steps": f"-e 2 -w 1 step {END}",
    "gsmooth": f"-gsmooth 1 {END}",
    "gsmooth-tissue": "-gsmooth 5 -w 1 step -write_likelihood lk.mgz -flash t.mgh h.m3z pd.gca o.mgh",
    "gsmooth-align": f"-gsmooth 2 -w 1 step -write_renorm r.gca {CALL} {END}",
    "wmsa": f"-wmsa {END}",
    "wmsa-sides": "-wmsa -w 1 step h.mgh h.m3z sides.gca o.mgh",
    "wmsa-dark": f"-wmsa -wmsa_probs wp -w 1 step {CALL} dark.mgh h.m3z sides.gca o.mgh",
    "wmsa-surf": "-wmsa -surf . in dark.mgh h.m3z sides.gca o.mgh",
    "wmsa-surf-moved": "-wmsa -surf . moved x.mgh h.m3z sides.gca o.mgh",
    "wmsa-surf-missing": "-wmsa -surf . none dark.mgh h.m3z sides.gca o.mgh",
    "wmsa-surf-off": "-wmsa -surf . off dark.mgh h.m3z sides.gca o.mgh",
    "surf-alone": "-surf . in dark.mgh h.m3z sides.gca o.mgh",
    "wmsa-previous": "-wmsa -fcd -r k.mgh -nogibbs dark.mgh h.lta sides.gca o.mgh",
    "histo-norm": f"-histo-norm {END}",
    "histo-norm-align": f"-histo-norm -write_renorm r.gca {CALL} {END}",
    "far": "-write_likelihood lk.mgz -write_probs pb x.mgh h.m3z a.gca o.mgh",
    "flash-parms": f"-flash_parms fp.txt -a 1 {END}",
    "conform": f"-conform {END}",
    "likelihood": f"-write_likelihood lk.mgz {CALL} {END}",
    "likelihood-plain": f"-write_likelihood lk.mgz {END}",
    "likelihood-no-type": f"-write_likelihood lk {END}",
    "probs": f"-write_probs pb {CALL} {END}",
    "probs-plain": f"-write_probs pb {END}",
    "expand": f"-expand {CALL} {END}",
    "expand-plain": f"-expand {END}",
    "wm": f"-wm wm.mgh {CALL} {END}",
    "wm-plain": f"-wm wm.mgh {END}",
    "fwm": f"-fwm wm.mgh {CALL} {END}",
    "fwm-plain": f"-fwm wm.mgh {END}",
    "mri": f"-mri ml.mgh {END}",
    "heq": f"-heq g.mgh {END}",
    "letter-f": f"-f {END}",
    "letter-f-float": "-f f.mgh h.m3z a.gca o.mgh",
    "letter-f-short": "-f s.mgh h.m3z a.gca o.mgh",
    "wmsa-probs": f"-wmsa_probs wp {END}",
    "alone-insert": "-sa-insert-from-seg seg.mgh 8 47 k.mgh o.mgh",
    "alone-cerebellum": "-sa-cblum-from-seg seg.mgh k.mgh o.mgh",
    "alone-putamen": "-sa-insert-wm-bet-putctx k.mgh 2 o.mgh",
    "no-arguments": "",
    "three-names": "h.mgh h.m3z a.gca",
    "help": "--help",
    "question": "-?",
    "version": "--version",
    "unknown": f"-zzz {END}",
    "letter-l": f"-l a b {END}",
    "no-atlas": "h.mgh h.m3z none.gca o.mgh",
    "not-an-atlas": "h.mgh h.m3z h.mgh o.mgh",
    "no-input": "none.mgh h.m3z a.gca o.mgh",
    "no-transform": "h.mgh none.m3z a.gca o.mgh",
    "no-lta": "h.mgh none.lta a.gca o.mgh",
    "two-inputs": "h.mgh h.mgh h.m3z a.gca o.mgh",
    "dim": "-w 1 step dim.mgh h.m3z a.gca o.mgh",
    "negative": "-w 1 step neg.mgh h.m3z a.gca o.mgh",
    "dim-align": f"-w 1 step {CALL} dim.mgh h.m3z a.gca o.mgh",
    "count-labels": "BUILD_GCA_HISTO=1 a.gca",
    "count-labels-option": "BUILD_GCA_HISTO=1 -nogibbs two.gca h.m3z",
    "count-labels-alone": "BUILD_GCA_HISTO=1 x.gca",
    "count-labels-none": "BUILD_GCA_HISTO=1 none.gca",
    "partial": f"USE_PARTIAL_VOLUME_STUFF=1 -w 1 step {END}",
    "partial-align": f"USE_PARTIAL_VOLUME_STUFF=1 {CALL} f.mgh h.m3z a.gca o.mgh",
    "partial-dark": "USE_PARTIAL_VOLUME_STUFF=1 -w 1 step x.mgh h.lta a.gca o.mgh",
    "two-partial": f"USE_PARTIAL_VOLUME_STUFF=1 -w 1 step {TWO}",
    # an atlas of several images
    "two": f"{TWO}",
    "two-align": f"{CALL} -write_renorm r.gca -save_gca q.gca {TWO}",
    "two-steps": f"-w 1 step -relabel_unlikely 5 .1 {TWO}",
    "two-pregibbs": f"-pregibbs p.mgh {TWO}",
    "two-float": "h.mgh h2f.mgh h.m3z two.gca o.mgh",
    "two-float-first": f"{CALL} f.mgh h2.mgh h.m3z two.gca o.mgh",
    "two-short": "s.mgh h2f.mgh h.m3z two.gca o.mgh",
    "two-affine": "h.mgh h2.mgh h.lta two.gca o.mgh",
    "two-affine-align": f"{CALL} -write_renorm r.gca h.mgh h2.mgh h.lta two.gca o.mgh",
    "two-affine-align-float": f"{CALL} f.mgh h2.mgh h.lta two.gca o.mgh",
    "three-affine-align": f"{CALL} f.mgh h2.mgh h3f.mgh h.lta three.gca o.mgh",
    "two-lh": f"-lh -save_gca q.gca {CALL} {TWO}",
    "two-nowmsa": f"-nowmsa -save_gca q.gca {CALL} {TWO}",
    "two-novar": f"-novar -save_gca q.gca {CALL} {TWO}",
    "two-regularize": f"-regularize 0.3 -regularize_mean 0.2 {TWO}",
    "two-smooth": f"-a 3 {TWO}",
    "two-lscale": f"-lscale 3 1.05 -write_renorm r.gca {CALL} {TWO}",
    "two-intensities": f"-ri i.txt {TWO}",
    "two-renormalize": f"-renormalize r.txt {TWO}",
    "two-example": f"-example g.mgh k.mgh -write_renorm r.gca {CALL} {TWO}",
    "two-histogram": f"-h {TWO}",
    "two-heq": f"-heq g.mgh {TWO}",
    "two-normpd": f"-normpd {TWO}",
    "two-normpd-align": f"-normpd {CALL} f.mgh h2f.mgh h.m3z two.gca o.mgh",
    "one-normpd": f"-normpd {END}",
    "two-wm": f"-fwm wm.mgh {TWO}",
    "two-previous": f"-r k.mgh {TWO}",
    "two-mask": f"-m m.mgh -write_likelihood lk.mgz {TWO}",
    "two-probs": f"-write_probs pb {TWO}",
    "two-expand": f"-expand {TWO}",
    "two-edges": f"-e 1 {TWO}",
    "two-big-ventricles": f"-bigventricles {TWO}",
    "two-fcd": f"-fcd {TWO}",
    "two-wmsa": "-wmsa -wmsa_probs wp -w 1 step dark.mgh h2.mgh h.m3z twosides.gca o.mgh",
    "two-wmsa-surf": "-wmsa -surf . in dark.mgh h2f.mgh h.m3z twosides.gca o.mgh",
    "two-iterate": "-renormalize_iter 9 1 -save_gca q.gca h.mgh h2.mgh h.m3z twopons.gca o.mgh",
    "two-cross-sequence": "-cross-sequence -save_gca q.gca g.mgh h2.mgh h.m3z twopons.gca o.mgh",
    "two-cross-sequence-new": f"-cross-sequence-new -save_gca q.gca {TWO}",
    "two-cross-sequence-new-steps": f"-cross-sequence-new -w 1 step -save_gca q.gca {TWO}",
    "lh-bright": f"-lh -lscale 12 1.1 -lscale 13 1.1 {CALL} x.mgh h.m3z a.gca o.mgh",
    "two-lh-bright": f"-lh -lscale 12 1.1 -lscale 13 1.1 {CALL} {TWO}",
    "two-gsmooth": f"-gsmooth 2 -save_gca q.gca {CALL} {TWO}",
    "two-histo-norm": f"-histo-norm -write_renorm r.gca {CALL} {TWO}",
    "two-histo-norm-plain": f"-histo-norm -write_likelihood lk.mgz {TWO}",
    "two-mri": f"-mri ml.mgh {TWO}",
    "two-conform": f"-conform {TWO}",
    "two-flash": "-flash -save_gca q.gca t.mgh h2.mgh h.m3z pd.gca o.mgh",
    "two-flash-align": f"-flash -tr 25 -te 4 -alpha 20 -write_renorm r.gca {CALL} t.mgh h2.mgh h.m3z pd.gca o.mgh",
    "two-flash-raw": f"-flash {CALL} -regularize 0 -a 0 -write_renorm r.gca t.mgh h2.mgh h.m3z pd.gca o.mgh",
    "two-tissue": "t.mgh h2.mgh h.m3z pd.gca o.mgh",
    "two-tissue-steps": "-w 1 step t.mgh h2.mgh h.m3z pd.gca o.mgh",
    "two-smaller": "h.mgh small.mgh h.m3z two.gca o.mgh",
    "two-larger": "small.mgh h.mgh h.lta two.gca o.mgh",
    "two-missing": "h.mgh none.mgh h.m3z two.gca o.mgh",
    "two-letter-f": f"-f {TWO}",
    "three": THREE,
    "three-align": f"{CALL} -write_renorm r.gca -save_gca q.gca h.mgh h2.mgh h3f.mgh h.m3z three.gca o.mgh",
    "three-options": f"-expand -e 1 -bigventricles -write_likelihood lk.mgz {THREE}",
    "three-fcd": f"-fcd {THREE}",
    "thin": "h.mgh h2.mgh h3.mgh h.m3z thin.gca o.mgh",
    "thin-align": f"{CALL} -write_renorm r.gca f.mgh h2.mgh h3f.mgh h.m3z thin.gca o.mgh",
    "derivative-x": "h.mgh h.m3z x.gca o.mgh",
    "derivative-y": "-w 1 step -a 1 s.mgh h.m3z y.gca o.mgh",
    "derivative-z": f"{CALL} -write_renorm r.gca f.mgh h.m3z z.gca o.mgh",
    "derivatives": "-w 1 step -write_likelihood lk.mgz h.mgh h.m3z xyz.gca o.mgh",
    "derivatives-align": f"{CALL} -write_renorm r.gca h.mgh h.m3z xyz.gca o.mgh",
    "derivatives-of-two": "h.mgh h2f.mgh h.m3z pairs.gca o.mgh",
    "derivatives-missing": "h.mgh h2.mgh h.m3z xyz.gca o.mgh",
    "no-previous": f"-r none.mgh {END}",
    "no-mask": f"-m none.mgh {END}",
    "no-intensities": f"-ri none.txt {END}",
    "no-insert": f"-insert-from-seg none.mgh 8 {END}",
    "no-folder": "h.mgh h.m3z a.gca nowhere/o.mgh",
}  # fmt: skip

MASKS = (
    (r"mri_ca_label (utimesec|stimesec|ru_\w+) +[\d.]+", r"\1"),
    (r"took \d+ minutes and \d+ seconds", "took"),
    (r"OpenMP = \d+", "OpenMP"),
    (r"hostname [^\n]*", "hostname"),
)


def masked(text: str, d: Path) -> str:
    # (FreeSurfer writes a NUL byte after an error's text: FS-01)
    text = freesurfer_words.untold(text).replace(str(d), "<folder>").replace("\0", "")
    for a, b in MASKS:
        text = re.sub(a, b, text)
    return text


def read(d: Path, p: subprocess.CompletedProcess | object) -> dict[str, str | bytes]:
    # (a crash: the signal itself, or the shell's number for it)
    code = 139 if p.returncode == -11 else p.returncode
    out: dict[str, str | bytes] = {"status": str(code), "output": masked(p.stdout, d), "errors": masked(p.stderr, d)}  # fmt: skip
    for f in sorted(d.rglob("*")):
        if f.is_file() and f.name not in COMMON and f.name not in RARE:
            data = f.read_bytes()
            data = gzip.decompress(data) if f.suffix == ".mgz" else data
            data = data.replace(str(d).encode(), b"<folder>")
            if f.name == "ca_label.label_intensities.txt":
                # (FS-1354: the labels that label_scales.dat does not list are memory, but for the first ones)
                listed = {
                    *range(35),
                    41,
                    42,
                    43,
                    44,
                    46,
                    47,
                    50,
                    51,
                    52,
                    53,
                    54,
                    58,
                    59,
                    60,
                    63,
                    78,
                    79,
                }
                data = b"\n".join(v for v in data.splitlines() if int(v.split()[0]) in listed)
            out[f.name] = re.sub(rb"TimeStamp: \S+", b"TimeStamp", data)
    return out


def same_until_crash(official: dict, ours: dict) -> None:
    """Where both crash, FreeSurfer's last lines were still in its buffer: ours count as far as they go."""
    if official.get("status") == ours.get("status") == "139":
        kept = official["output"].splitlines()[:-1]
        official["output"] = "\n".join(kept)
        ours["output"] = "\n".join(ours["output"].splitlines()[: len(kept)])


def difference(a: str | bytes | None, b: str | bytes | None) -> str:
    if a is None or b is None:
        return "FreeSurfer has none" if a is None else "missing"
    if isinstance(a, str) and isinstance(b, str):
        lines = difflib.unified_diff(a.splitlines(), b.splitlines(), "FreeSurfer", "ours", lineterm="", n=0)  # fmt: skip
        return "\n".join("      " + s[:190] for s in list(lines)[2:16])
    if a[:4] == struct.pack(">i", 1) and len(a) > 284 and len(b) > 284:
        w, h, d = struct.unpack(">3i", a[4:16])
        size = {0: 1, 1: 4, 3: 4, 4: 2}[struct.unpack(">i", a[20:24])[0]]
        end = 284 + w * h * d * size
        x, y = (np.frombuffer(v[284:end], dtype=f">u{size}") for v in (a, b))
        n = int((x != y).sum()) if len(x) == len(y) else -1
        return f"{n} voxels, header {'same' if a[:284] == b[:284] else 'differs'}, the rest {'same' if a[end:] == b[end:] else 'differs'}"
    return "differs"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only")
    ap.add_argument("--show", action="store_true")
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--mode", default="fix", choices=("fix", "reproduce"))
    ap.add_argument("--jobs", type=int, default=1, help="cases at once")
    args = ap.parse_args()
    root = calabel.ws() / "oracles" / "inputs" / "fs-ca-label-small"
    root.mkdir(parents=True, exist_ok=True)
    names = [n for n in CASES if not args.only or n in args.only.split(",")]
    differ = 0

    def locked(name: str) -> tuple[bool, str]:
        with (root / f"LOCK-{name}").open("w") as lock:  # one at a time in a case's folder
            fcntl.flock(lock, fcntl.LOCK_EX)
            return one(root / name, name, args)

    with ThreadPoolExecutor(args.jobs) as pool:
        for same, text in pool.map(locked, names):
            differ += not same
            print(text, flush=True)
    print(f"{differ} of {len(names)} cases differ")
    return 1 if differ else 0


def one(d: Path, name: str, args: argparse.Namespace) -> tuple[bool, str]:
    """A case run by both, in one folder (the volumes keep the command line)."""
    got = {}
    given, argv = call(name)
    for who in ("fs", "candidate"):
        for f in d.rglob("*") if d.is_dir() else ():
            if f.is_file():
                f.unlink()
        inputs(d, argv)
        env = calabel.official_env(1 if who == "fs" else args.threads, d) | given
        if who == "fs":
            freesurfer_words.refuse(argv, env)
            p = oracle_cache.run(["mri_ca_label", *argv], env=env, cwd=d, outputs=[d],
                                 policy=calabel.policy(1), timeout=3600, runner="fs-ca-label-small",
                                 inputs=named(d, argv))  # fmt: skip
        else:
            env["PATH"] = "/usr/bin:/bin"
            env |= {k: v for k, v in os.environ.items() if k.startswith("LARMORX_CALABEL_")}
            command = [*shlex.split(args.candidate), "--upstream-defects", args.mode, *argv]
            p = subprocess.run(command, cwd=d, env=env, capture_output=True, text=True)
        got[who] = read(d, p)
    a, b = got["fs"], got["candidate"]
    same_until_crash(a, b)
    off = [k for k in {**a, **b} if a.get(k) != b.get(k)]
    text = f"{name}: status {a['status']}, {'same' if not off else 'DIFFERENT: ' + ', '.join(off)}"
    if ids := freesurfer_words.told(p.stderr):
        text += f" (told: {', '.join(ids)})"
    for k in off if args.show else ():
        text += f"\n    {k}: {difference(a.get(k), b.get(k))}"
    return not off, text


if __name__ == "__main__":
    sys.exit(main())
