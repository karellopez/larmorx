# SPDX-License-Identifier: Apache-2.0
"""mri_segment's evidence page: the white matter FreeSurfer 8.2.0 finds in a normalised head by its brightness and its
shape, its replica and its clean room, on recon-all's own calls. What the program adds to a single threshold is shown
beside it: the same volume cut at the limit the program works out for the head."""

from __future__ import annotations

import re
from dataclasses import replace

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL = "freesurfer-mri-segment"
PROGRAM = "mri_segment"
ORIGINAL = fs.original_name(PROGRAM)
REPLICA_RECORD = "freesurfer-mri-segment"
CLEAN_RECORD = "freesurfer-segment"
SIDES = [
    Side("fs", "original", 4),
    Side("fs-1", "original", 1, recording="{}-1thread"),
    Side("replica-fix", "replica", 4, "fix"),
    Side("replica", "replica", 4),
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
    Side("clean-1", "clean-room", 1),
]
IN, OUT = "antsdn.brain.mgz", "wm.seg.mgz"
ON = 5  # a voxel is white matter from this value on
#: The labels of recon-all's segmentation, made before this step and not read by it: name, labels, what a surface around
#: the white matter needs there.
STRUCTURES = (
    ("White matter of the cerebrum", (2, 41, 85, 251, 252, 253, 254, 255), "wanted, all of it"),
    ("Dark spots in the white matter", (77, 78, 79, 80, 81, 82), "wanted, but too dark to be found: the next program fills them"),
    ("Cortex", (3, 42), "not wanted: the border runs through these voxels, so some are half white matter"),
    ("Deep grey nuclei", (9, 10, 11, 12, 13, 26, 27, 28, 48, 49, 50, 51, 52, 58, 59, 60), "thalamus, pallidum and ventral diencephalon are almost as bright; the next program fills them all"),
    ("Hippocampus and amygdala", (17, 18, 53, 54), "not wanted"),
    ("Brain stem", (16,), "as bright as white matter; cut off later"),
    ("Cerebellum", (7, 8, 46, 47), "taken out by the next program"),
    ("Ventricles and choroid plexus", (4, 5, 14, 15, 30, 31, 43, 44, 62, 63, 72), "dark; the next program fills them"),
    ("No label", (0,), "vessels, membranes and what the skull's removal left"),
)  # fmt: skip


def step(ctx: core.Context, run: str, sides: list[Side]):
    sides = [replace(s, recording=s.recording.format(run)) for s in sides]
    return fcache.entry(ctx.figures_context(), TOOL, f"segment-{run}", f"recon-all's {PROGRAM} call on {run}: FreeSurfer 8.2.0's program and LARMORX's ports",
                        fs.compute(run, PROGRAM, sides, {IN: f"mri/{IN}"}, {OUT: f"mri/{OUT}", "segment.dat": "mri/segment.dat"}))  # fmt: skip


def limits(text: str) -> dict[str, float]:
    """The head's own statistics, as the program writes them into ``segment.dat``."""
    wm, gm = (re.search(rf"{t}: ([\d.]+) \+- ([\d.]+)", text) for t in ("WM", "GM"))
    low = re.search(r"bottom of white matter range to ([\d.]+)", text)
    high = re.search(r"top of gray matter range to ([\d.]+)", text)
    return {"wm": float(wm[1]), "wm_sd": float(wm[2]), "gm": float(gm[1]), "gm_sd": float(gm[2]), "low": float(low[1]), "high": float(high[1])}  # fmt: skip


