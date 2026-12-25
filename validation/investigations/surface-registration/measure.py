# SPDX-License-Identifier: Apache-2.0
"""``python -P measure.py <method> ... [--out FILE]``: the numbers of each registration
(``heads/<head>/<L|R>/<method>.surf.gii``), all on fsLR's mesh of 32k vertices, the one fMRIPrep's
CIFTI files use, inside its cortex mask.

Of each hemisphere:

- ``fit``: the correlation of the sulcal depth with fsLR's reference map (what every method raises);
- ``place``: where in the head the points of the standard come to lie: the head's middle surface at
  fsLR's vertices, laid on fsLR's own average middle surface by the best affine transform; the mean
  distance left (mm). No method saw a position in the head: a registration that lays the wrong folds
  on each other shows here. (The average surface was made with FreeSurfer's registration as its start: an
  offset that every head shares with it counts for FreeSurfer; ``apart`` below has no template in it);
- ``amount``: how much of the head's cortex each point of the standard gets: the logarithm to base 2 of
  the middle surface's area at fsLR's vertices over the average head's (fsLR's ``vaavg`` map), less its
  middle value, mean size. A distortion that the head did not ask for shows here;
- ``folded``: triangles turned over that the sphere did not have turned over before; ``folded_all``;
- ``area_*``, ``shape_*``: how far each triangle's area and shape changed from the sphere before the
  registration: the absolute logarithm to base 2 of the area ratio, and of the larger over the
  smaller stretch (1: doubled or halved), each triangle counted by its area: mean, 95 % and 99 %
  below, the largest (of the triangles above a hundredth of the middle size: in smaller ones the
  file's single precision decides).

Of each pair of heads (15 a hemisphere), where both have cortex:

- ``sulc``, ``curv``: the correlation of the two heads' folds (the curvature without its extreme values);
- ``thickness``, ``contrast`` (the grey-white contrast): the same for maps no method saw, after
  what each head's own folding explains of them is taken away (a second-degree fit on its sulcal
  depth and curvature). Without that they rise with any better match of folds, the wrong ones
  included: the cortex is thicker on every gyrus. ``thickness_raw``, ``contrast_raw``: before;
- ``apart``: the distance (mm) between the same point of the standard in the two heads, after the best affine
  transform of the one's middle surface onto the other's (the mean of both directions);
- ``aparc``, ``a2009s``: the share of the cortex where both heads have the same parcel. FreeSurfer drew
  these parcels with its own registration, so they favour it;
- ``drawn``, ``drawn_dice`` (the people of ``drawn_heads.py``): the same for the parcels drawn by hand, and
  the mean over the 31 parcels of twice the area both share over the sum of their two areas (every
  parcel counts alike, the small ones too); ``dice``: that for each parcel, in ``prepare.DKT``'s order.

``distance``: how far apart (mm on the sphere of 100 mm) two methods put the same vertex.

``--shift A B``: for a map on the standard made with ``A`` and one made with ``B``: at each point of the
standard, the cortex that ``A`` lays there and where ``B`` lays it. Of each person the distance (``each``); and
the mean of those movements over all people (``shared``): what an average of many people's maps moves by.
"""

from __future__ import annotations

import argparse
import itertools
from functools import lru_cache

import nibabel as nb
import numpy as np
from common import (
    HEADS,
    HEMIS,
    RADIUS,
    WORK,
    Locator,
    distortion,
    face_volumes,
    folder,
    fslr,
    load_head,
    named,
    on_sphere,
    read_map,
    read_surface,
    ref_sphere,
    ref_sulc,
    sample,
    sample_label,
    save_json,
    vertex_areas,
)

SEEN = ("sulc", "curv")
UNSEEN = ("thickness", "contrast")
PARCELS = ("aparc", "a2009s", "drawn")


@lru_cache
def target(hemi: str):
    """fsLR's 32k sphere, its cortex mask and the reference sulcal map on it."""
    xyz, _ = read_surface(fslr(hemi, "sphere"))
    mask = nb.load(fslr(hemi, "roi")).darrays[0].data > 0
    big, faces = read_surface(ref_sphere(hemi))
    face, weight = Locator(big, faces).find(xyz)
    return xyz, mask, sample(read_map(ref_sulc(hemi)), faces, face, weight)


