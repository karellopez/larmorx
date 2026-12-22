# SPDX-License-Identifier: Apache-2.0
"""A subject whose defects overlap: a surface and its sphere renumbered, the sphere folded twice.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (with the rest of this folder).

    python -P make_overlap.py <surface> <sphere> <centre vertex> <out surface> <out sphere>

Around the sphere's vertex ``<centre vertex>`` (angles measured from the sphere's mean point), the
sphere is folded along two circles: a ring (polar angles 10 to 16 degrees, mapped 10 -> 12 -> 14,
back to 12, on to 16: a Z fold, so its faces overlap) and a small disk round the centre (0 to 4
degrees, mapped 0 -> 4/3 -> 8/3 -> 4/3 -> 4 the same way). Each fold makes an ambiguous region:
the disk one defect, the ring another that, made simply connected, holds the disk. The vertices
are renumbered (the surface and the sphere alike, the faces remapped): first every vertex beyond
18 degrees in its old order, then the rest by increasing angle, so the disk's defect comes after
the surface's own defects and before the ring's. The surface keeps its positions (only renumbered).
"""

from __future__ import annotations

import sys

import nibabel.freesurfer as nfs
import numpy as np


def fold(t: np.ndarray, lo: float, w: float) -> np.ndarray:
    """The Z fold of the polar angles in [lo, lo + 3 w]: lo -> lo + 2w -> lo + w -> lo + 3w."""
    out = t.copy()
    x = t - lo
    a = (x >= 0) & (x < w)
    b = (x >= w) & (x < 2 * w)
    c = (x >= 2 * w) & (x < 3 * w)
    out[a] = lo + 2 * x[a]
    out[b] = lo + 2 * w - (x[b] - w)
    out[c] = lo + w + 2 * (x[c] - 2 * w)
    return out


def main() -> int:
    surf, sphere, centre, out_surf, out_sphere = sys.argv[1:6]
    v, f, meta = nfs.read_geometry(surf, read_metadata=True)
    q, fq, qmeta = nfs.read_geometry(sphere, read_metadata=True)
    if not np.array_equal(f, fq):
        raise SystemExit("the sphere's faces differ from the surface's")
    c0 = q.mean(0)
    p = q - c0
    r = np.linalg.norm(p, axis=1)
    u = p / r[:, None]
    d = u[int(centre)]
    t = np.degrees(np.arccos(np.clip(u @ d, -1.0, 1.0)))
    t2 = fold(fold(t, 10.0, 2.0), 0.0, 4.0 / 3.0)
    # each vertex turned in the plane of the centre and itself, its distance kept
    perp = u - (u @ d)[:, None] * d
    n = np.linalg.norm(perp, axis=1)
    n[n == 0] = 1.0
    e = perp / n[:, None]
    rad = np.radians(t2)
    q2 = c0 + r[:, None] * (np.cos(rad)[:, None] * d + np.sin(rad)[:, None] * e)
    far = np.nonzero(t >= 18.0)[0]
    near = np.nonzero(t < 18.0)[0]
    order = np.concatenate([far, near[np.argsort(t[near], kind="stable")]])
    new_of_old = np.empty(len(order), dtype=np.int64)
    new_of_old[order] = np.arange(len(order))
    f2 = new_of_old[f]
    nfs.write_geometry(out_surf, v[order], f2, volume_info=meta)
    nfs.write_geometry(out_sphere, q2[order].astype(np.float32), f2, volume_info=qmeta)
    print(f"{len(near)} vertices within 18 degrees, renumbered last")
    return 0


if __name__ == "__main__":
    sys.exit(main())
