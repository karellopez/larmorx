# SPDX-License-Identifier: Apache-2.0
"""``specs/mri_segreg.md`` on ``bbregister``'s two calls of a recorded head with fMRIPrep's BOLD reference: the model beside FreeSurfer
8.2.0's own program (closed: README.md).

    check.py --model <binary> [pass1 pass2 dof9 dof12 t1 far]

The head and the volume are those of the open probe (its ``make_big``), in ``oracles/inputs/fs-segreg-spec/``. Exit status 1 when a line
differs. In a memory box of 4 GiB; a call takes FreeSurfer some minutes.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mri-segreg-probe"))
import compare as probe  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache import store  # noqa: E402

IN = "oracles/inputs/fs-segreg-spec"
#: the lines with numbers; the minutes and seconds are the run's own
LINES = re.compile(r"^ *\d+ |^REL|surface hits|Intensity|Contrast|Cost |Min cost|iterations|Parameters|FunctionCalls|Powell done|^[- ]?\d+\.\d")  # fmt: skip
#: the model's words, the options of the official call
CALLS = {
    "pass1": ("100 100 1e-4 1e-3 36 6 f0.5 2 -4 4 4 0.5 t2", "--subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --gm-proj-frac 0.5 --gm-gt-wm 0.5"),
    "pass2": ("100 1 1e-8 1e-3 36 6 f0.5 2 -0.1 0.1 0.1 0.5 t2", "--tol 1e-8 --tol1d 1e-3 --nmax 36 --dof 6 --brute -0.1 0.1 0.1 --wm-proj-abs 2 --gm-proj-frac 0.5 --nsub 1 --gm-gt-wm 0.5"),
    "dof9": ("100 5 1e-4 1e-3 36 9 a2 1 -0.1 0.1 0.1 0.5 t2", "--tol 1e-4 --tol1d 1e-3 --nmax 36 --dof 9 --brute -0.1 0.1 0.1 --wm-proj-abs 1 --gm-proj-abs 2 --nsub 5 --gm-gt-wm 0.5"),
    "dof12": ("50 7 1e-4 1e-3 36 12 f0.7 1.5 -1 1 1 0.3 t2", "--tol 1e-4 --tol1d 1e-3 --nmax 36 --dof 12 --brute -1 1 1 --subsamp-brute 50 --wm-proj-abs 1.5 --gm-proj-frac 0.7 --nsub 7 --gm-gt-wm 0.3"),
    "t1": ("100 10 1e-4 1e-3 36 6 f0.5 2 -0.1 0.1 0.1 0.5 t1", "--tol 1e-4 --tol1d 1e-3 --nmax 36 --dof 6 --brute -0.1 0.1 0.1 --nsub 10 --wm-gt-gm 0.5"),
}  # fmt: skip


def lines(text: str) -> list[str]:
    # from the first relative cost to the matrix of the result
    text = text[text.index("Computing relative cost") :]
    at = text.index("Reg at min cost was")
    text = "\n".join([text[:at], *text[at:].splitlines()[:5]])
    out = [x.rstrip() for x in text.splitlines() if LINES.search(x) and "sec" not in x]
    # a grid's line ends with the minutes
    grid = re.compile(r"^( *\d+(?: +-?\d+\.\d{4}){8}) +\d+\.\d$")
    return [m.group(1) if (m := grid.match(x)) else x for x in out]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("cases", nargs="*", default=list(CALLS))
    ap.add_argument("--model", required=True)
    args = ap.parse_args()
    ws = Path(os.environ.get("LARMORX_WORKSPACE") or store.workspace())
    d = ws / IN
    if not (d / "reg.dat").is_file():
        d.mkdir(parents=True, exist_ok=True)
        probe.make_big(ws, d)
    exe = ws / FS_HOME / "bin"
    env = {"PATH": f"{exe}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "OMP_NUM_THREADS": "1", "HOME": str(d), "USER": "probe",
           "FS_DISABLE_LANG": "1", **freesurfer_env(), "SUBJECTS_DIR": str(d)}  # fmt: skip
    bad = 0
    for name in args.cases:
        mine, theirs = CALLS[name]
        run = subprocess.run([args.model, str(d / "sub-01"), str(d / "template.mgh"), str(d / "reg.dat"), *mine.split()], capture_output=True, text=True, env={**os.environ, **env})  # fmt: skip
        if run.returncode:
            raise SystemExit(f"{name}: the model ended with {run.returncode}: {run.stderr[-300:]}")
        out = d / "runs" / name
        out.mkdir(parents=True, exist_ok=True)
        p = oracle_cache.run(
            [str(exe / "mri_segreg"), "--mov", str(d / "template.mgh"), "--init-reg", str(d / "reg.dat"), "--out-reg", "out.dat", "--s", "sub-01", *theirs.split()],
            env=env,
            cwd=out,
            outputs=[out],
            policy=oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer", volatile=(r"\d+\.\d+ sec", r"(?<=\d{4}) +\d+\.\d\n", r"TimeStamp: \S+", r"user +\S+", r"hostname +\S+")),
            timeout=5400,
            runner="fs-segreg-spec",
        )  # fmt: skip
        if p.returncode:
            raise SystemExit(f"{name}: status {p.returncode}\n{p.stdout[-300:]}{p.stderr[-300:]}")
        a, b = lines(p.stdout), lines(run.stdout)
        wrong = [(x, y) for x, y in zip(a, b, strict=False) if x != y]
        bad += bool(wrong) or len(a) != len(b)
        print(f"{name}: {len(a)} lines of FreeSurfer's, {len(b)} of the model's, {len(wrong)} differ", flush=True)  # fmt: skip
        for x, y in wrong[:6]:
            print(f"  FreeSurfer {x}\n  model      {y}")
    print("ALL THE SAME" if not bad else f"{bad} CALLS DIFFER")
    return int(bool(bad))


if __name__ == "__main__":
    sys.exit(main())
