# SPDX-License-Identifier: Apache-2.0
"""The registration of both hemispheres to the folding atlas and the cortex's label: FreeSurfer 8.2.0's scripts rca-surfreg and
label-cortex beside their clean rooms, on recon-all's own calls.

The registration's clean room by default takes a way of its own to the sphere (``mris_register``'s): it is judged by how far
FreeSurfer's own runs lie from each other when the last bits of their input change, or when another of its arctangents is used
(``validation/investigations/freesurfer-mris-register-compare``: ``e<k>``, ``a<k>``; its ``band.json``)."""

from __future__ import annotations

import json

import numpy as np

from larmorx_validation.evidence import core, surface
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_scripts as scripts
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence import freesurfer_surface as cortex
from larmorx_validation.evidence.freesurfer_clean_room import Program
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL = "freesurfer-surface-registration"
REG, LABEL = "rca-surfreg", "label-cortex"
PROGRAMS = [
    Program(REG, "freesurfer-rca-surfreg-clean-room", replica="freesurfer-rca-surfreg"),
    Program(LABEL, "freesurfer-label-cortex-clean-room", replica="freesurfer-label-cortex"),
]
COMPARE = "validation/investigations/freesurfer-mris-register-compare"
KEPT = "inputs/fs-register-compare"
#: The surface that the script asks the volume's labels at.
SOURCE = "white.preaparc"
OTHER = {
    "fs-e1": "the last bit of 1 % of the input's coordinates changed",
    "fs-e2": "the last bit of another 1 % changed",
}


def spread(ctx: core.Context, head: str, hemi: str) -> tuple[float, float, int]:
    """The smallest and the largest average distance (mm along the sphere) between two of FreeSurfer's twelve runs of one registration:
    the recorded one, six with the input's last bits changed, five with its exact arctangent."""
    runs = json.loads((ctx.repo / COMPARE / "band.json").read_text(encoding="utf-8"))[f"{head} {hemi}"]  # fmt: skip
    far = [r["registered"]["mean"] for k, r in runs.items() if all(x[0] in "ea" for x in k.split("~"))]  # fmt: skip
    if len(far) != 66:
        raise ValueError(f"{head} {hemi}: {len(far)} pairs, not 66")
    return min(far), max(far), len(far)


