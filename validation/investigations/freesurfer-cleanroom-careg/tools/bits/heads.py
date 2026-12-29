# SPDX-License-Identifier: Apache-2.0
"""Whole heads to the last bit: recon-all's call on the trial's inputs, and the direction at one state of a head.

python -P heads.py whole --candidate <binary> [--mode reproduce] [--threads 4] [--also "<options>"]
                         [<head>:<recorded | p1 ... p6> ...]
    Each input's whole run beside FreeSurfer's (made for the trial): nodes other, and the first descent whose starting
    energy or number of steps is. ``--also "-N 50"``: with these options before recon-all's, FreeSurfer's run made anew
    (half an hour and more): a call whose descents have at most N steps goes the whole call's way up to the first one
    that has more, and so tells where two runs part.

python -P heads.py direction --candidate <binary> --head <head> --morph <start.m3z> [--atlas <gca>] [--sigma 2]
    One step of the likelihood and the label term from a morph's places, unsmoothed and huge, by both programs: the
    file then holds every node's direction with all its bits. The head's front is made bright, so that the step stays:
    the likelihood falls once those nodes have left the image. ``LARMORX_CAREG_DUMP_STEPS`` of the diagnostic build
    keeps the places after every step of a run.
"""

from __future__ import annotations

import argparse
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np
from larmorx_validation.parity import freesurfer_mri_ca_register as suite
from larmorx_validation.parity import freesurfer_words

TOOL = suite._compare()
MORPH = Path("transforms") / "talairach.m3z"


def places(path: Path) -> np.ndarray:
    return np.asarray(TOOL.read_m3z(path)["pos"], "f8")


def run(command: list[str], mri: Path, threads: int, folder: Path) -> str:
    """recon-all's call by ``command`` on the files of ``mri``, made in ``folder``: what it says."""
    (folder / "transforms").mkdir(parents=True)
    for f in ("norm.mgz", "brainmask.mgz", "transforms/talairach.lta"):
        shutil.copyfile(mri / f, folder / f)
    env, words = TOOL.official_env(threads, folder), [*command, *TOOL.fill(TOOL.ARGS)]
    if command[0] == "mri_ca_register":
        freesurfer_words.refuse(words[1:], env)
    else:
        env["PATH"] = "/usr/bin:/bin"
    return subprocess.run(words, cwd=folder, env=env, capture_output=True, text=True).stdout


def whole(a: argparse.Namespace) -> int:
    inputs = [*(f"p{k}" for k in range(1, 7)), "recorded"]
    runs = a.runs or [f"{h}:{v}" for v in inputs for h in TOOL.TRIAL_HEADS]
    parted = 0
    for name in runs:
        head, given = name.split(":")
        if given == "recorded":
            mri, log = TOOL.subject_mri(head), TOOL.recorded_log(head)
        else:
            mri = TOOL.work(head, given) / "mri"
            log = (mri.parent / "register.log").read_text(errors="replace").splitlines()
        also = shlex.split(a.also)
        with tempfile.TemporaryDirectory(prefix="careg-heads-") as tmp:
            folder, theirs = Path(tmp) / "mri", mri
            if also:
                theirs = Path(tmp) / "freesurfer"
                log = run(["mri_ca_register", *also], mri, a.threads, theirs).splitlines()
            candidate = [*shlex.split(a.candidate), "--upstream-defects", a.mode, *also]
            said = run(candidate, mri, a.threads, folder).splitlines()
            x, y = places(theirs / MORPH), places(folder / MORPH)
        off = np.abs(x - y).max(-1)
        parted += bool((off > 0).any())
        steps = [[(d["init"], d["steps"]) for d in TOOL.log_descents(s)] for s in (log, said)]
        first = next((i for i, (p, q) in enumerate(zip(*steps, strict=False)) if p != q), None)
        where = (
            "" if first is None else f"; descent {first}: {steps[0][first]} and {steps[1][first]}"
        )
        print(f"{name}: {int((off > 0).sum())} nodes other, mean {off.mean():.3g}, at most {off.max():.3g} voxel{where}", flush=True)  # fmt: skip
    print(f"{parted} of {len(runs)} runs part")
    return int(parted > 0)


def bright_front(norm: Path, mask: Path, out: Path) -> None:
    head = nib.load(str(norm))
    data = np.asanyarray(head.dataobj).astype("f4")
    brain = np.asanyarray(nib.load(str(mask)).dataobj) > 1
    end = np.argwhere(brain)[:, 2].max()
    brain[:, :, : end - 32] = brain[:, :, end - 4 :] = False
    data[brain] = np.random.default_rng(3).uniform(3000, 9000, int(brain.sum()))
    header = head.header.copy()
    header.set_data_dtype(np.float32)
    nib.save(nib.MGHImage(data, head.affine, header), str(out))


def direction(a: argparse.Namespace) -> int:
    mri = TOOL.subject_mri(a.head)
    atlas = a.atlas or Path(TOOL.fill(["{atlas}"])[0])
    options = shlex.split(
        "-LL 0.2 -J 0 -SMOOTH 0 -A 0 -FIXED -DT 1e6 -MAX_GRAD 1000 -NONEG -1 -levels 1 -N 1 "
        f"-S {a.sigma} -X start.m3z -nobigventricles -T talairach.lta -mask brainmask.mgz front.mgz atlas.gca out.m3z"
    )
    candidate = [*shlex.split(a.candidate), "--upstream-defects", "reproduce"]
    moved = []
    for command in (["mri_ca_register"], candidate):
        with tempfile.TemporaryDirectory(prefix="careg-heads-") as tmp:
            folder = Path(tmp)
            bright_front(mri / "norm.mgz", mri / "brainmask.mgz", folder / "front.mgz")
            for f, name in ((mri / "brainmask.mgz", "brainmask.mgz"), (atlas, "atlas.gca"),
                            (mri / "transforms" / "talairach.lta", "talairach.lta"), (a.morph, "start.m3z")):  # fmt: skip
                shutil.copyfile(f, folder / name)
            env = TOOL.official_env(a.threads, folder)
            freesurfer_words.refuse(options, env)
            if command is candidate:
                env["PATH"] = "/usr/bin:/bin"
            subprocess.run([*command, *options], cwd=folder, env=env, capture_output=True)
            moved.append(places(folder / "out.m3z"))
    (x, y), p = moved, places(a.morph)
    other = np.argwhere((x != y).any(-1))
    print(f"{int((np.abs(x) > 1e4).any(-1).sum())} nodes moved far, {len(other)} other")
    for i in map(tuple, other[:20]):
        print(
            f"  node {tuple(map(int, i))}: FreeSurfer {(x - p)[i] / 1e6}, the candidate {(y - p)[i] / 1e6}"
        )
    return int(len(other) > 0)


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = p.add_subparsers(dest="what", required=True)
    w = sub.add_parser("whole")
    w.add_argument("runs", nargs="*")
    w.add_argument("--mode", default="reproduce")
    w.add_argument("--also", default="")
    w.set_defaults(go=whole)
    d = sub.add_parser("direction")
    d.add_argument("--head", required=True)
    d.add_argument("--morph", type=Path, required=True)
    d.add_argument("--atlas", type=Path)
    d.add_argument("--sigma", type=float, default=2.0)
    d.set_defaults(go=direction)
    for q in (w, d):
        q.add_argument("--candidate", required=True)
        q.add_argument("--threads", type=int, default=4)
    a = p.parse_args()
    return a.go(a)


if __name__ == "__main__":
    os.umask(0o022)
    sys.exit(main())
