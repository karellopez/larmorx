# SPDX-License-Identifier: Apache-2.0
"""A whole head that recon-all made in a chain on its own files, beside FreeSurfer's: which files are there, and how far the volumes, surfaces,
labels and tables lie from each other.

    python -P chain.py <our subject> <FreeSurfer's subject> [--against <another subject of FreeSurfer's>] [--out <file.json>]

``--against``: the same comparison between two of FreeSurfer's own runs (its spread), beside ours. Reads only."""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path

import nibabel as nib
import numpy as np
from scipy.spatial import cKDTree

LABELS = re.compile(r"(aseg|aparc|wmparc|ribbon|filled|seg|cc_|defects|ctrl_pts)")
SURFACE = re.compile(
    r"^[lr]h\.(orig|white|pial|inflated|sphere|smoothwm|qsphere|orig\.\w+|white\.preaparc|pial\.T1|sphere\.reg|inflated\.nofix|smoothwm\.nofix|orig\.nofix|orig\.premesh|qsphere\.nofix)$"
)
VALUES = re.compile(
    r"^[lr]h\.(curv|sulc|area|thickness|volume|avg_curv|jacobian_white|area\.\w+|curv\.pial|.*\.(H|K|BE|C|FI|S|K1|K2|SI|CI|HM)|w-g\.pct\.mgh|white\.\w+\.\w|defect_\w+)$"
)


def volume(a: Path, b: Path) -> dict:
    x, y = (np.asarray(nib.load(p).dataobj) for p in (a, b))
    if x.shape != y.shape:
        return {"kind": "volume", "shape": [list(x.shape), list(y.shape)]}
    differ = x != y
    out = {"kind": "volume", "voxels": int(x.size), "differ": int(differ.sum())}
    if LABELS.search(a.name) and np.issubdtype(x.dtype, np.integer):
        both = {}
        for v in np.union1d(np.unique(x), np.unique(y)):
            if v == 0:
                continue
            p, q = x == v, y == v
            both[int(v)] = 2 * float((p & q).sum()) / max(float(p.sum() + q.sum()), 1)
        if both:
            out["dice"] = {
                "mean": float(np.mean(list(both.values()))),
                "least": min(both.values()),
                "labels": len(both),
            }
    elif differ.any():
        d = np.abs(x.astype(np.float64) - y.astype(np.float64))
        out |= {
            "mean_difference": float(d.mean()),
            "largest": float(d.max()),
            "correlation": float(np.corrcoef(x.ravel(), y.ravel())[0, 1]),
        }
    return out


def on_triangles(p: np.ndarray, tri: np.ndarray) -> np.ndarray:
    """The distance from each point to the nearest place of its triangle (both lists of the same length)."""
    a, b, c = tri[:, 0], tri[:, 1], tri[:, 2]
    ab, ac, ap = b - a, c - a, p - a

    def dot(u: np.ndarray, v: np.ndarray) -> np.ndarray:
        return np.einsum("ij,ij->i", u, v)

    def on_edge(q: np.ndarray, d: np.ndarray) -> np.ndarray:
        at = np.clip(dot(p - q, d) / np.maximum(dot(d, d), 1e-30), 0, 1)
        return np.linalg.norm(p - q - at[:, None] * d, axis=1)

    normal = np.cross(ab, ac)
    size = dot(normal, normal)
    flat = size < 1e-24
    size = np.where(flat, 1, size)
    v, w = dot(np.cross(ap, ac), normal) / size, dot(np.cross(ab, ap), normal) / size
    inside = ~flat & (v >= 0) & (w >= 0) & (v + w <= 1)
    edges = np.minimum(np.minimum(on_edge(a, ab), on_edge(a, ac)), on_edge(b, c - b))
    return np.where(inside, np.abs(dot(ap, normal)) / np.sqrt(size), edges)


def to_surface(p: np.ndarray, q: np.ndarray, g: np.ndarray) -> np.ndarray:
    """How far each point of ``p`` lies from the nearest place on the surface of the vertices ``q`` and the faces ``g``. A face that is not among
    the nearest by its middle is farther than that middle less the largest face's reach, so the search widens until no such face can be nearer;
    the faces go in classes by their reach, as a surface has few large ones."""
    tri = q[g].astype(np.float64)
    middle = tri.mean(axis=1)
    reach = np.linalg.norm(tri - middle[:, None], axis=2).max(axis=1)
    out = np.full(len(p), np.inf)
    for one in np.array_split(np.argsort(reach), [int(len(g) * s) for s in (0.7, 0.97, 0.999)]):
        if not len(one):
            continue
        tree, open_, k = cKDTree(middle[one]), np.arange(len(p)), 8
        while len(open_):
            k = min(k, len(one))
            far, face = tree.query(p[open_], k=[*range(1, k + 1)], workers=2)
            # (only faces that can still be nearer than what is found)
            row, col = np.nonzero(far - reach[one][face] < out[open_][:, None])
            d = on_triangles(p[open_][row].astype(np.float64), tri[one[face[row, col]]])
            np.minimum.at(out, open_[row], d)
            open_ = open_[out[open_] > far[:, -1] - reach[one[-1]]] if k < len(one) else open_[:0]
            k *= 3
    return out