def by_structure(ex_id: str, seg: np.ndarray, cut: np.ndarray, found: np.ndarray, low: float) -> dict:  # fmt: skip
    """Of each structure's voxels, how many are called white matter: by one threshold, by the program."""
    rows, told = [], np.zeros(3, dtype=np.int64)

    def cells(n: list[int], share: bool = True) -> list[dict]:
        text = [{"v": n[0], "fmt": "count"}]
        for k in (1, 2):
            text.append({"v": n[k], "fmt": "count"})
            text.append({"text": f"{100 * n[k] / n[0]:.0f} %" if share and n[0] else ""})
        return text

    for name, labels, why in STRUCTURES:
        m = np.isin(seg, labels)
        n = [int(np.count_nonzero(m & v)) for v in (np.ones_like(cut), cut, found)]
        told += n
        if n[1] or n[2]:
            rows.append({"head": name, "sub": why, "cells": cells(n, share=name != "No label")})
    total = [int(seg.size), int(np.count_nonzero(cut)), int(np.count_nonzero(found))]
    rest = [t - int(k) for t, k in zip(total, told, strict=True)]
    if rest[1] or rest[2]:
        rows.append({"head": "Other labels", "sub": "", "cells": cells(rest, share=False)})
    rows.append({"head": "Together", "sub": "", "class": "is-total", "cells": cells(total, share=False)})  # fmt: skip
    return {"id": f"{ex_id}-structures", "title": f"What is called white matter, structure by structure: one threshold and {ORIGINAL}",
            "columns": [{"label": "The segmentation's label"}, {"label": "Voxels", "num": True}, {"label": f"at or above {low:g}", "num": True}, {"label": "of them", "num": True},
                        {"label": "found by the program", "num": True}, {"label": "of them", "num": True}],
            "rows": rows, "note": f"Voxels of 1 mm³, counted in the files (`{IN}`, `{OUT}`, and the segmentation recon-all has made by then, `aseg.presurf.mgz`: `mri_segment` does not look at it)."}  # fmt: skip


