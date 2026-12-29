# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's call for the final surfaces with a T2w image, on a recorded head as it was just before them, against what
FreeSurfer 8.2.0 made there (ds000256-sub-CTS203, a child with a T1w and a T2w of 0.8 mm).

    python -m larmorx_validation freesurfer-replay rebuild ds000256-sub-CTS203-classic-t2pial 70 FOLDER
    t2pial_check.py WORKSPACE FOLDER
"""

import os
import sys
import time
import warnings
from pathlib import Path

import numpy as np

from larmorx.freesurfer.formats import read_overlay, read_surface
from larmorx.io.mgh import read_mgh
from larmorx.pipelines.larmorprepx import reconall
from larmorx.pipelines.larmorprepx.settings import Settings

WS, sub = Path(sys.argv[1]), Path(sys.argv[2]) / "subjects"
s = Settings("replica", "reproduce", 2)
c = next(c for c in reconall.SECOND if "-pial" in c.flags)
t = time.time()
warnings.simplefilter("ignore")
reconall._recon_all(
    ["-s", "sub-CTS203", "-no-v8", "-openmp", "2", "-T2pial", *c.flags],
    sub,
    home=reconall.atlases(True),
    settings=s,
)
print("RAN", round(time.time() - t), "s", flush=True)
a, b = (
    WS / "oracles/freesurfer-8.2.0/runs/ds000256-sub-CTS203-classic-t2pial/subjects/sub-CTS203",
    sub / "sub-CTS203",
)
for h in ("lh", "rh"):
    for n in ("white", "pial.T1", "pial"):
        x, y = read_surface(a / f"surf/{h}.{n}"), read_surface(b / f"surf/{h}.{n}")
        print(
            h,
            n,
            "same"
            if np.array_equal(x.vertices, y.vertices) and np.array_equal(x.faces, y.faces)
            else "DIFFER",
        )
    print(
        h,
        "thickness",
        "same"
        if np.array_equal(
            read_overlay(a / f"surf/{h}.thickness"), read_overlay(b / f"surf/{h}.thickness")
        )
        else "DIFFER",
        "pial is a link to",
        os.readlink(b / f"surf/{h}.pial"),
    )
print(
    "T2.mgz",
    "same"
    if np.array_equal(read_mgh(a / "mri/T2.mgz").data, read_mgh(b / "mri/T2.mgz").data)
    else "DIFFER",
)
print("T2PIAL-DONE")
