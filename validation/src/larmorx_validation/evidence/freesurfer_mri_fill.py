# SPDX-License-Identifier: Apache-2.0
"""mri_fill's evidence page: the white matter as two solid halves, FreeSurfer 8.2.0's way, its replica and its clean
room, on recon-all's own calls. Beside them stands the same white matter with each voxel on the side of its own label,
so that one sees what the program does beyond looking the labels up."""

from __future__ import annotations

from dataclasses import replace

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL = "freesurfer-mri-fill"
PROGRAM = "mri_fill"
ORIGINAL = fs.original_name(PROGRAM)
REPLICA_RECORD = "freesurfer-mri-fill"
CLEAN_RECORD = "freesurfer-fill"
SIDES = [
    Side("fs", "original", 4),
    Side("fs-1", "original", 1, recording="{}-1thread"),
    Side("replica-fix", "replica", 4, "fix"),
    Side("replica", "replica", 4),
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
    Side("clean-1", "clean-room", 1),
]
IN, OUT = "wm.mgz", "filled.mgz"
ON = 5  # a voxel of the input is white matter from this value on
LEFT, RIGHT, NONE = (
    255,
    127,
    64,
)  # the program's two values; a label without a side, in the comparison volume
LEFT_LABELS = (2, 3, 4, 5, 7, 8, 10, 11, 12, 13, 17, 18, 19, 20, 25, 26, 27, 28, 30, 31, *range(32, 40), 78, 81)  # fmt: skip
RIGHT_LABELS = (41, 42, 43, 44, 46, 47, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 62, 63, *range(64, 72), 79, 82)  # fmt: skip
#: name, labels, what becomes of them
STRUCTURES = (
    ("White matter, left", (2, 78), "the left half"),
    ("White matter, right", (41, 79), "the right half"),
    ("Corpus callosum", (251, 252, 253, 254, 255), "belongs to neither side: each voxel goes to the nearer one"),
    ("Dark spots in the white matter", (77, 80), "without a side of their own: to the nearer one"),
    ("Ventricles and deep grey nuclei, left", (4, 5, 10, 11, 12, 13, 26, 28, 30, 31), "inside the left surface"),
    ("Ventricles and deep grey nuclei, right", (43, 44, 49, 50, 51, 52, 58, 60, 62, 63), "inside the right surface"),
    ("Cortex, hippocampus and amygdala, left", (3, 17, 18), "voxels of the border, on the left"),
    ("Cortex, hippocampus and amygdala, right", (42, 53, 54), "voxels of the border, on the right"),
    ("Brain stem", (16,), "taken out: it hangs on both halves"),
    ("Cerebellum", (7, 8, 46, 47), "taken out; the program before left almost nothing of it"),
    ("The third and fourth ventricle, and between them", (14, 15, 24, 72, 85), "to the nearer side"),
    ("No label", (0,), ""),
)  # fmt: skip


def step(ctx: core.Context, run: str, sides: list[Side]):
    sides = [replace(s, recording=s.recording.format(run)) for s in sides]
    return fcache.entry(ctx.figures_context(), TOOL, f"fill-{run}", f"recon-all's {PROGRAM} call on {run}: FreeSurfer 8.2.0's program and LARMORX's ports",
                        fs.compute(run, PROGRAM, sides, {f: f"mri/{f}" for f in (IN, "brain.mgz", "aseg.presurf.mgz")},
                                   {OUT: f"mri/{OUT}", "ponscc.cut.log": "scripts/ponscc.cut.log"}))  # fmt: skip


def by_structure(ex_id: str, seg: np.ndarray, wm: np.ndarray, out: np.ndarray) -> dict:
    """What becomes of each structure's voxels."""
    was, left, right = wm >= ON, out == LEFT, out == RIGHT
    parts = [was, was & left, was & right, was & ~left & ~right, ~was & (left | right)]
    rows, told = [], np.zeros(len(parts), dtype=np.int64)
    for name, labels, why in STRUCTURES:
        m = np.isin(seg, labels)
        n = [int(np.count_nonzero(m & v)) for v in parts]
        told += n
        if any(n):
            rows.append({"head": name, "sub": why, "cells": [{"v": v, "fmt": "count"} for v in n]})
    total = [int(np.count_nonzero(v)) for v in parts]
    rest = [t - int(k) for t, k in zip(total, told, strict=True)]
    if any(rest):
        rows.append({"head": "Other labels", "sub": "", "cells": [{"v": v, "fmt": "count"} for v in rest]})  # fmt: skip
    rows.append({"head": "Together", "sub": "", "class": "is-total", "cells": [{"v": v, "fmt": "count"} for v in total]})  # fmt: skip
    return {"id": f"{ex_id}-structures", "title": f"What becomes of the white matter, structure by structure: {ORIGINAL}",
            "columns": [{"label": "The segmentation's label"}, *({"label": x, "num": True} for x in ("White matter before", "In the left half", "In the right half", "Taken out", "Filled in"))],
            "rows": rows, "note": f"Voxels of 1 mm³, counted in the files (`{IN}`, `{OUT}`, `aseg.presurf.mgz`)."}  # fmt: skip


