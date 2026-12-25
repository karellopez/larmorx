# SPDX-License-Identifier: Apache-2.0
"""`bbregister`'s two calls of `mri_segreg` on five real heads, FreeSurfer's program beside a candidate.

    python -P heads.py make                       # the heads' files (copies) and FreeSurfer's own bbregister on each: minutes
    python -P heads.py compare --candidate '...'  # both calls again by the candidate: every file and line
    python -P heads.py speed --candidate '...' [--threads 1,4,8] [--heads sub-01]   # the second call, both programs in turns

`<candidate>` is a command to which `mri_segreg`'s arguments are added; its threads are `OMP_NUM_THREADS`. FreeSurfer's program runs on one
thread. The heads are recon-all's recordings (`oracles/freesurfer-8.2.0/runs`, read only) with fMRIPrep's functional reference images
(`oracles/fmriprep-25.2.6`), and one with its T2-weighted image.
"""

from __future__ import annotations

import argparse
import os
import re
import resource
import shlex
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

from larmorx_validation.oracle_cache.store import workspace

HEADS = {
    "sub-01": ("ds000005-sub-01", "sub-01/func/sub-01_task-mixedgamblestask_run-01_desc-coreg_boldref.nii.gz"),
    "sub-02": ("ds002422-sub-02", "sub-02/func/sub-02_task-arithm_run-01_desc-coreg_boldref.nii.gz"),
    "sub-16": ("ds005454-sub-16", "sub-16/func/sub-16_task-rest_desc-coreg_boldref.nii.gz"),
    "sub-RS001": ("ds005003-sub-RS001", "sub-RS001/ses-1/func/sub-RS001_ses-1_task-rest_desc-coreg_boldref.nii.gz"),
    "sub-CTS203": ("ds000256-sub-CTS203", None),
}  # fmt: skip
FILES = [f"surf/{h}.{f}" for h in ("lh", "rh") for f in ("white", "thickness")]
FILES += [f"label/{h}.{f}" for h in ("lh", "rh") for f in ("cortex.label", "aparc.annot")]
FILES += [f"mri/{f}.mgz" for f in ("orig", "brainmask", "aparc+aseg")]
ROOT = workspace() / "oracles" / "inputs" / "fs-cortex"
RESULTS = ("dat", "dat.mincost", "dat.param", "initcost")


def official(args: list[str], subjects: Path, **more) -> subprocess.CompletedProcess:
    home = workspace() / "oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0"
    env = {
        "PATH": f"{home}/bin:/usr/bin:/bin", "FREESURFER_HOME": str(home), "SUBJECTS_DIR": str(subjects), "HOME": "/nowhere",
        "FS_LICENSE": "/usr/local/freesurfer/license.txt", "OMP_NUM_THREADS": "1", "FS_OMP_NUM_THREADS": "1", "USER": "someone",
    }  # fmt: skip
    return subprocess.run(args, env=env, capture_output=True, text=True, check=False, **more)


def make() -> None:
    runs, prep = (workspace() / "oracles" / d for d in ("freesurfer-8.2.0/runs", "fmriprep-25.2.6"))
    for subject, (name, bold) in HEADS.items():
        run = (
            runs / (f"{name}-classic" if bold else f"{name}-classic-t2pial") / "subjects" / subject
        )
        head = ROOT / "heads" / subject
        for f in FILES:
            (head / f).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(run / f, head / f)
        moving = head / ("mov.nii.gz" if bold else "mov.mgz")
        shutil.copyfile(prep / f"{name}-noreconall/out/{bold}" if bold else run / "mri/orig/T2raw.mgz", moving)  # fmt: skip
        to = ROOT / "bbr" / subject
        to.mkdir(parents=True, exist_ok=True)
        done = official(["bbregister", "--s", subject, "--mov", f"{moving}", "--t2", "--6", "--reg", f"{to}/bbr.dat",
                         "--lta", f"{to}/bbr.lta", "--initcost", f"{to}/bbr.initcost", "--init-coreg", "--tmp", f"{to}/tmp"],
                        ROOT / "heads")  # fmt: skip
        (to / "bbr.out").write_text(done.stdout)
        print(subject, "bbregister ended with", done.returncode, flush=True)


def calls(subject: str) -> list[str]:
    text = (ROOT / "bbr" / subject / "bbr.out").read_text().splitlines()
    return [line for line in text if line.startswith("mri_segreg --mov")][::2]


