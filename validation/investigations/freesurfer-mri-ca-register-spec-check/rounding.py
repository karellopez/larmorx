# SPDX-License-Identifier: Apache-2.0
"""`mri_ca_register`: what is a rounding and what is a rule (specs/freesurfer-mri-ca-register.md §4.4, §4.13; the second chain's questions 514, 519, 520).

rounding.py nudge <finding.json> <runs>   a drawn call of the random testing, FreeSurfer's program against ITSELF with the affine's
                                          seventh digit changed: how many lines it prints, and the linear steps' numbers and gains
rounding.py places <rounded_places.npz>   the likelihood's samples (numbers printed by a copy of the program): at the node's place
                                          rounded to single precision, or at the place itself?
rounding.py linear <linear_steps.npz>     T of `-align`'s linear steps from the text, by VNL's single-precision SVD (the open maths probe)
rounding.py mean                          `-RENORM`'s line for labels the atlas lacks: how the left ventricle's mean is summed
"""

from __future__ import annotations

import json
import os
import re
import struct
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "freesurfer-mri-ca-label-spec-check/options")]
F = np.float32


def suite():
    from larmorx_validation.difftest.tools import freesurfer_careg_clean_room as tool

    return tool, tool._suite()._options()


def official(small, words: list[str], d: Path) -> str:
    env = small.compare.official_env(1, d)
    r = subprocess.run(["mri_ca_register", *words], cwd=d, env=env, capture_output=True, text=True, errors="replace", timeout=900)  # fmt: skip
    return r.stdout


def nudge(finding: str, runs: str) -> None:
    from larmorx_validation.difftest.core import arguments

    tool, small = suite()
    recipe = json.loads(Path(finding).read_text())["recipe"]
    words = arguments(recipe)
    print(" ".join(words))

    def one(k: int) -> str:
        with tempfile.TemporaryDirectory(dir=os.environ.get("WORK")) as tmp:
            d = Path(tmp)
            small.inputs(d, words)
            tool.write_head(small, recipe["extra"]["head"], d)
            lines, rows = (d / "h.lta").read_text().splitlines(), 0
            g = np.random.default_rng(k)
            for i, line in enumerate(lines):
                v = line.split()
                if len(v) == 4 and all(re.fullmatch(r"-?\d+\.\d+", x) for x in v) and rows < 3:
                    rows += 1
                    if k:
                        lines[i] = " ".join(f"{float(x) + int(g.integers(-1, 2)) * (1e-6 if j == 3 else 1e-7):.7f}" for j, x in enumerate(v))  # fmt: skip
            (d / "h.lta").write_text("\n".join(lines) + "\n")
            said = official(small, words, d)
        steps = [
            f"{int(a)}:{b}" for a, b in re.findall(r"^(\d{4}): .*?\((\S+)%\).*LIN", said, re.M)
        ]
        return (
            f"{k}: {len(said.splitlines())} lines; {len(steps)} linear steps {' '.join(steps[:8])}"
        )

    with ThreadPoolExecutor(4) as pool:
        for told in pool.map(one, range(int(runs))):
            print(told, flush=True)


def places(npz: str) -> None:
    q = np.load(npz)

    def sample(p: np.ndarray) -> np.ndarray:
        m = np.trunc(p)
        out = np.zeros(len(p))
        for *c, value in q["voxels"]:
            w = np.where(m == c, 1 - (p - m), np.where(m + 1 == c, p - m, 0.0))
            out += w.prod(axis=1) * value
        return out.astype(F)

    p, seen = q["place"], q["sample"]
    print(f"{len(p)} samples: {int((sample(p.astype(F).astype(float)) == seen).sum())} equal at the rounded place, {int((sample(p) == seen).sum())} at the place itself")  # fmt: skip


