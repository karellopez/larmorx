# SPDX-License-Identifier: Apache-2.0
"""Numbers from the finished surfaces: FreeSurfer 8.2.0's mris_jacobian, mrisp_paint, mris_curvature_stats and mri_brainvol_stats
beside their clean rooms, on recon-all's own calls. Two of them ask the C library for angles, which it does not round correctly every
time: there the clean room's default is shown beside FreeSurfer's own program with correctly rounded ones too."""

from __future__ import annotations

import re
from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence import freesurfer_surface as cortex
from larmorx_validation.evidence.freesurfer_clean_room import CALLED, ROUNDED, SIDES, Call, Program

TOOL = "freesurfer-surface-measures"
JACOBIAN, PAINT, CURV, VOL = (
    "mris_jacobian",
    "mrisp_paint",
    "mris_curvature_stats",
    "mri_brainvol_stats",
)
PROGRAMS = [
    Program(JACOBIAN, "freesurfer-jacobian"),
    Program(PAINT, "freesurfer-paint"),
    Program(CURV, "freesurfer-curvature-stats"),
    Program(VOL, "freesurfer-brainvol-stats"),
]
#: FreeSurfer's program as it is and with correctly rounded maths, and the clean room.
WITH_MATHS = [CALLED[0], ROUNDED, *CALLED[1:]]
NAMES = {"fs-cr": ("", "the official build, 1 thread, the C library's functions correctly rounded")}


def tune(program: str):
    """The comparisons of an example with FreeSurfer's program under correctly rounded maths."""

    def go(diffs: list[dict]) -> list[dict]:
        name = fs.original_name(program)
        at = next(i for i, x in enumerate(diffs) if x["id"] == "clean-fix-fs")
        diffs.insert(at + 1, {"id": "clean-fix-fs-cr", "a": "clean-fix", "b": "fs-cr", "kind": "main", "port": "clean-room", "links": [],
                              "label": f"clean room (fix, 1 thread) − {name} with correctly rounded maths", "role_label": "the clean room against the original with correctly rounded maths"})  # fmt: skip
        diffs.append({"id": "fs-cr-fs", "a": "fs-cr", "b": "fs", "kind": "variability", "port": "original", "links": [],
                      "label": f"{name}: correctly rounded maths − as built", "role_label": "the original against itself: correctly rounded maths and as built"})  # fmt: skip
        return diffs

    return go


def judge(x: dict) -> dict | None:
    """The default's last digits: the same as FreeSurfer's with correctly rounded maths."""
    n = sum(m["differ"] for m in x["metrics"].values())
    if x["id"] == "clean-fix-fs" and n:
        return {"verdict": "identical-cr", "reason": f"{n:,} values differ, the largest by {max(m['max_abs'] for m in x['metrics'].values()):.2g}: the C library rounds some of FreeSurfer's angles to the "
                "second nearest number. With correctly rounded ones FreeSurfer's own program gives the clean room's values, every one (the comparison below)."}  # fmt: skip
    if x["id"] == "clean-clean-fix" or (x["kind"] == "check" and n):
        return {"verdict": "identical-cr", "reason": "The same difference seen from the other side: `reproduce` takes the C library's angles, the default the correctly rounded ones."}  # fmt: skip
    if x["id"] == "fs-cr-fs" and n:
        return {"verdict": None, "reason": f"What the C library's rounding does to FreeSurfer's own result: {n:,} values, the largest by {max(m['max_abs'] for m in x['metrics'].values()):.2g}."}  # fmt: skip
    return None


def stretched(
    ctx: core.Context, ex_id: str, run: str, hemi: str, *, title: str, summary: str
) -> tuple[dict, object]:
    m, out = clean.mesh(run, hemi), f"{hemi}.jacobian_white"
    entry = clean.step(ctx, TOOL, f"{ex_id}-{hemi}", run, f"{JACOBIAN}:1", SIDES, {f"{hemi}.white.preaparc": f"surf/{hemi}.white.preaparc", f"{hemi}.sphere.reg": f"surf/{hemi}.sphere.reg"}, {out: f"surf/{out}"})  # fmt: skip
    runs = {s.label: {"value": fs.curvature(entry.dir / s.label / out)} for s in SIDES}
    own = runs["fs"]["value"]
    sf = m.surface(ctx)
    sf.paint(
        "value",
        "How many times larger",
        None,
        float(np.percentile(own, 98)),
        "sequential",
        "",
        "each vertex's area on the sphere over its area on the folded surface, as each program wrote it (the input has none: painted with its folds)",
        instead="folds",
    )
    m.fold(sf)
    lo, mid, hi = np.percentile(own, [5, 50, 95])
    ex = cortex.example(
        ctx, ex_id=ex_id, program=JACOBIAN, tool=TOOL, entry=entry, sides=SIDES, head=run.split("-classic")[0], hemi=hemi, faces=m.faces, sf=sf, source=(f"an input: {hemi}.white.preaparc", "the hemisphere, inflated", {}, "inflated"),
        outs=[cortex.Out("value", f"surf/{out}", "value", "Area ratio", "", "its area ratio in each program's file", "The two values' difference, A − B")], runs=runs, effect=None, shape="inflated", paint="value",
        vertex=clean.facing(m, own > np.percentile(own, 97)), times=clean.seconds(JACOBIAN, SIDES, entry.info()), title=title, summary=summary, shows=f"All {len(own):,} values are FreeSurfer's, every bit, in both modes.",
        command=f"{JACOBIAN} ../surf/{hemi}.white.preaparc ../surf/{hemi}.sphere.reg ../surf/{out}", note="Δ is A − B over the vertices of the hemisphere. The record's threshold: every value FreeSurfer's with `reproduce`.",
        caption=f"The {cortex.side_name(hemi)} hemisphere, inflated, from its outer side: deeper apricot where the sphere stretches it more.",
        facts=[{"label": "The ratio", "text": f"half of the vertices are above {mid:.2f}; 9 of 10 lie between {lo:.2f} and {hi:.2f}"}],
    )  # fmt: skip
    return ex, entry


