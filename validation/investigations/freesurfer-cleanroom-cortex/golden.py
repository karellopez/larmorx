# SPDX-License-Identifier: Apache-2.0
"""The golden cases of ``crates/larmorx-fs-cortex/tests/segreg.rs``, ``vol2surf.rs``, ``surf2surf.rs``, ``label2vol.rs``, ``preproc.rs``, ``surfcluster.rs`` and ``fwhm.rs`` beside FreeSurfer's programs: the test writes each case's subject,
volumes, words and answers into a folder, FreeSurfer's program (a black box) runs on the same files, and its status, every line and every
file are compared (what the machine and the moment say aside).

    FS_CORTEX_GOLDEN_DUMP=<folder> cargo test --release -p larmorx-fs-cortex --test segreg --test vol2surf --test surf2surf --test label2vol --test preproc --test surfcluster --test fwhm golden
    PYTHONPATH=validation/src python -P golden.py <folder>
"""

from __future__ import annotations

import re
import shutil
import sys
import tempfile
from pathlib import Path

from larmorx_validation.parity.freesurfer_file_names import official
from larmorx_validation.parity.freesurfer_fwhm import report
from larmorx_validation.parity.freesurfer_lines import capped

OWN = ("cd ", "sysname ", "hostname ", "machine ", "user ", "SynthSeed ", "OptimizationTime ",
       "Search time ", "# created by ", "larmorx: ", "MRIseg2SegPVF(): done t = ")  # fmt: skip

#: What the table of ``mri_surfcluster`` says of the machine and the moment.
TABLE = (b"# CreationTime ", b"# cmdline ", b"# cwd ", b"# sysname ", b"# hostname ", b"# machine ")


#: What ``mri_fwhm``'s report says of them.
REPORT = (b"FREESURFER_HOME ", b"cwd ", b"cmdline ", b"timestamp ", b"sysname ", b"hostname ", b"machine ", b"user ")  # fmt: skip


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


def steady_script(text: str) -> str:
    """``preproc.rs``'s ``steady``: the lines of ``mris_preproc`` without the system's line, dates, the process's number, files' users and times."""
    to, script, folder = [], 0, False
    for line in text.splitlines(True):
        if "bin/mris_preproc " in line:
            script = 3
            to.append("mris_preproc " + line.split("bin/mris_preproc ", 1)[1])
            continue
        script = max(script - 1, 0)
        here, folder = folder, line.startswith("tmpdir is ")
        if here and not line.startswith("Src "):
            continue
        words = line.split()
        if script == 1 or line.startswith((*OWN[:5], "larmorx: ")):
            continue
        if len(words) == 6 and words[0] in ("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"):
            line = "<date>\n"
        elif line.startswith("#@# "):
            line = " ".join(words[:3]) + "\n"
        elif len(words) == 9 and line.startswith("-r"):
            line = f"{words[4]} {words[8]}\n"
        to.append(line)
    return re.sub(r"tmp\.mris_preproc\.\d+", "tmp.mris_preproc.*", "".join(to))


def script(case: Path) -> list[str]:
    """What differs of a case of ``preproc.rs``: every file made, changed or taken away in the whole folder is compared."""
    words, status, out, err = (case / "said").read_bytes().decode().split("\n=====\n")
    skip = ("mine", "said", "program")

    def listed(at: Path) -> dict[str, bytes]:
        every = ((p, p.is_dir()) for p in at.rglob("*"))
        return {f"{p.relative_to(at)}{'/' * d}": b"" if d else p.read_bytes() for p, d in every}

    with tempfile.TemporaryDirectory() as folder:
        at = Path(folder)
        for p in case.iterdir():
            if p.name not in skip:
                (shutil.copytree if p.is_dir() else shutil.copyfile)(p, at / p.name)
        (at / "o").mkdir()
        before = listed(at)
        env = {"SUBJECTS_DIR": folder, "FREESURFER_HOME": folder, "TZ": "UTC", "OMP_NUM_THREADS": "1"}  # fmt: skip
        with capped():
            code, *streams = official("mris_preproc", [w.replace("@", folder) for w in words.split()], at, env)  # fmt: skip
        after = listed(at)
        plain = lambda t: steady_script(t.replace("\0", "").replace(folder, "@"))  # noqa: E731
        theirs = {steady_script(n): plain(b.decode()).encode() if n.endswith(".log") else b for n, b in after.items() if before.get(n) != b}  # fmt: skip
        theirs |= {n: b"gone" for n in before if n not in after and not n.endswith("/")}
    mine = listed(case / "mine")
    # (a folder that was taken away is a file `gone` here; one that holds a file of ours is there because of it)
    mine = {n: b for n, b in mine.items() if not n.endswith("/") or n in theirs}
    bad = [n for n, a, b in (("output", streams[0], out), ("errors", streams[1], err)) if plain(a) != b]  # fmt: skip
    bad += ["status"] if code != int(status) else []
    bad += sorted(theirs.keys() ^ mine.keys())
    return bad + [n for n in sorted(theirs.keys() & mine.keys()) if theirs[n] != mine[n]]


def main() -> int:
    wrong = 0
    for case in sorted(Path(sys.argv[1]).iterdir()):
        words, status, out, err = (case / "said").read_bytes().decode().split("\n=====\n")
        if (case / "program").exists() and (case / "program").read_text() == "mris_preproc":
            bad = script(case)
            wrong += bool(bad)
            print(case.name, repr(words), ", ".join(bad) or "the same")
            continue
        with tempfile.TemporaryDirectory() as folder:
            at = Path(folder)
            shutil.copytree(case, at, dirs_exist_ok=True)
            shutil.rmtree(at / "mine")
            (at / "o").mkdir()
            named = case / "program"
            program = named.read_text() if named.exists() else "mri_segreg"
            own = ["--target-volume", "@/s/mri/orig.mgh"] if program == "mri_segreg" else []
            env = {"SUBJECTS_DIR": folder}
            if program in ("mri_label2vol", "mri_surfcluster"):
                env |= {"FREESURFER_SEED": "7", "OMP_NUM_THREADS": "1", "FREESURFER_HOME": folder}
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
            if a.startswith(b"# Cluster Growing Summary"):
                a = b"".join(x for x in a.splitlines(True) if not x.startswith(TABLE))
            if a.startswith(b"\n8.2.0\n"):
                a = b"".join(x for x in report(a).splitlines(True) if not x.startswith(REPORT))
            bad += [name] if a != mine[name] else []
        wrong += bool(bad)
        print(case.name, repr(words), ", ".join(bad) or "the same")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
