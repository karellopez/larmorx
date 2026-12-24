# SPDX-License-Identifier: Apache-2.0
"""`mris_place_surface` on small made heads: FreeSurfer's official program beside a candidate, every line and every file.

The recorded heads meet recon-all's paths; these meet the others that the clean room has: volumes of other voxel sizes, directions and types, no
white-matter volume, no segmentation, other weights and averages, surfaces that cross themselves, faces of nearly no area, vertices of three
neighbours. Everything is made here from seeds and plain arithmetic. FreeSurfer's program runs through the oracle-output cache, one thread,
never with a diagnostic level.

    python -P cases.py --candidate '<command line>' [--only <part of a name>] [--show] [--keep]
"""

from __future__ import annotations

import argparse
import difflib
import os
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-place-surface-compare"))

import placement as pl  # noqa: E402
from compare import official_env, ws  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer import files as fsfiles  # noqa: E402
from larmorx_validation.parity.freesurfer_place_heads import make  # noqa: E402

HOME = ws() / "oracles" / "inputs" / "fs-place-cleanroom"
BASE = "--adgws-in ../surf/autodet.gw.stats.lh.dat --threads 1 --invol brain.finalsurfs.mgz --lh"
FULL = f"{BASE} --seg aseg.presurf.mgz --wm wm.mgz"
FIRST = f"{FULL} --i ../surf/lh.orig --o ../surf/lh.out --white --nsmooth 5"
SECOND = f"{FULL} --i ../surf/lh.orig --o ../surf/lh.out --white --nsmooth 0 --rip-label ../label/lh.cortex.label --rip-bg --rip-surf ../surf/lh.white0 --aparc ../label/lh.aparc.annot"  # fmt: skip
PIAL = f"{FULL} --i ../surf/lh.white0 --o ../surf/lh.out --pial --nsmooth 0 --rip-label ../label/lh.cortex.label --pin-medial-wall ../label/lh.cortex.label --aparc ../label/lh.aparc.annot --repulse-surf ../surf/lh.white0 --white-surf ../surf/lh.white0"  # fmt: skip
OUTS = " --ripflag-out ../surf/lh.rip.mgz"
OTHER = np.array([[0.0, 0.8, -0.6], [0, 0.6, 0.8], [1, 0, 0]])

#: name: (what the subject is made with, the call's arguments)
CASES: dict[str, tuple[dict, str]] = {
    "first": ({}, FIRST + OUTS),
    "first-rough": ({"noise": 0.5, "folds": 0.18}, FIRST + OUTS),
    "first-crushed": ({"crush": True}, FIRST + OUTS),
    "first-coarse": ({"steps": 3}, FIRST),
    "first-few": ({"steps": 1, "size": 24}, FIRST),
    "first-eight": ({"steps": 0, "size": 24}, FIRST),
    "first-eight-even": ({"steps": 0, "size": 24, "noise": 0.0}, FIRST),
    "first-eight-large": ({"steps": 0, "size": 40, "noise": 0.0}, FIRST.replace("--nsmooth 5", "--nsmooth 0")),
    "first-32": ({"steps": 1, "size": 40, "noise": 0.0}, FIRST.replace("--nsmooth 5", "--nsmooth 0")),
    "outvol-only-no-wm": ({}, FIRST.replace("--white", "--white --outvol-only ../mri/out.mgh").replace(" --wm wm.mgz", "")),
    "first-no-wm-outvol": ({}, FIRST.replace(" --wm wm.mgz", "") + " --outvol ../mri/out.mgh"),
    "first-small-voxels": ({"voxel": 0.8, "size": 56}, FIRST + OUTS),
    "first-large-voxels": ({"voxel": 1.5, "size": 40}, FIRST + OUTS),
    "first-oblique": ({"axes": OTHER}, FIRST + OUTS),
    "first-float": ({"kind": np.float32}, FIRST + OUTS),
    "first-short": ({"kind": np.int16}, FIRST),
    "first-no-wm": ({}, FIRST.replace(" --wm wm.mgz", "")),
    "first-float-no-wm": ({"kind": np.float32}, FIRST.replace(" --wm wm.mgz", "")),
    "first-no-seg": ({}, FIRST.replace(" --seg aseg.presurf.mgz", "")),
    "first-no-midline": ({}, FIRST + " --no-rip-midline"),
    "first-no-rip": ({}, FIRST + " --no-rip"),
    "first-not-smoothed": ({"noise": 0.3}, FIRST.replace("--nsmooth 5", "--nsmooth 0")),
    "first-averages": ({}, FIRST + " --n_averages 9"),
    "first-weights": ({}, FIRST + " --intensity 0.35 --tspring 0.5 --nspring 0.1 --curv 0.6"),
    "first-no-repulsion": ({}, FIRST + " --repulse 0"),
    "first-outvol": ({}, FIRST + " --outvol ../mri/out.mgh"),
    "outvol-only": ({}, FIRST.replace("--white", "--white --outvol-only ../mri/out.mgh")),
    "second": ({}, SECOND + OUTS),
    "second-crushed": ({"crush": True, "noise": 0.3}, SECOND + OUTS),
    "second-oblique": ({"axes": OTHER, "voxel": 0.9}, SECOND + OUTS),
    "pial": ({}, PIAL + OUTS),
    "pial-folded": ({"folds": 0.2}, PIAL),
    "pial-small-voxels": ({"voxel": 0.8, "size": 56}, PIAL),
    "pial-float": ({"kind": np.float32}, PIAL),
    "pial-outvol": ({}, PIAL + " --outvol ../mri/out.mgh"),
    "pial-averages": ({}, PIAL + " --n_averages 5"),
    "pial-one-average": ({}, PIAL + " --n_averages 1"),
    "pial-no-other-repulsion": ({}, PIAL + " --surf-repulse 0"),
    "pial-own-repulsion": ({}, PIAL + " --repulse 3"),
    "pial-weights": ({}, PIAL + " --surf-repulse 2 --intensity 0.3"),
    "curv": ({}, "--curv-map ../surf/lh.orig 2 3 ../surf/lh.map"),
    "curv-one-ring": ({"noise": 0.4}, "--curv-map ../surf/lh.orig 1 0 ../surf/lh.map"),
    "curv-three-rings": ({}, "--curv-map ../surf/lh.orig 3 1 ../surf/lh.map"),
    "curv-eight": ({"steps": 0, "size": 24}, "--curv-map ../surf/lh.orig 2 2 ../surf/lh.map"),
    "area": ({}, "--area-map ../surf/lh.orig ../surf/lh.map"),
    "thickness": ({"noise": 0.4}, "--thickness ../surf/lh.orig ../surf/lh.white0 20 5 ../surf/lh.map"),
    "thickness-near": ({"noise": 0.8}, "--thickness ../surf/lh.orig ../surf/lh.white0 2 0.6 ../surf/lh.map"),
    "checkopts": ({}, FIRST + " --checkopts"),
    "no-kind": ({}, FIRST.replace("--white", "")),
    "no-output": ({}, f"{BASE} --white --i ../surf/lh.orig"),
    "no-value": ({}, f"{FIRST} --nsmooth"),
    "unknown": ({}, f"{FIRST} --nothing"),
    "one-dash": ({}, f"{FIRST} -white"),
    "pial-no-other": ({}, FIRST.replace("--white", "--pial")),
    "no-surface": ({}, FIRST.replace("lh.orig", "lh.none")),
    "no-stats": ({}, FIRST.replace("autodet.gw", "none.gw")),
    "help": ({}, "--help"),
    "nothing": ({}, ""),
}  # fmt: skip


