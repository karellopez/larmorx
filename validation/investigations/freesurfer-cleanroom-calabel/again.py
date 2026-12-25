# SPDX-License-Identifier: Apache-2.0
"""``mri_ca_label``'s clean room on every labelling FreeSurfer has already made for ``mri_ca_register``'s trials.

Each trial of ``mri_ca_register`` (``../freesurfer-mri-ca-register-compare``) ran FreeSurfer's ``mri_ca_label``, as
recon-all calls it, on every morph of the trial and of FreeSurfer's own spread: half an hour each, with its inputs, its
labels and its output kept in ``oracles/inputs/fs-ca-register/<head>/<run>/label`` (a run labelled by another program
holds a ``LABELLER.txt`` and is left out). Those runs differ in the head, the morph
and the image. This script runs a candidate on the same inputs, in a folder of its own, and compares the labels voxel for
voxel, the volume's header, the label intensities and the output's lines
(times, memory and the thread count apart). Nothing of FreeSurfer's runs here.

    scripts/orchestration/boxed.sh 12 python -P again.py --candidate '<command>' --out <folder> [--match cand-r40] [--jobs 4]
"""

from __future__ import annotations

import argparse
import concurrent.futures
import gzip
import re
import shlex
import shutil
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mri-ca-label-compare"))
import calabel  # noqa: E402

LABELS = "aseg.auto_noCCseg.mgz"
INTENSITIES = "aseg.auto_noCCseg.label_intensities.txt"
INPUTS = ("norm.mgz", "transforms/talairach.m3z")
#: Lines that tell of the run, not of the result.
OF_THE_RUN = re.compile(
    r"mri_ca_label (?:[us]timesec|ru_)|took \d|^cd |hostname|OpenMP|SUBJECTS_DIR"
)


def volume(path: Path) -> tuple[np.ndarray, bytes]:
    """The voxels and the header of a labelled volume (the tags hold each program's own date and version)."""
    data = gzip.decompress(path.read_bytes())
    n = int(np.prod(np.frombuffer(data[4:16], ">i4")))
    return np.frombuffer(data, ">i4", n, 284), data[:284]


def lines(text: str) -> list[str]:
    return [s.rstrip() for s in text.splitlines() if s.strip() and not OF_THE_RUN.search(s)]


def kept(match: str = "") -> list[tuple[Path, str]]:
    """The folders of the labellings FreeSurfer has made, each with its name ``<head>/<run>``."""
    root = calabel.ws() / "oracles" / "inputs" / "fs-ca-register"
    runs = [d.parents[2] for d in sorted(root.glob(f"*/*/label/mri/{LABELS}"))]
    return [
        (r, name)
        for r in runs
        if re.search(match, name := f"{r.parent.name}/{r.name}")
        and all((r / "label" / "mri" / f).is_file() for f in INPUTS)
        and not (r / "label" / calabel.careg.LABELLER).is_file()
    ]


def apart(run: Path, mine: Path, label: Callable[[list[str], Path], tuple[int, str]]) -> str:
    """What differs when ``label`` (the arguments, the folder: its status and output) labels one kept run's
    inputs in ``mine``, a folder that is made and removed; an empty text when nothing does."""
    theirs = run / "label" / "mri"
    shutil.rmtree(mine, ignore_errors=True)
    (mine / "transforms").mkdir(parents=True)
    try:
        for f in INPUTS:
            shutil.copyfile(theirs / f, mine / f)
        code, text = label(calabel.careg.fill(calabel.careg.LABEL_ARGS), mine)
        if code != 0:
            return f"exit status {code}: {text[-200:]}"
        (a, ha), (b, hb) = volume(theirs / LABELS), volume(mine / LABELS)
        off = []
        if n := int((a != b).sum()) if a.shape == b.shape else -1:
            off.append(f"{n} voxels")
        if ha != hb:
            off.append("the header")
        if (theirs / INTENSITIES).read_bytes() != (mine / INTENSITIES).read_bytes():
            off.append("the label intensities")
        x = lines((run / "label" / "label.log").read_text(errors="replace"))
        y = lines(text)
        if x != y:
            k = next(
                (k for k, (u, v) in enumerate(zip(x, y, strict=False)) if u != v),
                min(len(x), len(y)),
            )
            off.append(f"output line {k}: {x[k : k + 1]} / {y[k : k + 1]}")
        return "; ".join(off)
    finally:
        shutil.rmtree(mine, ignore_errors=True)


def main() -> int:
    p = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    p.add_argument("--candidate", required=True, help="the candidate's command")
    p.add_argument(
        "--out", type=Path, required=True, help="a folder for the runs (each removed when compared)"
    )
    p.add_argument("--match", default="", help="only runs whose <head>/<run> holds this pattern")
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--threads", type=int, default=1)
    args = p.parse_args()

    def label(argv: list[str], folder: Path) -> tuple[int, str]:
        env = calabel.official_env(args.threads, folder) | {"PATH": "/usr/bin:/bin"}
        command = [*shlex.split(args.candidate), *argv]
        p = subprocess.run(command, cwd=folder, env=env, capture_output=True, text=True)
        return p.returncode, p.stdout + p.stderr

    todo, bad = kept(args.match), 0
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        texts = pool.map(lambda t: apart(t[0], args.out / t[1].replace("/", "-"), label), todo)
        for (_, name), text in zip(todo, texts, strict=True):
            bad += bool(text)
            if text:
                print(f"{name}: {text}", flush=True)
    print(
        f"{len(todo) - bad} of {len(todo)} labellings are FreeSurfer's, every voxel, number and line"
    )
    return int(bad > 0)


if __name__ == "__main__":
    raise SystemExit(main())
