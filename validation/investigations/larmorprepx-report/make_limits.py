# SPDX-License-Identifier: Apache-2.0
"""The report's file of limits (``larmorprepx/data/report_limits.json``) from the numbers of :mod:`measure_runs`.

    make_limits.py MEASURED.jsonl OUT.json [--table]

A limit is written here by hand, beside what it was read from: ``--table`` prints, for each, the good results' range, the wrong ones', and how many
of either lie on the wrong side of it.
"""

from __future__ import annotations

import argparse
import json
from collections.abc import Callable
from pathlib import Path
from typing import Any

import numpy as np

#: Who the participants are, where it matters for a number.
PEOPLE = {
    "ds000228-sub-pixar008": "a child of 3.5 years", "ds000256-sub-CTS203": "a child", "ds004884-sub-M2079": "a stroke", "ds005003-sub-RS001": "a glioma",
    "ds004173-sub-603309": "strong motion in the T1w", "ds002422-sub-02": "1.5 tesla, large ventricles",
}  # fmt: skip
#: Second recordings of a participant, with a field map the first had not, or with FreeSurfer: they count for the limits, and are not shown twice.
SECOND = ("-syn", "-epi", "-direct", "-pepolar", "-surfaces")

MEASURES: dict[str, dict[str, Any]] = {
    "mask_dice": {
        "title": "Brain mask", "what": "Overlap of the brain mask with the template's, once the T1w lies on the template (Dice: 1 is the same mask)", "unit": "", "digits": 3, "better": "higher", "limit": 0.978,
        "good": "It fits the template's brain as closely as in the recorded heads.", "look": "It fits the template's brain less than in any recorded head. Look whether the mask leaves out brain or takes in skull.",
    },
    "contrast": {
        "title": "Grey and white matter told apart", "what": "Distance of the two tissues' brightness in the T1w, in units of their spread", "unit": "", "digits": 1, "better": "higher",
    },
    "template_shift": {
        "title": "Place on the template", "what": "How far a part of the brain would have to move to fit the template best (the median over the brain)", "unit": "mm", "digits": 2, "better": "lower", "limit": 1.8,
        "good": "Half of the brain or more lies nearer than this to its best place on the template.", "look": "Half of the brain would fit the template better further away than in any recorded head. Look at the map of the misfit.",
    },
    "template_worst": {
        "title": "Its worst parts", "what": "The same for the twentieth of the brain that lies furthest from its best place", "unit": "mm", "digits": 1, "better": "lower",
    },
    "thickness": {"title": "Thickness of the cortex", "what": "Mean over the cortex, both halves", "unit": "mm", "digits": 2, "better": "higher"},
    "holes": {
        "title": "Holes mended in the surfaces", "what": "Handles and holes in the first surfaces, which FreeSurfer mended (fewer: a cleaner T1w)", "unit": "", "digits": 0, "better": "lower",
    },
    "place": {
        "title": "Place on the T1w", "what": "How far the run lies from the place nearby where the border of grey and white matter is seen best in it", "unit": "mm", "digits": 2, "better": "lower", "limit": 1.3,
        "good": "No clearly better place lies nearby.", "look": "The border of grey and white matter is seen better at another place nearby. Look at the run on the T1w.",
    },
    "coverage": {"title": "Brain covered", "what": "Part of the T1w's brain that lies inside the run's brain mask", "unit": "%", "scale": 100, "digits": 0, "better": "higher"},
    "correction": {
        "title": "Gain by the correction", "what": "How much more clearly the border of grey and white matter is seen after the correction of the distortion, where it moved the tissue by more than 2 mm (above 0: more clearly than before; below 0: less, so look at the images before and after)", "unit": "", "digits": 2, "better": "higher",
    },
    "motion": {"title": "Motion between volumes", "what": "Mean framewise displacement", "unit": "mm", "digits": 2, "better": "lower"},
    "steadiness": {"title": "Steadiness", "what": "The signal over its noise in time (tSNR), median of the grey matter", "unit": "", "digits": 0, "better": "higher"},
}  # fmt: skip


def first(row: dict[str, Any]) -> bool:
    return not row["recording"].endswith(SECOND)


def name(row: dict[str, Any]) -> str:
    who = row["recording"].split("-noreconall")[0].removesuffix("-surfaces")
    return who if row["of"] == "anatomy" else f"{who} {row['of']}"


VALUES: dict[str, Callable[[dict[str, Any]], float | None]] = {
    "mask_dice": lambda r: r["template"]["mask_dice"],
    "contrast": lambda r: r.get("contrast"),
    "template_shift": lambda r: r["template"]["median"],
    "template_worst": lambda r: r["template"]["p95"],
    "place": lambda r: r["place"]["distance"],
    "coverage": lambda r: r["coverage"]["in_mask"],
    "correction": lambda r: r.get("correction", {}).get("gain"),
    "motion": lambda r: r.get("motion", {}).get("fd_mean"),
    "steadiness": lambda r: r.get("tsnr", {}).get("grey"),
}  # fmt: skip