def example(ctx: core.Context, ex_id: str, run: str, *, title: str, summary: str, shows: str, view: str, plane: str, sides: list[Side],
            through: tuple | None = None, before: dict | None = None) -> tuple[dict, object, dict]:  # fmt: skip
    """``before``: the numbers of an example shown above, for this one's text ("share_before")."""
    import nibabel as nib
    from scipy import ndimage

    from larmorx_validation.evidence import example as exm

    entry = step(ctx, run, sides)
    info, d, head = entry.info(), entry.dir, page.head_of(run)

    def read(p):
        return np.asanyarray(nib.load(str(p)).dataobj)

    img = nib.load(str(d / "fs" / OUT))
    arrays = {s.label: read(d / s.label / OUT) for s in sides}
    brain = read(d / "in" / IN)
    seg = np.rint(read(page.finished(run, "mri/aseg.presurf.mgz"))).astype(int)
    own = limits((d / "fs" / "segment.dat").read_text(encoding="utf-8"))
    if any((d / s.label / "segment.dat").read_bytes() != (d / "fs" / "segment.dat").read_bytes() for s in sides):  # fmt: skip
        raise ValueError(f"{run}: another segment.dat")
    cut = np.where(brain >= own["low"], brain, 0).astype(brain.dtype)
    region = ndimage.binary_dilation(brain > 0, iterations=2)
    grid = core.Grid.around(img, region)
    ex = exm.Example(ctx, grid, region, view=view)
    out, window = "volume", {"volume": {"on": "brain", "window": [0.0, 160.0]}}
    ex.add(exm.Panel("brain", "input", f"the input: {IN}", "the normalised brain, noise taken out, white matter near 110", {"all": brain}))  # fmt: skip
    ex.add(exm.Panel("cut", "input", f"for comparison: one threshold, {own['low']:g}", "every voxel at least this bright, drawn over the brain: the limit the program works out for this head, and nothing else", {out: cut}, overlay=window))  # fmt: skip
    for s in sides:
        name, sub = fs.label(PROGRAM, s)
        ex.add(exm.Panel(s.label, "original" if s.who == "original" else "larmorx", name, sub, {out: arrays[s.label]}, overlay=window))  # fmt: skip
    diffs = fs.comparisons(PROGRAM, sides, "fs")
    effect = {"id": "fs-cut", "a": "fs", "b": "cut", "kind": "effect", "label": f"{ORIGINAL} − one threshold", "port": "original", "links": [], "verdict": None,
              "role_label": "the original against one threshold: what its other steps do"}  # fmt: skip
    diffs.append(effect)
    outputs = [{"id": out, "label": OUT, "unit": ""}]
    common.compare_all(ex, diffs, outputs)
    same = common.identical(diffs)
    fs.exact_verdicts(diffs[:-1], same, f"`{OUT}`", PROGRAM)
    found, above = arrays["fs"] >= ON, cut >= ON
    more, less = (int(np.count_nonzero(v)) for v in (found & ~above, above & ~found))
    effect["reason"] = f"Against one threshold, the program leaves {less:,} voxels out (blue) and takes {more:,} darker ones in (apricot)."  # fmt: skip
    effect["range"] = {out: 120.0}
    if through:
        at = [int(v) for v in np.rint(np.linalg.inv(grid.affine()) @ [*through, 1])[:3]]
    else:  # in the slice where most of the cortex is left out, the voxel of it with the most of its kind around it
        s = exm.PLANE_AXES[plane][0]
        gone = grid.take(above & ~found & np.isin(seg, (3, 42)))
        k = int(np.argmax(gone.sum(axis=tuple(i for i in range(3) if i != s))))
        flat = np.take(gone, k, axis=s)
        around = np.where(flat, ndimage.uniform_filter(flat.astype(np.float32), 9), 0)
        at = [int(v) for v in np.unravel_index(int(np.argmax(around)), around.shape)]
        at.insert(s, k)
    default = {
        "output": out, "plane": plane, "voxel": at, "panels": ["brain", "cut", "fs", "replica-fix", "clean-fix"],
        "diffs": ["fs-cut", "replica-fix-fs", "clean-fix-fs"], "compare": {"a": "cut", "b": "fs"},
    }  # fmt: skip
    caption = "the crosshair " + ("in the tumour." if through else "on a bright voxel of the cortex that the program leaves out, in the slice with most of them.")  # fmt: skip
    parts = common.finish(ctx, ex, diffs, outputs, default=default, window_panel="fs", input_windows={"brain": "zero"}, caption=caption)  # fmt: skip
    for p in parts["panels"]:
        side = next((s for s in sides if s.label == p["id"]), None)
        p["port"] = side.who if side else "input"
    ds = page.data_of(head)
    by = {x["id"]: x for x in diffs}
    ok = all(same[x["id"]] for x in diffs[:-1])
    table = by_structure(ex_id, seg, above, found, own["low"])
    drawn = [int(np.count_nonzero(arrays["fs"] == v)) for v in (200, 210, 230)]
    white = np.isin(seg, STRUCTURES[0][1])
    of = [100 * np.count_nonzero(white & v) / np.count_nonzero(white) for v in (above, found)]
    told = {"cut": f"{np.count_nonzero(above):,}", "less": f"{less:,}", "dark": f"{100 - of[0]:.0f}", "share": f"{of[1]:.0f}"}  # fmt: skip
    told |= {f"{k}_before": v for k, v in (before or {}).items()}
    return {
        "id": ex_id, "title": title, "summary": summary,
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {page.HEADS[head]}; shown inside the brain, dilated by 2 voxels"},
            {"label": "Step", "text": f"recon-all's step {info['step'].split('-')[0].lstrip('0')} on this head ({info['recording'].replace(head + '-', '')} stream), its folder rebuilt as it was before the step"},
            {"label": "Command", "text": f"`{PROGRAM} -wsizemm 13 -mprage {IN} {OUT}`"},
            {"label": "The head's own limits", "text": f"white matter {own['wm']:g} ± {own['wm_sd']:g}, grey matter {own['gm']:g} ± {own['gm_sd']:g}: brighter than {own['high']:g} is white, darker than {own['low']:g} is not, and what lies between is decided by its surroundings (`segment.dat`, the same from every program)"},
            {"label": "White matter", "text": f"{int(np.count_nonzero(found)):,} voxels; {sum(drawn[:2]):,} of them added to thicken thin sheets (200 and 210) and {drawn[2]:,} to join voxels that met at an edge or a corner only (230)"},
            {"label": "Seconds", "text": page.seconds(PROGRAM, sides, info)},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
            {"label": "Grid", "text": common.describe_grid(img, grid.shape).replace(" around the brain", "")},
        ],
        **parts,
        "chain": None, "tables": [table],
        "metrics_note": f"Δ is A − B in the units of `{OUT}` (0: no white matter; else the voxel's brightness, or 200, 210 and 230 where the program added one), computed over all {img.shape[0] * img.shape[1] * img.shape[2]:,} voxels of the files, "
        "not only those shown. The records' threshold for both ports: every voxel FreeSurfer's.",
        "provenance": common.provenance(info, f"{TOOL}/{entry.case}", [ds]),
        "order": fs.order(parts["panels"], diffs, [["The original against one threshold: what its other steps do", ["fs-cut"]]]),
        "shows": {"text": shows.format(**told) + " Both ports give FreeSurfer's volume, every voxel, in both modes." if ok else "The outputs differ; see the metrics.",
                  "verdicts": [{"diff": f"{p}-fix-fs", "port": by[f"{p}-fix-fs"]["port"], "verdict": by[f"{p}-fix-fs"]["verdict"]} for p in ("replica", "clean")]},
    }, entry, told  # fmt: skip


