# SPDX-License-Identifier: Apache-2.0
"""``python -P tables.py [--check]``: the tables of this folder's README, made from the measurements
(``measure.py``, ``timing.py``), never typed. It copies the measurements into ``results/`` here (small
JSON files, no image data) and writes the README's block between its two marks; ``--check``
rebuilds the block from the copies and fails when it differs."""

from __future__ import annotations

import json
import statistics
import sys

import numpy as np
from common import HEADS, HERE, WORK, save_json

#: The methods of the main table, and their names in it.
METHODS = {
    "rotation": "only turned (the start)",
    "freesurfer": "FreeSurfer 8.2.0",
    "msm": "MSM (fMRIPrep's)",
    "gentle": "larmorx, gentle",
    "ours": "larmorx",
}
SPREAD = ("msm-bit", "msm-turn", "ours-bit", "ours-turn")
DISTANCES = (
    ("msm", "msm-bit"),
    ("msm", "msm-turn"),
    ("ours", "ours-bit"),
    ("ours", "ours-turn"),
    ("freesurfer", "msm"),
    ("freesurfer", "ours"),
    ("msm", "gentle"),
    ("msm", "ours"),
)
#: The rows: key, what it says, the format, which way is better.
ROWS = (
    ("fit", "folds: agreement with the standard's", "{:.3f}", "higher"),
    ("sulc", "folds: agreement between two heads (sulcal depth)", "{:.3f}", "higher"),
    ("curv", "folds: the same for the curvature", "{:.3f}", "higher"),
    ("thickness", "not seen: thickness, between two heads", "{:.3f}", "higher"),
    ("contrast", "not seen: grey-white contrast, between two heads", "{:.3f}", "higher"),
    ("place", "not seen: distance of the same point in the head (mm)", "{:.2f}", "lower"),
    ("amount", "not seen: amount of cortex at each point, from the average's", "{:.3f}", "lower"),
    ("aparc", "parcels of `aparc` that agree (drawn with FreeSurfer's)", "{:.3f}", "higher"),
    ("a2009s", "parcels of `aparc.a2009s` (the same)", "{:.3f}", "higher"),
    ("area_mean", "area changed, mean (1 = doubled or halved)", "{:.3f}", "lower"),
    ("area_p95", "area changed, 95 % below", "{:.3f}", "lower"),
    ("area_p99", "area changed, 99 % below", "{:.3f}", "lower"),
    ("shape_mean", "shape changed, mean", "{:.3f}", "lower"),
    ("shape_p95", "shape changed, 95 % below", "{:.3f}", "lower"),
    ("shape_p99", "shape changed, 99 % below", "{:.3f}", "lower"),
    ("folded", "triangles newly turned over, in all", "{:d}", "lower"),
)
#: The same method at other prices of distortion (shape and area alike; ``ours`` is 0.5).
LADDER = ("price-0.1", "price-0.2", "price-0.3", "price-0.5", "price-0.8", "price-1.5", "price-3")
ODD = "ds005454"
START, END = "<!-- tables: made by tables.py -->", "<!-- end of the tables -->"


def load(name: str) -> dict:
    return json.loads((HERE / "results" / f"{name}.json").read_text(encoding="utf-8"))


def values(result: dict, key: str, without: str = "") -> list[float]:
    part = "pairs" if key not in next(iter(result["hemispheres"].values())) else "hemispheres"
    return [v[key] for k, v in result[part].items() if not without or without not in k.split()]


def mean(result: dict, key: str, without: str = "") -> float:
    v = values(result, key, without)
    return sum(v) if key.startswith("folded") else statistics.mean(v)


def table(head: list[str], rows: list[list[str]]) -> str:
    return "\n".join(["| " + " | ".join(r) + " |" for r in [head, ["---"] * len(head), *rows]])


