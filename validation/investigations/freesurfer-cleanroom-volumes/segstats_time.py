# SPDX-License-Identifier: Apache-2.0
"""The time of ``mri_segstats`` beside FreeSurfer's on recon-all's two tables (``aseg.stats`` and
``wmparc.stats``) of a recorded head, on 1, 4 and 8 threads, reading and writing included: by the clock and
of the processor. FreeSurfer runs once, larmorx's median is of ``ROUNDS`` calls; every table must be the
recorded one. The programs work on a copy of the head's files. ``python -P segstats_time.py <recorded
head> <larmorx program> [--only-larmorx]`` writes ``results/segstats-time.json``, which the record shows."""

from __future__ import annotations

import json
import os
import shutil
import statistics
import sys
import tempfile
from pathlib import Path

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity.freesurfer_segstats import tables

sys.path.insert(0, str(Path(__file__).resolve().parent))
from writers_time import one

ROUNDS = 5
RESULTS = Path(__file__).resolve().parent / "results" / "segstats-time.json"
FILES = ("mri/aseg.mgz", "mri/wmparc.mgz", "mri/norm.mgz", "mri/ribbon.mgz", "mri/transforms/talairach.xfm", "surf/lh.orig.nofix", "surf/rh.orig.nofix", "stats/brainvol.stats")  # fmt: skip
COMMON = "--seed 1234 --pv mri/norm.mgz --in mri/norm.mgz --in-intensity-name norm --in-intensity-units MR --excludeid 0 --brainmask mri/brainmask.mgz --etiv --surf-wm-vol --subject {sub}"  # fmt: skip
CALLS = {
    "aseg.stats": f"--seg mri/aseg.mgz {COMMON} --empty --brain-vol-from-seg --excl-ctxgmwm --supratent --subcortgray --surf-ctx-vol --totalgray --euler --ctab {{home}}/ASegStatsLUT.txt",
    "wmparc.stats": f"--seg mri/wmparc.mgz {COMMON} --ctab {{home}}/WMParcStatsLUT.txt",
}


def main() -> int:
    head, larmorx = Path(sys.argv[1]).resolve(), str(Path(sys.argv[2]).resolve())
    home = freesurfer_env()
    found = json.loads(RESULTS.read_text(encoding="utf-8")) if RESULTS.exists() else {"calls": {}}
    old = found["calls"]
    with tempfile.TemporaryDirectory() as folder:
        copy = Path(folder) / head.name
        for f in FILES:
            (copy / f).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(head / f, copy / f)
        env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", **home, "SUBJECTS_DIR": folder}  # fmt: skip
        os.chdir(copy)
        for name, call in CALLS.items():
            words = call.format(sub=head.name, home=home["FREESURFER_HOME"]).split()
            want = [s for s in tables((head / "stats" / name).read_text())]
            rows = {}
            for threads in (1, 4, 8):
                env["OMP_NUM_THREADS"] = str(threads)
                times = {}
                if "--only-larmorx" in sys.argv:
                    times["freesurfer"] = old[name]["threads"][str(threads)]["freesurfer"]
                else:
                    times["freesurfer"] = one(["mri_segstats", *words, "--sum", "theirs"], env)
                    assert tables(Path("theirs").read_text()) == want, name
                mine = [larmorx, "freesurfer", "mri_segstats", *words, "--sum", "mine"]
                rounds = [one(mine, env) for _ in range(ROUNDS)]
                assert tables(Path("mine").read_text()) == want, name
                times["larmorx"] = [statistics.median(v) for v in zip(*rounds, strict=True)]
                rows[threads] = {k: [round(t) for t in v] for k, v in times.items()}
                print(name, threads, rows[threads], flush=True)
            old[name] = {"call": name, "load": round(os.getloadavg()[0], 1), "threads": rows}
    note = {"rounds": ROUNDS, "values": "[ms by the clock, ms of the processor]"}
    RESULTS.write_text(json.dumps({"about": note, "calls": old}, indent=1) + "\n", encoding="utf-8")  # fmt: skip
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
