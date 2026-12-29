# SPDX-License-Identifier: Apache-2.0
"""The scripts that complete recon-all's segmentation: FreeSurfer 8.2.0's seg2cc (the corpus callosum), defect2seg (where the
surfaces were corrected) and mergeseg (one segmentation put into another) beside their clean rooms."""

from __future__ import annotations

import colorsys

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_scripts as scripts
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_clean_room import ONE, SIDES, Call, Layer, Program

TOOL = "freesurfer-segmentation-scripts"
CC, DEFECTS, MERGE = "seg2cc", "defect2seg", "mergeseg"
PROGRAMS = [
    Program(CC, "freesurfer-seg2cc-clean-room", replica="freesurfer-seg2cc"),
    Program(DEFECTS, "freesurfer-defect2seg-clean-room", replica="freesurfer-defect2seg"),
    Program(MERGE, "freesurfer-mergeseg-clean-room", replica="freesurfer-mergeseg"),
]
PARTS = {
    251: "posterior",
    252: "middle posterior",
    253: "central",
    254: "middle anterior",
    255: "anterior",
}
HEADS = (
    "ds000005-sub-01",
    "ds000228-sub-pixar008",
    "ds002422-sub-02",
    "ds004173-sub-603309",
    "ds005003-sub-RS001",
    "ds005454-sub-16",
)


def callosum(ctx: core.Context, ex_id: str, run: str, *, title: str, summary: str, shows: str, view: str) -> tuple[dict, object]:  # fmt: skip
    head = run.split("-classic")[0]
    files = {"aseg.auto.mgz": "mri/aseg.auto.mgz", "cc_up.lta": "mri/transforms/cc_up.lta"}
    entry = clean.step(ctx, TOOL, f"{ex_id}", run, CC, SIDES, {"norm.mgz": "mri/norm.mgz", "aseg.auto_noCCseg.mgz": "mri/aseg.auto_noCCseg.mgz"}, files)  # fmt: skip

    def numbers(text: bytes) -> bytes:
        # (its first lines name the time and the folder)
        return b"\n".join(x for x in text.split(b"\n") if x[:1] != b"#" and not x.startswith(b"filename"))  # fmt: skip

    scripts.same_lines(entry, "cc_up.lta", numbers)
    own = {s.label: clean.read(entry.dir / s.label / "aseg.auto.mgz") for s in SIDES}
    changed = int(np.count_nonzero(own["fs"] != clean.read(entry.dir / "in" / "aseg.auto_noCCseg.mgz")))  # fmt: skip
    rows = [{"head": f"the {text} fifth", "sub": f"label {k}", "cells": [common.cell(int(np.count_nonzero(own[s] == k)), "count") for s in ("fs", "clean-fix")],
             "verdict": "bit-identical" if np.array_equal(own["fs"] == k, own["clean-fix"] == k) else "open"} for k, text in PARTS.items()]  # fmt: skip
    table = {"id": f"{ex_id}-parts", "title": "The five parts of the corpus callosum in voxels of 1 mm³, the clean room against the original",
             "columns": [{"label": "Part"}, {"label": "FreeSurfer", "num": True}, {"label": "clean room", "num": True}], "rows": rows, "note": "The script cuts the callosum into five parts of the same length along its main direction."}  # fmt: skip
    ex = clean.volumes(
        ctx, ex_id=ex_id, tool=TOOL, program=CC, entry=entry, sides=SIDES, head=head, base=Layer("norm", "norm.mgz", "an input: norm.mgz", "the brain, its brightness evened out"),
        layers=[Layer("before", "aseg.auto_noCCseg.mgz", "the input: aseg.auto_noCCseg.mgz", "the labels before the call", labels=True)], out="aseg.auto.mgz", title=title, summary=summary,
        shows=shows.format(changed=f"{changed:,}"), command=f"{CC} --s {head.split('-', 1)[1]}", view=view, plane="sagittal", caption="the crosshair in the corpus callosum.", unit="", first="before",
        at=lambda a: clean.most((a["fs"] >= 251) & (a["fs"] <= 255), "sagittal"), tables=[table],
        facts=[{"label": "What it changed", "text": f"{changed:,} voxels got another label; `cc_up.lta`, the turn that lays the callosum upright, holds FreeSurfer's numbers too"}],
    )  # fmt: skip
    return ex, entry


