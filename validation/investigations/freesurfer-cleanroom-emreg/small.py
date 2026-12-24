# SPDX-License-Identifier: Apache-2.0
"""`mri_em_register` on a small atlas and small heads, FreeSurfer's official program beside a candidate:
every option, in seconds a run (README.md).

    python -P small.py --candidate '<command line>' [--only <names>] [--show <n>] [--threads 2] [--jobs 3]

The atlas (64^3 voxels, a prior point every 2 and a node every 4) and the heads are made here from
seeded random numbers and plain arithmetic. FreeSurfer runs through the oracle-output cache; the
transform's numbers, the log, the output (times and memory masked) and every other file must be equal.

A case is written as the program's options and inputs, with `NAME=value` in front for a variable of the
environment, `@name` for another atlas than `a.gca` and `>name` for another output than `o.lta`.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import difflib
import fcntl
import gzip
import hashlib
import os
import re
import shlex
import shutil
import struct
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mri-em-register-compare"))
import emreg  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402

N = 64
#: The labels of a head: its mean and variance in the atlas.
CLASSES = {0: (6.0, 30.0), 2: (107.0, 40.0), 41: (106.0, 42.0), 3: (64.0, 70.0), 42: (65.0, 66.0),
           4: (24.0, 60.0), 43: (25.0, 55.0), 17: (75.0, 0.05), 53: (76.0, 45.0), 24: (38.0, 90.0)}  # fmt: skip
#: T1 (ms) and PD of the labels, for the atlases of tissue parameters and of FLASH images.
TISSUE = {0: (500.0, 60.0), 2: (800.0, 1060.0), 41: (810.0, 1055.0), 3: (1300.0, 1000.0), 42: (1290.0, 1010.0),
          4: (3000.0, 1100.0), 43: (2950.0, 1110.0), 17: (1200.0, 1010.0), 53: (1210.0, 1015.0),
          24: (2500.0, 1150.0)}  # fmt: skip
#: TR (ms), flip angle (radians) and TE of the FLASH atlases' sequences and of the FLASH heads'.
ATLAS_SEQUENCES = ((20.0, 0.52, 3.0), (20.0, 0.09, 3.0))
HEAD_SEQUENCES = ((18.0, 0.44, 4.0), (18.0, 0.1, 4.0))
#: The atlases: how many images a class has, the type in the file (0 images, 1 FLASH, 2 T1 and PD).
ATLASES = {"a.gca": (1, 0), "n.gca": (1, 0), "v.gca": (2, 0), "p.gca": (2, 2), "k.gca": (2, 1), "q.gca": (1, 1),
           "np.gca": (2, 2), "nk.gca": (2, 1), "nq.gca": (1, 1)}  # fmt: skip


def label(p: np.ndarray) -> np.ndarray:
    """The label at points (voxels, the last axis x, y, z): shells of an ellipsoid, a left and a right
    half."""
    p = p / 2.0  # (the shapes are given in a head of 32 voxels)
    q = (p - 16.0) / np.array([13.0, 11.5, 12.5])
    r = np.sqrt((q**2).sum(-1))
    left = q[..., 0] > 0
    out = np.zeros(p.shape[:-1], dtype=np.int32)
    out[r < 1.0] = 24
    out = np.where(r < 0.86, np.where(left, 3, 42), out)
    out = np.where(r < 0.62, np.where(left, 2, 41), out)
    v = np.sqrt((((p - np.array([16.0, 14.0, 17.0])) / np.array([4.5, 2.5, 5.0])) ** 2).sum(-1))
    out = np.where(v < 1.0, np.where(left, 4, 43), out)
    side = np.abs(p[..., 0] - 16.0) - 5.0
    h = np.sqrt(
        (side / 2.5) ** 2 + ((p[..., 1] - 20.0) / 2.0) ** 2 + ((p[..., 2] - 13.0) / 4.0) ** 2
    )
    return np.where(h < 1.0, np.where(left, 17, 53), out)


def grid(n: int, step: float) -> np.ndarray:
    a = np.arange(n) * step
    return np.stack(np.meshgrid(a, a, a, indexing="ij"), axis=-1)


def flash(t1: float, pd: float, sequence: tuple[float, float, float]) -> float:
    """The FLASH image's value of a tissue."""
    tr, angle, _ = sequence
    e = np.exp(-tr / t1)
    return float(pd * np.sin(angle) * (1 - e) / (1 - np.cos(angle) * e))


def gaussian(name: str, k: int, shift: int, wider: int) -> list[float]:
    """A class's means and covariances (upper triangle) in an atlas."""
    inputs, kind = ATLASES[name]
    m, v = CLASSES[k]
    if kind == 2:
        t1, pd = TISSUE[k]
        return [t1 + 9 * shift, pd + 5 * shift, 8000.0 + 300 * wider, 500.0, 3600.0 + 90 * wider]
    if kind == 1:
        means = [flash(*TISSUE[k], s) * (1 + shift / 50) for s in ATLAS_SEQUENCES[:inputs]]
        return [*means, 30.0 + wider] if inputs == 1 else [*means, 30.0 + wider, 4.0, 20.0 + wider]
    if inputs == 2:
        return [m + shift, 130 - m + shift, v + wider, 3.0, 35.0 + wider]
    return [m + shift, v + wider]


