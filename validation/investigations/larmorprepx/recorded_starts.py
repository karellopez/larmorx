# SPDX-License-Identifier: Apache-2.0
"""Where fMRIPrep's normalisation started in each recording of a participant: the affine transform in the
composite it wrote, and the whole way, how far apart any two recordings put them.

    python -P recorded_starts.py PARTICIPANT [--chain NAME=WORK ...]

The composite holds the start and the affine stages in one matrix; what is compared is that matrix (``affine``) and
the whole way (``all``), by the points of the brain, in mm (mean).
"""

import argparse
import itertools
from pathlib import Path

import numpy as np
from larmorx_validation.prep import measure, steps
from larmorx_validation.prep.record import Recorded, again, yardstick

from larmorx import ants
from larmorx.transforms import itk


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("participant")
    p.add_argument("--chain", nargs="+", default=[])
    a = p.parse_args()
    first = Recorded(a.participant)
    runs = {f"{first.threads}": first}
    if second := again(first.name):
        runs[f"{Recorded(second).threads} again"] = Recorded(second)
    runs |= {f"{n} alone": r for n, r in yardstick(a.participant).items()}
    files = {k: steps._normalization_recorded(r)["from_template"].files[0] for k, r in runs.items()}
    for word in a.chain:
        name, work = word.split("=", 1)
        found = Path(work).glob("normalization-*[0-9a-f]/from_template.h5")
        files[name] = max(found, key=lambda f: f.stat().st_mtime)
    points = measure._points(first.derivative("*_desc-brain_mask.nii.gz"), 4.0)
    whole, affine = {}, {}
    for k, f in files.items():
        parts = [t for t in itk.read(f) if not t.is_displacement_field and not t.is_composite]
        affine[k] = ants.apply_transforms_to_points(points, parts, coordinates="ras")
        whole[k] = ants.apply_transforms_to_points(points, [f], coordinates="ras")
    print(f"{a.participant}: affine / all (mm)")
    for x, y in itertools.combinations(files, 2):
        d = [np.linalg.norm(m[x] - m[y], axis=1).mean() for m in (affine, whole)]
        print(f"| {x} | {y} | {d[0]:.3f} | {d[1]:.3f} |")


if __name__ == "__main__":
    main()
