# SPDX-License-Identifier: Apache-2.0
"""Time of recon-all's calls of ``mri_normalize`` (``T1.mgz``, ``brain.mgz``) and ``mri_segment``
(``wm.seg.mgz``) on a recorded head, on 1, 4 and 8 threads, reading and writing included: by the clock
and of the processor, FreeSurfer's one run and the median of larmorx's three, into
``results/white-time.json`` (the records of the suites ``freesurfer-normalize`` and
``freesurfer-segment`` read it). Each output of larmorx's is compared with the recorded one.

    python -P validation/investigations/freesurfer-cleanroom-volumes/white_time.py <mri folder> \
        <larmorx> [name ...]
"""

from __future__ import annotations

import json
import os
import statistics
import sys
import tempfile
from pathlib import Path

import numpy as np
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity.freesurfer_lines import undated

sys.path.insert(0, str(Path(__file__).resolve().parent))
from writers_time import one

RESULTS = Path(__file__).resolve().parent / "results" / "white-time.json"
#: A name, the program's arguments and the recorded output.
CALLS = {
    "mri_normalize T1": ("-g 1 -seed 1234 -mprage {mri}/nu.mgz {o}", "T1.mgz"),
    "mri_normalize brain": (
        "-seed 1234 -mprage -aseg {mri}/aseg.presurf.mgz -mask {mri}/brainmask.mgz {mri}/norm.mgz {o}",
        "brain.mgz",
    ),
    "mri_segment": ("-wsizemm 13 -mprage -dat {tmp}/segment.dat {mri}/antsdn.brain.mgz {o}", "wm.seg.mgz"),
}  # fmt: skip


def voxels(path: Path) -> np.ndarray:
    whole = undated(path.read_bytes())
    return np.frombuffer(whole, np.uint8, 256**3, 284)


def main() -> int:
    mri, larmorx = Path(sys.argv[1]), sys.argv[2]
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", **home}  # fmt: skip
    found = json.loads(RESULTS.read_text(encoding="utf-8")) if RESULTS.exists() else {}
    results = found.get("calls", {})
    with tempfile.TemporaryDirectory() as folder:
        out = Path(folder) / "out.mgz"
        for name in sys.argv[3:] or list(CALLS):
            call, recorded = CALLS[name]
            words = call.format(mri=mri, o=out, tmp=folder).split()
            program = name.split()[0]
            rows = {}
            for threads in (1, 4, 8):
                env["OMP_NUM_THREADS"] = str(threads)
                times = {"freesurfer": one([program, *words], env)}
                runs = [one([larmorx, "freesurfer", program, *words], env) for _ in range(3)]
                times["larmorx"] = tuple(statistics.median(v) for v in zip(*runs, strict=True))
                differ = int(np.count_nonzero(voxels(out) != voxels(mri / recorded)))
                rows[threads] = {k: [round(t) for t in v] for k, v in times.items()}
                print(name, threads, rows[threads], f"{differ} voxels differ", flush=True)
            shown = call.replace("{mri}/", "").replace("{o}", recorded).replace("{tmp}/", "")
            results[name] = {
                "call": f"{program} {shown}",
                "load": round(os.getloadavg()[0], 1),
                "threads": rows,
            }
    note = (
        "[ms by the clock, ms of the processor]; FreeSurfer: one run, larmorx: the median of three"
    )
    RESULTS.write_text(
        json.dumps({"about": note, "calls": results}, indent=1) + "\n", encoding="utf-8"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