def atlas_bytes(name: str = "a.gca") -> bytes:
    """Version 5.0; the names that begin with n with neighbour statistics, the others without."""
    inputs, kind = ATLASES[name]
    beside = name.startswith("n")
    if name != "a.gca":
        return b"".join(other_atlas(name, inputs, kind, beside))
    b = [struct.pack(">fff3i3i2i", 5.0, 2.0, 4.0, 32, 32, 32, 16, 16, 16, 1, 1)]
    for x in range(16):
        for y in range(16):
            for z in range(16):
                b.append(struct.pack(">2i", len(CLASSES), 60 + (x * 5 + y * 3 + z) % 17))
                for k, (m, v) in CLASSES.items():
                    b.append(
                        struct.pack(">iff", k, m + (x + 2 * y + 3 * z + k) % 5, v + (x + y * z) % 7)
                    )
    p = grid(32, 2.0)
    here, near = label(p), label(p + 1.0)
    for x in range(32):
        for y in range(32):
            for z in range(32):
                a, c = int(here[x, y, z]), int(near[x, y, z])
                stored = [(a, 1.0)] if a == c else [(a, 0.75), (c, 0.25)]
                b.append(struct.pack(">2i", len(stored), 20 + (x + y + z) % 11))
                b.extend(struct.pack(">if", k, v) for k, v in sorted(stored))
    b.append(struct.pack(">6i", 0xAB2C, 2, 1, 0, 3, 0)[:20])
    b.append(struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0))
    b.append(struct.pack(">3i3f", N, N, N, 1.0, 1.0, 1.0))
    return b"".join(b)


def other_atlas(name: str, inputs: int, kind: int, beside: bool) -> list[bytes]:
    b = [
        struct.pack(">fff3i3i2i", 5.0, 2.0, 4.0, 32, 32, 32, 16, 16, 16, inputs, 0 if beside else 1)
    ]
    for x in range(16):
        for y in range(16):
            for z in range(16):
                b.append(struct.pack(">2i", len(CLASSES), 60 + (x * 5 + y * 3 + z) % 17))
                for k in CLASSES:
                    v = gaussian(name, k, (x + 2 * y + 3 * z + k) % 5, (x + y * z) % 7)
                    b.append(struct.pack(f">i{len(v)}f", k, *v))
                    if beside:
                        side = [(k, 0.75), (24 if k != 24 else 0, 0.25)]
                        b.extend(
                            struct.pack(">i", 2) + b"".join(struct.pack(">if", *s) for s in side)
                            for _ in range(6)
                        )
    p = grid(32, 2.0)
    here, near = label(p), label(p + 1.0)
    for x in range(32):
        for y in range(32):
            for z in range(32):
                a, c = int(here[x, y, z]), int(near[x, y, z])
                stored = [(a, 1.0)] if a == c else [(a, 0.75), (c, 0.25)]
                b.append(struct.pack(">2i", len(stored), 20 + (x + y + z) % 11))
                b.extend(struct.pack(">if", k, v) for k, v in sorted(stored))
    b.append(struct.pack(">4i", 0xAB2C, 2, 1, kind))
    if kind == 1:
        b.append(struct.pack(">2i", 1, inputs))
        b.extend(struct.pack(">3f", *s) for s in ATLAS_SEQUENCES[:inputs])
    b.append(struct.pack(">i12f", 3, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0))
    b.append(struct.pack(">3i3f", N, N, N, 1.0, 1.0, 1.0))
    return b


def moved(move: tuple[float, float, float], turn: float) -> np.ndarray:
    """The labels of a head moved and turned about x."""
    p = grid(N, 1.0) - 32.0
    y, z = p[..., 1] + turn * p[..., 2], p[..., 2] - turn * p[..., 1]
    return label(np.stack([p[..., 0] * 1.04, y, z], axis=-1) + 32.0 + np.array(move))


def head(
    seed: int,
    move: tuple[float, float, float],
    turn: float,
    gain: float,
    means: dict[int, float] | None = None,
) -> np.ndarray:
    """The atlas's head moved, turned about x and with other intensities, noise and a few bright vessels."""
    rng = np.random.default_rng(seed)
    k = moved(move, turn)
    v = np.zeros(k.shape)
    for name, (m, _) in CLASSES.items():
        v[k == name] = means[name] if means else m
    v = v * gain + rng.integers(-3, 4, size=v.shape)
    bright = np.isin(k, (2, 41)) & (rng.integers(0, 12, size=v.shape) == 0)
    v[bright] += rng.integers(20, 120, size=int(bright.sum()))
    v[k == 0] = rng.integers(0, 3, size=int((k == 0).sum()))
    return np.clip(v, 0, 255)


def volume_bytes(
    v: np.ndarray,
    kind: int = 0,
    sizes: tuple[float, float, float] = (1, 1, 1),
    sequence: tuple[float, float, float] = (2000.0, 0.15, 3.0),
) -> bytes:
    """An MGH file of the values as bytes (0), shorts (4) or floats (3), its voxels of ``sizes`` mm."""
    w, h, d = v.shape
    b = struct.pack(">7ih", 1, w, h, d, 1, kind, 0, 1)
    b += struct.pack(">15f", *sizes, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0.5, -0.25, 0.0)
    b = b.ljust(284, b"\0")
    b += v.transpose(2, 1, 0).astype({0: ">u1", 4: ">i2", 3: ">f4"}[kind]).tobytes()
    return b + struct.pack(">4f", *sequence, 0.0)


