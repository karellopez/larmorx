# SPDX-License-Identifier: Apache-2.0
"""An image with a hundredth of its voxels one unit up or down, by chance (seed 1): what a method makes of it, beside what it makes of the image
itself, is the method's own spread on that head.

    python -P moved.py <image> <moved image.nii.gz>"""

import sys

import nibabel as nib
import numpy as np


def main() -> None:
    image = nib.load(sys.argv[1])
    data = np.asarray(image.dataobj.get_unscaled()).copy()
    rng = np.random.default_rng(1)
    which = rng.random(data.shape) < 0.01
    step = rng.choice([-1, 1], size=data.shape)
    if np.issubdtype(data.dtype, np.integer):
        limits = np.iinfo(data.dtype)
        wide = data.astype(np.int64)
        wide[which] += step[which]
        data = np.clip(wide, limits.min, limits.max).astype(data.dtype)
    else:
        # (a unit: a thousandth of what the brain's voxels hold)
        data[which] += (step[which] * np.percentile(data, 99) / 1000).astype(data.dtype)
    header = image.header.copy()
    slope = image.dataobj.slope, image.dataobj.inter
    out = nib.Nifti1Image(data, image.affine, header)
    out.header.set_slope_inter(*slope)
    nib.save(out, sys.argv[2])
    print(f"{int(which.sum())} of {data.size} voxels moved")


if __name__ == "__main__":
    main()
