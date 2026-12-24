# SPDX-License-Identifier: Apache-2.0
"""The record of the anatomy's comparison: one table a participant, from the rows that
``python -m larmorx_validation prep --json FILE`` wrote (``--report FILE --out FOLDER``).

Its columns: each step alone, on fMRIPrep's own input; the whole anatomy from the raw images, as
fMRIPrep does it and with larmorprepx's defaults; and fMRIPrep against itself, where the participant
was recorded twice.
"""

from __future__ import annotations

import json
from collections.abc import Mapping, Sequence
from pathlib import Path
from typing import Any

__all__ = ["short", "write"]

ALONE, THEIRS, DEFAULT, OWN = (
    "alone",
    "chain replica reproduce",
    "chain clean-room fix",
    "between",
)
HEADERS = {
    ALONE: "Each step on fMRIPrep's input",
    THEIRS: "The chain, as fMRIPrep does it",
    DEFAULT: "The chain, larmorprepx's defaults",
    OWN: "fMRIPrep against itself",
}
#: The result each step's row stands for, in the chain's names.
NAMES = {
    "grid zooms": "voxel size",
    "grid shape": "matrix",
    "reference reference": "T1w reference",
    "first-n4 first_n4": "first bias field",
    "brain-registration head_to_template": "head to OASIS30ANTs",
}


def short(row: Mapping[str, Any]) -> str:
    """A row's measure in a few words; from the second recording in brackets."""
    if row["verdict"] == "exact":
        return "exact"
    text = _measure(row["numbers"], row["text"])
    if row.get("second_numbers"):
        text += f" [{_measure(row['second_numbers'], row['second'])}]"
    return text


def _measure(n: Mapping[str, Any], text: str) -> str:
    if "mean_mm" in n:
        text = f"{n['mean_mm']:.2f} mm (95 %: {n['p95_mm']:.2f})"
    elif n.get("dice") is not None:
        labels = n.get("dice_labels")
        text = "Dice " + (
            ", ".join(f"{v:.4f}" for v in labels.values()) if labels else f"{n['dice']:.4f}"
        )
    elif "ncc" in n:
        gap = 1 - n["ncc"]
        text = f"r = 1 - {gap:.1g}" if 0 < gap < 1e-3 else f"r = {n['ncc']:.4f}"
    return text


def _column(row: Mapping[str, Any]) -> str:
    if row["mode"] == "between":
        return OWN
    if row["step"] == "chain":
        return f"chain {row['mode']}"
    return ALONE if row["mode"] == "replica reproduce" else f"alone {row['mode']}"


def _name(row: Mapping[str, Any]) -> str:
    step, result = row["step"], row["result"]
    if step == "standard":
        return f"standard {result}"
    if step in ("chain", "brain-mask", "tissues", "normalization"):
        return "T1w reference" if result == "reference" else result
    if step == "brain":
        return result
    return NAMES.get(f"{step} {result}", result)


def write(files: Sequence[Path], folder: Path) -> Path:
    """``comparison.md`` and its numbers (``.json``) in ``folder``."""
    rows = [json.loads(line) for f in files for line in Path(f).read_text("utf-8").splitlines()]
    cells: dict[str, dict[str, dict[str, str]]] = {}
    for row in rows:
        column = _column(row)
        # the brain extraction alone: its two halves say more than the whole
        if column == ALONE and row["step"] == "brain":
            continue
        cells.setdefault(row["run"], {}).setdefault(_name(row), {})[column] = short(row)
    lines = []
    for run in sorted(cells):
        used = [c for c in HEADERS if any(c in v for v in cells[run].values())]
        lines += [f"### {run}", "", "| Result | " + " | ".join(HEADERS[c] for c in used) + " |"]
        lines.append("|---" * (len(used) + 1) + "|")
        for name, found in cells[run].items():
            lines.append(f"| {name} | " + " | ".join(found.get(c, "") for c in used) + " |")
        lines.append("")
    commits = sorted({r["larmorx"] for r in rows if r.get("larmorx")})
    text = f"larmorx {', '.join(commits)}; fMRIPrep 25.2.6's recorded runs.\n\n" + "\n".join(lines)
    folder.mkdir(parents=True, exist_ok=True)
    page = folder / "comparison.md"
    keep = [{k: v for k, v in r.items() if k != "own"} for r in rows]
    (folder / "comparison.json").write_text(json.dumps(keep, indent=0) + "\n", "utf-8")
    old = page.read_text("utf-8") if page.exists() else "<!-- tables -->\n"
    page.write_text(old.split("<!-- tables -->")[0] + "<!-- tables -->\n\n" + text, "utf-8")
    return page
