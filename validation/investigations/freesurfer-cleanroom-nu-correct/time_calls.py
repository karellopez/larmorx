# SPDX-License-Identifier: Apache-2.0
"""The time of recon-all's two calls of ``mri_nu_correct.mni``: larmorx's clean room and FreeSurfer's script in turns
(README.md)."""

from __future__ import annotations

import argparse
import json
import os
import resource
import shutil
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

from larmorx_validation import oracle_cache
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_words

RUN = "ds000005-sub-01-classic"
CALLS = {
    "orig_nu.mgz": "--no-rescale --i orig.mgz --o orig_nu.mgz --ants-n4 --n 1 --proto-iters 1000 --distance 50",
    "nu.mgz": "--i orig.mgz --o nu.mgz --uchar transforms/talairach.xfm --n 2 --ants-n4",
}
RESULT = (
    Path(__file__).resolve().parents[1]
    / "freesurfer-cleanroom-volumes"
    / "results"
    / "nu-correct-time.json"
)


def processor() -> float:
    used = resource.getrusage(resource.RUSAGE_CHILDREN)
    return used.ru_utime + used.ru_stime


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--threads", default="1,4,8")
    ap.add_argument("--call", default="nu.mgz", choices=list(CALLS))
    ap.add_argument("--write", action="store_true")
    args = ap.parse_args()
    root = workspace()
    assert root is not None
    subject = next((root / "oracles/freesurfer-8.2.0/runs" / RUN / "subjects").glob("sub*"))
    home, words = freesurfer_env(), CALLS[args.call].split()
    freesurfer_words.refuse(words)
    rows: dict[str, dict[str, list[float]]] = {}
    for threads in args.threads.split(","):
        took: dict[str, list[tuple[float, float]]] = {"freesurfer": [], "larmorx": []}
        for _ in range(args.rounds):
            for who in took:
                if who == "freesurfer" and threads != "1":
                    continue  # (its N4 is one thread whatever the count: once is enough)
                where = Path(tempfile.mkdtemp(prefix="lx-nu-time-"))
                (where / "transforms").mkdir()
                for name in ("orig.mgz", "transforms/talairach.xfm"):
                    shutil.copyfile(subject / "mri" / name, where / name)
                env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", **home, "OMP_NUM_THREADS": threads}  # fmt: skip
                before, start = processor(), time.monotonic()
                if who == "freesurfer":
                    policy = oracle_cache.Policy(threads=1, family="freesurfer", never="a timing")
                    done = oracle_cache.run(["mri_nu_correct.mni", *words], env=env, cwd=where, outputs=[], policy=policy,
                                            timeout=3600, runner="nu-correct-time", inputs=[])  # fmt: skip
                else:
                    done = subprocess.run([args.candidate, *words], cwd=where, env=env, capture_output=True)  # fmt: skip
                took[who].append((time.monotonic() - start, processor() - before))
                assert done.returncode == 0, who
                shutil.rmtree(where)
        rows[threads] = {
            who: [round(1000 * statistics.median(v[k] for v in t)) for k in (0, 1)]
            for who, t in took.items()
            if t
        }
        print(threads, rows[threads], f"load {os.getloadavg()[0]:.0f}", flush=True)
    call = {"call": f"mri_nu_correct.mni {CALLS[args.call]}", "load": os.getloadavg()[0], "threads": rows}  # fmt: skip
    if args.write:
        RESULT.write_text(
            json.dumps({"calls": {"mri_nu_correct.mni": call}}, indent=1) + "\n", encoding="utf-8"
        )


if __name__ == "__main__":
    main()
