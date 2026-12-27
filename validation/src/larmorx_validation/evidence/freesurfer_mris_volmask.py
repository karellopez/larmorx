# SPDX-License-Identifier: Apache-2.0
"""mris_volmask's evidence page: the cortex and the white matter FreeSurfer 8.2.0 finds between its surfaces, voxel by voxel
(the ribbon), its replica and its clean room, on recon-all's own calls; beside it the segmentation made without surfaces,
so that one sees what they add. Both ports give FreeSurfer's label at every voxel."""

from __future__ import annotations

from dataclasses import replace

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_mri_ca_label import colours
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL = "freesurfer-mris-volmask"
PROGRAM = "mris_volmask"
ORIGINAL = fs.original_name(PROGRAM)
REPLICA_RECORD = "freesurfer-mris-volmask"
CLEAN_RECORD = "freesurfer-volmask"
SIDES = [
    Side("fs", "original", 4),
    Side("fs-1", "original", 1, recording="{}-1thread"),
    Side("replica-fix", "replica", 4, "fix"),
    Side("replica", "replica", 4),
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
    Side("clean-1", "clean-room", 1),
]
IN, SEG, OUT = "brain.finalsurfs.mgz", "aseg.presurf.mgz", "ribbon.mgz"
MASKS = ("lh.ribbon.mgz", "rh.ribbon.mgz")
PARTS = ((2, "White matter, left"), (3, "Cortex, left"), (41, "White matter, right"), (42, "Cortex, right"))  # fmt: skip
COMMAND = "mris_volmask --aseg_name aseg.presurf --label_left_white 2 --label_left_ribbon 3 --label_right_white 41 --label_right_ribbon 42 --save_ribbon --parallel <subject>"


def step(ctx: core.Context, run: str, sides: list[Side]):
    sides = [replace(s, recording=s.recording.format(run)) for s in sides]
    return fcache.entry(ctx.figures_context(), TOOL, f"ribbon-{run}", f"recon-all's {PROGRAM} call on {run}: FreeSurfer 8.2.0's program and LARMORX's ports",
                        fs.compute(run, PROGRAM, sides, {IN: f"mri/{IN}", SEG: f"mri/{SEG}"}, {f: f"mri/{f}" for f in (OUT, *MASKS)}))  # fmt: skip


def by_part(ex_id: str, own: np.ndarray, ribbon: np.ndarray) -> dict:
    """Of each part's voxels, how many the segmentation and the surfaces agree on."""
    rows, total = [], np.zeros(4, dtype=np.int64)
    for label, name in PARTS:
        a, b = own == label, ribbon == label
        n = [int(np.count_nonzero(v)) for v in (a, b, a & b, a & ~b)]
        n.append(n[1] - n[2])
        rows.append({"head": name, "sub": f"label {label}", "cells": [{"v": n[0], "fmt": "count"}, {"v": n[1], "fmt": "count"}, {"v": n[2], "fmt": "count"}, {"text": f"{100 * n[2] / n[1]:.0f} %"}]})  # fmt: skip
        total[:3] += n[:3]
    rows.append({"head": "Together", "sub": "", "class": "is-total", "cells": [*({"v": int(v), "fmt": "count"} for v in total[:3]), {"text": ""}]})  # fmt: skip
    return {"id": f"{ex_id}-parts", "title": f"Voxels by the segmentation and by the surfaces: {ORIGINAL}",
            "columns": [{"label": "Part"}, *({"label": x, "num": True} for x in (f"in {SEG}", f"in {OUT}", "in both", "of the second"))],
            "rows": rows, "note": f"Voxels of 1 mm³, counted in the files. `{SEG}` is the segmentation recon-all had before there were surfaces; `{OUT}` is made from the four surfaces alone."}  # fmt: skip


