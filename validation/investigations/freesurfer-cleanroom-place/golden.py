# SPDX-License-Identifier: Apache-2.0
"""The golden cases of ``crates/larmorx-fs-surfaces/tests/place_golden.rs`` beside FreeSurfer's ``mris_place_surface``: the test writes each case's
head, words, lines and output into a folder; FreeSurfer's program (a black box, through the oracle-output cache) runs on a copy of the head, and
every coordinate, face, value and line is compared (what the test leaves out of its lines aside).

    FS_PLACE_GOLDEN_DUMP=<folder> cargo test --release -p larmorx-fs-surfaces --test place_golden golden
    PYTHONPATH=validation/src python -P golden.py <folder> [--show]
"""

from __future__ import annotations

import difflib
import re
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import cases  # noqa: F401  (beside this file: it puts the open tools on the path)
import placement as pl
from compare import official_env, ws
from larmorx_validation import oracle_cache

# (the last: a number of FreeSurfer's memory)
OWN = ("cd ", "setenv ", "mris_place_surface --", "mris_autodet_gwstats --", "larmorx: ", " ah ")
MARKS = ("VMPeak", "VmPeak", "host=", "finished in", "positioning took", "#ET#", "vno start")


def plain(text: str, folder: str) -> str:
    """As the test's ``plain``."""
    lines = []
    for line in text.replace(folder, "<dir>").splitlines():
        if line.startswith(OWN):
            continue
        for mark in MARKS:
            if mark in line:
                line = line[: line.index(mark)] + mark
                break
        lines.append(line + "\n")
    return "".join(lines)


def numbers(b: bytes) -> bytes:
    """As the test's ``numbers``."""
    if not b.startswith(b"\xff\xff\xfe"):
        return b
    at = b.index(b"\n\n") + 2
    n, f = (int.from_bytes(b[at + k : at + k + 4], "big") for k in (0, 4))
    return b[at : at + 8 + 12 * (n + f)]


def main() -> int:
    wrong = 0
    for case in sorted(p for p in Path(sys.argv[1]).iterdir() if p.is_dir()):
        words, said = (case / "words").read_text(), (case / "said").read_text()
        at = ws() / "oracles" / "inputs" / "fs-place-cleanroom" / f"golden-{case.name}"
        shutil.rmtree(at, ignore_errors=True)
        shutil.copytree(case, at)
        for name in ("words", "said", "lh.out"):
            (at / name).unlink(missing_ok=True)
        given = sorted(at.iterdir())
        argv = [re.sub(r"^@", f"{at}/", w) for w in words.split()]
        program = argv.pop(0) if argv[0] == "mris_autodet_gwstats" else "mris_place_surface"
        env = {**official_env(1, at), "SUBJECTS_DIR": str(at)}
        done = oracle_cache.run([program, *argv], env=env, cwd=at, outputs=[at], policy=pl.sp.policy(1), timeout=3600, runner="fs-place-cleanroom", inputs=given)  # fmt: skip
        theirs = plain(done.stdout, str(at)) + "=====\n" + plain(done.stderr, str(at))
        bad = [] if theirs == said else ["lines"]
        if done.returncode != 0:
            bad.append(f"status {done.returncode}")
        if numbers((at / "lh.out").read_bytes()) != numbers((case / "lh.out").read_bytes()):
            bad.append("numbers")
        wrong += bool(bad)
        print(case.name, ", ".join(bad) or "the same")
        a, b = theirs.splitlines(), said.splitlines()
        if "--show" in sys.argv and a != b:
            print(
                "\n".join(
                    list(difflib.unified_diff(a, b, "FreeSurfer", "larmorx", lineterm="", n=0))[
                        2:12
                    ]
                )
            )
        shutil.rmtree(at)
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
