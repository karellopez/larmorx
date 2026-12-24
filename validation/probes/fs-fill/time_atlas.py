# SPDX-License-Identifier: Apache-2.0
"""``mri_fill -atlas`` on a head: the time and the peak memory of FreeSurfer's program and the port's.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The open probe's head with an atlas of its own ventricles (``validation/investigations/
freesurfer-mri-fill-probe/compare.py --heads`` makes it), recon-all's segmentation: the official program
(serial: this step has no threads in FreeSurfer; its libraries' loops do) and the port in the same
loop, round after round, at the same thread count; each run in a folder of its own, removed after it.
Prints and writes the median seconds and the largest peak (MiB).

    boxed.sh 12 python -P validation/probes/fs-fill/time_atlas.py --bin <larmorx-freesurfer> \\
        --threads 1 4 8 --rounds 3 --json out.json
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "validation" / "investigations" / "freesurfer-mri-fill-probe"))

import compare  # noqa: E402

RUN = "ds000005-sub-01-classic"
ARGS = ["-xform", "transforms/talairach.lta", "-atlas", "own", "sub",
        "-segmentation", "aseg.presurf.mgz", "wm.mgz", "out.mgz"]  # fmt: skip


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--bin", type=Path, required=True)
    ap.add_argument("--threads", type=int, nargs="+", default=[1])
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--json", type=Path)
    a = ap.parse_args()
    ws = compare.workspace()
    root, _ = compare.heads(ws)
    work = root.parent / "work-time"
    rows = []
    for n in a.threads:
        got: dict[str, list[tuple[float, float]]] = {"freesurfer": [], "larmorx": []}
        for _ in range(a.rounds):
            for side, cmd in (
                ("freesurfer", ["mri_fill"]),
                ("larmorx", [str(a.bin), "--n-threads", str(n), "--upstream-defects", "reproduce",
                             "freesurfer", "mri_fill"]),
            ):  # fmt: skip
                d = work / side
                shutil.rmtree(d, ignore_errors=True)
                shutil.copytree(root / f"{RUN}-atlas", d)
                env = {**compare.base_env(d), "SUBJECTS_DIR": ".", "FREESURFER_HOME": "home",
                       "OMP_NUM_THREADS": str(n)}  # fmt: skip
                t = time.monotonic()
                p = subprocess.Popen([*cmd, *ARGS], cwd=d, env=env, stdout=subprocess.DEVNULL,
                                     stderr=subprocess.DEVNULL)  # fmt: skip
                _, st, ru = os.wait4(p.pid, 0)
                if st:
                    raise SystemExit(f"{side}: status {st}")
                got[side].append((time.monotonic() - t, ru.ru_maxrss / 1024))
        shutil.rmtree(work, ignore_errors=True)
        rows.append({"threads": n, "rounds": a.rounds, "load": os.getloadavg()[0]} | {
            side: {"seconds": round(statistics.median(s for s, _ in v), 2),
                   "peak_mib": round(max(m for _, m in v), 1)} for side, v in got.items()})  # fmt: skip
        print(json.dumps(rows[-1]), flush=True)
    if a.json:
        a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