def linear(npz: str) -> None:
    from larmorx_validation.oracle_cache.store import workspace

    probe = workspace() / "oracles/freesurfer-8.2.0-unit/probes/fs_maths_probe"
    q = np.load(npz)
    who = q["has_target"]

    def product(a: np.ndarray, b: np.ndarray) -> np.ndarray:
        out = np.zeros((a.shape[0], b.shape[1]), F)
        for i in range(a.shape[1]):
            out = out + a[:, i : i + 1] * b[i : i + 1]
        return out

    for step in (0, 2, 4, 6):
        ones = np.ones(who.sum(), F)
        u = np.vstack([q[f"places_{step}"][who].T.astype(F), ones])
        v = np.vstack([q[f"targets_{step}"][who].T.astype(F), ones])
        with tempfile.TemporaryDirectory(dir=os.environ.get("WORK")) as tmp:
            hexes = " ".join(struct.pack(">f", x).hex() for x in u.ravel())
            (Path(tmp) / "call").write_text(f"msvdpinverse 1 4 {who.sum()} {hexes} null\n")
            said = subprocess.run([str(probe), "batch", "call"], cwd=tmp, capture_output=True, text=True).stdout.split()  # fmt: skip
        # (the two unused numbers of FreeSurfer's array come first)
        numbers = [struct.unpack(">f", bytes.fromhex(x))[0] for x in said[3 : 5 + 4 * who.sum()]]
        t = product(v, np.array(numbers[2:], F).reshape(-1, 4))
        t[3] = 0, 0, 0, 1
        t = (F(0.9) * np.eye(4, dtype=F) + F(0.1) * t)[:3]
        plain = 0.9 * np.eye(4) + 0.1 * (v.astype(float) @ np.linalg.pinv(u.astype(float)))
        off = np.abs((plain[:3] - t) @ u).max()
        print(f"step {step}: {int((t == q[f'T_{step}']).sum())} of 12 numbers equal; a solution in double puts the nodes up to {off:.1e} voxel elsewhere")  # fmt: skip


def mean() -> None:
    from gca import Atlas

    _, small = suite()
    words = ["-levels", "1", "-N", "0", "-FIXED", "-RENORM", "re.txt", "-T", "h.lta", "h.mgh", "a.gca", "o.m3z"]  # fmt: skip
    with tempfile.TemporaryDirectory(dir=os.environ.get("WORK")) as tmp:
        d = Path(tmp)
        small.inputs(d, [w for w in words if w != "re.txt"])
        atlas = Atlas(str(d / "a.gca"))
        here = {c.label for n in atlas.nodes.values() for c in n.classes}
        gone = [k for k in range(1, 60) if k not in here]
        asked = [k + 0.5 for k in range(1, 250)]
        (d / "re.txt").write_text("".join(f"{gone[k % len(gone)]} {v}\n" for k, v in enumerate(asked)))  # fmt: skip
        said = official(small, words, d)
    # (the option works twice: the second time on what the registration's preparation made of the means)
    told = re.findall(r"^rescaling .*? from +(\d+) --> +(\d+)$", said, re.M)[: len(asked)]
    nx, ny, nz = atlas.nodes_shape
    for name, unlisted in (("0.1 / t", 0.1), ("0.01 / t", 0.01), ("left out", 0.0)):
        total, weight = F(0), 0.0
        for z, y, x in np.ndindex(nz, ny, nx):
            r = atlas.sn / atlas.sp
            p = atlas.points[tuple(min(int(v * r), m - 1) for v, m in zip((x, y, z), atlas.points_shape, strict=True))]  # fmt: skip
            for c in atlas.nodes[x, y, z].classes:
                if c.label == 4:
                    w = F(p.priors[p.labels.index(4)]) if 4 in p.labels else F(unlisted) / F(p.training)  # fmt: skip
                    total, weight = total + c.means[0] * w, weight + float(w)
        b = F(float(total) / weight)
        mine = [(f"{b:.0f}", f"{b * (F(v) / b):.0f}") for v in asked]
        print(f"a point that does not list the ventricle weighs {name}: mean {b!r}, {sum(m == t for m, t in zip(mine, told, strict=True))} of {len(told)} lines")  # fmt: skip


if __name__ == "__main__":
    {"nudge": nudge, "places": places, "linear": linear, "mean": mean}[sys.argv[1]](*sys.argv[2:])
