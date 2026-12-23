# SPDX-License-Identifier: Apache-2.0
"""The time of ``AntsN4BiasFieldCorrectionFs`` and ``AntsDenoiseImageFs`` beside FreeSurfer's on
recon-all's calls, on 1, 4 and 8 threads (FreeSurfer's denoiser has one only), the program's start, the
reading and the writing included: by the clock and of the processor. FreeSurfer runs once, larmorx's
median is of ``ROUNDS`` calls. The one-thread outputs must be the same voxels. ``python -P ants_time.py
<recorded head's mri folder> <larmorx program>`` writes ``results/ants-time.json``, which the
records show."""

from __future__ import annotations

import json
import os
import statistics
import sys
import tempfile
from pathlib import Path

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity.freesurfer_lines import content

sys.path.insert(0, str(Path(__file__).resolve().parent))
from writers_time import one

ROUNDS = 3
RESULTS = Path(__file__).resolve().parent / "results" / "ants-time.json"
CALLS = {
    "AntsN4BiasFieldCorrectionFs": ("-i {mri}/orig.mgz -o {o} --dtype uchar", (1, 4, 8), "-e"),
    "AntsDenoiseImageFs": ("-i {mri}/brain.mgz -o {o}", (1,), ""),
}


def main() -> int:
    mri, larmorx = Path(sys.argv[1]), sys.argv[2]
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", **home}  # fmt: skip
    found = {}
    with tempfile.TemporaryDirectory() as folder:
        for program, (call, theirs, option) in CALLS.items():
            rows = {}
            for threads in (1, 4, 8):
                env["OMP_NUM_THREADS"] = str(threads)
                times = {}
                o, m = Path(folder) / "o.mgz", Path(folder) / "m.mgz"
                if threads in theirs:
                    words = call.format(mri=mri, o=o).split()
                    words += [option, str(threads)] if threads > 1 else []
                    times["freesurfer"] = one([program, *words], env)
                words = [larmorx, "--upstream-defects", "reproduce", "freesurfer", program]
                words += call.format(mri=mri, o=m).split()
                rounds = [one(words, env) for _ in range(ROUNDS)]
                times["larmorx"] = [statistics.median(v) for v in zip(*rounds, strict=True)]
                if threads == 1:
                    assert content(o.read_bytes()) == content(m.read_bytes()), program
                rows[threads] = {k: [round(t) for t in v] for k, v in times.items()}
                print(program, threads, rows[threads], flush=True)
            name = call.replace("{mri}/", "").replace("{o}", "out.mgz")
            found[program] = {"call": name, "load": round(os.getloadavg()[0], 1), "threads": rows}
    note = {"rounds": ROUNDS, "values": "[ms by the clock, ms of the processor]"}
    RESULTS.write_text(json.dumps({"about": note, "calls": found}, indent=1) + "\n", encoding="utf-8")  # fmt: skip
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