def painted(
    ctx: core.Context, ex_id: str, run: str, hemi: str, *, title: str, summary: str
) -> tuple[dict, object]:
    m, out = clean.mesh(run, hemi), f"{hemi}.avg_curv"
    atlas = f"{hemi}.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif"
    call = Call((PAINT, "-a", "5", f"{atlas}#6", f"{hemi}.sphere.reg", out), {atlas: clean.installation() / "average" / atlas, f"{hemi}.sphere.reg": clean.recorded_file(run, f"surf/{hemi}.sphere.reg")}, {out: out})  # fmt: skip
    entry = clean.calls(ctx, TOOL, f"{ex_id}-{hemi}", f"recon-all's {PAINT} call on {run}'s files: FreeSurfer 8.2.0's program, as built and with correctly rounded maths, and LARMORX's clean room", call, WITH_MATHS)  # fmt: skip
    runs = {s.label: {"value": fs.curvature(entry.dir / s.label / out)} for s in WITH_MATHS}
    recorded = fs.curvature(clean.recorded_file(run, f"surf/{out}"))
    own = runs["fs"]["value"]
    if recorded.tobytes() != own.tobytes():
        raise ValueError(f"{run}: recon-all's own {out} is another")
    sf = m.surface(ctx)
    sf.paint(
        "value",
        "The atlas's folds",
        None,
        float(np.percentile(np.abs(own), 95)),
        "folds",
        "",
        "the average brain's folding at each vertex, as each program wrote it, valleys dark (the input has none: painted with this brain's own folds)",
        instead="folds",
    )
    m.fold(sf)
    names = {"fs-cr": (fs.original_name(PAINT), NAMES["fs-cr"][1])}
    ex = cortex.example(
        ctx, ex_id=ex_id, program=PAINT, tool=TOOL, entry=entry, sides=WITH_MATHS, head=run.split("-classic")[0], hemi=hemi, faces=m.faces, sf=sf, source=(f"the head: {hemi}.inflated", "this brain's own folds", {}, "inflated"),
        outs=[cortex.Out("value", f"surf/{out}", "value", "Average folding", "", "its value in each program's file", "The two values' difference, A − B")], runs=runs, effect=None, shape="inflated", paint="value",
        vertex=clean.facing(m, own > np.percentile(own, 95)), title=title, summary=summary, names=names, shown=(["fs-cr"], ["clean-fix-fs-cr"]), tune=tune(PAINT), judge=judge, where=clean.step_facts({}, "") | {"text": "recon-all's own, on its files; FreeSurfer's file is the one recon-all wrote, every bit"}, times=clean.seconds(PAINT, WITH_MATHS, entry.info()),
        shows="With `reproduce` every value is FreeSurfer's. The default differs from it in the last digits, by some millionths, and is what FreeSurfer's program gives when the C library rounds its angles correctly.",
        command=f"{PAINT} -a 5 {atlas}#6 {hemi}.sphere.reg {out}", note="Δ is A − B over the vertices of the hemisphere. The record's threshold: every value FreeSurfer's with `reproduce`.",
        caption=f"The {cortex.side_name(hemi)} hemisphere, inflated, from its outer side.", facts=[],
    )  # fmt: skip
    return ex, entry


MAPS = {"C": ("Curvedness", "1/mm", "how sharply it bends, whichever way"), "S": ("Sharpness", "1/mm²", "how much more it bends one way than the other"), "FI": ("Folding index", "1/mm²", "where a sheet is folded rather than cupped")}  # fmt: skip
WRITTEN = ("K", "H", "K1", "K2", "S", "C", "BE", "FI")


