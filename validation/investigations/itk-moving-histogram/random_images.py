# SPDX-License-Identifier: Apache-2.0
"""Tiny images at random (axes of 1 to 6 voxels; zeros of both signs, NaN, infinities) through ImageMath's grey morphology and
NeighborhoodStats: ANTs beside larmorx with ``reproduce``. See README.md."""

from __future__ import annotations

import argparse
import collections
import gzip
import os
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from larmorx_validation.parity.ants_programs import ants_bin

OPERATIONS = ["GD", "GE", "GO", "GC", *(f"NeighborhoodStats {k}" for k in range(8))]
VALUES = (
    ([-1, 0, 1, 2, 5], 0.3),
    ([-0.0, 0.0, 1], 0.2),
    ([-0.0, 0.0, -1], 0.1),
    ([np.nan, 0, 1, 2, -3], 0.15),
    ([np.inf, -np.inf, 1, 0], 0.1),
    ([np.nan, np.inf, -np.inf, -0.0, 0.0, 1, -2], 0.15),
)


def write(path: Path, a: np.ndarray) -> None:
    """NRRD holds NaN and any size, 1 in the last axis too."""
    d = a.ndim
    axes = " ".join("(" + ",".join(str(int(i == j)) for j in range(d)) + ")" for i in range(d))
    head = (
        f"NRRD0005\ntype: float\ndimension: {d}\nspace dimension: {d}\n"
        f"sizes: {' '.join(map(str, a.shape))}\nspace directions: {axes}\n"
        f"space origin: ({','.join('0' * d)})\nkinds: {' '.join(['domain'] * d)}\n"
        "endian: little\nencoding: raw\n\n"
    )
    path.write_bytes(head.encode() + a.astype("<f4").tobytes(order="F"))


def values(path: Path) -> bytes | None:
    if not path.is_file():
        return None
    data = path.read_bytes()
    data = data[data.index(b"\n\n") + 2 :]
    data = gzip.decompress(data) if data[:2] == b"\x1f\x8b" else data
    v = np.frombuffer(data, "<f4").copy()
    v[np.isnan(v)] = np.nan
    return v.tobytes()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--larmorx", required=True, help="the standalone program")
    parser.add_argument("--images", type=int, default=2000)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--jobs", type=int, default=4)
    a = parser.parse_args()
    programs = (
        [str(ants_bin() / "ImageMath")],
        [str(Path(a.larmorx).resolve()), "ants", "ImageMath"],
    )
    env = os.environ | {"ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "1", "LARMORX_UPSTREAM_DEFECTS": "reproduce"}  # fmt: skip

    def one(k: int, folder: Path) -> tuple:
        rng = np.random.default_rng([a.seed, k])
        d = int(rng.choice([2, 3, 4], p=[0.25, 0.35, 0.4]))
        size = rng.choice([1, 2, 3, 4, 6], size=d, p=[0.35, 0.2, 0.2, 0.15, 0.1])
        pool = VALUES[int(rng.choice(len(VALUES), p=[p for _, p in VALUES]))][0]
        image = folder / f"{k}.nrrd"
        write(image, rng.choice(np.array(pool, "f4"), size=size))
        op, *more = OPERATIONS[int(rng.integers(len(OPERATIONS)))].split()
        radius = str(int(rng.integers(3)))
        got = []
        for i, program in enumerate(programs):
            out = folder / f"{k}-{i}.nrrd"
            words = [*program, str(d), str(out), op, str(image), *more, radius]
            status = subprocess.run(words, env=env, capture_output=True, check=False).returncode
            got.append((status, values(out)))
        (theirs, x), (ours, y) = got
        same = x == y and (theirs == 0) == (ours == 0)
        return same, theirs < 0, (op, *more, radius), size.tolist(), pool, theirs, ours

    with (
        tempfile.TemporaryDirectory(prefix="lx-histogram-") as tmp,
        ThreadPoolExecutor(a.jobs) as ex,
    ):
        rows = list(ex.map(lambda k: one(k, Path(tmp)), range(a.images)))
    other = [r for r in rows if not r[0]]
    print(f"{len(rows)} images, {len(other)} differ; ANTs died of {sum(r[1] for r in rows)}")
    print(collections.Counter(r[2][0] for r in other))
    for r in other[:12]:
        print(*r[2:])


if __name__ == "__main__":
    main()
