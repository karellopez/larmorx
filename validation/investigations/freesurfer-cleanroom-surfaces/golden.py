# SPDX-License-Identifier: Apache-2.0
"""The golden cases of ``crates/larmorx-fs-surfaces/tests/inflate.rs`` beside FreeSurfer's ``mris_inflate``: the test writes each case's
surface, words and answers into a folder, FreeSurfer's program (a black box) runs on the same surfaces, and every coordinate, face, value and
line is compared (the creator's line, the time stamps and the resource usage aside).

    FS_SURFACES_GOLDEN_DUMP=<folder> cargo test --release -p larmorx-fs-surfaces --test inflate golden
    PYTHONPATH=validation/src python -P golden.py <folder>

``golden.py --told <folder>``: the cases of ``tests/inflate_told.rs`` (``-v``, ``-w``; the folder made with ``FS_SURFACES_TOLD_DUMP``) beside
``fs_inflate_diagnostics``, a prebuilt program that makes the calls of the specification with FreeSurfer's library. FreeSurfer's own program is
never run with those two options: its licence check would print the licence file.

``golden.py --sphere <folder>``: the cases of ``tests/sphere_literal.rs`` (the folder made with ``FS_SURFACES_SPHERE_DUMP``) beside
FreeSurfer's ``mris_sphere``: the status, every line, every energy it computes among them, and the sphere, with ``reproduce``.

``golden.py --register <folder>``: the same for ``tests/register.rs`` (the folder made with ``FS_SURFACES_REGISTER_DUMP``) and ``mris_register``.

``golden.py --remesh <folder>``: the same for ``tests/remesh.rs`` (the folder made with ``FS_SURFACES_REMESH_DUMP``) and ``mris_remesh``.
"""

from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity.freesurfer_file_names import official
from larmorx_validation.parity.freesurfer_inflate import mask, told
from larmorx_validation.parity.freesurfer_lines import capped


def beside_the_library(folder: Path) -> int:
    program = (
        workspace() / "oracles" / "freesurfer-8.2.0-unit" / "probes" / "fs_inflate_diagnostics"
    )
    env = {
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
        "USER": "someone",
        "HOST": "here",
        "OMP_NUM_THREADS": "1",
    }
    steady = lambda t: "".join(  # noqa: E731
        x for x in t.splitlines(True) if not x.startswith(("mris_inflate ", "inflation took"))
    )
    wrong = 0
    for case in sorted(folder.iterdir()):
        words, out, err = (case / "said").read_bytes().decode().split("\n=====\n")
        with tempfile.TemporaryDirectory() as made:
            at = Path(made)
            shutil.copyfile(case / "lh.in", at / "lh.in")
            line = [str(program), *words.split(), "lh.in", "lh.out"]
            done = subprocess.run(line, cwd=at, env=env, capture_output=True, timeout=60, check=False)  # fmt: skip
            bad = [n for n, a, b in (("output", done.stdout, out), ("errors", done.stderr, err)) if steady(a.decode()) != b]  # fmt: skip
            theirs, mine = ({f.name for f in d.iterdir()} - {"said"} for d in (at, case))
            bad += sorted(theirs ^ mine)
            bad += [f for f in sorted(theirs & mine) if told((at / f).read_bytes()) != told((case / f).read_bytes())]  # fmt: skip
        wrong += bool(bad)
        print(case.name, repr(words), ", ".join(bad) or "the same")
    return 1 if wrong else 0


def spheres(folder: Path) -> int:
    hidden = ("VmPeak", "FSRUNTIME@", "spherical transformation took", "available threads")
    steady = lambda t: "".join(x for x in t.splitlines(True) if not any(h in x for h in hidden))  # noqa: E731
    wrong = 0
    for case in sorted(folder.iterdir()):
        words, mode, status, out, err = (case / "said").read_bytes().decode().split("\n=====\n")
        with tempfile.TemporaryDirectory() as made:
            at = Path(made)
            for f in ("lh.i", "lh.smoothwm"):
                shutil.copyfile(case / f, at / f)
            line = [*words.split(), f"{made}/lh.i", f"{made}/lh.o"]
            env = {"USER": "someone", "FREESURFER_logSSE": "1"}
            with capped():
                code, *streams = official("mris_sphere", line, at, env)
            theirs = [steady(s.replace(made, "<dir>")) for s in streams]
            mine = [out, "".join(x for x in err.splitlines(True) if not x.startswith("larmorx: "))]
            bad = ["status"] if (code if code >= 0 else 128 - code) != int(status) else []
            bad += [n for n, a, b in zip(("output", "errors"), theirs, mine, strict=True) if a != b]
            a, b = at / "lh.o", case / "lh.o"
            same = a.is_file() == b.is_file()
            if not same or (a.is_file() and told(a.read_bytes()) != told(b.read_bytes())):
                bad.append("the sphere")
        # (the default corrects a defect there: only a difference is expected)
        wrong += bool(bad) and mode == "reproduce"
        print(case.name, mode, repr(words), ", ".join(bad) or "the same")
    return 1 if wrong else 0


