# SPDX-License-Identifier: Apache-2.0
"""``mri_volsynth --fft``'s gain (FS-2006) and what the correction gives.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

A volume of ones and one of noise (32^3, 1 mm, and 2 x 1 x 1 mm), smoothed to 3 mm: FreeSurfer's
program with ``--fft``, the port's default with and without it. Prints the value a volume of ones
takes, and the largest difference of the port's two smoothings 8 voxels from the borders.

    python -P validation/probes/fs-cortex/fft_gain.py <larmorx-freesurfer>
"""

from __future__ import annotations

import sys
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Harness, fresh
from mri_volsynth import SPEC

SIZES = {"1 mm": ["1", "1", "1"], "2 x 1 x 1 mm": ["2", "1", "1"]}


def main() -> int:
    port = Path(sys.argv[1]).resolve()
    h = Harness(SPEC, 1)
    root = Path(tempfile.mkdtemp(prefix="fft-gain-"))

    def volume(args: list[str], side: str) -> np.ndarray:
        d = fresh(root / side)
        d.mkdir()
        args = [*args, "--seed", "53", "--o", "x.mgh"]
        if side == "official":
            rc, _, err = h.official(args, h.env, d, "fft-gain")
        else:
            rc, _, err = h.port(port, side, 1, args, h.env, d)
        if rc:
            raise SystemExit(f"{side} {args}: exit {rc}\n{err}")
        return np.asarray(nib.load(d / "x.mgh").dataobj).astype(np.float64)

    for name, size in SIZES.items():
        grid = ["--dim", "32", "32", "32", "1", "--res", *size, "2", "--fwhm", "3"]
        ones = [*grid, "--pdf", "const"]
        for side in ("official", "fix"):
            v = volume([*ones, "--fft"], side)
            print(f"{name}: ones, --fft, {side}: {v.min():.5f} to {v.max():.5f}")
        inner = (slice(8, -8),) * 3
        noise = [volume([*grid, *more], "fix")[inner] for more in ([], ["--fft"])]
        print(
            f"{name}: noise, the default in space and --fft: at most "
            f"{np.abs(noise[0] - noise[1]).max():.2g} apart, values up to {np.abs(noise[0]).max():.3g}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
