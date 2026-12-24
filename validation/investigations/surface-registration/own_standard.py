# SPDX-License-Identifier: Apache-2.0
"""``python -P own_standard.py make|measure <name> --by <method>`` and ``python -P own_standard.py heads [GROUP ...]``: an experiment,
a standard for fsLR of larmorx's own, with more in it than the average sulcal depth.

``make`` averages the sixty people of ``standard_heads.py`` (public domain, chosen by a rule before anything was measured,
never measured themselves), laid on fsLR by ``<method>``, on its sphere of 164,000 points
(``smriprep/<L|R>.<name>-<map>.shape.gii``):

- ``sulc``: the sulcal depth (each person's brought to mean 0 and spread 1 over the cortex);
- ``weight``: how much a place counts: 1 / (v + the middle v), v the variance of the sulcal depth between people there
  (smoothed), largest 1. Where people's folds differ, agreement says little (FreeSurfer's registration weighs its atlas
  by the variance too: Fischl and others 1999);
- ``amount``: the amount of cortex: the logarithm of the middle surface's area over the sphere's before any
  registration, smoothed, spread 1;
- ``curv``: the curvature without its extreme values, spread 1.

``measure`` averages the cortex's own measure on the sphere (``<L|R>.<name>.f32``: six single-precision numbers a point, the
symmetric matrix ``xx xy xz yy yz zz``): how large the sphere draws a small disc of the middle surface, in every direction
(``crates/larmorx-surface-registration/src/metric.rs``). With it the price on distortion begins from the person's cortex as
it lies against the average person's, not from the sphere FreeSurfer drew.

A person whose registration warns gives nothing. ``heads`` writes each head's own amount of cortex, curvature and middle
surface (``<head>/<L|R>/amount.shape.gii``, ``curv.shape.gii``, ``middle.surf.gii``) for the heads that are to be
registered with them::

    python -P ours.py ours --heads standard
    python -P own_standard.py make s1 --by ours; python -P own_standard.py heads table drawn
    python -P ours.py three --heads drawn --reference-weight s1-weight --also amount:s1-amount --also curv:s1-curv \\
        -- --importance 1,0.25,0.25 --shape 0.65 --area 0.65
    python -P own_standard.py make s2 --by three; python -P own_standard.py measure m1 --by ours
    python -P ours.py own --heads drawn --reference-weight s2-weight --also curv:s2-curv --measure m1 \\
        -- --cortex-measure 0.5,4 --importance 1,0.25 --shape 0.8 --area 0.8
"""

from __future__ import annotations

import argparse
import json
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from common import (
    HEMIS,
    STANDARD,
    WORK,
    Locator,
    folder,
    load_head,
    named,
    on_sphere,
    read_surface,
    ref_sphere,
    sample,
    vertex_areas,
    write_map,
    write_surface,
)
from own_reference import own_map


def smooth(values: np.ndarray, faces: np.ndarray, times: int) -> np.ndarray:
    """Each vertex the mean of itself and its neighbours, ``times`` times over."""
    a, b = faces.ravel(), faces[:, [1, 2, 0]].ravel()
    both, near = np.r_[a, b], np.r_[b, a]
    count = np.bincount(both, minlength=len(values)) + 1
    for _ in range(times):
        values = (values + np.bincount(both, values[near], len(values))) / count
    return values


def amount(head: str, hemi: str) -> np.ndarray:
    h = load_head(head, hemi)
    known = h.maps["cortex"]
    middle, sphere = (
        np.maximum(smooth(vertex_areas(p, h.faces), h.faces, 40), 1e-6)
        for p in (h.maps["middle"].astype(float), on_sphere(h.sphere))
    )
    v = np.log2(middle / sphere)
    v = np.clip(v, *np.percentile(v[known], [0.5, 99.5]))
    v[~known] = np.median(v[known])
    return (v - v[known].mean()) / v[known].std()


def given(head: str, hemi: str, method: str):
    """One person's maps on the standard's sphere and where they have cortex; none after a warning."""
    done = json.loads((folder(head, hemi) / f"{method}.json").read_text(encoding="utf-8"))
    if "warning" in done["printed"]:
        return None
    query, _ = read_surface(ref_sphere(hemi))
    moved, faces = read_surface(folder(head, hemi) / f"{method}.surf.gii")
    face, weight = Locator(moved, faces).find(query)
    h = load_head(head, hemi)
    cortex, sulc = h.maps["cortex"], h.maps["sulc"]
    sulc = (sulc - sulc[cortex].mean()) / sulc[cortex].std()
    maps = {"sulc": sulc, "amount": amount(head, hemi), "curv": own_map(head, hemi, "curv")}
    known = sample(cortex.astype(float), faces, face, weight) > 0.999
    return {k: sample(v, faces, face, weight).astype(np.float32) for k, v in maps.items()}, known


