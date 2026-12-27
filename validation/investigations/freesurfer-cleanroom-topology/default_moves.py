# SPDX-License-Identifier: Apache-2.0
"""What ``mris_fix_topology``'s clean room changes by default (FS-1756: the faces that cross in FreeSurfer's file drawn apart), on recon-all's
recorded hemispheres: which vertices move, how far, at which defects, and whether they come nearer to the edge the image shows.

    python -P default_moves.py --program '<command line of larmorx>' [--scratch <folder>] [--heads ...] [--threads 4]

A vertex's distance from the edge is told by the image: the brain's intensity where it lies (trilinear) less the middle between white and gray
there, which is the median intensity at the vertices within 10 mm that neither program moved (``off``: its mean size over the moved vertices, in FreeSurfer's
file and in larmorx's).
"""

from __future__ import annotations

import argparse
import os
import sys
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np
from nibabel.affines import apply_affine
from scipy.ndimage import map_coordinates
from scipy.spatial import cKDTree

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import beside  # noqa: E402


def defects(surf: Path, hemi: str) -> np.ndarray:
    """Per vertex of the given surface its defect's number (from 1; 0: none), the border's vertices with the defect's."""
    return np.rint(nib.freesurfer.read_morph_data(surf / f"{hemi}.defect_borders")).astype(int)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--program", required=True)
    ap.add_argument("--scratch")
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--heads", default=",".join(beside.t.HEADS))
    args = ap.parse_args()
    print("| hemisphere | vertices moved | mean, farthest (mm) | at defects | outside them | off before | off after |\n|---|---|---|---|---|---|---|")  # fmt: skip
    for head in args.heads.split(","):
        for hemi in beside.t.sp.HEMIS:
            kept = beside.t.sp.recorded(head)
            with tempfile.TemporaryDirectory(dir=args.scratch) as home:
                sub = beside.subject(Path(home), head, hemi)
                argv = [*beside.recon_call([], args.threads), beside.t.HEADS[head], hemi]

                os.environ["LARMORX_UPSTREAM_DEFECTS"] = "fix"
                status, text, _ = beside.ours(args.program, Path(home), sub / "scripts", argv, args.threads)  # fmt: skip
                if status:
                    raise SystemExit(text[-500:])
                ours, _ = nib.freesurfer.read_geometry(sub / "surf" / f"{hemi}.orig.premesh")
                label = defects(sub / "surf", hemi)
            theirs, _ = nib.freesurfer.read_geometry(kept / "surf" / f"{hemi}.orig.premesh")
            image = nib.load(kept / "mri" / "brain.mgz")
            data, to = np.asarray(image.dataobj, float), np.linalg.inv(image.header.get_vox2ras_tkr())  # fmt: skip
            at = lambda p, d=data, m=to: map_coordinates(d, apply_affine(m, p).T, order=1)  # noqa: E731
            far = np.linalg.norm(ours - theirs, axis=1)
            moved = np.nonzero(far > 0)[0]
            # the vertices outside every defect come first, in the given surface's order; a border's lie among them
            given = nib.freesurfer.read_geometry(kept / "surf" / f"{hemi}.orig.nofix")[0]
            inside = np.rint(nib.freesurfer.read_morph_data(kept / "surf" / f"{hemi}.defect_labels")) > 0  # fmt: skip
            outside = np.nonzero(~inside)[0]
            rest = cKDTree(given[label > 0])
            own = label[label > 0]
            if len(moved) == 0:
                print(f"| {head} {hemi} | 0 | | | | | |", flush=True)
                continue
            gap, which = rest.query(theirs[moved])
            near = (moved >= len(outside)) | (gap < 5)
            still = np.nonzero(far == 0)[0]
            around = cKDTree(theirs[still]).query_ball_point(theirs[moved], 10)
            level = at(theirs[still])
            middle = np.array([np.median(level[a]) for a in around])
            before, after = (np.abs(at(p[moved]) - middle).mean() for p in (theirs, ours))
            print(f"| {head} {hemi} | {len(moved)} | {far[moved].mean():.2f}, {far.max():.2f} | {near.sum()} at {len(set(own[which[near]]))} of {label.max()} | {(~near).sum()} | {before:.1f} | {after:.1f} |", flush=True)  # fmt: skip
    return 0


if __name__ == "__main__":
    sys.exit(main())
