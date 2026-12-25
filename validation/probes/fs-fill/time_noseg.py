# SPDX-License-Identifier: Apache-2.0
"""``mri_fill`` without a segmentation on recorded heads: FreeSurfer 8.2.0's program and the replica (both modes) in turns, each
at the same thread count, and the voxels that differ from FreeSurfer's.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica). The recordings are only read.

    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-fill/time_noseg.py --bin <larmorx-freesurfer> \\
        [--runs ds005003-sub-RS001,ds000005-sub-01] [--threads 1 4] [--rounds 3] [--json <times.json>]
"""

from __future__ import annotations

import argparse
import json
import os
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
from larmorx_validation.oracle_cache.store import workspace


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--bin", type=Path, required=True)
    ap.add_argument("--runs", default="ds005003-sub-RS001,ds000005-sub-01")
    ap.add_argument("--threads", nargs="+", type=int, default=[1, 4])
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--json", type=Path)
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    lx = str(a.bin.resolve())
    rows = []
    for run in a.runs.split(","):
        subject = run.split("-", 1)[1]
        mri = ws / f"oracles/freesurfer-8.2.0/runs/{run}-classic/subjects/{subject}/mri"
        words = ["-xform", str(mri / "transforms/talairach.lta"), str(mri / "wm.mgz")]
        for n in a.threads:
            env = {"PATH": f"{ws / FS_HOME / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", "USER": "probe",
                   "OMP_NUM_THREADS": str(n), **freesurfer_env()}  # fmt: skip
            port = [lx, "--n-threads", str(n), "--upstream-defects"]
            sides = {"freesurfer": ["mri_fill"], "reproduce": [*port, "reproduce", "freesurfer", "mri_fill"],
                     "fix": [*port, "fix", "freesurfer", "mri_fill"]}  # fmt: skip
            times: dict[str, list[float]] = {k: [] for k in sides}
            voxels = {}
            with tempfile.TemporaryDirectory() as t:
                for round_ in range(a.rounds):
                    for k, cmd in sides.items():
                        # (a new name each time: writing over a file makes ext4 wait for the disk at its close)
                        out = Path(t) / f"{k}{round_}.mgz"
                        start = time.perf_counter()
                        subprocess.run(
                            [*cmd, *words, str(out)], env=env, capture_output=True, check=True
                        )
                        times[k].append(time.perf_counter() - start)
                        voxels[k] = np.asarray(nb.load(out).dataobj)
            row = {
                "run": run,
                "threads": n,
                "rounds": a.rounds,
                "load": round(os.getloadavg()[0], 1),
            }
            row |= {k: round(statistics.median(v), 2) for k, v in times.items()}
            row |= {
                f"{k}_differs": int((voxels[k] != voxels["freesurfer"]).sum())
                for k in ("reproduce", "fix")
            }
            rows.append(row)
            print(json.dumps(row), flush=True)
    if a.json:
        a.json.write_text(json.dumps(rows, indent=1), encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
