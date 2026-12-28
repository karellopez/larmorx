# SPDX-License-Identifier: Apache-2.0
"""Wall seconds of the clean rooms of FreeSurfer's scripts, as recon-all calls them on a recorded head (a copy), beside FreeSurfer's own.

    python -P validation/investigations/freesurfer-cleanroom-scripts/times.py [--threads 1 4 8] [--repeats 3] [--freesurfer-too] [vertexvol pctsurfcon defect2seg seg2cc fslregister]

The best of ``--repeats`` runs is told, with the machine's load: beside other work it is a first estimate only. `fslregister` registers fMRIPrep's reference
of a BOLD series, and tells how far (mm, on average and at most) its registration moves the head's points from FreeSurfer's."""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from larmorx_validation.parity.freesurfer_file_names import freesurfer_env
from larmorx_validation.parity.freesurfer_fslregister import apart, reference
from larmorx_validation.parity.freesurfer_mri_info import recorded

SIDES = ("lh", "rh")
#: Each script: its arguments after the subject's, what it reads of the subject.
CALLS = {
    "vertexvol": (["--lh", "--th3"], [*(f"surf/lh.{n}" for n in ("white", "pial", "area", "area.pial", "thickness")), "label/lh.cortex.label"]),
    "pctsurfcon": (["--lh-only"], ["surf/lh.white", "surf/lh.thickness", "label/lh.cortex.label", "label/lh.aparc.annot", "mri/rawavg.mgz", "mri/orig.mgz"]),
    "defect2seg": (["--cortex"], ["mri/orig.mgz", "mri/aseg.presurf.mgz", *(f"surf/{s}.{n}" for s in SIDES for n in ("orig.nofix", "defect_labels"))]),
    "seg2cc": ([], ["mri/aseg.auto_noCCseg.mgz", "mri/norm.mgz"]),
    "fslregister": (["--mov", "bold.nii.gz", "--reg", "out.dat"], ["mri/brainmask.mgz"]),
}  # fmt: skip


def once(script: str, head: Path, threads: int, freesurfer: bool) -> tuple[float, bytes]:
    more, files = CALLS[script]
    with tempfile.TemporaryDirectory() as folder:
        mine = Path(folder) / head.name
        for d in ("surf", "mri/transforms", "label", "stats", "scripts"):
            (mine / d).mkdir(parents=True)
        for name in files:
            shutil.copyfile(head / name, mine / name)
        if script == "fslregister":
            shutil.copyfile(reference(), mine / "scripts/bold.nii.gz")
        home = freesurfer_env()
        env = os.environ | home | {"SUBJECTS_DIR": folder, "OMP_NUM_THREADS": str(threads), "FREESURFER_SEED": "1234", "PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin"}  # fmt: skip
        larmorx = [sys.executable, "-P", "-m", "larmorx", "--n-threads", str(threads), "--implementation", "clean-room", "freesurfer"]  # fmt: skip
        call = [*([] if freesurfer else larmorx), script, "--s", head.name, *more]
        begun = time.perf_counter()
        done = subprocess.run(call, cwd=mine / "scripts", env=env, capture_output=True)
        seconds = time.perf_counter() - begun
        if done.returncode:
            sys.exit(f"{script}: status {done.returncode}\n{done.stdout[-500:]!r}\n{done.stderr[-500:]!r}")  # fmt: skip
        made = mine / "scripts/out.dat"
        return seconds, made.read_bytes() if made.is_file() else b""


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    parser.add_argument("scripts", nargs="*", default=list(CALLS))
    parser.add_argument("--threads", type=int, nargs="+", default=[1, 4, 8])
    parser.add_argument("--repeats", type=int, default=1)
    parser.add_argument("--freesurfer-too", action="store_true")
    a = parser.parse_args()
    head = next(h for h in recorded() if h.parent.parent.name == "ds000005-sub-01-classic")
    for script in a.scripts:
        kept: dict[bool, bytes] = {}
        for freesurfer in (False, True)[: 1 + a.freesurfer_too]:
            best = []
            for threads in a.threads:
                runs = [once(script, head, threads, freesurfer) for _ in range(a.repeats)]
                best.append(round(min(s for s, _ in runs), 2))
                kept[freesurfer] = runs[0][1]
            who = "FreeSurfer" if freesurfer else "larmorx"
            print(f"{script} {who}: {best} s on {a.threads} threads; load {os.getloadavg()[0]:.0f}", flush=True)  # fmt: skip
        if len(kept) == 2 and kept[True]:
            print(f"{script}: {apart(kept[True], kept[False])} mm apart (on average, at most)")


if __name__ == "__main__":
    main()
