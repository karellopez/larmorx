# SPDX-License-Identifier: Apache-2.0
"""The order of a program's lines when both its streams go into one pipe, as a script's log has them (README.md): FreeSurfer's
program beside larmorx's as a step of a script.

    cargo build --release -p larmorx-fs-scripts --example scripts_program
    python -P order.py [program ...]            the calls that the scripts make, on a small made head
    python -P order.py --suite freesurfer_cor2label [group ...]    the chosen lines of a program's own suite

A call for which FreeSurfer's program is never started (an option of debugging or of a watched voxel) is left out."""

from __future__ import annotations

import argparse
import importlib
import os
import re
import subprocess
import sys
from collections.abc import Iterator
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parents[2] / "src"))

from larmorx_validation.parity import freesurfer_label_cortex as heads  # noqa: E402
from larmorx_validation.parity.freesurfer_file_names import freesurfer_env, watching  # noqa: E402
from larmorx_validation.parity.freesurfer_lines import folder, words_of  # noqa: E402

PROGRAM = HERE.parents[3] / "target/release/examples/scripts_program"
SECONDS = 6
A, W, E = "s1/mri/aseg.presurf.mgz", "s1/surf/lh.white.preaparc", "s1/mri/entowm.mgz"
#: The scripts' calls (and a few that end early), by program.
CALLS: dict[str, list[str]] = {
    "mri_label2label": [f"--label-cortex {W} {A} 0 out.label", f"--label-cortex {W} {A} 1 out.label", f"--label-cortex none {A} 0 out.label"],
    "mri_binarize": [f"--match 3201 --i {E} --o out.mgz", f"--frame 0 --i {A} --mask {E} --o out.mgz --min +0.3", f"--i {A} --inv --o out.mgz --match 17 --erode 1", "--i none.mgz --min 1 --o out.mgz", f"--i {A} --o none/out.mgz --min 1"],
    "mri_vol2surf": [f"--regheader s1 --hemi lh --surf white.preaparc --mov {E} --projdist-max -1 0 .1 --o out.mgz", f"--mov {A} --hemi lh --noreshape --interp trilinear --surf white.preaparc --projdist -1 --o out.mgh --regheader s1", "--mov none.mgz --hemi lh --surf white.preaparc --o out.mgh --regheader s1"],
    "mris_convert": [f"--to-scanner -n {W} out.mgz", "-n none out.mgz", f"{W} out.gii"],
    "mris_calc": [f"-o out.mgz {A} and {E}", f"-o out.mgz {A} mul 2", f"{A} stats", "-o out.mgz none.mgz mul 2"],
    "mri_volsynth": [f"--template {A} --seed 1 --pdf const --val-a 3 --o out.mgz", "--template none.mgz --seed 1 --pdf const --val-a 3 --o out.mgz"],
    "mri_convert": [f"{A} out.mgz", f"{A} out.mgz -odt float", f"{A} out.nii.gz --no_scale 1 -odt uchar", f"-at s1/i.lta -odt uchar -rt cubic {A} out.mgz", "none.mgz out.mgz", f"{A} none/out.mgz", f"{A} --conform out.mgz"],
    "mri_mask": [f"{A} {E} out.mgz", f"none.mgz {E} out.mgz"],
    "mri_info": [f"--o out.txt --conformed-to-min {A}", A, "none.mgz"],
    "mri_label2vol": [f"--seg {A} --temp {E} --o out.mgz --regheader {A}", f"--defects {W} s1/surf/lh.on.mgz {A} 7 0 out.mgz", "--seg none.mgz --temp none.mgz --o out.mgz --regheader none.mgz"],
    "mri_concat": [f"{A} {E} --o out.mgz --mean", "none.mgz --o out.mgz"],
    "mri_cor2label": [f"--i s1/surf/lh.on.mgz --l ./out.label --surf-path {W} --id 1 --thresh 0.5", f"--i s1/surf/lh.off.mgz --l ./out.label --surf-path {W} --id 1 --thresh 0.5", f"--i {A} --l ./out.label --id 17"],
    "mri_relabel_hypointensities": [f"{A} s1/surf out.mgz", "none.mgz s1/surf out.mgz"],
    "mri_concatenate_lta": ["s1/i.lta s1/i.lta out.lta", "-invert1 s1/i.lta s1/i.lta out.lta", "none.lta s1/i.lta out.lta"],
    "mri_map_cpdat": ["-in s1/c.dat -out out.dat -lta s1/i.lta", "-in none.dat -out out.dat -lta s1/i.lta"],
    "mri_diff": [f"{A} {A}", f"{A} {E}", f"{A} none.mgz", f"--notallow-pix --res-thresh 0 {A} {E}"],
    "mri_vol2vol": [f"--mov {A} --targ {E} --regheader --o out.mgz --nearest", f"--mov {A} --targ {E} --reg s1/i.lta --no-resample --o out.mgz", f"--mov none.mgz --targ {E} --regheader --o out.mgz"],
    "tkregister2_cmdl": [f"--noedit --mov {A} --targ {E} --regheader --reg out.dat --ltaout out.lta"],
    "mri_robust_register": [f"--mov {A} --dst {E} --lta out.lta --satit --maxit 1", "--mov none.mgz --dst none.mgz --lta out.lta --satit"],
    "mri_robust_template": [f"--mov {A} {E} --average 1 --template out.mgz --satit --inittp 1 --fixtp --noit --iscale --subsample 200", f"--mov {A} {E} --ixforms s1/i.lta s1/i.lta --average 1 --noit --template out.mgz", f"--mov none.mgz {E} --template out.mgz --satit"],
    "mri_segstats": [f"--seg {A} --sum out.txt --in {E}", "--seg none.mgz --sum out.txt"],
}  # fmt: skip
#: What differs from run to run: dates, times, a process's number, a program's largest memory, random names.
MOVING = [
    (re.compile(r"\w{3} \w{3} [ \d]\d \d\d:\d\d:\d\d( \w+)? \d{4}"), "<date>"),
    (re.compile(r"\d\d\d\d/\d\d/\d\d-\d\d:\d\d:\d\d-GMT"), "<date>"),
    (re.compile(r"\S*/bin/(?=mri|mris|tkr)"), ""),
    (re.compile(r"^(SynthSeed +)\d+|^(valid +: )-?\d{3,}$"), r"\1\2*"),
    # (the running program's own name)
    (re.compile(r"^\S+(?= supposed to be reproducible)"), "*"),
    (re.compile(r"/tmp/\S+\.\w{6}\b"), "/tmp/*"),
    (re.compile(r"(?i)\b\d+(\.\d+)?(e-?\d+)?(?= *(sec|min|hour|msec|kb))"), "*"),
    (
        re.compile(
            r"(?i)((vmpeak|runtime|took|time|seconds|minutes|user|machine|pid|hostname)\b\D*)[\w.@+-]+.*"
        ),
        r"\1*",
    ),
]


