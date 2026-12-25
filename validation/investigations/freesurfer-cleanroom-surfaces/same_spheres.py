# SPDX-License-Identifier: Apache-2.0
"""Are the spheres of a judged trial (``freesurfer-mris-sphere-compare/sphere.py trial --tag <tag>``) those of another build of the program?

    python -P same_spheres.py --tag <tag> --candidate "<program> mris_sphere" [--jobs 4]

Every run of the trial is made again from a copy of its input, with its own words (its ``run.log``), on one thread, and its sphere
compared with the trial's: every coordinate and every face."""

from __future__ import annotations

import argparse
import os
import re
import shlex
import shutil
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import nibabel.freesurfer as nf
import numpy as np
from larmorx_validation.oracle_cache.store import workspace


def same(run: Path, candidate: list[str], scratch: Path) -> bool:
    log = (run / "run.log").read_text(encoding="utf-8", errors="replace")
    words = re.search(r"== mris_sphere \(candidate: .*? mris_sphere (.*)\)", log)
    assert words is not None, run
    args = shlex.split(words.group(1))
    kept = next(run.glob("sub-*")) / "surf"
    with tempfile.TemporaryDirectory(dir=scratch) as t:
        here = Path(t)
        (here / "surf").mkdir()
        (here / "scripts").mkdir()
        out = Path(args[-1]).name
        for f in kept.glob(out[:2] + ".*"):
            if f.name in (Path(args[-2]).name, out[:2] + ".smoothwm"):
                shutil.copy(f, here / "surf")
        env = {**os.environ, "OMP_NUM_THREADS": "1"}
        r = subprocess.run([*candidate, *args], cwd=here / "scripts", env=env, capture_output=True)
        if r.returncode != 0:
            return False
        new, old = nf.read_geometry(here / "surf" / out), nf.read_geometry(kept / out)
    return all(np.array_equal(a, b) for a, b in zip(new[:2], old[:2], strict=True))


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--tag", required=True)
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--jobs", type=int, default=1)
    a = ap.parse_args()
    root = workspace() / "oracles" / "inputs" / "fs-sphere-compare"
    runs = sorted(p.parent for p in root.glob(f"*/cand-{a.tag}-*/*/DONE-sphere"))
    with (
        tempfile.TemporaryDirectory() as t,
        ThreadPoolExecutor(a.jobs) as pool,
    ):
        found = list(pool.map(lambda r: same(r, shlex.split(a.candidate), Path(t)), runs))
    for r, ok in zip(runs, found, strict=True):
        if not ok:
            print("DIFFERS", r.relative_to(root))
    print(f"{sum(found)} of {len(runs)} spheres the same")


if __name__ == "__main__":
    main()
