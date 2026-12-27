# SPDX-License-Identifier: Apache-2.0
"""Calls with any options on a copy of a recorded head: FreeSurfer's program (through the oracle-output cache) beside a
candidate, node by node; and whether the nodes that differ are those that the candidate itself moves when the affine's last digit changes.

    python -P calls.py --candidate <program> --work <folder> --head ds000005-sub-01 '<arguments>' ...

The copy holds the head's `norm.mgz` (also as `ex.mgz`), `brainmask.mgz`, `transforms/talairach.lta` and its
`aseg.presurf.mgz` as `exseg.mgz`; `{atlas}` stands for recon-all's atlas; the morph's name is `o.m3z`.
"""

from __future__ import annotations

import argparse
import hashlib
import shlex
import shutil
import subprocess
from pathlib import Path

import numpy as np
from larmorx_validation import oracle_cache
from larmorx_validation.parity import freesurfer_mri_ca_register as suite

tool = suite._compare()
COPIED = {
    "norm.mgz": "norm.mgz",
    "brainmask.mgz": "brainmask.mgz",
    "transforms/talairach.lta": "transforms/talairach.lta",
    "ex.mgz": "norm.mgz",
    "exseg.mgz": "aseg.presurf.mgz",
}
#: A node this far from another run's counts as moved.
FAR = 1e-3


def folder(at: Path, head: str) -> Path:
    shutil.rmtree(at, ignore_errors=True)
    (at / "mri/transforms").mkdir(parents=True)
    for name, source in COPIED.items():
        shutil.copyfile(tool.subject_mri(head) / source, at / "mri" / name)
    return at / "mri"


def places(d: Path) -> np.ndarray:
    return tool.read_m3z(d / "o.m3z")["pos"].astype(float)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--head", default="ds000005-sub-01")
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--changes", type=int, default=4, help="last digits of the affine changed")
    ap.add_argument("calls", nargs="+")
    args = ap.parse_args()
    policy = oracle_cache.Policy(threads=args.threads, family="freesurfer", formats="freesurfer",
                                 volatile=(*tool.VOLATILE, r"\S+:\d+ interval took \d+ msec"))  # fmt: skip

    def mine(d: Path, argv: list[str]) -> np.ndarray:
        env = tool.official_env(args.threads, d.parent) | {"PATH": "/usr/bin:/bin"}
        words = [*shlex.split(args.candidate), "--upstream-defects", "reproduce", *argv]
        subprocess.run(words, cwd=d, env=env, capture_output=True, check=True)
        return places(d)

    for call in args.calls:
        argv = [*map(str, tool.fill(shlex.split(call)))]
        tool.refuse(tuple(argv))
        at = args.work / hashlib.sha256(call.encode()).hexdigest()[:8]
        d = folder(at / "freesurfer", args.head)
        oracle_cache.run(["mri_ca_register", *argv], env=tool.official_env(args.threads, d.parent), cwd=d, outputs=[d],
                         policy=policy, timeout=6 * 3600, runner="fs-ca-register-band", inputs=tool.xfm_input(args.head))  # fmt: skip
        a, b = places(d), mine(folder(at / "candidate", args.head), argv)
        off = np.linalg.norm(a - b, axis=-1)
        print(f"== {call}\n   from FreeSurfer's: mean {off.mean():.2g}, farthest {off.max():.4f}, {(off > FAR).sum()} nodes over {FAR}")  # fmt: skip
        hit = np.zeros(off.shape, bool)
        for seed in range(1, args.changes + 1):
            d = folder(at / f"changed-{seed}", args.head)
            tool.perturb_lta(d / "transforms/talairach.lta", seed)
            moved = np.linalg.norm(b - mine(d, argv), axis=-1)
            hit |= moved > FAR
            print(f"   the affine's last digit changed ({seed}): farthest {moved.max():.4f}, {(moved > FAR).sum()} nodes")  # fmt: skip
        print(
            f"   of the {(off > FAR).sum()} nodes, moved by a last digit too: {(hit & (off > FAR)).sum()}"
        )


if __name__ == "__main__":
    main()
