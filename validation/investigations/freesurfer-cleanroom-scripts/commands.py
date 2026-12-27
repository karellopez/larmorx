# SPDX-License-Identifier: Apache-2.0
"""The commands of FreeSurfer's longitudinal scripts and of larmorx's clean rooms, line by line, with stand-ins in the place of the programs that they
start (the open probe's, ``../freesurfer-small-scripts-probe/cases.py``: small scripts that write down their call, make their output files and fail
when told to). The official scripts are run, never opened; larmorx's side is the crate's example program, which takes the same stand-ins:

    cargo build --release -p larmorx-fs-scripts --example scripts_program
    scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-cleanroom-scripts/commands.py [program ...]

Printed: every line whose answer differs from FreeSurfer's with ``reproduce`` (the status, both streams, the files made and what they hold), those that
the default changes with the defects it names, those with names that FreeSurfer's shell reads again (FS-1277: both modes take them as given), and a count.
"""

from __future__ import annotations

import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "freesurfer-small-scripts-probe"), str(HERE.parents[1] / "src")]

import cases  # noqa: E402
from larmorx_validation.freesurfer_unit import freesurfer_env  # noqa: E402
from larmorx_validation.parity.freesurfer_file_names import watching  # noqa: E402

HOME = freesurfer_env()["FREESURFER_HOME"]
PROGRAM = HERE.parents[2] / "target/release/examples/scripts_program"
OPTIONS = {"x.opts": "longmc --no-force-update\nmri_fill -a\n", "two.opts": "longmc -a\nlongmc -b\n", "blank.opts": "longmc --nolog\n\n\n"}  # fmt: skip
#: The folders that the lines run in: a time point and its base, the same with several runs or with control points, two time points, a head.
FOLDERS = {
    "one": cases.LONG | OPTIONS | {"d/": ""}, "runs": cases.MANY | OPTIONS | {"d/": ""}, "control": cases.LONG | cases.CONTROL | OPTIONS | {"d/": ""},
    "points": cases.TWO | OPTIONS | {"d/": ""}, "head": {"in.mgz": "x", "a/in.mgz": "y", "d/": ""},
}  # fmt: skip
#: Each script's lines by folder: before the arguments variables (a dash before one that is taken away), before them in ``"!..."`` what is done to the
#: folder first; ``@D`` is the folder.
LINES: dict[str, list[tuple[str, list[str]]]] = {
    "longmc": [
        ("runs", [
            "\"!rm one/mri/orig/001-iscale.txt one/mri/orig/003.lta\" -long one b",
            "\"!rm one/mri/orig/001.lta one/mri/orig/003-iscale.txt\" -long one b",
            "\"!mv one/mri/orig/001.mgz one/mri/orig/001.MGZ\" -long one b",
            "\"!rm one/mri/orig/002.mgz one/mri/orig/003.mgz; mkdir one/mri/orig/sub; mv one/mri/orig/001.mgz one/mri/orig/sub/007.MGZ\" -long one b --nolog",
            "\"!rm one/mri/orig/00*.mgz; mkdir -p one/mri/orig/sub; echo x > one/mri/orig/0011.mgz\" -long one b",
            "\"!rm -r one/mri/orig; mkdir one/mri/orig\" -long one b --log none/x.log",
            "-long one b --log none/x.log",
            "-long one b --log d",
            "FS_TMPDIR=@D/d -long one b -conf2hires -sd",
            "SUBJECTS_DIR=. -long one b",
            "-SUBJECTS_DIR= -long one b",
            "-long / b",
            "-long one b c",
            "-long -s b",
            "-long -x b",
            "-long \"\" b",
            "-long one b -s \"\"",
            "-long one b --tmp",
            "-long one b -s a/x",
            "\"!rm one/mri/orig/001-iscale.txt; ln -s nowhere one/mri/orig/001-iscale.txt\" -long one b",
            "\"!mkdir -p one.long.b/mri/001.lta\" -long one b",
            "RCA_LONGMC_FORCE_UPDATE=x -long one b",
            "RCA_LONGMC_FORCE_UPDATE= -long one b",
            "RCA_LONGMC_FORCE_UPDATE=2 -long one b",
            "RCA_LONGMC_FORCE_UPDATE=00 -long one b",
            "RCA_LONGMC_FORCE_UPDATE=x -long one b -force-update",
            "RCA_LONGMC_FORCE_UPDATE=x -long one b -conf2hires",
            "RCA_LONGMC_FORCE_UPDATE= -long one b -s z",
            "\"!mkdir -p one.long.b/mri; echo x > one.long.b/mri/orig.mgz; echo x > one.long.b/mri/rawavg.mgz\" RCA_LONGMC_FORCE_UPDATE= -long one b",
            "\"!mkdir -p one.long.b/mri; echo x > one.long.b/mri/orig.mgz; echo x > one.long.b/mri/rawavg.mgz\" RCA_LONGMC_FORCE_UPDATE=0 -long one b",
            "\"!mkdir -p one.long.b/mri; echo x > one.long.b/mri/orig.mgz; echo x > one.long.b/mri/rawavg.mgz\" RCA_LONGMC_FORCE_UPDATE=00 -long one b",
            "\"!mkdir -p one.long.b/mri; echo x > one.long.b/mri/orig.mgz; echo x > one.long.b/mri/rawavg.mgz\" RCA_LONGMC_FORCE_UPDATE=x -long one b",
            "\"!mkdir -p one.long.b/mri; echo x > one.long.b/mri/orig.mgz; echo x > one.long.b/mri/rawavg.mgz\" RCA_LONGMC_FORCE_UPDATE=2 -long one b",
            "\"!mkdir -p one.long.b/mri; echo x > one.long.b/mri/orig.mgz; echo x > one.long.b/mri/rawavg.mgz\" RCA_LONGMC_FORCE_UPDATE=0 -long one b -conf2hires",
        ]),
        ("one", [
            "RCA_LONGMC_FORCE_UPDATE=x -long one b",
            "RCA_LONGMC_FORCE_UPDATE= -long one b",
            "RCA_LONGMC_FORCE_UPDATE=2 -long one b",
            "RCA_LONGMC_FORCE_UPDATE=00 -long one b",
            "RCA_LONGMC_FORCE_UPDATE=x -long one b -force-update",
            "RCA_LONGMC_FORCE_UPDATE=x -long one b -conf2hires",
            "RCA_LONGMC_FORCE_UPDATE= -long one b -s z",
            "\"!mkdir -p one.long.b/mri; echo x > one.long.b/mri/orig.mgz; echo x > one.long.b/mri/rawavg.mgz\" RCA_LONGMC_FORCE_UPDATE= -long one b",
            "\"!mkdir -p one.long.b/mri; echo x > one.long.b/mri/orig.mgz; echo x > one.long.b/mri/rawavg.mgz\" RCA_LONGMC_FORCE_UPDATE=0 -long one b",
            "\"!mkdir -p one.long.b/mri; echo x > one.long.b/mri/orig.mgz; echo x > one.long.b/mri/rawavg.mgz\" RCA_LONGMC_FORCE_UPDATE=00 -long one b",
            "\"!mkdir -p one.long.b/mri; echo x > one.long.b/mri/orig.mgz; echo x > one.long.b/mri/rawavg.mgz\" RCA_LONGMC_FORCE_UPDATE=x -long one b",
            "\"!mkdir -p one.long.b/mri; echo x > one.long.b/mri/orig.mgz; echo x > one.long.b/mri/rawavg.mgz\" RCA_LONGMC_FORCE_UPDATE=2 -long one b",
            "\"!mkdir -p one.long.b/mri; echo x > one.long.b/mri/orig.mgz; echo x > one.long.b/mri/rawavg.mgz\" RCA_LONGMC_FORCE_UPDATE=0 -long one b -conf2hires",
            "-long one b --log none/x.log",
            "-long one b --log d",
            "FS_TMPDIR=@D/d -long one b -conf2hires -sd",
            "SUBJECTS_DIR=. -long one b",
            "-SUBJECTS_DIR= -long one b",
            "-long / b",
            "-long one b c",
            "-long -s b",
            "-long -x b",
            "-long \"\" b",
            "-long one b -s \"\"",
            "-long one b --tmp",
            "-long one b -s a/x",
            "\"!mkdir -p one.long.b/mri/001.lta\" -long one b",
        ]),
    ],
    "rca-base-init": [
        ("points", [
            "-base b -tp one -nobase-init",
            "-base b -nobase-init -noskullstrip",
            "-base b -tp one -log none/r.log -nobase-init -noskullstrip",
            "-base b -tp one -tp two -log r.log",
            "-base b -tp one -tp two -log r.log -cf r.cmd -sf r.st",
            "-base b -tp one -tp two -cf none/r.cmd",
            "-base b -tp one -tp two -sf none/r.st",
            "-base b -tp one -tp two -log none/a -cf none/b -sf none/c",
            "SUBJECTS_DIR=. -base b -tp one -tp two",
            "SUBJECTS_DIR=. -base b -tp one -tp two -nobase-init",
            "-SUBJECTS_DIR= -base b -tp one",
            "-SUBJECTS_DIR= -base b",
            "-base b -tp one -tp one -base one",
            "-tp one -base b -x",
            "-tp one -base one",
            "-base one -tp one -x",
            "-base \"\" -tp one",
            "-base b -tp \"\"",
            "-base -s -tp -x",
            "-base b -tp none",
            "-base b -tp none -tp one",
            "-base b -tp one -base-invol sub/T1.mgz",
            "-base b -tp one -base-invol nothing",
            "-base b -tp one -tp two -base-invol x -base-affine b",
            "-s x/b -tp one",
            "-base b -tp one -base-init -skullstrip -log a -nolog",
            "-base b -tp one -tp two FAIL=mri_robust_template:1",
            "FAIL=mri_robust_template:3 -base-affine b -tp one -tp two",
            "FAIL=mri_convert:2 -base b -tp one",
            "PBS_JOBID=77 -base b -tp one",
            "\"!mkdir -p b/mri; echo x > b/mri/transforms\" -base b -tp one",
            "\"!echo x > b\" -base b -tp one",
            "\"!mkdir -p b/scripts/rca-base-init.log\" -base b -tp one",
            "\"!mkdir -p b/base-tps\" -base b -tp one",
            "\"!mkdir -p b/touch/base.touch\" -base b -tp one",
            "HOME=@D FS_TIME_ALLOW=0 -base b -tp one -tp two",
            "HOME=@D FSTIME_LOAD=0 -base b -tp one",
            "-base \"b c\" -tp one",
            "-base 'b\\tc' -tp one",
            "--base b -tp one",
            "-base b -tp one -version2",
        ]),
    ],
    "rca-long-tp-init": [
        ("control", [
            "-long one b -log r.log",
            "-long one b -log r.log -cf r.cmd",
            "-long one b -log none/r.log",
            "-long one b -cf none/r.cmd",
            "SUBJECTS_DIR=. -long one b",
            "SUBJECTS_DIR=. -long-samseg b x",
            "-SUBJECTS_DIR= -long one b",
            "-long-samseg b",
            "-long-samseg b/ x/y -hemi lh -log @D/r.log",
            "-long-samseg none x",
            "-long one b -sb x/y",
            "-long one b -s x/y",
            "-long one b -sid x/y/",
            "-long one b -subject x -subjid y",
            "-s x -long one b",
            "-long one none",
            "-long none b",
            "-long one b -expert two.opts",
            "-long one b -expert blank.opts",
            "-long one b -expert d",
            "-long one b -expert x.opts -log @D/r.log",
            "FS_RCA_LONG_TP_INIT_CP_FP=1 -long one b -hemi rh",
            "FS_RCA_LONG_TP_INIT_CP_FORCE=x -long one b -dontrun",
            "-long one b -conf2hires -dontrun",
            "-long one b --force-update -uselongbasectrlvol",
            "-long one b -hemi",
            "-long one b -hemi \"\"",
            "\"!echo x > one.long.b\" -long one b",
            "\"!mkdir -p one.long.b/surf/lh.orig\" -long one b",
            "\"!mkdir -p one.long.b/scripts/long.base\" -long one b",
            "\"!mkdir -p one.long.b/touch/em_register.touch\" -long one b",
            "\"!mkdir -p one.long.b/touch/longmc.touch\" -long one b",
            "\"!mkdir -p one.long.b/touch/lh.sphmorph.touch\" -long one b",
            "\"!rm b/surf/rh.sphere\" -long one b",
            "\"!rm b/mri/aseg.mgz\" -long one b",
            "\"!rm b/mri/transforms/talairach.lta\" -long one b",
            "\"!rm one/mri/orig/001.mgz\" -long one b -log @D/r.log",
            "\"!chmod 600 b/surf/lh.white; chmod 755 b/mri/aseg.mgz\" -long one b -cp-fp",
            "PBS_JOBID=7 -long one b",
            "-long \"\" b",
            "-long / b",
            "-long one b -sf none/x",
            "-long one b -dontrun -log none/r.log",
            "-long one b -dontrun -cf none/r.log",
            "-long one b -dontrun -log none/r.log -hemi rh",
            "-long-samseg b x -dontrun -log none/r.log",
            "-long-samseg b x -log none/r.log",
            "-long one b -dontrun -log none/a -cf none/b",
            "-long one b -log d",
            "-long one b -cf d",
        ]),
        ("one", [
            "-long one b -log r.log",
            "-long one b -log r.log -cf r.cmd",
            "-long one b -log none/r.log",
            "-long one b -cf none/r.cmd",
            "SUBJECTS_DIR=. -long one b",
            "SUBJECTS_DIR=. -long-samseg b x",
            "-SUBJECTS_DIR= -long one b",
            "-long-samseg b",
            "-long-samseg b/ x/y -hemi lh -log @D/r.log",
            "-long-samseg none x",
            "-long one b -sb x/y",
            "-long one b -s x/y",
            "-long one b -sid x/y/",
            "-long one b -subject x -subjid y",
            "-s x -long one b",
            "-long one none",
            "-long none b",
            "-long one b -expert two.opts",
            "-long one b -expert blank.opts",
            "-long one b -expert d",
            "-long one b -expert x.opts -log @D/r.log",
            "FS_RCA_LONG_TP_INIT_CP_FP=1 -long one b -hemi rh",
            "FS_RCA_LONG_TP_INIT_CP_FORCE=x -long one b -dontrun",
            "-long one b -conf2hires -dontrun",
            "-long one b --force-update -uselongbasectrlvol",
            "-long one b -hemi",
            "-long one b -hemi \"\"",
            "\"!echo x > one.long.b\" -long one b",
            "\"!mkdir -p one.long.b/surf/lh.orig\" -long one b",
            "\"!mkdir -p one.long.b/scripts/long.base\" -long one b",
            "\"!mkdir -p one.long.b/touch/em_register.touch\" -long one b",
            "\"!mkdir -p one.long.b/touch/longmc.touch\" -long one b",
            "\"!mkdir -p one.long.b/touch/lh.sphmorph.touch\" -long one b",
            "\"!rm b/surf/rh.sphere\" -long one b",
            "\"!rm b/mri/aseg.mgz\" -long one b",
            "\"!rm b/mri/transforms/talairach.lta\" -long one b",
            "\"!rm one/mri/orig/001.mgz\" -long one b -log @D/r.log",
            "\"!chmod 600 b/surf/lh.white; chmod 755 b/mri/aseg.mgz\" -long one b -cp-fp",
            "PBS_JOBID=7 -long one b",
            "-long \"\" b",
            "-long / b",
            "-long one b -sf none/x",
            "FS_RCA_LONG_TP_INIT_CP_FP=x -long one b",
            "FS_RCA_LONG_TP_INIT_CP_FP=2 -long one b",
            "FS_RCA_LONG_TP_INIT_CP_FP= -long one b",
            "FS_RCA_LONG_TP_INIT_CP_FORCE= -long one b",
            "FS_RCA_LONG_TP_INIT_CP_FORCE=-1 -long one b",
            "FS_RCA_LONG_TP_INIT_CP_FORCE=00 -long one b -dontrun",
            "FS_RCA_LONG_TP_INIT_CP_FP=x FS_RCA_LONG_TP_INIT_CP_FORCE=y -long one b",
            "\"!mkdir -p one.long.b/mri one.long.b/surf; echo x > one.long.b/mri/brainmask_b.mgz; echo x > one.long.b/surf/lh.orig; echo x > one.long.b/surf/lh.sphere\" FS_RCA_LONG_TP_INIT_CP_FORCE= -long one b",
            "\"!mkdir -p one.long.b/mri one.long.b/surf; echo x > one.long.b/mri/brainmask_b.mgz; echo x > one.long.b/surf/lh.orig; echo x > one.long.b/surf/lh.sphere\" FS_RCA_LONG_TP_INIT_CP_FORCE=x -long one b",
            "\"!mkdir -p one.long.b/mri one.long.b/surf; echo x > one.long.b/mri/brainmask_b.mgz; echo x > one.long.b/surf/lh.orig; echo x > one.long.b/surf/lh.sphere\" FS_RCA_LONG_TP_INIT_CP_FORCE=2 -long one b",
            "\"!mkdir -p one.long.b/mri one.long.b/surf; echo x > one.long.b/mri/brainmask_b.mgz; echo x > one.long.b/surf/lh.orig; echo x > one.long.b/surf/lh.sphere\" FS_RCA_LONG_TP_INIT_CP_FP=x -long one b",
            "FS_RCA_LONG_TP_INIT_CP_FP=x",
            "FS_RCA_LONG_TP_INIT_CP_FP=x -long one b -cp-fp",
            "FS_RCA_LONG_TP_INIT_CP_FP=x -long one b -no-cp-fp",
            "FS_RCA_LONG_TP_INIT_CP_FP=x -hemi lh",
            "FS_RCA_LONG_TP_INIT_CP_FP=x -SUBJECTS_DIR= -long one b",
            "FS_RCA_LONG_TP_INIT_CP_FP=x -long one b -zz",
            "-long one b -dontrun -log none/r.log",
            "-long one b -dontrun -cf none/r.log",
            "-long one b -dontrun -log none/r.log -hemi rh",
            "-long-samseg b x -dontrun -log none/r.log",
            "-long-samseg b x -log none/r.log",
            "-long one b -dontrun -log none/a -cf none/b",
            "-long one b -log d",
            "-long one b -cf d",
        ]),
    ],
    "make_upright": [
        ("head", [
            "in.mgz up.mgz up.lta",
            "in.mgz a/up.mgz a/b/up.lta",
            "in.mgz none/x/up.mgz up.lta",
            "-FREESURFER_HOME= in.mgz up.mgz up.lta",
            "\"!echo x > e\" in.mgz e/up.mgz up.lta",
            "\"\" up.mgz up.lta",
            "in.mgz \"\" up.lta",
            "in.mgz /none/up.mgz x",
            "in.mgz up.mgz up.lta 4 5 6",
            "\"in b.mgz\" up.mgz up.lta",
            "'in\\tb.mgz' up.mgz up.lta",
            "-x up.mgz up.lta",
        ]),
    ],
}  # fmt: skip


