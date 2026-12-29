# SPDX-License-Identifier: Apache-2.0
"""What `-bigventricles` does to the labels of a head: recon-all's whole registration without it, with it as FreeSurfer makes
it (`reproduce`: its histograms of a whole-numbered head stay empty, FS-20, and the ventricles are not grown) and by
default (grown), labelled by larmorx's `mri_ca_label`.

    python -P large_ventricles.py --candidate <program> --labeller <mri_ca_label> --work <folder> [--runs 3] <head> ...

A head is a recorded one (``ds002422-sub-02``) or a folder with ``norm.mgz``, ``brainmask.mgz`` and
``transforms/talairach.lta``. ``--runs``: so many runs with the option, each with another number of the affine changed in its
seventh digit. Judged by the image: the dark voxels joined to the ventricles that the labels lack, and their dice; and by the other structures' dice with
the labels made without the option.
"""

from __future__ import annotations

import argparse
import os
import shlex
import shutil
import subprocess
from pathlib import Path

import numpy as np
from larmorx_validation.parity import freesurfer_mri_ca_register as suite
from scipy import ndimage

tool = suite._compare()
VENTRICLES = (4, 43, 5, 44)
OTHERS = (2, 41, 3, 42, 10, 49, 11, 50, 12, 51, 17, 53, 16, 8, 47)
WITH = ["-bigventricles", "-smoothness", "0.5"]


def nudge(path: Path, k: int) -> None:
    """The ``k``-th number of the affine's first row, its seventh digit raised by one."""
    rows = path.read_text().split("\n")
    r = next(j for j, s in enumerate(rows) if s.startswith("1 4 4")) + 1
    values = rows[r].split()
    number, power = values[k].split("e")
    values[k] = f"{number[:7]}{(int(number[7]) + 1) % 10}{number[8:]}e{power}"
    rows[r] = " ".join(values)
    path.write_text("\n".join(rows))


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("heads", nargs="+")
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--labeller", required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--runs", type=int, default=3)
    args = ap.parse_args()

    def labels(mri: Path, name: str, options: list[str], mode: str, k: int) -> np.ndarray:
        folder = args.work / name
        shutil.rmtree(folder, ignore_errors=True)
        (folder / "transforms").mkdir(parents=True)
        for file in ("brainmask.mgz", "norm.mgz", "transforms/talairach.lta"):
            shutil.copyfile(mri / file, folder / file)
        if k:
            nudge(folder / "transforms/talairach.lta", k)
        env = tool.official_env(4, folder) | {"PATH": os.environ["PATH"]}
        usual = [a for a in tool.fill(tool.ARGS) if not options or a != "-nobigventricles"]
        for call in (
            [*shlex.split(args.candidate), "--upstream-defects", mode, *options, *usual],
            [*shlex.split(args.labeller), *tool.fill(tool.LABEL_ARGS)],
        ):
            subprocess.run(call, cwd=folder, env=env, check=True, capture_output=True)
        return tool.read_mgz(folder / "aseg.auto_noCCseg.mgz")[0]

    for head in args.heads:
        mri = Path(head) if Path(head).is_dir() else tool.subject_mri(head)
        name = Path(head).name
        image = tool.read_mgz(mri / "norm.mgz")[0].astype(float)
        plain = labels(mri, f"{name}-without", [], "fix", 0)
        held = np.isin(plain, VENTRICLES)
        core = ndimage.binary_erosion(held, iterations=2 if held.sum() > 40000 else 1)
        fluid, white = np.median(image[core]), np.median(image[np.isin(plain, (2, 41))])
        limit = (fluid + white) / 2
        dark = ndimage.binary_dilation(held, iterations=4) & (image < limit) & (image > 0)
        pieces, _ = ndimage.label(dark)
        dark = pieces == np.argmax(np.bincount(pieces[core])[1:]) + 1
        print(f"{name}: ventricles {int(held.sum())} voxels, dark ones joined to them {int(dark.sum())}")  # fmt: skip

        def judged(v: np.ndarray, dark=dark, plain=plain) -> tuple[float, float, float]:
            w = np.isin(v, VENTRICLES)
            others = [2 * ((v == k) & (plain == k)).sum() / max(1, (v == k).sum() + (plain == k).sum()) for k in OTHERS]  # fmt: skip
            return 100 * (dark & ~w).sum() / dark.sum(), 2 * (dark & w).sum() / (dark.sum() + w.sum()), float(np.mean(others))  # fmt: skip

        runs = {"without": [judged(plain)]}
        for what, mode in (("as FreeSurfer", "reproduce"), ("default", "fix")):
            runs[what] = [judged(labels(mri, f"{name}-{mode}-{k}", WITH, mode, k)) for k in range(args.runs)]  # fmt: skip
        for what, r in runs.items():
            a = np.array(r)
            print(f"  {what:14} lack {a[:, 0].mean():5.2f} % ({', '.join(f'{x:.2f}' for x in a[:, 0])}), dice with the dark {a[:, 1].mean():.4f}, the other structures {a[:, 2].mean():.4f}")  # fmt: skip


if __name__ == "__main__":
    main()
