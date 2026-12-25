# SPDX-License-Identifier: Apache-2.0
"""``mri_label2label --label-cortex`` written once more from ``specs/mri_label2label.md`` §6.2 and §7.1 alone, beside
FreeSurfer 8.2.0's official program on made heads.

Closed to the clean room of ``mri_label2label`` (its author has read FreeSurfer's source).

    scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-label-cortex-spec-check/check.py [--heads 40]

A made head: a ball or an egg with bumps (2,562 or 642 vertices), its cortex and white matter by distance from the surface, and
blobs of the other labels near it. The surface has no geometry of its own, the segmentation's, or another one (moved, or
with other axes): the vertex's own voxel follows the surface's geometry, the samples along the normal the segmentation's.
"""

from __future__ import annotations

import argparse
import struct
import sys
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.freesurfer.blackbox import Case, Probe  # noqa: E402
from larmorx_validation.parity.freesurfer_inflate import sphere  # noqa: E402

LIA = np.array([[-1.0, 0, 0], [0, 0, 1], [0, -1, 0]])
WHITE = {2, 41, 186, 187, 251, 252, 253, 254, 255, 28, 60, 7, 46}
WALL = {4, 43, 5, 44, 14, 11, 50, 251, 252, 253, 254, 255, 13, 52, 10, 49, 16, 28, 60}


def tkregister(shape, size) -> np.ndarray:
    m = np.eye(4)
    m[:3, :3] = LIA * np.array(size)
    m[:3, 3] = -m[:3, :3] @ (np.array(shape) / 2)
    return m


def scanner(shape, size, axes, centre) -> np.ndarray:
    m = np.eye(4)
    m[:3, :3] = np.array(axes) * np.array(size)
    m[:3, 3] = np.array(centre) - m[:3, :3] @ (np.array(shape) / 2)
    return m


def nint(x):
    return np.trunc(np.asarray(x) + np.where(np.asarray(x) >= 0, 0.5, -0.5)).astype(int)


