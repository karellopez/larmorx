# SPDX-License-Identifier: Apache-2.0
"""`mri_ca_register -bigventricles`: where the ventricles are (specs/freesurfer-mri-ca-register.md §4.14, A) by a small program from the
text, beside the official program on made images: every `<n> added` and every voxel of `v.mgz`."""

import re
import sys
from pathlib import Path

import numpy as np
from scipy import ndimage as nd

sys.path.insert(0, str(Path(__file__).resolve().parent))  # `python -P` leaves it out
from shared import trials as t

MEAN = {2: 110.0, 41: 110.0, 4: 30.0, 43: 30.0, 11: 80.0, 50: 80.0}
VARIANCE = {2: 25.0, 41: 25.0, 4: 36.0, 43: 36.0, 11: 49.0, 50: 49.0}
VENTRICLES = (4, 43, 5, 44, 14, 15)


def labels(n: int, step: float, more: float = 0.0) -> np.ndarray:
    """Two ventricles, two caudates beside them, white matter elsewhere; ``more``: the ventricles' radius larger by so many mm."""
    i = np.stack(np.meshgrid(*[np.arange(n) * step] * 3, indexing="ij"), -1)
    out = np.where(i[..., 0] >= 32, 41, 2)
    for label, middle, r in (
        (11, (22, 18, 32), 5),
        (50, (42, 18, 32), 5),
        (4, (22, 32, 32), 7 + more),
        (43, (42, 32, 32), 7 + more),
    ):
        out[((i - np.array(middle)) ** 2).sum(-1) <= r * r] = label
    return out


PRIORS = labels(32, 2.0)


def around(step: int, x: int, y: int, z: int) -> np.ndarray:
    return PRIORS[tuple(slice(max(0, step * k - 1), step * k + step + 1) for k in (x, y, z))]


def priors(x: int, y: int, z: int) -> list[tuple[int, float]]:
    u, n = np.unique(around(1, x, y, z), return_counts=True)
    return [(int(a), float(b) / n.sum()) for a, b in zip(u, n, strict=True)]


def classes(x: int, y: int, z: int) -> list[tuple[int, float, float]]:
    return [(int(a), MEAN[int(a)], VARIANCE[int(a)]) for a in np.unique(around(2, x, y, z))]


def density(label: int, v: float) -> float:
    return float(
        np.exp(-0.5 * (v - MEAN[label]) ** 2 / VARIANCE[label])
        / np.sqrt(2 * np.pi * VARIANCE[label])
    )


def grown(x: np.ndarray, image: np.ndarray, half: int, limit: int) -> tuple[np.ndarray, list[int]]:
    added: list[int] = []

    def once(x: np.ndarray, w: int) -> np.ndarray:
        rim = nd.binary_dilation(x, np.ones((3, 3, 3))) & ~x
        new = rim & (
            nd.maximum_filter(image, size=2 * ((w - 1) // 2) + 1, mode="nearest").astype(int)
            < limit
        )
        added.append(int(new.sum()))
        return x | new

    x = once(x, 2 * half + 1)
    while added[-1]:
        x = once(x, 2 * half + 1)
    for w in range(2 * half, 0, -1):
        x = once(x, w)
    return x, added


def estimate(image: np.ndarray, first: float, then: float) -> tuple[np.ndarray, list[int]]:
    parts = {k: np.zeros((32, 32, 32), bool) for k in (4, 43, 5, 44)}
    for i in np.ndindex(32, 32, 32):
        p = dict(priors(*i))
        v = image[2 * i[0], 2 * i[1], 2 * i[2]]
        if max(p, key=lambda k: p[k]) in VENTRICLES and v <= first:
            best = max(p, key=lambda k: p[k] * density(k, v))
            if best in parts:
                parts[best][i] = True
    atlas = np.zeros((32, 32, 32), bool)
    for x in parts.values():
        piece, n = nd.label(x)
        if n:
            atlas |= piece == 1 + np.argmax(nd.sum(x, piece, range(1, n + 1)))
    near = np.minimum((np.arange(64) + 1) // 2, 31)  # the nearest prior point, halves up
    x = atlas[np.ix_(near, near, near)] & (image <= first)
    x = nd.minimum_filter(x.astype(int), size=3, mode="nearest") > 0
    x, a = grown(x, image, 3, int(then))
    x, b = grown(x, image, 4, int(then))
    return x, a + b


def main() -> None:
    atlas = t.mkgca(classes, priors)
    for kind, more, seed in ((3, 3, 1), (0, 3, 2), (3, 0, 3), (3, 5, 4)):
        image = (
            np.vectorize(MEAN.get)(labels(64, 1.0, more))
            + np.random.default_rng(seed).normal(size=(64, 64, 64)) * 3
        )
        image = (
            np.round(np.clip(image, 1, 250))
            if kind == 0
            else np.clip(image, 1, 250).astype(np.float32)
        )
        made = {"i.mgh": t.small.label_small.volume_bytes(image, kind), "m.gca": atlas}
        r = t.run("-levels 1 -N 0 -LABEL 0 -bigventricles i.mgh m.gca o.m3z", made)
        added = [int(x) for x in re.findall(r"^pass \d+ complete, (\d+) added", r["output"], re.M)]
        first = float(re.search(r"using threshold ([0-9.]+) from atlas", r["output"])[1])
        then = float(re.search(r"(?:new thresh at|set threshold) ([-0-9.]+)", r["output"])[1])
        x, mine = estimate(image.astype(float), first, then)
        off = int(((np.asarray(r["v.mgz"]).squeeze() > 0) != x).sum())
        print(
            f"{'bytes' if kind == 0 else 'floats'}, {more} mm larger: {x.sum()} voxels, {off} otherwise; the passes {'the same' if mine == added[: len(mine)] else 'NOT the same'} ({mine})"
        )


if __name__ == "__main__":
    main()
