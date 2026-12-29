# SPDX-License-Identifier: Apache-2.0
"""Two FreeSurfer reconstructions of one head compared by what is in them.

    compare_heads.py REFERENCE OTHER [--name TEXT] [--json FILE]
    compare_heads.py --table FILE            the JSON file's comparisons side by side, as Markdown

REFERENCE, OTHER: FreeSurfer's folders of the participant. Of the volumes: the voxels that differ. Of the segmentations: the
overlap (Dice) over the brain, the lowest of the structures of 200 voxels or more, and the volumes' differences. Of the surfaces:
how far a vertex of one lies from the other surface (to its nearest triangle, both ways), as two reconstructions do not have
the same vertices. Of the maps on them and the parcels: compared on fsaverage's vertices, by the nearest vertex on ``sphere.reg``.
Of the tables: each structure's volume, each parcel's area and thickness.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any

import numpy as np
from scipy.spatial import cKDTree

from larmorx.freesurfer.formats import (
    read_annotation,
    read_label,
    read_overlay,
    read_stats,
    read_surface,
)
from larmorx.io.mgh import read_mgh

VOLUMES = ("orig", "orig_nu", "nu", "T1", "brainmask", "norm", "brain", "brain.finalsurfs", "wm", "filled")  # fmt: skip
LABELS = ("aseg.auto_noCCseg", "aseg.presurf", "aseg", "aparc+aseg", "aparc.a2009s+aseg", "wmparc", "ribbon")  # fmt: skip
SURFACES = ("orig.nofix", "orig", "white.preaparc", "white", "pial", "inflated", "sphere")
MAPS = ("thickness", "sulc", "curv", "area", "volume")
PARCELS = ("aparc", "aparc.a2009s", "aparc.DKTatlas")


def to_surface(points: np.ndarray, vertices: np.ndarray, faces: np.ndarray, near: int = 3) -> np.ndarray:  # fmt: skip
    """Each point's distance to the surface: to the nearest of the triangles around its ``near`` nearest vertices."""
    count = np.bincount(faces.ravel(), minlength=len(vertices))
    first = np.concatenate([[0], np.cumsum(count)])
    order = (
        np.argsort(faces.ravel(), kind="stable") // 3
    )  # the triangles of each vertex, one after the other
    _, nearest = cKDTree(vertices).query(points, k=near)
    best = np.full(len(points), np.inf)
    for k in range(near):
        v = nearest[:, k]
        for j in range(int(count.max())):
            has = np.flatnonzero(j < count[v])
            if not has.size:
                break
            t = faces[order[first[v[has]] + j]]
            d = _triangle(points[has], vertices[t[:, 0]], vertices[t[:, 1]], vertices[t[:, 2]])
            best[has] = np.minimum(best[has], d)
    return np.sqrt(best)


def _triangle(p: np.ndarray, a: np.ndarray, b: np.ndarray, c: np.ndarray) -> np.ndarray:
    """The squared distances from the points to the triangles, pair by pair."""

    def dot(x: np.ndarray, y: np.ndarray) -> np.ndarray:
        return np.einsum("ij,ij->i", x, y)

    def edge(x: np.ndarray, y: np.ndarray) -> np.ndarray:
        along = y - x
        t = np.clip(dot(p - x, along) / np.maximum(dot(along, along), 1e-30), 0, 1)
        gap = p - x - t[:, None] * along
        return dot(gap, gap)

    best = np.minimum(np.minimum(edge(a, b), edge(b, c)), edge(c, a))
    normal = np.cross(b - a, c - a)
    size = np.maximum(dot(normal, normal), 1e-30)
    inside = np.ones(len(p), dtype=bool)
    for x, y in ((a, b), (b, c), (c, a)):
        inside &= dot(np.cross(y - x, p - x), normal) >= 0
    return np.where(inside, dot(p - a, normal) ** 2 / size, best)


def volume(a: Path, b: Path) -> dict[str, Any]:
    x, y = (np.asarray(read_mgh(p).data, dtype=np.float64) for p in (a, b))
    there = (x != 0) | (y != 0)
    return {
        "differ": int((x != y).sum()),
        "of": int(there.sum()),
        "largest": float(np.abs(x - y).max()),
        "r": float(np.corrcoef(x[there], y[there])[0, 1]) if (x != y).any() else 1.0,
    }


