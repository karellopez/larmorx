# SPDX-License-Identifier: Apache-2.0
"""mri_edit_wm_with_aseg's evidence page: FreeSurfer 8.2.0's correction of the white matter by the
labelled structures, its replica and its clean room, on recon-all's own calls. The ports' default corrects a
slip of FreeSurfer's (FS-1237) that moves a few voxels of the hippocampus: the examples show where."""

from __future__ import annotations

from dataclasses import replace

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL = "freesurfer-mri-edit-wm-with-aseg"
PROGRAM = "mri_edit_wm_with_aseg"
ORIGINAL = fs.original_name(PROGRAM)
REPLICA_RECORD = "freesurfer-mri-edit-wm-with-aseg"
CLEAN_RECORD = "freesurfer-edit-wm"
REGISTER = "docs/findings/upstream-defects.md"
SIDES = [
    Side("fs", "original", 4),
    Side("fs-1", "original", 1, recording="{}-1thread"),
    Side("replica-fix", "replica", 4, "fix"),
    Side("replica", "replica", 4),
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
    Side("clean-1", "clean-room", 1),
]
#: FreeSurfer 8's stream was recorded on one thread count only
V8_SIDES = [s for s in SIDES if s.label != "fs-1"]
OUT = "wm.asegedit.mgz"
ON = 5  # a voxel is white matter from this value on
#: What the segmentation calls the voxels that change, in groups: name, labels, what the program does with them.
STRUCTURES = (
    ("Ventricles", (4, 5, 14, 15, 43, 44, 72), "filled: a surface around them would be a hole in the hemisphere"),
    ("Deep grey nuclei", (9, 10, 11, 12, 13, 26, 27, 28, 48, 49, 50, 51, 52, 58, 59, 60), "filled: thalamus, caudate, putamen, pallidum, accumbens, ventral diencephalon"),
    ("White matter", (2, 41, 85, 251, 252, 253, 254, 255), "gaps filled where the labels say white matter; the optic chiasm (85) taken out"),
    ("Dark spots in the white matter", (77, 78, 79, 80, 81, 82), "filled: lesions of the white matter are still white matter"),
    ("Hippocampus and amygdala", (17, 18, 53, 54), "their border with the white matter tidied"),
    ("Choroid plexus and vessels", (30, 31, 62, 63), "filled with the ventricles they lie in"),
    ("Cortex", (3, 42), "voxels beside the structures above"),
    ("Cerebellum and brain stem", (7, 8, 16, 46, 47), "taken out: the cerebellum gets no surface"),
    ("No label", (0,), "taken out: bright voxels outside the brain's structures"),
)  # fmt: skip


def step(ctx: core.Context, run: str, which: str, sides: list[Side], inputs: tuple[str, ...]):
    sides = [replace(s, recording=s.recording.format(run)) for s in sides]
    return fcache.entry(ctx.figures_context(), TOOL, f"edit-{run}", f"recon-all's {PROGRAM} call on {run}: FreeSurfer 8.2.0's program and LARMORX's ports",
                        fs.compute(run, which, sides, {f: f"mri/{f}" for f in inputs}, {OUT: f"mri/{OUT}"}))  # fmt: skip


def by_structure(ex_id: str, seg: np.ndarray, before: np.ndarray, after: np.ndarray) -> dict:
    """Which structures' voxels FreeSurfer turned on and off."""
    on, off = (before < ON) & (after >= ON), (before >= ON) & (after < ON)
    rows, told = [], 0
    for name, labels, why in STRUCTURES:
        m = np.isin(seg, labels)
        n = [int(np.count_nonzero(m & v)) for v in (on, off)]
        told += sum(n)
        if any(n):
            rows.append({"head": name, "sub": why, "cells": [{"v": v, "fmt": "count"} for v in n]})
    total = [int(np.count_nonzero(v)) for v in (on, off)]
    if sum(total) != told:
        rest = [t - sum(r["cells"][k]["v"] for r in rows) for k, t in enumerate(total)]
        rows.append({"head": "Other labels", "sub": "", "cells": [{"v": v, "fmt": "count"} for v in rest]})  # fmt: skip
    rows.append({"head": "Together", "sub": "", "class": "is-total", "cells": [{"v": v, "fmt": "count"} for v in total]})  # fmt: skip
    return {"id": f"{ex_id}-structures", "title": f"What it changed, structure by structure: {ORIGINAL} against its input",
            "columns": [{"label": "The segmentation's label"}, {"label": "Voxels turned on", "num": True}, {"label": "Voxels turned off", "num": True}],
            "rows": rows, "note": "Voxels of 1 mm³, counted in the files (`wm.seg.mgz`, `wm.asegedit.mgz`, `aseg.presurf.mgz`)."}  # fmt: skip


