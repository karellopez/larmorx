# SPDX-License-Identifier: Apache-2.0
"""The time of ``mri_info`` beside FreeSurfer's, one thread, the program's start and the reading of
the file included: medians of ``ROUNDS`` calls in turns, by the clock and of the processor. Both
must print the same. ``python -P info_time.py <recorded head's mri folder> <larmorx program>``
writes ``results/info-time.json``."""

from __future__ import annotations

import json
import os
import resource
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import numpy as np
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_mgh as mgh

ROUNDS = 7
RESULTS = Path(__file__).resolve().parent / "results" / "info-time.json"


def one(command: list[str], env: dict[str, str]) -> tuple[float, float, bytes]:
    before, start = resource.getrusage(resource.RUSAGE_CHILDREN), time.perf_counter()
    out = subprocess.run(command, env=env, capture_output=True, check=True).stdout
    clock, after = time.perf_counter() - start, resource.getrusage(resource.RUSAGE_CHILDREN)
    used = after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime
    return 1e3 * clock, 1e3 * used, out


def main() -> int:
    head, larmorx = Path(sys.argv[1]), sys.argv[2]
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "OMP_NUM_THREADS": "1", "LC_ALL": "C",
           "FS_DISABLE_LANG": "1", "LARMORX_UPSTREAM_DEFECTS": "reproduce", **home}  # fmt: skip
    results = {}
    with tempfile.TemporaryDirectory() as folder:
        floats = np.random.default_rng(1).normal(size=(256, 256, 256)) * 50
        plain = mgh.write(Path(folder) / "float.mgh", mgh.mgh(floats))
        calls = [(head / "orig.mgz", o) for o in ("", "--stats", "--voxvolsum", "--entropy")]
        calls += [(plain, o) for o in ("", "--stats", "--voxvolsum", "--entropy")]
        for file, option in calls:
            times: dict[str, list] = {"freesurfer": [], "larmorx": []}
            for _ in range(ROUNDS):
                words = [str(file), *option.split()]
                theirs = one(["mri_info", *words], env)
                mine = one([larmorx, "freesurfer", "mri_info", *words], env)
                assert theirs[2] == mine[2], (file.name, option)
                times["freesurfer"].append(theirs[:2])
                times["larmorx"].append(mine[:2])
            row = {
                who: [round(statistics.median(v), 1) for v in zip(*t, strict=True)]
                for who, t in times.items()
            }
            results[f"{file.name} {option}".strip()] = row
            print(f"{file.name} {option}: {row}")
    note = {
        "rounds": ROUNDS,
        "load": os.getloadavg()[0],
        "values": "[ms by the clock, ms of the processor]",
    }
    RESULTS.write_text(
        json.dumps({"about": note, "calls": results}, indent=1) + "\n", encoding="utf-8"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