def made(folder: str, at: Path) -> None:
    for name, text in FOLDERS[folder].items():
        (at / name).parent.mkdir(parents=True, exist_ok=True)
        if name.endswith("/"):
            (at / name).mkdir(exist_ok=True)
        else:
            (at / name).write_text(text)
    cases.stand_ins(at, ("make_upright",) if folder == "head" else ())
    for p in at.rglob("*"):
        os.utime(p, (10**9, 10**9))


def plain(text: str, at: Path) -> str:
    """Without dates, times, numbers of processes, the machine and temporary names."""
    text = text.replace(str(at), "<D>").replace(HOME, "<FS>")
    text = re.sub(cases_date(), "<date>", text)
    for pattern, by in (
        (r"(?m)^@#@.*$", "@#@"), (r"(?m)^Linux .*$", "Linux *"), (r"(?m)^pid \d+$", "pid *"), (r"(?m)^(Longmc-Run-Time-\w+) .*$", r"\1 *"),
        (r"tmp\.make_upright\.\d+(\.\d+)?", "tmp.make_upright.*"), (r"/tmp\.\w{6}\b", "/tmp.*"),
        # (larmorx gives a program the files that the script names from its folder by their whole names)
        (r"(?m)^((?:stand-in )?mri_concatenate_lta -invert1) (?:\S*/)?(\S+) (\S+) (?:\S*/)?(\S+)$", r"\1 \2 \3 \4"),
    ):  # fmt: skip
        text = re.sub(pattern, by, text)
    return text


