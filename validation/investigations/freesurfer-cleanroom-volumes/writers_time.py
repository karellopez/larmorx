# SPDX-License-Identifier: Apache-2.0
"""The time of the programs that write beside FreeSurfer's, one thread, the program's start, the
reading and the writing included: medians of ``ROUNDS`` calls in turns, by the clock and of the
processor. Both must write the same (compressed files by their content). The calls are recon-all's
on a recorded head; the second of each writes an uncompressed file, which shows the program's own
work without the compression. ``python -P writers_time.py <recorded v8 head's mri folder> <larmorx
program> [program]`` writes ``results/writers-time.json``."""

from __future__ import annotations

import gzip
import json
import os
import re
import resource
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import numpy as np
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_lines import content

ROUNDS = 5
RESULTS = Path(__file__).resolve().parent / "results" / "writers-time.json"
#: program -> its calls; ``{o}`` the output, ``{x}`` ``mgz`` or ``mgh``.
CALLS = {
    "lta_convert": [
        "--inlta identity.nofile --src {mri}/rawavg.mgz --trg {mri}/orig.mgz --outlta {o}.lta --subject bert",
        "--src {mri}/orig.mgz --trg {mri}/orig.mgz --inxfm {mri}/transforms/talairach.xfm --outlta {o}.lta --subject fsaverage --ltavox2vox",
    ],
    "mri_add_xform_to_header": ["-c {mri}/transforms/talairach.xfm {mri}/nu.mgz {o}.{x}"],
    "mri_make_uchar": ["{tmp}/nu.mgz {mri}/transforms/talairach.xfm {o}.{x}"],
    "mri_binarize": [
        "--i {mri}/orig.mgz --min -1 --o {o}.{x}",
        "--i {mri}/aseg.mgz --match 3 42 --inv --o {o}.{x}",
    ],
    "mri_concat": [
        "{mri}/norm.mgz {mri}/orig.mgz {mri}/brainmask.mgz --mean --o {o}.{x}",
        "{mri}/norm.mgz {mri}/orig.mgz {mri}/brainmask.mgz {mri}/nu.mgz --std --o {o}.{x}",
        "{mri}/aseg.mgz {mri}/wmparc.mgz --sum --o {o}.{x}",
    ],
    "mri_edit_wm_with_aseg": [
        "-keep-in {mri}/wm.seg.mgz {mri}/brain.mgz {mri}/aseg.presurf.mgz {o}.{x}",
        "-sa-fix-acj {mri}/aseg.presurf.mgz 255 255 {mri}/brain.finalsurfs.mgz {o}.{x}",
    ],
    "mris_calc": [
        "-o {o}.{x} {mri}/orig.mgz mul 1.09",
        "-o {o}.{x} {mri}/nu.mgz sub {mri}/orig.mgz",
        "{mri}/norm.mgz stats",
    ],
    "mri_pretess": [
        "{mri}/wm.asegedit.mgz wm {mri}/norm.mgz {o}.{x}",
        "{mri}/filled.mgz 255 {mri}/norm.mgz {o}.{x}",
    ],
    "mri_mask": [
        "-T 5 {mri}/brain.mgz {mri}/brainmask.mgz {o}.{x}",
        "{mri}/T1.mgz {mri}/synthstrip.mgz {o}.{x}",
        "-bb 3 {mri}/orig.mgz {mri}/orig.mgz {o}.{x}",
        "-oval 1 -invert {mri}/brain.finalsurfs.mgz {mri}/vsinus.mgz {o}.{x}",
        "-T .001 -crop-to-fov-mm 80 80 80 {mri}/nu.mgz {mri}/mca-dura.mgz {o}.{x}",
    ],
}


def one(command: list[str], env: dict[str, str], cwd: str | None = None) -> tuple[float, float]:
    before, start = resource.getrusage(resource.RUSAGE_CHILDREN), time.perf_counter()
    subprocess.run(command, env=env, cwd=cwd, capture_output=True, check=True)
    clock, after = time.perf_counter() - start, resource.getrusage(resource.RUSAGE_CHILDREN)
    used = after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime
    return 1e3 * clock, 1e3 * used


def outputs(folder: Path) -> list[bytes]:
    """The programs' outputs, a command line kept in them, which names them, apart."""
    line = rb"\0\0\0\x03.{8}ProgramName: .*?CompilerVersion: [^\0]*"
    files = sorted(folder.glob("[fl][ra]*.*"))
    return [re.sub(line, b"", content(p.read_bytes()), flags=re.DOTALL) for p in files]


def main() -> int:
    mri, larmorx = Path(sys.argv[1]), sys.argv[2]
    only = sys.argv[3:] or list(CALLS)
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "OMP_NUM_THREADS": "1", "LC_ALL": "C",
           "FS_DISABLE_LANG": "1", **home}  # fmt: skip
    found = json.loads(RESULTS.read_text(encoding="utf-8")) if RESULTS.exists() else {}
    results = found.get("calls", {})
    with tempfile.TemporaryDirectory() as folder:
        tmp = Path(folder)
        # (mri_nu_correct.mni's floats, which recon-all does not keep: the volume scaled)
        whole = gzip.decompress((mri / "orig.mgz").read_bytes())
        voxels = np.frombuffer(whole, np.uint8, 256**3, 284).reshape((256,) * 3, order="F")
        axes = ((-1, 0, 0), (0, 0, -1), (0, 1, 0))
        mgh.write(tmp / "nu.mgz", mgh.mgh(voxels * np.float32(1.0437), axes=axes))
        for program in only:
            rows = {}
            for call in CALLS[program]:
                for x in ("mgz", "mgh") if "{x}" in call else ("",):
                    times: dict[str, list] = {"freesurfer": [], "larmorx": []}
                    for _ in range(ROUNDS):
                        for who, first in (
                            ("freesurfer", [program]),
                            ("larmorx", [larmorx, "freesurfer", program]),
                        ):
                            words = call.format(mri=mri, tmp=tmp, o=tmp / who, x=x).split()
                            times[who].append(one([*first, *words], env))
                    written = outputs(tmp)
                    if len(set(written)) > 1:
                        # (a defect corrected changes the default's output: the other mode's is the same)
                        words = call.format(mri=mri, tmp=tmp, o=tmp / "larmorx", x=x).split()
                        again = {**env, "LARMORX_UPSTREAM_DEFECTS": "reproduce"}
                        one([larmorx, "freesurfer", program, *words], again)
                        written = outputs(tmp)
                    # (a program that only prints writes none)
                    assert "{o}" not in call or len(written) == 2, call
                    assert len(set(written)) <= 1, call
                    for p in tmp.glob("[fl][ra]*.*"):
                        p.unlink()
                    name = call.replace("{mri}/", "").replace("{tmp}/", "").replace("{o}.{x}", f"out.{x}").replace("{o}", "out")  # fmt: skip
                    rows[name] = {
                        who: [round(statistics.median(v), 1) for v in zip(*t, strict=True)]
                        for who, t in times.items()
                    }
                    print(f"{program} {name}: {rows[name]}")
            results[program] = {"load": round(os.getloadavg()[0], 1), "calls": rows}
    note = {"rounds": ROUNDS, "values": "[ms by the clock, ms of the processor]"}
    RESULTS.write_text(
        json.dumps({"about": note, "calls": results}, indent=1) + "\n", encoding="utf-8"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
