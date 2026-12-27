# SPDX-License-Identifier: Apache-2.0
"""The official program's streams and files, and the candidate's, for lines of a parity suite's folder.

    CAND=<program> python -P both.py <suite's module> [--them-only] '<line>' ...

``MODE``: the candidate's defects' mode (``reproduce``); ``CUT``: the characters of a stream that are shown.
"""

from __future__ import annotations

import importlib
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fs
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_lines as fl
from larmorx_validation.parity.freesurfer_file_names import official


def main() -> None:
    suite = importlib.import_module(f"larmorx_validation.parity.{sys.argv[1]}")
    lines = [a for a in sys.argv[2:] if a != "--them-only"]
    only = "--them-only" in sys.argv
    cut, mode = int(os.environ.get("CUT", "3000")), os.environ.get("MODE", "reproduce")
    with fl.folder(suite.LINES_OF.fill) as at:
        for line in lines:
            words, env = fl.words_of(suite._here(line))
            fs.refuse(["", *words], env)
            code, out, err = official(suite.PROGRAM, words, at.where, env)
            theirs = at.written()
            print(f"=== FreeSurfer {line}: status {code}\n{out[:cut]}\n--err {err[:cut]}")
            print({k: len(v) for k, v in theirs.items()})
            if only:
                continue
            given = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", **freesurfer_env(), **env, "LARMORX_UPSTREAM_DEFECTS": mode}  # fmt: skip
            done = subprocess.run([os.environ["CAND"], suite.PROGRAM, *words], cwd=at.where, env=given, capture_output=True, text=True, errors="replace")  # fmt: skip
            ours = at.written()
            shown = "(the same)" if done.stdout == out else done.stdout[:cut]
            print(
                f"=== the candidate: status {done.returncode}\n{shown}\n--err {done.stderr[:cut]}"
            )
            for k in sorted(set(theirs) | set(ours)):
                print("  ", k, "equal" if theirs.get(k) == ours.get(k) else "DIFFERS")


if __name__ == "__main__":
    main()