def unfolded(values: np.ndarray, sulc: np.ndarray, curv: np.ndarray, known: np.ndarray):
    """``values`` less their second-degree fit on the head's own sulcal depth and curvature."""
    s = (sulc - sulc[known].mean()) / sulc[known].std()
    # the curvature's few extreme values (thin triangles) are cut
    c = np.clip((curv - curv[known].mean()) / curv[known].std(), -3, 3)
    fit = np.stack([np.ones_like(s), s, c, s * s, s * c, c * c], axis=1)
    return values - fit @ np.linalg.lstsq(fit[known], values[known], rcond=None)[0]


@lru_cache
def head_of(head: str, hemi: str):
    """A head with its curvature's extreme values cut (one vertex in two hundred at each end): a spike of
    the surface has some a hundred times the others', and one of them would decide a correlation."""
    h = load_head(head, hemi)
    curv = h.maps["curv"]
    h.maps["curv"] = np.clip(curv, *np.percentile(curv[h.maps["cortex"]], [0.5, 99.5]))
    return h


@lru_cache
def middle_of(hemi: str) -> np.ndarray:
    return read_surface(fslr(hemi, "middle"))[0]


def place(points: np.ndarray, hemi: str, known: np.ndarray) -> float:
    to = middle_of(hemi)[known]
    base = np.c_[points[known], np.ones(known.sum())]
    left = base @ np.linalg.lstsq(base, to, rcond=None)[0] - to
    return float(np.linalg.norm(left, axis=1).mean())


@lru_cache
def average_area(hemi: str) -> tuple[np.ndarray, np.ndarray]:
    return read_map(fslr(hemi, "area")), read_surface(fslr(hemi, "sphere"))[1]


def amount(points: np.ndarray, hemi: str, known: np.ndarray) -> float:
    average, faces = average_area(hemi)
    ratio = np.log2(np.maximum(vertex_areas(points, faces), 1e-3) / np.maximum(average, 1e-3))
    return float(np.abs(ratio[known] - np.median(ratio[known])).mean())


def correlation(a: np.ndarray, b: np.ndarray) -> float:
    return float(np.corrcoef(a, b)[0, 1])


def quantile(values: np.ndarray, weight: np.ndarray, q: float) -> float:
    order = np.argsort(values)
    total = np.cumsum(weight[order])
    return float(values[order][np.searchsorted(total, q * total[-1])])


def hemisphere(head: str, hemi: str, method: str) -> tuple[dict, dict]:
    """The numbers of one hemisphere and its maps on fsLR's mesh."""
    h = head_of(head, hemi)
    moved, faces = read_surface(folder(head, hemi) / f"{method}.surf.gii")
    assert np.array_equal(faces, h.faces)
    xyz, mask, reference = target(hemi)
    face, weight = Locator(moved, faces).find(xyz)
    unseen = [k for k in UNSEEN if k in h.maps]
    maps = {k: sample(h.maps[k], faces, face, weight) for k in (*SEEN, *unseen)}
    maps |= {k: sample_label(h.maps[k], faces, face, weight) for k in PARCELS if k in h.maps}
    maps["cortex"] = sample(h.maps["cortex"].astype(float), faces, face, weight) > 0.999
    known = mask & maps["cortex"]
    for k in unseen:
        maps[f"{k}_raw"] = maps[k]
        maps[k] = unfolded(maps[k], maps["sulc"], maps["curv"], known)
    middle = np.einsum("ijk,ij->ik", h.maps["middle"][faces[face]], weight)
    j0, _, _ = distortion(h.sphere, h.sphere, faces)
    before = face_volumes(h.sphere, faces) <= 0
    after = face_volumes(moved, faces) <= 0
    j, r, share = distortion(h.sphere, moved, faces)
    good = ~before & ~after & (share > 0) & (j0 > 0)
    area, shape = np.abs(np.log2(np.abs(j[good]))), np.log2(r[good])
    share = share[good]
    maps["middle"] = middle
    out = {
        "fit": correlation(maps["sulc"][mask], reference[mask]),
        "place": place(middle, hemi, known),
        "amount": amount(middle, hemi, known),
        "folded": int((after & ~before).sum()),
        "folded_all": int(after.sum()),
        "folded_before": int(before.sum()),
    }
    for name, v in (("area", area), ("shape", shape)):
        out[f"{name}_mean"] = float(np.average(v, weights=share))
        out[f"{name}_p95"] = quantile(v, share, 0.95)
        out[f"{name}_p99"] = quantile(v, share, 0.99)
        out[f"{name}_max"] = float(v[share > 0.01 * np.median(share)].max())
    return out, maps


