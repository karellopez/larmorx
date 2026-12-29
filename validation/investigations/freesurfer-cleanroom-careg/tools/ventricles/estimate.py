# SPDX-License-Identifier: Apache-2.0
"""Which prior points FreeSurfer takes for ventricles (`-bigventricles`, specs/freesurfer-mri-ca-register.md §4.14 A.2),
found from the ``v.mgz`` its program writes at the second and third call, when the nodes have moved (relay 49).

    python -P estimate.py <dump folder> <FreeSurfer's v.mgz>

On a head of bytes the ventricles do not grow (FS-20), so ``v.mgz`` is the estimate mapped to the image, eroded once: a rule
is right when every voxel is the same. The dump is what larmorx had at that call, written by ``dump.rs.txt`` (pasted into
``careg/ventricles.rs``'s ``estimate``). Tried: where the prior of a label is read (the node's own prior point, or the
one its place maps to, cut to whole voxels or not), where its class is, and what a label counts that is not listed there.
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from larmorx_validation.parity import freesurfer_mri_ca_register as suite
from scipy import ndimage

VENTRICLES = (4, 43, 5, 44, 14, 15)
GRID = (128,) * 3
SIDE = np.array([128 * 128, 128, 1])


def main() -> None:
    folder = Path(sys.argv[1])
    read = lambda name, kind: np.fromfile(folder / name, kind)  # noqa: E731
    label = read("label.u16", "<u2")
    place, first = (read(n, "<f8").reshape(-1, 3) for n in ("pos.f64", "orig.f64"))
    size = (256,) * 3
    image = read("image.f32", "<f4").reshape(size).transpose(2, 1, 0)
    mapped = read("prior.u32", "<u4").reshape(size).transpose(2, 1, 0)
    start, listed, prior = read("pstart.u32", "<u4").astype(int), read("plabel.u16", "<u2"), read("pvalue.f32", "<f4")  # fmt: skip
    total = read("ptotal.i32", "<i4")
    names = read("names.u16", "<u2")
    means = read("means.f32", "<f4").reshape(len(names), -1)
    nodes = np.flatnonzero(np.isin(label, VENTRICLES))
    number = {int(v): k for k, v in enumerate(names)}
    limit = 45.2
    outside = mapped == 0xFFFFFFFF
    mapped = np.where(outside, 0, mapped)
    grid = np.stack(np.meshgrid(*[np.arange(128.0)] * 3, indexing="ij"), -1).reshape(-1, 3)
    affine = np.linalg.lstsq(np.c_[first, np.ones(len(first))], grid, rcond=None)[0]
    found = suite._compare().read_mgz(Path(sys.argv[2]))[0].squeeze() != 0

    most = int(np.diff(start)[nodes].max())
    own = np.full((len(nodes), most), -1)
    for j in range(most):
        ok = start[nodes + 1] - start[nodes] > j
        own[ok, j] = [number[int(v)] for v in listed[start[nodes[ok]] + j]]

    def priors(points: np.ndarray) -> np.ndarray:
        """The prior of each node's own labels at another prior point, -1 where it is not listed."""
        out = np.full(own.shape, -1.0)
        for i, q in enumerate(points):
            at = {number.get(int(v)): float(w) for v, w in zip(listed[start[q] : start[q + 1]], prior[start[q] : start[q + 1]], strict=True)}  # fmt: skip
            out[i] = [at.get(k, -1.0) if k >= 0 else -1.0 for k in own[i]]
        return out

    value = ndimage.map_coordinates(image, place[nodes].T, order=1)
    p = place[nodes]
    ways = {"cut": np.trunc(p), "as it is": p, "nearest": np.floor(p + 0.5)}
    point = {n: (np.floor(q @ affine[:3] + affine[3] + 0.5).astype(int) @ SIDE) for n, q in ways.items()}  # fmt: skip
    point["the node's own"] = nodes
    half = lambda q: ((q // 16384 // 2) * 64 + (q // 128 % 128) // 2) * 64 + (q % 128) // 2  # noqa: E731

    def others(answer: np.ndarray) -> int:
        volume = np.zeros(len(label), int)
        volume[nodes] = np.where(value <= limit, answer, 0)
        taken = np.zeros(GRID, bool)
        for v in (4, 43, 5, 44):
            pieces, n = ndimage.label(volume.reshape(GRID) == v)
            if n:
                taken |= pieces == np.argmax(np.bincount(pieces.ravel())[1:]) + 1
        dark = taken.ravel()[mapped] & ~outside & (image <= limit)
        eroded = ndimage.binary_erosion(dark, np.ones((3, 3, 3), bool))
        return int((eroded != found).sum())

    print("voxels of FreeSurfer's", int(found.sum()))
    for where in point:
        here = priors(point[where])
        for at in point:
            mean = means[own, half(point[at])[:, None]]
            density = np.exp(-((value[:, None] - mean) ** 2) / 50) / np.sqrt(50 * np.pi)
            for said, absent in (("0", 0.0), ("0.1 / t, a density", None), ("0.1 / t", 0.1), ("0.01 / t", 0.01)):  # fmt: skip
                few = 0.1 * density if absent is None else absent
                score = np.where(here >= 0, here * density, few / total[point[where]][:, None])
                best = names[own[np.arange(len(nodes)), np.where(own < 0, -1, score).argmax(1)]]
                print(f"{others(best):6d} other voxels: the prior at {where}, the class at {at}, a label not listed there: {said}")  # fmt: skip


if __name__ == "__main__":
    main()