def cases_date() -> str:
    return r"\b[A-Z][a-z]{2} [A-Z][a-z]{2} [ \d]\d \d\d:\d\d:\d\d \S+ \d{4}\b"


def answer(argv: list[str], line: str, folder: str, more: dict[str, str]) -> tuple[dict, list[str]]:
    """What a program leaves of the line, each part by its name, and the defects it names."""
    words = shlex.split(line)
    before = [words.pop(0)[1:]] if words[:1] and words[0].startswith("!") else []
    with tempfile.TemporaryDirectory() as t:
        at = Path(t) / "w"
        at.mkdir()
        made(folder, at)
        for command in before:
            subprocess.run(["bash", "-c", command], cwd=at, check=True)
        env = {"PATH": f"{at}/bin:{HOME}/bin:/usr/bin:/bin", "STAND_IN_FOLDER": str(at), "LC_ALL": "C", "TZ": "UTC", "HOME": str(at), "USER": "someone", "FREESURFER_HOME": HOME, "FREESURFER": HOME, "SUBJECTS_DIR": str(at), **more}  # fmt: skip
        while words and re.match(r"-?[A-Z][A-Z_]*=", words[0]):
            name, _, value = words.pop(0).partition("=")
            env[name] = value.replace("@D", str(at))
            if name[0] == "-":
                del env[name]
                env.pop(name[1:], None)
        if watching(argv[-1], words, env):
            raise SystemExit(f"{line}: never given to a program of FreeSurfer's")
        old = {p: p.lstat().st_mtime_ns for p in at.rglob("*")}
        r = subprocess.run([*argv, *(w.replace("@D", str(at)) for w in words)], cwd=at, env=env, capture_output=True, stdin=subprocess.DEVNULL, timeout=120)  # fmt: skip
        out, err = (plain(b.decode("latin-1"), at) for b in (r.stdout, r.stderr))
        notices = [x for x in err.splitlines() if x.startswith("larmorx: ")]
        told = "\n".join(x for x in err.splitlines() if not x.startswith("larmorx: "))
        found = {"status": str(r.returncode), "output": out, "errors": told}
        for p in sorted(at.rglob("*")):
            if old.get(p) != p.lstat().st_mtime_ns:
                name = plain(str(p.relative_to(at)), at)
                found[name] = plain(p.read_text("latin-1"), at) if p.is_file() else "<folder>"
        subprocess.run(["chmod", "-R", "u+rwX", str(at)], check=False)
        return found, sorted({d for n in notices for d in re.findall(r"FS-\d+", n)})


