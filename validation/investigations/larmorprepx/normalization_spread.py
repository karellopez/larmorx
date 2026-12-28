# SPDX-License-Identifier: Apache-2.0
"""Which of its inputs moves a participant's normalisation: the registration to MNI152NLin2009cAsym
run again with fMRIPrep's T1w and mask, larmorprepx's, or one of each; by larmorx, or by ANTs
itself (the oracle's build) at a number of threads; every pair of results compared by where they send the brain's points.

    python -P normalization_spread.py run RUN FOLDER CASE [--ours WORK] [--threads 4]
    python -P normalization_spread.py table RUN FOLDER [--ours WORK]

CASE: ``<t1w>-<mask>-<program>``: ``theirs`` or ``ours`` twice, then ``reproduce``, ``fix`` (larmorx) or
``ants<threads>``: ``ours-theirs-reproduce`` is larmorprepx's T1w with fMRIPrep's mask. ``WORK``: a working
folder of ``prep --steps chain --keep``.
"""

import argparse
import itertools
import json
import os
import resource
import shutil
import subprocess
import time
from pathlib import Path

import numpy as np
from larmorx_validation.prep import measure, steps
from larmorx_validation.prep.record import Recorded

from larmorx import _nipype, ants
from larmorx.pipelines.larmorprepx import anatomy
from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings, Versions
from larmorx.pipelines.larmorprepx.templates import parse_space

ORACLE = Path(os.environ.get("LARMORX_ANTS_ORACLE", "oracles/ants-2.6.5/bin"))


def inputs(run: Recorded, ours: Path | None) -> dict[str, dict[str, Path]]:
    theirs = steps._brain_recorded(run)
    out = {"theirs": {k: theirs[k] for k in ("t1w", "mask")}}
    if ours is not None:
        brain = max(ours.glob("brain-*[0-9a-f]"), key=lambda p: p.stat().st_mtime)
        out["ours"] = {"t1w": brain / "t1w.nii.gz", "mask": brain / "mask.nii.gz"}
    return out


def by_ants(threads: int) -> None:
    """larmorprepx's own stage, its two programs replaced by ANTs' (the same files, the same words)."""
    environment = {
        **os.environ,
        "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": str(threads),
        "NSLOTS": str(threads),
    }

    def start(fixed, moving, **_):
        out = Path(fixed).parent / "ants_start.mat"
        words = ["3", fixed, moving, out, "15.0", "0.1", "0", "10"]
        subprocess.run(
            [ORACLE / "antsAffineInitializer", *map(str, words)], env=environment, check=True
        )
        from larmorx.transforms import itk

        return itk.read(out)[0]

    def run(command, *, ants_random_seed=None, **_):
        env = {**environment, "ANTS_RANDOM_SEED": str(ants_random_seed)}
        subprocess.run(
            [ORACLE / command.program, *command.argv()], cwd=command.cwd, env=env, check=True
        )

    ants.affine_initializer = start
    _nipype.run = run


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("what", choices=("run", "table"))
    p.add_argument("run")
    p.add_argument("folder", type=Path)
    p.add_argument("cases", nargs="*")
    p.add_argument("--ours", type=Path)
    p.add_argument("--threads", type=int, default=4)
    a = p.parse_args()
    run = Recorded(a.run)
    if a.what == "run":
        files = inputs(run, a.ours)
        for case in a.cases:
            t1w, mask, program = case.split("-")
            folder = a.folder.absolute() / case
            shutil.rmtree(folder, ignore_errors=True)
            folder.mkdir(parents=True)
            fix = program == "fix"
            settings = Settings(
                "replica" if not fix else "clean-room",
                "fix" if fix else "reproduce",
                n_threads=a.threads,
                versions=Versions() if fix else FMRIPREP_25_2_6,
            )
            if program.startswith("ants"):
                by_ants(int(program.removeprefix("ants")))
            start = time.perf_counter()
            anatomy.normalize(
                files[t1w]["t1w"],
                files[mask]["mask"],
                steps._templates(run).head(parse_space(steps.SPACE), 1),
                run.lesion,
                out_dir=folder,
                settings=settings,
            )
            text = f"{case}: {time.perf_counter() - start:.0f} s"
            if program.startswith("ants"):
                peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss * 1024 / 1e9
                text += f", ANTs' programs at most {peak:.2f} GB"
            print(text, flush=True)
        return
    ways = {"fMRIPrep's": steps._normalization_recorded(run)["from_template"].files[0]}
    ways |= {f.parent.name: f for f in sorted(a.folder.glob("*/from_template.h5"))}
    if a.ours is not None:
        ways["the chain"] = next(a.ours.glob("normalization-*/from_template.h5"))
    points = measure._points(run.derivative("*_desc-brain_mask.nii.gz"), 4.0)
    moved = {
        k: ants.apply_transforms_to_points(points, [v], coordinates="ras") for k, v in ways.items()
    }
    rows = {}
    for x, y in itertools.combinations(moved, 2):
        d = np.sqrt(((moved[x] - moved[y]) ** 2).sum(axis=1))
        rows[f"{x} | {y}"] = [float(d.mean()), float(np.percentile(d, 95)), float(d.max())]
    print(f"{run.short}: {len(points)} points of the brain, mm apart (mean, 95 %, most)")
    for k, v in rows.items():
        print(f"| {k} | {v[0]:.3f} | {v[1]:.3f} | {v[2]:.2f} |")
    (a.folder / "table.json").write_text(json.dumps(rows, indent=1), "utf-8")


if __name__ == "__main__":
    main()
