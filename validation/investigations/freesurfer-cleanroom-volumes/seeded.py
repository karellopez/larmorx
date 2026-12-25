# SPDX-License-Identifier: Apache-2.0
"""More seeded lines of a suite of the volume programs, through larmorx's command instead of the
Python package (no wheel is needed), each run of larmorx with a time limit, the lines that differ kept
with their volumes.

    python seeded.py <suite module> <larmorx> <count> <seed> <folder for the kept ones> [how]

``how``: the name of another of the suite's functions that draw a line (``draw_inside`` of
``freesurfer_normalize``: a head inside surfaces), or ``paths``, or ``whole``.
``whole``: for ``freesurfer_fill``, its volumes without their segmentation.

``paths``: for ``freesurfer_edit_wm``, volumes of labels made for the search for paths to the cortex
alone (``specs/mri_edit_wm_with_aseg.md`` §3.1): both hemispheres' structures side by side, as bytes,
which FreeSurfer's search needs to find any. They showed that the cortex of either side is trimmed by
its own amygdala; the values between the labels of the suite's own seeded volumes showed which of the
program's questions compare labels and which values; and the runs that FreeSurfer never ends, FS-1740.
"""

from __future__ import annotations

import importlib
import shutil
import subprocess
import sys
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from larmorx_validation.parity import freesurfer_lines as lines
from larmorx_validation.parity import freesurfer_mgh as mgh

MODULE, LARMORX, COUNT, SEED, KEPT = sys.argv[1:6]
SUITE = importlib.import_module(f"larmorx_validation.parity.{MODULE}")
WORKERS = 4


def larmorx(program, args, where, env, mode):
    """The command's answer in the form of ``freesurfer_file_names.larmorx``."""
    env = {"PATH": "/usr/bin:/bin", "LARMORX_UPSTREAM_DEFECTS": mode, **env}
    command = [str(Path(LARMORX).resolve()), "freesurfer", program, *args]
    try:
        done = subprocess.run(command, cwd=where, env=env, capture_output=True, timeout=20)
    except subprocess.TimeoutExpired:
        return (124, "", f"no end ({mode})"), []
    err = done.stderr.decode("utf-8", "replace").splitlines(True)
    notices = [s for s in err if s.startswith("larmorx: ")]
    said = "".join(s for s in err if s not in notices)
    return (done.returncode, done.stdout.decode("utf-8", "replace"), said), notices


def draw_paths(rng: np.random.Generator, where: Path) -> str:
    """Blocks of the structures of both medial temporal lobes, none at the volume's borders."""
    names = (0, 0, 2, 2, 3, 3, 5, 17, 17, 18, 18, 28, 41, 41, 42, 42, 44, 53, 53, 54, 54, 60)
    shape = (int(rng.integers(20, 60)), int(rng.integers(6, 30)), int(rng.integers(18, 34)))
    labels = rng.choice(names, [n // 2 + 1 for n in shape])
    for axis, n in enumerate(shape):
        size = int(rng.integers(2, 8))
        labels = np.take(np.repeat(labels, size, axis), range(n), axis)
    labels = SUITE.inner(labels)
    volumes = {"r": labels, "rwm": SUITE.white_of(rng, labels), "rt1": SUITE.brain_of(rng, labels)}
    for name, v in volumes.items():
        mgh.write(where / f"{name}.mgz", mgh.mgh(v, kind=mgh.UCHAR))
    return "rwm.mgz rt1.mgz r.mgz rout.mgz"


def draw_whole(rng: np.random.Generator, where: Path) -> str:
    """A line of ``freesurfer_fill`` without the segmentation."""
    return SUITE.draw(rng, where).replace("-segmentation rseg.mgz ", "")


def part(seed: int) -> tuple[list[str], Counter]:
    lines.larmorx = larmorx
    how = "".join(sys.argv[6:7]) or "draw"
    draw = {"paths": draw_paths, "whole": draw_whole}.get(how) or getattr(SUITE, how)
    more = dict(SUITE.LINES_OF.more)
    if how == "draw_inside":
        # (FreeSurfer's threads each say that they found a NaN)
        more["mask"] = SUITE.mask_threads
    rng, how, wrong = np.random.default_rng(seed), Counter(), []
    with lines.folder(lambda where: None) as at:
        for _ in range(int(COUNT) // WORKERS):
            for old in at.where.iterdir():
                old.unlink()
            line = draw(rng, at.where)
            at.freeze()
            found = lines.compare_lines(SUITE.PROGRAM, [line], at, how, **more)
            if found and len(wrong) < 10:
                kept = Path(KEPT) / f"{seed}-{len(wrong)}"
                shutil.copytree(at.where, kept, dirs_exist_ok=True)
                (kept / "line").write_text(line + "\n", encoding="utf-8")
            wrong += found
    return wrong, how


def main() -> int:
    with ProcessPoolExecutor(WORKERS) as pool:
        parts = list(pool.map(part, [int(SEED) + k for k in range(WORKERS)]))
    wrong = [w for some, _ in parts for w in some]
    print(f"{len(wrong)} wrong", dict(sum((how for _, how in parts), Counter())))
    print(*[w[:300] for w in wrong[:10]], sep="\n")
    return bool(wrong)


if __name__ == "__main__":
    raise SystemExit(main())