def verdicts(diffs: list[dict], same: dict[str, bool], arrays: dict[str, np.ndarray], seg: np.ndarray) -> dict:  # fmt: skip
    """FreeSurfer's voxels with ``reproduce``; by default the corrected ones (FS-1237)."""
    fs.exact_verdicts(diffs, same, f"`{OUT}`", PROGRAM)
    fixed = {}
    for x in diffs:
        if x["kind"] == "variability" or same[x["id"]] or x["a"] not in ("replica-fix", "clean-fix"):  # fmt: skip
            continue
        port = x["a"].removesuffix("-fix")
        if not same[f"{port}-fs"]:
            continue  # stays open
        d = arrays[x["a"]].astype(int) != arrays[x["b"]]
        n = int(np.count_nonzero(d))
        names = {17: "hippocampus", 53: "hippocampus", 18: "amygdala", 54: "amygdala"}
        where = sorted(
            {names.get(int(v), "beside them") for v in np.unique(seg[d])},
            key=lambda w: (w == "beside them", w),
        )
        fixed[x["a"]] = n
        x["verdict"] = "d13"
        x["links"] = [{"label": "FS-1237", "href": REGISTER}]
        x["reason"] = (f"{n} voxel{'' if n == 1 else 's'} of {d.size:,} ({' and '.join(where)}). Where FreeSurfer finds a gap on one side of a voxel, it fills the voxel on the other side; "
                       "the default fills the gap. With `reproduce` every voxel is FreeSurfer's.")  # fmt: skip
    return fixed