@lru_cache
def point_areas(hemi: str) -> np.ndarray:
    """How much of the average head's cortex each point of fsLR stands for."""
    return average_area(hemi)[0]


def left(one: np.ndarray, other: np.ndarray) -> float:
    """The mean distance from ``one``'s points to ``other``'s after the best affine transform."""
    base = np.c_[one, np.ones(len(one))]
    fit = np.linalg.solve(base.T @ base, base.T @ other)
    return float(np.linalg.norm(base @ fit - other, axis=1).mean())


def dice(a: np.ndarray, b: np.ndarray, area: np.ndarray) -> np.ndarray:
    """Of each of the 31 parcels: twice the shared area over the sum of both."""
    known = 31
    size = [np.bincount(v[v >= 0], area[v >= 0], known) for v in (a, b)]
    same = (a == b) & (a >= 0)
    return 2 * np.bincount(a[same], area[same], known) / np.maximum(size[0] + size[1], 1e-9)


def pairs(maps: dict[str, dict], hemi: str) -> dict[str, dict]:
    _, mask, _ = target(hemi)
    out = {}
    for a, b in itertools.combinations(maps, 2):
        both = mask & maps[a]["cortex"] & maps[b]["cortex"]
        names = (*SEEN, *UNSEEN, *(f"{k}_raw" for k in UNSEEN))
        have = [k for k in names if k in maps[a] and k in maps[b]]
        row = {k: correlation(maps[a][k][both], maps[b][k][both]) for k in have}
        have = [k for k in PARCELS if k in maps[a] and k in maps[b]]
        row |= {k: float((maps[a][k][both] == maps[b][k][both]).mean()) for k in have}
        one, other = (maps[h]["middle"][both] - maps[h]["middle"][both].mean(0) for h in (a, b))
        row["apart"] = (left(one, other) + left(other, one)) / 2
        if "drawn" in have:
            # (the medial wall and what the protocol leaves out have no parcel: not counted)
            one, other = (maps[h]["drawn"] for h in (a, b))
            either = both & ((one >= 0) | (other >= 0))
            row["drawn"] = float((one[either] == other[either]).mean())
            each = dice(one[both], other[both], point_areas(hemi)[both])
            row["drawn_dice"], row["dice"] = float(each.mean()), [round(float(v), 5) for v in each]
        out[f"{a} {b} {hemi}"] = row
    return out


def distance(head: str, hemi: str, one: str, other: str) -> dict:
    """How far apart two methods put the same vertices (mm along the sphere)."""
    d = folder(head, hemi)
    a, b = (on_sphere(read_surface(d / f"{m}.surf.gii")[0], 1.0) for m in (one, other))
    mm = RADIUS * 2 * np.arcsin(np.clip(np.linalg.norm(a - b, axis=1) / 2, 0, 1))
    mm = mm[head_of(head, hemi).maps["cortex"]]
    return {
        "mean": float(mm.mean()),
        "p95": float(np.percentile(mm, 95)),
        "max": float(mm.max()),
    }


