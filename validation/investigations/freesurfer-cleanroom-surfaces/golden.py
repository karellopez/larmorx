# SPDX-License-Identifier: Apache-2.0
"""The golden cases of ``crates/larmorx-fs-surfaces/tests/inflate.rs`` beside FreeSurfer's ``mris_inflate``: the test writes each case's
surface, words and answers into a folder, FreeSurfer's program (a black box) runs on the same surfaces, and every coordinate, face, value and
line is compared (the creator's line, the time stamps and the resource usage aside).

    FS_SURFACES_GOLDEN_DUMP=<folder> cargo test --release -p larmorx-fs-surfaces --test inflate golden
    PYTHONPATH=validation/src python -P golden.py <folder>
"""

from __future__ import annotations

import shutil
import sys
import tempfile
from pathlib import Path

from larmorx_validation.parity.freesurfer_file_names import official
from larmorx_validation.parity.freesurfer_inflate import mask, told
from larmorx_validation.parity.freesurfer_lines import capped


def main() -> int:
    wrong = 0
    for case in sorted(Path(sys.argv[1]).iterdir()):
        words, out, err = (case / "said").read_bytes().decode().split("\n=====\n")
        with tempfile.TemporaryDirectory() as folder:
            at = Path(folder)
            shutil.copyfile(case / "lh.in", at / "lh.in")
            line = [*words.split(), f"{folder}/lh.in", f"{folder}/lh.out"]
            with capped():
                _, *streams = official("mris_inflate", line, at, {"USER": "someone"})
            theirs = [mask(s.replace(folder, "<dir>")) for s in streams]
            mine = [mask("".join(x for x in s.splitlines(True) if not x.startswith("larmorx: ")))
                    for s in (out, err)]  # fmt: skip
            bad = [n for n, a, b in zip(("output", "errors"), theirs, mine, strict=True) if a != b]
            for f in ("lh.out", "lh.sulc"):
                a, b = at / f, case / f
                same = a.is_file() == b.is_file() and (
                    not a.is_file() or told(a.read_bytes()) == told(b.read_bytes())
                )
                bad += [] if same else [f]
        wrong += bool(bad)
        print(case.name, repr(words), ", ".join(bad) or "the same")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