def main_table(results: dict, without: str = "") -> str:
    rows = []
    for key, text, form, better in ROWS:
        v = {m: mean(r, key, without) for m, r in results.items()}
        compared = {m: x for m, x in v.items() if m != "rotation"}
        # parcels drawn with one of the methods, and a tie, name no best one
        best = (max if better == "higher" else min)(compared.values())
        cells = []
        for m, x in v.items():
            t = form.format(x)
            mark = m in compared and t == form.format(best) and key not in ("aparc", "a2009s")
            cells.append(f"**{t}**" if mark else t)
        rows.append([f"{text} ({better} is better)", *cells])
    return table(["", *(METHODS[m] for m in results)], rows)


def differences(results: dict, one: str, other: str) -> str:
    """``other`` less ``one``, hemisphere by hemisphere or pair by pair. (The pairs share heads: their
    standard error is smaller than the truth; the page says so.)"""
    rows = []
    for key, text, _, better in ROWS:
        if key == "folded":
            continue
        d = np.subtract(values(results[other], key), values(results[one], key))
        good = int((d > 0).sum() if better == "higher" else (d < 0).sum())
        error = d.std(ddof=1) / np.sqrt(len(d))
        rows.append([text, f"{d.mean():+.4f}", f"{error:.4f}", f"{good} of {len(d)}"])
    return table(["", "mean difference", "standard error", "better in"], rows)


def by_head(results: dict, keys=("fit", "place", "area_mean", "shape_mean")) -> str:
    rows = []
    names = [m for m in results if m != "rotation"]
    for h, (_, _, who) in HEADS.items():
        for x in ("L", "R"):
            row = [f"{h} {x}", who]
            for k in keys:
                row.append(
                    " / ".join(f"{results[m]['hemispheres'][f'{h} {x}'][k]:.2f}" for m in names)
                )
            rows.append(row)
    order = " / ".join(METHODS[m] for m in names)
    short = {"fit": "folds' agreement", "place": "place in the head (mm)"}
    short |= {"area_mean": "area changed", "shape_mean": "shape changed"}
    return f"Each cell: {order}.\n\n" + table(["head", "who", *(short[k] for k in keys)], rows)


def ladder(results: dict) -> str:
    keys = ("fit", "sulc", "thickness", "contrast", "place", "amount", "area_mean", "shape_mean")
    names = ["agreement with the standard's folds", "folds, two heads", "thickness, two heads"]
    names += ["contrast, two heads", "place in the head (mm)", "amount of cortex"]
    names += ["area changed", "shape changed"]
    form = {k: f for k, _, f, _ in ROWS}
    rows = []
    for m in [n for n in LADDER if (HERE / "results" / f"{n}.json").is_file()]:
        rows.append(
            [m.removeprefix("price-"), *(form[k].format(mean(load(m), k, ODD)) for k in keys)]
        )
    for m in ("freesurfer", "msm", "gentle"):
        if m in results:
            cells = [form[k].format(mean(results[m], k, ODD)) for k in keys]
            rows.append([METHODS[m], *cells])
    return table(["price", *names], rows)


def again(results: dict) -> str:
    r = load("again")
    rows = []
    shared = set.intersection(*(set(v) for v in r.values()))
    for m in results:
        if m not in r:
            continue
        cells = []
        for keep in (
            lambda k, m=m: k in r[m] and len(r[m]) == 12,
            lambda k, m=m: k in r[m] and len(r[m]) == 12 and ODD not in k,
            lambda k: k in shared,
        ):
            v = [x for k, x in r[m].items() if keep(k)]
            for q in ("mean", "p95"):
                cells.append(f"{statistics.mean(x[q] for x in v):.2f}" if v else "")
        rows.append([METHODS[m], *cells])
    names = ["12 hemispheres: mean (mm)", "95 % below", f"without {ODD}: mean", "95 % below"]
    if len(shared) < 12:
        names += [f"the {len(shared)} that MSM ran: mean", "95 % below"]
    else:
        rows = [row[:5] for row in rows]
    return table(["", *names], rows)