def lta(rows: list[list[float]]) -> str:
    text = "type      = 0\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n"
    return text + "".join(" ".join(f"{v:.6f}" for v in r) + "\n" for r in rows)


def inputs(d: Path) -> None:
    d.mkdir(parents=True, exist_ok=True)
    (d / "a.gca").write_bytes(atlas_bytes())
    v = head(1, (4.3, -2.4, 1.8), 0.12, 0.93)
    (d / "h.mgh").write_bytes(volume_bytes(v))
    (d / "s.mgh").write_bytes(volume_bytes(v * 3, 4))
    (d / "f.mgh").write_bytes(volume_bytes(v + 0.25 * (v > 3), 3))
    (d / "g.mgh").write_bytes(volume_bytes(head(2, (-5.1, 4.0, -3.7), -0.2, 1.1)))
    (d / "c.mgh").write_bytes(volume_bytes(v[3:60, 5:56, 2:63]))
    (d / "x.mgh").write_bytes(volume_bytes(v[:, ::2, :50], 0, (1, 2, 1)))
    (d / "y.mgh").write_bytes(volume_bytes(v, 0, (0.85, 0.85, 0.85)))
    m = np.where(label(grid(N, 1.0) + np.array([4.0, -2.0, 2.0])) != 0, 60, 0)
    m[:, 40:44] = np.where(m[:, 40:44] > 0, 4, 0)
    (d / "m.mgh").write_bytes(volume_bytes(m))
    (d / "t.lta").write_text(
        lta([[1.02, 0.01, 0, 1.5], [0, 0.98, 0.05, -1], [0, -0.04, 1, 0.5], [0, 0, 0, 1]])
    )
    (d / "w.lta").write_text(
        lta(
            [
                [1.06, 0.05, 0.031, -0.52],
                [-0.02, 0.99, 0.07, -4.6],
                [-0.01, -0.02, 1.07, -0.13],
                [0, 0, 0, 1],
            ]
        )
    )
    (d / "u.lta").write_text(
        lta([[1, 0.02, 0, -0.5], [0, 1, 0, 0.7], [0.01, 0, 1, 0], [0, 0, 0, 1]])
    )


def old_atlas(version: float) -> bytes:
    """An atlas in the layout before version 4: its nodes alone, without prior points."""
    b = [struct.pack(">ff4i", version, 4.0, 16, 16, 16, 1)]
    if version == 3.0:
        b.append(struct.pack(">i", 0))
    for x in range(16):
        for y in range(16):
            for z in range(16):
                b.append(struct.pack(">2i", len(CLASSES), 60 + (x * 5 + y * 3 + z) % 17))
                for k in CLASSES:
                    v = gaussian("a.gca", k, (x + 2 * y + 3 * z + k) % 5, (x + y * z) % 7)
                    b.append(struct.pack(">B2f", k, *v))
                    b.extend(struct.pack(">2if", 1, k, 1.0) for _ in range(6))
    return b"".join(b)


def with_table(version: int) -> bytes:
    """`a.gca` with a binary colour table after its other tags."""
    entries = {0: "Unknown", 2: "Left-WM", 3: "Left-Cortex", 41: "Right-WM"}

    def text(s: str) -> bytes:
        return struct.pack(">i", len(s) + 1) + s.encode() + b"\0"

    colours = {k: struct.pack(">4i", 10 * i, 200 - i, 7 + i, i) for i, k in enumerate(entries)}
    if version == 2:
        table = struct.pack(">2i", -2, 42) + text("table.txt") + struct.pack(">i", len(entries))
        table += b"".join(struct.pack(">i", k) + text(n) + colours[k] for k, n in entries.items())
    else:
        table = struct.pack(">i", len(entries)) + text("table.txt")
        table += b"".join(text(n) + colours[k] for k, n in entries.items())
    return atlas_bytes() + struct.pack(">i", 4) + table


