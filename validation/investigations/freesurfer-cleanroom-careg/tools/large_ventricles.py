# SPDX-License-Identifier: Apache-2.0
"""What `-bigventricles` does to a recorded head with large ventricles: recon-all's whole registration without it, with
it as FreeSurfer makes it (`reproduce`: its histograms of a whole-numbered head stay empty, FS-20, and the ventricles are
not grown) and by default (grown), labelled by larmorx's `mri_ca_label`.

    python -P large_ventricles.py --candidate <program> --labeller <mri_ca_label> --work <folder> [--head ds002422-sub-02]

Judged by the image (the dark voxels joined to the ventricles) and against the recorded `aseg.presurf.mgz`, which was
made without the option.
"""

from __future__ import annotations

import argparse
import shlex
import shutil
import subprocess
from pathlib import Path

import numpy as np
from larmorx_validation.parity import freesurfer_mri_ca_register as suite
from scipy import ndimage

tool = suite._compare()
VENTRICLES = (4, 43, 5, 44)
NAMES = {"lateral ventricles": (4, 43), "horns": (5, 44), "caudates": (11, 50), "thalami": (10, 49), "hippocampi": (17, 53)}  # fmt: skip
WITH = ["-bigventricles", "-smoothness", "0.5"]


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--labeller", required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--head", default="ds002422-sub-02")
    args = ap.parse_args()
    mri = tool.subject_mri(args.head)
    image, known = (tool.read_mgz(mri / n)[0] for n in ("norm.mgz", "aseg.presurf.mgz"))
    held = np.isin(known, VENTRICLES)
    core = ndimage.binary_erosion(held, iterations=2)
    middle = (np.median(image[core]) + np.median(image[np.isin(known, (2, 41))])) / 2
    dark = ndimage.binary_dilation(held, iterations=4) & (image < middle) & (image > 0)
    pieces, _ = ndimage.label(dark)
    dark = pieces == np.argmax(np.bincount(pieces[core])[1:]) + 1

    def tell(name: str, v: np.ndarray) -> None:
        w = np.isin(v, VENTRICLES)
        dice = lambda a, b: 2 * (a & b).sum() / (a.sum() + b.sum())  # noqa: E731
        same = ", ".join(
            f"{n} {dice(np.isin(v, k), np.isin(known, k)):.3f}" for n, k in NAMES.items()
        )
        print(f"{name}: {w.sum()} voxels, {100 * (w & (image >= middle)).sum() / w.sum():.1f} % of them bright; "
              f"{100 * (dark & ~w).sum() / dark.sum():.1f} % of the dark ones lacking, dice with them {dice(w, dark):.3f}; "
              f"with the recorded labels: {same}", flush=True)  # fmt: skip

    tell("the recorded labels", known)
    for name, extra, mode in (("without", [], "fix"), ("as FreeSurfer's", WITH, "reproduce"), ("by default", WITH, "fix")):  # fmt: skip
        d = args.work / name.replace(" ", "-").replace("'", "") / "mri"
        shutil.rmtree(d.parent, ignore_errors=True)
        (d / "transforms").mkdir(parents=True)
        for f in ("norm.mgz", "brainmask.mgz", "transforms/talairach.lta"):
            shutil.copyfile(mri / f, d / f)
        env = tool.official_env(4, d.parent) | {"PATH": "/usr/bin:/bin"}
        given = [a for a in tool.fill(tool.ARGS) if not (extra and a == "-nobigventricles")]
        for words in ([*shlex.split(args.candidate), "--upstream-defects", mode, *extra, *given],
                      [*shlex.split(args.labeller), *tool.fill(tool.LABEL_ARGS)]):  # fmt: skip
            subprocess.run(words, cwd=d, env=env, capture_output=True, check=True)
        tell(name, tool.read_mgz(d / "aseg.auto_noCCseg.mgz")[0])


if __name__ == "__main__":
    main()
