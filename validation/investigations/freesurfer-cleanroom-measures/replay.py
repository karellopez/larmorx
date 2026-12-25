# SPDX-License-Identifier: Apache-2.0
"""recon-all's recorded calls of a program, run again by the clean room and compared with FreeSurfer's recorded files.

    python -P replay.py <program> --candidate '<command line>' [--mode reproduce|fix] [--threads <n>] [--heads <part of a name>] [--suffix classic]

The replay tool (`python -m larmorx_validation freesurfer-replay`) rebuilds each call's subject in a folder of its own; the recordings are only read.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fs

TOOL = [sys.executable, "-m", "larmorx_validation", "freesurfer-replay"]


def steps(run: str, program: str) -> list[str]:
    said = subprocess.run([*TOOL, "steps", run], capture_output=True, text=True, check=True).stdout
    rows = [line.split() for line in said.splitlines()]
    return [r[0] for r in rows if len(r) > 1 and r[1] == program]


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("program")
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--mode", default="reproduce")
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--heads", default="")
    ap.add_argument("--suffix", default="-classic")
    args = ap.parse_args()
    runs = sorted(p.name for p in (fs.ws() / fs.RUNS).iterdir() if p.name.endswith(args.suffix))
    bad = total = 0
    for run in runs:
        which = steps(run, args.program) if args.heads in run else []
        if not which:
            continue
        with tempfile.TemporaryDirectory(dir=fs.home("replay").mkdir(parents=True, exist_ok=True) or fs.home("replay")) as d:  # fmt: skip
            command = f"env LARMORX_UPSTREAM_DEFECTS={args.mode} OMP_NUM_THREADS={args.threads} {args.candidate}"
            done = subprocess.run([*TOOL, "run", run, *which, "--threads", str(args.threads), "--command", command, "--work", str(Path(d) / "work")], capture_output=True, text=True)  # fmt: skip
        said = re.search(r"REPLAY (\d+) of (\d+) reproduced", done.stdout)
        same = int(said[1]) if said and int(said[2]) == len(which) else 0
        total += len(which)
        bad += len(which) - same
        print(
            f"{run}: {same} of {len(which)} calls equal; the tool's status {done.returncode}",
            flush=True,
        )
        if same != len(which):
            print(done.stdout[-1500:], done.stderr[-500:])
    print(f"{args.program} [{args.mode}]: {total - bad} of {total} calls equal")
    return int(bad > 0)


if __name__ == "__main__":
    sys.exit(main())