def extra(name: str) -> bytes:
    """A file that only some cases read."""
    if name in ("old2.gca", "old3.gca"):
        return old_atlas(float(name[3]))
    if name in ("table1.gca", "table2.gca"):
        return with_table(int(name[5]))
    pose = ((4.3, -2.4, 1.8), 0.12)  # (h.mgh's)
    if name in ATLASES:
        return atlas_bytes(name)
    if name == "z.gcz":
        return gzip.compress(atlas_bytes(), mtime=0)
    if name in ("e1.mgh", "e2.mgh"):  # FLASH images of the head
        s = HEAD_SEQUENCES[int(name[1]) - 1]
        means = {k: flash(*v, s) for k, v in TISSUE.items()}
        return volume_bytes(head(10 + int(name[1]), *pose, 1.0, means), 0, sequence=s)
    if name == "h2.mgh":  # the head's second image, for v.gca
        return volume_bytes(
            head(5, *pose, 1.0, {k: 130 - m for k, (m, _) in CLASSES.items()} | {0: 6.0})
        )
    if name == "fr.mgh":  # two images in one file
        one = volume_bytes(head(1, *pose, 0.93))
        other = head(5, *pose, 1.0, {k: 130 - m for k, (m, _) in CLASSES.items()})
        n = N**3
        frames = one[:16] + struct.pack(">i", 2) + one[20 : 284 + n]
        return frames + volume_bytes(other)[284 : 284 + n] + one[284 + n :]
    if name == "z.mgh":  # a head where the atlas has it
        return volume_bytes(head(11, (0.0, 0.0, 0.0), 0.0, 1.0))
    k = moved(*pose)
    rng = np.random.default_rng(3)
    if name == "seg.mgh":
        return volume_bytes(k)
    if name == "segi.mgh":  # as whole numbers of 16 bits, with a label of few voxels and one of 15
        k = k.copy()
        k[30:32, 30:32, 30:32], k[20:25, 30:33, 40] = 77, 251
        return volume_bytes(k, 4)
    if name == "t1.mgh":  # an example with other intensities
        return volume_bytes(head(7, *pose, 1.25))
    if name in (
        "t2.mgh",
        "t2f.mgh",
    ):  # dark outside with a few bright voxels, bright brain, dark white matter
        v = np.full(k.shape, 130.0)
        v[np.isin(k, (2, 41))], v[k == 24], v[k == 0] = 90, 180, 5
        v += rng.integers(0, 9, size=v.shape)
        far = np.zeros(k.shape, bool)
        far[3:-3, 3:-3, 3:-3] = (
            True  # (a bright voxel on a face makes FreeSurfer read outside the volume)
        )
        v[(k == 0) & far & (rng.integers(0, 40, size=v.shape) == 0)] = 200
        return volume_bytes(v, 3 if name == "t2f.mgh" else 0)
    text = {
        "r.txt": "# label, intensity\n2 110\n41 100.5\n\n3 60\n42 61.5 # the right\n17 0\n53 80\n0 9\n4 30\n",
        "rbad.txt": "2 110\nwhite matter\n41\n3 60\n",
        "fp.txt": "# label T1 PD\n2 790 1050\n41 790 1050\n3 1250 980\n42 1250 980\n\n4 2900 1100\n43 2900 1100\n",
        "fpbad.txt": "2 790 1050\n41 790\n3 1250 980\n",
        "cp.dat": "-3 -2 8\n10.5 4 12\n1 1 1\ninfo\nnumpoints 3\nuseRealRAS 1\n",
        "i.lta": lta([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]),
    }.get(name)
    if text is None:
        raise SystemExit(f"no recipe for {name}")
    return text.encode()


EXTRAS = ("old2.gca", "old3.gca", "table1.gca", "table2.gca", *[a for a in ATLASES if a != "a.gca"], "e1.mgh", "e2.mgh", "z.gcz", "fr.mgh", "h2.mgh", "z.mgh", "seg.mgh", "segi.mgh", "t1.mgh",
          "t2.mgh", "t2f.mgh", "r.txt", "rbad.txt", "fp.txt", "fpbad.txt", "cp.dat", "i.lta")  # fmt: skip


def arguments(name: str) -> tuple[dict[str, str], list[str]]:
    """A case's variables and command line."""
    env, argv, atlas, output = {}, [], "a.gca", "o.lta"
    for t in CASES[name].split():
        if re.match(r"[A-Z_]+=", t):
            env |= [t.split("=", 1)]
        elif t[0] == "@":
            atlas = t[1:]
        elif t[0] == ">":
            output = t[1:]
        else:
            argv.append(t)
    return env, [*argv, atlas, output]


def folder(d: Path, argv: list[str]) -> set[str]:
    """`d` with the inputs of a command line and nothing else; their names."""
    shutil.rmtree(d, ignore_errors=True)
    inputs(d)
    for name in EXTRAS:
        if name in argv:
            (d / name).write_bytes(extra(name))
    return {f.name for f in d.iterdir()}