def registration(ctx: core.Context, ex_id: str, run: str, hemi: str, *, title: str, summary: str, shows: str) -> tuple[dict, object]:  # fmt: skip
    head = run.split("-classic")[0]
    name = head.split("-", 1)[1]
    sides = [
        Side("fs", "original", 4),
        Side("fs-1", "original", 1, recording=f"{run}-1thread"),
        *(Side(f"fs-{v}", "original", 1, file=f"{KEPT}/{head}/{v}/{hemi}/{name}/surf") for v in ("e1", "e2")),
        Side("clean-fix", "clean-room", 4, "fix"),
        Side("clean", "clean-room", 4),
        Side("clean-1", "clean-room", 1, "fix"),
    ]  # fmt: skip
    ball, sulc = f"{hemi}.sphere", f"{hemi}.sulc"
    inputs = {n: f"surf/{n}" for n in (ball, sulc, f"{hemi}.smoothwm")}
    out = f"{hemi}.sphere.reg"
    entry = fcache.entry(ctx.figures_context(), TOOL, f"{ex_id}-{hemi}", f"recon-all's {REG} call on {run}, the {cortex.side_name(hemi)} hemisphere: FreeSurfer 8.2.0's script and LARMORX's clean room",
                         fs.compute(run, REG, sides, inputs, {out: f"surf/{out}"}))  # fmt: skip
    d = entry.dir
    start, faces = fs.surface(d / "in" / ball)
    white, _ = fs.surface(d / "in" / f"{hemi}.smoothwm")
    inflated, _ = fs.surface(page.finished(run, f"surf/{hemi}.inflated"))
    fold = fs.curvature(d / "in" / sulc)
    runs = {}
    for s in sides:
        x, f = fs.surface(d / s.label / out)
        if not np.array_equal(f, faces):
            raise ValueError(f"{run}: {s.label}: other faces")
        runs[s.label] = {"position": x.reshape(-1)}
    sf = surface.Surface(ctx, hemi, faces, compact=True)
    sf.shape("own", "Its sphere", None, ball=True)
    sf.shape("inflated", "Inflated", scripts.drawn(inflated))
    sf.shape("white", "Folded", white)
    sf.paint("folds", "Folds", fold, float(np.percentile(np.abs(fold), 90)), "folds", "mm", "the sulcal depth recon-all measured, valleys dark")  # fmt: skip
    least, most, pairs = spread(ctx, head, hemi)
    own = runs["fs"]["position"].reshape(-1, 3).astype(np.float64)
    far = {k: np.linalg.norm(runs[k]["position"].reshape(-1, 3) - own, axis=1) for k in ("clean-fix", "fs-e1", "fs-e2")}  # fmt: skip

    def tune(diffs: list[dict]) -> list[dict]:
        for x in diffs:
            if x["a"] in OTHER:
                x["label"] = f"{fs.original_name(REG)}: {OTHER[x['a']]} − recon-all's run"
                x["role_label"] = "the original against itself: the input's last bits"
        one = {"id": "clean-1-clean-fix", "a": "clean-1", "b": "clean-fix", "kind": "check", "label": "clean room: 1 thread − 4 threads", "role_label": "the clean room against itself: 1 and 4 threads",
               "port": "clean-room", "links": []}  # fmt: skip
        at = next(k for k, x in enumerate(diffs) if x["kind"] != "main")
        return [*diffs[:at], one, *diffs[at:]]

    def judge(x: dict) -> dict | None:
        if all(m["identical"] for m in x["metrics"].values()):
            return None
        mm = x["maps"]["position"]["mean"]
        if x["kind"] == "variability":
            return {"verdict": None, "reason": f"The yardstick: how far FreeSurfer's own answer moves when only the last bits of its input change: {mm:.2f} mm on average."}  # fmt: skip
        if x["id"] in ("clean-fix-fs", "clean-1-fs"):
            near = mm <= most
            return {"verdict": "within-variability" if near else "open", "reason": f"Another sphere, {mm:.2f} mm from FreeSurfer's on average. FreeSurfer's own twelve runs on this hemisphere, where nothing but the input's last bits or the way it works out "
                    f"an angle changed, lie {least:.2f} to {most:.2f} mm from each other ({pairs} pairs). The clean room works out the same sums in other ways and looks for the first turn from several places."}  # fmt: skip
        if x["kind"] == "check":
            return {"verdict": "within-variability", "reason": "`fix` works out the registration in the clean room's own ways, `reproduce` in FreeSurfer's, operation by operation; see the comparison with FreeSurfer."}  # fmt: skip
        return None

    names = {k: (fs.original_name(REG), f"{v}, 1 thread") for k, v in OTHER.items()}
    towards = surface.unit(runs["fs"]["position"].reshape(-1, 3)) @ surface.camera(hemi, "lateral")[2]  # fmt: skip
    vertex = int(np.argmax(np.where(towards > 0.75, far["clean-fix"], -1.0)))
    sec = fs.seconds(entry.info())
    said = {
        "mm": f"{far['clean-fix'].mean():.2f}", "e1": f"{far['fs-e1'].mean():.2f}", "e2": f"{far['fs-e2'].mean():.2f}", "least": f"{least:.2f}", "most": f"{most:.2f}",
        "moved": f"{np.linalg.norm(own - start, axis=1).mean():.0f}", "beyond": f"{surface.apart(own, start).mean():.0f}",
    }  # fmt: skip
    ex = cortex.example(
        ctx, ex_id=ex_id, program=REG, tool=TOOL, entry=entry, sides=sides, head=head, hemi=hemi, faces=faces, sf=sf,
        source=(f"the input: {ball}", "the hemisphere as a sphere, not yet turned towards the atlas", {"position": start.reshape(-1)}, "own"),
        outs=[cortex.Out("position", f"surf/{out}", "position", "Registered sphere", "mm", "where the vertex lies on the sphere", "How far apart the two runs put each vertex")],
        runs=runs, effect=(REG, "What the registration does: the whole sphere turns, then every fold is pushed and pulled towards the average one."),
        shape="own", paint="folds", vertex=vertex, title=title, summary=summary,
        shows=shows.format(**said),
        command=f"{REG} --s {name} --threads 4 --tif-path $FREESURFER_HOME/average --tif-name folding.atlas.acfb40.noaparc.i12.2016-08-02.tif",
        note=f"Distances in mm between the two places of each of the {len(start):,} vertices, on a sphere of 100 mm radius; the metrics count coordinates. The record's threshold: with `reproduce` every coordinate; by default the average distance.",
        caption=f"The {cortex.side_name(hemi)} hemisphere as a sphere, from its outer side, painted with its folds.",
        facts=[{"label": "The step", "text": f"both hemispheres in one call, the left one first; shown: the {cortex.side_name(hemi)}"}],
        tune=tune, judge=judge, names=names, shown=(["fs-e1"], ["fs-e1-fs"]),
        times=f"FreeSurfer's {REG}, both hemispheres: {sec['fs'] / 60:.0f} minutes on 4 threads and {sec['fs-1'] / 60:.0f} on one in recon-all's own runs. Both programs in turns: [speed](#speed)",
    )  # fmt: skip
    # (the run on one thread stands among the panels and comparisons that a reader opens)
    for part, one in (("panels", "clean-1"), ("diffs", "clean-1-fs")):
        ex["default"][part].remove(one)
        ex["poster"][part].pop(one)
    ex["poster"]["ranges"].pop("clean-1-fs")
    # (what the program changed is so much more that nothing else would be seen on its scale)
    ex["default"]["diffs"].remove("fs-in")
    for part in ("diffs", "ranges"):
        ex["poster"][part].pop("fs-in")
    ex["shows"]["verdicts"] = [v for v in ex["shows"]["verdicts"] if v["diff"] != "clean-1-fs"]
    ex["shows"]["text"] = shows.format(**said)
    ex["default"]["compare"] = {"a": "in", "b": "clean-fix"}
    if any(x["verdict"] == "open" for x in ex["diffs"]):
        raise ValueError(f"{ex_id}: an open difference")
    return ex, entry


