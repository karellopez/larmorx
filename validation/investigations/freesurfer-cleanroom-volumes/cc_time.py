# SPDX-License-Identifier: Apache-2.0
"""Time of recon-all's call of ``mri_cc`` (``aseg.auto.mgz``) on copies of a recorded head's two volumes, on
1, 4 and 8 threads, reading and writing included: by the clock and of the processor, FreeSurfer's one run and
the median of larmorx's three, into ``results/cc-time.json`` (the record of the suite ``freesurfer-cc`` reads
it). Each output of larmorx's is compared with the recorded one. Everything is written into a temporary folder.

    python -P validation/investigations/freesurfer-cleanroom-volumes/cc_time.py <mri folder> <larmorx>
"""

from __future__ import annotations

import json
import os
import shutil
import statistics
import sys
import tempfile
from pathlib import Path

import numpy as np
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity.freesurfer_lines import undated

sys.path.insert(0, str(Path(__file__).resolve().parent))
from writers_time import one

RESULTS = Path(__file__).resolve().parent / "results" / "cc-time.json"
CALL = "-aseg aseg.auto_noCCseg.mgz -o aseg.auto.mgz -lta {tmp}/cc_up.lta head"


def voxels(path: Path) -> np.ndarray:
    whole = undated(path.read_bytes())
    return np.frombuffer(whole, np.uint8, len(whole) - 284 - 2000, 284)


def main() -> int:
    mri, larmorx = Path(sys.argv[1]).resolve(), sys.argv[2]
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", **home}  # fmt: skip
    with tempfile.TemporaryDirectory() as folder:
        here = Path(folder) / "head" / "mri"
        here.mkdir(parents=True)
        for name in ("aseg.auto_noCCseg.mgz", "norm.mgz"):
            shutil.copyfile(mri / name, here / name)
        env["SUBJECTS_DIR"] = folder
        words = CALL.format(tmp=folder).split()
        rows = {}
        for threads in (1, 4, 8):
            env["OMP_NUM_THREADS"] = str(threads)
            times = {"freesurfer": one(["mri_cc", *words], env)}
            runs = []
            for _ in range(3):
                runs.append(one([larmorx, "freesurfer", "mri_cc", *words], env))
                a, b = voxels(here / "aseg.auto.mgz"), voxels(mri / "aseg.auto.mgz")
                n = min(len(a), len(b), 4 * 256**3)
                if (a[:n] != b[:n]).any():
                    print(f"mri_cc, {threads} threads: the labels differ from aseg.auto.mgz")
                    return 1
            times["larmorx"] = [statistics.median(r[k] for r in runs) for k in (0, 1)]
            rows[str(threads)] = times
            print(threads, times, flush=True)
    row = {"call": f"mri_cc {CALL.replace('{tmp}/', 'transforms/')}", "load": os.getloadavg()[0], "threads": rows}  # fmt: skip
    RESULTS.write_text(json.dumps({"calls": {"mri_cc": row}}, indent=1) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
