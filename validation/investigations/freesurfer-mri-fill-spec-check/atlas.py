# SPDX-License-Identifier: Apache-2.0
"""`mri_fill -atlas`, written from the text of `specs/mri_fill.md` §4.4a and compared with the files FreeSurfer's program leaves.

Closed to the clean room (README.md): the text's own writer wrote it.

    atlas.py <folder> <atlas> <fill without -atlas> <fill with it> <left limit> <right limit> <left seed x,y,z> <right seed x,y,z>

``folder`` holds what the program wrote (``left_ventricle_p_fill.mgz``, ``right_ventricle_p_fill.mgz``, ``right_ventricle.mgz``) and ``T1.mgz``.
"""

from __future__ import annotations

import struct
import sys
from pathlib import Path

import nibabel as nib
import numpy as np
from scipy import ndimage

F = np.float32
CUBE = np.ones((3, 3, 3), bool)


def load(path: Path) -> np.ndarray:
    return np.asarray(nib.load(str(path)).dataobj)


def morph(path: Path) -> tuple[np.ndarray, np.float32]:
    b = path.read_bytes()
    magic, _version, w, h, d, spacing = struct.unpack(">I4if", b[:24])
    assert magic == 0xABCDEF42
    return np.frombuffer(b, ">f4", offset=24 + 256).reshape(w, h, d, 3).astype(F), F(spacing)


def through(nodes: np.ndarray, spacing: np.float32, shape: tuple[int, ...]) -> list[np.ndarray]:
    """Where each voxel of the head lies in the atlas (voxels of 1 mm)."""
    at, less, more, gone, left = [], [], [], [], []
    for axis, n in enumerate(shape):
        c = np.arange(n, dtype=F) / spacing
        e = nodes.shape[axis]
        c = np.where(c >= e, F(e) - F(1), c).astype(F)
        m = c.astype(int)
        at.append(c)
        less.append(m)
        more.append(np.minimum(e - 1, m + 1))
        gone.append((c - m.astype(F)).astype(F))
        left.append((F(1) - gone[-1]).astype(F))
    out = []
    for k in range(3):
        total = np.zeros(shape, F)
        for corner in np.ndindex(2, 2, 2):
            w = [(gone if c else left)[a] for a, c in enumerate(corner)]
            i = [(more if c else less)[a] for a, c in enumerate(corner)]
            weight = (w[0][:, None, None] * w[1][None, :, None]) * w[2][None, None, :]
            total = total + weight * nodes[..., k][np.ix_(*i)]
        assert total.dtype == F
        out.append(total)
    return out


def sample(volume: np.ndarray, at: list[np.ndarray]) -> np.ndarray:
    """A byte volume at the points, straight lines between voxels, cut to a byte; 0 outside."""
    shape = volume.shape
    inside = (at[0] > -1) & (at[1] > -1) & (at[2] > 0)
    for c, n in zip(at, shape, strict=True):
        inside &= (c < n) & (np.rint(c.astype(float)) >= 0) & (np.rint(c.astype(float)) < n)
    m, p, g, r = [], [], [], []
    for c, n in zip(at, shape, strict=True):
        c = np.clip(np.where(inside, c, 0).astype(float), 0, None)
        i = np.minimum(c.astype(int), n - 1)
        m.append(i)
        p.append(np.minimum(n - 1, i + 1))
        g.append(c - i)
        r.append(1.0 - g[-1])
    total = np.zeros(shape)
    for corner in np.ndindex(2, 2, 2):
        w = [(g if c else r)[a] for a, c in enumerate(corner)]
        i = [(p if c else m)[a] for a, c in enumerate(corner)]
        total = total + w[0] * w[1] * w[2] * volume[tuple(i)].astype(float)
    return np.where(inside, total, 0).astype(np.uint8)


def likelihood(t1: np.ndarray, mean: np.ndarray, spread: np.ndarray) -> np.ndarray:
    v, m, s = (a.astype(F) for a in (t1, mean, spread))
    s = np.where(s == 0, F(1), s)
    n = (1.0 / (s.astype(float) * np.sqrt(2.0 * np.pi))).astype(F)
    x = -((v - m) * (v - m)) / (F(2) * (s * s))
    assert x.dtype == F
    return (n.astype(float) * np.exp(x.astype(float))).astype(F) * F(100)


def probability(prior: np.ndarray, on: np.ndarray, off: np.ndarray) -> np.ndarray:
    q = prior.astype(F) / F(100)
    a = (on / F(100)) * q
    b = (off / F(100)) * (F(1) - q)
    with np.errstate(invalid="ignore"):
        p = a / (a + b)
    assert p.dtype == F
    return np.where(np.isnan(p), 0, np.trunc((p * F(100)).astype(float) + 0.5)).astype(int).astype(np.uint8)  # fmt: skip


