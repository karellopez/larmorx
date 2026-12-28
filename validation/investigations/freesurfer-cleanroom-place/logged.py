# SPDX-License-Identifier: Apache-2.0
"""Every call of a program that recon-all's log of a recorded run holds, by a candidate: each on copies of the recorded files it names, each file
it makes and each line beside the recording (FreeSurfer is not run). For the runs the judging rule's tool does not know: a longitudinal time
point and what it is made from.

    python -P logged.py --run <folder of a recording> [--program mris_place_surface] --candidate '<command line>' [--jobs 2]
"""

from __future__ import annotations

import argparse
import difflib
import re
import shlex
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-place-surface-compare"))

import placement as pl  # noqa: E402
from compare import official_env, ws  # noqa: E402
from larmorx_validation.freesurfer import files as fsfiles  # noqa: E402
from larmorx_validation.parity.freesurfer_place import mask  # noqa: E402

HOME = ws() / "oracles" / "inputs" / "fs-place-cleanroom-logged"


def calls(subject: Path, program: str) -> list[tuple[list[str], str]]:
    """The arguments of each call, and what the log holds of it."""
    log = (subject / "scripts" / "recon-all.log").read_text(errors="replace")
    found = re.finditer(rf"\n *{program} ([^\n]*)\n(?=[^@]*?\n)", log)
    out = []
    for m in found:
        end = log.find("\n@#@FSTIME", m.end())
        text = log[m.end() : end + 1]
        # (recon-all names a call, then the program names itself: the first of the two is the call)
        if not out or m.start() > out[-1][2]:
            out.append((m.group(1).split(), text, end))
    return [(a, t) for a, t, _ in out]


def run(args: argparse.Namespace, subject: Path, number: int, argv: list[str], text: str) -> bool:
    home = HOME / args.run.name / f"{args.program}-{number}"
    shutil.rmtree(home, ignore_errors=True)
    sub = home / subject.name
    where = args.folder
    for kind in ("mri", "surf", "label"):
        (sub / kind).mkdir(parents=True)
    named = {a for a in argv if not a.startswith("-")}
    outs = {argv[argv.index("--o") + 1]} if "--o" in argv else {argv[-1]}
    for a in sorted(named - outs):
        real = subject / where / a
        if real.is_file():
            to = sub / where / a
            to.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(real, to)
    env = {**official_env(args.threads, home), "SUBJECTS_DIR": str(home)}
    p = subprocess.run([*shlex.split(args.candidate), *argv], cwd=sub / where, env=env, capture_output=True, text=True, errors="replace", timeout=3600)  # fmt: skip
    # (a recording is made in a folder of its own and moved to the others afterwards)
    made_in = rf"\S*/recording/{re.escape(args.run.resolve().name)}/subjects"
    theirs = pl.plain(re.sub(made_in, str(subject.parent), mask(text)), subject)
    said = pl.plain(mask(p.stdout), sub), pl.plain(mask(p.stderr), sub)
    if args.program == "mris_place_surface":
        mine = said[0][0], said[1][1]
    else:
        # (the log holds both streams, joined as they came: the same lines, in whatever order)
        theirs = sorted(filter(None, theirs[0] + theirs[1])), []
        mine = sorted(filter(None, [x for part in said for some in part for x in some])), []
    wrong = [] if p.returncode == 0 else [f"status {p.returncode}"]
    for i in (0, 1):
        lines = list(difflib.unified_diff(theirs[i], mine[i], lineterm="", n=0))[2:]
        if lines:
            wrong.append(f"{len([x for x in lines if x[0] == '-'])} lines {lines[:4]}")
    for a in outs:
        made = sub / where / a
        same = fsfiles.compare(subject / where / a, made, fsfiles.Context(any_directory=True), name=made.name) if made.is_file() else None  # fmt: skip
        if same is None or not same.same:
            wrong.append(
                f"{made.name}: {'none' if same is None else same.verdict + ' ' + same.detail[:200]}"
            )
    print(f"{args.run.name} {' '.join(sorted(outs))}: {'; '.join(wrong) or 'equal'} ({len(theirs[0])} lines)", flush=True)  # fmt: skip
    shutil.rmtree(home)
    return not wrong


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("--run", type=Path, required=True)
    ap.add_argument("--program", default="mris_place_surface")
    ap.add_argument(
        "--folder", default="mri", help="the subject's folder recon-all calls the program in"
    )
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--threads", type=int, default=2)
    args = ap.parse_args()
    done = [d for d in (args.run / "subjects").iterdir() if (d / "scripts" / "recon-all.log").is_file() and not d.is_symlink()]  # fmt: skip
    todo = [(s, k, a, t) for s in done for k, (a, t) in enumerate(calls(s, args.program))]
    with ThreadPoolExecutor(args.jobs) as pool:
        good = list(pool.map(lambda j: run(args, *j), todo))
    print(f"{sum(good)} of {len(good)} equal")
    return 0 if all(good) and good else 1


if __name__ == "__main__":
    sys.exit(main())
