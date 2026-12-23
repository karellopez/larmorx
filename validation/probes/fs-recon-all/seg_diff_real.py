# SPDX-License-Identifier: Apache-2.0
"""mri_seg_diff on the recorded heads: recon-all's two calls, FreeSurfer 8.2.0's program and the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS.

recon-all runs mri_seg_diff only on a second run, after a person edited the segmentation, which no recording
has. Here, on the six classic recordings: the difference of ``aseg.auto.mgz`` and ``aseg.presurf.mgz`` (equal:
no file), of ``aseg.auto.mgz`` and ``aseg.presurf.hypos.mgz`` (recon-all's own relabelling in the place of a
person's edits), and that difference merged back; in both modes; the statuses, the outputs' voxels and headers
(provenance apart) and the wall times (one run each: a first estimate).

    scripts/orchestration/boxed.sh 6 python -P validation/probes/fs-recon-all/seg_diff_real.py [--json out.json]
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import subprocess

from check import FS_HOME, PORT, freesurfer_env, oracle_cache, workspace
from larmorx_validation.freesurfer import files as fsfiles

HEADS = "ds000005-sub-01 ds000228-sub-pixar008 ds002422-sub-02 ds004173-sub-603309 ds005003-sub-RS001 ds005454-sub-16"
CALLS = [
    ("equal", "--seg1 aseg.auto.mgz --seg2 aseg.presurf.mgz --diff none.mgz", None),
    ("diff", "--seg1 aseg.auto.mgz --seg2 aseg.presurf.hypos.mgz --diff diff.mgz", "diff.mgz"),
    ("merge", "--seg aseg.auto.mgz --diff-in diff.mgz --merged merged.mgz", "merged.mgz"),
]


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--json", type=Path)
    a = p.parse_args()
    ws = workspace()
    fs = ws / FS_HOME
    root = ws / "oracles" / "inputs" / "fs-recon-all" / f"segdiff-{os.getpid()}"
    env = {
        "PATH": f"{fs / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "OMP_NUM_THREADS": "1",
        "USER": "probe", "FS_DISABLE_LANG": "1", "SUBJECTS_DIR": "/tmp", **freesurfer_env(),
    }  # fmt: skip
    policy = oracle_cache.Policy(threads=1, family="freesurfer", never="its wall time is measured")
    rows = []
    for head in HEADS.split():
        subjects = ws / "oracles/freesurfer-8.2.0/runs" / f"{head}-classic" / "subjects"
        mri = next(d for d in subjects.iterdir() if (d / "mri" / "aseg.auto.mgz").exists()) / "mri"
        dirs = {}
        for side in ("official", "reproduce", "fix"):
            d = dirs[side] = root / head / side
            d.mkdir(parents=True)
            for f in ("aseg.auto.mgz", "aseg.presurf.mgz", "aseg.presurf.hypos.mgz"):
                shutil.copyfile(mri / f, d / f)
        for name, words, out in CALLS:
            row = {"head": head, "call": name}
            for side, d in dirs.items():
                t = time.monotonic()
                if side == "official":
                    r = oracle_cache.run(
                        ["mri_seg_diff", *words.split()], env=env, cwd=d, policy=policy, timeout=600,
                        runner="fs-seg-diff-real",
                    )  # fmt: skip
                    status = r.returncode
                else:
                    cmd = [str(PORT), "--n-threads", "1", "--upstream-defects", side, "freesurfer"]
                    r = subprocess.run(
                        [*cmd, "mri_seg_diff", *words.split()], env=env, cwd=d, capture_output=True, check=False
                    )  # fmt: skip
                    status = r.returncode
                row[f"{side}_s"] = round(time.monotonic() - t, 2)
                row[f"{side}_status"] = status
            for side in ("reproduce", "fix"):
                if out is None:
                    same = not any((d / "none.mgz").exists() for d in dirs.values())
                else:
                    c = fsfiles.compare(
                        dirs["official"] / out, dirs[side] / out, fsfiles.Context(any_directory=True), name=out
                    )  # fmt: skip
                    same = bool(c.same)
                row[side] = same and row[f"{side}_status"] == row["official_status"]
            rows.append(row)
            print(row)
        shutil.rmtree(root / head)
    shutil.rmtree(root, ignore_errors=True)
    good = sum(r["reproduce"] and r["fix"] for r in rows)
    print(f"{good} of {len(rows)} calls the same in both modes")
    if a.json:
        a.json.write_text(json.dumps(rows, indent=1))
    return int(good != len(rows))


if __name__ == "__main__":
    raise SystemExit(main())
