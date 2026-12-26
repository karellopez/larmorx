# SPDX-License-Identifier: Apache-2.0
"""Time of ``mri_coreg``'s calls in fMRIPrep and recon-all on recorded heads, FreeSurfer's program and larmorx's on
the same counts of threads (1, 4 and 8), reading and writing included: by the clock and of the processor, FreeSurfer's
one run and the median of larmorx's three, into ``results/coreg-time.json``. The two registrations are compared.
Everything is written into a temporary folder.

    python -P validation/investigations/freesurfer-cleanroom-volumes/coreg_time.py <larmorx>
"""

from __future__ import annotations

import json
import os
import statistics
import sys
import tempfile
from pathlib import Path

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity.freesurfer_coreg import HEADS, WITH_T2, functional, subject_of
from larmorx_validation.parity.freesurfer_lines import undated

sys.path.insert(0, str(Path(__file__).resolve().parent))
from writers_time import one

RESULTS = Path(__file__).resolve().parent / "results" / "coreg-time.json"
QUICK = "--dof 6 --ftol 0.0001 --linmintol 0.01 --sep 4"


def main() -> int:
    larmorx = sys.argv[1]
    first = next(iter(HEADS))
    head, bold, other = subject_of(first), functional(HEADS[first]), subject_of(WITH_T2)
    if head is None or bold is None or other is None:
        print("the recorded heads were not found")
        return 1
    calls = {
        "a functional reference (fMRIPrep)": (head, f"--mov {bold} --s {head.name} {QUICK}"),
        "a T2-weighted image (recon-all's bbregister)": (other, f"--mov {other}/mri/orig/T2raw.mgz --s {other.name} {QUICK} --no-ref-mask"),
        "a functional reference, FreeSurfer's own settings": (head, f"--mov {bold} --s {head.name}"),
    }  # fmt: skip
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", **home}  # fmt: skip
    rows = {}
    with tempfile.TemporaryDirectory() as folder:
        for what, (subject, line) in calls.items():
            env["SUBJECTS_DIR"] = str(subject.parent)
            by: dict[str, dict[str, list[float]]] = {}
            for threads in (1, 4, 8):
                env["OMP_NUM_THREADS"] = str(threads)
                words = ["mri_coreg", *line.split(), "--lta"]
                theirs = one([*words, f"{folder}/theirs.lta"], env)
                runs = [one([larmorx, "freesurfer", *words, f"{folder}/ours.lta"], env) for _ in range(3)]  # fmt: skip
                a, b = (undated((Path(folder) / f"{w}.lta").read_bytes()).replace(w.encode(), b"") for w in ("theirs", "ours"))  # fmt: skip
                ours = [statistics.median(r[k] for r in runs) for k in (0, 1)]
                by[str(threads)] = {"freesurfer": theirs, "larmorx": ours}
                print(what, threads, by[str(threads)], "the same" if a == b else "ANOTHER REGISTRATION", flush=True)  # fmt: skip
            shown = line.replace(f"{subject}/mri/orig/", "").replace(str(bold), "boldref.nii.gz")
            rows[what] = {"call": f"mri_coreg {shown} --lta out.lta", "threads": by}
    RESULTS.write_text(json.dumps({"load": os.getloadavg()[0], "calls": rows}, indent=1) + "\n", encoding="utf-8")  # fmt: skip
    return 0


if __name__ == "__main__":
    sys.exit(main())
