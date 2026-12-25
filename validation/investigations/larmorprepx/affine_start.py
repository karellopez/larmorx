# SPDX-License-Identifier: Apache-2.0
"""The affine start of a participant's normalisation, with ITK's learning rate carried over from one start
point to the next (ITK-21, ``reproduce``) and corrected, on fMRIPrep's T1w and mask and on larmorprepx's: how far apart
the four lie, in mm over the template's brain.

    python -P affine_start.py RUN WORK [--threads 4]        # WORK: a working folder of ``prep --steps chain --keep``
"""

import argparse
import itertools
import tempfile
import warnings
from pathlib import Path

import numpy as np
from larmorx_validation.prep import measure, steps
from larmorx_validation.prep.record import Recorded

from larmorx import ants
from larmorx.image import Image
from larmorx.pipelines.larmorprepx import anatomy
from larmorx.pipelines.larmorprepx._images import read
from larmorx.pipelines.larmorprepx.templates import parse_space


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("run")
    p.add_argument("work", type=Path)
    p.add_argument("--threads", type=int, default=4)
    a = p.parse_args()
    warnings.simplefilter("ignore")
    run = Recorded(a.run)
    theirs = steps._brain_recorded(run)
    (brain,) = a.work.glob("brain-*[0-9a-f]")
    ours = {"t1w": brain / "t1w.nii.gz", "mask": brain / "mask.nii.gz"}
    template = steps._templates(run).head(parse_space(steps.SPACE), 1)
    points = measure._points(template.brain_mask, 6.0)
    moved = {}
    with tempfile.TemporaryDirectory() as folder:
        fixed = anatomy._masked(read(template.head), template.brain_mask, Path(folder) / "f.nii")
        for who, images in (("fMRIPrep's images", theirs), ("larmorprepx's", ours)):
            head = read(images["t1w"])
            cut = ants.truncate_image_intensity(
                images["t1w"], 0.01, 0.999, 256, n_threads=a.threads
            )
            moving = anatomy._masked(
                Image(cut.data, head.affine, head.header), images["mask"], Path(folder) / "m.nii"
            )
            for mode in ("reproduce", "fix"):
                start = ants.affine_initializer(
                    fixed, moving, search_factor=15, radian_fraction=0.1,
                    local_search_iterations=20, n_threads=a.threads, upstream_defects=mode,
                )  # fmt: skip
                way = ants.apply_transforms_to_points(points, [start], coordinates="ras")
                moved[f"{who}, {mode}"] = way
    for x, y in itertools.combinations(moved, 2):
        d = np.linalg.norm(moved[x] - moved[y], axis=1).mean()
        print(f"| {x} | {y} | {d:.2f} mm |")


if __name__ == "__main__":
    main()