def examples(ctx: core.Context) -> tuple[list[dict], list]:
    adult = example(ctx, "segment-ds000005", "ds000005-sub-01-classic", title="recon-all's call on ds000005: white matter by brightness, then by shape", view="volume", plane="coronal", sides=SIDES,
                    shows="One threshold calls {cut} voxels white matter, and many of them lie in the cortex: a voxel that holds some of both tissues can be as bright as poor white matter. The program looks at each doubtful voxel's surroundings and leaves {less} of them out.",
                    summary="The program works out two limits from the head itself. Between them brightness alone does not decide: a voxel is compared with the ones around it, first in a cube of 13 mm, then in the flat sheet through it along which the brightness changes least. "
                    "The first difference panel shows what that does to a plain threshold: blue where bright voxels are left out, apricot where darker ones are taken in.")  # fmt: skip
    child = example(ctx, "segment-ds000228", "ds000228-sub-pixar008-classic", title="The call on a child of three and a half years", view="slices", plane="coronal", sides=SIDES, before=adult[2],
                    shows="In this child's scan {dark} % of the voxels that recon-all's segmentation calls white matter are darker than the program's limit (in the adult above {dark_before} %). It finds {share} % of them, against {share_before} % in the adult.",
                    summary="The same command; the limits are this head's own. The surfaces do not end where this volume does: they start from it and are then moved to the border in the image.")  # fmt: skip
    glioma = example(ctx, "segment-ds005003", "ds005003-sub-RS001-classic", title="The call on a brain with a glioma", view="slices", plane="axial", sides=SIDES, through=(-24.4, 40.0, 45.0),
                     shows="The program knows brightness and shape, not anatomy: the parts of the tumour that are as bright as white matter are called white matter, the darker ones are not.",
                     summary="The three slices go through the tumour, a 70 ml frontal glioma.")  # fmt: skip
    made = [adult, child, glioma]
    return [m[0] for m in made], [m[1] for m in made]


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    exs, entries = examples(ctx)
    shown = {f"calls-{h}-classic": f"segment-{h.split('-')[0]}" for h in ("ds000005-sub-01", "ds000228-sub-pixar008", "ds005003-sub-RS001")}  # fmt: skip
    cases = page.merged(
        fs.cases_of(rep, "replica"),
        page.clean_cases(ctx, clean, CLEAN_RECORD, shown, "FreeSurfer's volume of {head}, every voxel, in both modes, on one thread and on four"),
    )  # fmt: skip
    heads = page.heads_table(rep, clean, PROGRAM, "volume", "One call a run, in both streams. A call counts when the volume it writes holds FreeSurfer's values and header, every byte but the command line the file keeps, "
                             "when `segment.dat` is the same, and the exit status.", every="every call, both modes")  # fmt: skip
    return page.document(ctx, TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=exs, entries=entries, tables=[heads])  # fmt: skip
