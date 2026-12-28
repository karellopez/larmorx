# SPDX-License-Identifier: Apache-2.0
"""How well a functional run lies on the T1w, fMRIPrep's and larmorprepx's kept whole runs: which of two ways is the better fit, where they differ.

    python -P t1w_fit.py KEPT [KEPT ...]

``KEPT``: a folder of ``prep --steps bold-chain-map --keep`` (or ``bold-chain``). The run's reference, its distortion taken out and laid on the T1w by each,
against fMRIPrep's T1w inside its brain mask, the same voxels for all: the mutual information (32 bins, the registrations' own
measure) and the part of the reference's variance that the T1w's brightness explains.
"""

import sys
from pathlib import Path

import numpy as np
from larmorx_validation.prep.record import Recorded

from larmorx import ndimage
from larmorx.pipelines.larmorprepx._images import read


def shared(a: np.ndarray, b: np.ndarray) -> float:
    """The mutual information of two images' values."""
    a, b = (np.clip(v, *np.percentile(v, (1, 99))) for v in (a, b))
    p = np.histogram2d(a, b, 32)[0]
    p /= p.sum()
    alone, some = np.outer(p.sum(axis=1), p.sum(axis=0)), p > 0
    return float((p[some] * np.log(p[some] / alone[some])).sum())


def explained(a: np.ndarray, b: np.ndarray) -> float:
    """The part of ``a``'s variance between 64 classes of ``b``'s values."""
    which = np.digitize(b, np.percentile(b, np.linspace(0, 100, 65)[1:-1]))
    count = np.bincount(which, minlength=64)
    mean = np.bincount(which, a, 64) / np.maximum(count, 1)
    return float((count * (mean - a.mean()) ** 2).sum() / ((a - a.mean()) ** 2).sum())


def on_grid(path: Path, like: Path) -> np.ndarray:
    image, grid = read(path), read(like)
    way = np.linalg.inv(np.asarray(image.affine)) @ np.asarray(grid.affine)
    at = way[:3, :3] @ np.indices(grid.shape[:3]).reshape(3, -1) + way[:3, 3:]
    values = np.asarray(image.data, dtype=np.float32)
    return ndimage.map_coordinates(values, at, order=1).reshape(grid.shape[:3])


def main() -> None:
    print("| Run | Whose | Mutual information | Variance explained |\n|---|---|---:|---:|")
    first = Path(sys.argv[1])
    for file in sorted(first.glob("*-bold-chain*/*/out/**/*_space-T1w_boldref.nii.gz")):
        inside = file.relative_to(first)
        run = Recorded(inside.parts[0].split("-bold-chain")[0])
        theirs = run.run.root / Path(*inside.parts[2:])
        files = {"fMRIPrep": theirs} | {Path(k).name: Path(k) / inside for k in sys.argv[1:]}
        t1w = on_grid(run.derivative("*_desc-preproc_T1w.nii.gz"), theirs)
        brain = on_grid(run.derivative("*_desc-brain_mask.nii.gz"), theirs) > 0.5
        images = {k: on_grid(p, theirs) for k, p in files.items() if p.is_file()}
        for image in images.values():
            brain &= image > 0
        for i, (whose, image) in enumerate(images.items()):
            name = "" if i else file.name.split("_space-")[0]
            values = image[brain], t1w[brain]
            print(f"| {name} | {whose} | {shared(*values):.4f} | {explained(*values):.4f} |")


if __name__ == "__main__":
    main()
