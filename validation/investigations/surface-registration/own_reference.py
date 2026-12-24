# SPDX-License-Identifier: Apache-2.0
"""``python -P own_reference.py <method> [--name NAME] [--heads GROUP ...] [--maps curv thickness]``: average
maps of larmorx's own on fsLR's sphere (164k), from open heads and their registrations by ``<method>``,
to ``smriprep/<L|R>.<NAME>-<map>.shape.gii``; and each bench head's own map as GIFTI
(``<head>/<L|R>/<map>.shape.gii``) beside its sulcal depth.

A head's map has its extreme values cut and is brought to mean 0 and spread 1 over its cortex before
it is averaged, each vertex over the heads that have cortex there. The default heads are the fourteen
of the film that are in no other table (``new_heads.json``: public domain), so what is measured
on the six recorded heads and on the forty's table never saw itself. Used as a second map::

    python -P own_reference.py ours --name own1
    python -P ours.py two --also curv:own1-curv -- --importance 1,0.5
"""

from __future__ import annotations

import argparse

import numpy as np
from common import (
    DRAWN,
    FILM,
    HEADS,
    HEMIS,
    NEW,
    TABLE,
    WORK,
    Locator,
    folder,
    load_head,
    named,
    read_surface,
    ref_sphere,
    sample,
    write_map,
)

DONORS = [h for h in FILM if h not in TABLE]


def own_map(head: str, hemi: str, what: str) -> np.ndarray:
    """A head's map without its extreme values, mean 0 and spread 1 over the cortex."""
    h = load_head(head, hemi)
    known, v = h.maps["cortex"], h.maps[what]
    v = np.clip(v, *np.percentile(v[known], [0.5, 99.5]))
    return (v - v[known].mean()) / v[known].std()


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("method")
    p.add_argument("--name", default="own")
    p.add_argument("--heads", nargs="*")
    p.add_argument("--maps", nargs="+", default=["curv"])
    a = p.parse_args()
    donors = named(a.heads) if a.heads else DONORS
    for what in a.maps:
        for x in HEMIS:
            query = read_surface(ref_sphere(x))[0]
            total, count = np.zeros(len(query)), np.zeros(len(query))
            for head in donors:
                moved, faces = read_surface(folder(head, x) / f"{a.method}.surf.gii")
                face, weight = Locator(moved, faces).find(query)
                known = load_head(head, x).maps["cortex"].astype(float)
                known = sample(known, faces, face, weight) > 0.999
                total += np.where(known, sample(own_map(head, x, what), faces, face, weight), 0)
                count += known
            mean = np.where(count > 0, total / np.maximum(count, 1), 0)
            write_map(
                WORK / "smriprep" / f"{x}.{a.name}-{what}.shape.gii", mean, x, f"{a.name}_{what}"
            )
            print(what, x, len(donors), "heads; spread of the average", round(float(mean.std()), 3))
        for head in (*HEADS, *NEW, *DRAWN):
            for x in HEMIS:
                path = folder(head, x) / f"{what}.shape.gii"
                write_map(path, own_map(head, x, what), x, what)


if __name__ == "__main__":
    main()
