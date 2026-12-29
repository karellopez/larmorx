# SPDX-License-Identifier: Apache-2.0
"""FS-1853: ``mri_watershed -brain_atlas`` on the scanner's own file of the recorded heads, with the transform that belongs to it.

    python -P watershed_order.py <larmorx>

recon-all's ``talairach_with_skull.lta`` starts from the conformed volume. For each head it is rewritten to start from the
scanner's voxels (``orig/001.mgz``), which gives the same place in the atlas for the same point of the head; the program then has to find
the brain that it finds in the conformed volume (``orig.mgz``) with the recorded transform. Printed: how much the brains of
both calls overlap (Dice), as FreeSurfer multiplies the matrices (``reproduce``) and as larmorx does by default. The recorded
files are read only.
"""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity.freesurfer_mask import lta
from larmorx_validation.parity.freesurfer_mri_info import recorded

GCA = "average/RB_all_withskull_2020_01_02.gca"


def grid(image: nib.MGHImage) -> tuple:
    head = image.header
    rows = [tuple(float(v) for v in row) for row in head["Mdc"]]
    return (image.shape[:3], tuple(map(float, head["delta"])), rows, tuple(map(float, head["Pxyz_c"])))  # fmt: skip


def main(larmorx: str) -> None:
    home = freesurfer_env()["FREESURFER_HOME"]
    print("| Head | FreeSurfer's product | larmorx's default |\n|---|---|---|")
    for head in (h for h in recorded() if h.parent.parent.name.endswith("-classic")):
        mri = head / "mri"
        scanned, conformed = (nib.load(mri / n) for n in ("orig/001.mgz", "orig.mgz"))
        own = mri / "transforms/talairach_with_skull.lta"
        lines = own.read_text(encoding="utf-8").split("1 4 4\n")[1].splitlines()[:4]
        whole = np.array([[float(v) for v in line.split()] for line in lines])
        to_scanned = np.linalg.inv(scanned.header.get_vox2ras()) @ conformed.header.get_vox2ras()
        there = ((256,) * 3, (1.0,) * 3, ((-1.0, 0, 0), (0, 0, -1.0), (0, 1.0, 0)), (0.0, 0, 0))
        text = lta(0, [whole @ np.linalg.inv(to_scanned)], [(grid(scanned), there)])
        with tempfile.TemporaryDirectory() as folder:
            Path(folder, "t.lta").write_text(text, encoding="utf-8")

            def brain(
                volume: Path, transform: str, mode: str, at: str = folder
            ) -> np.ndarray | None:
                call = [larmorx, "--implementation", "clean-room", "--upstream-defects", mode, "freesurfer", "mri_watershed"]  # fmt: skip
                call += ["-brain_atlas", f"{home}/{GCA}", transform, str(volume), "o.mgz"]
                env = {**os.environ, "FREESURFER_HOME": home}
                if subprocess.run(call, cwd=at, env=env, capture_output=True).returncode:
                    return None
                return np.asarray(nib.load(Path(at, "o.mgz")).dataobj) > 0

            truth = brain(mri / "orig.mgz", str(own), "fix")
            if truth is None:
                print(f"| {head.parent.parent.name} | no brain in orig.mgz | |", flush=True)
                continue
            cells = []
            for mode in ("reproduce", "fix"):
                found = brain(mri / "orig/001.mgz", "t.lta", mode)
                if found is None:
                    cells.append(0.0)
                    continue
                if found.shape != truth.shape:
                    # (the result is the scanner's own volume, masked: brought to the conformed grid)
                    at = np.indices(truth.shape).reshape(3, -1)
                    x, y, z = np.rint(to_scanned[:3, :3] @ at + to_scanned[:3, 3:]).astype(int)
                    inside = (x >= 0) & (y >= 0) & (z >= 0) & (x < found.shape[0]) & (y < found.shape[1]) & (z < found.shape[2])  # fmt: skip
                    moved = np.zeros(truth.size, bool)
                    moved[inside] = found[x[inside], y[inside], z[inside]]
                    found = moved.reshape(truth.shape)
                cells.append(2 * (found & truth).sum() / (found.sum() + truth.sum()))
            print(f"| {head.parent.parent.name} | {cells[0]:.4f} | {cells[1]:.4f} |", flush=True)


if __name__ == "__main__":
    main(str(Path(sys.argv[1]).resolve()))