def cut(where) -> None:
    """The head's two volumes without their last slice: no cubes any more."""
    import nibabel as nib

    for path in sorted((where / "one/mri").iterdir()):
        held = nib.load(str(path)).slicer[:, :, :-1]
        held = nib.MGHImage(np.asanyarray(held.dataobj), held.affine, held.header)
        nib.save(held, str(path))


def no_cube(ctx: core.Context, ex_id: str, run: str, *, title: str, summary: str, shows: str) -> tuple[dict, object]:  # fmt: skip
    head = run.split("-classic")[0]
    names = ("aseg.auto_noCCseg", "norm")
    files = {f"one/mri/{n}.mgz": page.finished(run, f"mri/{n}.mgz") for n in names}
    out = "aseg.auto.mgz"
    call = Call((CC, "--s", "one"), files, {out: f"one/mri/{out}"}, prepare=cut)
    entry = clean.calls(ctx, TOOL, ex_id, f"{CC} on {run} without its last slice: FreeSurfer 8.2.0's script and LARMORX's clean room", call)  # fmt: skip
    own, was = clean.read(entry.dir / "fs" / out), clean.read(entry.dir / "in" / "one/mri/aseg.auto_noCCseg.mgz")  # fmt: skip
    changed = int(np.count_nonzero(own != was))
    ex = clean.volumes(
        ctx, ex_id=ex_id, tool=TOOL, program=CC, entry=entry, sides=clean.CALLED, head=head, base=Layer("norm", "one/mri/norm.mgz", "an input: norm.mgz", "the brain, its last slice taken off"),
        layers=[Layer("before", "one/mri/aseg.auto_noCCseg.mgz", "the input: aseg.auto_noCCseg.mgz", "the labels before the call", labels=True)], out=out, title=title, summary=summary,
        shows=shows.format(changed=f"{changed:,}"), command=f"{CC} --s <head>", view="slices", plane="sagittal", caption="the crosshair in the corpus callosum.", unit="", first="before",
        at=lambda a: clean.most((a["fs"] >= 251) & (a["fs"] <= 255), "sagittal"),
        facts=[{"label": "What it changed", "text": f"{changed:,} voxels got another label"}],
    )  # fmt: skip
    return ex, entry


def colours(labels) -> dict[str, list]:
    """A colour and a name for each defect: 1000 and its number on the left, 2000 on the right."""
    out = {}
    for v in sorted(int(v) for v in labels if v):
        side, k = ("left", v - 1000) if v < 2000 else ("right", v - 2000)
        r, g, b = colorsys.hsv_to_rgb((k * 0.381966) % 1, 0.75, 0.95)
        out[str(v)] = [int(255 * r), int(255 * g), int(255 * b), f"{side} hemisphere, defect {k}"]
    return out


