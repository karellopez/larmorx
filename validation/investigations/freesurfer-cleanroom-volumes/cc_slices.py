# SPDX-License-Identifier: Apache-2.0
"""What ``mri_cc -a 0`` does with each sagittal slice of white matter (``specs/mri_cc.md`` §3.3, §3.4), seen from
outside: a volume of 21 slices of chosen shapes around a callosum, a Talairach transform that changes nothing, and
``cc_org.mgz``, which then holds what the program left of every slice. FreeSurfer's program and larmorx's on the same
volumes.

    python -P validation/investigations/freesurfer-cleanroom-volumes/cc_slices.py boxes|heads <seed> <volumes> <larmorx>

``boxes``: slices that are boxes, some of them combs, of random height, width and height above the seed: which stay
whole. ``heads``: slices of seeded heads and of the recorded heads' ``wm.mgz``: how many come out otherwise.
"""

from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_cc as cc
from larmorx_validation.parity.freesurfer_mri_info import recorded

GRID = ((256, 256, 256), (128, 120, 128))
#: The seed's slice, row and column: the callosum lies there in the middle slice.
SEED = (128, 124, 128)
SLICES = [k for k in range(21) if k != 10]


def box(rng: np.random.Generator) -> np.ndarray:
    above = int(rng.integers(5, 60))
    height = int(rng.integers(max(above + 4, 22), 130))
    before, after = rng.integers(8, 75, 2)
    out = np.zeros((256, 256), bool)
    _, y, z = SEED
    out[y - above : y - above + height, z - before : z + after] = True
    step = rng.choice([1, 2, 3])
    if step > 1:
        comb = np.zeros_like(out)
        comb[:, (np.arange(256) - z) % step == 0] = True
        comb[y] = True
        out &= comb
    return out


def of_a_head(rng: np.random.Generator, volume: np.ndarray, middle: tuple[int, ...]) -> np.ndarray:
    """A slice near a head's middle, moved so that one of its voxels lies at the seed."""
    _, y0, z0 = middle
    _, y, z = SEED
    while True:
        source = volume[middle[0] + int(rng.integers(-14, 15))]
        rows, columns = np.where(source[y0 - 20 : y0 + 20, z0 - 20 : z0 + 20])
        if len(rows):
            break
    k = rng.integers(len(rows))
    by = (y - rows[k] - y0 + 20, z - columns[k] - z0 + 20)
    rows, columns = np.where(source)
    rows, columns = rows + by[0], columns + by[1]
    inside = (rows >= 0) & (rows < 256) & (columns >= 0) & (columns < 256)
    out = np.zeros((256, 256), bool)
    out[rows[inside], columns[inside]] = True
    # (too long a run to be taken for the callosum)
    out[y : y + 22, z] = True
    return out


def main() -> int:
    kind, seed, count = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
    larmorx = str(Path(sys.argv[4]).resolve())
    rng = np.random.default_rng(seed)
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", "OMP_NUM_THREADS": "1", "NO_AVERAGE305": "1", **home}  # fmt: skip
    commands = (["mri_cc"], [larmorx, "freesurfer", "mri_cc"])
    slices = whole = wrong = 0
    with tempfile.TemporaryDirectory() as folder:
        mri = Path(folder) / "s" / "mri"
        (mri / "transforms").mkdir(parents=True)
        same = cc.XFM.format("1 0 0 0\n0 1 0 0\n0 0 1 0")
        (mri / "transforms" / "talairach.xfm").write_text(same)
        for run in range(count):
            if kind == "boxes":
                made = [box(rng) for _ in SLICES]
            else:
                volume, middle = cc.head(rng, cc.TALL)["wm"] > 54, (70, 120, 132)
                if run % 3 and (heads := recorded()):
                    name = heads[rng.integers(len(heads))] / "mri" / "wm.mgz"
                    volume, middle = np.asarray(nib.load(name).dataobj) > 54, (128, 110, 140)
                made = [of_a_head(rng, volume, middle) for _ in SLICES]
            white = np.zeros(GRID[0], np.uint8)
            x, y, z = SEED
            white[x, y - 4 : y + 4, z - 28 : z + 32] = 110
            for k, one in zip(SLICES, made, strict=True):
                white[x - 10 + k][one] = 110
            (mri / "wm").write_bytes(cc.nifti(white, 1.0, np.uint8, GRID))
            left = []
            for command in commands:
                words = [*command, "-sdir", ".", "-a", "0", "s"]
                subprocess.run(words, cwd=folder, env=env, capture_output=True, check=True)
                left.append(np.asarray(nib.load(mri / "cc_org.mgz").dataobj) > 0)
            for k, one in zip(SLICES, made, strict=True):
                theirs, ours = (v[x - 10 + k] for v in left)
                slices += 1
                whole += bool((theirs == one).all())
                wrong += bool((theirs != ours).any())
    print(f"{slices} slices, {whole} left whole by FreeSurfer, {wrong} otherwise by larmorx")
    return int(wrong > 0)


if __name__ == "__main__":
    sys.exit(main())
