# SPDX-License-Identifier: Apache-2.0
"""``python -P picture.py [head ...]``: one picture a head, in ``oracles/inputs/surface-registration/
pictures/`` (never in git): on fsLR's inflated surface, seen from the side and from the middle, the
standard's folds; then for each registration the head's folds laid on the standard, and how much
each place's area changed. In the style of ``larmorx_validation.figures`` (docs/figures.md)."""

from __future__ import annotations

import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from common import (
    HEADS,
    WORK,
    WS,
    Locator,
    distortion,
    folder,
    fslr,
    load_head,
    read_surface,
    sample,
)
from larmorx_validation.figures import style
from matplotlib.collections import PolyCollection
from measure import correlation, target

METHODS = {"freesurfer": "FreeSurfer 8.2.0", "msm": "MSM", "gentle": "LARMORX, gentle"}
METHODS |= {"ours": "LARMORX"}


def view(ax, points, faces, values, mask, cmap, limits, side: float, grey: str) -> None:
    """The surface from the side (``side`` 1: from +x, -1: from -x), lit from the front."""
    a, b, c = (points[faces[:, k]] for k in range(3))
    normal = np.cross(b - a, c - a)
    normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
    front = normal[:, 0] * side > 0
    depth = (a + b + c)[:, 0] * side
    order = np.flatnonzero(front)[np.argsort(depth[front])]
    flat = np.stack([points[:, 1] * side, points[:, 2]], axis=1)
    v = np.where(mask[faces].all(axis=1), values[faces].mean(axis=1), np.nan)
    colour = cmap(np.clip((v - limits[0]) / (limits[1] - limits[0]), 0, 1))
    colour[np.isnan(v)] = matplotlib.colors.to_rgba(grey)
    light = 0.55 + 0.45 * np.clip(normal[:, 0] * side, 0, 1)
    colour[:, :3] *= light[:, None]
    shapes = PolyCollection(
        flat[faces[order]], facecolors=colour[order], edgecolors=colour[order], linewidths=0.2
    )
    shapes.set_rasterized(True)
    ax.add_collection(shapes)
    ax.set_xlim(flat[:, 0].min() - 2, flat[:, 0].max() + 2)
    ax.set_ylim(flat[:, 1].min() - 2, flat[:, 1].max() + 2)
    ax.set_aspect("equal")
    ax.axis("off")


def picture(head: str, hemi: str = "L") -> None:
    theme = style.LIGHT
    style.register_fonts(WS / "oracles/figures-cache")
    plt.rcParams.update(style.rc(theme))
    h = load_head(head, hemi)
    points, faces = read_surface(fslr(hemi, "very_inflated"))
    xyz, mask, reference = target(hemi)
    folds, change = style.diverging(theme), style.diverging(theme)
    names = [m for m in METHODS if (folder(head, hemi) / f"{m}.surf.gii").is_file()]
    fig = plt.figure(figsize=(style.inches(1000), style.inches(120 + 190 * (len(names) + 1))))
    fig.patch.set_facecolor(theme.paper)
    grid = fig.add_gridspec(
        len(names) + 1,
        5,
        width_ratios=[0.55, 1, 1, 1, 1],
        left=0.02,
        right=0.99,
        top=0.9,
        bottom=0.06,
    )
    outer = 1.0 if hemi == "R" else -1.0
    limits = {"folds": (-2.2, 2.2), "change": (-1.0, 1.0)}

    def words(row: int, title: str, lines: list[str]) -> None:
        ax = fig.add_subplot(grid[row, 0])
        ax.axis("off")
        ax.text(0, 0.68, title, family=style.SERIF, fontsize=style.pt(20), color=theme.ink)
        for i, t in enumerate(lines):
            ax.text(0, 0.5 - 0.15 * i, t, fontsize=style.pt(11.5), color=theme.ink2)

    def pair(row: int, column: int, values, what: str) -> None:
        for k, side in enumerate((outer, -outer)):
            ax = fig.add_subplot(grid[row, column + k])
            cmap = folds if what == "folds" else change
            view(ax, points, faces, values, mask, cmap, limits[what], side, theme.sunk)

    standard = (reference - reference[mask].mean()) / reference[mask].std()
    words(0, "The standard", ["fsLR's average folds"])
    pair(0, 1, standard, "folds")
    for row, m in enumerate(names, start=1):
        moved, own = read_surface(folder(head, hemi) / f"{m}.surf.gii")
        face, weight = Locator(moved, own).find(xyz)
        sulc = sample(h.maps["sulc"], own, face, weight)
        j, _, share = distortion(h.sphere, moved, own)
        log = np.log2(np.clip(np.abs(j), 2**-6, 2**6))
        per = np.bincount(own.ravel(), np.repeat(log * share, 3), len(moved))
        per /= np.maximum(np.bincount(own.ravel(), np.repeat(share, 3), len(moved)), 1e-12)
        area = sample(per, own, face, weight)
        lines = [f"folds agree {correlation(sulc[mask], reference[mask]):.3f}"]
        lines += [f"area changed {np.average(np.abs(log), weights=share):.3f}"]
        words(row, METHODS[m], lines)
        pair(row, 1, (sulc - sulc[mask].mean()) / sulc[mask].std(), "folds")
        pair(row, 3, area, "change")
    who = HEADS[head][2]
    side = {"L": "left", "R": "right"}[hemi]
    fig.text(
        0.02, 0.955, f"{head}, {side} hemisphere ({who})", family=style.SERIF, fontsize=style.pt(26)
    )
    top = grid[1, 1].get_position(fig).y1
    fig.text(0.19, top, "the head's folds on the standard", fontsize=style.pt(12), color=theme.ink3)
    fig.text(
        0.6, top, "how much each place's area changed", fontsize=style.pt(12), color=theme.ink3
    )
    for x, cmap, (lo, hi), text in (
        (0.19, folds, ("gyrus", "sulcus") if False else ("sulcus", "gyrus"), ""),
        (0.6, change, ("half the area", "twice the area"), ""),
    ):
        ax = fig.add_axes((x + 0.09, 0.028, 0.16, 0.012))
        ax.imshow(np.linspace(0, 1, 256)[None], aspect="auto", cmap=cmap)
        ax.axis("off")
        fig.text(x + 0.08, 0.027, lo + text, ha="right", fontsize=style.pt(11), color=theme.ink2)
        fig.text(x + 0.26, 0.027, hi, fontsize=style.pt(11), color=theme.ink2)
    out = WORK / "pictures" / f"{head}-{hemi}.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    fig.savefig(out, dpi=144, facecolor=theme.paper)
    plt.close(fig)
    print(out)


def main() -> None:
    for head in sys.argv[1:] or HEADS:
        for hemi in ("L", "R"):
            picture(head, hemi)


if __name__ == "__main__":
    main()