def drawn_size(sphere: np.ndarray, cortex: np.ndarray, faces: np.ndarray) -> np.ndarray:
    """The measure at each vertex (``larmorx_surface_registration::metric::measure``)."""
    p = on_sphere(sphere, 1.0)
    a, b, c = (cortex[faces[:, k]] for k in range(3))
    e1, e2 = b - a, c - a
    g11, g12, g22 = (np.einsum("ij,ij->i", x, y) for x, y in ((e1, e1), (e1, e2), (e2, e2)))
    det = np.maximum(g11 * g22 - g12**2, 1e-12)
    area = 0.5 * np.sqrt(det)
    a, b, c = (p[faces[:, k]] for k in range(3))
    p1, p2 = b - a, c - a
    out, whole = np.zeros((len(p), 6)), np.bincount(faces.ravel(), np.repeat(area, 3), len(p))
    for m, (i, j) in enumerate(((0, 0), (0, 1), (0, 2), (1, 1), (1, 2), (2, 2))):
        v = g22 * p1[:, i] * p1[:, j] + g11 * p2[:, i] * p2[:, j]
        v -= g12 * (p1[:, i] * p2[:, j] + p2[:, i] * p1[:, j])
        out[:, m] = np.bincount(faces.ravel(), np.repeat(v * area / det, 3), len(p))
    return out / np.maximum(whole, 1e-12)[:, None] * area.sum() / (4 * np.pi)


def own_measure(head: str, hemi: str, method: str):
    """One person's measure at the standard's points, and where they have cortex; none after a warning."""
    done = json.loads((folder(head, hemi) / f"{method}.json").read_text(encoding="utf-8"))
    if "warning" in done["printed"]:
        return None
    h = load_head(head, hemi)
    moved, faces = read_surface(folder(head, hemi) / f"{method}.surf.gii")
    size = drawn_size(moved, h.maps["middle"].astype(float), faces)
    # (the largest are spikes of the surface, pressed into a point: cut)
    trace = size[:, 0] + size[:, 3] + size[:, 5]
    size *= np.minimum(1, np.percentile(trace, 99.5) / np.maximum(trace, 1e-9))[:, None]
    face, weight = Locator(moved, faces).find(read_surface(ref_sphere(hemi))[0])
    known = sample(h.maps["cortex"].astype(float), faces, face, weight) > 0.999
    return np.einsum("ijk,ij->ik", size[faces[face]], weight).astype(np.float32), known


def measure(name: str, method: str, heads: list[str], jobs: int) -> None:
    for x in HEMIS:
        with ProcessPoolExecutor(jobs) as pool:
            people = list(pool.map(own_measure, heads, [x] * len(heads), [method] * len(heads)))
        people = [p for p in people if p is not None]
        count = np.sum([p[1] for p in people], 0)
        total = np.sum([np.where(p[1][:, None], p[0], 0) for p in people], 0, dtype=np.float64)
        mean = np.where(count[:, None] > len(people) / 4, total / np.maximum(count, 1)[:, None], 0)
        mean.astype("<f4").tofile(WORK / "smriprep" / f"{x}.{name}.f32")
        size = (mean[:, 0] + mean[:, 3] + mean[:, 5])[mean[:, 0] > 0] / 2
        print(
            x,
            len(people),
            "people; size on the sphere (5, 50, 95 %)",
            np.percentile(size, [5, 50, 95]).round(2),
        )


def make(name: str, method: str, heads: list[str], jobs: int) -> None:
    for x in HEMIS:
        faces = read_surface(ref_sphere(x))[1]
        with ProcessPoolExecutor(jobs) as pool:
            people = list(pool.map(given, heads, [x] * len(heads), [method] * len(heads)))
        out = [h for h, p in zip(heads, people, strict=True) if p is None]
        people = [p for p in people if p is not None]
        known = np.array([p[1] for p in people])
        count = np.maximum(known.sum(0), 1)
        enough = known.sum(0) > len(people) / 4
        for what in ("sulc", "amount", "curv"):
            maps = np.array([p[0][what] for p in people], dtype=np.float64)
            mean = np.where(enough, (maps * known).sum(0) / count, 0)
            write_map(WORK / "smriprep" / f"{x}.{name}-{what}.shape.gii", mean, x, f"{name}_{what}")
            if what == "sulc":
                variance = ((maps - mean) ** 2 * known).sum(0) / np.maximum(count - 1, 1)
        variance = smooth(np.where(enough, variance, np.median(variance[enough])), faces, 10)
        much = 1 / (variance + np.median(variance))
        path = WORK / "smriprep" / f"{x}.{name}-weight.shape.gii"
        write_map(path, much / much.max(), x, f"{name}_weight")
        spread = np.percentile(np.sqrt(variance), [5, 50, 95]).round(2)
        print(x, len(people), "people; left out", out, "; folds' spread (5, 50, 95 %)", spread)


def own(head: str, hemi: str) -> None:
    write_map(folder(head, hemi) / "amount.shape.gii", amount(head, hemi), hemi, "amount")
    write_map(folder(head, hemi) / "curv.shape.gii", own_map(head, hemi, "curv"), hemi, "curv")
    h = load_head(head, hemi)
    write_surface(folder(head, hemi) / "middle.surf.gii", h.maps["middle"], h.faces, hemi, False)


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("step", choices=("make", "measure", "heads"))
    p.add_argument("names", nargs="*")
    p.add_argument("--by", default="ours")
    p.add_argument("--people", nargs="*", help="others than the sixty")
    p.add_argument("--jobs", type=int, default=2)
    a = p.parse_args()
    if a.step != "heads":
        people = named(a.people) if a.people else list(STANDARD)
        {"make": make, "measure": measure}[a.step](a.names[0], a.by, people, a.jobs)
        return
    whom = [(h, x) for h in named(a.names or ["drawn"]) for x in HEMIS]
    with ProcessPoolExecutor(a.jobs) as pool:
        list(pool.map(own, *zip(*whom, strict=True)))


if __name__ == "__main__":
    main()