def fill(where: Path) -> None:
    """A small head with an identity between its volumes, control points and two overlays of the left surface."""
    heads.head(where / "s1", np.random.default_rng(3))
    n = 642
    for name, values in (("on", np.arange(n) < 99), ("off", np.zeros(n))):
        volume = heads.mgh.mgh(np.asarray(values, float).reshape(-1, 1, 1), kind=heads.mgh.FLOAT)
        heads.mgh.write(where / f"s1/surf/lh.{name}.mgz", volume)
    (where / "s1/c.dat").write_text("1 2 3\n4 5 6\ninfo\nnumpoints 2\nuseRealRAS 0\n")
    env = {**freesurfer_env(), "PATH": "/usr/bin:/bin"}
    call = [
        f"{env['FREESURFER_HOME']}/bin/lta_convert",
        "--inlta",
        "identity.nofile",
        "--src",
        A,
        "--trg",
        E,
    ]
    subprocess.run([*call, "--outlta", "s1/i.lta"], cwd=where, env=env, check=True, capture_output=True)  # fmt: skip


def answer(argv: list[str], env: dict[str, str], where: Path) -> tuple[int | None, list[str]]:
    """The exit status and the lines of both streams, from one pipe."""
    p = subprocess.Popen(argv, cwd=where, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)  # fmt: skip
    try:
        text, code = p.communicate(timeout=SECONDS)[0], p.returncode
    except subprocess.TimeoutExpired:
        p.kill()
        text, code = p.communicate()[0], None
    if code is not None and code < 0:
        code = 128 - code
    lines = text.decode("latin-1").replace(str(where), "@D").splitlines()
    for pattern, to in MOVING:
        lines = [pattern.sub(to, x) for x in lines]
    return code, [x for x in lines if not x.startswith("larmorx: ")]


def compared(program: str, lines: list[str], at, hide=str) -> Iterator[tuple[str, str]]:
    """Every line with how it compares."""
    home = freesurfer_env()
    for line in lines:
        words, env = words_of(line.replace("@D", str(at.where)))
        if watching(program, words, env):
            continue
        base = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "TZ": "UTC", "SUBJECTS_DIR": str(at.where), **home, **env}  # fmt: skip
        theirs = answer([f"{home['FREESURFER_HOME']}/bin/{program}", *words], base, at.where)
        at.written()
        ours = {**base, "AS_A_STEP": "1", "LARMORX_UPSTREAM_DEFECTS": "reproduce"}
        ours = answer([os.fspath(PROGRAM), program, *words], ours, at.where)
        at.written()
        (code, a), (mine, b) = theirs, ours
        a, b = ([hide(x) for x in v] for v in (a, b))
        if code is None:
            how = "FreeSurfer's does not end"
        elif a == b and code == mine:
            how = "the same"
        elif sorted(a) == sorted(b):
            k = next(i for i, (x, y) in enumerate(zip(a, b, strict=True)) if x != y)
            how = f"ANOTHER ORDER\n     FreeSurfer: {a[k : k + 3]}\n     larmorx:    {b[k : k + 3]}"
        else:
            k = next((i for i, (x, y) in enumerate(zip(a, b, strict=False)) if x != y), min(len(a), len(b)))  # fmt: skip
            how = f"other lines ({code}, {mine})\n     FreeSurfer: {a[k : k + 3]}\n     larmorx:    {b[k : k + 3]}"  # fmt: skip
        yield line, how


def main() -> None:
    ask = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ask.add_argument("names", nargs="*")
    ask.add_argument("--suite")
    o = ask.parse_args()
    same = count = 0
    if o.suite:
        suite = importlib.import_module(f"larmorx_validation.parity.{o.suite}")
        hide = suite.LINES.more.get("mask", str)
        chosen = [(suite.PROGRAM, suite.GROUPS[g][1]) for g in o.names or suite.GROUPS]
        opened = getattr(suite, "opened", folder)(suite.LINES.fill)
    else:
        hide, opened = str, folder(fill)
        chosen = [(name, CALLS[name]) for name in o.names or CALLS]
    with opened as at:
        for program, lines in chosen:
            for line, how in compared(program, lines, at, hide):
                count += 1
                same += how == "the same"
                if how != "the same":
                    print(f"{program} {line[:200]}: {how[:900]}", flush=True)
    print(f"{same} of {count} calls: every line in FreeSurfer's order")


if __name__ == "__main__":
    main()
