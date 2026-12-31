# SPDX-License-Identifier: Apache-2.0
"""ANTS-240: the spread of Atropos' LogEuclideanGaussian classes, printed by ANTs, beside the known one: diagonal tensors
of two halves of a box, whose logarithms scatter with a variance of 0.02 on three axes (a mean squared distance of 0.06).

    python -P log_euclidean.py        (LARMORX_WORKSPACE names the workspace)"""

import os
import re
import subprocess
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np

ANTS = Path(os.environ["LARMORX_WORKSPACE"]) / "oracles/ants-2.6.5/bin/Atropos"
rng = np.random.default_rng(1)
n = (20, 20, 20)
with tempfile.TemporaryDirectory() as t:
    half = np.zeros(n)
    half[14:] = 1  # 70 % and 30 %
    logs = np.log(3.0) * half[..., None] + rng.normal(0, np.sqrt(0.02), (*n, 3))
    words = []
    for k, name in enumerate(("xx", "xy", "xz", "yy", "yz", "zz")):
        axis = {0: 0, 3: 1, 5: 2}.get(k)
        data = np.zeros(n) if axis is None else np.exp(logs[..., axis])
        nb.save(nb.Nifti1Image(np.float32(data), np.eye(4)), Path(t) / f"{name}.nii")
        words += ["-a", f"{name}.nii"]
    nb.save(nb.Nifti1Image(np.ones(n, np.uint8), np.eye(4)), Path(t) / "m.nii")
    for iterations in (0, 1, 5):
        call = [
            str(ANTS),
            "-d",
            "3",
            *words,
            "-x",
            "m.nii",
            "-i",
            "KMeans[2]",
            "-k",
            "LogEuclideanGaussian",
        ]
        call += ["-c", f"[{iterations},0]", "-m", "[0,1x1x1]", "-r", "0", "-v", "1", "-o", "l.nii"]
        p = subprocess.run(call, cwd=t, capture_output=True, text=True, check=False)
        got = re.findall(r"Dispersion \(variance\) = (\S+)", p.stdout)
        print(f"{iterations} iterations: status {p.returncode}, spreads {got} (known: 0.06 each)")
