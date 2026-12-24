# SPDX-License-Identifier: Apache-2.0
"""``python -P own_standard.py [--heads GROUP ...]``: an experiment, more of the standard than its average sulcal depth.
From the forty new people (without the two of ``tables.FAILED``) laid on fsLR by ``ours``, on its
sphere of 164,000 points (``smriprep/<L|R>.<name>.shape.gii``):

- ``var-w2``: how much a place of the standard counts: 1 / (v + the middle v), v the variance of the sulcal
  depth between people there (smoothed), largest 1. Where people's folds differ, agreement says little
  (FreeSurfer's registration weighs its atlas by the variance too: Fischl and others 1999);
- ``own40-density``: the amount of cortex: the logarithm of the middle surface's area over the
  sphere's before any registration, smoothed, spread 1, averaged.

And each head's own amount of cortex (``<head>/<L|R>/density.shape.gii``) for the heads asked for (default: the people of
``drawn_heads.py``, who gave nothing to the averages). With the curvature of ``own_reference.py ours --name own1``::

    python -P ours.py combined --heads drawn --reference-weight var-w2 --also density:own40-density \\
        --also curv:own1-curv -- --importance 1,0.25,0.25 --shape 0.65 --area 0.65
"""

from __future__ import annotations

import argparse

import numpy as np
from common import (
    HEMIS,
    NEW,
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
)
from tables import FAILED

DONORS = [h for h in NEW if h not in FAILED]


def smooth(values: np.ndarray, faces: np.ndarray, times: int) -> np.ndarray:
    """Each vertex the mean of itself and its neighbours, ``times`` times over."""
    a, b = faces.ravel(), faces[:, [1, 2, 0]].ravel()
    both, near = np.r_[a, b], np.r_[b, a]
    count = np.bincount(both, minlength=len(values)) + 1
    for _ in range(times):
        values = (values + np.bincount(both, values[near], len(values))) / count
    return values


def density(head: str, hemi: str) -> np.ndarray:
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


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--heads", nargs="*", default=["drawn"])
    a = p.parse_args()
    for x in HEMIS:
        query, faces = read_surface(ref_sphere(x))
        folds, amounts, known = [], [], []
        for head in DONORS:
            h = load_head(head, x)
            cortex, sulc = h.maps["cortex"], h.maps["sulc"]
            moved, own = read_surface(folder(head, x) / "ours.surf.gii")
            face, weight = Locator(moved, own).find(query)
            sulc = (sulc - sulc[cortex].mean()) / sulc[cortex].std()
            folds.append(sample(sulc, own, face, weight))
            amounts.append(sample(density(head, x), own, face, weight))
            known.append(sample(cortex.astype(float), own, face, weight) > 0.999)
        folds, amounts, known = (np.array(v) for v in (folds, amounts, known))
        count = np.maximum(known.sum(0), 1)
        enough = known.sum(0) > 5
        mean = (folds * known).sum(0) / count
        variance = ((folds - mean) ** 2 * known).sum(0) / np.maximum(count - 1, 1)
        variance = np.where(enough, variance, np.median(variance[enough]))
        variance = smooth(variance, faces, 10)
        much = 1 / (variance + np.median(variance))
        write_map(WORK / "smriprep" / f"{x}.var-w2.shape.gii", much / much.max(), x, "var-w2")
        amount = np.where(enough, (amounts * known).sum(0) / count, 0)
        write_map(WORK / "smriprep" / f"{x}.own40-density.shape.gii", amount, x, "own40-density")
        spread = np.percentile(np.sqrt(variance), [5, 50, 95]).round(2)
        print(x, len(DONORS), "heads; the folds' spread between them (5, 50, 95 %)", spread)
    for head in named(a.heads):
        for x in HEMIS:
            write_map(folder(head, x) / "density.shape.gii", density(head, x), x, "density")


if __name__ == "__main__":
    main()
