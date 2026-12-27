# SPDX-License-Identifier: Apache-2.0
"""``mris_convert`` on a recorded head: sMRIPrep's calls, ``vertexvol``'s, and the options on whole surfaces, by FreeSurfer's program and by the clean
room in both modes: every file, every line, and the times side by side.

python -P convert_real.py <a rebuilt subject's folder> --candidate '<program>' [--threads 1 4 8] [--only <part of a line>]

The folder is a copy (``python -m larmorx_validation freesurfer-replay rebuild <run> <step> <folder>``): the outputs go beside it.
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity.freesurfer_file_names import official
from larmorx_validation.parity.freesurfer_lines import undated

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fs

W = "sub-01/surf/lh.white"
LINES = [
    *(f"sub-01/surf/{h}.{s} out/{h}.{s}.gii" for h in ("lh", "rh") for s in ("white", "pial", "sphere.reg", "inflated")),
    f"--to-scanner {W} out/lh.white.surf.gii", "-c sub-01/surf/lh.thickness sub-01/surf/lh.white out/lh.thickness.shape.gii", f"-c sub-01/surf/lh.curv {W} out/lh.curv.gii", "--volume sub-01 lh out/lh.volume", "--volume sub-01 rh out/rh.v.mgz",
    f"{W} out/lh.copy", f"{W} out/lh.asc", f"{W} out/w.vtk", f"{W} out/w.stl", f"-n {W} out/n.mgz", f"--area {W} out/a.mgz", f"--angle {W} out/angles.mgz", *(f"--max-edge-stat {W} {k} out/e.mgz" for k in (0, 1, 2)), f"--annot aparc {W} out/lh.aparc.gii", f"--annot aparc {W} out/lh.aparc.mgz", f"--annot aparc --no-writect {W} out/rgb.gii",
    f"--label sub-01/label/lh.cortex.label cortex {W} out/lh.cortex.gii", f"--mergegifti -c lh.thickness lh.curv {W} out/all.gii", f"--upsample 1 1 {W} out/lh.fine", f"--upsample 1 3 {W} out/lh.fine3", f"--combinesurfs {W} sub-01/surf/rh.white out/both.gii", f"--combinesurfs {W} sub-01/surf/rh.white out/lh.both", f"--center {W} out/lh.c", f"-t sub-01 {W} out/lh.tal",
]  # fmt: skip


def taken(out: Path) -> dict[str, bytes]:
    files = {p.name: p.read_bytes() for p in sorted(out.iterdir())}
    shutil.rmtree(out)
    out.mkdir()
    return files


def same(a: dict[str, bytes], b: dict[str, bytes]) -> bool:
    return a.keys() == b.keys() and all(a[k] == b[k] or undated(a[k]) == undated(b[k]) for k in a)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("subjects", type=Path)
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--threads", type=int, nargs="*", default=[])
    ap.add_argument("--only", default="")
    args = ap.parse_args()
    at = args.subjects.resolve()
    out = at / "out"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir()
    home = {**freesurfer_env(), "SUBJECTS_DIR": str(at)}
    lines = [x for x in LINES if args.only in x]
    good = 0
    for line in lines:
        words = line.split()
        fs.refuse(["", *words], home)
        theirs = official("mris_convert", words, at, home, 600)
        files = taken(out)
        said = []
        for mode in ("reproduce", "fix"):
            env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", **home, "LARMORX_UPSTREAM_DEFECTS": mode}
            d = subprocess.run([args.candidate, "mris_convert", *words], cwd=at, env=env, capture_output=True, text=True)  # fmt: skip
            mine = taken(out)
            notes = [x.split()[3] for x in d.stderr.splitlines() if x.startswith("larmorx: upstream defect")]  # fmt: skip
            err = "".join(x for x in d.stderr.splitlines(True) if not x.startswith("larmorx:"))
            words_too = (d.returncode, d.stdout, err.replace("\0", "")) == (theirs[0], theirs[1], theirs[2].replace("\0", ""))  # fmt: skip
            said.append(f"{mode}: files {'equal' if same(files, mine) else 'DIFFER'}, words {'equal' if words_too else 'differ'} {' '.join(notes)}")  # fmt: skip
        good += all("DIFFER" not in s for s in said)
        times = []
        for n in args.threads:
            env = {**home, "OMP_NUM_THREADS": str(n), "PATH": "/usr/bin:/bin"}
            prog = shutil.which("mris_convert", path=f"{freesurfer_env()['FREESURFER_HOME']}/bin")
            for who in ([prog], [args.candidate, "mris_convert"]):
                runs = []
                for _ in range(3):
                    t = time.perf_counter()
                    subprocess.run([*who, *words], cwd=at, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)  # fmt: skip
                    runs.append(time.perf_counter() - t)
                    taken(out)
                times.append(f"{np.min(runs):.2f}")
        print(line, "|", theirs[0], sorted(files), "|", "; ".join(said), "|", " ".join(times), flush=True)  # fmt: skip
    print(f"{good} of {len(lines)} lines with every file equal; load {os.getloadavg()[0]:.0f}")


if __name__ == "__main__":
    main()