def labels(a: Path, b: Path) -> dict[str, Any]:
    x, y = (np.asarray(read_mgh(p).data).astype(np.int64) for p in (a, b))
    size = int(max(x.max(), y.max())) + 1
    nx, ny = np.bincount(x.ravel(), minlength=size), np.bincount(y.ravel(), minlength=size)
    both = np.bincount(x[x == y], minlength=size)
    large = [int(i) for i in np.flatnonzero((nx >= 200) | (ny >= 200)) if i]
    dice = {i: 2 * int(both[i]) / int(nx[i] + ny[i]) for i in large}
    grown = {i: (int(ny[i]) - int(nx[i])) / max(int(nx[i]), 1) for i in large}
    lowest = min(dice, key=lambda i: dice[i])
    return {
        "differ": int((x != y).sum()),
        "of": int(((x > 0) | (y > 0)).sum()),
        "dice_brain": 2 * int(((x > 0) & (y > 0)).sum()) / int((x > 0).sum() + (y > 0).sum()),
        "dice_mean": float(np.mean(list(dice.values()))),
        "dice_lowest": dice[lowest],
        "lowest": lowest,
        "volume_median": float(np.median([abs(v) for v in grown.values()])),
        "volume_largest": float(max(abs(v) for v in grown.values())),
        "structures": len(large),
    }


def surface(a: Path, b: Path) -> dict[str, Any]:
    x, y = read_surface(a), read_surface(b)
    same = len(x.vertices) == len(y.vertices) and np.array_equal(x.faces, y.faces)
    out: dict[str, Any] = {"vertices": [len(x.vertices), len(y.vertices)], "same_mesh": bool(same)}
    p, q = np.asarray(x.vertices, np.float64), np.asarray(y.vertices, np.float64)
    if same:
        gap = np.sqrt(((p - q) ** 2).sum(axis=1))
        out["vertex_largest"] = float(gap.max())
        out["vertex_mean"] = float(gap.mean())
        if not gap.any():
            return out | {"mean": 0.0, "p95": 0.0, "largest": 0.0}
    there = to_surface(p, q, np.asarray(y.faces))
    back = to_surface(q, p, np.asarray(x.faces))
    whole = np.concatenate([there, back])
    return out | {
        "mean": float(whole.mean()),
        "p95": float(np.percentile(whole, 95)),
        "largest": float(whole.max()),
    }


def on_average(folder: Path, h: str, average: np.ndarray) -> np.ndarray:
    """For each of fsaverage's vertices the participant's nearest on the sphere."""
    v = np.asarray(read_surface(folder / f"surf/{h}.sphere.reg").vertices, np.float64)
    return cKDTree(v / np.linalg.norm(v, axis=1)[:, None]).query(average)[1]


def _parts(a: np.ndarray, b: np.ndarray) -> dict[str, float]:
    d = np.abs(b - a) / np.maximum(np.abs(a), 1e-9)
    return {"median": float(np.median(d)), "largest": float(d.max())}


def tables(a: Path, b: Path) -> dict[str, Any]:
    out: dict[str, Any] = {}
    x, y = (read_stats(p / "stats/aseg.stats") for p in (a, b))
    names = [n for n in x.columns["StructName"] if n in set(y.columns["StructName"])]
    take = [dict(zip(t.columns["StructName"], t.columns["Volume_mm3"], strict=True)) for t in (x, y)]  # fmt: skip
    pairs = np.array([[float(t[n]) for t in take] for n in names])
    pairs = pairs[pairs[:, 0] >= 200]
    out["aseg volumes"] = _parts(pairs[:, 0], pairs[:, 1])
    for h in ("lh", "rh"):
        x, y = (read_stats(p / f"stats/{h}.aparc.stats") for p in (a, b))
        if list(x.columns["StructName"]) != list(y.columns["StructName"]):
            continue
        for column, name in (("ThickAvg", "thickness"), ("SurfArea", "area"), ("GrayVol", "volume")):  # fmt: skip
            out[f"{h} aparc {name}"] = _parts(
                *(np.asarray(t.columns[column], np.float64) for t in (x, y))
            )
    return out


