# SPDX-License-Identifier: Apache-2.0
"""The voxels at which FreeSurfer's ``mri_surf2volseg`` and the candidate part (a label, or the count of second looks), found by halving the voxels
that are asked for; with the nearest vertices of each.

    CAND=<program> python -P bisect_voxels.py <seed> <which of the seed's drawn heads>
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
from pathlib import Path

import nibabel as nb
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fs
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_lines as fl
from larmorx_validation.parity import freesurfer_surf2volseg as suite
from larmorx_validation.parity.freesurfer_file_names import official

mgh = suite.mgh


def main() -> None:
    seed, which = int(sys.argv[1]), int(sys.argv[2])
    with fl.folder(suite.LINES_OF.fill) as at:
        rng = np.random.default_rng(seed)
        for _ in range(which + 1):
            line = suite.LINES_OF.draw(rng, at.where)
        at.freeze()
        words, env = fl.words_of(line)
        fs.refuse(["", *words], env)
        if "--threads" in words:
            k = words.index("--threads")
            del words[k : k + 2]
        seg = np.asarray(nb.load(at.where / "r.seg.mgz").dataobj).copy()
        given = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", **freesurfer_env(), **env, "LARMORX_UPSTREAM_DEFECTS": "reproduce"}  # fmt: skip
        labels = [3, 42] if "--label-cortex" in words else [2, 41, 77, 78, 79]
        everything = np.argwhere(np.isin(seg, labels))

        def both(voxels: np.ndarray) -> tuple[list[int], bool]:
            some = np.zeros_like(seg)
            some[tuple(voxels.T)] = seg[tuple(voxels.T)]
            mgh.write(at.where / "r.seg.mgz", mgh.mgh(some, kind=mgh.INT))
            at.freeze()
            theirs = official(suite.PROGRAM, words, at.where, env)
            a = at.written()
            ours = subprocess.run([os.environ["CAND"], suite.PROGRAM, *words], cwd=at.where, env=given, capture_output=True, text=True, errors="replace")  # fmt: skip
            b = at.written()
            looks = [int(re.search(r"ndotcheck = (\d+)", t)[1]) for t in (theirs[1], ours.stdout)]
            return looks, a["out.mgz"] == b["out.mgz"]

        print("all", len(everything), "voxels:", both(everything))
        found: list[tuple[np.ndarray, list[int], bool]] = []

        def halve(voxels: np.ndarray) -> None:
            looks, same = both(voxels)
            if looks[0] == looks[1] and same:
                return
            if len(voxels) == 1:
                found.append((voxels[0], looks, same))
                return
            halve(voxels[: len(voxels) // 2])
            halve(voxels[len(voxels) // 2 :])

        halve(everything)
        for v, looks, same in found:
            own, dims = seg[tuple(v)], seg.shape
            p = np.array([dims[0] / 2 - v[0], v[2] - dims[2] / 2, dims[1] / 2 - v[1]], float)
            print(f"voxel {v.tolist()} of label {own}: looks {looks}, label {'same' if same else 'other'}, at {p.tolist()}")  # fmt: skip
            hemi = "lh" if own in (3, 2, 78) else "rh"
            rows = (at.where / f"{hemi}.r.cortex.label").read_text().splitlines()[2:]
            kept = [int(r.split()[0]) for r in rows]
            for name in ("white", "pial"):
                x, _ = nb.freesurfer.read_geometry(at.where / f"{hemi}.r.{name}")
                far = np.full(len(x), 1e9)
                far[kept] = ((x[kept].astype(float) - p) ** 2).sum(1)
                near = np.argsort(far, kind="stable")[:6]
                print("   ", name, [(int(q), float(far[q]), (p - x[q]).tolist()) for q in near])


if __name__ == "__main__":
    main()
