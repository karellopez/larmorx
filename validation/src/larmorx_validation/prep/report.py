# SPDX-License-Identifier: Apache-2.0
"""The comparison's record: a table over every run for the anatomy and for the functional runs, and one
a participant, from the rows that ``python -m larmorx_validation prep --json FILE`` wrote
(``--report FILE --out FOLDER``).

A participant's columns: each step alone, on fMRIPrep's own input; the whole anatomy from the raw images, as
fMRIPrep does it and with larmorprepx's defaults; and fMRIPrep against itself, where the participant
was recorded twice.
"""

from __future__ import annotations

import json
from collections.abc import Mapping, Sequence
from pathlib import Path
from typing import Any

__all__ = ["short", "write"]

ALONE, ALONE_DEFAULT, THEIRS, DEFAULT, OWN = (
    "alone",
    "alone clean-room fix",
    "chain replica reproduce",
    "chain clean-room fix",
    "between",
)
HEADERS = {
    ALONE: "Each step on fMRIPrep's input",
    ALONE_DEFAULT: "The same, larmorprepx's defaults",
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
    if "columns" in n:
        return f"{n['worst'].replace('_', ' ')} r = {n['ncc']:.4f}"
    if "mean_mm" in n:
        text = f"{n['mean_mm']:.2f} mm (95 %: {n['p95_mm']:.2f})"
    elif n.get("dice") is not None and len(n.get("dice_labels") or ()) <= 4:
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


def _worse(row: Mapping[str, Any]) -> float:
    from larmorx_validation.prep import _gap

    return 0.0 if row["verdict"] == "exact" else _gap(row["numbers"]) if row["numbers"] else 9.0


def _summary(rows: Sequence[Mapping[str, Any]]) -> list[str]:
    """One table over every run: each step on fMRIPrep's input, how many are exact, the furthest."""
    found: dict[str, dict[str, Mapping[str, Any]]] = {}
    for row in rows:
        if _column(row) == ALONE and row["step"] != "brain":
            name = _name(row)
            name = name.rstrip("0123456789") if row["step"] in ("conform", "average") else name
            found.setdefault(name, {})[f"{row['run']} {row['result']}"] = row
    title = "### Every recorded run, each step of the anatomy on fMRIPrep's input"
    return [title, "", *_furthest(found), ""] if found else []


def _furthest(found: Mapping[str, Mapping[str, Mapping[str, Any]]]) -> list[str]:
    lines = ["| Result | Compared | Exact | The furthest |", "|---|---:|---:|---|"]
    for name, at in found.items():
        exact = sum(r["verdict"] == "exact" for r in at.values())
        worst = max(at.values(), key=_worse)
        run = (
            f"{worst['run']} {worst['result'].split(': ')[0]}"
            if ": " in worst["result"]
            else worst["run"]
        )
        text = "" if exact == len(at) else f"{short(worst)} ({run})"
        lines.append(f"| {name} | {len(at)} | {exact} | {text} |")
    return lines


def _ways(rows: Sequence[Mapping[str, Any]]) -> list[str]:
    """The normalisation of every participant whose chain was run: mm from fMRIPrep's transform (mean),
    beside the distance between fMRIPrep's two recordings."""
    columns = {OWN: "", ALONE: "", THEIRS: "", DEFAULT: ""}
    found: dict[str, dict[str, str]] = {}
    for row in rows:
        if row["result"] == "from_template" and (column := _column(row)) in columns:
            text = f"{row['numbers']['mean_mm']:.2f}"
            if row.get("second_numbers") and column in (THEIRS, DEFAULT):
                text += f" [{row['second_numbers']['mean_mm']:.2f}]"
            found.setdefault(row["run"], {})[column] = text
            if row.get("own_numbers"):
                found[row["run"]].setdefault(OWN, f"{row['own_numbers']['mean_mm']:.2f}")
    chains = {k: v for k, v in found.items() if {THEIRS, DEFAULT} & set(v)}
    if not chains:
        return []
    lines = ["### The normalisation of every participant, mm from fMRIPrep's", ""]
    lines += [
        "| Participant | " + " | ".join(HEADERS[c] for c in columns) + " |",
        "|---|" + "---:|" * 4,
    ]
    for run in sorted(chains):
        lines.append(f"| {run} | " + " | ".join(chains[run].get(c, "") for c in columns) + " |")
    return [*lines, ""]


def _functional(rows: Sequence[Mapping[str, Any]]) -> list[str]:
    """The functional runs, once as fMRIPrep does it and once with larmorprepx's defaults: every run
    of every participant in one line a result, and the ones that are not exact by name."""
    titles = {
        (False, "replica reproduce"): "### The functional runs, each step on fMRIPrep's input",
        (False, "clean-room fix"): "### The same, larmorprepx's defaults",
        (
            True,
            "replica reproduce",
        ): "### The functional runs, the chain from the raw run to its files",
        (True, "clean-room fix"): "### The same chain, larmorprepx's defaults",
        (
            False,
            "between",
        ): "### The functional runs, fMRIPrep against itself (its second recordings)",
    }
    lines: list[str] = []
    for (chain, mode), title in titles.items():
        found: dict[str, dict[str, Mapping[str, Any]]] = {}
        for row in rows:
            same = row["mode"] == mode and (row["step"] == "bold-chain") == chain
            if same:
                name = row["result"].split(": ")[-1].split(", echo")[0]
                found.setdefault(name, {})[f"{row['run']} {row['result']}"] = row
        if not found:
            continue
        lines += [title, "", *_furthest(found), ""]
        if mode == "replica reproduce" and not chain:
            lines += ["Not exact:", "", "| Run | Result | How far |", "|---|---|---|"]
            for at in found.values():
                for r in at.values():
                    if r["verdict"] != "exact":
                        bold, name = r["result"].split(": ")
                        lines.append(f"| {r['run']} {bold} | {name} | {short(r)} |")
            lines.append("")
    return lines


#: The results whose spread is shown, their unit, and how many decimals.
SPREAD = {
    "from_template": ("the template's way to the T1w (mm, mean)", 1, 2),
    "to_template": ("the T1w's way to the template (mm, mean)", 1, 2),
    "mask": ("brain mask (1 - Dice, in 0.001)", 1e3, 2),
    "segmentation": ("tissues, the worst of three (1 - Dice, in 0.001)", 1e3, 1),
    "standard segmentation": ("tissues in the template's space, the same", 1e3, 0),
    "t1w": ("bias-corrected T1w (1 - r, in 0.00001)", 1e5, 1),
}


def _spread(rows: Sequence[Mapping[str, Any]]) -> list[str]:
    """fMRIPrep's anatomy against itself when only its threads change, and larmorprepx's chains beside that
    (the rows ``thread_spread.py`` wrote)."""
    if not rows:
        return []
    found = {(r["result"], r["participant"]): r for r in rows}
    lines = [
        "### fMRIPrep's anatomy against itself over its threads, and larmorprepx's chains", "",
        "Each participant recorded four or five times with the same images and seed (one program on 8, 6 or 4, 2 and 1 "
        "threads). *Between any two*: the nearest and the furthest pair. *The furthest one*: the recording that lies "
        "furthest from the others, its mean distance to them. *Chain*: larmorprepx's mean distance to all of them; bold when it "
        "is larger than the furthest recording's.", "",
        "| Result | Participant | Between any two | The furthest one | Chain, as fMRIPrep does it | Chain, defaults |",
        "|---|---|---|---:|---:|---:|",
    ]  # fmt: skip
    for result, (title, scale, digits) in SPREAD.items():
        for (name, participant), r in sorted(found.items()):
            if name != result:
                continue
            cells = [f"{v * scale:.{digits}f}" for v in (r["least"], r["most"], r["furthest"])]
            chains = []
            for c in ("reproduce", "default"):
                made = r["chains"][c]
                text = f"{made['mean'] * scale:.{digits}f}"
                chains.append(text if made["inside"] else f"**{text}**")
            lines.append(
                f"| {title} | {participant} | {cells[0]} to {cells[1]} | {cells[2]} | {' | '.join(chains)} |"
            )
            title = ""
    return [*lines, ""]


#: The surface part's steps, a table of their own.
SURFACES = ("fs-way", "fs-mask", "fs-labels", "surfaces", "middle", "ribbon", "fslr-way", "fslr-folds", "fslr", "bold-bbr", "bold-gray")  # fmt: skip


def _is_functional(row: Mapping[str, Any]) -> bool:
    return row["step"].startswith("bold-") or row["step"] == "fieldmaps"


def _surfaces(rows: Sequence[Mapping[str, Any]]) -> list[str]:
    """The surface part, each step on fMRIPrep's input: once as fMRIPrep does it, once with the defaults."""
    lines: list[str] = []
    for mode, title in (
        ("replica reproduce", "### The surfaces, each step on fMRIPrep's input"),
        ("clean-room fix", "### The same, larmorprepx's defaults"),
    ):
        found: dict[str, dict[str, Mapping[str, Any]]] = {}
        for row in sorted(rows, key=lambda r: SURFACES.index(r["step"])):
            if row["mode"] == mode:
                name = row["result"].split(": ")[-1].removesuffix(" L").removesuffix(" R")
                name = f"FreeSurfer's head {name}" if row["step"] == "fs-way" else name
                name = f"{name}, made here (`mris_expand`)" if row["step"] == "middle" else name
                found.setdefault(name, {})[f"{row['run']} {row['result']}"] = row
        if found:
            lines += [title, "", *_furthest(found), ""]
    return lines


def _own_maps(rows: Sequence[Mapping[str, Any]]) -> list[str]:
    """The runs whose field map comes from images of opposite phase encoding, on larmorprepx's own map: by the newest
    sdcflows and by fMRIPrep 25.2.6's."""
    ways = {"clean-room fix": "2.17.1 (default)", "clean-room fix fmriprep-25.2.6": "2.15.1"}
    found: dict[tuple[str, str], dict[str, Mapping[str, Any]]] = {}
    for row in rows:
        run, result = row["result"].split(": ", 1)
        found.setdefault((f"{row['run']} {run}", row["mode"]), {})[result] = row["numbers"]
    if not found:
        return []

    def brain(n: Mapping[str, Any]) -> str:
        if "brain_mean_image" not in n:
            return "every value" if n.get("n_diff") == 0 else ""
        return f"{n['brain_mean_image']:.3f}, {n['brain_courses'][0]:.3f}"

    lines = [
        "### The whole run on larmorprepx's own field map from images of opposite phase encoding, defaults", "",
        "*sdcflows*: whose way to the map (`--releases`). *Field*: the map's distance from fMRIPrep's in the brain, as a whole (median) and "
        "besides. Of each series, inside the brain: the correlation of the mean images, and the median correlation of a voxel's time course. *To the "
        "T1w*: how far the registration ends from fMRIPrep's on a head's outside.", "",
        "| Run | sdcflows | Field (Hz) | The run's own space | T1w's space | The template's | To the T1w (mm) |",
        "|---|---|---|---|---|---|---:|",
    ]  # fmt: skip
    for run in dict.fromkeys(k[0] for k in found):
        for mode, name in ways.items():
            if (run, mode) not in found:
                continue
            r = found[run, mode]
            field = r["field map"]
            series = [brain(r.get(f"{s}desc-preproc_bold", {})) for s in ("", "space-T1w_", "space-MNI152NLin2009cAsym_res-2_")]  # fmt: skip
            way = r["from-boldref_to-T1w_mode-image_desc-coreg_xfm"].get("mean_mm", 0.0)
            cells = (run, name, f"{field.get('median_hz', 0):+.1f}, {field.get('rest_hz', 0):.1f}", *series, f"{way:.2f}")  # fmt: skip
            lines.append("| " + " | ".join(cells) + " |")
    return [*lines, ""]


def _step(row: Mapping[str, Any]) -> tuple[Any, ...]:
    return row.get("run") or row.get("participant"), row.get("step"), row.get("mode")


def _without_mended(rows: Sequence[dict[str, Any]]) -> list[dict[str, Any]]:
    """The rows without the failures that a later run of the same step took the place of. A failure that still stands
    is never left out silently: the record is refused."""
    last = {_step(r): i for i, r in enumerate(rows) if r.get("verdict") != "FAILED"}  # fmt: skip
    failed = [(i, r) for i, r in enumerate(rows) if r.get("verdict") == "FAILED"]
    if standing := [r for i, r in failed if last.get(_step(r), -1) < i]:
        names = sorted({"{} {} ({})".format(*_step(r)) for r in standing})
        raise SystemExit(f"steps that failed and were not measured again: {', '.join(names)}")
    return [r for r in rows if r.get("verdict") != "FAILED"]


def write(files: Sequence[Path], folder: Path) -> Path:
    """``comparison.md`` and its numbers (``.json``) in ``folder``."""
    every = [json.loads(line) for f in files for line in Path(f).read_text("utf-8").splitlines()]
    if dirty := {r["larmorx"] for r in every if str(r.get("larmorx", "")).endswith("-dirty")}:
        raise SystemExit(f"rows of a tree with changes that were not committed: {sorted(dirty)}")
    from larmorx_validation.prep.measure import MAIN

    every = _without_mended(every)
    # of a result measured again the last one counts
    every = list(
        {
            tuple(r.get(k) for k in ("mode", "run", "participant", "step", "result")): r
            for r in every
        }.values()
    )

    for r in every:  # (rows of before the main confounds were judged alone)
        n = r.get("numbers") or {}
        if "columns" in n:
            main = {k: n["columns"][k] for k in MAIN if k in n["columns"]}
            n["worst"] = min(main, key=lambda k: main[k])
            n["ncc"], n["columns"] = main[n["worst"]], main
        n.pop("fields", None)
    maps = [r for r in every if r.get("step") == "bold-chain-map"]
    cortex = [r for r in every if r.get("step") in SURFACES]
    apart = [*maps, *cortex]
    every = [r for r in every if r.get("step") not in (*SURFACES, "bold-chain-map")]
    spread = [r for r in every if "pairs" in r]
    every = [r for r in every if "pairs" not in r]
    functional = [r for r in every if _is_functional(r) and r["verdict"] != "FAILED"]
    rows = [r for r in every if not _is_functional(r) and r["verdict"] != "FAILED"]
    cells: dict[str, dict[str, dict[str, str]]] = {}
    for row in rows:
        column = _column(row)
        # the brain extraction alone: its two halves say more than the whole
        if column == ALONE and row["step"] == "brain":
            continue
        cells.setdefault(row["run"], {}).setdefault(_name(row), {})[column] = short(row)
    lines = _summary(rows) + _ways(rows) + _spread(spread) + _surfaces(cortex)
    lines += _functional(functional) + _own_maps(maps)
    for run in sorted(cells):
        if not {THEIRS, DEFAULT, OWN} & {c for v in cells[run].values() for c in v}:
            continue
        used = [c for c in HEADERS if any(c in v for v in cells[run].values())]
        lines += [f"### {run}", "", "| Result | " + " | ".join(HEADERS[c] for c in used) + " |"]
        lines.append("|---" * (len(used) + 1) + "|")
        for name, found in cells[run].items():
            lines.append(f"| {name} | " + " | ".join(found.get(c, "") for c in used) + " |")
        lines.append("")
    commits = sorted({r["larmorx"] for r in [*every, *apart] if r.get("larmorx")})
    text = f"larmorx {', '.join(commits)}; fMRIPrep 25.2.6's recorded runs.\n\n" + "\n".join(lines)
    folder.mkdir(parents=True, exist_ok=True)
    page = folder / "comparison.md"
    keep = [{k: v for k, v in r.items() if k != "own"} for r in [*rows, *functional, *apart]]
    (folder / "comparison.json").write_text(
        "[\n" + ",\n".join(json.dumps(r) for r in [*keep, *spread]) + "\n]\n", "utf-8"
    )
    old = page.read_text("utf-8") if page.exists() else "<!-- tables -->\n"
    page.write_text(old.split("<!-- tables -->")[0] + "<!-- tables -->\n\n" + text, "utf-8")
    return page
