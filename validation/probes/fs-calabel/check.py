# SPDX-License-Identifier: Apache-2.0
"""mri_ca_label's steps on the recorded heads: FreeSurfer 8.2.0's own code (``fscalabel``) against
the port (the atlas crate's example ``calabel_probe``), one function at a time.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it names FreeSurfer's functions).

For every recorded classic run (``oracles/freesurfer-8.2.0/runs/*-classic*``: recon-all's one
``mri_ca_label`` step; a run whose inputs another run already has is left out) the step's inputs
(``norm.mgz``, ``transforms/talairach.m3z``) and its output (``aseg.auto_noCCseg.mgz``) are copied
from the recording's blobs into ``<workspace>/oracles/inputs/fs-calabel/<run>/``, and an op set
(``SETS``; ``fscalabel.cpp`` describes every op) runs on both sides: FreeSurfer's through the
oracle-output cache at one thread (no step of the program changes with OpenMP's thread count but the
renormalization's helpers), the port's at ``--threads``, in both modes. Compared: every line of
standard output (each step's messages and the labels', atlas's and probabilities' hashes) and of
standard error (the ``t <op> <seconds>`` lines taken out). The first line that differs is printed.

    python -P validation/probes/fs-calabel/check.py [--set aseg] [--runs ds000005,...] \\
        [--port <calabel_probe>] [--threads N] [--modes reproduce,fix] [--times] [--json out.json]

Without ``--port`` only FreeSurfer's side runs. Run it inside ``scripts/orchestration/boxed.sh``
(12 GiB).
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer.recording import Recording  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

GCA = "average/RB_all_2020-01-02.gca"
WINDOWS = [x for w in (4, 3, 2, 1) for x in ("relabel", "0.3", str(w), "hash")]
# recon-all's call up to preprocess(), step by step (-relabel_unlikely 9 .3 -prior 0.5 -align)
START = ["mean", "2", "gcahash", "regcov", "0.5", "gcahash", "fixsing", "gcahash",
         "label", "hash", "renorm", "aseg", "gcahash", "regmean", "0.5", "gcahash", "label", "hash"]  # fmt: skip
SEG = ["loadseg", "aseg.auto_noCCseg.mgz", "int", "hash"]
SETS: dict[str, list[str]] = {
    "aseg": [*START, "relabel", "0.3", "4", "hash", "mark", "1", "cortex", "hash", "hippo", "hash",
             "amyg", "hash", "prior", "0.5", "post", "probs", "gibbs", "200", "hash", *WINDOWS,
             "topo", "3", "50", "100", "hash", "lik", "topn", "3", "hash"],
    # the first steps only (about two minutes on FreeSurfer's side)
    "start": START,
    # what the options add, each on the recorded labels with the atlas as read (the head's own norm.mgz and
    # labels stand in for a segmentation to insert and a white matter one)
    "options": ["regcov", "0.5", "fixsing", *SEG, "wmsaprob", "lik", "topn", "3", "hash", "fcd", "hash",
                *SEG, "putctx", "1", "hash", "putctx", "3", "hash",
                *SEG, "insert", "norm.mgz", "24", "7,8,46,47", "hash",
                *SEG, "wmseg", "aseg.auto_noCCseg.mgz", "1", "hash", "wmseg", "norm.mgz", "0", "hash",
                *SEG, "expandinto", "13", "hash", "expandinto", "52", "hash",
                *SEG, "expandvent", "4", "hash", "expandvent", "43", "hash",
                *SEG, "expandcortex", "hash"],
    "options2": ["regcov", "0.5", "fixsing", *SEG, "bigvent", "hash", *SEG, "ventfix", "-1", "7000", "1", "hash",
                 *SEG, "ventfix", "3", "100", "3", "hash", *SEG, "wmsa", "hash"],
    # FreeSurfer's -tl always crashes (FS-1440): fscalabel_tl, which gives its samples their memory, against
    # the port's default; the whole atlas stands in for a temporal lobe's
    "temporal": ["regcov", "0.5", "fixsing", *SEG, "tl", "{gca}", "hash"],
}  # fmt: skip
TIME_LINE = re.compile(r"^t \S+ [0-9.]+\n", re.M)


def probe_binary(ws: Path, name: str = "fscalabel") -> Path:
    exe = ws / "oracles" / "freesurfer-8.2.0-probes" / "fs-calabel" / name
    if not exe.is_file():
        raise SystemExit(f"no {exe}: run validation/probes/fs-calabel/build.sh first")
    return exe


def calabel_runs(ws: Path, only: list[str] | None) -> list[tuple[str, dict[str, Path]]]:
    """Each run's name and its case files (copied once into ``oracles/inputs/fs-calabel/<run>``)."""
    out: list[tuple[str, dict[str, Path]]] = []
    seen: set[tuple[str, ...]] = set()
    for d in sorted((ws / "oracles" / "freesurfer-8.2.0" / "runs").glob("*-classic*")):
        if only and not any(d.name.startswith(o) for o in only):
            continue
        run = Recording(d)
        step = run.select("mri_ca_label")
        shas = {
            "norm.mgz": step.before["mri/norm.mgz"],
            "talairach.m3z": step.before["mri/transforms/talairach.m3z"],
        }
        key = tuple(shas[k] for k in sorted(shas))
        if key in seen:
            continue
        seen.add(key)
        shas["aseg.auto_noCCseg.mgz"] = step.outputs["mri/aseg.auto_noCCseg.mgz"]
        case = ws / "oracles" / "inputs" / "fs-calabel" / d.name
        case.mkdir(parents=True, exist_ok=True)
        files = {}
        for k, sha in shas.items():
            p = case / k
            if not p.is_file():
                shutil.copyfile(run.blob(sha), p)
            files[k] = p
        out.append((d.name, files))
    return out