def example(ctx: core.Context, ex_id: str, run: str, *, title: str, summary: str, shows: str, view: str, plane: str, at_label: tuple[int, ...],
            caption: str, before: str = "") -> tuple[dict, object, str]:  # fmt: skip
    """``before``: the voxels filled in an example shown above, for this one's text."""
    import nibabel as nib
    from scipy import ndimage

    from larmorx_validation.evidence import example as exm

    sides = SIDES
    entry = step(ctx, run, sides)
    info, d, head = entry.info(), entry.dir, page.head_of(run)

    def read(p):
        return np.asanyarray(nib.load(str(p)).dataobj)

    img = nib.load(str(d / "fs" / OUT))
    arrays = {s.label: read(d / s.label / OUT) for s in sides}
    wm, brain, seg = (read(d / "in" / f) for f in (IN, "brain.mgz", "aseg.presurf.mgz"))
    seg = np.rint(seg).astype(int)
    log = (d / "fs" / "ponscc.cut.log").read_bytes()
    if any((d / s.label / "ponscc.cut.log").read_bytes() != log for s in sides):
        raise ValueError(f"{run}: another log of the cuts")
    own = np.where(wm >= ON, NONE, 0).astype(wm.dtype)
    own[(wm >= ON) & np.isin(seg, LEFT_LABELS)] = LEFT
    own[(wm >= ON) & np.isin(seg, RIGHT_LABELS)] = RIGHT
    region = ndimage.binary_dilation(brain > 0, iterations=2)
    grid = core.Grid.around(img, region)
    ex = exm.Example(ctx, grid, region, view=view)
    out, window = (
        "volume",
        {
            "volume": {
                "on": "brain",
                "window": [0.0, 160.0],
                "tints": {str(RIGHT): "second", str(NONE): "third"},
            }
        },
    )
    ex.add(exm.Panel("brain", "input", "an input: brain.mgz", "the brain, white matter at 110", {"all": brain}))  # fmt: skip
    ex.add(exm.Panel("own", "input", f"the input: {IN}, by its labels", f"for comparison: each voxel of the white matter on its label's side, {LEFT} left and {RIGHT} right; {NONE} where the label has no side", {out: own}, overlay=window))  # fmt: skip
    for s in sides:
        name, sub = fs.label(PROGRAM, s)
        ex.add(exm.Panel(s.label, "original" if s.who == "original" else "larmorx", name, sub, {out: arrays[s.label]}, overlay=window))  # fmt: skip
    diffs = fs.comparisons(PROGRAM, sides, "fs")
    effect = {"id": "fs-own", "a": "fs", "b": "own", "kind": "effect", "label": f"{ORIGINAL} − its input by the labels", "port": "original", "links": [], "verdict": None,
              "role_label": "the original against its input: what the program changed"}  # fmt: skip
    diffs.append(effect)
    outputs = [{"id": out, "label": OUT, "unit": ""}]
    common.compare_all(ex, diffs, outputs)
    same = common.identical(diffs)
    fs.exact_verdicts(diffs[:-1], same, f"`{OUT}`", PROGRAM)
    table = by_structure(ex_id, seg, wm, arrays["fs"])
    _was, left, right, gone, filled = (c["v"] for c in table["rows"][-1]["cells"])
    effect["reason"] = f"What the program does beyond looking up each voxel's label: it takes {gone:,} voxels out (blue), fills holes of {filled:,} voxels in all (apricot) and gives a side to those whose label has none."  # fmt: skip
    effect["range"] = {out: 255.0}
    # in the slice with the most of the label's changed voxels, the one with the most of its kind around it
    s = exm.PLANE_AXES[plane][0]
    of = grid.take(np.isin(seg, at_label) & (arrays["fs"].astype(int) != own))
    k = int(np.argmax(of.sum(axis=tuple(i for i in range(3) if i != s))))
    flat = np.take(of, k, axis=s)
    around = np.where(flat, ndimage.uniform_filter(flat.astype(np.float32), 9), 0)
    at = [int(v) for v in np.unravel_index(int(np.argmax(around)), around.shape)]
    at.insert(s, k)
    default = {
        "output": out, "plane": plane, "voxel": at, "panels": ["brain", "own", "fs", "replica-fix", "clean-fix"],
        "diffs": ["fs-own", "replica-fix-fs", "clean-fix-fs"], "compare": {"a": "own", "b": "fs"},
    }  # fmt: skip
    parts = common.finish(ctx, ex, diffs, outputs, default=default, window_panel="fs", input_windows={"brain": "zero"}, caption=caption)  # fmt: skip
    for p in parts["panels"]:
        side = next((s for s in sides if s.label == p["id"]), None)
        p["port"] = side.who if side else "input"
    ds = page.data_of(head)
    by = {x["id"]: x for x in diffs}
    ok = all(same[x["id"]] for x in diffs[:-1])
    told = {
        "left": f"{left:,}",
        "right": f"{right:,}",
        "gone": f"{gone:,}",
        "filled": f"{filled:,}",
        "before": before,
    }
    return {
        "id": ex_id, "title": title, "summary": summary,
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {page.HEADS[head]}; shown inside the brain, dilated by 2 voxels"},
            {"label": "Step", "text": f"recon-all's step {info['step'].split('-')[0].lstrip('0')} on this head ({info['recording'].replace(head + '-', '')} stream), its folder rebuilt as it was before the step"},
            {"label": "Command", "text": "`mri_fill -a ../scripts/ponscc.cut.log -xform transforms/talairach.lta -segmentation aseg.presurf.mgz -ctab SubCorticalMassLUT.txt wm.mgz filled.mgz`"},
            {"label": "The halves", "text": f"left {left + int(np.count_nonzero((wm < ON) & (arrays['fs'] == LEFT))):,} voxels ({LEFT}), right {right + int(np.count_nonzero((wm < ON) & (arrays['fs'] == RIGHT))):,} ({RIGHT}), each in one piece and without a hole; the log of the cuts is the same from every program"},
            {"label": "Seconds", "text": page.seconds(PROGRAM, sides, info)},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
            {"label": "Grid", "text": common.describe_grid(img, grid.shape).replace(" around the brain", "")},
        ],
        **parts,
        "chain": None, "tables": [table],
        "metrics_note": f"Δ is A − B in the units of `{OUT}` ({LEFT}: the left half; {RIGHT}: the right one; 0: neither), computed over all {img.shape[0] * img.shape[1] * img.shape[2]:,} voxels of the files, not only those shown. "
        "The records' threshold for both ports: every voxel FreeSurfer's.",
        "provenance": common.provenance(info, f"{TOOL}/{entry.case}", [ds]),
        "order": fs.order(parts["panels"], diffs, [["The original against its input: what the program changed", ["fs-own"]]]),
        "shows": {"text": shows.format(**told) + " Both ports give FreeSurfer's volume, every voxel, in both modes." if ok else "The outputs differ; see the metrics.",
                  "verdicts": [{"diff": f"{p}-fix-fs", "port": by[f"{p}-fix-fs"]["port"], "verdict": by[f"{p}-fix-fs"]["verdict"]} for p in ("replica", "clean")]},
    }, entry, told["filled"]  # fmt: skip


