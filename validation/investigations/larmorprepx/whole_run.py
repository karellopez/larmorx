# SPDX-License-Identifier: Apache-2.0
"""The whole ``larmorprepx`` command from the raw images, its own reconstruction and CIFTI files included, beside fMRIPrep's recorded run with surfaces:
every file, with fMRIPrep's own spread for the same result where the recordings show it.

    whole_run.py measure PARTICIPANT OUTPUT --rows FILE [--heads FOLDER ...] [--average FSAVERAGE]
    whole_run.py table FILE ... [--functional ROWS.jsonl]

PARTICIPANT: ``ds000228-sub-pixar008``, one with a recorded run ``<PARTICIPANT>-surfaces``. OUTPUT: the command's folder. FILE: one JSON object a line, a
result each: its ``distance`` from fMRIPrep's record and, for the anatomy, ``spread``, the same distance between every two of fMRIPrep's recordings of this
participant's anatomy (8, 6 or 4, 2 and 1 threads for a program, the same images and seed). ``--heads``: FreeSurfer's folders of the participant as FreeSurfer
makes them of those recordings' T1w and brain (``larmorprepx-recon-all/reconstruct.py``): the reconstruction's spread.

The distances: of images 1 - r, of masks and labels 1 - Dice (the worst label), of transforms the mean movement of the brain's or a head's points (mm), of
surfaces the mean distance from one to the other (mm), of maps on them 1 - r on fsaverage's vertices, of tables 1 - r of the worst main column.

``table``: the results of several participants side by side as Markdown, what lies outside the spread in bold. ``--functional``: rows of
``python -m larmorx_validation prep --steps bold-chain`` (docs/larmorprepx/comparison.md): each run made as fMRIPrep does it (replicas, errors kept) on
fMRIPrep's own anatomy, where what is left are ANTs' threads: the functional files' spread; and with the defaults on that anatomy.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from itertools import combinations
from pathlib import Path
from typing import Any

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "larmorprepx-recon-all"))
import contextlib

import compare_heads
from larmorx_validation.parity.fmriprep_nodes import root
from larmorx_validation.prep.measure import Difference, Transform, compare
from larmorx_validation.prep.record import YARDSTICK, Recorded, yardstick

PARTS = ("anat", "fmap", "func")


def _key(path: Path) -> str:
    """A file's name without the participant's."""
    return re.sub(r"^sub-[^_]+_", "", path.name)


def _files(out: Path) -> dict[str, Path]:
    return {
        _key(p): p
        for p in sorted(out.rglob("*"))
        if p.is_file() and p.parent.name in PARTS and "sourcedata" not in p.parts
    }


def distance(name: str, d: Difference) -> float | None:
    """One number for how far apart two results are (0: the same)."""
    n = d.numbers
    if d.exact:
        return 0.0
    for key in ("mean_mm",):
        if key in n:
            return float(n[key])
    if name.endswith("mask") or name.endswith("dseg"):
        each = n.get("dice_labels") or ({"mask": n["dice"]} if n.get("dice") is not None else {})
        return 1 - min(each.values()) if each else None
    if "ncc" in n and n["ncc"] is not None:
        return 1 - float(n["ncc"])
    return None


def _measured(name: str, a: Path, b: Path, mask: Path) -> Difference:
    stem = name.split(".")[0]
    end = stem.split("_")[-1]
    if a.suffix == ".h5":
        # points of the brain: in the T1w's space for the way to it... or in the template's, which are as good for a distance
        return compare("transform", Transform((a,), mask), Transform((b,), mask))
    return compare({"mask": "mask", "dseg": "segmentation"}.get(end, end), a, b)


def measure(
    participant: str, out: Path, rows: Path, heads: list[Path], average: Path | None
) -> None:
    folder = root()
    assert folder is not None
    run = Recorded(f"{participant}-surfaces", folder.parent / YARDSTICK)
    mask = run.derivative("*_desc-brain_mask.nii.gz")
    theirs, ours = _files(run.run.root / "out"), _files(out)
    others = [*yardstick(participant).values()]
    with contextlib.suppress(FileNotFoundError):
        others.insert(0, Recorded(f"{participant}-noreconall"))
    before = [_files(r.run.root / "out") for r in others]
    with rows.open("a", encoding="utf-8") as f:

        def say(row: dict[str, Any]) -> None:
            f.write(json.dumps({"participant": participant, **row}) + "\n")
            f.flush()
            print(row["result"], row.get("text", ""), row.get("spread", ""), sep=" | ", flush=True)

        say({"result": "files", "theirs": len(theirs), "missing": sorted(set(theirs) - set(ours)), "more": sorted(set(ours) - set(theirs))})  # fmt: skip
        for name in sorted(set(theirs) & set(ours)):
            d = _measured(name, theirs[name], ours[name], mask)
            row = {"result": name, "distance": distance(name.split(".")[0], d), "text": d.text, "numbers": d.numbers, "exact": d.exact}  # fmt: skip
            row["numbers"].pop("columns", None)
            there = [b[name] for b in before if name in b]
            if theirs[name].parent.name == "anat" and len(there) > 1 and not name.endswith(".json"):
                pairs = [distance(name.split(".")[0], _measured(name, a, b, mask)) for a, b in combinations(there, 2)]  # fmt: skip
                row["spread"] = sorted(p for p in pairs if p is not None)
            say(row)
        if average is None:
            return
        name = f"sub-{participant.split('-sub-')[1]}"
        made = [run.run.root / "out/sourcedata/freesurfer" / name, *heads]
        apart = [_head(compare_heads.compare(a, b, average)) for a, b in combinations(made, 2)]
        for key, value in _head(compare_heads.compare(made[0], out / "sourcedata/freesurfer" / name, average)).items():  # fmt: skip
            say({"result": f"freesurfer: {key}", "distance": value, "spread": sorted(p[key] for p in apart)})  # fmt: skip


def _head(c: dict[str, Any]) -> dict[str, float]:
    """The numbers of :func:`compare_heads.compare` that are looked at, both hemispheres together."""

    def both(group: str, name: str, key: str) -> float:
        return float(np.mean([c[group][f"{h}.{name}"][key] for h in ("lh", "rh")]))

    out = {f"{n}, mm": both("surfaces", n, "mean") for n in ("white", "pial")}
    out |= {f"{n}, 1 - r on fsaverage": 1 - both("maps", n, "r") for n in ("thickness", "sulc", "curv")}  # fmt: skip
    out["thickness, mean difference, mm"] = both("maps", "thickness", "mean")
    out["thickness, shift, mm"] = abs(both("maps", "thickness", "shift"))
    out |= {f"{n}, 1 - Dice (mean)": 1 - c["labels"][n]["dice_mean"] for n in ("aseg", "aparc+aseg", "wmparc", "ribbon")}  # fmt: skip
    out |= {f"{n}, vertices with another parcel": 1 - both("parcels", n, "same") for n in compare_heads.PARCELS}  # fmt: skip
    t = c["tables"]
    out["aseg.stats, volumes, median"] = t["aseg volumes"]["median"]
    for what in ("thickness", "area", "volume"):
        found = [t[f"{h} aparc {what}"]["median"] for h in ("lh", "rh") if f"{h} aparc {what}" in t]
        out[f"aparc.stats, {what}, median"] = float(np.mean(found))
    return out


# ------------------------------------------------------------------------------------------------


def _number(v: float | None) -> str:
    return "" if v is None else "0" if v == 0 else f"{v:.2g}" if v < 10 else f"{v:.0f}"


def _run_of(name: str) -> tuple[str, str]:
    """A functional file's run (``task_rest_run_01``, as the rows of the chain name it) and what it is."""
    words = name.split("_")
    keys = ("ses-", "task-", "acq-", "dir-", "run-", "echo-")
    of = [w for w in words if w.startswith(keys)]
    return "_".join(of).replace("-", "_"), "_".join(w for w in words if w not in of)