def work_folder(ws: Path, name: str, tag: str, files: dict[str, Path]) -> Path:
    work = ws / "oracles" / "inputs" / "fs-calabel" / name / tag
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    for k, src in files.items():
        shutil.copyfile(src, work / k)
    return work


def head_args(ws: Path) -> list[str]:
    return ["norm.mgz", str(ws / FS_HOME / GCA), "talairach.m3z"]


def run_official(exe: Path, ws: Path, name: str, files: dict[str, Path], ops: list[str],
                 tag: str) -> tuple[int, str, str]:  # fmt: skip
    # the process number: two runs of this script never share a folder
    work = work_folder(ws, name, f"official-{tag}-{os.getpid()}", files)
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "FS_DISABLE_LANG": "1",
           "OMP_NUM_THREADS": "1", **freesurfer_env()}  # fmt: skip
    done = oracle_cache.run([str(exe), *head_args(ws), *ops], env=env, cwd=work, outputs=[],
                            policy=oracle_cache.Policy(threads=1, family="freesurfer"),
                            timeout=14400, runner="fs-calabel-probe",
                            inputs=[work / k for k in files])  # fmt: skip
    shutil.rmtree(work)
    return done.returncode, done.stdout, done.stderr


def run_port(port: Path, ws: Path, name: str, files: dict[str, Path], ops: list[str],
             threads: int, mode: str, tag: str) -> tuple[int, str, str]:  # fmt: skip
    work = work_folder(ws, name, f"port-{mode}-{tag}-t{threads}", files)
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    env.update(freesurfer_env())
    p = subprocess.run([str(port), mode, str(threads), *head_args(ws), *ops], env=env, cwd=work,
                       capture_output=True, text=True, timeout=14400, check=False)  # fmt: skip
    shutil.rmtree(work)
    return p.returncode, p.stdout, p.stderr


def first_line_difference(a: str, b: str) -> str | None:
    la, lb = a.splitlines(), b.splitlines()
    for i, (x, y) in enumerate(zip(la, lb, strict=False)):
        if x != y:
            return f"line {i + 1}: {x!r} != {y!r}"
    return f"lines {len(la)} != {len(lb)}" if len(la) != len(lb) else None


def every_difference(a: str, b: str) -> str:
    """How many lines differ, and which steps' (each line's first word)."""
    la, lb = a.splitlines(), b.splitlines()
    pairs = [(x, y) for x, y in zip(la, lb, strict=False) if x != y]
    words: dict[str, int] = {}
    for x, _ in pairs:
        w = (x.split() or ["(empty)"])[0]
        words[w] = words.get(w, 0) + 1
    listed = ", ".join(f"{w} {n}" for w, n in words.items())
    return f"{len(pairs)} of {len(la)} lines differ, by first word: {listed or 'none'}" + (
        f"; {len(la)} lines against {len(lb)}" if len(la) != len(lb) else ""
    )


def times(text: str) -> str:
    return " ".join(f"{m.split()[1]}={m.split()[2]}" for m in TIME_LINE.findall(text))


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--set", default="aseg", choices=sorted(SETS))
    ap.add_argument("--ops", help="these ops (blank-separated) in place of a set")
    ap.add_argument("--runs")
    ap.add_argument("--port", type=Path)
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--modes", default="reproduce,fix")
    ap.add_argument("--times", action="store_true")
    ap.add_argument("--json", type=Path)
    a = ap.parse_args(argv)
    ws = workspace()
    exe = probe_binary(ws, "fscalabel_tl" if a.set == "temporal" else "fscalabel")
    ops = a.ops.split() if a.ops else [x.format(gca=ws / FS_HOME / GCA) for x in SETS[a.set]]
    if a.set == "temporal":
        a.modes = "fix"
    tag = "ops" if a.ops else a.set
    results: dict[str, dict[str, str]] = {}
    bad = 0
    for name, files in calabel_runs(ws, a.runs.split(",") if a.runs else None):
        rc, so, se = run_official(exe, ws, name, files, ops, tag)
        if a.times or not a.port:
            print(f"{name} FreeSurfer: status {rc}; {times(se)}", flush=True)
        if not a.port:
            continue
        for mode in a.modes.split(","):
            prc, pso, pse = run_port(a.port, ws, name, files, ops, a.threads, mode, tag)
            diff = None
            if rc != prc:
                diff = f"status {rc} != {prc}: {pse[-400:]!r}"
            diff = diff or first_line_difference(so, pso)
            if diff and rc == prc:
                diff += f"; standard output: {every_difference(so, pso)}"
            notes = [x for x in pse.splitlines() if x.startswith("larmorx")]
            own = "".join(
                x + "\n" for x in TIME_LINE.sub("", pse).splitlines() if not x.startswith("larmorx")
            )
            diff = diff or first_line_difference(TIME_LINE.sub("", se), own)
            results.setdefault(name, {})[mode] = diff or "identical"
            bad += diff is not None
            print(
                f"{name} {mode}: {diff or 'identical'}"
                + (f"; {len(notes)} notices" if notes else ""),
                flush=True,
            )
            if a.times:
                print(f"  port t={a.threads}: {times(pse)}", flush=True)
    if a.json:
        n = sum(len(v) for v in results.values())
        a.json.write_text(
            json.dumps({"set": tag, "threads": a.threads, "compared": n, "identical": n - bad,
                        "results": results}, indent=1) + "\n",
            encoding="utf-8",
        )  # fmt: skip
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
