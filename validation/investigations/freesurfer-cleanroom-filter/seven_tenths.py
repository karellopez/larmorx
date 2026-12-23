# SPDX-License-Identifier: Apache-2.0
"""Volumes of 3 x 3 x 3 voxels whose middle one has a probability of exactly the single-precision 0.7 (``MRIreclassify``,
``specs/freesurfer-filter.md`` §14): FreeSurfer searches it at more scales, since 0.7 there is a double. Whites, greys and the voxel are
drawn; the greys' sum is solved for so that the probability lands there.

    PYTHONPATH=validation/src python -P seven_tenths.py <fs_filter_probe> <the candidate> <folder>
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
from pathlib import Path

import numpy as np
from wide_rows import load

F = np.float32
N = 1 << 20


def volumes(rng: np.random.Generator, wanted: int) -> list[tuple[np.ndarray, np.ndarray]]:
    found: list[tuple[np.ndarray, np.ndarray]] = []
    places = np.random.default_rng(1).permutation([i for i in range(27) if i != 13])
    while len(found) < wanted:
        white = rng.integers(100, 121, (N, 13), dtype=np.int32)
        v = rng.integers(91, 100, N).astype(F)
        mean = white.sum(1).astype(F) / F(13)
        spread = (white * white).sum(1).astype(F) / F(13) - mean * mean
        # grey / (grey + white) = 0.7: (v - grey mean)^2 = (v - white mean)^2 - 2 spread ln(7 / 3)
        q = (v.astype(float) - mean) ** 2 - 2 * spread * np.log(7 / 3)
        total = np.rint(13 * (v - np.sqrt(np.maximum(q, 0)))).astype(int) + rng.integers(-1, 2, N)
        good = (q > 0) & (total >= 70 * 13) & (total <= 90 * 13)
        grey = total.astype(F) / F(13)
        with np.errstate(all="ignore"):
            pw, pg = (np.exp((-(v - m) * (v - m) / (F(2) * spread)).astype(float)).astype(F) for m in (mean, grey))  # fmt: skip
            p = pg / (pg + pw)
        for i in np.flatnonzero(good & (p == F(0.7))):
            values, labels = np.zeros(27), np.ones(27)
            values[places[:13]], labels[places[:13]] = white[i], 255
            values[places[13:]] = total[i] // 13
            values[places[13 : 13 + total[i] % 13]] += 1
            values[13] = v[i]
            found.append((values, labels))
    return found[:wanted]


def main() -> int:
    loop = load("freesurfer-filter-probe")
    folder = Path(sys.argv[3])
    folder.mkdir(parents=True, exist_ok=True)
    of = lambda v: loop.bvol((3, 3, 3), [float(x) for x in v])  # noqa: E731
    made = volumes(np.random.default_rng(5), 4)
    text = "".join(f"rcl {of(v)} {of(q)} other {loop.f32(90.0)} {loop.f32(100.0)} 3\n" for v, q in made)  # fmt: skip
    (folder / "seven.txt").write_text(text, encoding="latin-1")
    said = []
    for program in sys.argv[1:3]:
        env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "LARMORX_UPSTREAM_DEFECTS": "reproduce"}
        out = subprocess.run([os.path.abspath(program), "batch", "seven.txt"], cwd=folder, env=env, capture_output=True, check=True).stdout  # fmt: skip
        texts = [bytes.fromhex(t[1:].decode()) for t in re.findall(rb"x(?:[0-9a-f]{2})+", out)]
        said.append([int(m[1]) for t in texts if (m := re.search(rb"(\d+) multi-scale", t))])
        print(Path(program).name, "searched at more scales:", said[-1])
    return 0 if said[0] == said[1] == [1] * len(made) else 1


if __name__ == "__main__":
    sys.exit(main())