def candidate(command: str, args: str, threads: int) -> subprocess.CompletedProcess:
    env = {**os.environ, "SUBJECTS_DIR": str(ROOT / "heads"), "OMP_NUM_THREADS": str(threads)}
    env.setdefault("LARMORX_UPSTREAM_DEFECTS", "reproduce")
    line = shlex.split(command) + args.split()[1:]
    return subprocess.run(line, env=env, capture_output=True, text=True, check=False)


def steady(text: str) -> list[str]:
    """The lines of the program's two runs without what the moment says."""
    lines = []
    for line in text.splitlines():
        if re.match(r"(SynthSeed|OptimizationTime|Search time|cd |user |8\.2\.0$)", line):
            continue
        lines.append(re.sub(r"^( +\d+(?: +-?[\d.]+){8}) +[\d.]+$", r"\1", line))
    return lines


def compare(command: str, heads: list[str], threads: int) -> int:
    wrong = 0
    for subject in heads:
        theirs = ROOT / "bbr" / subject
        with tempfile.TemporaryDirectory() as folder:
            out = []
            for call in calls(subject):
                call = call.replace(str(theirs / "tmp/template.mgh"), "@")
                call = call.replace(str(theirs / "tmp/reg.init.dat"), "%")
                call = call.replace(f"{theirs}/tmp", folder).replace(str(theirs), folder)
                call = call.replace("@", str(theirs / "tmp/template.mgh"))
                call = call.replace("%", str(theirs / "tmp/reg.init.dat"))
                out.append(candidate(command, call, threads).stdout)
            # (bbregister writes its result again afterwards and keeps the program's as `bbr.dat~`)
            pairs = [
                (theirs / ("bbr.dat~" if r == "dat" else f"bbr.{r}"), f"bbr.{r}") for r in RESULTS
            ]
            pairs += [(theirs / "tmp" / f, f) for f in ("bbr.pass1.dat", "reg.curopt.dat")]
            bad = [f for a, f in pairs if a.read_bytes() != (Path(folder) / f).read_bytes()]
            text = (theirs / "bbr.out").read_text()
            passes = re.findall(
                r"^mri_segreg --mov[^\n]*\n(8\.2\.0\n.*?^mri_segreg done)", text, re.S | re.M
            )
            plain = [
                steady(t.replace(f"{theirs}/tmp", "<dir>").replace(str(theirs), "<dir>"))
                for t in passes
            ]
            mine = [
                steady(t.replace(folder, "<dir>").replace(f"{theirs}/tmp", "<dir>")) for t in out
            ]
            bad += ["lines"] if plain != mine else []
        print(subject, ", ".join(bad) or "the same files and lines", flush=True)
        wrong += bool(bad)
    return wrong


def speed(command: str, heads: list[str], threads: list[int], rounds: int) -> None:
    for subject in heads:
        call = calls(subject)[1]
        theirs = ROOT / "bbr" / subject
        best: dict[str, float] = {}
        with tempfile.TemporaryDirectory() as folder:
            args = call.replace(f"--out-reg {theirs}/bbr", f"--out-reg {folder}/bbr")
            args = args.replace(f"{theirs}/bbr.", f"{folder}/bbr.").replace(
                f"{theirs}/tmp/reg.curopt", f"{folder}/cur"
            )
            for _ in range(rounds):
                begun = time.perf_counter()
                official(args.split(), ROOT / "heads")
                times = {"FreeSurfer, 1 thread": time.perf_counter() - begun}
                for n in threads:
                    begun = time.perf_counter()
                    candidate(command, args, n)
                    times[f"candidate, {n} thread(s)"] = time.perf_counter() - begun
                best = {k: min(v, best.get(k, v)) for k, v in times.items()}
        peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss // 1024
        print(subject, "; ".join(f"{k}: {v:.2f} s" for k, v in best.items()), f"(largest process {peak} MiB)", flush=True)  # fmt: skip


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("what", choices=("make", "compare", "speed"))
    p.add_argument("--candidate")
    p.add_argument("--heads", default=",".join(HEADS))
    p.add_argument("--threads", default="1")
    p.add_argument("--rounds", type=int, default=1)
    a = p.parse_args()
    if a.what == "make":
        make()
        return 0
    threads = [int(n) for n in a.threads.split(",")]
    if a.what == "speed":
        speed(a.candidate, a.heads.split(","), threads, a.rounds)
        return 0
    return 1 if any([compare(a.candidate, a.heads.split(","), n) for n in threads]) else 0


if __name__ == "__main__":
    raise SystemExit(main())
