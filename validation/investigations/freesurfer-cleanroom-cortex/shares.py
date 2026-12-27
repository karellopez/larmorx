# SPDX-License-Identifier: Apache-2.0
"""How `mri_surfcluster --csdpdf` counts and adds up: FreeSurfer's file for made simulations beside the same table in NumPy, in the
precisions it may have used, and how many of its printed numbers each explains.

    python -P shares.py <a folder to work in>

The shares are single-precision quotients, their running sum is kept in single precision and the bins' two ends are single numbers
(2026-12-27: no printed number differs over 24 files of 37 to 1,280 simulations; doubles leave some 60 of them wrong).
"""

from __future__ import annotations

import os
import sys
from pathlib import Path

import numpy as np
from larmorx_validation.parity.freesurfer_file_names import official
from larmorx_validation.parity.freesurfer_surfcluster import simulations

F = np.float32
COUNTS = (640, 1280, 896, 320, 400, 1000, 37, 83, 99, 211, 333, 777)


def table(v: np.ndarray, down: bool, kind: type) -> list[list[str]]:
    """The rows of one column of simulations: each bin's place, its share, and one less the shares up to it."""
    n, bins = len(v), max(1, int(len(v) ** 0.5))
    lo, hi = float(F(v.min())), float(F(v.max()))
    size = F((hi - lo) / (bins - 1))
    place = np.array([float(F(float(size * F(b)) + lo)) for b in range(bins)])
    counts = np.bincount(np.abs(place[None] - v[:, None]).argmin(1), minlength=bins)
    share = [kind(c) / kind(n) for c in counts]
    beyond, total = [0.0] * bins, kind(0)
    for b in reversed(range(bins)) if down else range(bins):
        total = kind(total + share[b])
        beyond[b] = 1.0 - float(total)
    return [[f"{x:.6f}" for x in row] for row in zip(place, share, beyond, strict=True)]


def main(folder: Path) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    r = np.random.default_rng(5)
    wrong = {"single": 0, "double": 0}
    for n in COUNTS:
        for sign in (0, -1):
            simulations(folder / "a.csd", r, n, 300, 5, threshsign=sign)
            env = {"SUBJECTS_DIR": os.fspath(folder)}
            words = ["--csd", "a.csd", "--csdpdf", "a.pdf", "--csdpdf-only"]
            assert official("mri_surfcluster", words, folder, env)[0] == 0
            read = lambda f: [x.split() for x in (folder / f).read_text().splitlines() if x[0] != "#"]  # noqa: E731  # fmt: skip
            rows, theirs = np.array(read("a.csd"), float), read("a.pdf")
            for name, kind in (("single", np.float32), ("double", np.float64)):
                for column, first, down in ((2, 1, False), (3, 5, sign < 0)):
                    mine = table(rows[:, column], down, kind)
                    wrong[name] += sum(a != b[first : first + 3] for a, b in zip(mine, theirs, strict=True))  # fmt: skip
    print(f"rows that differ over {2 * len(COUNTS)} files: {wrong}")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