def run(name: str, args: argparse.Namespace) -> bool:
    how, call = CASES[name]
    top = HOME / name
    shutil.rmtree(top, ignore_errors=True)
    for who in ("fs", "mine"):
        make(top / who / "head", seed=sum(name.encode()), **how)
    argv = shlex.split(call)
    fs = top / "fs"
    env = {**official_env(1, fs), "SUBJECTS_DIR": str(fs)}
    given = [p for p in sorted((fs / "head").rglob("*")) if p.is_file()]
    a = oracle_cache.run(["mris_place_surface", *argv], env=env, cwd=fs / "head" / "mri", outputs=[fs], policy=pl.sp.policy(1), timeout=3600, runner="fs-place-cleanroom", inputs=given)  # fmt: skip
    mine = top / "mine"
    env = {
        **official_env(1, mine),
        "SUBJECTS_DIR": str(mine),
        "LARMORX_UPSTREAM_DEFECTS": args.mode,
    }
    b = subprocess.run([*shlex.split(args.candidate), *argv], cwd=mine / "head" / "mri", env=env, capture_output=True, text=True, errors="replace", timeout=3600)  # fmt: skip
    out = [pl.plain(x.stdout, d / "head")[0] for x, d in ((a, fs), (b, mine))]
    err = [pl.plain(x.stderr, d / "head") for x, d in ((a, fs), (b, mine))]
    said = []
    if a.returncode != b.returncode:
        said.append(f"status {a.returncode} and {b.returncode}")
    if out[0] != out[1]:
        said.append("standard output")
    if [x for x in err[0] if x] != [x for x in err[1] if x]:
        said.append("standard error")
    names = [{str(p.relative_to(d)) for p in d.rglob("*") if p.is_file()} for d in (fs, mine)]
    if names[0] != names[1]:
        said.append(f"files {sorted(names[0] ^ names[1])}")
    for file in sorted(names[0] & names[1]):
        same = fsfiles.compare(
            fs / file, mine / file, fsfiles.Context(any_directory=True), name=Path(file).name
        )
        if not same.same:
            said.append(f"{file}: {same.verdict} {same.detail[:160]}")
    print(f"{name}: {'equal' if not said else '; '.join(said)}", flush=True)
    if said and args.show:
        for x, y in ((out[0], out[1]), ([*err[0][0], *err[0][1]], [*err[1][0], *err[1][1]])):
            print(
                "\n".join(
                    list(difflib.unified_diff(x, y, "FreeSurfer", "candidate", lineterm="", n=0))[
                        2 : 2 + args.lines
                    ]
                )
            )
    if not said and not args.keep:
        shutil.rmtree(top)
    return not said


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only", default="")
    ap.add_argument("--mode", default="reproduce")
    ap.add_argument("--show", action="store_true")
    ap.add_argument("--lines", type=int, default=12)
    ap.add_argument("--keep", action="store_true")
    args = ap.parse_args()
    os.environ.pop("DIAG", None)
    names = [n for n in CASES if args.only in n]
    good = sum(run(n, args) for n in names)
    print(f"{good} of {len(names)} equal")
    return 0 if good == len(names) else 1


if __name__ == "__main__":
    sys.exit(main())