def example(ctx: core.Context, ex_id: str, run: str, *, title: str, summary: str, shows: str, view: str, plane: str, caption: str,
            through: tuple | None = None) -> tuple[dict, object]:  # fmt: skip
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
    for name in MASKS:
        first = read(d / "fs" / name)
        if any(not np.array_equal(read(d / s.label / name), first) for s in sides):
            raise ValueError(f"{run}: another {name}")
    brain, seg = read(d / "in" / IN), np.rint(read(d / "in" / SEG)).astype(int)
    own = np.where(np.isin(seg, [v for v, _ in PARTS]), seg, 0).astype(arrays["fs"].dtype)
    ribbon = arrays["fs"].astype(int)
    region = ndimage.binary_dilation((brain > 0) | (ribbon > 0), iterations=2)
    grid = core.Grid.around(img, region)
    ex = exm.Example(ctx, grid, region, view=view)
    colour, name = colours([v for v, _ in PARTS])
    out, over = "volume", {"volume": {"on": "brain", "window": [0.0, 160.0], "colours": colour, "names": name}}  # fmt: skip
    ex.add(exm.Panel("brain", "input", f"the image: {IN}", "the program does not read it: it is here to judge the borders by", {"all": brain}))  # fmt: skip
    ex.add(exm.Panel("own", "input", f"for comparison: {SEG}", "the cortex and the white matter by the atlas and the brightness, before there were surfaces", {out: own}, overlay=over))  # fmt: skip
    for s in sides:
        label, sub = fs.label(PROGRAM, s)
        ex.add(exm.Panel(s.label, "original" if s.who == "original" else "larmorx", label, sub, {out: arrays[s.label]}, overlay=over))  # fmt: skip
    diffs = fs.comparisons(PROGRAM, sides, "fs")
    effect = {"id": "fs-own", "a": "fs", "b": "own", "kind": "effect", "label": f"{ORIGINAL} − {SEG}", "port": "original", "links": [], "verdict": None,
              "role_label": "the surfaces against the segmentation: what they change"}  # fmt: skip
    diffs.append(effect)
    outputs = [{"id": out, "label": OUT, "unit": ""}]
    common.compare_all(ex, diffs, outputs)
    same = common.identical(diffs)
    fs.exact_verdicts(diffs[:-1], same, f"`{OUT}`, `{MASKS[0]}` and `{MASKS[1]}`", PROGRAM)
    changed = own.astype(int) != ribbon
    grey, white = (3, 42), (2, 41)
    count = lambda v: int(np.count_nonzero(v))  # noqa: E731
    deep = count((own == 0) & (seg > 0) & np.isin(ribbon, white))
    inside, outside = count(np.isin(own, grey) & np.isin(ribbon, white)), count(np.isin(own, grey) & (ribbon == 0))  # fmt: skip
    added = count(~np.isin(own, grey) & np.isin(ribbon, grey))
    effect["reason"] = f"The two disagree at {count(changed):,} voxels. {deep:,} of them lie deep inside: all that a white surface encloses counts as white matter here, the ventricles and the grey nuclei too. The others follow the cortex."  # fmt: skip
    effect["range"] = {out: 3.0}
    effect["range_note"] = (
        "3 label numbers; what differs by more is another label too, and drawn in full"
    )
    s = exm.PLANE_AXES[plane][0]
    if through:
        at = [int(v) for v in np.rint(np.linalg.inv(grid.affine()) @ [*through, 1])[:3]]
    else:  # in the slice with the most thalamus, the voxel of the left cortex with the most disagreement around it
        cortex = grid.take(ribbon == 3)
        k = int(np.argmax(grid.take(np.isin(seg, (10, 49))).sum(axis=tuple(i for i in range(3) if i != s))))  # fmt: skip
        around = ndimage.uniform_filter(
            np.take(grid.take(changed), k, axis=s).astype(np.float32), 9
        )
        flat = np.where(np.take(cortex, k, axis=s), around, 0)
        at = [int(v) for v in np.unravel_index(int(np.argmax(flat)), flat.shape)]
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
    told = {"cortex": f"{count(np.isin(ribbon, grey)) / 1000:.0f}", "inside": f"{inside:,}", "outside": f"{outside:,}", "added": f"{added:,}"}  # fmt: skip
    return {
        "id": ex_id, "title": title, "summary": summary.format(**told),
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {page.HEADS[head]}; shown inside the brain, dilated by 2 voxels"},
            {"label": "Step", "text": f"recon-all's step {info['step'].split('-')[0].lstrip('0')} on this head ({info['recording'].replace(head + '-', '')} stream), its folder rebuilt as it was before the step"},
            {"label": "Command", "text": f"`{COMMAND}`"},
            {"label": "Volumes", "text": "; ".join(f"{t.lower()} {np.count_nonzero(ribbon == v) / 1000:.1f} ml" for v, t in PARTS)},
            {"label": "Seconds", "text": page.seconds(PROGRAM, sides, info)},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
            {"label": "Grid", "text": common.describe_grid(img, grid.shape).replace(" around the brain", "")},
        ],
        **parts,
        "chain": None, "tables": [by_part(ex_id, own.astype(int), ribbon)],
        "metrics_note": f"Δ is A − B in label numbers (2 and 3: left white matter and cortex; 41 and 42: right), computed over all {img.shape[0] * img.shape[1] * img.shape[2]:,} voxels of the files, not only those shown. "
        "The records' threshold for both ports: every voxel FreeSurfer's.",
        "provenance": common.provenance(info, f"{TOOL}/{entry.case}", [ds]),
        "order": fs.order(parts["panels"], diffs, [["The surfaces against the segmentation: what they change", ["fs-own"]]]),
        "shows": {"text": shows.format(**told) + " Both ports give FreeSurfer's three volumes, every voxel, in both modes." if ok else "The outputs differ; see the metrics.",
                  "verdicts": [{"diff": f"{p}-fix-fs", "port": by[f"{p}-fix-fs"]["port"], "verdict": by[f"{p}-fix-fs"]["verdict"]} for p in ("replica", "clean")]},
    }, entry  # fmt: skip