def registrations(folder: Path) -> int:
    hidden = ("VmPeak", "FSRUNTIME@", "registration took", "elapsed since", "Global() done", "cwd ")  # fmt: skip
    steady = lambda t: "".join(x for x in t.splitlines(True) if not any(h in x for h in hidden))  # noqa: E731
    wrong = 0
    for case in sorted(folder.iterdir()):
        words, mode, status, out, err = (case / "said").read_bytes().decode().split("\n=====\n")
        made = {"said", "lh.o", "lh.jac"}
        with tempfile.TemporaryDirectory() as folder_:
            at = Path(folder_)
            for f in case.iterdir():
                if f.name not in made:
                    shutil.copyfile(f, at / f.name)
            line = [w.replace("@", f"{at}/").replace("%", at.name) for w in f"{words} @lh.sphere @map.mgh @lh.o".split()]  # fmt: skip
            env = {"USER": "someone", "FREESURFER_logSSE": "1"}
            with capped():
                code, *streams = official("mris_register", line, at, env)
            theirs = [
                steady(s.replace(str(at), "<dir>").replace(at.name, "<name>")) for s in streams
            ]
            mine = [out, "".join(x for x in err.splitlines(True) if not x.startswith("larmorx: "))]
            bad = ["status"] if (code if code >= 0 else 128 - code) != int(status) else []
            bad += [n for n, a, b in zip(("output", "errors"), theirs, mine, strict=True) if a != b]
            for f in ("lh.o", "lh.jac"):
                a, b = at / f, case / f
                same = a.is_file() == b.is_file()
                if not same or (a.is_file() and told(a.read_bytes()) != told(b.read_bytes())):
                    bad.append(f)
        # (the default corrects a defect there: only a difference is expected)
        wrong += bool(bad) and mode == "reproduce"
        print(case.name, mode, repr(words), ", ".join(bad) or "the same")
    return 1 if wrong else 0


def remeshed(folder: Path) -> int:
    wrong = 0
    for case in sorted(folder.iterdir()):
        words, mode, status, out, err = (case / "said").read_bytes().decode().split("\n=====\n")
        with tempfile.TemporaryDirectory() as made:
            at = Path(made)
            shutil.copyfile(case / "lh.i", at / "lh.i")
            code, *streams = official("mris_remesh", [*words.split(), "-i", "lh.i", "-o", "lh.o"], at, {})  # fmt: skip
            code = code if code >= 0 else 128 - code
            bad = ["status"] if code != int(status) else []
            mine = [out, "".join(x for x in err.splitlines(True) if not x.startswith("larmorx: "))]
            bad += [
                n for n, a, b in zip(("output", "errors"), streams, mine, strict=True) if a != b
            ]
            theirs = (at / "lh.o").read_bytes() if (at / "lh.o").is_file() else b""
            bad += ["surface"] if told(theirs) != told((case / "lh.o").read_bytes()) else []
        # (the default corrects a defect there: only a difference is expected)
        wrong += bool(bad) and mode == "reproduce"
        print(case.name, mode, repr(words), ", ".join(bad) or "the same")
    return 1 if wrong else 0


def main() -> int:
    if sys.argv[1] == "--register":
        return registrations(Path(sys.argv[2]))
    if sys.argv[1] == "--remesh":
        return remeshed(Path(sys.argv[2]))
    if sys.argv[1] == "--told":
        return beside_the_library(Path(sys.argv[2]))
    if sys.argv[1] == "--sphere":
        return spheres(Path(sys.argv[2]))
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
