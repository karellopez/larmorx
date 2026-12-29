# SPDX-License-Identifier: Apache-2.0
"""A parity suite's lines with a candidate program in place of the installed package: quick rounds while a program is written.

python -P lines.py <suite's module, freesurfer_volmask, or freesurfer_small_volumes:mri_diff> --candidate '<program>' [--group <name>] [--seeded <n>] [--show <n>]
"""

from __future__ import annotations

import argparse
import importlib
import os
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

import numpy as np
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_lines as fl

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fs


def refuse(program: str, line: str) -> None:
    words, env = fl.words_of(line)
    # (mri_diff's --verbose is its list of what differs, by its specification)
    fs.refuse(["", *(w for w in words if (program, w) != ("mri_diff", "--verbose"))], env)


def keep(program: str, group: str, bad: list[str]) -> None:
    """Every line that differs, whole, at the end of a file (``LARMORX_DIFFERENCES``; else in the temporary folder): a
    difference that comes once in many runs is lost when only the last lines of a run are read."""
    if bad:
        name = os.environ.get("LARMORX_DIFFERENCES") or os.path.join(
            tempfile.gettempdir(), "larmorx-differences.txt"
        )
        with open(name, "a", encoding="utf-8") as f:
            f.writelines(f"{program} ({group}): {b}\n" for b in bad)
        print(f"   kept in {name}", flush=True)


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("suite")
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--group", default="")
    ap.add_argument("--seeded", type=int, default=0)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--show", type=int, default=12)
    args = ap.parse_args()
    module, _, one = args.suite.partition(":")
    suite = importlib.import_module(f"larmorx_validation.parity.{module}")
    # (a suite of several programs: <module>:<program>)
    of = suite.LINES_OF if not one else (suite.PROGRAMS | getattr(suite, "on_a_head", dict)())[one]

    def candidate(program, words, where, env, mode):
        given = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", **freesurfer_env(), **env}
        given["LARMORX_UPSTREAM_DEFECTS"] = mode
        done = subprocess.run([args.candidate, program, *words], cwd=where, env=given, capture_output=True, text=True, errors="surrogateescape")  # fmt: skip
        err = done.stderr.splitlines(keepends=True)
        said = [x for x in err if x.startswith("larmorx: upstream defect")]
        rest = "".join(x for x in err if not x.startswith("larmorx: upstream defect"))
        return (done.returncode, done.stdout, rest), said

    # (a line that both programs refuse alike says little: counted apart)
    ended: Counter[bool] = Counter()
    theirs = fl.official

    def counted(*words, **more):
        answer = theirs(*words, **more)
        ended[answer[0] == 0] += 1
        return answer

    fl.official = counted
    fl.larmorx = candidate
    # (no line that would make an official program print the licence file; the drawn ones are looked at below)
    for _, lines in of.groups.values():
        for line in lines:
            refuse(of.program, line)
    total = wrong = 0
    with fl.folder(of.fill) as at:
        for name, (_, lines) in of.groups.items():
            if args.group not in name:
                continue
            how: Counter[str] = Counter()
            bad = fl.compare_lines(of.program, lines, at, how, **of.more)
            total, wrong = total + len(lines), wrong + len(bad)
            print(f"{name}: {len(lines) - len(bad)} of {len(lines)};", dict(how), flush=True)
            print("".join(f"   {b[:700]}\n" for b in bad[: args.show]), end="")
            keep(of.program, name, bad)
        rng = np.random.default_rng(args.seed)
        for _ in range(args.seeded):
            line = of.draw(rng, at.where)
            refuse(of.program, line)
            at.freeze()
            bad = fl.compare_lines(of.program, [line], at, Counter(), **of.more)
            total, wrong = total + 1, wrong + len(bad)
            print("".join(f"   {b[:700]}\n" for b in bad), end="", flush=True)
            keep(of.program, f"seed {args.seed}", bad)
    print(f"{of.program}: {total - wrong} of {total} lines", os.environ.get("OMP_NUM_THREADS", ""))
    print(
        f"   FreeSurfer did its work (status 0) in {ended[True]} runs and refused or crashed in {ended[False]}"
    )
    return int(wrong > 0)


if __name__ == "__main__":
    sys.exit(main())
