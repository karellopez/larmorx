# SPDX-License-Identifier: Apache-2.0
"""How far two finished subjects of the same head are apart: the volumes of ``aseg.stats``, the
parcels' thickness, area and volume, the surfaces' distance in mm, the labels of the volumes.

    python -P distance.py <subject A> <subject B> [--json F] [--name-a TEXT] [--name-b TEXT]
    python -P distance.py --table <first.json> [<second.json> ...]

A is the reference (percentages are of its values). Nothing is written into a subject. ``--table``
puts several measurements side by side (larmorx's default beside FreeSurfer's own spread).
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import nibabel as nib
import numpy as np
from nibabel import freesurfer as nfs
from scipy.spatial import cKDTree

VOLUMES = (
    "aseg.mgz", "ribbon.mgz", "wm.mgz", "aparc+aseg.mgz", "aparc.a2009s+aseg.mgz", "wmparc.mgz",
)  # fmt: skip
SURFACES = ("orig", "white", "pial", "sphere.reg")
STATS = ("aparc", "aparc.a2009s", "aparc.DKTatlas")


def measures(path: Path) -> dict[str, float]:
    """The ``# Measure`` lines: name -> value."""
    out = {}
    for line in path.read_text().splitlines():
        if line.startswith("# Measure "):
            parts = [x.strip() for x in line[len("# Measure ") :].split(",")]
            out[parts[1]] = float(parts[-2])
    return out


def rows(path: Path) -> list[list[str]]:
    return [x.split() for x in path.read_text().splitlines() if x and not x.startswith("#")]