#: Each case: the options, then the inputs.
CASES = {
    "plain": "h.mgh",
    "other-head": "g.mgh",
    "mask": "-mask m.mgh h.mgh",
    "skull": "-skull h.mgh",
    "uns": "-uns 2 h.mgh",
    "short": "s.mgh",
    "float": "f.mgh",
    "cropped": "-steps 3 c.mgh",
    "long-voxels": "-steps 3 x.mgh",
    "small-voxels": "-steps 3 -skull y.mgh",
    "steps": "-steps 3 -nscales 2 h.mgh",
    "s": "-s 2 h.mgh",
    "one-step": "-steps 1 -nscales 1 h.mgh",
    "even-steps": "-steps 4 -nscales 4 h.mgh",
    "ranges": "-steps 3 -max_angle 12 -max_scale 0.08 -trans 9 h.mgh",
    "scales-2": "-steps 3 -scales 2 h.mgh",
    "scales-3": "-steps 3 -scales 3 h.mgh",
    "scales-0": "-scales 0 h.mgh",
    "spacing-16": "-steps 3 -nscales 3 -spacing 16 h.mgh",
    "spacing-16-default": "-steps 2 -spacing 16 h.mgh",
    "spacing-4": "-steps 3 -spacing 4 h.mgh",
    "spacing-2": "-steps 2 -spacing 2 h.mgh",
    "spacing-1": "-steps 2 -spacing 1 h.mgh",
    "spacing-3": "-steps 2 -spacing 3 h.mgh",
    "spacing-5": "-steps 2 -spacing 5 -scales 2 g.mgh",
    "rigid": "-steps 3 -rigid h.mgh",
    "novar": "-steps 3 -novar h.mgh",
    "clamp": "-steps 3 -clamp 3 h.mgh",
    "clamp-wide": "-steps 3 -clamp 60 h.mgh",
    "prior": "-steps 3 -prior 0.3 h.mgh",
    "prior-high": "-steps 3 -prior 0.8 h.mgh",
    "tol": "-steps 3 -tol 0.01 h.mgh",
    "tol-small": "-steps 3 -tol 1e-6 h.mgh",
    "noiscale": "-steps 3 -noiscale h.mgh",
    "iscale": "-steps 3 -noiscale -iscale 1.1 h.mgh",
    "iscale-alone": "-steps 3 -iscale 1.1 h.mgh",
    "t": "-steps 3 -t t.lta h.mgh",
    "l": "-steps 3 -l t.lta u.lta h.mgh",
    "t-scales": "-steps 3 -scales 2 -t t.lta h.mgh",
    "alignment-alone": "-skull -scales 0 -t t.lta h.mgh",
    "alignment-alone-2": "-skull -scales 0 -t u.lta h.mgh",
    "alignment-alone-3": "-skull -scales 0 -t w.lta h.mgh",
    "alignment-alone-4": "-scales 0 -t w.lta g.mgh",
    "alignment-numbers": "-steps 3 -n 7 -dt 1e-4 -m 0.5 h.mgh",
    "dist": "-steps 2 -nscales 2 -dist 2 h.mgh",
    "area": "-steps 2 -nscales 2 -area 1.5 h.mgh",
    "nlarea": "-steps 2 -nscales 2 -nlarea 2 h.mgh",
    "intensity": "-steps 2 -nscales 2 -intensity 3 -skull h.mgh",
    "lh": "-steps 3 -lh h.mgh",
    "rh": "-steps 3 -rh h.mgh",
    "lh-skull": "-steps 3 -lh -skull g.mgh",
    "nocerebellum": "-steps 3 -nocerebellum h.mgh",
    "lscale": "-steps 3 -lscale 2 0.9 -lscale 3 1.3 h.mgh",
    "blur": "-steps 3 -b 1.5 h.mgh",
    "blur-float": "-steps 3 -b 0.8 f.mgh",
    "messages-only": "-steps 3 -dist 2 -center -noscale -transonly -num 2 -area 1 -nlarea 2 -levels 3 -intensity 2 "
    "-reduce 2 -debug_label 17 -v 0 -nomap -tr 20 -te 3 -alpha 30 h.mgh",
    # the input moved
    "d": "-steps 2 -d 3.5 -2 1.25 h.mgh",
    "r": "-steps 2 -r 5 -7 11 h.mgh",
    "d-r-float": "-steps 2 -d 0 2.5 0 -r 0 6 0 f.mgh",
    "r-short": "-steps 2 -r 4 0 0 -b 0.7 s.mgh",
    # other samples, other criteria
    "vent-spacing": "-steps 2 -vent_spacing 6 h.mgh",
    "bigvent": "-steps 2 -bigvent h.mgh",
    "vent-spacing-4": "-steps 2 -spacing 4 -vent_spacing 3 h.mgh",
    "var": "-steps 3 -var h.mgh",
    "var-skull": "-steps 3 -var -skull g.mgh",
    "var-wide": "-steps 2 -nscales 2 -var -skull -spacing 4 h.mgh",
    "robust": "-steps 3 -robust h.mgh",
    "robust-var": "-steps 2 -var -robust g.mgh",
    "robust-g": "-steps 2 -robust g.mgh",
    "robust-s": "-steps 2 -robust s.mgh",
    "robust-skull": "-steps 2 -nscales 2 -robust -skull -spacing 4 h.mgh",
    "rigid-g": "-steps 3 -rigid g.mgh",
    "rigid-g-skull": "-steps 3 -rigid -skull g.mgh",
    "rigid-scales": "-steps 2 -scales 2 -rigid -skull g.mgh",
    "rigid-scales-1": "-steps 2 -rigid -skull g.mgh",
    "rigid-scales-3": "-steps 2 -scales 3 -rigid -skull g.mgh",
    "rigid-scales-4": "-steps 2 -scales 4 -rigid -skull g.mgh",
    "robust-g-3": "-steps 3 -robust g.mgh",
    "robust-rigid-h": "-steps 3 -robust -rigid h.mgh",
    "robust-rigid": "-steps 3 -rigid -robust g.mgh",
    "robust-scales": "-steps 2 -scales 2 -robust -t t.lta h.mgh",
    "var-scales": "-steps 2 -scales 2 -var -t t.lta h.mgh",
    # another form of the output
    "xfm": "-steps 2 h.mgh >o.xfm",
    "xfm-upper": "-steps 2 x.mgh >o.XFM",
    "xfm-fsamples": "-steps 2 -fsamples fs.mgh h.mgh >o.xfm",
    "dat": "-steps 2 h.mgh >o.dat",
    # more files
    "samples": "-steps 2 -samples cs.mgh h.mgh",
    "fsamples": "-steps 2 -fsamples fs.mgh h.mgh",
    "isamples-float": "-steps 2 -isamples fs.mgz f.mgh",
    "fsamples-cropped": "-steps 2 -skull -fsamples fs.mgh c.mgh",
    "write-mean": "-steps 2 -write_mean mean.mgh h.mgh",
    "write-mean-long": "-steps 2 -write_mean mean.mgh x.mgh",
    "write-mean-float": "-steps 2 -write_mean mean.mgh f.mgh",
    "norm": "-steps 2 -norm n.mgh h.mgh",
    "norm-nsamples": "-steps 2 -norm n.mgh -nsamples ns.mgh -fsamples fs.mgh h.mgh",
    "norm-p": "-steps 2 -norm n.mgh -p 0.6 g.mgh",
    "norm-f": "-steps 2 -norm n.mgh -f cp.dat h.mgh",
    "norm-f-missing": "-steps 2 -norm n.mgh -f none.dat h.mgh",
    "norm-short": "-steps 2 -norm n.mgh s.mgh",
    "norm-float": "-steps 2 -norm n.mgh f.mgh",
    "norm-odd": "-steps 2 -norm n.mgh c.mgh",
    "norm-none": "-steps 2 -norm n.mgh -p 0 h.mgh",
    "norm-none-alone": "-scales 0 -t t.lta -norm n.mgh -p 0 h.mgh",
    "norm-nowhere": "-steps 2 -norm no/n.mgh h.mgh",
    "nsamples-alone": "-steps 2 -nsamples ns.mgh h.mgh",
    # the atlas changed
    "baby": "-steps 2 -baby h.mgh",
    "baby-two": "-steps 2 -baby h.mgh h2.mgh @v.gca",
    "renorm": "-steps 2 -renorm r.txt h.mgh",
    "renormalize-bad": "-steps 2 -renormalize rbad.txt h.mgh",
    "renorm-missing": "-steps 2 -renorm none.txt h.mgh",
    "example": "-steps 2 -example t1.mgh seg.mgh h.mgh",
    "example-few": "-steps 2 -example t1.mgh segi.mgh h.mgh",
    "example-missing": "-steps 2 -example none.mgh seg.mgh h.mgh",
    "example-no-seg": "-steps 2 -example t1.mgh none.mgh h.mgh",
    "insert": "-steps 2 -insert 77 140 30 30 30 2 h.mgh",
    "insert-own": "-steps 2 -insert 17 90 20 40 26 1 -insert 251 150 32 20 40 3 h.mgh",
    "insert-t": "-steps 2 -t t.lta -insert 77 140 1 62 30 4 h.mgh",
    "insert-beside": "-steps 2 -insert 77 140 30 30 30 2 h.mgh @n.gca",
    "baby-lscale-renorm": "-steps 2 -baby -lscale 24 1.2 -renorm r.txt -example t1.mgh seg.mgh h.mgh",
    # the input's masks
    "amask": "-steps 2 -amask seg.mgh t2.mgh 100 h.mgh",
    "amask-float": "-steps 2 -mask m.mgh -amask seg.mgh t2f.mgh 60.5 f.mgh",
    "t2mask": "-steps 2 -t2mask t2.mgh 100 h.mgh",
    "t2mask-low": "-steps 2 -t2mask t2.mgh 3 h.mgh",
    "t2mask-missing": "-steps 2 -t2mask none.mgh 100 h.mgh",
    "amask-missing": "-steps 2 -amask none.mgh t2.mgh 100 h.mgh",
    # several inputs, FLASH images
    "two": "-steps 2 h.mgh h2.mgh @v.gca",
    "two-clamp": "-steps 2 -clamp 6 -skull h.mgh h2.mgh @v.gca",
    "two-novar": "-steps 2 -novar h2.mgh h.mgh @v.gca",
    "two-mask": "-steps 2 -mask m.mgh s.mgh h2.mgh @v.gca",
    "two-robust": "-steps 2 -robust h.mgh h2.mgh @v.gca",
    "two-files": "-steps 2 -fsamples fs.mgh -write_mean mean.mgh h.mgh h2.mgh @v.gca",
    "two-norm": "-steps 2 -norm n.mgh h.mgh h2.mgh @v.gca",
    "two-for-one": "-steps 2 h.mgh h2.mgh",
    "one-for-two": "-steps 2 h.mgh @v.gca",
    "two-noiscale": "-steps 2 -noiscale h.mgh h2.mgh @v.gca",
    "parameters": "-steps 2 e1.mgh @np.gca",
    "parameters-novar": "-steps 2 -novar e1.mgh @np.gca",
    "parameters-two": "-steps 2 e1.mgh e2.mgh @np.gca",
    "parameters-debug": "-steps 2 -flash -debug_voxel 5 6 7 -debug_label 2 e1.mgh @np.gca",
    "parameters-no-beside": "-steps 2 e1.mgh @p.gca",
    "flash": "-steps 2 -flash h.mgh",
    "flash-atlas": "-steps 2 e1.mgh @nq.gca",
    "flash-atlas-two": "-steps 2 e1.mgh e2.mgh @nk.gca",
    "flash-atlas-two-to-one": "-steps 2 e1.mgh @nk.gca",
    "flash-atlas-novar": "-steps 2 -novar e1.mgh e2.mgh @nk.gca",
    "flash-atlas-nomap": "-steps 2 -nomap e1.mgh e2.mgh @k.gca",
    "flash-atlas-tr": "-steps 2 -tr 30 -te 5 -alpha 20 e1.mgh @nq.gca",
    "flash-atlas-no-beside": "-steps 2 e1.mgh @q.gca",
    "flash-parms": "-steps 2 -flash_parms fp.txt e1.mgh",
    "flash-parms-bad": "-steps 2 -flash_parms fpbad.txt e1.mgh",
    "flash-parms-missing": "-steps 2 -flash_parms none.txt e1.mgh",
    # ex vivo
    "exvivo": "-steps 2 -exvivo h.mgh",
    "exvivo-alone": "-exvivo -scales 0 -t i.lta h.mgh @n.gca",
    "exvivo-aligned": "-steps 2 -nscales 1 -max_angle 2 -trans 1 -exvivo -t i.lta z.mgh @n.gca",
    "exvivo-aligned-t": "-steps 2 -max_scale 0.02 -max_angle 3 -trans 2 -exvivo -t i.lta -skull z.mgh",
    "exvivo-insert": "-exvivo -scales 0 -t i.lta -insert 77 140 30 30 30 2 h.mgh @n.gca",
    "exvivo-two": "-exvivo -scales 0 -t i.lta h.mgh h2.mgh @v.gca",
    "exvivo-beside": "-steps 2 -exvivo h.mgh @n.gca",
    "exvivo-t": "-steps 2 -exvivo -t t.lta g.mgh",
    # the snapshots
    "w": "IMAGE_SIZE=64 -steps 2 -nscales 2 -w 1 h.mgh",
    "w-3": "IMAGE_SIZE=100 -steps 2 -nscales 2 -w 3 -skull g.mgh",
    "w-negative": "IMAGE_SIZE=64 -steps 2 -nscales 2 -w -1 h.mgh",
    "w-insert": "-steps 2 -nscales 2 -w 2 -noiscale -insert 77 140 30 30 30 2 h.mgh",
    "w-t": "IMAGE_SIZE=64 -steps 2 -nscales 2 -w 1 -t t.lta y.mgh",
    "w-debug-voxel": "IMAGE_SIZE=64 -scales 0 -w -100 -debug_voxel 10 20 30 -t t.lta h.mgh",
    "w-lh": "IMAGE_SIZE=64 -scales 0 -w -100 -lh -t t.lta h.mgh",
    "w-two": "IMAGE_SIZE=64 -steps 2 -nscales 2 -w 1 h.mgh h2.mgh @v.gca",
    "w-cropped": "IMAGE_SIZE=64 -steps 2 -nscales 2 -w 2 c.mgh",
    "w-long": "IMAGE_SIZE=64 -steps 2 -nscales 2 -w 2 x.mgh",
    "debug-voxel-priors": "-scales 0 -debug_voxel 10 5 7 -lscale 3 2 h.mgh",
    "debug-voxel-priors-2": "-scales 0 -debug_voxel 11 10 8 -lscale 3 1.18 -lscale 24 0.2 h.mgh",
    "debug-voxel-outside": "-scales 0 -debug_voxel 30 5 7 -lscale 3 2 h.mgh",
    "atlas-table-1": "-scales 0 -t t.lta h.mgh @table1.gca",
    "atlas-table-2": "-exvivo -scales 0 -t i.lta h.mgh @table2.gca",
    "frames": "-steps 2 fr.mgh",
    "frames-files": "-steps 2 -b 0.5 -norm n.mgh -fsamples fs.mgh -write_mean mean.mgh fr.mgh",
    "frames-two": "-steps 2 -d 1 0 0 h.mgh fr.mgh @v.gca",
    "atlas-gcz": "-scales 0 -t t.lta h.mgh @z.gcz",
    "name-99": "-scales 0 -t t.lta h.mgh >%s.lta" % ("n" * 99),
    "name-100": "-scales 0 -t t.lta h.mgh >%s.lta" % ("n" * 100),
    "contrast": "-contrast h.mgh",
    "debug-voxel": "-steps 2 -debug_voxel 5 6 7 h.mgh",
    "debug-voxel-lscale": "-steps 2 -debug_voxel 5 6 7 -lscale 4 3 -lscale 2 0.7 h.mgh",
}

