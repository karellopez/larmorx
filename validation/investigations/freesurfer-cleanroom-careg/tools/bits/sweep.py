# SPDX-License-Identifier: Apache-2.0
"""Whole small registrations, drawn at random, FreeSurfer's program beside a candidate: is every bit of the morph the same?

What decides a registration's path happens once in hundreds of steps (a rounding that breaks a tie, a cell that is all but
flat). On a grid of 32 x 32 x 32 nodes a whole run takes a second, so thousands of them find such an event and small ones
show where it happens: this sweep found the last six rules of ``src/descent.rs`` and ``src/unfold.rs`` (relay 50).

    python -P sweep.py --candidate <binary> [--start morph | affine] [--runs 200] [--seed 1] [--jobs 3]
    python -P sweep.py --candidate <binary> --only 76 --change=-N=1 --change=-levels=1    # one run, its options changed

``--start morph`` shifts and roughens an earlier morph (``-X``), ``affine`` draws the affine (``-T``) and lets the grid fold
often. A run that differs is printed: its number, its options, how many nodes are other and how far, the first line that is.
"""

from __future__ import annotations

import argparse
import gzip
import importlib.util
import os
import re
import shlex
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("careg_small", HERE.parents[1] / "small.py")
small = importlib.util.module_from_spec(_spec)
sys.modules["careg_small"] = small
_spec.loader.exec_module(small)

NODE = np.dtype([("orig", ">f4", 3), ("pos", ">f4", 3), ("node", ">i4", 3)])


def morph(places: np.ndarray) -> bytes:
    """The small earlier morph with its nodes at ``places``."""
    raw = bytearray(gzip.decompress(small.data_of("h.m3z")))
    nodes = np.frombuffer(raw, NODE, len(places), 24).copy()
    nodes["pos"] = places
    raw[24 : 24 + nodes.nbytes] = nodes.tobytes()
    return gzip.compress(bytes(raw), mtime=0)


def affine(by: np.ndarray) -> bytes:
    """The small affine with ``by`` added to its first three rows."""
    text = small.data_of("h.lta")
    lines = (text.decode() if isinstance(text, bytes) else text).split("\n")
    rows = [i for i, s in enumerate(lines) if len(s.split()) == 4 and re.match(r"-?\d+\.\d", s)]
    for i, d in zip(rows[:3], by, strict=True):
        lines[i] = " ".join(repr(float(a) + b) for a, b in zip(lines[i].split(), d, strict=True))
    return "\n".join(lines).encode()


def drawn(start: str, runs: int, seed: int) -> list[list[str]]:
    """The runs' options; their morphs and affines join the small data."""
    g = np.random.default_rng(seed)
    base = np.frombuffer(gzip.decompress(small.data_of("h.m3z")), NODE, 32**3, 24)["pos"].astype("f8")  # fmt: skip
    base = base + np.random.default_rng(1).uniform(-0.1, 0.1, base.shape)
    out = []
    for k in range(runs):
        if start == "morph":
            name, option = f"w{seed}-{k}.m3z", "-X"
            rough = g.uniform(-1, 1, 3) + g.uniform(-1, 1, base.shape) * g.choice([0, 0.1, 0.3])
            small.OWN[name] = lambda p=base + rough: morph(p)
        else:
            name, option = f"l{seed}-{k}.lta", "-T"
            by = np.concatenate([g.uniform(-0.05, 0.05, (3, 3)), g.uniform(-3, 3, (3, 1))], 1)
            small.OWN[name] = lambda by=by: affine(by)
        head = str(g.choice(["h.mgh", "f.mgh", "g.mgh"]))
        atlas = "a.gca" if head == "g.mgh" else "x.gca"
        if start == "morph":
            o = [
                f"-levels {g.integers(1, 4)} -N {g.choice([30, 80, 200])} -A {g.choice([0, 1, 4, 16])}",
                f"-J {10 ** g.uniform(-3, 0.3):.3g} -SMOOTH {10 ** g.uniform(-3, 0.5):.3g}",
                g.choice(["", "-NONEG 0", "-LABEL 0", "-tol 0.01"]),
                g.choice(["", "-LL 1", "-S 0.5"]),
            ]
        else:
            o = [
                f"-levels {g.integers(1, 3)} -N {g.choice([1, 2, 5, 20])} -A {g.choice([0, 1, 4])}",
                f"-J {10 ** g.uniform(-3, -1):.3g} -SMOOTH {10 ** g.uniform(-3, -1):.3g} -NONEG 0",
                g.choice(["", "-LABEL 0", "-tol 0.01"]),
                g.choice(["-LL 0.5", "-LL 1", "-S 0.5 -LL 1"]),
            ]
        out.append([*shlex.split(" ".join(o)), option, name, head, atlas, "o.m3z"])
    return out


def run(command: list[str], words: list[str]) -> tuple[np.ndarray, list[str]]:
    """The morph's places and the lines of one run."""
    with tempfile.TemporaryDirectory(prefix="careg-sweep-") as tmp:
        folder = Path(tmp) / "s"
        small.inputs(folder, words)
        env = small.compare.official_env(1, folder)
        if command[0] == "mri_ca_register":
            small.freesurfer_words.refuse(words, env)
        else:
            env["PATH"] = "/usr/bin:/bin"
        done = subprocess.run(
            [*command, *words],
            cwd=folder,
            env=env,
            capture_output=True,
            text=True,
            errors="replace",
            stdin=subprocess.DEVNULL,
            timeout=900,
        )
        m = small.morph(gzip.decompress((folder / "o.m3z").read_bytes()))
        return np.asarray(m["pos"], "f8").reshape(-1, 3), done.stdout.splitlines()


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("--candidate", required=True)
    p.add_argument("--start", choices=("morph", "affine"), default="morph")
    p.add_argument("--runs", type=int, default=200)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--jobs", type=int, default=3)
    p.add_argument("--only", type=int, action="append")
    p.add_argument("--change", action="append", default=[], metavar="<option>=<value>")
    a = p.parse_args()
    runs = drawn(a.start, max(a.runs, *(v + 1 for v in a.only or [0])), a.seed)
    candidate = [*shlex.split(a.candidate), "--upstream-defects", "reproduce"]

    def one(k: int) -> tuple[int, str]:
        words = list(runs[k])
        for c in a.change:
            option, value = c.rsplit("=", 1)
            words[words.index(option) + 1] = value
        (x, theirs), (y, ours) = run(["mri_ca_register"], words), run(candidate, words)
        other = int((x != y).any(-1).sum())
        line = next((i for i, (s, t) in enumerate(zip(theirs, ours, strict=False)) if s != t), None)
        far = np.abs(x - y).max()
        said = f"{k}: {shlex.join(words)}: {other} nodes other, at most {far:.3g} voxel; first other line {line}"
        return other, said

    parted = 0
    with ThreadPoolExecutor(a.jobs) as pool:
        for other, said in pool.map(one, a.only or range(a.runs)):
            parted += other > 0
            if other or a.only:
                print(said, flush=True)
    print(f"{parted} of {len(a.only or range(a.runs))} runs part")
    return int(parted > 0)


if __name__ == "__main__":
    os.environ.setdefault("OMP_NUM_THREADS", "1")
    sys.exit(main())