def percent(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    return 100.0 * (b - a) / np.where(a == 0, np.nan, np.abs(a))


def spread(values: np.ndarray, names: list[str]) -> dict:
    v = np.abs(np.asarray(values, float))
    ok = np.isfinite(v)
    if not ok.any():
        return {"n": 0}
    k = int(np.nanargmax(np.where(ok, v, -1)))
    return {
        "n": int(ok.sum()),
        "median": float(np.median(v[ok])),
        "p95": float(np.percentile(v[ok], 95)),
        "max": float(v[k]),
        "of": names[k],
    }


def aseg(a: Path, b: Path) -> dict:
    ma, mb = measures(a / "stats/aseg.stats"), measures(b / "stats/aseg.stats")
    out = {"measures (%)": {}}
    for name in ma:
        if name in mb:
            out["measures (%)"][name] = (
                100 * (mb[name] - ma[name]) / abs(ma[name]) if ma[name] else mb[name] - ma[name]
            )
    ra = {r[4]: float(r[3]) for r in rows(a / "stats/aseg.stats")}
    rb = {r[4]: float(r[3]) for r in rows(b / "stats/aseg.stats")}
    names = [n for n in ra if n in rb]
    va, vb = np.array([ra[n] for n in names]), np.array([rb[n] for n in names])
    out["structures (%)"] = spread(percent(va, vb), names)
    out["structures (mm3)"] = spread(vb - va, names)
    # the structures that studies report: at least 200 mm3
    big = va >= 200
    out["structures of 200 mm3 and more (%)"] = spread(
        percent(va[big], vb[big]), [n for n, k in zip(names, big, strict=True) if k]
    )
    return out


def parcels(a: Path, b: Path) -> dict:
    out = {}
    for atlas in STATS:
        area, volume, thickness, names = [], [], [], []
        for h in ("lh", "rh"):
            fa, fb = (s / f"stats/{h}.{atlas}.stats" for s in (a, b))
            if not fa.exists() or not fb.exists():
                continue
            ra, rb = ({r[0]: r for r in rows(f)} for f in (fa, fb))
            for n in ra:
                if n in rb:
                    x, y = ra[n], rb[n]
                    names.append(f"{h} {n}")
                    area.append(percent(np.float64(x[2]), np.float64(y[2])))
                    volume.append(percent(np.float64(x[3]), np.float64(y[3])))
                    thickness.append(float(y[4]) - float(x[4]))
        out[atlas] = {
            "area (%)": spread(np.array(area), names),
            "volume (%)": spread(np.array(volume), names),
            "thickness (mm)": spread(np.array(thickness), names),
        }
    for h in ("lh", "rh"):
        ma, mb = (measures(s / f"stats/{h}.aparc.stats") for s in (a, b))
        out[f"{h} mean thickness (mm)"] = mb["MeanThickness"] - ma["MeanThickness"]
        out[f"{h} white area (%)"] = (
            100 * (mb["WhiteSurfArea"] - ma["WhiteSurfArea"]) / ma["WhiteSurfArea"]
        )
    return out


def point_triangle(p: np.ndarray, a: np.ndarray, b: np.ndarray, c: np.ndarray) -> np.ndarray:
    """The distance of each point from its triangle (Ericson's regions, all at once)."""
    ab, ac, ap = b - a, c - a, p - a
    dot = lambda x, y: np.einsum("ij,ij->i", x, y)  # noqa: E731
    d1, d2 = dot(ab, ap), dot(ac, ap)
    bp, cp = p - b, p - c
    d3, d4 = dot(ab, bp), dot(ac, bp)
    d5, d6 = dot(ab, cp), dot(ac, cp)
    va, vb, vc = d3 * d6 - d5 * d4, d5 * d2 - d1 * d6, d1 * d4 - d3 * d2
    with np.errstate(divide="ignore", invalid="ignore"):
        s = va + vb + vc
        near = a + ab * (vb / s)[:, None] + ac * (vc / s)[:, None]
        t = d1 / (d1 - d3)
        k = (vc <= 0) & (d1 >= 0) & (d3 <= 0)
        near[k] = (a + ab * t[:, None])[k]
        t = d2 / (d2 - d6)
        k = (vb <= 0) & (d2 >= 0) & (d6 <= 0)
        near[k] = (a + ac * t[:, None])[k]
        t = (d4 - d3) / ((d4 - d3) + (d5 - d6))
        k = (va <= 0) & (d4 - d3 >= 0) & (d5 - d6 >= 0)
        near[k] = (b + (c - b) * t[:, None])[k]
    for k, v in (
        ((d1 <= 0) & (d2 <= 0), a),
        ((d3 >= 0) & (d4 <= d3), b),
        ((d6 >= 0) & (d5 <= d6), c),
    ):
        near[k] = v[k]
    near = np.where(np.isfinite(near), near, a)
    return np.linalg.norm(p - near, axis=1)


def to_surface(points: np.ndarray, vertices: np.ndarray, faces: np.ndarray) -> np.ndarray:
    """Each point's distance from the surface: the faces around its three nearest vertices."""
    nearest = cKDTree(vertices).query(points, k=3)[1]
    order = np.argsort(faces.ravel(), kind="stable")
    owner = faces.ravel()[order]
    first = np.searchsorted(owner, np.arange(len(vertices) + 1))
    face_of = order // 3
    best = np.full(len(points), np.inf)
    for k in range(3):
        v = nearest[:, k]
        count = first[v + 1] - first[v]
        for i in range(int(count.max())):
            has = np.flatnonzero(count > i)
            f = faces[face_of[first[v[has]] + i]]
            d = point_triangle(points[has], *(vertices[f[:, j]] for j in range(3)))
            best[has] = np.minimum(best[has], d)
    return best


def surfaces(a: Path, b: Path) -> dict:
    out = {}
    for name in SURFACES:
        for h in ("lh", "rh"):
            fa, fb = (s / f"surf/{h}.{name}" for s in (a, b))
            if not fa.exists() or not fb.exists():
                continue
            va, ta = nfs.read_geometry(fa)
            vb, tb = nfs.read_geometry(fb)
            ta, tb = ta.astype(np.int64), tb.astype(np.int64)
            if va.shape == vb.shape and np.array_equal(ta, tb):
                d = np.linalg.norm(va - vb, axis=1)
                kind = "vertex to vertex"
            elif name == "sphere.reg":
                continue
            else:
                d = np.concatenate([to_surface(va, vb, tb), to_surface(vb, va, ta)])
                kind = "vertex to surface, both ways"
            out[f"{h}.{name}"] = {
                "kind": kind,
                "vertices": [len(va), len(vb)],
                "mean (mm)": float(d.mean()),
                "p95 (mm)": float(np.percentile(d, 95)),
                "p99.9 (mm)": float(np.percentile(d, 99.9)),
                "max (mm)": float(d.max()),
            }
    return out


def labels(a: Path, b: Path) -> dict:
    out = {}
    for name in VOLUMES:
        fa, fb = a / "mri" / name, b / "mri" / name
        if not fa.exists() or not fb.exists():
            continue
        x = np.asanyarray(nib.load(fa).dataobj).astype(np.int64)
        y = np.asanyarray(nib.load(fb).dataobj).astype(np.int64)
        if name == "wm.mgz":  # intensities where the white matter is (mri_fill takes 5 and more)
            x, y = (x >= 5).astype(np.int64), (y >= 5).astype(np.int64)
        both = (x == y) & (x > 0)
        size = np.maximum(x.max(), y.max()) + 1
        nx, ny, nb = (np.bincount(v, minlength=size) for v in (x[x > 0], y[y > 0], x[both]))
        ids = np.flatnonzero(nx)
        dice = 2 * nb[ids] / (nx[ids] + ny[ids])
        k = int(np.argmin(dice))
        out[name] = {
            "voxels": int((x > 0).sum()),
            "differ": int((x != y).sum()),
            "dice, all labels": float(2 * nb.sum() / (nx[1:].sum() + ny[1:].sum())),
            "dice, median label": float(np.median(dice)),
            "dice, lowest": float(dice[k]),
            "lowest": int(ids[k]),
        }
    return out


def distances(a: Path, b: Path) -> dict:
    return {
        "aseg.stats": aseg(a, b),
        "aparc": parcels(a, b),
        "surfaces": surfaces(a, b),
        "labels": labels(a, b),
    }


def lines_of(d: dict) -> dict[str, str]:
    """One measurement's figures for the table: what -> value."""

    def two(x: dict, unit: str) -> str:
        return f"{x['median']:.3g}, {x['max']:.3g} {unit} ({x['of']})" if x.get("n") else "-"

    out = {}
    seg = d["aseg.stats"]
    big = "structures of 200 mm3 and more (%)"
    out["Structures of 200 mm3 and more, volume: median, largest"] = two(seg[big], "%")
    for name, value in seg["measures (%)"].items():
        if name in ("BrainSegVol", "CortexVol", "CerebralWhiteMatterVol", "SubCortGrayVol", "eTIV"):
            out[f"{name}"] = f"{value:+.3g} %"
        elif name.endswith("SurfaceHoles"):
            out[f"{name}"] = f"{value:+.3g}" + (" %" if value else "")
    for h in ("lh", "rh"):
        out[f"{h} mean thickness"] = f"{1000 * d['aparc'][f'{h} mean thickness (mm)']:+.3g} um"
        out[f"{h} white surface's area"] = f"{d['aparc'][f'{h} white area (%)']:+.3g} %"
    for atlas in STATS:
        x = d["aparc"][atlas]
        out[f"{atlas}: parcels' thickness: median, largest"] = two(x["thickness (mm)"], "mm")
        out[f"{atlas}: parcels' area: median, largest"] = two(x["area (%)"], "%")
        out[f"{atlas}: parcels' volume: median, largest"] = two(x["volume (%)"], "%")
    for name, x in d["surfaces"].items():
        if name.endswith("sphere.reg"):
            continue
        out[f"{name}: mean, 95 %, largest distance"] = (
            f"{x['mean (mm)']:.3g}, {x['p95 (mm)']:.3g}, {x['max (mm)']:.3g} mm"
        )
    for name, x in d["labels"].items():
        out[f"{name}: overlap (Dice) of all labels, median, lowest"] = (
            f"{x['dice, all labels']:.4f}, {x['dice, median label']:.4f}, "
            f"{x['dice, lowest']:.3f} (label {x['lowest']})"
        )
    return out


def table(files: list[Path]) -> str:
    all_of = [json.loads(f.read_text()) for f in files]
    columns = [lines_of(d) for d in all_of]
    names = [f"{d['b']} against {d['a']}" for d in all_of]
    text = "| | " + " | ".join(names) + " |\n|---" + "|---" * len(names) + "|\n"
    for what in dict.fromkeys(k for c in columns for k in c):
        text += f"| {what} | " + " | ".join(c.get(what, "-") for c in columns) + " |\n"
    return text


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("a", type=Path, nargs="?")
    p.add_argument("b", type=Path, nargs="?")
    p.add_argument("--table", type=Path, nargs="+", metavar="JSON")
    p.add_argument("--json", type=Path)
    p.add_argument("--name-a", default="")
    p.add_argument("--name-b", default="")
    args = p.parse_args()
    if args.table:
        print(table(args.table), end="")
        return 0
    if args.b is None:
        p.error("two subjects, or --table")
    d = {"a": args.name_a or str(args.a), "b": args.name_b or str(args.b)}
    d |= distances(args.a, args.b)
    text = json.dumps(d, indent=1)
    if args.json:
        args.json.write_text(text)
    else:
        print(text)
    s = d["aseg.stats"]["structures of 200 mm3 and more (%)"]
    print(
        f"structures: median {s['median']:.3g} %, at most {s['max']:.3g} % ({s['of']}); "
        + "; ".join(
            f"{k} {v['mean (mm)']:.3g} mm (at most {v['max (mm)']:.3g})"
            for k, v in d["surfaces"].items()
            if k.endswith(("white", "pial"))
        ),
        file=sys.stderr,
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