def wrong(key: str, rows: list[dict[str, Any]]) -> dict[str, list[float]]:
    """The number after each kind of deliberate error."""
    out: dict[str, list[float]] = {}
    for r in rows:
        made = r.get("wrong")
        if key == "place" and isinstance(made, list):
            for size, _, _, found in made:
                out.setdefault(f"moved {size:.0f} mm", []).append(found)
        elif key in ("mask_dice", "template_shift") and isinstance(made, dict):
            for kind, v in made.items():
                field = {"mask_dice": "mask_dice", "template_shift": "median"}[key]
                if field in v and (key == "template_shift" or kind.startswith("mask")):
                    out.setdefault(kind.split(" along")[0], []).append(v[field])
    return out


def apart(key: str, rows: list[dict[str, Any]], cortex: list[dict[str, Any]]) -> dict[str, Any] | None:  # fmt: skip
    """How far the number moves between fMRIPrep's recordings of one head, whose images and options are the same and whose threads differ: the heads that
    were recorded more than once, and the largest range and the median one of them."""
    of: dict[str, list[float]] = {}
    if key in ("thickness", "holes"):
        for r in cortex:
            of.setdefault(r["recording"].split("-anat-")[0], []).append(float(r[key]))
    elif key in ("mask_dice", "contrast", "template_shift", "template_worst"):
        for r in rows:
            if (
                r["of"] == "anatomy"
                and not r["recording"].endswith("-surfaces")
                and (v := VALUES[key](r)) is not None
            ):
                of.setdefault(r["recording"].split("-noreconall")[0].split("-anat-")[0], []).append(v)  # fmt: skip
    ranges = [max(v) - min(v) for v in of.values() if len(v) > 1]
    if not ranges:
        return None
    count = sum(len(v) for v in of.values() if len(v) > 1)
    return {"heads": len(ranges), "recordings": count, "most": round(max(ranges), 5), "median": round(float(np.median(ranges)), 5)}  # fmt: skip


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("measured", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument(
        "--surfaces",
        type=Path,
        help="lines of the recordings with surfaces: {recording, thickness, holes}",
    )
    p.add_argument(
        "--again",
        type=Path,
        help="lines of further recordings of the same heads (fmriprep-25.2.6-yardstick's of the anatomy)",
    )
    p.add_argument(
        "--again-surfaces",
        type=Path,
        help="lines of further reconstructions of the same heads, as --surfaces",
    )
    p.add_argument("--table", action="store_true")
    a = p.parse_args()
    rows = [json.loads(line) for line in a.measured.read_text("utf-8").splitlines()]
    cortex = [json.loads(line) for line in a.surfaces.read_text("utf-8").splitlines()] if a.surfaces else []  # fmt: skip
    more = [json.loads(line) for line in a.again.read_text("utf-8").splitlines()] if a.again else []
    twice = [json.loads(line) for line in a.again_surfaces.read_text("utf-8").splitlines()] if a.again_surfaces else []  # fmt: skip
    measures = {}
    for key, about in MEASURES.items():
        if key in ("thickness", "holes"):
            values = [[r["recording"], round(float(r[key]), 4)] for r in cortex]
        else:
            kind = [r for r in rows if (r["of"] == "anatomy") == (key in ("mask_dice", "contrast", "template_shift", "template_worst"))]  # fmt: skip
            use = [
                r
                for r in kind
                if first(r) or (key == "correction" and not r["recording"].endswith("-surfaces"))
            ]
            values = [[name(r), round(v, 4)] for r in use if (v := VALUES[key](r)) is not None]
        entry = {**about, "values": sorted(values, key=lambda v: v[1])}
        if (limit := about.get("limit")) is not None:
            bad = wrong(key, rows)
            sign = 1 if about["better"] == "higher" else -1
            every = [v for r in rows if key in VALUES and (r["of"] == "anatomy") == (key != "place") and (v := VALUES[key](r)) is not None]  # fmt: skip
            entry["found"] = {
                "good": {"count": len(every), "low": round(min(every), 4), "high": round(max(every), 4), "beyond": sum(sign * v < sign * limit for v in every)},
                "wrong": {k: {"count": len(v), "low": round(min(v), 4), "high": round(max(v), 4), "beyond": sum(sign * x < sign * limit for x in v)} for k, v in bad.items()},
            }  # fmt: skip
            if a.table:
                print(f"{key}: limit {limit}")
                print(f"  good: {entry['found']['good']}")
                for k, v in entry["found"]["wrong"].items():
                    print(f"  {k}: {v}  median {np.median(bad[k]):.3f}")
        found = apart(key, rows + more, cortex + twice)
        if found:
            entry["again"] = found
            if a.table:
                print(f"{key}: two recordings of one head: {found}")
        measures[key] = entry
    made = {
        "about": "Each number of larmorprepx's report in fMRIPrep 25.2.6's recorded runs of public data, and the limits that were measured. Made by validation/investigations/larmorprepx-report/make_limits.py; how: docs/larmorprepx/report.md.",
        "people": PEOPLE,
        "measures": measures,
    }  # fmt: skip
    a.out.write_text(json.dumps(made, indent=1, ensure_ascii=False) + "\n", "utf-8", newline="\n")


if __name__ == "__main__":
    main()
