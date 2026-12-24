# SPDX-License-Identifier: Apache-2.0
"""``python -P lead.py <method> ... [--jobs N]``: where FreeSurfer's lead in the hand-drawn parcels lies.

The parcels of ``drawn_heads.py`` began from FreeSurfer's automatic ones: its own registration laid them, and a rater then moved
what was wrong by the folds. Of each pair of people, the cortex on which the two have different parcels is divided

- by whether the rater changed the automatic parcel there, in one of the two people at least (``changed``) or in neither (``kept``);
- by the border it lies at, the nearest one of each of the two people (half each): one that runs in a sulcus (``sulcus``: the
  sulcal depth half its spread or more below the mean), where a fold says where it belongs, or one that crosses open cortex (``open``).

Shares of the cortex, in per cent, means over all pairs: a method's lead is the sum of the differences in either division."""

from __future__ import annotations

import argparse
import itertools
from concurrent.futures import ProcessPoolExecutor

import nibabel as nb
import numpy as np
from common import DRAWN, HEADS, HEMIS, RUNS, WORK, fslr, read_surface, save_json
from measure import hemisphere, target
from prepare import DKT
from scipy.spatial import cKDTree


def automatic() -> np.ndarray:
    """The hand-drawn protocol's number of each automatic parcel (``prepare.parcels``' order); -2: it has none."""
    run, subject, _ = HEADS["ds000005"]
    listed = RUNS / run / "subjects" / subject / "label/lh.aparc.annot"
    names = [n.decode() for n in nb.freesurfer.read_annot(listed)[2]]
    return np.array([DKT.index(n) if n in DKT else -2 for n in names] + [-2])


def one(job: tuple[str, str, str]) -> dict:
    """A person's parcels on the standard, where the rater changed them, and each place's nearest border."""
    head, hemi, method = job
    _, maps = hemisphere(head, hemi, method)
    xyz, mask, _ = target(hemi)
    faces = read_surface(fslr(hemi, "sphere"))[1]
    drawn, first = maps["drawn"].astype(int), automatic()[maps["aparc"].astype(int)]
    known = mask & maps["cortex"]
    side = np.vstack([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    border = drawn[side[:, 0]] != drawn[side[:, 1]]
    border &= (drawn[side] >= 0).all(1) & known[side].all(1)
    at = np.unique(side[border])
    depth = maps["sulc"]
    deep = (depth[at] - depth[known].mean()) / depth[known].std() < -0.5
    near = cKDTree(xyz[at]).query(xyz)[1]
    return {
        "drawn": drawn,
        "known": known,
        "changed": (first != drawn) & (first >= 0),
        "sulcus": deep[near],
        "deep": float(deep.mean()),
    }


def compare(people: list[dict]) -> dict[str, float]:
    rows = []
    for a, b in itertools.combinations(people, 2):
        both = a["known"] & b["known"] & ((a["drawn"] >= 0) | (b["drawn"] >= 0))
        apart = (a["drawn"] != b["drawn"])[both]
        changed = (a["changed"] | b["changed"])[both]
        sulcus = (a["sulcus"][both].astype(float) + b["sulcus"][both]) / 2
        rows.append(
            {
                "all": apart.mean(),
                "changed": (apart & changed).mean(),
                "kept": (apart & ~changed).mean(),
                "sulcus": (apart * sulcus).mean(),
                "open": (apart * (1 - sulcus)).mean(),
                "changed_share": changed.mean(),
            }
        )
    return {k: 100 * float(np.mean([r[k] for r in rows])) for k in rows[0]}


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("methods", nargs="+")
    p.add_argument("--jobs", type=int, default=2)
    a = p.parse_args()
    out = {}
    with ProcessPoolExecutor(a.jobs) as pool:
        for method in a.methods:
            halves = []
            for x in HEMIS:
                people = list(pool.map(one, [(h, x, method) for h in DRAWN]))
                halves.append(compare(people))
                halves[-1]["borders_in_sulci"] = 100 * float(np.mean([q["deep"] for q in people]))
            out[method] = {k: (halves[0][k] + halves[1][k]) / 2 for k in halves[0]}
            print(method, {k: round(v, 2) for k, v in out[method].items()}, flush=True)
    save_json(WORK / "results" / "lead.json", out)


if __name__ == "__main__":
    main()
