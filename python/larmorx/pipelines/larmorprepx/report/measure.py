# SPDX-License-Identifier: Apache-2.0
"""The numbers of the report, each computed from the derivatives alone.

They are the same for larmorprepx's output and fMRIPrep's, so what the recorded fMRIPrep runs gave (``data/report_limits.json``)
stands beside a participant's. Three of them answer *is it in the right place* without a second image to compare with: they
look whether a better place lies nearby.

- :func:`better_place`: a run on the T1w. The step from white to grey matter, across the T1w's own boundary of them, is moved about until it is
  clearest in the run's image; how far that is from where the pipeline put the run (mm).
- :func:`shifts`: the T1w on the template, part by part: how far each part would have to move to fit best (mm).
- :func:`overlap`: the brain mask in the template's space and the template's own (Dice).
"""

from __future__ import annotations

import csv
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import numpy as np

from larmorx.pipelines.larmorprepx.report.grids import (
    Grid,
    apply,
    blurred,
    centres,
    sample,
    shrunk,
)

__all__ = [
    "Boundary", "Place", "better_place", "boundary", "contrast", "correction", "cost", "coverage", "motion", "noise", "overlap", "read_table",
    "shifts", "steadiness", "tissues",
]  # fmt: skip


def read_table(path: Path) -> dict[str, np.ndarray]:
    """A table of confounds: a column's values by its name (``n/a``: not a number)."""
    with open(path, encoding="utf-8", newline="") as f:
        rows = list(csv.reader(f, delimiter="\t"))
    head, body = rows[0], rows[1:]
    values = np.array([[float("nan") if v in ("n/a", "") else float(v) for v in row] for row in body], np.float64)  # fmt: skip
    return {name: values[:, i] for i, name in enumerate(head)} if len(body) else {n: np.empty(0) for n in head}  # fmt: skip


def overlap(a: np.ndarray, b: np.ndarray) -> float:
    """Dice: twice what two masks share, over the sum of them."""
    x, y = np.asarray(a) > 0, np.asarray(b) > 0
    return 2 * float((x & y).sum()) / max(float(x.sum() + y.sum()), 1.0)


def tissues(maps: Mapping[str, Grid]) -> dict[str, float]:
    """The volume of each tissue in ml, the sum of its map."""
    return {k: float(np.nansum(m.data, dtype=np.float64)) * m.voxel / 1000 for k, m in maps.items()}


def contrast(t1w: Grid, grey: Grid, white: Grid) -> dict[str, float]:
    """How well grey and white matter are told apart in the T1w: the difference of their means over their spread,
    from voxels that are nearly pure."""
    g, w = (t1w.data[m.data > 0.95].astype(np.float64) for m in (grey, white))
    if len(g) < 50 or len(w) < 50:
        return {}
    return {
        "contrast": float((w.mean() - g.mean()) / np.sqrt(w.var() + g.var())),
        "grey": float(g.mean()),
        "white": float(w.mean()),
    }


# -- the place of a run on the T1w ----------------------------------------------------------------


@dataclass(frozen=True)
class Boundary:
    """Points on the border of white and grey matter in the T1w (mm), and at each the direction into the grey matter."""

    points: np.ndarray
    normals: np.ndarray


