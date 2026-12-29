# SPDX-License-Identifier: Apache-2.0
"""Several heads that recon-all made in a chain on its own files, beside FreeSurfer's: a line for each, from the tables of ``chain.py --out``.

    python -P heads.py <name>=<file.json> ... [--spread <name>=<file.json>]

``--spread``: a table made with ``--against``, whose second half (FreeSurfer's own runs beside each other) is the yardstick, in the last line."""

from __future__ import annotations

import argparse
import json
from pathlib import Path

import numpy as np


def of(files: dict) -> list[str]:
    """The segmentation, the surfaces, the thickness and the volumes of a head in short."""

    def one(name: str) -> dict:
        return files.get(name, {"kind": "none"})

    aseg = one("mri/aseg.mgz")
    out = [f"{100 * aseg['differ'] / aseg['voxels']:.2f}", f"{aseg['dice']['mean']:.3f}"]
    for surface in ("white", "pial.T1"):
        both = [one(f"surf/{h}.{surface}") for h in ("lh", "rh")]
        out.append(" / ".join(f"{s['mean_mm']:.3f}" for s in both))
        out.append(" / ".join(f"{s['p95_mm']:.2f}" for s in both))
    regions = [one(f"stats/{h}.aparc.stats").get("thickness") for h in ("lh", "rh")]
    out.append(" / ".join(f"{t['mean_mm']:.3f}" for t in regions))
    out.append(" / ".join(f"{t['bias_mm']:+.3f}" for t in regions))
    out.append(f"{np.mean([t['correlation'] for t in regions]):.4f}")
    out.append(f"{one('stats/aseg.stats')['volumes_median_percent']:.2f}")
    return out


COLUMNS = [
    "Head",
    "`aseg`: voxels that differ, %",
    "Dice, mean",
    "White surface, mm (left / right)",
    "95 %",
    "Outer surface, mm",
    "95 %",
    "Thickness by region, mean difference, mm",
    "bias, mm",
    "r",
    "Volumes in `aseg.stats`, median, %",
]


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("heads", nargs="+")
    p.add_argument("--spread")
    a = p.parse_args()
    print("| " + " | ".join(COLUMNS) + " |\n|" + "---|" * len(COLUMNS))
    for word in a.heads:
        name, _, file = word.partition("=")
        table = json.loads(Path(file).read_text())["ours"]
        print("| " + " | ".join([name, *of(table["files"])]) + " |")
    if a.spread:
        name, _, file = a.spread.partition("=")
        table = json.loads(Path(file).read_text())["freesurfer"]
        print("| " + " | ".join([f"**{name}**", *of(table["files"])]) + " |")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