def example(ctx: core.Context, ex_id: str, run: str, *, title: str, summary: str, shows: str, view: str, plane: str, command: str, sides: list[Side],
            which: str = PROGRAM, inputs: tuple[str, ...] = ("wm.seg.mgz", "brain.mgz", "aseg.presurf.mgz"), at_correction: bool = False,
            through: tuple | None = None) -> tuple[dict, object]:  # fmt: skip
    import nibabel as nib
    from scipy import ndimage

    from larmorx_validation.evidence import example as exm

    entry = step(ctx, run, which, sides, inputs)
    info, d, head = entry.info(), entry.dir, page.head_of(run)

    def read(p):
        return np.asanyarray(nib.load(str(p)).dataobj)

    img = nib.load(str(d / "fs" / OUT))
    arrays = {s.label: read(d / s.label / OUT) for s in sides}
    wm, brain, seg = (read(d / "in" / f) for f in ("wm.seg.mgz", "brain.mgz", "aseg.presurf.mgz"))
    seg = np.rint(seg).astype(int)
    region = ndimage.binary_dilation(read(page.finished(run, "mri/brainmask.mgz")) > 0, iterations=2)  # fmt: skip
    grid = core.Grid.around(img, region)
    ex = exm.Example(ctx, grid, region, view=view)
    out, window = "volume", {"volume": {"on": "brain", "window": [0.0, 160.0]}}
    ex.add(exm.Panel("brain", "input", "an input: brain.mgz", "the brain, white matter at 110", {"all": brain}))  # fmt: skip
    ex.add(exm.Panel("wm", "input", "the input: wm.seg.mgz", "the white matter by its brightness alone, drawn over brain.mgz: the volume to correct", {"all": wm}, overlay=window))  # fmt: skip
    for s in sides:
        name, sub = fs.label(PROGRAM, s)
        ex.add(exm.Panel(s.label, "original" if s.who == "original" else "larmorx", name, sub, {out: arrays[s.label]}, overlay=window))  # fmt: skip
    diffs = fs.comparisons(PROGRAM, sides, "fs")
    effect = {"id": "fs-wm", "a": "fs", "b": "wm", "kind": "effect", "label": f"{ORIGINAL} − its input", "port": "original", "links": [], "verdict": None,
              "role_label": "the original against its input: what the program changed"}  # fmt: skip
    diffs.append(effect)
    outputs = [{"id": out, "label": OUT, "unit": ""}]
    common.compare_all(ex, diffs, outputs)
    same = common.identical(diffs)
    fixed = verdicts(diffs[:-1], same, arrays, seg)
    table = by_structure(ex_id, seg, wm, arrays["fs"])
    on, off = (c["v"] for c in table["rows"][-1]["cells"])
    effect["reason"] = f"What the program does to this head: it turns {on:,} voxels on (apricot) and {off:,} off (blue)."  # fmt: skip
    effect["range"] = {out: 250.0}
    if fixed and len({arrays[k].tobytes() for k in ("replica-fix", "clean-fix")}) != 1:
        raise ValueError(f"{run}: the two ports correct other voxels")
    if through:
        at = [int(v) for v in np.rint(np.linalg.inv(grid.affine()) @ [*through, 1])[:3]]
    elif at_correction:
        shown = grid.take(arrays["replica-fix"].astype(int) != arrays["fs"])
        at = [int(v) for v in np.argwhere(shown)[len(np.argwhere(shown)) // 2]]
    else:  # in the slice where most changes, the middle of the largest filled piece
        s = exm.PLANE_AXES[plane][0]
        filled = grid.take((wm < ON) & (arrays["fs"] >= ON))
        k = int(np.argmax(filled.sum(axis=tuple(i for i in range(3) if i != s))))
        depth = ndimage.distance_transform_edt(np.take(filled, k, axis=s))
        at = [int(v) for v in np.unravel_index(int(np.argmax(depth)), depth.shape)]
        at.insert(s, k)
    default = {
        "output": out, "plane": plane, "voxel": at, "panels": ["brain", "wm", "fs", "replica-fix", "clean-fix"],
        "diffs": ["fs-wm", "replica-fix-fs", "clean-fix-fs"], "compare": {"a": "fs", "b": "replica-fix"} if at_correction else {"a": "wm", "b": "fs"},
        **({"zoom": 5} if at_correction else {}),  # it is about a few voxels
    }  # fmt: skip
    caption = "the crosshair " + ("in the tumour." if through else "on a voxel that the default corrects (FS-1237)." if at_correction else "in a structure the program filled.")  # fmt: skip
    parts = common.finish(ctx, ex, diffs, outputs, default=default, window_panel="fs", input_windows={"brain": "zero"}, caption=caption)  # fmt: skip
    for p in parts["panels"]:
        side = next((s for s in sides if s.label == p["id"]), None)
        p["port"] = side.who if side else "input"
    ds = page.data_of(head)
    volume = [int(np.count_nonzero(v >= ON)) for v in (wm, arrays["fs"])]
    by = {x["id"]: x for x in diffs}
    ok = all(by[f"{p}-fs"]["verdict"] == "bit-identical" for p in ("replica", "clean"))
    n = fixed.get("replica-fix", 0)
    tail = (f" By default both also correct a slip of FreeSurfer's (FS-1237), which changes {n} voxel{'' if n == 1 else 's'} here." if n else " The default gives the same here.")  # fmt: skip
    vers = [("replica", "reproduce"), ("clean", "reproduce")] if n else [("replica-fix", ""), ("clean-fix", "")]  # fmt: skip
    return {
        "id": ex_id, "title": title, "summary": summary,
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {page.HEADS[head]}; shown inside the brain mask, dilated by 2 voxels"},
            {"label": "Step", "text": f"recon-all's step {info['step'].split('-')[0].lstrip('0')} on this head ({info['recording'].replace(head + '-', '')} stream), its folder rebuilt as it was before the step"},
            {"label": "Command", "text": f"`{command}`"},
            {"label": "White matter", "text": f"{volume[0]:,} voxels before, {volume[1]:,} after: {on:,} turned on, {off:,} turned off"},
            {"label": "Seconds", "text": page.seconds(PROGRAM, sides, info)},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
            {"label": "Grid", "text": common.describe_grid(img, grid.shape).replace(" around the brain", "")},
        ],
        **parts,
        "chain": None, "tables": [table],
        "metrics_note": f"Δ is A − B in the units of `{OUT}` (0: no white matter; about 80 to 110: the voxel's brightness; 250: filled by this program), computed over all {img.shape[0] * img.shape[1] * img.shape[2]:,} voxels of the files, "
        "not only those shown. The records' threshold for both ports: every voxel FreeSurfer's with `reproduce`.",
        "provenance": common.provenance(info, f"{TOOL}/{entry.case}", [ds]),
        "order": fs.order(parts["panels"], diffs, [["The original against its input: what the program changed", ["fs-wm"]]]),
        "shows": {"text": (shows + (" With `reproduce`, both ports give FreeSurfer's volume, every voxel." if n else " Both ports give FreeSurfer's volume, every voxel.") + tail) if ok else "The outputs differ; see the metrics.",
                  "verdicts": [{"diff": f"{p}-fs", "port": by[f"{p}-fs"]["port"], "verdict": by[f"{p}-fs"]["verdict"], **({"mode": m} if m else {})} for p, m in vers]
                  + ([{"diff": f"{p}-fix-fs", "port": by[f"{p}-fix-fs"]["port"], "verdict": by[f"{p}-fix-fs"]["verdict"], "mode": "fix"} for p in ("replica", "clean")] if n else [])},
    }, entry  # fmt: skip


CLASSIC = f"{PROGRAM} -keep-in wm.seg.mgz brain.mgz aseg.presurf.mgz {OUT}"
V8 = (f"{PROGRAM} -keep-in -fix-ento-wm entowm.mgz 3 255 255 -fix-acj aseg.presurf.mgz 255 255 -fill-seg-wm -fix-scm-ha 1 "
      f"wm.seg.mgz brain.mgz aseg.presurf.mgz {OUT}")  # fmt: skip


def examples(ctx: core.Context) -> tuple[list[dict], list]:
    v8 = ("wm.seg.mgz", "brain.mgz", "aseg.presurf.mgz", "entowm.mgz")
    made = [
        example(ctx, "edit-ds000005", "ds000005-sub-01-classic", title="recon-all's call on ds000005: the ventricles filled, the cerebellum taken out", view="volume", plane="coronal",
                command=CLASSIC, sides=SIDES,
                shows="The white matter found by brightness has holes where the ventricles and the deep grey nuclei lie, and pieces of the cerebellum. The program fills the first and removes the second.",
                summary="recon-all lays the cortex's inner surface around this volume. A surface has to be closed, so everything inside a hemisphere counts as white matter here, whatever its tissue. "
                "The first difference panel shows what the program changed: apricot where it turned voxels on, blue where it turned them off."),
        example(ctx, "correct-ds000256", "ds000256-sub-CTS203-classic-t2pial", title="Where the default differs from FreeSurfer: a child's amygdala and hippocampus", view="slices", plane="coronal",
                command=CLASSIC, sides=V8_SIDES, at_correction=True,
                shows="FreeSurfer tidies the border of the hippocampus and the amygdala voxel by voxel, and one of its rules finds a gap on one side of a voxel but fills the other side, which is often full already: the gap stays.",
                summary="The three slices go through one of these gaps, where the default's volume is white matter and FreeSurfer's is not. The view is enlarged; the difference panels show the voxels that the default fills."),
        example(ctx, "edit-ds005003", "ds005003-sub-RS001-classic", title="The call on a brain with a glioma", view="slices", plane="axial",
                command=CLASSIC, sides=SIDES, through=(-24.4, 40.0, 45.0),
                shows="The segmentation has no label for a tumour. It calls this one partly cortex, partly white matter with dark spots; the program fills what is called white matter and leaves the rest.",
                summary="The three slices go through the tumour, a 70 ml frontal glioma."),
        example(ctx, "v8-ds000005", "ds000005-sub-01-v8", title="FreeSurfer 8's stream: the same head, with more structures filled", view="slices", plane="coronal",
                command=V8, sides=V8_SIDES, which=f"{PROGRAM}:3", inputs=v8,
                shows="FreeSurfer 8 also gives the program the white matter of the entorhinal cortex, found by a network, and lets it fill the junction of amygdala and cortex and everything the segmentation calls white matter.",
                summary="Four more options than the classic stream: `-fix-ento-wm`, `-fix-acj`, `-fill-seg-wm` and `-fix-scm-ha`."),
    ]  # fmt: skip
    return [e for e, _ in made], [c for _, c in made]


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    exs, entries = examples(ctx)
    shown = {"calls-ds000005-sub-01-classic": "edit-ds000005", "calls-ds000256-sub-CTS203-classic-t2pial": "correct-ds000256",
             "calls-ds005003-sub-RS001-classic": "edit-ds005003", "calls-ds000005-sub-01-v8": "v8-ds000005"}  # fmt: skip
    cases = page.merged(
        fs.cases_of(rep, "replica"),
        page.clean_cases(ctx, clean, CLEAN_RECORD, shown, "FreeSurfer's volumes of {head}, every voxel, in `reproduce`; in `fix` the same but for the voxels of FS-1237"),
    )  # fmt: skip
    heads = page.heads_table(rep, clean, PROGRAM, "volume", "One call a run in the classic stream, five in FreeSurfer 8's. A call counts when the volume it writes holds FreeSurfer's values and header, every byte but the command line the file "
                             "keeps, and the exit status is the same. In `fix`, a call whose volume holds a corrected voxel (FS-1237) does not count.", every="every call, with `reproduce`")  # fmt: skip
    return page.document(ctx, TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=exs, entries=entries, tables=[heads])  # fmt: skip
