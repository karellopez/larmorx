# SPDX-License-Identifier: Apache-2.0
"""A functional run's way to its field map, fMRIPrep's and larmorprepx's default one: how far apart, and which lays the field map's
reference better on the run's.

    python -P fieldmap_fit.py RUN BOLD [RUN BOLD ...]

Better: more mutual information (the registration's own measure, 32 bins, the values between the 1st and 99th percentile) and
a higher correlation, in the run's brain mask, the same voxels and images for both.
"""

import sys
import tempfile
import warnings
from pathlib import Path

import numpy as np
from larmorx_validation.prep import series_steps
from larmorx_validation.prep.measure import _linear_files
from larmorx_validation.prep.record import Recorded

from larmorx import ants
from larmorx.pipelines.larmorprepx import bold, distortion
from larmorx.pipelines.larmorprepx._images import read
from larmorx.pipelines.larmorprepx.settings import Settings


def shared(a: np.ndarray, b: np.ndarray) -> float:
    """The mutual information of two images' values."""
    a, b = (np.clip(v, *np.percentile(v, (1, 99))) for v in (a, b))
    p = np.histogram2d(a, b, 32)[0]
    p /= p.sum()
    alone, some = np.outer(p.sum(axis=1), p.sum(axis=0)), p > 0
    return float((p[some] * np.log(p[some] / alone[some])).sum())


def main() -> None:
    warnings.simplefilter("ignore")
    settings = Settings(n_threads=1)
    for name, b in zip(sys.argv[1::2], sys.argv[2::2], strict=True):
        run = Recorded(name)
        fieldmap, raw = series_steps._fieldmap(run, b), series_steps._raw(run, b)
        assert fieldmap is not None
        with tempfile.TemporaryDirectory() as scratch:
            places = [Path(scratch) / k for k in "abc"]
            for p in places:
                p.mkdir()
            reference = bold.motion_reference(raw, out_dir=places[0], settings=settings).image
            template = series_steps._templates(run).bold()
            brain = bold.coregistration_reference(
                reference, template, out_dir=places[1], settings=settings
            )
            made = distortion.unwarp_reference(
                raw, dict(series_steps._bold_run(run, b).metadata[0]), fieldmap, reference, brain,
                jacobian=series_steps._jacobian(run, b), out_dir=places[2], settings=settings,
            )  # fmt: skip
            ways = {
                "fMRIPrep's": series_steps._unwarp_recorded(run, b)["to field map"],
                "larmorprepx's": made.to_fieldmap,
            }
            print(f"{name} {b}: {_linear_files(*ways.values()).text}")
            inside = np.asarray(read(brain.mask).data) > 0
            values = np.asarray(read(brain.image).data, dtype=float)
            for who, way in ways.items():
                laid = ants.apply_transforms(
                    fieldmap.reference, brain.image, [way], invert=[True], n_threads=1
                )
                laid = np.asarray(laid.data, dtype=float)
                both = inside & (laid > 0)
                r = np.corrcoef(values[both], laid[both])[0, 1]
                print(f"  {who}: {shared(values[both], laid[both]):.3f} (r = {r:.3f})")


if __name__ == "__main__":
    main()
