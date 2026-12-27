# SPDX-License-Identifier: Apache-2.0
"""Which settings make FreeSurfer 8.2.0's mri_fill run for ever (FS-1296), and what the port says to them: each call gets
40 seconds.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

    scripts/orchestration/boxed.sh 6 python -P validation/probes/fs-fill/endless.py <larmorx-freesurfer> --work <folder>

The inputs are the open probe's (``validation/investigations/freesurfer-mri-fill-probe/compare.py``, seed 1: run it once
before) and ``small.mgz``, every second voxel of its white matter (16^3). ``ENDLESS-PASS``: where FreeSurfer ends the port gives its
volume, and where it does not the port ends with status 252, in both modes.
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

SMALL = "-fillonly -lval 0 -rval 0 -lhv 10 4 8 -rhv 3 4 8 small.mgz out.mgz"
CALLS = [
    *(f"-T {t} wm.mgz out.mgz" for t in (26, 27, 100)),
    "-T 27 -lval 0 wm.mgz out.mgz",
    "-T 27 -lval 256 -rval 512 wm.mgz out.mgz",
    *(f"-lval {a} -rval {b} wm.mgz out.mgz" for a, b in ((0, 0), (3, 4), (258, 260), (-252, -253))),
    *(f"-lval {a} -rval {b} wm.mgz out.mgz" for a, b in ((7, 7), (7, 8), (300, 301))),
    f"-T 27 {SMALL}",
]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("program", type=Path)
    ap.add_argument("--work", type=Path, required=True)
    a = ap.parse_args()
    ws = workspace()
    given = ws / "oracles" / "inputs" / "fs-fill-prog" / "1" / "s"
    env = {"PATH": f"{ws / FS_HOME / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1", **freesurfer_env()}  # fmt: skip
    head = [str(a.program.resolve()), "--n-threads", "1", "--upstream-defects"]
    wrong = 0
    for line in CALLS:
        got = {}
        for side in ("official", "reproduce", "fix"):
            shutil.rmtree(a.work, ignore_errors=True)
            shutil.copytree(given, a.work)
            wm = nib.load(a.work / "wm.mgz")
            half = np.asarray(wm.dataobj)[::2, ::2, ::2].copy()
            nib.save(nib.MGHImage(half, wm.affine, wm.header), a.work / "small.mgz")
            port = [] if side == "official" else [*head, side, "freesurfer"]
            try:
                p = subprocess.run([*port, "mri_fill", *line.split()], cwd=a.work, env=env, capture_output=True, timeout=40)  # fmt: skip
            except subprocess.TimeoutExpired:
                got[side] = ("no end in 40 s", b"")
                continue
            out = a.work / "out.mgz"
            volume = np.asarray(nib.load(out).dataobj).tobytes() if out.exists() else b""
            got[side] = (p.returncode, volume)
        fs = got.pop("official")
        ends = fs[0] != "no end in 40 s"
        good = all(g == (fs if ends else (252, b"")) for g in got.values())
        wrong += not good
        print(f"{'ok' if good else 'WRONG'}: {line}: FreeSurfer {fs[0]}; the port {', '.join(str(g[0]) for g in got.values())}", flush=True)  # fmt: skip
    shutil.rmtree(a.work, ignore_errors=True)
    print("ENDLESS-PASS" if not wrong else f"ENDLESS-FAIL {wrong}")
    return int(bool(wrong))


if __name__ == "__main__":
    sys.exit(main())
