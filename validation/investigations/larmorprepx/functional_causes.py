# SPDX-License-Identifier: Apache-2.0
"""Why two steps of the functional mask differ from fMRIPrep's record in some runs: ANTs' own programs (the
oracle's build) run again with fMRIPrep's recorded words.

    python -P functional_causes.py threads RUN BOLD    # antsAI on 1 and 6 threads against the recorded start
    python -P functional_causes.py bias RUN BOLD       # N4 as built, N4 with exactly rounded maths, larmorx's

``BOLD``: a run's name as the comparison prints it (``task_rest``). ``LARMORX_ORACLES``: the folder that holds
``ants-2.6.5`` and ``core-math-preload``.
"""

import contextlib
import io
import os
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from larmorx_validation.prep.bold_steps import MASK
from larmorx_validation.prep.record import Recorded

from larmorx import cli
from larmorx.pipelines.larmorprepx._images import read
from larmorx.transforms import itk

ORACLES = Path(os.environ.get("LARMORX_ORACLES", "oracles"))


def words(run: Recorded, node: str) -> list[str]:
    return shlex.split(run.run.host_text((run.subject / node / "command.txt").read_text()))


def ants(command: list[str], folder: Path, threads: int, **more: str) -> None:
    env = {
        **os.environ,
        "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": str(threads),
        "ANTS_RANDOM_SEED": "50495",
        **more,
    }
    folder.mkdir()
    program = str((ORACLES / "ants-2.6.5/bin" / command[0]).resolve())
    subprocess.run(
        [program, *command[1:]], cwd=folder, env=env, check=True, stdout=subprocess.DEVNULL
    )


def threads(run: Recorded, b: str, folder: Path) -> None:
    node = f"{MASK.format(b)}/init_aff"
    recorded = itk.read(run.file(f"{node}/initialization.mat"))[0].parameters
    for n in (1, 6):
        ants(words(run, node), folder / str(n), n)
        found = itk.read(folder / str(n) / "initialization.mat")[0].parameters
        print(
            f"antsAI on {n} thread(s): at most {np.abs(found - recorded).max():.6f} from the record"
        )


def bias(run: Recorded, b: str, folder: Path) -> None:
    command = words(run, f"{MASK.format(b)}/n4_correct")

    def image(at: Path) -> np.ndarray:
        (found,) = at.glob("*_corrected.nii.gz")
        return np.asarray(read(found).data, dtype=float)

    recorded = read(run.output(f"{MASK.format(b)}/n4_correct", "output_image"))
    (preload,) = (ORACLES / "core-math-preload").glob("*.so")
    ants(command, folder / "built", 1)
    ants(command, folder / "exact", 1, LD_PRELOAD=str(preload.resolve()))
    (folder / "ours").mkdir()
    os.environ["LARMORX_UPSTREAM_DEFECTS"] = "reproduce"
    with contextlib.chdir(folder / "ours"), contextlib.redirect_stderr(io.StringIO()):
        assert cli.run(["larmorx", "ants", *command]) == 0
    built, exact, ours = (image(folder / k) for k in ("built", "exact", "ours"))
    print(f"N4 as built against the record: {np.abs(built - np.asarray(recorded.data)).max():.6g}")
    print(f"larmorx against N4 as built: {np.abs(ours - built).max():.6g}")
    print(f"larmorx against N4 with exactly rounded maths: {np.abs(ours - exact).max():.6g}")


if __name__ == "__main__":
    what, name, bold = sys.argv[1:]
    with tempfile.TemporaryDirectory() as scratch:
        {"threads": threads, "bias": bias}[what](Recorded(name), bold, Path(scratch))