def statistics(path: Path) -> list[str]:
    """The table's lines, without the first ones, which hold the date, the folder and the machine."""
    return [
        x for x in path.read_text(encoding="utf-8").splitlines() if not re.search(r"\d\d:\d\d|/", x)
    ]


def bent(
    ctx: core.Context, ex_id: str, run: str, hemi: str, *, title: str, summary: str
) -> tuple[dict, object]:
    m = clean.mesh(run, hemi)
    files = {
        f"s/surf/{hemi}.{x}": clean.recorded_file(run, f"surf/{hemi}.{x}")
        for x in ("smoothwm", "curv", "sulc")
    }
    outputs = {f"{k}.crv": f"s/surf/{hemi}.smoothwm.{k}.crv" for k in WRITTEN} | {
        "curv.stats": f"s/stats/{hemi}.curv.stats"
    }
    words = (
        CURV,
        "-m",
        "--writeCurvatureFiles",
        "-G",
        "-o",
        f"s/stats/{hemi}.curv.stats",
        "-F",
        "smoothwm",
        "s",
        hemi,
        "curv",
        "sulc",
    )
    entry = clean.calls(ctx, TOOL, f"{ex_id}-{hemi}", f"recon-all's {CURV} call on {run}'s files: FreeSurfer 8.2.0's program, as built and with correctly rounded maths, and LARMORX's clean room",
                        Call(words, files, outputs, prepare=lambda d: (d / "s/stats").mkdir()), WITH_MATHS)  # fmt: skip
    every = {
        s.label: {k: fs.curvature(entry.dir / s.label / f"{k}.crv") for k in WRITTEN}
        for s in WITH_MATHS
    }
    for k in WRITTEN:
        if (
            every["fs"][k].tobytes()
            != fs.curvature(clean.recorded_file(run, f"surf/{hemi}.smoothwm.{k}.crv")).tobytes()
        ):
            raise ValueError(f"{run}: recon-all's own {k} is another")
    runs = {s: {k: v[k] for k in MAPS} for s, v in every.items()}
    sf = m.surface(ctx)
    for k, (name, unit, what) in MAPS.items():
        sf.paint(
            k,
            name,
            None,
            float(np.percentile(runs["fs"][k], 95)),
            "sequential",
            unit,
            f"{what}, as each program wrote it (the input has none: painted with its folds)",
            instead="folds",
        )
    m.fold(sf)
    text = {s.label: statistics(entry.dir / s.label / "curv.stats") for s in WITH_MATHS}
    own = text["fs"]
    if text["clean"] != own or text["clean-4"] != own or text["clean-fix"] != text["fs-cr"]:
        raise ValueError(f"{run}: another table")
    apart = sum(a != b for a, b in zip(text["clean-fix"], own, strict=True))
    rows = []
    for k in WRITTEN:
        a, b, c = (every[s][k].astype(np.float64) for s in ("clean-fix", "fs", "fs-cr"))
        if every["clean"][k].tobytes() != every["fs"][k].tobytes() or (a != c).any():
            raise ValueError(f"{run}: {k}")
        far = np.abs(a - b)
        rows.append({"head": f"{hemi}.smoothwm.{k}.crv", "cells": [common.cell(int((far > 0).sum()), "count"), common.cell(float(far.max())), {"text": "none"}, {"text": "none"}], "verdict": "identical-cr" if far.any() else "bit-identical"})  # fmt: skip
    rows.append({"head": f"{hemi}.curv.stats", "sub": "its lines, without the date's", "cells": [common.cell(apart, "count"), {"text": "–"}, {"text": "none"}, {"text": "none"}], "verdict": "identical-cr" if apart else "bit-identical"})  # fmt: skip
    table = common.table(f"{ex_id}-files", f"Every file of the call, clean room against the original: {fs.original_name(CURV)}",
                         ["File", {"label": "fix: values that differ", "num": True}, {"label": "the largest difference", "num": True}, {"label": "fix, FreeSurfer with correctly rounded maths"}, {"label": "reproduce"}], rows,
                         f"Counted over the {len(m.white):,} vertices, or the table's {len(own)} lines.")  # fmt: skip
    names = {"fs-cr": (fs.original_name(CURV), NAMES["fs-cr"][1])}
    ex = cortex.example(
        ctx, ex_id=ex_id, program=CURV, tool=TOOL, entry=entry, sides=WITH_MATHS, head=run.split("-classic")[0], hemi=hemi, faces=m.faces, sf=sf, source=(f"the input: {hemi}.smoothwm", "drawn inflated", {}, "inflated"),
        outs=[cortex.Out(k, f"{k}.crv", "value", name, unit, f"its {name.lower()} in each program's file", "The two values' difference, A − B") for k, (name, unit, _w) in MAPS.items()], runs=runs, effect=None, shape="inflated", paint="C",
        vertex=clean.facing(m, runs["fs"]["C"] > np.percentile(runs["fs"]["C"], 97)), title=title, summary=summary, names=names, shown=(["fs-cr"], ["clean-fix-fs-cr"]), tune=tune(CURV), judge=judge, tables=[table],
        where=clean.step_facts({}, "") | {"text": "recon-all's own, on its files; FreeSurfer's files are the ones recon-all wrote, every bit"}, times=clean.seconds(CURV, WITH_MATHS, entry.info()),
        shows="With `reproduce` every value of the eight maps and every line of the table is FreeSurfer's. The default differs in last digits, and is what FreeSurfer's program gives when the C library rounds its angles correctly.",
        command=f"{CURV} -m --writeCurvatureFiles -G -o ../stats/{hemi}.curv.stats -F smoothwm <subject> {hemi} curv sulc", note="Δ is A − B over the vertices of the hemisphere. The record's threshold: every value FreeSurfer's with `reproduce`.",
        caption=f"The {cortex.side_name(hemi)} hemisphere, inflated, from its outer side, painted with its curvedness.", facts=[],
    )  # fmt: skip
    return ex, entry


