# SPDX-License-Identifier: Apache-2.0
"""Time of recon-all's call of ``mri_fill`` (``filled.mgz``) on a recorded head, on 1, 4 and 8 threads,
reading and writing included: by the clock and of the processor, FreeSurfer's one run and the median of
larmorx's three, into ``results/fill-time.json`` (the record of the suite ``freesurfer-fill`` reads it).
Each output of larmorx's is compared with the recorded one. Everything is written into a temporary folder.

    python -P validation/investigations/freesurfer-cleanroom-volumes/fill_time.py <mri folder> <larmorx>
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

RESULTS = Path(__file__).resolve().parent / "results" / "fill-time.json"
CALL = (
    "-a {tmp}/cut.log -xform {mri}/transforms/talairach.lta -segmentation {mri}/aseg.presurf.mgz "
    "-ctab {home}/SubCorticalMassLUT.txt {mri}/wm.mgz {tmp}/out.mgz"
)


def voxels(path: Path) -> np.ndarray:
    return np.frombuffer(undated(path.read_bytes()), np.uint8, 256**3, 284)


def main() -> int:
    mri, larmorx = Path(sys.argv[1]).resolve(), sys.argv[2]
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", **home}  # fmt: skip
    with tempfile.TemporaryDirectory() as folder:
        words = CALL.format(mri=mri, tmp=folder, home=home["FREESURFER_HOME"]).split()
        out = Path(folder) / "out.mgz"
        rows = {}
        for threads in (1, 4, 8):
            env["OMP_NUM_THREADS"] = str(threads)
            times = {"freesurfer": one(["mri_fill", *words], env)}
            runs = []
            for _ in range(3):
                runs.append(one([larmorx, "freesurfer", "mri_fill", *words], env))
                differ = int(np.count_nonzero(voxels(out) != voxels(mri / "filled.mgz")))
                if differ:
                    print(f"mri_fill, {threads} threads: {differ} voxels differ from filled.mgz")
                    return 1
            times["larmorx"] = [statistics.median(r[k] for r in runs) for k in (0, 1)]
            rows[str(threads)] = times
            print(threads, times, flush=True)
    call = CALL.replace("{mri}/", "").replace("{tmp}/", "").replace("{home}/", "")
    row = {"call": f"mri_fill {call}", "load": os.getloadavg()[0], "threads": rows}
    RESULTS.write_text(json.dumps({"calls": {"mri_fill": row}}, indent=1) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