def boundary(white: Grid, grey: Grid, most: int = 40_000) -> Boundary:
    """The border of :class:`Boundary`, where the map of the white matter crosses one half with white matter on one side and grey
    on the other (2 mm away): at the ventricles there is none. No surfaces are needed, so a run without them is measured alike."""
    # (only the box that holds white matter: a head has five times as many voxels)
    index = np.argwhere(white.data > 0.5)
    low, high = np.maximum(index.min(axis=0) - 4, 0), index.max(axis=0) + 5
    box = tuple(slice(a, b) for a, b in zip(low, high, strict=True))
    p = np.ascontiguousarray(np.nan_to_num(white.data[box].astype(np.float32)))
    place = white.affine.copy()
    place[:3, 3] = apply(white.affine, low[None].astype(np.float64))[0]
    found = []
    for axis in range(3):
        a, b = np.moveaxis(p, axis, 0)[:-1], np.moveaxis(p, axis, 0)[1:]
        index = np.argwhere((a > 0.5) != (b > 0.5))
        va, vb = (x[tuple(index.T)].astype(np.float64) for x in (a, b))
        at = index.astype(np.float64)
        at[:, 0] += (0.5 - va) / (vb - va)
        order = [axis, *(k for k in range(3) if k != axis)]
        whole = np.empty_like(at)
        whole[:, order] = at
        found.append(whole)
    voxels = np.concatenate(found)
    voxels = voxels[:: max(1, len(voxels) // (4 * most))]
    smooth = blurred(p, 1.0 / white.sizes)
    slope = np.empty_like(voxels)
    grid = Grid(smooth, np.eye(4))
    for axis in range(3):
        step = np.zeros(3)
        step[axis] = 0.5
        slope[:, axis] = sample(grid, voxels + step) - sample(grid, voxels - step)
    # from voxels to mm: a gradient goes by the inverse transposed; it points into the white matter
    normals = -slope @ np.linalg.inv(white.affine[:3, :3])
    length = np.linalg.norm(normals, axis=1)
    keep = length > 1e-6
    points, normals = apply(place, voxels[keep]), normals[keep] / length[keep, None]
    inside, outside = sample(white, points - 2 * normals), sample(grey, points + 2 * normals)
    keep = (inside > 0.7) & (outside > 0.5)
    points, normals = points[keep], normals[keep]
    step = max(1, len(points) // most)
    return Boundary(points[::step], normals[::step])


def cost(image: Grid, edge: Boundary, way: np.ndarray, floor: float, *, n_threads: int = 1) -> float:  # fmt: skip
    """How little of the border is seen in a T2*-weighted image, where grey matter is the brighter side: 0 everywhere clear, 1
    nothing seen, 2 everywhere the wrong way round. FreeSurfer's boundary-based cost (Greve and Fischl, 2009). ``way``: from the T1w's
    points to the image's; ``floor``: below it is no tissue (such points count 1)."""
    g = sample(image, edge.points + 2 * edge.normals, way, n_threads=n_threads).astype(np.float64)
    w = sample(image, edge.points - 2 * edge.normals, way, n_threads=n_threads).astype(np.float64)
    there = np.minimum(g, w) > floor
    step = 200 * (g[there] - w[there]) / (g[there] + w[there])
    return float((np.sum(1 - np.tanh(0.5 * step)) + np.count_nonzero(~there)) / max(len(g), 1))


@dataclass(frozen=True)
class Place:
    """``cost``: of the border where the pipeline put the run; ``best``: the lowest found around it; ``distance``: from the one place to
    the other, over the brain (mm, mean); ``move``: the matrix of that step, in the T1w's space."""

    cost: float
    best: float
    distance: float
    move: np.ndarray


def _moved(values: np.ndarray, centre: np.ndarray) -> np.ndarray:
    """A rigid step: three shifts (mm), three turns (degrees) about ``centre``."""
    a, b, c = np.radians(values[3:])
    x = np.array([[1, 0, 0], [0, np.cos(a), -np.sin(a)], [0, np.sin(a), np.cos(a)]])
    y = np.array([[np.cos(b), 0, np.sin(b)], [0, 1, 0], [-np.sin(b), 0, np.cos(b)]])
    z = np.array([[np.cos(c), -np.sin(c), 0], [np.sin(c), np.cos(c), 0], [0, 0, 1]])
    out = np.eye(4)
    out[:3, :3] = z @ y @ x
    out[:3, 3] = centre - out[:3, :3] @ centre + values[:3]
    return out


def better_place(image: Grid, edge: Boundary, way: np.ndarray, *, n_threads: int = 1) -> Place:
    """Look around the place ``way`` (from the T1w's points to the image's) for one where the border is seen more clearly: along and
    about each axis in steps of 4 mm (or as many degrees as move the brain's outside by that), then of 2, 1, 0.5 and 0.25."""
    seen = sample(image, edge.points, way, n_threads=n_threads)
    floor = 0.2 * float(np.median(seen[seen > 0])) if (seen > 0).any() else 0.0
    centre, sizes = edge.points.mean(axis=0), np.array([1.0, 1, 1, 1, 1, 1])
    sizes[3:] = np.degrees(1 / 60)
    values = np.zeros(6)
    first = best = cost(image, edge, way, floor, n_threads=n_threads)
    for step in (4.0, 2.0, 1.0, 0.5, 0.25):
        for _ in range(12):
            before = best
            for k in range(6):
                for sign in (1, -1):
                    trial = values.copy()
                    trial[k] += sign * step * sizes[k]
                    c = cost(image, edge, way @ _moved(trial, centre), floor, n_threads=n_threads)
                    if c < best - 1e-6:
                        best, values = c, trial
                        break
            if best >= before:
                break
    move = _moved(values, centre)
    distance = np.linalg.norm(apply(move, edge.points) - edge.points, axis=1).mean()
    return Place(first, best, float(distance), move)


def coverage(mask: Grid, image: Grid, way: np.ndarray, brain: np.ndarray) -> dict[str, float]:
    """How much of the T1w's brain (``mask``) the run's image holds, and its brain mask (``brain``)."""
    step = max(1, round(2 / float(mask.sizes.min())))
    thin = np.zeros(mask.data.shape, bool)
    thin[::step, ::step, ::step] = mask.data[::step, ::step, ::step] > 0
    at = apply(np.linalg.inv(image.affine) @ way, centres(mask.data.shape, mask.affine, thin))
    index = np.rint(at).astype(np.int64)
    inside = ((index >= 0) & (index < np.array(image.data.shape[:3]))).all(axis=1)
    held = np.zeros(len(at), bool)
    held[inside] = np.asarray(brain)[tuple(index[inside].T)] > 0
    return {"in_image": float(inside.mean()), "in_mask": float(held.mean())}


# -- the place of the T1w on the template ---------------------------------------------------------


def _box(data: np.ndarray, radius: Sequence[int]) -> np.ndarray:
    """The sum over a box around each voxel (zeros outside)."""
    out = np.asarray(data, np.float64)
    for axis, r in enumerate(radius):
        n = out.shape[axis]
        total = np.cumsum(np.moveaxis(out, axis, 0), axis=0)
        total = np.concatenate([np.zeros((1, *total.shape[1:])), total])
        high, low = np.minimum(np.arange(n) + r + 1, n), np.maximum(np.arange(n) - r, 0)
        out = np.moveaxis(total[high] - total[low], 0, axis)
    return out


def _rolled(data: np.ndarray, axis: int, by: int) -> np.ndarray:
    """``data`` moved by voxels, zeros where nothing comes from."""
    if by == 0:
        return data
    out = np.zeros_like(data)
    to, of = [slice(None)] * 3, [slice(None)] * 3
    to[axis] = slice(by, None) if by > 0 else slice(None, by)
    of[axis] = slice(None, -by) if by > 0 else slice(-by, None)
    out[tuple(to)] = data[tuple(of)]
    return out


def shifts(image: Grid, template: Grid, mask: np.ndarray, *, reach: float = 6.0, radius: float = 10.0) -> dict[str, Any]:  # fmt: skip
    """How far each part of ``image`` (the T1w on the template's grid) lies from where it fits ``template`` best. A part is a box of 2 x
    ``radius`` mm; its correlation with the template is looked at while it is moved by up to ``reach`` mm along each axis, and
    the best place is read off a parabola through the three highest. ``map``: the distance at each voxel (mm; not a number
    where the template is too even to tell); ``median``, ``p95``: over the brain; ``fit``: the correlation as it is (mean)."""
    sizes, inside = template.sizes, np.asarray(mask) > 0
    r = [max(1, round(radius / s)) for s in sizes]
    m = inside.astype(np.float64)
    count = np.maximum(_box(m, r), 1.0)
    b = template.data.astype(np.float64) * m
    mb = _box(b, r) / count
    vb = _box(b * b, r) / count - mb**2
    even = vb < 0.05 * np.median(vb[inside])

    def fit(axis: int, by: int) -> np.ndarray:
        a = _rolled(image.data.astype(np.float64), axis, by) * m
        ma = _box(a, r) / count
        va = _box(a * a, r) / count - ma**2
        both = _box(a * b, r) / count - ma * mb
        return both / np.sqrt(np.maximum(va * vb, 1e-20))

    here = fit(0, 0)
    total = np.zeros(inside.shape)
    for axis in range(3):
        n = max(1, round(reach / sizes[axis]))
        rows = np.stack([here if k == 0 else fit(axis, k) for k in range(-n, n + 1)])
        top = rows.argmax(axis=0)
        t = np.clip(top, 1, 2 * n - 1)
        low, mid, high = (np.take_along_axis(rows, (t + d)[None], 0)[0] for d in (-1, 0, 1))
        bend = low - 2 * mid + high
        part = np.where((bend < 0) & (t == top), 0.5 * (low - high) / np.where(bend < 0, bend, -1.0), 0.0)  # fmt: skip
        total += ((top + part - n) * sizes[axis]) ** 2
    distance = np.where(inside & ~even, np.sqrt(total), np.nan)
    known = distance[np.isfinite(distance)]
    return {
        "map": distance.astype(np.float32),
        "median": float(np.median(known)),
        "p95": float(np.percentile(known, 95)),
        "fit": float(here[inside & ~even].mean()),
    }


def correction(before: Grid, after: Grid, mask: np.ndarray, edge: Boundary, way: np.ndarray, *, n_threads: int = 1) -> dict[str, float | None]:  # fmt: skip
    """What the correction of the distortion did to a run's reference image: how far it moved the tissue (mm; ``moved``: half of the brain by more
    than this, ``moved_p95``: a twentieth), and ``gain``: how much more clearly the border of grey and white matter is seen there than before, where it moved it
    by more than 2 mm (:func:`cost` before, less after; ``None`` where it moved too little to tell). The two images differ in their bias field and in one
    interpolation: the first does not count, as the border is looked at from one side to the other, the second blurs a little, which shows where nothing
    moved."""
    found = shifts(before, after, mask, reach=9.0, radius=8.0)
    far = sample(after.like(np.nan_to_num(found["map"])), edge.points, way, n_threads=n_threads)
    there = far > 2
    gain = None
    if np.count_nonzero(there) >= 300:
        part = Boundary(edge.points[there], edge.normals[there])
        costs = []
        for image in (before, after):
            seen = sample(image, edge.points, way, n_threads=n_threads)
            costs.append(cost(image, part, way, 0.2 * float(np.median(seen)), n_threads=n_threads))
        gain = costs[0] - costs[1]
    return {"moved": found["median"], "moved_p95": found["p95"], "gain": gain}


# -- a run over time -------------------------------------------------------------------------------


def motion(table: Mapping[str, np.ndarray], limit: float = 0.5) -> dict[str, float]:
    """The head's motion of a run: framewise displacement (mean, highest, the part of the volumes above ``limit`` mm), the furthest the head was
    from where it was at the reference (mm, degrees), and the volumes the table marks."""
    out: dict[str, float] = {}
    if "framewise_displacement" in table:
        fd = table["framewise_displacement"][1:]
        if len(fd):
            out |= {"fd_mean": float(np.nanmean(fd)), "fd_max": float(np.nanmax(fd)), "fd_above": float((fd > limit).mean())}  # fmt: skip
    if "std_dvars" in table and len(table["std_dvars"]) > 1:
        out["dvars_max"] = float(np.nanmax(table["std_dvars"][1:]))
    moves = [table[k] for k in ("trans_x", "trans_y", "trans_z") if k in table]
    turns = [table[k] for k in ("rot_x", "rot_y", "rot_z") if k in table]
    if len(moves) == 3 and len(turns) == 3:
        out["shift_max"] = float(np.sqrt(sum(np.square(m) for m in moves)).max())
        out["turn_max"] = float(np.degrees(np.abs(np.stack(turns))).max())
    out["marked"] = sum(k.startswith("motion_outlier") for k in table)
    out["unsteady"] = sum(k.startswith("non_steady_state_outlier") for k in table)
    return out


def steadiness(series: np.ndarray, where: np.ndarray, skip: int = 0) -> tuple[np.ndarray, np.ndarray]:  # fmt: skip
    """The mean over time of each voxel of the mask ``where`` and its standard deviation around a slow drift (a parabola), the first ``skip`` volumes
    left out. ``series``: x, y, z, volumes. A part of the voxels at a time, so that a long run is held once."""
    n = series.shape[3] - skip
    t = np.linspace(-1, 1, n)
    base = np.linalg.qr(np.stack([np.ones(n), t, t * t], axis=1))[0]
    index = np.nonzero(where)
    mean, spread = np.empty(len(index[0])), np.empty(len(index[0]))
    for i in range(0, len(mean), 20_000):
        part = tuple(x[i : i + 20_000] for x in index)
        data = series[part][:, skip:].astype(np.float64)
        mean[i : i + 20_000] = data.mean(axis=1)
        data -= data.mean(axis=1)[:, None]
        data -= (data @ base) @ base.T
        spread[i : i + 20_000] = np.sqrt((data**2).sum(axis=1) / max(n - 3, 1))
    return mean, spread


def noise(mean: np.ndarray, spread: np.ndarray) -> np.ndarray:
    """The signal over its spread in time (tSNR), 0 where nothing varies."""
    return np.where(spread > 0, mean / np.where(spread > 0, spread, 1), 0)


def core(mask: Grid, distance: float) -> np.ndarray:
    """The mask without its outer ``distance`` mm."""
    return shrunk(mask.data > 0, mask.sizes, distance)