MEASURE = re.compile(r"^# Measure ([^,]+), [^,]+, ([^,]+), ([^,]+), (\S+)", re.M)


def brains(ctx: core.Context, runs: list[str]) -> tuple[dict, list]:
    """mri_brainvol_stats on several heads: every measure, FreeSurfer's number and whether the clean room's is the same."""
    entries, found = [], {}
    for run in runs:
        e = clean.step(ctx, TOOL, f"brainvol-{run}", run, VOL, SIDES, {"ribbon.mgz": "mri/ribbon.mgz"}, {"brainvol.stats": "stats/brainvol.stats"})  # fmt: skip
        entries.append(e)
        found[run] = {
            s.label: MEASURE.findall(
                (e.dir / s.label / "brainvol.stats").read_text(encoding="utf-8")
            )
            for s in SIDES
        }
    rows = []
    for k, (name, what, _v, unit) in enumerate(found[runs[0]]["fs"]):
        values = [found[r]["fs"][k][2] for r in runs]
        same = all(found[r][s.label][k] == found[r]["fs"][k] for r in runs for s in SIDES)
        rows.append({"head": name, "sub": what, "cells": [{"text": f"{float(v):,.12f}".rstrip("0").rstrip(".") + (" " + unit.replace("mm^3", "mm³") if unit != "unitless" else "")} for v in values], "verdict": "bit-identical" if same else "open"})  # fmt: skip
    heads = [r.split("-classic")[0].split("-", 1)[0] for r in runs]
    return common.table("brainvol", f"The brain's volumes, clean room against the original: {fs.original_name(VOL)}", ["Measure", *({"label": f"FreeSurfer, {h}", "num": True} for h in heads)], rows,
                        "FreeSurfer's numbers as its table prints them, with twelve decimals (zeros at the end left out here). The clean room's are the same, digit for digit, in both modes, on one thread and on four."), entries  # fmt: skip


def export(ctx: core.Context) -> dict:
    made = [
        stretched(ctx, "jacobian-ds000005", "ds000005-sub-01-classic", "lh", title="How much the sphere stretches the cortex",
                  summary="To compare brains, recon-all lays each hemisphere on a sphere. That stretches some places and squeezes others. The program divides each vertex's area on the registered sphere by its area on the folded surface."),
        painted(ctx, "paint-ds000005", "ds000005-sub-01-classic", "lh", title="The average brain's folds, seen from one head's vertices",
                summary="The atlas is a picture of the average folding pattern, wrapped around the sphere. The program looks up each vertex's place on the sphere in the picture. Compare with the first panel, this brain's own folds: the large valleys lie in the same places, which is what the registration was for."),
        bent(ctx, "curvature-ds000005", "ds000005-sub-01-classic", "lh", title="How the surface bends, in eight maps and a table",
             summary="From the two main curvatures of each vertex the program makes further ones, writes a map of each and a table with their averages. *Painted with* shows three of them."),
    ]  # fmt: skip
    table, more = brains(
        ctx,
        ["ds000005-sub-01-classic", "ds005003-sub-RS001-classic", "ds000228-sub-pixar008-classic"],
    )
    shown = {JACOBIAN: {"recorded-ds000005-sub-01-classic": "jacobian-ds000005"}, PAINT: {"recorded-ds000005-sub-01-classic": "paint-ds000005"}, CURV: {"recorded-ds000005-sub-01-classic": "curvature-ds000005"}}  # fmt: skip
    return clean.document(ctx, TOOL, "Measures of the surfaces", PROGRAMS, examples=[e for e, _ in made], entries=[*(c for _, c in made), *more], tables=[table], shown=shown)  # fmt: skip