MASKS = (
    (r"took \d+ minutes and \d+ seconds", "took"),
    (r"VmPeak +\d+", "VmPeak"),
    (r"[\d.]+ hours \d+ threads", "hours"),
    (r"OpenMP = \d+", "OpenMP"),
    (r"# created by [^\n]*", "# created by"),
    (r"/\S*/small/[\w-]+-(fs|candidate)/", "<folder>/"),
)


def masked(text: str) -> str:
    for a, b in MASKS:
        text = re.sub(a, b, text)
    return text


def content(f: Path) -> str:
    """A file as text: a volume's header, voxels and the bytes after them by their sums."""
    raw = f.read_bytes()
    if raw[:2] == b"\x1f\x8b":
        raw = gzip.decompress(raw)
    if f.suffix in (".mgh", ".mgz"):
        n = int(np.prod(np.frombuffer(raw[4:20], ">i4"))) * {0: 1, 4: 2}.get(
            int.from_bytes(raw[20:24]), 4
        )
        parts = {"header": raw[:284], "voxels": raw[284 : 284 + n], "tail": raw[284 + n : 300 + n]}
        kind = {0: ">u1", 1: ">i4", 3: ">f4", 4: ">i2"}.get(int.from_bytes(raw[20:24]), ">u1")
        v = np.frombuffer(parts["voxels"], kind).astype(float)
        about = f"extent {np.frombuffer(raw[4:20], '>i4').tolist()} type {kind} sum {v.sum():.6f} nonzero {(v != 0).sum()}"
        return (
            about
            + "\n"
            + "\n".join(f"{k} {hashlib.sha256(b).hexdigest()}" for k, b in parts.items())
        )
    try:
        return masked(raw.decode())
    except UnicodeDecodeError:
        return f"{len(raw)} bytes {hashlib.sha256(raw).hexdigest()}"