def functional(path: Path) -> dict[tuple[str, str, str], tuple[float | None, float | None]]:
    """Of each participant, run and file: the distance of fMRIPrep's own way and of the defaults, both on fMRIPrep's anatomy."""
    found: dict[tuple[str, str, str], dict[str, float | None]] = {}
    for line in path.read_text("utf-8").splitlines():
        r = json.loads(line)
        if r["step"] != "bold-chain":
            continue
        run, _, name = r["result"].partition(": ")
        who = r["run"].removesuffix("-surfaces").removesuffix("-noreconall")
        d = Difference(r["verdict"] == "exact", False, "", r["numbers"])
        found.setdefault((who, run, name.split(".")[0] + (".json" if name.endswith(".json") else "")), {})[r["mode"]] = distance(name.split(".")[0], d)  # fmt: skip
    return {k: (v.get("replica reproduce"), v.get("clean-room fix")) for k, v in found.items()}


def table(files: list[Path], rows: Path | None) -> None:
    said = [json.loads(line) for f in files for line in f.read_text("utf-8").splitlines()]
    known = functional(rows) if rows is not None else {}
    who = list(dict.fromkeys(r["participant"] for r in said))
    lines: dict[str, dict[str, str]] = {}
    for r in said:
        if "distance" not in r or r["result"].endswith(".json"):
            continue
        name, p = r["result"], r["participant"]
        spread, d = r.get("spread") or [], r["distance"]
        text = _number(d)
        if name.startswith("freesurfer") or spread:
            wide = max(spread) if spread else None
            text += f" ({_number(min(spread))} to {_number(wide)})" if spread else ""
            if wide is not None and d is not None and d > wide:
                text = f"**{text}**"
        else:
            run, what = _run_of(name)
            theirs, plain = known.get((p, run, what.split(".")[0]), (None, None))
            if theirs is not None:
                text += f" ({_number(theirs)}; {_number(plain)})"
                text = f"**{text}**" if d is not None and d > theirs else text
            name = what
            text = f"{run}: {text}"
        cell = lines.setdefault(name, {})
        cell[p] = f"{cell[p]}<br>{text}" if p in cell else text
    print("| Result | " + " | ".join(who) + " |\n|---|" + "---|" * len(who))
    for name, cells in lines.items():
        print(f"| {name} | " + " | ".join(cells.get(p, "") for p in who) + " |")


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = p.add_subparsers(dest="what", required=True)
    m = sub.add_parser("measure")
    m.add_argument("participant")
    m.add_argument("output", type=Path)
    m.add_argument("--rows", type=Path, required=True)
    m.add_argument("--heads", type=Path, nargs="*", default=[])
    m.add_argument("--average", type=Path)
    t = sub.add_parser("table")
    t.add_argument("files", type=Path, nargs="+")
    t.add_argument("--functional", type=Path)
    args = p.parse_args()
    if args.what == "measure":
        measure(args.participant, args.output, args.rows, args.heads, args.average)
    else:
        table(args.files, args.functional)
    return 0


if __name__ == "__main__":
    sys.exit(main())