def surface(a: Path, b: Path) -> dict:
    (p, f), (q, g) = nib.freesurfer.read_geometry(a), nib.freesurfer.read_geometry(b)
    out = {"kind": "surface", "vertices": [len(p), len(q)]}
    if p.shape == q.shape and np.array_equal(f, g):
        d = np.linalg.norm(p - q, axis=1)
        out |= {
            "mesh": "the same",
            "mean_mm": float(d.mean()),
            "p95_mm": float(np.percentile(d, 95)),
            "largest_mm": float(d.max()),
        }
        return out
    # (a point of one mesh lies between those of the other: the nearest place ON the other surface counts, not its nearest point)
    d = np.concatenate([to_surface(p, q, g), to_surface(q, p, f)])
    return out | {
        "mesh": "another",
        "mean_mm": float(d.mean()),
        "p95_mm": float(np.percentile(d, 95)),
        "largest_mm": float(d.max()),
    }


def values(a: Path, b: Path) -> dict:
    def read(p: Path) -> np.ndarray:
        if p.suffix in (".mgh", ".mgz"):
            return np.asarray(nib.load(p).dataobj).ravel()
        return nib.freesurfer.read_morph_data(p)

    x, y = read(a), read(b)
    if x.shape != y.shape:
        return {
            "kind": "values",
            "vertices": [len(x), len(y)],
            "means": [float(x.mean()), float(y.mean())],
        }
    d = np.abs(x - y)
    return {
        "kind": "values",
        "vertices": [len(x), len(y)],
        "differ": int((d > 0).sum()),
        "mean_difference": float(d.mean()),
        "means": [float(x.mean()), float(y.mean())],
    }


def annotation(a: Path, b: Path) -> dict:
    x, y = nib.freesurfer.read_annot(a)[0], nib.freesurfer.read_annot(b)[0]
    if x.shape != y.shape:
        return {"kind": "annotation", "vertices": [len(x), len(y)]}
    return {"kind": "annotation", "vertices": [len(x), len(y)], "differ": int((x != y).sum())}


def label(a: Path, b: Path) -> dict:
    x, y = set(nib.freesurfer.read_label(a).tolist()), set(nib.freesurfer.read_label(b).tolist())
    return {"kind": "label", "vertices": [len(x), len(y)], "common": len(x & y)}


def table(a: Path, b: Path) -> dict:
    """The rows' numbers and the measures of the head."""

    def read(p: Path) -> dict[str, float]:
        out, columns = {}, None
        for line in p.read_text(errors="replace").splitlines():
            if m := re.match(r"# Measure (\S+?), (\S+?), .*, ([-\d.e+]+), \S+$", line):
                out[f"measure {m[1]}.{m[2]}"] = float(m[3])
            elif line.startswith("# ColHeaders"):
                columns = line.split()[2:]
            elif columns and line and not line.startswith("#"):
                words = line.split()
                name = words[columns.index("StructName")] if "StructName" in columns else words[0]
                for c, w in zip(columns, words, strict=False):
                    if c not in ("StructName", "Index", "SegId"):
                        out[f"{name} {c}"] = float(w)
        return out

    x, y = read(a), read(b)
    keys = sorted(set(x) & set(y))
    relative = [abs(x[k] - y[k]) / max(abs(y[k]), 1e-9) for k in keys if y[k]]
    volumes = [
        abs(x[k] - y[k]) / y[k] for k in keys if y[k] and k.endswith(("Volume_mm3", "GrayVol"))
    ]
    out = {
        "kind": "table",
        "values": len(keys),
        "only_one": len(set(x) ^ set(y)),
        # (a region without a vertex has no number in both runs)
        "differ": sum(x[k] != y[k] and not (x[k] != x[k] and y[k] != y[k]) for k in keys),
    }
    if relative:
        out |= {
            "median_percent": 100 * float(np.median(relative)),
            "p95_percent": 100 * float(np.percentile(relative, 95)),
        }
    if volumes:
        out["volumes_median_percent"] = 100 * float(np.median(volumes))
    thick = [k for k in keys if k.endswith(" ThickAvg")]
    if thick:
        far = {k.split()[0]: x[k] - y[k] for k in thick}
        worst = max(far, key=lambda k: abs(far[k]))
        out["thickness"] = {
            "regions": len(far),
            "mean_mm": float(np.mean(np.abs(list(far.values())))),
            "bias_mm": float(np.mean(list(far.values()))),
            "largest_mm": far[worst],
            "where": worst,
            "correlation": float(np.corrcoef([x[k] for k in thick], [y[k] for k in thick])[0, 1]),
        }
    return out