def shift(one: str, other: str, heads) -> dict:
    """How far a map laid by ``other`` lies from the same map laid by ``one``, at each point of the standard."""
    out = {}
    for hemi in HEMIS:
        xyz, mask, _ = target(hemi)
        xyz = on_sphere(xyz, 1.0)
        moves = []
        for head in heads:
            d = folder(head, hemi)
            a, faces = read_surface(d / f"{one}.surf.gii")
            b, _ = read_surface(d / f"{other}.surf.gii")
            face, weight = Locator(a, faces).find(xyz)
            there = on_sphere(sample(on_sphere(b, 1.0), faces, face, weight), 1.0)
            moves.append((there - xyz)[mask] * RADIUS)
        moves = np.array(moves)
        each, shared = np.linalg.norm(moves, axis=2), np.linalg.norm(moves.mean(0), axis=1)
        out[hemi] = {
            "people": len(moves),
            "each": float(each.mean()),
            "each_p95": float(np.percentile(each, 95)),
            "shared": float(shared.mean()),
            "shared_p95": float(np.percentile(shared, 95)),
            "shared_max": float(shared.max()),
        }
    return out


def measure(method: str, heads=tuple(HEADS)) -> dict:
    out = {"hemispheres": {}, "pairs": {}}
    for hemi in HEMIS:
        maps = {}
        for head in heads:
            if (folder(head, hemi) / f"{method}.surf.gii").is_file():
                out["hemispheres"][f"{head} {hemi}"], maps[head] = hemisphere(head, hemi, method)
        out["pairs"] |= pairs(maps, hemi)
    return out


def means(result: dict) -> dict:
    """The mean over the hemispheres and over the pairs; folded triangles are summed."""
    out = {}
    for part in ("hemispheres", "pairs"):
        rows = list(result[part].values())
        for key in dict.fromkeys(k for r in rows for k in r if k != "dice"):
            v = [r[key] for r in rows if key in r]
            out[key] = sum(v) if key.startswith("folded") else float(np.mean(v))
    return out


COLUMNS = {
    "fit": "{:.4f}",
    "sulc": "{:.4f}",
    "curv": "{:.4f}",
    "thickness": "{:.4f}",
    "contrast": "{:.4f}",
    "thickness_raw": "{:.4f}",
    "contrast_raw": "{:.4f}",
    "place": "{:.2f}",
    "apart": "{:.3f}",
    "amount": "{:.3f}",
    "aparc": "{:.4f}",
    "a2009s": "{:.4f}",
    "drawn": "{:.4f}",
    "drawn_dice": "{:.4f}",
    "area_mean": "{:.3f}",
    "area_p95": "{:.3f}",
    "area_p99": "{:.3f}",
    "area_max": "{:.2f}",
    "shape_mean": "{:.3f}",
    "shape_p95": "{:.3f}",
    "shape_p99": "{:.3f}",
    "shape_max": "{:.2f}",
    "folded": "{:d}",
}


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("methods", nargs="*")
    p.add_argument("--heads", nargs="*", help="heads or groups of them (common.named)")
    p.add_argument("--save-as", default="{}", help="the results' names, {} the method's")
    p.add_argument("--distance", nargs=2, action="append", default=[])
    p.add_argument("--shift", nargs=2, action="append", default=[])
    a = p.parse_args()
    a.heads = named(a.heads)
    print("| method | " + " | ".join(COLUMNS) + " |\n|" + "---|" * (len(COLUMNS) + 1))
    for m in a.methods:
        result = measure(m, a.heads)
        result["means"] = means(result)
        save_json(WORK / "results" / f"{a.save_as.format(m)}.json", result)
        have = result["means"]
        row = [f.format(have[k]) if k in have else "" for k, f in COLUMNS.items()]
        print(f"| {m} | " + " | ".join(row) + " |", flush=True)
    for one, other in a.shift:
        rows = shift(one, other, a.heads)
        save_json(WORK / "results" / f"shift-{one}-{other}.json", rows)
        print(one, "to", other, rows)
    for one, other in a.distance:
        rows = {
            f"{h} {x}": distance(h, x, one, other)
            for h in a.heads
            for x in HEMIS
            if all((folder(h, x) / f"{m}.surf.gii").is_file() for m in (one, other))
        }
        save_json(WORK / "results" / f"distance-{one}-{other}.json", rows)
        mean = {k: np.mean([r[k] for r in rows.values()]) for k in ("mean", "p95", "max")}
        print(one, "to", other, {k: round(float(v), 3) for k, v in mean.items()}, len(rows))


if __name__ == "__main__":
    main()
