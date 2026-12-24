# SPDX-License-Identifier: Apache-2.0
"""How `mri_ca_label` rounds the density whose last bit orders the first pass among the neighbours
(README.md, "The density's rounding").

``density.patch`` lets the candidate compute it in 200 forms (``LARMORX_CALABEL_SURE``, four digits: the
density, its product with the prior, the share of 255, the squared distance). On the small atlas with a
hemisphere taken out (``small.py``'s cases ``lh-steps`` and ``rh-steps``) this counts, for each form, the
voxels whose label after the first pass is not FreeSurfer's.

    git apply validation/investigations/freesurfer-cleanroom-calabel/tools/density.patch
    cargo build --release      # in candidate/; then: git apply -R ...
    python -P density.py --candidate <that program> --out <scratch folder>
"""

from __future__ import annotations

import argparse
import gzip
import itertools
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import small
from larmorx_validation import oracle_cache

calabel = small.calabel

CASES = ("lh-steps", "rh-steps")


def labels(path: Path) -> np.ndarray:
    return np.frombuffer(gzip.decompress(path.read_bytes()), ">i4", 64**3, 284)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()
    small._make()
    # (in the folder of small.py's own runs: the cache answers for the same command in the same folder)
    root = calabel.ws() / "oracles" / "inputs" / "fs-ca-label-small"
    theirs = {}
    for case in CASES:
        d = root / case
        small.inputs(d)
        oracle_cache.run(["mri_ca_label", *small.CASES[case].split()], env=calabel.official_env(1, d), cwd=d,
                         outputs=[d], policy=calabel.policy(1), timeout=3600, runner="fs-ca-label-small",
                         inputs=[d / n for n in small._MADE])  # fmt: skip
        theirs[case] = labels(d / "step001.mgz")

    def apart(form: str) -> tuple[list[int], str]:
        n = []
        for case in CASES:
            d = args.out / f"{form}-{case}"
            small.inputs(d)
            env = {**os.environ, "LARMORX_CALABEL_SURE": form, "LARMORX_CALABEL_STOP": "gibbs", "OMP_NUM_THREADS": "1"}  # fmt: skip
            subprocess.run([args.candidate, *small.CASES[case].split()], cwd=d, env=env, capture_output=True, check=True)  # fmt: skip
            n.append(int((labels(d / "step001.mgz") != theirs[case]).sum()))
        return n, form

    forms = ["".join(f) for f in itertools.product("0123456789", "02", "01", "01234")]
    with ThreadPoolExecutor(4) as pool:
        for n, form in sorted(pool.map(apart, forms), key=lambda r: (sum(r[0]), r[1])):
            print(form, *n)
    return 0


if __name__ == "__main__":
    sys.exit(main())