def read(
    d: Path,
    p: subprocess.CompletedProcess | object,
    given: set[str] | None = None,
    output: str = "o.lta",
) -> dict[str, str]:
    """What a run leaves: its status, the transform, the log, both streams and every other file in `d` that was
    not `given` to it."""

    def file(name: str) -> str:
        f = d / name
        return masked(f.read_text(errors="replace")) if f.is_file() else "(none)"

    # (a crash is a signal to Python, 128 more than its number to a shell)
    status = p.returncode if p.returncode >= 0 else 128 - p.returncode
    got = {"status": str(status), "transform": file(output), "log": file(output[:-3] + "log"),
           "output": masked(p.stdout), "errors": masked(p.stderr)}  # fmt: skip
    if given is not None:
        known = given | {output, output[:-3] + "log"}
        got |= {
            f.name: content(f) for f in sorted(d.iterdir()) if f.is_file() and f.name not in known
        }
    return got


def differences(a: dict[str, str], b: dict[str, str], corrected: bool = False) -> list[str]:
    """What of FreeSurfer's run ``a`` and larmorx's ``b`` differs (``read``'s parts). A crash loses what the C
    library had not written yet: what there is must begin larmorx's output. ``corrected``: larmorx's default,
    without the byte after an error's text (FS-01)."""
    a, b = dict(a), dict(b)
    if a["status"] in ("134", "139"):
        told = a["output"][: a["output"].rfind("\n") + 1]
        if b["output"].startswith(told):
            b["output"] = a["output"]
    if corrected:
        a["errors"] = a["errors"].replace("\0", "")
    return [k for k in sorted(a.keys() | b.keys()) if a.get(k) != b.get(k)]