def defects(ctx: core.Context, ex_id: str, run: str, *, title: str, summary: str, shows: str, view: str) -> tuple[dict, object]:  # fmt: skip
    head = run.split("-classic")[0]
    out = "surface.defects.mgz"
    points = [f"{h}.defects.pointset" for h in ("lh", "rh")]
    labels = [f"{h}.nofix.cortex.label" for h in ("lh", "rh")]
    files = {out: f"mri/{out}", **{p: f"surf/{p}" for p in points}, **{x: f"label/{x}" for x in labels}}  # fmt: skip
    entry = clean.step(ctx, TOOL, ex_id, run, DEFECTS, SIDES, {"brain.mgz": "mri/brain.mgz"}, files)
    for p in points:
        scripts.same_lines(entry, p)
    for x in labels:
        scripts.same_lines(entry, x, lambda b: b.split(b"\n", 1)[1])
    own = clean.read(entry.dir / "fs" / out)
    found = [int(v) for v in np.unique(own) if v]
    left = sum(v < 2000 for v in found)
    sizes = {v: int(np.count_nonzero(own == v)) for v in found}
    ex = clean.volumes(
        ctx, ex_id=ex_id, tool=TOOL, program=DEFECTS, entry=entry, sides=SIDES, head=head, base=Layer("brain", "brain.mgz", "the brain: brain.mgz", "the image the surfaces were made from, for orientation; not an input"), layers=[], out=out,
        title=title, summary=summary, shows=shows.format(left=left, right=len(found) - left, voxels=f"{sum(sizes.values()):,}"), command=f"{DEFECTS} --s {head.split('-', 1)[1]} --cortex", view=view, plane="coronal",
        caption="the crosshair in the largest defect.", unit="", colors=colours(found), at=lambda a: clean.most(a["fs"] == max(sizes, key=sizes.get), "coronal"), zoom=2,
        facts=[{"label": "The defects", "text": f"{left} on the left, {len(found) - left} on the right; the largest has {max(sizes.values()):,} voxels. The two sets of points and the two labels of the cortex that the script writes beside the volume are FreeSurfer's, every line"}],
    )  # fmt: skip
    return ex, entry


def merged(ctx: core.Context, ex_id: str, run: str, *, title: str, summary: str, shows: str) -> tuple[dict, object]:  # fmt: skip
    head = run.split("-classic")[0]
    files = {f"{n}.mgz": page.finished(run, f"mri/{n}.mgz") for n in ("aseg", "surface.defects", "brain")}  # fmt: skip
    call = Call((MERGE, "--src", "aseg.mgz", "--merge", "surface.defects.mgz", "--segid", "999", "--o", "marked.mgz"), files, {"marked.mgz": "marked.mgz"})  # fmt: skip
    entry = clean.calls(ctx, TOOL, ex_id, f"{MERGE} on {run}: FreeSurfer 8.2.0's script and LARMORX's clean room", call)  # fmt: skip
    own, was = (
        clean.read(entry.dir / "fs" / "marked.mgz"),
        clean.read(entry.dir / "in" / "aseg.mgz"),
    )
    changed = int(np.count_nonzero(own != was))
    colors = clean.colour_table(np.unique(np.concatenate([np.unique(own), np.unique(was)])))
    colors["999"] = [255, 60, 60, "where a surface was corrected"]
    ex = clean.volumes(
        ctx, ex_id=ex_id, tool=TOOL, program=MERGE, entry=entry, sides=clean.CALLED, head=head, base=Layer("brain", "brain.mgz", "the brain: brain.mgz", "for orientation; not an input"),
        layers=[Layer("before", "aseg.mgz", "the input: aseg.mgz", "the segmentation before", labels=True)], out="marked.mgz", title=title, summary=summary, shows=shows.format(changed=f"{changed:,}"),
        command=" ".join(call.argv), view="slices", plane="coronal", caption="the crosshair in a corrected place.", unit="", first="before", colors=colors, at=lambda a: clean.most(a["fs"] == 999, "coronal"),
        facts=[{"label": "What it changed", "text": f"{changed:,} voxels got the label 999; every other one keeps its own"}],
    )  # fmt: skip
    return ex, entry


