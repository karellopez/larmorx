# SPDX-License-Identifier: Apache-2.0
# ruff: noqa: E401, F401, I001, RUF005
"""EnumerateLabelInterfaces with names in the working folder, where ANTs runs (ANTS-211):
label_interfaces.py <a folder with empty folders a and l>."""

import os, subprocess, sys, numpy as np, nibabel as nib
from larmorx_validation.parity import ants_inputs as i, ants_programs as ap
import larmorx_validation.parity.ants_image_math.labels

N = sys.argv[1]
LX = os.environ["LARMORX"]
for dim, img, extra in (
    ("3", "labels-a", ()),
    ("3", "labels-a", ("c.nii.gz",)),
    ("3", "labels-a", ("c.nii.gz", "0.3")),
    ("2", "labels-flat-a", ("c.nii.gz", "0.02")),
    ("4", "labels-4d", ("c.nii.gz",)),
    ("3", "labels-none", ("c.nii.gz",)),
):
    p = str(i.path(img))
    r = []
    for d, cmd, env in (
        ("a", [str(ap.ants_bin() / "ImageMath")], {}),
        ("l", [LX, "ants", "ImageMath"], {"LARMORX_UPSTREAM_DEFECTS": "reproduce"}),
    ):
        w = f"{N}/{d}"
        [os.remove(f"{w}/{f}") for f in os.listdir(w)]
        q = subprocess.run(
            cmd + [dim, "o.nii.gz", "EnumerateLabelInterfaces", p, *extra],
            cwd=w,
            capture_output=True,
            text=True,
            env={**os.environ, **env, "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "1"},
        )
        r.append((q.returncode, sorted(os.listdir(w)), q.stderr[-200:]))
    same = r[0][:2] == r[1][:2]
    for f in r[0][1]:
        A, B = (nib.load(f"{N}/{d}/{f}") for d in "al")
        same &= (
            A.header.binaryblock == B.header.binaryblock
            and A.get_fdata().tobytes() == B.get_fdata().tobytes()
        )
    print(dim, img, extra, same, r[0][:2], "" if same else r)