def case(name: str, root: Path, candidate: str, threads: int, show: int) -> tuple[bool, str]:
    """One case: whether the two programs agree, and what is printed."""
    env, argv = arguments(name)
    got = {}
    for who in ("fs", "candidate"):
        d = root / f"{name}-{who}"
        given = folder(d, argv)
        if who == "fs":
            p = oracle_cache.run(["mri_em_register", *argv], env=emreg.official_env(1, d) | env, cwd=d, outputs=[d],
                                 policy=emreg.policy(1), timeout=3600, runner="fs-em-register-small")  # fmt: skip
        else:
            own = emreg.official_env(threads, d) | env
            own["PATH"] = "/usr/bin:/bin"
            own |= {k: v for k, v in os.environ.items() if k.startswith("LARMORX_EMREG_")}
            p = subprocess.run(
                [*shlex.split(candidate), *argv],
                cwd=d,
                env=own,
                capture_output=True,
                text=True,
                errors="replace",
            )
        got[who] = read(d, p, given, argv[-1])
    a, b = got["fs"], got["candidate"]
    off = differences(a, b, corrected="fix" in shlex.split(candidate))
    text = [
        f"{name}: status {a['status']}, {'same' if not off else 'DIFFERENT: ' + ', '.join(off)}"
    ]
    for k in off if show else ():
        lines = difflib.unified_diff(
            a.get(k, "(none)").splitlines(), b.get(k, "(none)").splitlines(), "FreeSurfer", "candidate", lineterm="", n=0
        )  # fmt: skip
        text += [f"  {k}:", *("    " + s[:200] for s in list(lines)[:show])]
    return not off, "\n".join(text)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only")
    ap.add_argument("--show", type=int, default=0)
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--jobs", type=int, default=1)
    args = ap.parse_args()
    root = emreg.ws() / "oracles" / "inputs" / "fs-em-register" / "small"
    root.mkdir(parents=True, exist_ok=True)
    lock = (root / "LOCK").open("w")
    fcntl.flock(lock, fcntl.LOCK_EX)  # one at a time: the folders are shared
    names = [n for n in CASES if not args.only or n in args.only.split(",")]
    differ = 0
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        for same, text in pool.map(
            lambda n: case(n, root, args.candidate, args.threads, args.show), names
        ):
            differ += not same
            print(text, flush=True)
    print(f"{differ} of {len(names)} cases differ")
    return 1 if differ else 0


if __name__ == "__main__":
    sys.exit(main())