def six_heads(ctx: core.Context) -> tuple[dict, list]:
    """The corpus callosum and the defects of six heads: FreeSurfer's volumes and the clean rooms'."""
    rows, entries = [], []
    for head in HEADS:
        run = f"{head}-classic"
        cc = clean.step(ctx, TOOL, f"heads-cc-{head}", run, CC, ONE, {"norm.mgz": "mri/norm.mgz"}, {"aseg.auto.mgz": "mri/aseg.auto.mgz"})  # fmt: skip
        de = clean.step(ctx, TOOL, f"heads-defects-{head}", run, DEFECTS, ONE, {"brain.mgz": "mri/brain.mgz"}, {"surface.defects.mgz": "mri/surface.defects.mgz"})  # fmt: skip
        a = {s.label: clean.read(cc.dir / s.label / "aseg.auto.mgz") for s in ONE}
        b = {s.label: clean.read(de.dir / s.label / "surface.defects.mgz") for s in ONE}
        same = all(np.array_equal(x[s.label], x["fs"]) for x in (a, b) for s in ONE)
        voxels = [int(((a[k] >= 251) & (a[k] <= 255)).sum()) for k in ("fs", "clean-fix")]
        found = [len(np.unique(b[k])) - 1 for k in ("fs", "clean-fix")]
        rows.append({"head": page.data_of(head)["dataset"].removeprefix("OpenNeuro "), "sub": page.HEADS[head], "cells": [common.cell(v, "count") for v in (*voxels, *found)], "verdict": "bit-identical" if same else "open"})  # fmt: skip
        entries += [cc, de]
    return {
        "id": "heads", "title": f"Six heads, the clean rooms against the original: {fs.ORIGINAL}",
        "columns": [{"label": "Head"}, {"label": "Corpus callosum, voxels: FreeSurfer", "num": True}, {"label": "clean room", "num": True}, {"label": "Defects: FreeSurfer", "num": True}, {"label": "clean room", "num": True}],
        "rows": rows, "note": "Counted here in each program's volumes. The verdict compares every voxel of both.",
    }, entries  # fmt: skip


def export(ctx: core.Context) -> dict:
    made = [
        callosum(ctx, "callosum-ds000005", "ds000005-sub-01-classic", view="volume", title="The corpus callosum found and cut into five",
                 summary="The labelling by the atlas knows no corpus callosum: its voxels are white matter of the left or the right side. The script turns the head until the two halves lie as mirror images, looks for the callosum in the middle slices, cuts it into five parts from back to front, and writes these labels into the segmentation.",
                 shows="{changed} voxels get another label, all of them the ones FreeSurfer gives."),
        no_cube(ctx, "no-cube-ds000005", "ds000005-sub-01-classic", title="The same head in a volume that is no cube",
                summary="recon-all's volumes are cubes of 256 voxels of 1 mm. For any other segmentation the script makes volumes that are, finds the callosum there, and brings its five labels back into the voxels it was given, one after the other. Here the last slice was taken off the head's volumes. This is not a call of recon-all.",
                shows="{changed} voxels get another label, all of them the ones FreeSurfer gives."),
        defects(ctx, "defects-ds000228", "ds000228-sub-pixar008-classic", view="volume", title="Where the surfaces of a child's brain were corrected",
                summary="The first surface around the white matter has faults: handles and holes where the image is noisy or the segmentation wrong. recon-all repairs them, and an operator may want to see where. The script writes the faults of both hemispheres into one volume, each with its own number, and as lists of points for a viewer.",
                shows="{left} defects on the left and {right} on the right, {voxels} voxels, every one FreeSurfer's."),
        merged(ctx, "marked-ds000228", "ds000228-sub-pixar008-classic", title="The same places marked in the segmentation",
               summary="The small script behind several of recon-all's steps: wherever the second volume holds something, it takes the place of the first one's label. Here every defect gets one label, 999, in the child's segmentation. This is not a call of recon-all.",
               shows="{changed} voxels get the label, the same ones in both volumes."),
    ]  # fmt: skip
    table, entries = six_heads(ctx)
    shown = {CC: {"head-ds000005-sub-01-classic": "callosum-ds000005"}, DEFECTS: {"head-ds000228-sub-pixar008-classic": "defects-ds000228"}}  # fmt: skip
    return clean.document(ctx, TOOL, f"{CC}, {DEFECTS} and {MERGE}", PROGRAMS, examples=[e for e, _ in made], entries=[*(c for _, c in made), *entries], tables=[table], shown=shown, times=scripts.TIMES)  # fmt: skip
