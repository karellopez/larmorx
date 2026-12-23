# SPDX-License-Identifier: Apache-2.0
"""The label term's nodes one by one, FreeSurfer's against the candidate's (relay 39).

FreeSurfer's run of one unsmoothed fixed step of registration 1 and one of registration 4, without `-align-after`, with

    -LL 0.2 -J 0 -SMOOTH 0 -A 0 -FIXED -DT 0.5 -MAX_GRAD 1000 -NONEG -1 -levels 1 -N 1

(`compare.py experiment --head <head> --tag r39lab0 --extra="..." --without=-align-after --no-label`) writes the positions after
registration 1 as its file's original positions (the averages being 0, registration 4 resets them). Minus the start, over the
step's size 0.5, they are each node's direction: at a label node its distance alone, at every other node the
likelihood's direction, at a node that the front-back check removed both what the search had added and the likelihood. So
FreeSurfer's distances, and which nodes it removed, are read off its file.

    python -P label_nodes.py --binary <candidate with diagnostics> --heads <heads> [--tag r39lab0]
        runs the candidate with the same options (no FreeSurfer run) and compares every node. With `LARMORX_CAREG_X=KEEPSUMS`
        before the binary (`--binary '/usr/bin/env LARMORX_CAREG_X=KEEPSUMS <candidate>'`) the label term is the one until
        relay 39, which kept the search's additions at the nodes the outlier step removes, and in the front-back check along z
        took a node that had just gone for a label node.
"""

import argparse
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import follow
import halves

cmp = halves.cmp


def h_left(head: str) -> np.ndarray:
    return halves.Head(head).left


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--binary", required=True)
    ap.add_argument("--heads", default=",".join(halves.HEADS))
    ap.add_argument("--tag", default="r39lab0")
    ap.add_argument("--scratch", default="/dev/shm/larmorx-label")
    a = ap.parse_args()
    for head in a.heads.split(","):
        variant = f"exp-{a.tag}"
        extra, drop = follow.options(head, variant)
        dt = float(extra[extra.index("-DT") + 1])
        d = Path(a.scratch) / head
        shutil.rmtree(d, ignore_errors=True)
        (d / "transforms").mkdir(parents=True)
        for n in ("norm.mgz", "brainmask.mgz", "transforms/talairach.lta"):
            shutil.copyfile(cmp.work(head, variant) / "mri" / n, d / n)
        env = cmp.official_env(4, d) | {
            "PATH": "/usr/bin:/bin",
            "LARMORX_CAREG_DUMP_LABEL": str(d / "nodes"),
        }
        cmd = [*shlex.split(a.binary), *extra, *(x for x in cmp.fill(cmp.ARGS) if x not in drop)]
        subprocess.run(cmd, cwd=d, env=env, capture_output=True, check=True, timeout=3600)
        rows = [s.split() for s in (d / "nodes").read_text().splitlines()]
        c = cmp.read_m3z(d / "transforms" / "talairach.m3z")
        shutil.rmtree(d)
        f = halves.morph(head, variant)
        start = halves.morph(head, "fs-first-n1")["orig"]
        gf, gc = ((m["orig"] - start).astype(float) / dt for m in (f, c))
        off = np.abs(gc - gf).max(-1)
        at = tuple(np.array([r[:3] for r in rows], dtype=int).T)
        n = np.zeros(off.shape, bool)
        n[at] = True
        print(f"{head}: {len(rows)} label nodes; directions apart by more than 1e-3 voxel at {int((off[n] > 1e-3).sum())} of them "
              f"({int((off[n & h_left(head)] > 1e-3).sum())} left) and at {int((off[~n] > 1e-3).sum())} other nodes; largest "
              f"difference at a label node {off[n].max():.1e}, elsewhere {off[~n].max():.1e} voxels")  # fmt: skip
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