def heads(ctx: core.Context) -> dict:
    """Every hemisphere with a measured spread: how far the clean room's default lies from FreeSurfer's (the record), beside FreeSurfer's own runs."""
    rec = {r["case"]: r for r in page.load(ctx, PROGRAMS[0].record)["results"]}
    band = json.loads((ctx.repo / COMPARE / "band.json").read_text(encoding="utf-8"))
    rows = []
    for key in band:
        head, hemi = key.split()
        far = rec[f"head-{head}-classic"]["measured"][f"{hemi}: mean distance along the sphere"]
        least, most, _ = spread(ctx, head, hemi)
        note = "" if far <= most else f"{far - most:.2f} mm beyond"
        rows.append({"head": f"{page.data_of(head)['dataset'].removeprefix('OpenNeuro ')}, {cortex.side_name(hemi)}", "sub": page.HEADS[head],
                     "cells": [{"v": far, "fmt": "sig"}, {"v": least, "fmt": "sig"}, {"v": most, "fmt": "sig"}, {"text": note}],
                     "verdict": "within-variability" if far <= most else "open"})  # fmt: skip
    return {
        "id": "heads", "title": f"The registered spheres on six heads, the clean room by default against the original: {fs.original_name(REG)}",
        "columns": [{"label": "Hemisphere"}, {"label": "clean room to FreeSurfer, mm", "num": True}, {"label": "two of FreeSurfer's own runs, nearest", "num": True}, {"label": "farthest", "num": True}, {"label": "Verdict"}],
        "rows": rows,
        "note": f"The average distance of a vertex's two places along a sphere of 100 mm radius. FreeSurfer's own runs: twelve a hemisphere, with the last bits of the input changed or another of its ways to work out an angle ([the open tool](repo:{COMPARE}/README.md)). "
        "The record's rule judges a hemisphere by one limit for all, 2.89 mm, which was set by FreeSurfer's runs too; a row beyond the spread of its own hemisphere stays open here. With `reproduce` the clean room's spheres are FreeSurfer's, every bit.",
    }  # fmt: skip