def ventricle(p: np.ndarray, t1: np.ndarray, value: int, low: int, high: int, said: list[str]):  # type: ignore[no-untyped-def]
    v = np.where(p >= 90, value, 0).astype(np.uint8)
    first, atlas, more, filled, start = None, int((v != 0).sum()), 0, 0, True
    dark = t1 < 50
    box: list[int] = []
    while True:
        new_box = not filled
        if new_box:
            w = np.argwhere(v == value)
            lo, hi = (w.min(0), w.max(0)) if len(w) else (np.array(v.shape), np.zeros(3, int))
            box = [*map(int, lo), *map(int, hi)]
        box[0], box[3] = max(box[0], low), min(box[3], high)
        if start:
            start = False
            cut = v[box[0] : box[3] + 1, box[1] : box[4] + 1, box[2] : box[5] + 1]
            keep = np.zeros(cut.shape, bool)
            keep[11:-11, 11:-11, 11:-11] = True
            cut[(cut == value) & ~keep] = 0
            box = [b + (10 if i < 3 else -10) for i, b in enumerate(box)]
            first = v.copy()
        said.append(f"ventricle bounding box [{box[0]}, {box[1]}, {box[2]}] --> [{box[3]}, {box[4]}, {box[5]}]")  # fmt: skip
        filled = 0
        for z in range(box[2], box[5] + 1):
            for y in range(box[1], box[4] + 1):
                for x in range(box[0], box[3] + 1):
                    if v[x, y, z] != value:
                        continue
                    at = tuple(slice(max(c - 1, 0), c + 2) for c in (x, y, z))
                    take = dark[at] & (v[at] != value)
                    filled += int(take.sum())
                    v[at][take] = value
        said.append(f"{filled} ventricular voxels filled")
        more += filled
        if atlas + more > 20000 or (new_box and not filled):
            break
    said.append(f"{atlas + more:5d} ventricular voxels, {atlas:5d} from atlas {more:5d} from fill.")
    return first, v


def grown(fill: np.ndarray, value: int, seed: tuple[int, ...]) -> np.ndarray:
    """What the seed reaches through the value's voxels, 26 neighbours."""
    parts, _n = ndimage.label(fill == value, CUBE)
    near = tuple(slice(max(c - 1, 0), c + 2) for c in seed)
    out = np.isin(parts, [i for i in np.unique(parts[near]) if i])
    out[seed] = True
    return out


def main() -> int:
    folder, atlas, without, given = (Path(a) for a in sys.argv[1:5])
    low, high = int(sys.argv[5]), int(sys.argv[6])
    seeds = [tuple(int(v) for v in s.split(",")) for s in sys.argv[7:9]]
    t1, fill = load(folder / "T1.mgz"), load(without).copy()
    nodes, spacing = morph(Path(f"{atlas}.m3d"))
    at = through(nodes, spacing, t1.shape)
    said: list[str] = []
    bad = 0
    last = fill.shape[0] - 1
    for side, value, lo, hi in (("left", 255, low, last), ("right", 127, 0, high)):
        frames = load(Path(f"{atlas}_{side}_ventricle.mgz"))
        f = [sample(frames[..., k], at) for k in range(5)]
        p = probability(f[0], likelihood(t1, f[1], f[2]), likelihood(t1, f[3], f[4]))
        first, v = ventricle(p, t1, value, lo, hi, said)
        checks = [(f"{side}_ventricle_p_fill.mgz", first)]
        if side == "right":
            checks.append(("right_ventricle.mgz", v))
        for name, mine in checks:
            n = int((mine != load(folder / name)).sum())
            bad += n
            print(f"{name}: {int((mine > 0).sum())} voxels, {n} differ")
        wide = ndimage.maximum_filter(v, size=5, mode="constant")
        fill = np.maximum(fill, wide)
    on = np.zeros(fill.shape, np.uint8)
    for value, seed in zip((255, 127), seeds, strict=True):
        on[grown(fill, value, seed)] = value
    # the background: the box of the voxels that are on, its faces and what lies outside; then what these reach
    w = np.argwhere(fill > 0)
    lo, hi = w.min(0), w.max(0)
    back = np.ones(fill.shape, bool)
    back[tuple(slice(a + 1, b) for a, b in zip(lo, hi, strict=True))] = False
    inner = tuple(slice(a, b + 1) for a, b in zip(lo, hi, strict=True))
    empty, seen = fill == 0, back.copy()
    while True:
        wider = ndimage.binary_dilation(back, CUBE)
        add = np.zeros_like(back)
        add[inner] = wider[inner] & empty[inner] & ~back[inner]
        if not add.any():
            break
        back |= add
    del seen
    fill = np.where(on > 0, on, fill)
    off = (on == 0) & (fill > 0)
    fill[off] = 0
    back |= off
    fill[back] = 0
    holes = 0
    for z, y, x in np.argwhere(((fill == 0) & ~back).transpose(2, 1, 0)):
        holes += 1
        for half in range(1, 5):
            near = fill[tuple(slice(max(c - half, 0), c + half + 1) for c in (x, y, z))].ravel()
            count = np.bincount(near[near > 5], minlength=256)
            if count.any():
                fill[x, y, z] = int(count.argmax())
                break
    n = int((fill != load(given)).sum())
    print(f"the fill: {int((fill > 0).sum())} voxels, {holes} holes, {n} differ")
    bad += n
    told = [x for x in (folder / "err.txt").read_text().splitlines() if "ventric" in x and "atlas " not in x.split("from")[0] and "filling" not in x]  # fmt: skip
    mine = [x for x in said]
    print(f"{len(mine)} lines, {'equal' if mine == told else 'they differ'}")
    return bad != 0 or mine != told


if __name__ == "__main__":
    sys.exit(main())
