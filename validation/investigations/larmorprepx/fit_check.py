# SPDX-License-Identifier: Apache-2.0
"""Several ways of one participant to the template side by side: how well each lays fMRIPrep's own T1w and mask
on the template, so that neither fMRIPrep's nor larmorprepx's is taken for the truth.

    python -P fit_check.py RUN "default chain=FOLDER/normalization-.../to_template.h5" ...

The measures, at 2 mm in the template's brain: the T1w's correlation with the template; the mean local
correlation squared (boxes of 9 voxels), which is what the registration makes as large as it can (ANTs' CC); the
overlap (Dice) of the brain masks.
"""

import sys

import numpy as np
from larmorx_validation.prep import steps
from larmorx_validation.prep.record import Recorded, again
from scipy.ndimage import uniform_filter

from larmorx import ants
from larmorx.pipelines.larmorprepx._images import read
from larmorx.pipelines.larmorprepx.templates import parse_space

BOX = 9


def local_correlation(x: np.ndarray, y: np.ndarray, inside: np.ndarray) -> float:
    def mean(v: np.ndarray) -> np.ndarray:
        return uniform_filter(v, BOX)

    a, b = mean(x), mean(y)
    xy, xx, yy = mean(x * y) - a * b, mean(x * x) - a * a, mean(y * y) - b * b
    varies = inside & (xx > 1e-3 * xx.max()) & (yy > 1e-3 * yy.max())
    return float((xy[varies] ** 2 / (xx[varies] * yy[varies])).mean())


def main() -> None:
    run = Recorded(sys.argv[1])
    ways = {"fMRIPrep's": steps._normalization_recorded(run)["to_template"].files[0]}
    if second := again(run.name):
        recorded = steps._normalization_recorded(Recorded(second))
        ways["fMRIPrep's second"] = recorded["to_template"].files[0]
    ways |= dict(a.split("=", 1) for a in sys.argv[2:])
    template = steps._templates(run).head(parse_space(steps.SPACE), 2)
    head = np.asarray(read(template.head).data, float)
    inside = np.asarray(read(template.brain_mask).data) > 0
    made = steps._brain_recorded(run)
    print("| Way | r | Local correlation squared | Dice of the masks |\n|---|---:|---:|---:|")
    for name, way in ways.items():
        t1w, mask = (
            np.asarray(ants.apply_transforms(made[k], template.head, [str(way)]).data, float)
            for k in ("brain", "mask")
        )
        brain = mask > 0.5
        r = np.corrcoef(t1w[inside], head[inside])[0, 1]
        dice = 2 * (brain & inside).sum() / (brain.sum() + inside.sum())
        cc = local_correlation(t1w, head * inside, inside)
        print(f"| {name} | {r:.5f} | {cc:.5f} | {dice:.4f} |", flush=True)


if __name__ == "__main__":
    main()
