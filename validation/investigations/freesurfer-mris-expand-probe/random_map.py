# SPDX-License-Identifier: Apache-2.0
"""mris_expand's random shares (open probe): ``-tmap random``.

FreeSurfer 8.2.0's program draws them from a seed of the clock's, which it does not print. Each call runs once (never
from the cache) and writes its shares (``-wd``); the candidate given these shares as its map must make the same
surface, and they must lie inside their bounds. With ``--numbers <command>`` the shares of a call without bounds nor
averages are given to a program that looks for the seed among those the clock can have given while the call ran
(``<command> <shares> <mean> <deviation> <first second> <last second>``, status 0 when every number is right:
the replica's example ``fs_expand_random``).

    python -P validation/investigations/freesurfer-mris-expand-probe/random_map.py \\
        --candidate '<program> --n-threads 1 --upstream-defects reproduce freesurfer mris_expand' [--numbers '<command>']
"""

from __future__ import annotations

import argparse
import shlex
import shutil
import subprocess
import sys
import time
from pathlib import Path

import nibabel as nb
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import compare  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer.files import same_result  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

#: The words before ``-wd``, the surface, the mean share, the bounds.
CALLS = {
    "usage": (["-tmap", "random", "2", ".25", ".75", "100"], "lh.white", "0.5", (0.25, 0.75)),
    "narrow": (["-tmap", "random", ".1", "0.3", "0.9", "3"], "rh.white", "0.6", (0.3, 0.9)),
    "label": (["-tmap", "random", ".2", "0.1", "1", "0", "-label", "part.label"], "lh.white", "0.5", (0.1, 1.0)),
}  # fmt: skip


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--numbers", default="")
    a = ap.parse_args()
    ws = workspace()
    fs = ws / FS_HOME
    root = ws / "oracles/inputs/fs-blackbox-mris_expand-random"
    shutil.rmtree(root, ignore_errors=True)
    root.mkdir(parents=True)
    compare.make_small(ws, root)
    env = {"PATH": f"{fs / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "SUBJECTS_DIR": ".", "USER": "probe",
           "OMP_NUM_THREADS": "1", "FS_DISABLE_LANG": "1", **freesurfer_env()}  # fmt: skip
    policy = oracle_cache.Policy(threads=1, family="freesurfer").but_never("a seed from the clock")

    def official(words: list[str]) -> subprocess.CompletedProcess:
        return oracle_cache.run(
            ["mris_expand", *words], env=env, cwd=root, outputs=[root], policy=policy, timeout=1800
        )

    bad = 0
    for name, (words, surface, mean, (low, high)) in CALLS.items():
        rest = ["-navgs", "2", "0", surface, mean]
        p = official([*words, "-wd", "shares.mgh", *rest, "lh.theirs"])
        shares = np.asarray(nb.load(root / "shares.mgh").dataobj).ravel()
        label = words[words.index("-label") :] if "-label" in words else []
        q = subprocess.run([*shlex.split(a.candidate), "-tmap", "shares.mgh", *label, *rest, "lh.ours"], env=env, cwd=root,
                           capture_output=True, text=True, timeout=1800)  # fmt: skip
        same, why = same_result(root / "lh.theirs", root / "lh.ours")
        same &= p.returncode == q.returncode == 0
        # (a vertex without thickness, or outside the label, has the share 0)
        drawn = shares[shares != 0]
        inside = low <= drawn.min() and drawn.max() <= high
        bad += not (same and inside)
        print(
            f"{name}: {'SAME' if same else f'DIFFERS ({why})'}, {len(drawn)} shares {drawn.min():.3f} to {drawn.max():.3f}"
        )
    if a.numbers:
        first = int(time.time())
        words = [
            "-tmap",
            "random",
            "0.7",
            "-1e9",
            "1e9",
            "0",
            "-wd",
            "numbers.mgh",
            "-n",
            "0",
            "lh.white",
            "0.4",
            "x",
        ]
        official(words)
        last = int(time.time())
        q = subprocess.run([*shlex.split(a.numbers), "numbers.mgh", "0.4", "0.7", str(first), str(last)], cwd=root,
                           capture_output=True, text=True, timeout=1800)  # fmt: skip
        bad += q.returncode != 0
        print(f"numbers: {q.stdout.strip() or q.stderr.strip()}")
    shutil.rmtree(root)
    print("COMPARE-PASS" if bad == 0 else f"COMPARE-FAIL {bad}")
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
