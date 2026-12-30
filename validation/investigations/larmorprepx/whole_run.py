# SPDX-License-Identifier: Apache-2.0
"""The whole ``larmorprepx`` command from the raw images, its own reconstruction and CIFTI files included, beside fMRIPrep's recorded run with surfaces:
every file, with fMRIPrep's own spread for the same result where the recordings show it.

    whole_run.py measure PARTICIPANT OUTPUT --rows FILE [--heads FOLDER ...] [--average FSAVERAGE]
    whole_run.py spread PARTICIPANT OUTPUT ... --ours OUTPUT --rows FILE
    whole_run.py table FILE ... [--spread FILE ...]

PARTICIPANT: ``ds000228-sub-pixar008``, one with a recorded run ``<PARTICIPANT>-surfaces``. OUTPUT: the command's folder. FILE: one JSON object a line, a
result each: its ``distance`` from fMRIPrep's record and, for the anatomy, ``spread``, the same distance between every two of fMRIPrep's recordings of this
participant's anatomy (8, 6 or 4, 2 and 1 threads for a program, the same images and seed). ``--heads``: FreeSurfer's folders of the participant as FreeSurfer
makes them of those recordings' T1w and brain (``larmorprepx-recon-all/reconstruct.py``): the reconstruction's spread.

The distances: of images 1 - r, of masks and labels 1 - Dice (the worst label), of transforms the mean movement of the brain's or a head's points (mm), of
surfaces the mean distance from one to the other (mm), of maps on them 1 - r on fsaverage's vertices, of tables 1 - r of the worst main column.

``spread``: OUTPUT ... are what ``as_fmriprep.py`` made: the recorded run again (a control), and what fMRIPrep with surfaces writes for this participant with 1, 2 and 8 threads.
Each file's distances between every two of these and the record. Two kinds of file need care. On fsLR the way is larmorprepx's own in all of them, as MSM is not there to be run
again: the record is left out, and ``--ours``, a whole run's folder, is compared with the control as well, the same method on both sides. In the template's space the anatomies recorded without
surfaces were registered with a mask that FreeSurfer had not refined, which moves the child's way there by a millimetre: only pairs that share the kind of mask count.

``table``: the results of several participants side by side as Markdown: the distance, and in brackets the nearest and the furthest two of fMRIPrep's own (from
``--spread`` where it has the file). Bold: further than fMRIPrep's own.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import tempfile
from dataclasses import replace
from itertools import combinations
from pathlib import Path
from typing import Any

import nibabel as nb
import numpy as np
from scipy.ndimage import affine_transform

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "larmorprepx-recon-all"))
import contextlib

import compare_heads
from larmorx_validation.parity.fmriprep_nodes import root
from larmorx_validation.prep.measure import Difference, Transform, compare
from larmorx_validation.prep.record import YARDSTICK, Recorded, yardstick

PARTS = ("anat", "fmap", "func")
#: Bold: this much further than the furthest two of fMRIPrep's own (four recordings do not tell more).
BEYOND = 1.05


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
        if len(each) > 3:  # FreeSurfer's structures and parcels: the smallest have some ten voxels
            return 1 - float(np.mean(list(each.values())))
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
    kind = {"mask": "mask", "dseg": "segmentation"}.get(end, end)
    if ".nii" in a.name and a.suffix != ".nii":
        first, second = nb.load(a), nb.load(b)
        if first.shape != second.shape or np.abs(first.affine - second.affine).max() > 1e-3:
            with tempfile.TemporaryDirectory(prefix="grid") as folder:
                there = Path(folder) / b.name
                nb.save(_on_grid(first, second, kind in ("mask", "segmentation")), there)
                d = compare(kind, a, there)
            text = f"another grid, {second.shape[:3]} for {first.shape[:3]}, {d.text}"
            return replace(d, exact=False, text=text, numbers={**d.numbers, "grid": list(second.shape[:3])})  # fmt: skip
    return compare(kind, a, b)


def _on_grid(first: Any, second: Any, labels: bool) -> Any:
    """``second`` where the voxels of ``first`` lie (linear, labels by the nearest)."""
    way = np.linalg.inv(second.affine) @ first.affine
    data = np.asanyarray(second.dataobj)
    out = np.zeros((*first.shape[:3], *data.shape[3:]), dtype=data.dtype if labels else np.float32)
    for t in np.ndindex(*data.shape[3:]):
        out[(..., *t)] = affine_transform(data[(..., *t)], way[:3, :3], way[:3, 3], first.shape[:3], order=0 if labels else 1, mode="nearest")  # fmt: skip
    return nb.Nifti1Image(out, first.affine)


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


def _counts(name: str, i: int, j: int) -> bool:
    """Whether two of the record (0), the control (1) and the others (2, ...) differ by threads alone."""
    if "MNI152NLin6Asym" in name:  # recorded once
        return False
    return "MNI152NLin2009cAsym" not in name or (i < 2) == (j < 2)


def spread(participant: str, outputs: list[Path], rows: Path, ours: Path | None) -> None:
    folder = root()
    assert folder is not None
    run = Recorded(f"{participant}-surfaces", folder.parent / YARDSTICK)
    mask = run.derivative("*_desc-brain_mask.nii.gz")
    record, made = _files(run.run.root / "out"), [_files(o) for o in outputs]
    with rows.open("a", encoding="utf-8") as f:
        for name in sorted(set(record).intersection(*made)):
            if name.endswith(".json") or (name.endswith(".gii") and "space-fsLR_den" not in name):
                continue
            there = [m[name] for m in made]
            if "space-fsLR" not in name:
                there.insert(0, record[name])
            pairs = {}
            for i, j in combinations(range(len(there)), 2):
                d = _measured(name, there[i], there[j], mask)
                pairs[f"{i}-{j}"] = distance(name.split(".")[0], d)
            row: dict[str, Any] = {"participant": participant, "result": name, "pairs": pairs}
            if ours is not None and "space-fsLR" in name:
                d = _measured(name, made[0][name], _files(ours)[name], mask)
                row["ours"] = distance(name.split(".")[0], d)
            f.write(json.dumps(row) + "\n")
            f.flush()
            print(name, " ".join(f"{k}: {_number(v)}" for k, v in pairs.items()), flush=True)


# ------------------------------------------------------------------------------------------------


def _number(v: float | None) -> str:
    return "" if v is None else "0" if v == 0 else f"{v:.2g}" if v < 10 else f"{v:.0f}"


def _run_of(name: str) -> tuple[str, str]:
    """A functional file's run (``task-rest_run-01``) and what it is."""
    words = name.split("_")
    of = [w for w in words if w.startswith(("ses-", "task-", "acq-", "dir-", "run-", "echo-"))]
    return "_".join(of), "_".join(w for w in words if w not in of)