def main() -> int:
    if not PROGRAM.is_file():
        raise SystemExit("build the crate's example program first (this file's first lines)")
    failed = 0
    for script in sys.argv[1:] or LINES:
        count = wrong = 0
        for folder, lines in LINES[script]:
            for line in lines:
                count += 1
                theirs, _ = answer([shutil.which(script, path=f"{HOME}/bin") or script], line, folder, {})  # fmt: skip
                for mode in ("reproduce", "fix"):
                    ours, named = answer([str(PROGRAM), script], line, folder, {"LARMORX_UPSTREAM_DEFECTS": mode})  # fmt: skip
                    # (a relative subjects' folder: larmorx's programs get whole names, FreeSurfer's go to a folder)
                    left = ("calls.txt",) if "SUBJECTS_DIR=. " in line else ()
                    parts = [k for k in {**theirs, **ours} if theirs.get(k) != ours.get(k) and k not in left]  # fmt: skip
                    if not parts:
                        continue
                    if mode == "reproduce" and "FS-1277" in named:
                        # (the one gap: how the shell reads names again is not reproduced)
                        print(f"   names that the shell reads again (FS-1277): {script} {line}")
                        continue
                    if mode == "fix" and named:
                        print(f"   changed by default ({', '.join(named)}): {script} {line}")
                        continue
                    wrong += 1
                    print(f"DIFFERS ({mode}): {script} {line}  [{folder}]")
                    for k in parts[:4]:
                        a, b = (x.get(k, "(not there)").splitlines() for x in (theirs, ours))
                        n = next((i for i, (x, y) in enumerate(zip(a, b, strict=False)) if x != y), min(len(a), len(b)))  # fmt: skip
                        print(f"      {k}, line {n + 1}: {a[n : n + 1]} / {b[n : n + 1]}"[:400])
        failed += wrong
        print(f"{script}: {count} lines, {wrong} answers that differ", flush=True)
    return int(failed > 0)


if __name__ == "__main__":
    raise SystemExit(main())
