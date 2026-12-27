# SPDX-License-Identifier: Apache-2.0
"""The golden cases of ``crates/larmorx-fs-cortex/tests/segreg.rs``, ``vol2surf.rs``, ``surf2surf.rs`` and ``label2vol.rs`` beside FreeSurfer's programs: the test writes each case's subject,
volumes, words and answers into a folder, FreeSurfer's program (a black box) runs on the same files, and its status, every line and every
file are compared (what the machine and the moment say aside).

    FS_CORTEX_GOLDEN_DUMP=<folder> cargo test --release -p larmorx-fs-cortex --test segreg --test vol2surf --test surf2surf --test label2vol golden
    PYTHONPATH=validation/src python -P golden.py <folder>
"""

from __future__ import annotations

import re
import shutil
import sys
import tempfile
from pathlib import Path

from larmorx_validation.parity.freesurfer_file_names import official
from larmorx_validation.parity.freesurfer_lines import capped

OWN = ("cd ", "sysname ", "hostname ", "machine ", "user ", "SynthSeed ", "OptimizationTime ",
       "Search time ", "# created by ", "larmorx: ", "MRIseg2SegPVF(): done t = ")  # fmt: skip


def numbers(line: str) -> list[str] | None:
    words = line.split()
    try:
        [float(w) for w in words]
    except ValueError:
        return None
    return words


def steady(text: str) -> str:
    """The test's ``steady``: the lines without what the machine, the moment and larmorx's notices say."""
    to = []
    for line in text.splitlines(True):
        if line.startswith(OWN):
            continue
        words = numbers(line)
        to.append(" ".join(words[:9]) + "\n" if words and len(words) == 10 else line)
    return "".join(to)


def undated(b: bytes) -> bytes:
    """A volume without the command line it records (the test's ``undated``)."""
    return re.sub(rb".{12}ProgramName: [^\0]*\0", b"", b, flags=re.DOTALL)


def main() -> int:
    wrong = 0
    for case in sorted(Path(sys.argv[1]).iterdir()):
        words, status, out, err = (case / "said").read_bytes().decode().split("\n=====\n")
        with tempfile.TemporaryDirectory() as folder:
            at = Path(folder)
            shutil.copytree(case, at, dirs_exist_ok=True)
            shutil.rmtree(at / "mine")
            (at / "o").mkdir()
            named = case / "program"
            program = named.read_text() if named.exists() else "mri_segreg"
            own = ["--target-volume", "@/s/mri/orig.mgh"] if program == "mri_segreg" else []
            env = {"SUBJECTS_DIR": folder}
            if program == "mri_label2vol":
                env |= {"FREESURFER_SEED": "7", "OMP_NUM_THREADS": "1"}
            if (at / "lib/bem").exists() or (at / "FreeSurferColorLUT.txt").exists():
                env["FREESURFER_HOME"] = folder
            line = [w.replace("@", folder) for w in [*own, *words.split()]]
            with capped():
                code, *streams = official(program, line, at, env)
            show = lambda t, folder=folder: steady(t.replace(folder, "@").replace("\0", ""))  # noqa: E731
            theirs = {f.name: undated(f.read_bytes()) for f in (at / "o").iterdir()}
        mine = {f.name: f.read_bytes() for f in (case / "mine").iterdir()}
        bad = [n for n, a, b in (("output", streams[0], out), ("errors", streams[1], err)) if show(a) != b.replace("\0", "")]  # fmt: skip
        bad += ["status"] if code != int(status) else []
        bad += sorted(theirs.keys() ^ mine.keys())
        for name in sorted(theirs.keys() & mine.keys()):
            text = named.exists() or name.endswith(".mgh")  # (another program's files: every byte)
            a = theirs[name] if text else show(theirs[name].decode()).encode()
            a = a.replace(folder.encode(), b"@")
            bad += [name] if a != mine[name] else []
        wrong += bool(bad)
        print(case.name, repr(words), ", ".join(bad) or "the same")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
