# SPDX-License-Identifier: Apache-2.0
"""Were the recorded runs right, that the report's limits take for right? Every one of them on a sheet, to be looked at.

    sheet.py WORKSPACE OUT_FOLDER

``runs-N.png``: each functional run's reference image cut along the T1w's planes, with the border of the T1w's white matter on it. ``heads.png``: each head on the
template, with the border of the template's brain and of its white matter.
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

from larmorx.pipelines.larmorprepx.report import grids
from larmorx.pipelines.larmorprepx.report.folder import Folder, participants

SECOND = ("-syn", "-epi", "-direct", "-pepolar")


def cut(image: grids.Grid, way: np.ndarray | None, centre: np.ndarray, plane: int) -> np.ndarray:
    """190 x 190 mm of a plane through ``centre``, one value a mm (rows from top to bottom)."""
    a, b = [(0, 1), (0, 2), (1, 2)][plane]
    s = np.arange(-95, 95.0)
    points = np.tile(centre, (190 * 190, 1))
    points[:, a] += np.tile(s, 190)
    points[:, b] -= np.repeat(s, 190)
    return grids.sample(image, points, way).reshape(190, 190)


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("workspace", type=Path)
    p.add_argument("out", type=Path)
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    root = a.workspace / "oracles/fmriprep-25.2.6"
    base = Path(os.environ["TEMPLATEFLOW_HOME"]) / "tpl-MNI152NLin2009cAsym"
    brain = grids.load(base / "tpl-MNI152NLin2009cAsym_res-02_desc-brain_mask.nii.gz")
    head = grids.load(base / "tpl-MNI152NLin2009cAsym_res-02_T1w.nii.gz")
    runs, heads = [], []
    for name in sorted(q.name for q in root.iterdir() if (q / "out").is_dir()):
        if name.endswith(SECOND):
            continue
        folder = Folder.read(root / name / "out", participants(root / name / "out")[0])
        white = grids.load(folder.anat("probseg", label="WM").path)  # type: ignore[union-attr]
        centre = grids.centres(white.data.shape, white.affine, white.data > 0.5).mean(axis=0)  # fmt: skip
        centre += np.array([6.0, 0, 4])
        _, which = folder.standard()[0]
        own = grids.load(folder.anat("T1w", desc="preproc", **which).path)  # type: ignore[union-attr]
        at = np.array([6.0, -20, 12])
        heads.append((name, [(cut(own, None, at, k), cut(brain, None, at, k), cut(head, None, at, k)) for k in range(3)]))  # fmt: skip
        for run in folder.runs():
            image = grids.load(run.find("boldref", desc="coreg").path)  # type: ignore[union-attr]
            way = grids.itk_affine(run.find("xfm", from_="boldref", to="T1w", ending=".txt").path)  # type: ignore[union-attr]
            runs.append((f"{name.split('-noreconall')[0]} {run.name}", [(cut(image, way, centre, k), cut(white, None, centre, k)) for k in range(3)]))  # fmt: skip
    for sheet in range(0, len(runs), 9):
        part = runs[sheet : sheet + 9]
        figure, axes = plt.subplots(3, 9, figsize=(27, 9.4), facecolor="black")
        for i, (name, cuts) in enumerate(part):
            for k, (image, white_cut) in enumerate(cuts):
                ax = axes[i // 3, 3 * (i % 3) + k]
                ax.imshow(image, cmap="gray", vmax=np.percentile(image[image > 0], 99))
                ax.contour(white_cut, [0.5], colors="#2fb4ff", linewidths=0.8)
                if not k:
                    ax.set_title(name, color="white", fontsize=9, loc="left")
        for ax in axes.ravel():
            ax.axis("off")
        figure.subplots_adjust(0, 0, 1, 0.97, 0.01, 0.06)
        figure.savefig(a.out / f"runs-{sheet // 9 + 1}.png", dpi=60)
        plt.close(figure)
    figure, axes = plt.subplots(3, 18, figsize=(36, 6.8), facecolor="black")
    for i, (name, cuts) in enumerate(heads):
        for k, (image, mask, template) in enumerate(cuts):
            ax = axes[k, i]
            ax.imshow(image, cmap="gray", vmax=np.percentile(image[image > 0], 99.5))
            ax.contour(mask, [0.5], colors="#ffe14d", linewidths=0.7)
            top = np.percentile(template[mask > 0.5], 99)
            ax.contour(
                np.where(mask > 0.5, template, 0), [0.5 * top], colors="#ff6b1a", linewidths=0.5
            )
            if not k:
                ax.set_title(name.split("-noreconall")[0], color="white", fontsize=8)
    for ax in axes.ravel():
        ax.axis("off")
    figure.subplots_adjust(0, 0, 1, 0.96, 0.01, 0.01)
    figure.savefig(a.out / "heads.png", dpi=60)


if __name__ == "__main__":
    main()