def compare(a: Path, b: Path, average: Path) -> dict[str, Any]:
    out: dict[str, Any] = {"volumes": {}, "labels": {}, "surfaces": {}, "maps": {}, "parcels": {}}
    for name in VOLUMES:
        out["volumes"][name] = volume(a / f"mri/{name}.mgz", b / f"mri/{name}.mgz")
    for name in LABELS:
        out["labels"][name] = labels(a / f"mri/{name}.mgz", b / f"mri/{name}.mgz")
    for h in ("lh", "rh"):
        for name in SURFACES:
            out["surfaces"][f"{h}.{name}"] = surface(a / f"surf/{h}.{name}", b / f"surf/{h}.{name}")
        there = np.asarray(read_surface(average / f"surf/{h}.sphere.reg").vertices, np.float64)
        there /= np.linalg.norm(there, axis=1)[:, None]
        ways = [on_average(p, h, there) for p in (a, b)]
        wall = np.ones(len(there), dtype=bool)
        wall[read_label(average / f"label/{h}.cortex.label").vertices] = False
        for name in MAPS:
            x, y = (
                np.asarray(read_overlay(p / f"surf/{h}.{name}"), np.float64).ravel()[w][~wall]
                for p, w in zip((a, b), ways, strict=True)
            )
            out["maps"][f"{h}.{name}"] = {
                "r": float(np.corrcoef(x, y)[0, 1]),
                "mean": float(np.abs(x - y).mean()),
                "shift": float((y - x).mean()),
            }
        for name in PARCELS:
            x, y = (
                np.asarray(read_annotation(p / f"label/{h}.{name}.annot").regions)[w][~wall]
                for p, w in zip((a, b), ways, strict=True)
            )
            out["parcels"][f"{h}.{name}"] = {"same": float((x == y).mean())}
    return out | {"tables": tables(a, b)}


def line(c: dict[str, Any]) -> list[str]:
    """The Markdown rows of one comparison."""

    def worst(group: str, names: tuple[str, ...], key: str, highest: bool = True) -> float:
        found = [c[group][f"{h}.{n}"][key] for h in ("lh", "rh") for n in names]
        return max(found) if highest else min(found)

    def mean(group: str, name: str, key: str) -> float:
        return float(np.mean([c[group][f"{h}.{name}"][key] for h in ("lh", "rh")]))

    v, s, t = c["volumes"], c["labels"], c["tables"]
    changed = [n for n in VOLUMES if v[n]["differ"]]
    first = "every voxel the same" if not changed else ", ".join(
        f"{n} {v[n]['differ']} of {v[n]['of']}" for n in changed[:4]
    )  # fmt: skip
    a = s["aseg"]
    return [
        first,
        f"{a['dice_mean']:.4f} (lowest {a['dice_lowest']:.3f}, label {a['lowest']})",
        f"{s['aparc+aseg']['dice_mean']:.4f} (lowest {s['aparc+aseg']['dice_lowest']:.3f})",
        " / ".join(f"{mean('surfaces', n, 'mean'):.3f}" for n in ("white", "pial"))
        + f" (95 %: {mean('surfaces', 'white', 'p95'):.2f} / {mean('surfaces', 'pial', 'p95'):.2f})",
        " / ".join(f"{mean('maps', n, 'r'):.3f}" for n in ("thickness", "sulc", "curv")),
        f"{mean('maps', 'thickness', 'mean'):.3f}",
        f"{100 * worst('parcels', ('aparc',), 'same', highest=False):.1f} %",
        f"{100 * t['aseg volumes']['median']:.2f} % ({100 * t['aseg volumes']['largest']:.1f} %)",
        f"{100 * np.mean([t[f'{h} aparc thickness']['median'] for h in ('lh', 'rh')]):.2f} %",
    ]


HEAD = (
    "Volumes: voxels that differ", "aseg, Dice (mean)", "aparc+aseg, Dice (mean)", "White / outer surface, mm (mean)",
    "Thickness / depth / curvature, r on fsaverage", "Thickness, mm (mean difference)", "Parcels (Desikan), vertices with the same",
    "Structures' volumes, median (largest) difference", "Parcels' thickness, median difference",
)  # fmt: skip


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("folders", nargs="*", type=Path)
    p.add_argument("--name", default="")
    p.add_argument("--average", type=Path, help="fsaverage's folder (read only)")
    p.add_argument("--json", type=Path)
    p.add_argument("--table", type=Path)
    args = p.parse_args()
    if args.table is not None:
        found = json.loads(args.table.read_text("utf-8"))
        rows = {name: line(c) for name, c in found.items()}
        print("| | " + " | ".join(rows) + " |\n|---|" + "---|" * len(rows))
        for i, name in enumerate(HEAD):
            print(f"| {name} | " + " | ".join(r[i] for r in rows.values()) + " |")
        return 0
    a, b = args.folders
    c = compare(a, b, args.average)
    if args.json is not None:
        found = json.loads(args.json.read_text("utf-8")) if args.json.exists() else {}
        found[args.name] = c
        args.json.write_text(json.dumps(found, indent=1) + "\n", encoding="utf-8")
    for name, value in zip(HEAD, line(c), strict=True):
        print(f"{name}: {value}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
