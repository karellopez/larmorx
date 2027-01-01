# SPDX-License-Identifier: Apache-2.0
"""Several heads that recon-all made in a chain on its own files, beside FreeSurfer's: a line for each, from the tables of ``chain.py --out``.

    python -P heads.py <name>=<file.json> ... [--spread <name>=<file.json>] [--own <name>=<file.json> ...] [--reproduce <name>=<file.json> ...] [--json heads.json --about <key>=<words> ...]

``--spread``: a table made with ``--against``, whose second half (FreeSurfer's own runs beside each other) is the yardstick, in the last line.
``--own``: larmorx's run on an image with a hundredth of its voxels moved (``moved.py``) beside its run on the image itself. ``--reproduce``: runs with ``--upstream-defects reproduce``, which files
hold FreeSurfer's numbers. ``--json``: the same numbers
for the evidence page of recon-all; ``--about``: words that it keeps (``date``, ``commit``, ...)."""

from __future__ import annotations

import argparse
import json
from pathlib import Path

import numpy as np


def numbers(files: dict) -> dict:
    """The segmentation, the surfaces, the thickness and the volumes of a head as numbers (left and right where there are two)."""

    def one(name: str) -> dict:
        return files.get(name, {"kind": "none"})

    aseg = one("mri/aseg.mgz")
    out = {"aseg": 100 * aseg["differ"] / aseg["voxels"], "dice": aseg["dice"]["mean"]}
    for name, surface in (("white", "white"), ("outer", "pial.T1")):
        both = [one(f"surf/{h}.{surface}") for h in ("lh", "rh")]
        out[name] = [s["mean_mm"] for s in both]
        out[f"{name}95"] = [s["p95_mm"] for s in both]
    regions = [one(f"stats/{h}.aparc.stats")["thickness"] for h in ("lh", "rh")]
    out["thickness"] = [t["mean_mm"] for t in regions]
    out["bias"] = [t["bias_mm"] for t in regions]
    out["r"] = float(np.mean([t["correlation"] for t in regions]))
    out["volumes"] = one("stats/aseg.stats")["volumes_median_percent"]
    return out


def alike(c: dict) -> bool:
    """Whether a file of both runs holds the same numbers (``chain.py``'s answer for it)."""
    kind = c["kind"]
    if kind == "surface":
        return c["mesh"] == "the same" and c["largest_mm"] == 0
    if kind == "label":
        return c["common"] == c["vertices"][0] == c["vertices"][1]
    if kind == "table":
        return not c["differ"] and not c["only_one"]
    return c.get("differ") == 0


def same(files: dict) -> dict:
    """How many files of a run hold the same numbers, and in which tables how many values do not."""
    other = {k: c for k, c in files.items() if not alike(c)}
    tables = {k: [c["differ"], c["values"]] for k, c in other.items() if c["kind"] == "table"}
    every = sum(c["kind"] == "table" for c in files.values())
    return {
        "files": len(files),
        "stats": every,
        "tables": tables,
        "others": sorted(set(other) - set(tables)),
    }


def of(files: dict) -> list[str]:
    """The same in short, a cell each."""
    n = numbers(files)

    def two(key: str, form: str) -> str:
        return " / ".join(format(v, form) for v in n[key])

    return [
        f"{n['aseg']:.2f}", f"{n['dice']:.3f}", two("white", ".3f"), two("white95", ".2f"), two("outer", ".3f"), two("outer95", ".2f"),
        two("thickness", ".3f"), two("bias", "+.3f"), f"{n['r']:.4f}", f"{n['volumes']:.2f}",
    ]  # fmt: skip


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
    p.add_argument("--own", nargs="*", default=[])
    p.add_argument("--reproduce", nargs="*", default=[])
    p.add_argument("--json", type=Path)
    p.add_argument("--about", nargs="*", default=[])
    a = p.parse_args()
    print("| " + " | ".join(COLUMNS) + " |\n|" + "---|" * len(COLUMNS))
    kept: dict = {"about": dict(w.split("=", 1) for w in a.about), "heads": {}, "own": {}}

    def line(word: str, half: str, form: str) -> tuple[str, dict]:
        name, _, file = word.partition("=")
        files = json.loads(Path(file).read_text())[half]["files"]
        print("| " + " | ".join([form.format(name), *of(files)]) + " |")
        return name, {"numbers": numbers(files)}

    for word in a.heads:
        name, row = line(word, "ours", "{}")
        kept["heads"][name] = row
    if a.spread:
        _, kept["freesurfer"] = line(a.spread, "freesurfer", "**{}**")
    for word in a.own:
        name, row = line(word, "ours", "larmorx against itself, {}")
        kept["own"][name] = row
    for word in a.reproduce:
        name, _, file = word.partition("=")
        kept.setdefault("reproduce", {})[name] = said = same(json.loads(Path(file).read_text())["ours"]["files"])  # fmt: skip
        print(
            f"{name}, reproduce: {said['files']} files compared, other numbers in {said['others'] or 'none'}, in the tables {said['tables']}"
        )
    if a.json:
        a.json.write_text(json.dumps(kept, indent=1) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
