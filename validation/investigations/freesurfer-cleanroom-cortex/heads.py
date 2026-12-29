# SPDX-License-Identifier: Apache-2.0
"""`bbregister`'s two calls of `mri_segreg` on five real heads, FreeSurfer's program beside a candidate.

    python -P heads.py make                       # the heads' files (copies) and FreeSurfer's own bbregister on each: minutes
    python -P heads.py compare --candidate '...'  # both calls again by the candidate: every file and line
    python -P heads.py speed --candidate '...' [--threads 1,4,8] [--heads sub-01]   # the second call, both programs in turns
    python -P heads.py whole-make                 # FreeSurfer's whole bbregister, as fMRIPrep and sMRIPrep call it: minutes
    python -P heads.py whole --candidate '...' [--threads 1,4] [--heads sub-01.coreg]   # each by the candidate: files, lines, seconds

`<candidate>` is a command to which `mri_segreg`'s arguments are added; its threads are `OMP_NUM_THREADS`. FreeSurfer's program runs on one
thread. The heads are recon-all's recordings (`oracles/freesurfer-8.2.0/runs`, read only) with fMRIPrep's functional reference images
(`oracles/fmriprep-25.2.6`), and one with its T2-weighted image.
"""

from __future__ import annotations

import argparse
import os
import resource
import shlex
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_bbregister as whole
from larmorx_validation.parity.freesurfer_segreg import ROOT, calls, compare_head

HEADS = {
    "sub-01": ("ds000005-sub-01", "sub-01/func/sub-01_task-mixedgamblestask_run-01_desc-coreg_boldref.nii.gz"),
    "sub-02": ("ds002422-sub-02", "sub-02/func/sub-02_task-arithm_run-01_desc-coreg_boldref.nii.gz"),
    "sub-16": ("ds005454-sub-16", "sub-16/func/sub-16_task-rest_desc-coreg_boldref.nii.gz"),
    "sub-RS001": ("ds005003-sub-RS001", "sub-RS001/ses-1/func/sub-RS001_ses-1_task-rest_desc-coreg_boldref.nii.gz"),
    "sub-CTS203": ("ds000256-sub-CTS203", None),
}  # fmt: skip
FILES = [f"surf/{h}.{f}" for h in ("lh", "rh") for f in ("white", "thickness", "sphere.reg")]
FILES += [f"label/{h}.{f}" for h in ("lh", "rh") for f in ("cortex.label", "aparc.annot")]
FILES += [f"mri/{f}.mgz" for f in ("orig", "brainmask", "aparc+aseg")]


def official(args: list[str], subjects: Path, **more) -> subprocess.CompletedProcess:
    home = workspace() / "oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0"
    env = {
        "PATH": whole.path(f"{home}/bin"), "FSLDIR": str(whole.installed_fsl() or ""), "FREESURFER_HOME": str(home), "SUBJECTS_DIR": str(subjects), "HOME": "/nowhere",
        "FS_LICENSE": "/usr/local/freesurfer/license.txt", "OMP_NUM_THREADS": "1", "FS_OMP_NUM_THREADS": "1", "USER": "someone", "FSLOUTPUTTYPE": "NIFTI_GZ",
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


def whole_make(names: list[str]) -> None:
    """FreeSurfer's own whole runs, one after another, with the seconds each took."""
    for name in names:
        to = whole.WHOLE / name
        if (to / "seconds").exists():
            continue
        shutil.rmtree(to, ignore_errors=True)
        to.mkdir(parents=True)
        begun = time.perf_counter()
        done = official(["bbregister", *whole.arguments(name, to)], ROOT / "heads")
        seconds = time.perf_counter() - begun
        (to / "out.said").write_text(done.stdout)
        if done.returncode == 0:
            (to / "seconds").write_text(f"{seconds:.1f}\n")
        print(name, "ended with", done.returncode, f"after {seconds:.0f} s", flush=True)


def whole_compare(command: str, names: list[str], threads: list[int]) -> int:
    wrong = 0
    for name in names:
        times: list[str] = []
        for n in threads:

            def run(args: list[str], n: int = n, times: list[str] = times) -> str:
                begun = time.perf_counter()
                said = candidate(command, args, n)
                times.append(f"{n}: {time.perf_counter() - begun:.1f}")
                return said

            bad = whole.compare_whole(name, run)
            wrong += bool(bad)
            print(name, n, ", ".join(bad) or "the same files and lines", flush=True)
        kept = whole.WHOLE / name / "seconds"
        theirs = kept.read_text().strip() if kept.exists() else "(failed)"
        print(f"   seconds: FreeSurfer (1 thread) {theirs}; candidate by threads {', '.join(times)}; load {os.getloadavg()[0]:.0f}", flush=True)  # fmt: skip
    return wrong


def candidate(command: str, args: list[str], threads: int) -> str:
    env = {**os.environ, "SUBJECTS_DIR": str(ROOT / "heads"), "OMP_NUM_THREADS": str(threads)}
    env |= {"FS_OMP_NUM_THREADS": str(threads), "FSLOUTPUTTYPE": "NIFTI_GZ", "USER": "someone"}
    env.setdefault("LARMORX_UPSTREAM_DEFECTS", "reproduce")
    home = "oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0"
    env.setdefault("FREESURFER_HOME", str(workspace() / home))
    if "--init-fsl" in args:
        env |= {"PATH": whole.path(f"{env['FREESURFER_HOME']}/bin"), "FSLDIR": str(whole.installed_fsl() or "")}  # fmt: skip
    line = shlex.split(command) + args
    return subprocess.run(line, env=env, capture_output=True, text=True, check=False).stdout


def compare(command: str, heads: list[str], threads: int) -> int:
    wrong = 0
    for head in heads:
        bad = compare_head(head, lambda args: candidate(command, args, threads))
        print(head, ", ".join(bad) or "the same files and lines", flush=True)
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
                    candidate(command, args.split()[1:], n)
                    times[f"candidate, {n} thread(s)"] = time.perf_counter() - begun
                best = {k: min(v, best.get(k, v)) for k, v in times.items()}
        peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss // 1024
        print(subject, "; ".join(f"{k}: {v:.2f} s" for k, v in best.items()), f"(largest process {peak} MiB)", flush=True)  # fmt: skip


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("what", choices=("make", "compare", "speed", "whole-make", "whole"))
    p.add_argument("--candidate")
    p.add_argument("--heads", default=",".join(HEADS))
    p.add_argument("--threads", default="1")
    p.add_argument("--rounds", type=int, default=1)
    a = p.parse_args()
    if a.what == "make":
        make()
        return 0
    threads = [int(n) for n in a.threads.split(",")]
    if a.what.startswith("whole"):
        names = [n for n in whole.CALLS if a.heads == ",".join(HEADS) or n in a.heads.split(",")]
        if a.what == "whole-make":
            whole_make(names)
            return 0
        return 1 if whole_compare(a.candidate, names, threads) else 0
    if a.what == "speed":
        speed(a.candidate, a.heads.split(","), threads, a.rounds)
        return 0
    return 1 if any([compare(a.candidate, a.heads.split(","), n) for n in threads]) else 0


if __name__ == "__main__":
    raise SystemExit(main())
