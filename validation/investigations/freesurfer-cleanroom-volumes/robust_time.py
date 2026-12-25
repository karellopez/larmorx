# SPDX-License-Identifier: Apache-2.0
"""Time of ``mri_robust_template``'s and ``mri_robust_register``'s calls in sMRIPrep, recon-all and fMRIPrep on whole
heads, FreeSurfer's program and larmorx's on the same counts of threads (1, 4 and 8), reading and writing included: by
the clock and of the processor, FreeSurfer's one run and the median of larmorx's three, into
``results/robust-time.json``. The files of the two are compared. Everything is written into a temporary folder.

    python -P validation/investigations/freesurfer-cleanroom-volumes/robust_time.py <larmorx>
"""

from __future__ import annotations

import json
import os
import statistics
import sys
import tempfile
from pathlib import Path

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_robust_register as register
from larmorx_validation.parity import freesurfer_robust_template as template
from larmorx_validation.parity.freesurfer_lines import undated

sys.path.insert(0, str(Path(__file__).resolve().parent))
from writers_time import one

RESULTS = Path(__file__).resolve().parent / "results" / "robust-time.json"
WHAT = {
    "smriprep-2": "`mri_robust_template`, two T1-weighted images (sMRIPrep)",
    "smriprep-3": "`mri_robust_template`, three of them (sMRIPrep)",
    "longitudinal-3": "`mri_robust_template`, three, unbiased (sMRIPrep `--longitudinal`)",
    "base-2": "`mri_robust_template`, two time points (recon-all `-base`)",
}


def main() -> int:
    larmorx = sys.argv[1]
    scans = template.scans(next(iter(template.PEOPLE)))
    head = register.subject_of(register.HEADS[0])
    if len(scans) < 3 or head is None:
        print("the scans were not found")
        return 1
    calls = {}
    for which, what in WHAT.items():
        n, options = template.CALLS[which]
        files = " ".join(map(str, scans[:n]))
        calls[what] = f"mri_robust_template --mov {files} --template t.mgz {options}"
    calls["`mri_robust_register`, a head's `T1.mgz` onto its scan (fMRIPrep)"] = (
        f"mri_robust_register --satit --iscale --mov {head}/mri/T1.mgz --dst {head}/mri/rawavg.mgz --lta o.lta"
    )
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", "SUBJECTS_DIR": ".", **home}  # fmt: skip
    rows = {}
    for what, line in calls.items():
        by: dict[str, dict[str, list[float]]] = {}
        for threads in (1, 4, 8):
            env["OMP_NUM_THREADS"] = str(threads)
            with tempfile.TemporaryDirectory() as folder:
                made = {}
                for who, times in (("freesurfer", 1), ("larmorx", 3)):
                    words = line.split() if who == "freesurfer" else [larmorx, "freesurfer", *line.split()]  # fmt: skip
                    runs = [one(words, env, folder) for _ in range(times)]
                    by.setdefault(str(threads), {})[who] = [statistics.median(r[k] for r in runs) for k in (0, 1)]  # fmt: skip
                    made[who] = {f.name: undated(f.read_bytes()) for f in Path(folder).iterdir()}
                same = made["freesurfer"] == made["larmorx"]
            print(what, threads, by[str(threads)], "the same" if same else "OTHER FILES", flush=True)  # fmt: skip
        rows[what] = {"call": line, "threads": by}
        for f in (*scans, head):
            rows[what]["call"] = rows[what]["call"].replace(f"{f}/mri/", "").replace(str(f), f.name)
    RESULTS.write_text(json.dumps({"load": os.getloadavg()[0], "calls": rows}, indent=1) + "\n", encoding="utf-8")  # fmt: skip
    return 0


if __name__ == "__main__":
    sys.exit(main())