def spread() -> str:
    rows = []
    for one, other in DISTANCES:
        try:
            r = load(f"distance-{one}-{other}")
        except FileNotFoundError:
            continue
        m = {k: statistics.mean(v[k] for v in r.values()) for k in ("mean", "p95", "max")}
        rows.append(
            [f"{one} and {other}", str(len(r)), *(f"{m[k]:.2f}" for k in ("mean", "p95", "max"))]
        )
    return table(["", "hemispheres", "mean (mm)", "95 % below", "largest"], rows)


def timing() -> str:
    t = load("timing")
    rows = []
    fs: dict = {}
    for by_threads in t["freesurfer"].values():
        for n, v in by_threads.items():
            fs.setdefault(n, []).extend(v)
    cells = [f"{statistics.mean(fs[n]):.0f}" if n in fs else "" for n in ("1", "4", "8")]
    rows.append(["FreeSurfer's `mris_register` (its recordings)", *cells])
    if t["msm"]:
        rows.append(
            ["MSM (it has one thread)", f"{statistics.mean(t['msm'].values()):.0f}", "", ""]
        )
    cells = [f"{statistics.mean(t['larmorx'][n].values()):.2f}" for n in ("1", "4", "8")]
    rows.append(["larmorx, the whole program with its files", *cells])
    cells = [f"{statistics.mean(t['larmorx_alone'][n].values()):.2f}" for n in ("1", "4", "8")]
    rows.append(["larmorx, the registration alone", *cells])
    load_ = f"{t['load_before'][0]:.0f}"
    note = (
        f"\n\nSeconds a hemisphere, means. First estimates: the machine ({t['cpus']} logical "
        f"processors) had a load of {load_} from other jobs."
    )
    return table(["", "1 thread", "4 threads", "8 threads"], rows) + note


def block() -> str:
    results = {m: load(m) for m in METHODS if (HERE / "results" / f"{m}.json").is_file()}
    parts = [
        "### The registrations on the six heads (12 hemispheres, 30 pairs)",
        main_table(results),
        f"### The same without {ODD}, whose surfaces lack much of the cortex",
        main_table(results, ODD),
        "### Hemisphere by hemisphere",
        by_head(results),
        "### larmorx less FreeSurfer, one by one",
        differences(results, "freesurfer", "ours"),
    ]
    if "msm" in results:
        parts += [
            "### larmorx, gentle, less MSM, one by one",
            differences(results, "msm", "gentle"),
            "### larmorx less MSM, one by one",
            differences(results, "msm", "ours"),
        ]
    parts += [
        "### The same person twice (surfaces of recon-all's classic and v8 streams)",
        again(results),
    ]
    second = {m: load(f"{m}-v8") for m in METHODS if (HERE / "results" / f"{m}-v8.json").is_file()}
    second = {m: r for m, r in second.items() if len(r["hemispheres"]) == 12}
    parts += [
        "### The first table again, on the v8 stream's surfaces of the six heads",
        main_table(second),
    ]
    parts += [
        f"### What more or less distortion buys (larmorx at other prices; without {ODD})",
        ladder(results),
    ]
    parts += ["### How far apart two registrations put the same point", spread()]
    parts += ["### Speed", timing()]
    return "\n\n".join(parts)


def main() -> None:
    check = "--check" in sys.argv[1:]
    if not check:
        for f in sorted((WORK / "results").glob("*.json")):
            known = {
                *METHODS,
                *(f"{m}-v8" for m in METHODS),
                "again",
                *SPREAD,
                *LADDER,
                "timing",
                *(f"distance-{a}-{b}" for a, b in DISTANCES),
            }
            if f.stem in known:
                save_json(HERE / "results" / f.name, json.loads(f.read_text(encoding="utf-8")))
    readme = HERE / "README.md"
    text = readme.read_text(encoding="utf-8")
    a, b = text.index(START) + len(START), text.index(END)
    new = f"{text[:a]}\n\n{block()}\n\n{text[b:]}"
    if check:
        raise SystemExit(0 if new == text else "the README's tables are not those of results/")
    readme.write_text(new, encoding="utf-8")
    print(block())


if __name__ == "__main__":
    main()
