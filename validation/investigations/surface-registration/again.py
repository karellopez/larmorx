# SPDX-License-Identifier: Apache-2.0
"""``python -P again.py <method> ...``: the same person twice. Each of the six heads has surfaces from
two streams of recon-all (classic, v8), made from the same image and in the same space, and each was
registered on its own. For each point of the standard (fsLR, 32k vertices) inside both cortex
masks: how far apart (mm, in the head) the two results put it on the middle surface. The surfaces
themselves differ a little, so no method reaches 0. No correlation of folds is in it, and no
other head. ``results/again.json``."""

from __future__ import annotations

import sys

import numpy as np
from common import HEADS, HEMIS, WORK, Locator, folder, load_head, read_surface, sample, save_json
from measure import target


def points(head: str, hemi: str, method: str) -> tuple[np.ndarray, np.ndarray]:
    """Where the standard's vertices lie in the head, and which of them are cortex there."""
    h = load_head(head, hemi)
    moved, faces = read_surface(folder(head, hemi) / f"{method}.surf.gii")
    face, weight = Locator(moved, faces).find(target(hemi)[0])
    cortex = sample(h.maps["cortex"].astype(float), faces, face, weight) > 0.999
    return np.einsum("ijk,ij->ik", h.maps["middle"][faces[face]], weight), cortex


def main() -> None:
    out: dict = {}
    for method in sys.argv[1:]:
        for head in HEADS:
            for hemi in HEMIS:
                names = (head, f"{head}-v8")
                if not all((folder(n, hemi) / f"{method}.surf.gii").is_file() for n in names):
                    continue
                (a, one), (b, other) = (points(n, hemi, method) for n in names)
                known = target(hemi)[1] & one & other
                mm = np.linalg.norm(a - b, axis=1)[known]
                out.setdefault(method, {})[f"{head} {hemi}"] = {
                    "mean": float(mm.mean()),
                    "middle": float(np.median(mm)),
                    "p95": float(np.percentile(mm, 95)),
                }
        rows = out.get(method, {}).values()
        if rows:
            print(
                method,
                len(rows),
                {k: round(np.mean([r[k] for r in rows]), 2) for k in ("mean", "middle", "p95")},
            )
    save_json(WORK / "results" / "again.json", out)


if __name__ == "__main__":
    main()