def compare(a: Path, b: Path) -> dict:
    out: dict = {"missing": [], "more": [], "files": {}}

    def names(p: Path) -> set[str]:
        return {str(f.relative_to(p)) for f in p.rglob("*") if f.is_file() or f.is_symlink()}

    x, y = names(a), names(b)
    out["missing"], out["more"] = sorted(y - x), sorted(x - y)
    for name in sorted(x & y):
        p, q = a / name, b / name
        folder, last = name.split("/")[0], p.name
        try:
            if folder == "mri" and last.endswith(".mgz"):
                out["files"][name] = volume(p, q)
            elif folder == "surf" and SURFACE.match(last):
                out["files"][name] = surface(p, q)
            elif folder == "surf" and VALUES.match(last):
                out["files"][name] = values(p, q)
            elif last.endswith(".annot"):
                out["files"][name] = annotation(p, q)
            elif last.endswith(".label"):
                out["files"][name] = label(p, q)
            elif last.endswith(".stats") and folder == "stats":
                out["files"][name] = table(p, q)
        except Exception as e:
            out["files"][name] = {"kind": "error", "text": f"{type(e).__name__}: {e}"}
    return out


def short(c: dict | None) -> str:
    if not c:
        return "-"
    k = c["kind"]
    if k == "volume":
        if "shape" in c:
            return f"other shapes {c['shape']}"
        if not c["differ"]:
            return "the same"
        text = f"{100 * c['differ'] / c['voxels']:.3f} % of the voxels"
        if "dice" in c:
            return text + f", Dice {c['dice']['mean']:.4f} (least {c['dice']['least']:.3f})"
        return text + f", mean {c['mean_difference']:.4f}, largest {c['largest']:.4g}"
    if k == "surface":
        n = c["vertices"]
        same = "" if c["mesh"] == "the same" else f"another mesh ({n[0]} / {n[1]}), "
        return (
            "the same"
            if c["largest_mm"] == 0
            else same
            + f"mean {c['mean_mm']:.4f} mm, 95 % {c['p95_mm']:.4f}, largest {c['largest_mm']:.3f}"
        )
    if k == "values":
        if "differ" not in c:
            return f"another mesh, means {c['means'][0]:.4f} / {c['means'][1]:.4f}"
        return (
            "the same"
            if not c["differ"]
            else f"mean difference {c['mean_difference']:.5f} (mean {c['means'][1]:.4f})"
        )
    if k == "annotation":
        return (
            f"another mesh {c['vertices']}"
            if "differ" not in c
            else (
                "the same" if not c["differ"] else f"{c['differ']} of {c['vertices'][0]} vertices"
            )
        )
    if k == "label":
        return (
            "the same"
            if c["common"] == c["vertices"][0] == c["vertices"][1]
            else f"{c['vertices'][0]} / {c['vertices'][1]} vertices, {c['common']} in both"
        )
    if k == "table":
        if not c["differ"] and not c["only_one"]:
            return "the same"
        return (
            f"{c['differ']} of {c['values']} values, median {c.get('median_percent', 0):.2f} %, 95 % {c.get('p95_percent', 0):.1f} %"
            + (f", {c['only_one']} in one only" if c["only_one"] else "")
            + (
                "; thickness by region: mean difference {mean_mm:.4f} mm, largest {largest_mm:.3f} ({where}), r {correlation:.4f}".format(
                    **c["thickness"]
                )
                if "thickness" in c
                else ""
            )
        )
    return c.get("text", "")


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("ours", type=Path)
    p.add_argument("theirs", type=Path)
    p.add_argument("--against", type=Path)
    p.add_argument("--out", type=Path)
    p.add_argument("--only")
    a = p.parse_args()
    first = compare(a.ours, a.theirs)
    second = compare(a.against, a.theirs) if a.against else {"files": {}}
    print("missing:", first["missing"])
    print("more:", first["more"])
    for name, c in first["files"].items():
        if a.only and not re.search(a.only, name):
            continue
        line = f"{name}: {short(c)}"
        print(
            line
            + (f"   || FreeSurfer's own: {short(second['files'].get(name))}" if a.against else "")
        )
    if a.out:
        a.out.write_text(json.dumps({"ours": first, "freesurfer": second}, indent=1))


if __name__ == "__main__":
    main()
