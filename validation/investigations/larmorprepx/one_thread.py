# SPDX-License-Identifier: Apache-2.0
"""Is a recording made with one thread what ANTs gives on one thread, and is larmorx ANTs with exactly rounded maths?
One of fMRIPrep's two registrations of the anatomy run again with its recorded words.

    python -P one_thread.py run PARTICIPANT STEP FOLDER WHO [--threads N]
    python -P one_thread.py table PARTICIPANT STEP FOLDER

STEP: ``norm`` (the brain extraction's) or ``registration`` (to MNI152NLin2009cAsym). WHO: ``built`` (ANTs, the
oracle's build, one thread), ``exact`` (the same program with ``exp``, ``log`` and their like exactly rounded, one
thread), ``ours`` (larmorx, ``--upstream-defects reproduce``; its thread count changes nothing). The table: how far
apart the results put the points of the brain (mm: mean, 95 %, most), and whether the files are the same.
``LARMORX_ORACLES``: the folder that holds ``ants-2.6.5`` and ``core-math-preload``.
"""

import argparse
import contextlib
import itertools
import os
import shlex
import shutil
import subprocess
import time
from pathlib import Path

import numpy as np
from larmorx_validation.prep import measure
from larmorx_validation.prep.record import Recorded, yardstick

from larmorx import ants, cli

ORACLES = Path(os.environ.get("LARMORX_ORACLES", "oracles"))
NODES = {
    "norm": (
        "anat_fit_wf/brain_extraction_wf/norm",
        ("anat_to_template0GenericAffine.mat", "anat_to_template1InverseWarp.nii.gz"),
        (True, False),
    ),
    "registration": (
        "anat_fit_wf/register_template_wf/_template_*/registration",
        ("ants_t1_to_mniInverseComposite.h5",),
        (False,),
    ),
}


def run(record: Recorded, step: str, folder: Path, who: str, threads: int) -> None:
    node = record.file(NODES[step][0])
    words = shlex.split(record.run.host_text((node / "command.txt").read_text("utf-8")))
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    start = time.perf_counter()
    if who == "ours":
        os.environ |= {"LARMORX_UPSTREAM_DEFECTS": "reproduce", "ANTS_RANDOM_SEED": "50495"}
        with contextlib.chdir(folder):
            assert cli.run(["larmorx", "--n-threads", str(threads), "ants", *words]) == 0
    else:
        env = {
            **os.environ,
            "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "1",
            "ANTS_RANDOM_SEED": "50495",
        }
        if who == "exact":
            (preload,) = (ORACLES / "core-math-preload").glob("*.so")
            env["LD_PRELOAD"] = str(preload.resolve())
        program = str((ORACLES / "ants-2.6.5/bin" / words[0]).resolve())
        with open(folder / "log.txt", "w", encoding="utf-8") as log:
            subprocess.run(
                [program, *words[1:]], cwd=folder, env=env, check=True, stdout=log, stderr=log
            )
    print(f"{who} {step}: {time.perf_counter() - start:.0f} s", flush=True)


def table(record: Recorded, step: str, folder: Path) -> None:
    node, names, invert = NODES[step]
    places = {"fMRIPrep's record": record.file(node)}
    places |= {p.name: p for p in sorted(folder.iterdir()) if (p / names[0]).is_file()}
    points = measure._points(record.derivative("*_desc-brain_mask.nii.gz"), 4.0)
    moved = {
        k: ants.apply_transforms_to_points(
            points, [p / n for n in names], invert=invert, coordinates="ras"
        )
        for k, p in places.items()
    }
    for x, y in itertools.combinations(places, 2):
        d = np.linalg.norm(moved[x] - moved[y], axis=1)
        text = "the same points" if not d.max() else ""
        print(
            f"| {x} | {y} | {d.mean():.4f} | {np.percentile(d, 95):.4f} | {d.max():.3f} | {text} |"
        )


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("what", choices=("run", "table"))
    p.add_argument("participant")
    p.add_argument("step", choices=tuple(NODES))
    p.add_argument("folder", type=Path)
    p.add_argument("who", nargs="?", choices=("built", "exact", "ours"))
    p.add_argument("--threads", type=int, default=4)
    a = p.parse_args()
    record = yardstick(a.participant)[1]
    if a.what == "run":
        run(record, a.step, a.folder.absolute() / a.who, a.who, a.threads)
    else:
        table(record, a.step, a.folder.absolute())


if __name__ == "__main__":
    main()