def examples(ctx: core.Context) -> tuple[list[dict], list]:
    adult = example(ctx, "ribbon-ds000005", "ds000005-sub-01-classic", title="recon-all's call on ds000005: from four surfaces to a volume", view="volume", plane="coronal",
                    caption="the crosshair in the left cortex, where the surfaces change most of the segmentation around it.",
                    shows="The cortex between the surfaces is {cortex} ml. Of the voxels the segmentation had called cortex, {inside} lie inside a white surface (they are the brighter ones) and {outside} beyond a pial one (the darker ones); {added} others are cortex by the surfaces.",
                    summary="A voxel is white matter when its middle lies inside a white surface, and cortex when it lies between the white and the pial one. The second panel is the segmentation recon-all had before it had surfaces, in the same colours; the first difference panel is what the surfaces changed.")  # fmt: skip
    glioma = example(ctx, "ribbon-ds005003", "ds005003-sub-RS001-classic", title="The call on a brain with a glioma", view="slices", plane="axial", through=(-24.4, 40.0, 45.0),
                     caption="the crosshair in the tumour.",
                     shows="In the tumour the surfaces cannot follow a cortex that is not to be seen; the volume shows where they ended up.",
                     summary="The three slices go through the tumour, a 70 ml frontal glioma. What the program is given it turns into voxels: a fault of the surfaces is a fault of the ribbon.")  # fmt: skip
    return [adult[0], glioma[0]], [adult[1], glioma[1]]


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    exs, entries = examples(ctx)
    shown = {f"calls-{h}-classic": f"ribbon-{h.split('-')[0]}" for h in ("ds000005-sub-01", "ds005003-sub-RS001")}  # fmt: skip
    cases = page.merged(
        fs.cases_of(rep, "replica"),
        page.clean_cases(ctx, clean, CLEAN_RECORD, shown, "FreeSurfer's three volumes of {head}, every voxel, their headers and tags, in both modes"),
    )  # fmt: skip
    heads = page.heads_table(rep, clean, PROGRAM, "volumes", "One call a run, in both streams. A call counts when the three volumes it writes hold FreeSurfer's values and header, every byte but the times and command lines the files keep, and the exit status is the same.")  # fmt: skip
    return page.document(ctx, TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=exs, entries=entries, tables=[heads])  # fmt: skip
