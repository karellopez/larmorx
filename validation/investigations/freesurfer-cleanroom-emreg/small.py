# SPDX-License-Identifier: Apache-2.0
"""`mri_em_register` on a small atlas and small heads, FreeSurfer's official program beside a candidate:
every option that changes the search, in seconds a run (README.md).

    python -P small.py --candidate '<command line>' [--only <names>] [--show <n>] [--threads 2]

The atlas (64^3 voxels, a prior point every 2 and a node every 4) and the heads are made here from
seeded random numbers and plain arithmetic. FreeSurfer runs through the oracle-output cache; the
transform's numbers, the log and the output (times and memory masked) must be equal.
"""

from __future__ import annotations

import argparse
import fcntl
import os
import re
import shlex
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


def atlas_bytes() -> bytes:
    """Version 5.0, without neighbour statistics."""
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


def head(seed: int, move: tuple[float, float, float], turn: float, gain: float) -> np.ndarray:
    """The atlas's head moved, turned about x and with other intensities, noise and a few bright vessels."""
    rng = np.random.default_rng(seed)
    p = grid(N, 1.0) - 32.0
    y, z = p[..., 1] + turn * p[..., 2], p[..., 2] - turn * p[..., 1]
    q = np.stack([p[..., 0] * 1.04, y, z], axis=-1) + 32.0 + np.array(move)
    k = label(q)
    v = np.zeros(k.shape)
    for name, (m, _) in CLASSES.items():
        v[k == name] = m
    v = v * gain + rng.integers(-3, 4, size=v.shape)
    bright = np.isin(k, (2, 41)) & (rng.integers(0, 12, size=v.shape) == 0)
    v[bright] += rng.integers(20, 120, size=int(bright.sum()))
    v[k == 0] = rng.integers(0, 3, size=int((k == 0).sum()))
    return np.clip(v, 0, 255)


def volume_bytes(
    v: np.ndarray, kind: int = 0, sizes: tuple[float, float, float] = (1, 1, 1)
) -> bytes:
    """An MGH file of the values as bytes (0), shorts (4) or floats (3), its voxels of ``sizes`` mm."""
    w, h, d = v.shape
    b = struct.pack(">7ih", 1, w, h, d, 1, kind, 0, 1)
    b += struct.pack(">15f", *sizes, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0.5, -0.25, 0.0)
    b = b.ljust(284, b"\0")
    b += v.transpose(2, 1, 0).astype({0: ">u1", 4: ">i2", 3: ">f4"}[kind]).tobytes()
    return b + struct.pack(">4f", 2000.0, 0.15, 3.0, 0.0)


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
}

MASKS = (
    (r"took \d+ minutes and \d+ seconds", "took"),
    (r"VmPeak +\d+", "VmPeak"),
    (r"[\d.]+ hours \d+ threads", "hours"),
    (r"OpenMP = \d+", "OpenMP"),
    (r"# created by [^\n]*", "# created by"),
)


def masked(text: str) -> str:
    for a, b in MASKS:
        text = re.sub(a, b, text)
    return text


def read(d: Path, p: subprocess.CompletedProcess | object) -> dict[str, str]:
    def file(name: str) -> str:
        f = d / name
        return masked(f.read_text(errors="replace")) if f.is_file() else "(none)"

    return {"status": str(p.returncode), "transform": file("o.lta"), "log": file("o.log"),
            "output": masked(p.stdout), "errors": masked(p.stderr)}  # fmt: skip


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only")
    ap.add_argument("--show", type=int, default=0)
    ap.add_argument("--threads", type=int, default=2)
    args = ap.parse_args()
    root = emreg.ws() / "oracles" / "inputs" / "fs-em-register" / "small"
    root.mkdir(parents=True, exist_ok=True)
    lock = (root / "LOCK").open("w")
    fcntl.flock(lock, fcntl.LOCK_EX)  # one at a time: the folders are shared
    differ = 0
    for name, case in CASES.items():
        if args.only and name not in args.only.split(","):
            continue
        argv = [*case.split(), "a.gca", "o.lta"]
        got = {}
        for who in ("fs", "candidate"):
            d = root / f"{name}-{who}"
            inputs(d)
            for f in ("o.lta", "o.log"):
                (d / f).unlink(missing_ok=True)
            if who == "fs":
                p = oracle_cache.run(["mri_em_register", *argv], env=emreg.official_env(1, d), cwd=d, outputs=[d],
                                     policy=emreg.policy(1), timeout=3600, runner="fs-em-register-small")  # fmt: skip
            else:
                env = emreg.official_env(args.threads, d)
                env["PATH"] = "/usr/bin:/bin"
                env |= {k: v for k, v in os.environ.items() if k.startswith("LARMORX_EMREG_")}
                p = subprocess.run(
                    [*shlex.split(args.candidate), *argv],
                    cwd=d,
                    env=env,
                    capture_output=True,
                    text=True,
                )
            got[who] = read(d, p)
        a, b = got["fs"], got["candidate"]
        off = [k for k in a if a[k] != b[k]]
        differ += bool(off)
        print(
            f"{name}: status {a['status']}, {'same' if not off else 'DIFFERENT: ' + ', '.join(off)}",
            flush=True,
        )
        for k in off if args.show else ():
            import difflib

            lines = difflib.unified_diff(
                a[k].splitlines(), b[k].splitlines(), "FreeSurfer", "candidate", lineterm="", n=0
            )
            print("\n".join("    " + s[:200] for s in list(lines)[: args.show]))
    print(f"{differ} cases differ")
    return 1 if differ else 0


if __name__ == "__main__":
    sys.exit(main())