def cortex_label(ctx: core.Context, ex_id: str, run: str, hemi: str, *, title: str, summary: str, shows: str) -> tuple[dict, object]:  # fmt: skip
    count = len(clean.mesh(run, hemi).white)
    out = scripts.Value("label", f"label/{hemi}.cortex.label", "The cortex", "", scripts.label_of(count), "whether each program's label holds the vertex", colors=scripts.CORTEX)  # fmt: skip

    def facts(own: dict, entry) -> list[dict]:
        scripts.same_lines(entry, f"{hemi}.cortex.label", lambda b: b.split(b"\n", 1)[1])
        n = int(own["label"].sum())
        return [{"label": "The label", "text": f"{n:,} of {count:,} vertices, each with its coordinates; every line of the text is FreeSurfer's but the first, which names the folder"}]  # fmt: skip

    ex, entry = scripts.on_a_hemisphere(
        ctx, TOOL, LABEL, ex_id, run, hemi, 1 if hemi == "lh" else 2, [out], title=title, summary=summary, side="medial", facts=facts, source=SOURCE,
        shows=lambda own: shows.format(inside=f"{int(own['label'].sum()):,}", n=f"{count:,}"), command=f"{LABEL} --s {run.split('-classic')[0].split('-', 1)[1]} --{hemi}",
    )  # fmt: skip
    return ex, entry


def export(ctx: core.Context) -> dict:
    made = [
        registration(ctx, "surfreg-ds000005", "ds000005-sub-01-classic", "lh", title="The left hemisphere of ds000005 on the average folds",
                     summary="Everybody's folds differ, but the large ones have their place. The program first turns the sphere until the head's valleys lie best on the average valleys of 40 brains, then moves each vertex so that the folds fit still better, without crushing or tearing the surface.",
                     shows="The registration moves a vertex by {moved} mm on average, {beyond} mm of it beyond the turn of the whole sphere. The clean room's sphere lies {mm} mm from FreeSurfer's; FreeSurfer's own two runs shown here, with nothing but last bits of the input changed, lie {e1} and {e2} mm from it."),
        registration(ctx, "surfreg-ds005003", "ds005003-sub-RS001-classic", "lh", title="A hemisphere with a glioma",
                     summary="A tumour of about 70 ml pushes the folds of this frontal lobe aside. The average brain has no such folds, so the registration has less to hold on to, and its answer depends more on small things.",
                     shows="The clean room's sphere lies {mm} mm from FreeSurfer's. FreeSurfer's twelve runs on this hemisphere lie between {least} and {most} mm from each other."),
        cortex_label(ctx, "label-ds000005", "ds000005-sub-01-classic", "lh", title="The label of the cortex",
                     summary="The surface of a hemisphere is closed, so part of it runs where there is no cortex: through the corpus callosum and along the thalamus. The script asks the volume's labels at each vertex, and leaves that part out. Everything recon-all measures on the surface later is measured inside this label.",
                     shows="{inside} of {n} vertices are cortex, the same ones in both files."),
        cortex_label(ctx, "label-ds005003", "ds005003-sub-RS001-classic", "lh", title="The label on the hemisphere with a glioma",
                     summary="The tumour lies in the frontal lobe, on this same hemisphere.",
                     shows="{inside} of {n} vertices are cortex, the same ones in both files."),
    ]  # fmt: skip
    shown = {
        REG: {"head-ds000005-sub-01-classic": "surfreg-ds000005", "head-ds005003-sub-RS001-classic": "surfreg-ds005003"},
        LABEL: {"head-ds000005-sub-01-classic-lh": "label-ds000005", "head-ds005003-sub-RS001-classic-lh": "label-ds005003"},
    }  # fmt: skip
    return clean.document(ctx, TOOL, f"{REG} and {LABEL}", PROGRAMS, examples=[e for e, _ in made], entries=[c for _, c in made], tables=[heads(ctx)], shown=shown, times=scripts.TIMES)  # fmt: skip
