# SPDX-License-Identifier: Apache-2.0
"""``python -P timing.py [--threads 1,4,8] [--repeat 3] [-- <options>]``: the seconds of larmorx's
registration of every hemisphere at each thread count, the whole program (files read and written) and
the registration alone (as the program prints it), the middle of the repeats, in turns; and FreeSurfer's own times from the recorded heads' logs
(``FSRUNTIME@ mris_register``) and MSM's from its runs here. Everything goes to ``results/timing.json``
with the machine's load: beside other jobs these are first estimates."""

from __future__ import annotations

import argparse
import json
import os
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from common import HEADS, HEMIS, RUNS, WORK, folder, ref_sphere, ref_sulc, save_json
from ours import PROGRAM


def freesurfer(head: str) -> dict:
    """The seconds of ``mris_register`` (left, right) by the recording's thread count."""
    run, subject, _ = HEADS[head]
    out = {}
    for name in (run, f"{run}-1thread"):
        log = RUNS / name / "subjects" / subject / "scripts/recon-all.log"
        text = log.read_text(encoding="utf-8", errors="replace") if log.is_file() else ""
        for hours, threads in re.findall(
            r"FSRUNTIME@ mris_register\s+(\S+) hours\s+(\d+) threads", text
        ):
            out.setdefault(threads, []).append(round(float(hours) * 3600, 1))
    return {k: v[:2] for k, v in out.items()}


def main() -> None:
    argv = sys.argv[1:]
    cut = argv.index("--") if "--" in argv else len(argv)
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--threads", default="1,4,8")
    p.add_argument("--repeat", type=int, default=3)
    a = p.parse_args(argv[:cut])
    threads = [int(t) for t in a.threads.split(",")]
    seconds: dict = {t: {} for t in threads}
    alone: dict = {t: {} for t in threads}
    before = os.getloadavg()
    with tempfile.TemporaryDirectory(dir=WORK) as tmp:
        for head in HEADS:
            for hemi in HEMIS:
                d = folder(head, hemi)
                files = [d / "sphere.surf.gii", d / "sulc.shape.gii", ref_sphere(hemi)]
                files += [ref_sulc(hemi), Path(tmp) / "out.surf.gii"]
                taken: dict = {t: [] for t in threads}
                inner: dict = {t: [] for t in threads}
                for _ in range(a.repeat):
                    for t in threads:
                        command = [PROGRAM, *files, "--threads", t, *argv[cut + 1 :]]
                        clock = time.perf_counter()
                        done = subprocess.run(
                            [str(c) for c in command], check=True, capture_output=True, text=True
                        )
                        taken[t].append(time.perf_counter() - clock)
                        inner[t].append(
                            float(re.search(r"^seconds (\S+)", done.stdout, re.MULTILINE)[1])
                        )
                for t in threads:
                    seconds[t][f"{head} {hemi}"] = round(statistics.median(taken[t]), 3)
                    alone[t][f"{head} {hemi}"] = round(statistics.median(inner[t]), 3)
    msm = {}
    for head in HEADS:
        for hemi in HEMIS:
            f = folder(head, hemi) / "msm.json"
            if f.is_file():
                msm[f"{head} {hemi}"] = round(json.loads(f.read_text())["s"], 1)
    save_json(
        WORK / "results" / "timing.json",
        {
            "larmorx": {str(t): v for t, v in seconds.items()},
            "larmorx_alone": {str(t): v for t, v in alone.items()},
            "freesurfer": {h: freesurfer(h) for h in HEADS},
            "msm": msm,
            "load_before": before,
            "load_after": os.getloadavg(),
            "cpus": os.cpu_count(),
        },
    )
    for t in threads:
        print(t, "threads:", round(statistics.mean(seconds[t].values()), 2), "s a hemisphere, the")
        print("  registration alone", round(statistics.mean(alone[t].values()), 2), "s")
    print("load", before, os.getloadavg())


if __name__ == "__main__":
    main()