def model(
    at, faces, own, seg, size, to_ras, keep: int, nucleus: int = 0
) -> tuple[list[str], np.ndarray | None]:
    """The lines on standard output and the label's vertices (``None``: no label). ``own``: the surface's geometry as
    (shape, size, axes, centre), or ``None``."""
    n, seg = len(at), seg.astype(float).copy()
    out = [
        f" Generating cortex label... RemoveHipAmgy={keep}",
        f" NucAccIsMedialWall={nucleus}",
        " mris->useRealRAS=0",
    ]
    for lateral in (4, 43):
        where = np.nonzero(np.trunc(seg) == lateral)[2]
        if len(where):
            low = where.min() + (where.max() - where.min() + 1) - 4
            part = seg[:, :, max(low, 0) : where.max() + 1]
            part[np.trunc(part) == lateral] = 0
    # normals (each corner's unit face normal, summed) and vertex areas
    p = at.astype("float32").astype(float)
    cross = np.cross(p[faces[:, 1]] - p[faces[:, 0]], p[faces[:, 2]] - p[faces[:, 0]])
    long = np.linalg.norm(cross, axis=1, keepdims=True)
    normal, area = np.zeros((n, 3)), np.zeros(n)
    for c in range(3):
        np.add.at(normal, faces[:, c], cross / long)
        np.add.at(area, faces[:, c], long[:, 0] / 6)
    normal /= np.linalg.norm(normal, axis=1, keepdims=True)
    near: list[set[int]] = [set() for _ in range(n)]
    for a, b, c in faces.tolist():
        near[a] |= {b, c}
        near[b] |= {a, c}
        near[c] |= {a, b}
    # the two maps to the segmentation's voxels
    shape = np.array(seg.shape)
    tk = np.linalg.inv(tkregister(shape, size))
    if own is None:
        vertex = tk
    else:
        vertex = np.linalg.inv(to_ras) @ scanner(*own) @ np.linalg.inv(tkregister(own[0], own[1]))

    def place(m, x):
        return x @ m[:3, :3].T + m[:3, 3]

    def sample(x) -> int:
        v = place(tk, x)
        inside = np.all((v >= 0) & (v <= shape - 1)) or np.all(
            (np.rint(v) >= 0) & (np.rint(v) < shape)
        )
        return int(nint(seg[tuple(np.clip(nint(v), 0, shape - 1))])) if inside else 0

    def window(c, half) -> np.ndarray:
        i = [np.clip(np.arange(c[k] - half, c[k] + half + 1), 0, shape[k] - 1) for k in range(3)]
        return nint(seg[np.ix_(*i)])

    mark, lesion = np.ones(n, int), np.zeros(n, bool)
    for v in range(n):
        base = 0
        for d in (0.0, 0.5, 1.0, 1.5, 2.0):
            label = sample(p[v] + d * normal[v])
            base = label if d == 0 else base
            if (label in WALL or (not keep and label in {17, 53, 18, 54}) or (nucleus and label in {26, 58})
                    or (label in WHITE and base in WHITE and label != base)):  # fmt: skip
                mark[v] = 0
            if label in {25, 57}:
                mark[v], lesion[v] = 0, True
        mine = place(vertex, p[v])
        around = window(nint(mine), 2)
        left, right = int((around == 10).sum()), int((around == 49).sum())
        if left and left >= right:
            mark[v] = 0 if (around == 4).any() else mark[v]
        elif right and right >= left:
            mark[v] = 0 if (around == 43).any() else mark[v]
        up = [sample(p[v] + np.array([0, 0, k / 2])) in {12, 51} for k in range(21)]
        if any(up[:3]) and sum(up) / 21 > 0.5:
            mark[v] = 0
        if mark[v] and not np.isin(window(np.trunc(mine).astype(int), 5), (3, 42)).any():
            mark[v] = 0

    def pieces(m) -> list[list[int]]:
        left, found = m.astype(bool).copy(), []
        for v in range(n):
            if not left[v]:
                continue
            left[v], group = False, [v]
            for u in group:
                for w in near[u]:
                    if left[w]:
                        left[w] = False
                        group.append(w)
            found.append(group)
        return found

    def grown(m, most: bool):
        return np.array([(max if most else min)(m[v], *(m[w] for w in near[v])) for v in range(n)])

    mark = grown(grown(1 - mark, True), False)
    groups = pieces(mark)
    out.append(f"{len(groups)} non-cortical segments detected")
    least = max((len(g) for g in groups), default=-1)
    out.append(f"only using segment with {least} vertices")
    for k, g in enumerate(groups):
        if len(g) < least:
            out.append(f"erasing segment {k} (vno[0] = {g[0]})")
            for v in g:
                mark[v] = mark[v] if lesion[v] else 0
    mark = 1 - mark
    if not mark.any():
        return out, None
    for _ in range(4):
        mark = np.array([mark[v] and all(mark[w] for w in near[v]) for v in range(n)], int)
    for _ in range(4):
        mark = grown(mark, True)
    listed = [g for g in pieces(mark) if area[g].sum() >= 1]
    if not listed:
        return out, None
    best = max(range(len(listed)), key=lambda k: (len(listed[k]), -k))
    for k, g in enumerate(listed):
        if k != best:
            mark[g] = 0
    return out, np.nonzero(mark)[0]


def made(seed: int):
    g = np.random.default_rng(seed)
    unit, faces = sphere(4 if g.random() < 0.7 else 3)
    bumps = 1 + sum(
        g.uniform(-0.06, 0.06) * np.cos(g.uniform(1, 4) * (unit @ d)) for d in g.normal(size=(4, 3))
    )
    radius = g.uniform(26, 38) * np.array([1, *g.uniform(0.75, 1.0, 2)])
    at = (unit * bumps[:, None] * radius + g.uniform(-3, 3, 3)).astype("float32")
    size = [(1.0,) * 3, (1.0,) * 3, (1.2, 1.2, 1.2), (1.0, 1.5, 0.8)][g.integers(4)]
    shape = tuple(
        int(np.ceil(k / s))
        for k, s in zip(g.integers([84, 84, 84], [100, 100, 100]), size, strict=True)
    )
    axes, centre = (
        [LIA, np.eye(3), np.array([[0, 0, 1.0], [-1, 0, 0], [0, -1, 0]])][g.integers(3)],
        g.uniform(-20, 20, 3).round(2),
    )
    to_ras = scanner(shape, size, axes, centre)
    kind = int(g.integers(4))
    own = None if kind == 0 else (shape, size, axes, centre) if kind == 1 else (shape, size, axes, centre + g.integers(-4, 5, 3)) if (
        kind == 2) else ((64, 70, 66), (1.0,) * 3, LIA, centre + g.uniform(-3, 3, 3).round(2))  # fmt: skip
    # labels by the distance from the surface (its nearest vertex's radius), in tkregister millimetres
    grid = (
        np.stack(np.meshgrid(*[np.arange(k) for k in shape], indexing="ij"), -1)
        @ tkregister(shape, size)[:3, :3].T
    )
    grid = grid + tkregister(shape, size)[:3, 3]
    from scipy.spatial import cKDTree

    middle = at.mean(0)
    q = grid - middle
    r = np.linalg.norm(q, axis=-1)
    _, i = cKDTree(at - middle).query(
        (q / np.maximum(r, 1e-6)[..., None] * np.linalg.norm(at - middle, axis=1).mean()).reshape(
            -1, 3
        )
    )
    depth = r - np.linalg.norm(at - middle, axis=1)[i].reshape(shape)
    side = q[..., 0] < 0
    seg = np.where(
        depth < 0, np.where(side, 2, 41), np.where(depth < 3, np.where(side, 3, 42), 0)
    ).astype("int32")
    for _ in range(int(g.integers(3, 9))):
        v = at[g.integers(len(at))] + g.uniform(-2, 6) * (d := g.normal(size=3)) / np.linalg.norm(d)
        blob = np.linalg.norm((grid - v) / g.uniform(0.7, 1.6, 3), axis=-1) < g.uniform(2, 9)
        left, right = [(4, 43), (10, 49), (12, 51), (25, 57), (17, 53), (18, 54), (26, 58), (0, 0), (14, 251), (28, 60), (5, 44), (77, 77),
                       (11, 13)][g.integers(13)]  # fmt: skip
        seg[blob] = np.where(side[blob], left, right)
    if g.random() < 0.6:  # a ventricle and a thalamus side by side over a patch of the surface
        v = at[g.integers(len(at))]
        near, half = np.linalg.norm(grid - v, axis=-1) < g.uniform(5, 11), g.normal(size=3)
        up = (grid - v) @ half > 0
        seg[near & up], seg[near & ~up] = (4, 10) if g.random() < 0.5 else (43, 49)
    return at, faces, own, seg, size, to_ras, int(g.integers(2))