def examples(ctx: core.Context) -> tuple[list[dict], list]:
    adult = example(ctx, "fill-ds000005", "ds000005-sub-01-classic", title="recon-all's call on ds000005: one white matter, two halves", view="volume", plane="coronal", at_label=(16,),
                    caption="the crosshair in the brain stem, which the program takes out.",
                    shows="The two halves hang together at the corpus callosum and at the brain stem. The program cuts them apart, takes {gone} voxels out, nearly all of them the brain stem's, and fills the holes left in each half, {filled} voxels in all.",
                    summary="The second panel is the input with each voxel on the side its label names; sand on the left and blue on the right; apricot where the label has no side. The first difference panel shows what the program does to that: blue where it takes voxels out, apricot where it fills a hole or gives a side to a voxel that had none.")  # fmt: skip
    child = example(ctx, "fill-ds000228", "ds000228-sub-pixar008-classic", title="The cut through the corpus callosum: a child's head", view="slices", plane="axial", at_label=(251, 252, 253, 254, 255),
                    caption="the crosshair in the corpus callosum, whose voxels go to the nearer side.",
                    shows="The corpus callosum joins the two halves and belongs to neither. Each of its voxels goes to the side whose labelled voxels are nearer, so the cut runs along the middle.",
                    summary="The three slices go through the corpus callosum.")  # fmt: skip
    glioma = example(ctx, "fill-ds005003", "ds005003-sub-RS001-classic", title="The call on a brain with a glioma", view="slices", plane="coronal", at_label=(2, 3, 77, 78, 0), before=adult[2],
                     caption="the crosshair where the program changes most in the left half.",
                     shows="A tumour leaves gaps in the white matter that was found. The halves must be solid all the same: gaps that are closed all around are filled, {filled} voxels here against {before} in the adult above. A gap that opens to the outside stays, and the surface will go into it.",
                     summary="The same command on a head with a 70 ml frontal glioma.")  # fmt: skip
    made = [adult, child, glioma]
    return [m[0] for m in made], [m[1] for m in made]


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    exs, entries = examples(ctx)
    shown = {f"calls-{h}-classic": f"fill-{h.split('-')[0]}" for h in ("ds000005-sub-01", "ds000228-sub-pixar008", "ds005003-sub-RS001")}  # fmt: skip
    cases = page.merged(
        fs.cases_of(rep, "replica"),
        page.clean_cases(ctx, clean, CLEAN_RECORD, shown, "FreeSurfer's volume of {head}, every voxel, and its log of the cuts, in both modes, on one thread and on four"),
    )  # fmt: skip
    heads = page.heads_table(rep, clean, PROGRAM, "volume", "One call a run, in both streams. A call counts when the volume it writes holds FreeSurfer's values and header, every byte but the command line the file keeps, "
                             "when the log of the cuts is the same, and the exit status.", every="every call, both modes")  # fmt: skip
    return page.document(ctx, TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=exs, entries=entries, tables=[heads])  # fmt: skip