def table(files: list[Path], spreads: list[Path]) -> None:
    said = [json.loads(line) for f in files for line in f.read_text("utf-8").splitlines()]
    known, same = {}, {}
    for r in (r for f in spreads for r in map(json.loads, f.read_text("utf-8").splitlines())):
        name, key = r["result"], (r["participant"], r["result"])
        pairs = {tuple(map(int, k.split("-"))): v for k, v in r["pairs"].items() if v is not None}
        if (
            "space-fsLR" not in name
        ):  # (1-2 and the like repeat 0-2: the control is the record; its own distance from it is ANTs' in a functional run)
            pairs = {
                (i, j): v
                for (i, j), v in pairs.items()
                if _counts(name, i, j) and i != 1 and ((i, j) != (0, 1) or _run_of(name)[0])
            }
        good = pairs.values()
        known[key] = sorted(good)
        if r.get("ours") is not None:
            same[key] = r["ours"]
    who = list(dict.fromkeys(r["participant"] for r in said))
    lines: dict[str, dict[str, str]] = {}
    for r in said:
        if r.get("distance") is None or r["result"].endswith(".json"):
            continue
        name, p, d = r["result"], r["participant"], r["distance"]
        if r.get("numbers") and not r["exact"]:
            d = distance(name.split(".")[0], Difference(False, False, "", r["numbers"]))
        own = known.get((p, name)) or r.get("spread") or []
        if (p, name) in same:  # another method than MSM's: the same one on both sides beside it
            text = f"{_number(d)}; the same method "
            d = same[p, name]
        text = (
            (text if (p, name) in same else "")
            + _number(d)
            + (f" ({_number(own[0])} to {_number(own[-1])})" if own else "")
        )
        text = f"**{text}**" if own and d > BEYOND * own[-1] else text
        run, what = ("", name) if name.startswith("freesurfer") else _run_of(name)
        cell = lines.setdefault(what if not run else f"functional: {what}", {})
        text = f"{run}: {text}" if run else text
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
    t.add_argument("--spread", type=Path, nargs="*", default=[])
    s = sub.add_parser("spread")
    s.add_argument("participant")
    s.add_argument("outputs", type=Path, nargs="+")
    s.add_argument("--rows", type=Path, required=True)
    s.add_argument("--ours", type=Path)
    args = p.parse_args()
    if args.what == "measure":
        measure(args.participant, args.output, args.rows, args.heads, args.average)
    elif args.what == "spread":
        spread(args.participant, args.outputs, args.rows, args.ours)
    else:
        table(args.files, args.spread)
    return 0


if __name__ == "__main__":
    sys.exit(main())