def written(at, faces, own) -> bytes:
    b = (
        b"\xff\xff\xfecreated by nobody\n\n"
        + struct.pack(">ii", len(at), len(faces))
        + at.astype(">f4").tobytes()
        + faces.astype(">i4").tobytes()
    )
    if own is None:
        return b
    shape, size, axes, centre = own
    vector = lambda w: " ".join(f"{x:.15e}" for x in w)  # noqa: E731
    lines = ["valid = 1  # volume info valid", "filename = made.mgz", "volume = {} {} {}".format(*shape), f"voxelsize = {vector(size)}",
             *(f"{k}ras   = {vector(np.array(axes)[:, i])}" for i, k in enumerate("xyz")), f"cras   = {vector(centre)}"]  # fmt: skip
    return b + struct.pack(">iii", 2, 0, 20) + "".join(f"{x}\n" for x in lines).encode()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--heads", type=int, default=40)
    ap.add_argument("--first", type=int, default=1)
    a = ap.parse_args()
    ws, bad = blackbox.workspace(), 0
    with tempfile.TemporaryDirectory(prefix="cortex-") as folder:
        root, inputs = Path(folder), Path(folder) / "inputs"
        inputs.mkdir()
        for seed in range(a.first, a.first + a.heads):
            at, faces, own, seg, size, to_ras, keep = made(seed)
            (inputs / "lh.white").write_bytes(written(at, faces, own))
            nb.save(nb.MGHImage(seg, to_ras), str(inputs / "aseg.mgz"))
            case = Case(
                "cortex", ["--label-cortex", "lh.white", "aseg.mgz", str(keep), "out.label"]
            )
            r = blackbox.run_side(
                Probe("mri_label2label", lambda *_: [], {}), case, None, inputs, root, ws, 600
            )
            lines, label = model(at, faces, own, seg, size, to_ras, keep)
            theirs = (
                np.loadtxt(r[4]["out.label"], skiprows=2, ndmin=2)[:, 0].astype(int)
                if "out.label" in r[4]
                else None
            )
            same = [x for x in r[1].splitlines() if x.strip()] == [
                x for x in lines if x.strip()
            ] or (r[0] == 139 and label is None)
            equal = (theirs is None and label is None) or (
                theirs is not None and label is not None and np.array_equal(theirs, label)
            )
            bad += not (same and equal)
            print(f"{seed:4d} {len(at)} vertices, own geometry {'no' if own is None else 'yes'}, keep {keep}: status {r[0]}, "
                  f"{'-' if theirs is None else len(theirs)} vertices; {'equal' if same and equal else 'DIFFERS'}"
                  + ("" if same and equal else f" (lines {same}, label {'-' if label is None or theirs is None else len(np.setxor1d(theirs, label))})"),
                  flush=True)  # fmt: skip
    print(f"{a.heads} heads, {bad} differ")
    return bool(bad)


if __name__ == "__main__":
    raise SystemExit(main())
