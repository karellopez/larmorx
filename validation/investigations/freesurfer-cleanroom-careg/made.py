# SPDX-License-Identifier: Apache-2.0
"""What ``small.py`` makes besides mri_ca_label's small files: an earlier morph with a squeezed place (`-uncompress`),
and an atlas with ventricles, temporal horns and caudates with heads whose ventricles are larger (`-bigventricles`).
Plain arithmetic and seeded numbers."""

from __future__ import annotations

import gzip
import struct
from functools import cache
from types import ModuleType

import numpy as np

#: The mean value of each label in the atlas and in the heads.
MEAN = {
    0: 2.0,
    2: 110.0,
    41: 110.0,
    4: 30.0,
    43: 30.0,
    5: 32.0,
    44: 32.0,
    11: 75.0,
    50: 75.0,
    14: 28.0,
}
SIDES = ((1, (4, 5, 11)), (-1, (43, 44, 50)))
BESIDE = ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))


def anatomy(n: int, larger: float = 0.0) -> np.ndarray:
    """The labels on a grid of n^3 over 64 mm (left: large x), the ventricles larger by so many mm."""
    g = np.stack(np.meshgrid(*[np.arange(n) * (64 / n)] * 3, indexing="ij"), -1)
    labels = np.zeros((n,) * 3, int)

    def ball(centre: tuple[float, ...], radii: tuple[float, ...]) -> np.ndarray:
        return (((g - np.array(centre)) / np.array(radii)) ** 2).sum(-1) <= 1

    left = g[..., 0] >= 32
    labels[ball((32, 32, 32), (25, 25, 25))] = 41
    labels[(labels == 41) & left] = 2
    half = larger / 2
    for side, (ventricle, horn, caudate) in SIDES:
        labels[ball((32 + side * 13, 29, 32), (4.5, 8, 5))] = caudate
        labels[ball((32 + side * 13, 42, 28), (3 + half, 4 + half, 3 + half))] = horn
        lateral = ball((32 + side * 6, 32, 32), (4 + larger, 11 + larger, 6 + larger))
        labels[lateral & (left == (side > 0))] = ventricle
    labels[ball((32, 36, 26), (2, 3, 3))] = 14
    return labels


#: What a rare tissue of the ventricles (the choroid plexus) has for a mean.
RARE = {31: 45.0, 63: 45.0}


@cache
def atlas(rare: bool = False) -> bytes:
    """An atlas of 32^3 prior points and 16^3 points of classes: each prior point its label and its neighbours'.
    ``rare``: the lower half of the ventricles holds the choroid plexus too, in so few subjects at most points that
    no class of it was trained there."""
    labels = anatomy(32)
    mean = MEAN | RARE
    priors: dict[tuple, list] = {}
    classes: dict[tuple, set] = {}
    for i in np.ndindex(32, 32, 32):
        count: dict[int, int] = {int(labels[i]): 3}
        for d in BESIDE:
            q = int(labels[tuple(np.clip(np.array(i) + d, 0, 31))])
            count[q] = count.get(q, 0) + 1
        priors[i] = [(k, n / 9) for k, n in sorted(count.items())]
        if rare and labels[i] in (4, 43) and i[1] >= 14:
            few = 0.2 if (i[0] + i[1] + i[2]) % 7 == 0 else 0.002
            own = {4: 31, 43: 63}[int(labels[i])]
            priors[i] = sorted([(k, p * (1 - few)) for k, p in priors[i]] + [(own, few)])
            count[own] = 1
        classes.setdefault(tuple(v // 2 for v in i), set()).update(count)
    out = [struct.pack(">fff3i3i2i", 5.0, 2.0, 4.0, 32, 32, 32, 16, 16, 16, 1, 1)]
    for x, y, z in np.ndindex(16, 16, 16):
        own = sorted(classes[x, y, z])
        out.append(struct.pack(">2i", len(own), 100))
        for k in own:
            out.append(struct.pack(">iff", k, mean[k] + ((x * 7 + y * 3 + z * 5) % 5) * 0.5, 16.0 + (x + y + z) % 3))  # fmt: skip
    for i in np.ndindex(32, 32, 32):
        out.append(struct.pack(">2i", len(priors[i]), 100))
        out += [struct.pack(">if", *k) for k in priors[i]]
    out.append(struct.pack(">5i", 0xAB2C, 2, 1, 0, 3))
    out.append(struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0))
    out.append(struct.pack(">3i3f", 64, 64, 64, 1, 1, 1))
    return b"".join(out)


def head(small: ModuleType, larger: float, whole: bool) -> bytes:
    """A head of 64^3 voxels, bytes (`whole`) or floats, whose ventricles are `larger` by so many mm."""
    labels = anatomy(64, larger)
    v = np.vectorize(MEAN.get)(labels) + np.random.default_rng(1).normal(0, 3, labels.shape) * (
        labels > 0
    )
    v = np.clip(v, 0, 255)
    return small.volume_bytes(np.rint(v) if whole else v, 0 if whole else 3)


def squeezed(small: ModuleType, share: float = 0.9) -> bytes:
    """The small earlier morph with a ball of nodes drawn towards its middle by so much of their way."""
    raw = bytearray(gzip.decompress(small.data_of("h.m3z")))
    node = np.dtype([("orig", ">f4", 3), ("pos", ">f4", 3), ("node", ">i4", 3)])
    nodes = np.frombuffer(raw, node, 32**3, 24).copy().reshape(32, 32, 32)
    middle = (14, 16, 16)
    i = np.stack(np.meshgrid(*[np.arange(32)] * 3, indexing="ij"), -1)
    far = np.sqrt(((i - np.array(middle)) ** 2).sum(-1))
    w = np.clip((6 - far) / 6, 0, 1)[..., None] * share
    nodes["pos"] = nodes["pos"] * (1 - w) + nodes["pos"][middle] * w
    raw[24 : 24 + nodes.nbytes] = nodes.tobytes()
    return gzip.compress(bytes(raw), mtime=0)
