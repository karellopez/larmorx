# SPDX-License-Identifier: Apache-2.0
"""sMRIPrep's mris_expand on inputs a user could not tell from a head's own: how far FreeSurfer's surface moves.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica, which gives FreeSurfer's surfaces byte for byte on
these heads: ``heads.py``; FreeSurfer's own program would take 15 minutes a run).

One vertex in a thousand of the white surface, and the same of the pial one, moved by 0.001 mm in a random direction,
``--draws`` times; the distance of each vertex from its place without the change (mm).

    scripts/orchestration/boxed.sh 4 python -P validation/probes/fs-expand/spread.py --bin <larmorx-freesurfer> \\
        --json <spread.json> [--draws 2] [--threads 4] [--only <head:hemi,...>]
"""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
from pathlib import Path

import nibabel as nb
import numpy as np
from heads import HEADS
from larmorx_validation.freesurfer.blackbox import RUNS
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
from larmorx_validation.oracle_cache.store import workspace


def moved(src: Path, dst: Path, rng: np.random.Generator) -> None:
    v, f, meta = nb.freesurfer.read_geometry(str(src), read_metadata=True)
    v = v.astype(np.float32)
    some = rng.random(len(v)) < 1e-3
    step = rng.normal(size=(int(some.sum()), 3))
    v[some] += (0.001 * step / np.linalg.norm(step, axis=1)[:, None]).astype(np.float32)
    nb.freesurfer.write_geometry(str(dst), v, f, create_stamp="made", volume_info=meta)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--bin", required=True)
    ap.add_argument("--json", required=True)
    ap.add_argument("--draws", type=int, default=2)
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--only", default=",".join(HEADS[::2]))
    a = ap.parse_args()
    ws = workspace()
    root = ws / "oracles/inputs/fs-expand-spread"
    env = {
        "PATH": f"{ws / FS_HOME / 'bin'}:/usr/bin:/bin",
        "LC_ALL": "C",
        "SUBJECTS_DIR": ".",
        **freesurfer_env(),
    }
    rows = []
    for k, name in enumerate(a.only.split(",")):
        head, hemi = name.split(":")
        src = ws / RUNS / f"{head}-classic" / "subjects"
        surf = next(p for p in sorted(src.iterdir()) if p.name != "fsaverage") / "surf"
        rng = np.random.default_rng(k)
        places = []
        for draw in range(a.draws + 1):
            shutil.rmtree(root, ignore_errors=True)
            root.mkdir(parents=True)
            for f in ("white", "pial", "sphere", "thickness"):
                shutil.copyfile(surf / f"{hemi}.{f}", root / f"{hemi}.{f}")
                if draw and f in ("white", "pial"):
                    moved(surf / f"{hemi}.{f}", root / f"{hemi}.{f}", rng)
            subprocess.run([a.bin, "--n-threads", str(a.threads), "--upstream-defects", "reproduce", "freesurfer", "mris_expand",
                            "-thickness", f"{hemi}.white", "0.5", f"{hemi}.midthickness"],
                           env=env, cwd=root, check=True, capture_output=True)  # fmt: skip
            places.append(nb.freesurfer.read_geometry(str(root / f"{hemi}.midthickness"))[0])
        d = np.array([np.linalg.norm(p - places[0], axis=1) for p in places[1:]])
        rows.append({"head": head, "hemi": hemi, "draws": a.draws, "mean": float(d.mean()), "p95": float(np.percentile(d, 95)),
                     "p99": float(np.percentile(d, 99)), "largest": float(d.max()), "moved": int((d > 0).sum(axis=1).max())})  # fmt: skip
        print(json.dumps(rows[-1]), flush=True)
    shutil.rmtree(root)
    Path(a.json).write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    print("SPREAD-END")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
