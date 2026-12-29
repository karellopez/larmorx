# SPDX-License-Identifier: Apache-2.0
"""``mri_watershed`` on real heads changed by chance: FreeSurfer's program beside larmorx, in both modes.

    python -P watershed_heads.py <count> <seed> [<folder that keeps the heads that differ>]
    python -P watershed_heads.py --without-fluid

Each line is one that the suite's ``draw_real`` draws (a recorded head with a shading, noise, a lesion, no neck, another
place, brighter or darker, stored in another kind), printed as it ends. ``--without-fluid``: a brain in
something brighter than any fluid (FS-1662, FS-1663); FreeSurfer takes 5 GB for it, more than a suite's
run may have. Run it in a memory box (``scripts/orchestration/boxed.sh 6``; 8 for ``--without-fluid``).
"""

from __future__ import annotations

import shutil
import sys
import time
from collections import Counter
from pathlib import Path

import numpy as np
from larmorx_validation.parity import freesurfer_lines as lines
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity import freesurfer_watershed as suite


def bright(rng: np.random.Generator) -> np.ndarray:
    """A brain in something brighter than any fluid."""
    at = np.arange(256) - 128.0
    r = np.sqrt(at[:, None, None] ** 2 + (at[None, :, None] + 8) ** 2 + at[None, None, :] ** 2)
    noise = rng.normal(0, 2, r.shape)
    v = np.where(r < 60, 110, np.where(r < 66, 80, 60)) + noise
    return np.where((r < 60) & (np.abs(noise) < 1.5), 110, np.rint(v))


def without_fluid(where: lines.Folder) -> list[str]:
    mgh.write(where.where / "r.mgz", mgh.mgh(bright(np.random.default_rng(6)), kind=mgh.UCHAR))
    where.freeze()
    lines.CAP = "7G"
    options = ("-T1", "", "-T1 -r 40 -dark 0 -brainsurf ./s")
    home = f"FREESURFER_HOME={suite._HOME} OMP_NUM_THREADS=1"
    return [f"{home} {o} r.mgz rout.mgz" for o in options]


def main(args: list[str]) -> int:
    bad = 0
    with lines.folder(lambda _: None) as at:
        if args[0] == "--without-fluid":
            count, seed, kept, chosen = 3, 0, None, without_fluid(at)
        else:
            count, seed = map(int, args[:2])
            kept, chosen = (Path(args[2]) if len(args) > 2 else None), None
        rng = np.random.default_rng(seed)
        for k in range(count):
            line = chosen[k] if chosen else suite.draw_real(rng, at.where)
            at.freeze()
            how: Counter[str] = Counter()
            begin = time.monotonic()
            wrong = lines.compare_lines(suite.PROGRAM, [line], at, how, **suite.HOW)
            said = line.replace(suite._HOME, "$FREESURFER_HOME")
            print(k, "OTHER" if wrong else "SAME", dict(how), f"{time.monotonic() - begin:.0f} s", said, flush=True)  # fmt: skip
            if not wrong:
                continue
            bad += 1
            print("   ", wrong[0].replace(suite._HOME, "$FREESURFER_HOME")[:900], flush=True)
            if kept:
                to = kept / f"{seed}-{k}"
                shutil.rmtree(to, ignore_errors=True)
                shutil.copytree(at.where, to)
                (to / "line").write_text(line, encoding="utf-8")
    print(f"{count} lines, {bad} other")
    return min(bad, 1)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
