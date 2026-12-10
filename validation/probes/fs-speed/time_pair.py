# SPDX-License-Identifier: Apache-2.0
"""Two command lines timed at equal thread counts, alternately: FreeSurfer's program and the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

For a call no recording holds (``time_steps.py`` times recorded steps): ``--official`` and
``--port`` are command lines (one string each, split at blanks; ``{n}`` is the thread count, which
also goes into ``OMP_NUM_THREADS`` and ``FS_OMP_NUM_THREADS``), run in ``--cwd`` with the current
environment and ``--env KEY=VALUE`` pairs, ``--rounds`` times each per thread count, FreeSurfer
first; each run's output folder ``--clean`` is emptied before it. Prints each count's medians and
writes every time (``--json``). Run it inside a memory box (track A's relay 62):

    scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-speed/time_pair.py \\
        --official "<FREESURFER_HOME>/bin/mri_vol2vol --mov norm.mgz --s sub-01 --morph --o o/a.mgz" \\
        --port "<larmorx-freesurfer> --n-threads {n} freesurfer mri_vol2vol --mov norm.mgz ..." \\
        --cwd <folder> --clean <folder>/o --threads 1 4 8 --rounds 3 --json times.json
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import statistics
import subprocess
import time
from pathlib import Path


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--official", required=True)
    ap.add_argument("--port", required=True)
    ap.add_argument("--cwd", type=Path, required=True)
    ap.add_argument("--clean", type=Path, required=True)
    ap.add_argument("--env", nargs="*", default=[])
    ap.add_argument("--threads", nargs="+", type=int, default=[1, 4, 8])
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--json", type=Path, required=True)
    a = ap.parse_args()
    rows = []
    for n in a.threads:
        env = dict(os.environ, OMP_NUM_THREADS=str(n), FS_OMP_NUM_THREADS=str(n))
        env.update(kv.split("=", 1) for kv in a.env)
        times: dict[str, list[float]] = {"freesurfer": [], "port": []}
        codes = set()
        for _ in range(a.rounds):
            for side, cmd in (("freesurfer", a.official), ("port", a.port)):
                shutil.rmtree(a.clean, ignore_errors=True)
                a.clean.mkdir(parents=True)
                argv = cmd.replace("{n}", str(n)).split()
                start = time.perf_counter()
                p = subprocess.run(argv, cwd=a.cwd, env=env, capture_output=True, check=False)
                times[side].append(time.perf_counter() - start)
                codes.add(p.returncode)
        row = {"threads": n, **times, "exits": sorted(codes)}
        rows.append(row)
        print(f"t{n}: FreeSurfer {statistics.median(times['freesurfer']):.2f} s, port "
              f"{statistics.median(times['port']):.2f} s (medians of {a.rounds}); exits "
              f"{sorted(codes)}", flush=True)  # fmt: skip
    a.json.parent.mkdir(parents=True, exist_ok=True)
    a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    print("TIMES-END")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
