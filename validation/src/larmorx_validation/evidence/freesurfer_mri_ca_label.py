# SPDX-License-Identifier: Apache-2.0
"""mri_ca_label's evidence page: FreeSurfer 8.2.0's labelling of every voxel of the brain with an atlas's structures, its
replica and its clean room, on recon-all's own calls: the segmentation over the brain in FreeSurfer's own colours, the
structures' sizes in three heads. Both ports give FreeSurfer's label at every voxel."""

from __future__ import annotations

import re
from dataclasses import replace

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL = "freesurfer-mri-ca-label"
PROGRAM = "mri_ca_label"
ORIGINAL = fs.original_name(PROGRAM)
REPLICA_RECORD = "freesurfer-mri-ca-label"
CLEAN_RECORD = "freesurfer-mri-ca-label-clean-room"
SIDES = [
    Side("fs", "original", 4),
    Side("replica-fix", "replica", 4, "fix"),
    Side("replica", "replica", 4),
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
    Side("clean-1", "clean-room", 1),
]
IN, OUT, SCALES = "norm.mgz", "aseg.auto_noCCseg.mgz", "aseg.auto_noCCseg.label_intensities.txt"
COMMAND = "mri_ca_label -relabel_unlikely 9 .3 -prior 0.5 -align norm.mgz transforms/talairach.m3z RB_all_2020-01-02.gca aseg.auto_noCCseg.mgz"
#: The table's structures: name, left label, right label (0: it has no side).
STRUCTURES = (
    ("Cerebral white matter", 2, 41), ("Cerebral cortex", 3, 42), ("Lateral ventricle", 4, 43), ("Inferior lateral ventricle", 5, 44),
    ("Cerebellar white matter", 7, 46), ("Cerebellar cortex", 8, 47), ("Thalamus", 10, 49), ("Caudate", 11, 50), ("Putamen", 12, 51), ("Pallidum", 13, 52),
    ("Hippocampus", 17, 53), ("Amygdala", 18, 54), ("Accumbens area", 26, 58), ("Ventral diencephalon", 28, 60), ("Brain stem", 16, 0), ("White-matter hypointensities", 77, 0),
)  # fmt: skip


def colours(labels: list[int]) -> tuple[dict, dict]:
    """FreeSurfer's own colour and name of each label (``FreeSurferColorLUT.txt``)."""
    from larmorx_validation.freesurfer_unit import FS_HOME
    from larmorx_validation.oracle_cache.store import workspace

    table = (workspace() / FS_HOME / "FreeSurferColorLUT.txt").read_text(encoding="utf-8")
    rows = {int(m[1]): (m[2], [int(m[k]) for k in (3, 4, 5)]) for m in re.finditer(r"^ *(\d+) +(\S+) +(\d+) +(\d+) +(\d+)", table, re.M)}  # fmt: skip
    return {str(v): rows[v][1] for v in labels}, {str(v): rows[v][0] for v in labels}


def step(ctx: core.Context, run: str, sides: list[Side]):
    sides = [replace(s, recording=s.recording.format(run)) for s in sides]
    return fcache.entry(ctx.figures_context(), TOOL, f"label-{run}", f"recon-all's {PROGRAM} call on {run}: FreeSurfer 8.2.0's program and LARMORX's ports",
                        fs.compute(run, PROGRAM, sides, {IN: f"mri/{IN}"}, {OUT: f"mri/{OUT}", SCALES: f"mri/{SCALES}"}))  # fmt: skip


def example(ctx: core.Context, ex_id: str, run: str, *, title: str, summary: str, shows: str, view: str, plane: str,
            through: tuple | None = None, focus: tuple[int, ...] = (17, 53), caption: str) -> tuple[dict, object, np.ndarray]:  # fmt: skip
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
    brain = read(d / "in" / IN)
    if any((d / s.label / SCALES).read_bytes() != (d / "fs" / SCALES).read_bytes() for s in sides):
        raise ValueError(f"{run}: other label intensities")
    seg = arrays["fs"].astype(int)
    region = ndimage.binary_dilation((brain > 0) | (seg > 0), iterations=2)
    grid = core.Grid.around(img, region)
    ex = exm.Example(ctx, grid, region, view=view)
    present = [int(v) for v in np.unique(seg) if v]
    colour, name = colours(present)
    out, over = "volume", {"volume": {"on": "brain", "window": [0.0, 160.0], "colours": colour, "names": name}}  # fmt: skip
    ex.add(exm.Panel("brain", "input", f"the input: {IN}", "the normalised brain; the program also reads the atlas and the way from it to this head", {"all": brain}))  # fmt: skip
    for s in sides:
        label, sub = fs.label(PROGRAM, s)
        ex.add(exm.Panel(s.label, "original" if s.who == "original" else "larmorx", label, sub, {out: arrays[s.label]}, overlay=over))  # fmt: skip
    diffs = fs.comparisons(PROGRAM, sides, "fs")
    outputs = [{"id": out, "label": OUT, "unit": ""}]
    common.compare_all(ex, diffs, outputs)
    same = common.identical(diffs)
    fs.exact_verdicts(diffs, same, f"`{OUT}` and in `{SCALES}`", PROGRAM)
    s = exm.PLANE_AXES[plane][0]
    if through:
        at = [int(v) for v in np.rint(np.linalg.inv(grid.affine()) @ [*through, 1])[:3]]
    else:  # the slice with the most of the structure in focus, in its middle
        of = grid.take(np.isin(seg, focus[:1]))
        k = int(np.argmax(of.sum(axis=tuple(i for i in range(3) if i != s))))
        flat = np.take(of, k, axis=s)
        depth = ndimage.distance_transform_edt(flat)
        at = [int(v) for v in np.unravel_index(int(np.argmax(depth)), depth.shape)]
        at.insert(s, k)
    default = {
        "output": out, "plane": plane, "voxel": at, "panels": ["brain", "fs", "replica-fix", "clean-fix"],
        "diffs": ["replica-fix-fs", "clean-fix-fs"], "compare": {"a": "brain", "b": "fs"},
    }  # fmt: skip
    parts = common.finish(ctx, ex, diffs, outputs, default=default, window_panel="fs", input_windows={"brain": "zero"}, caption=caption)  # fmt: skip
    for p in parts["panels"]:
        side = next((s for s in sides if s.label == p["id"]), None)
        p["port"] = side.who if side else "input"
    ds = page.data_of(head)
    by = {x["id"]: x for x in diffs}
    ok = all(same.values())
    labelled = int(np.count_nonzero(seg))
    told = {"n": len(present), "labelled": f"{labelled:,}", "minutes": f"{fs.seconds(info)['fs'] / 60:.0f}"}  # fmt: skip
    if through:  # what the voxels within 15 mm of the place are called
        ijk = np.stack(np.meshgrid(*(np.arange(n) for n in seg.shape), indexing="ij"), -1)
        near = np.linalg.norm(ijk @ img.affine[:3, :3].T + img.affine[:3, 3] - np.array(through), axis=-1) < 15  # fmt: skip
        for key, labels in (("cortex", (3, 42)), ("white", (2, 41))):
            told[key] = f"{100 * np.count_nonzero(np.isin(seg[near], labels)) / np.count_nonzero(near):.0f}"  # fmt: skip
    return {
        "id": ex_id, "title": title, "summary": summary.format(**told),
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {page.HEADS[head]}; shown inside the brain, dilated by 2 voxels"},
            {"label": "Step", "text": f"recon-all's step {info['step'].split('-')[0].lstrip('0')} on this head ({info['recording'].replace(head + '-', '')} stream), its folder rebuilt as it was before the step"},
            {"label": "Command", "text": f"`{COMMAND}`"},
            {"label": "Labels", "text": f"{len(present)} structures, {labelled:,} voxels of 1 mm³; the colours are FreeSurfer's own (`FreeSurferColorLUT.txt`). Select a point: its label is named below the panels"},
            {"label": "Seconds", "text": page.seconds(PROGRAM, sides, info)},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
            {"label": "Grid", "text": common.describe_grid(img, grid.shape).replace(" around the brain", "")},
        ],
        **parts,
        "chain": None,
        "metrics_note": f"Δ is A − B in label numbers, computed over all {img.shape[0] * img.shape[1] * img.shape[2]:,} voxels of the files, not only those shown: any number but 0 is another label. "
        "The records' threshold for both ports: every voxel FreeSurfer's.",
        "provenance": common.provenance(info, f"{TOOL}/{entry.case}", [ds]),
        "order": fs.order(parts["panels"], diffs),
        "shows": {"text": shows.format(**told) + " Both ports give FreeSurfer's label at every voxel, in both modes." if ok else "The outputs differ; see the metrics.",
                  "verdicts": [{"diff": f"{p}-fix-fs", "port": by[f"{p}-fix-fs"]["port"], "verdict": by[f"{p}-fix-fs"]["verdict"]} for p in ("replica", "clean")]},
    }, entry, seg  # fmt: skip


def sizes(segs: list[tuple[str, np.ndarray]]) -> dict:
    """Each structure's size in the heads shown, left and right."""
    counts = [np.bincount(seg.reshape(-1), minlength=300) for _, seg in segs]
    rows = []
    for name, left, right in STRUCTURES:
        cells = []
        for n in counts:
            cells.append({"v": int(n[left]), "fmt": "count"})
            cells.append({"v": int(n[right]), "fmt": "count"} if right else {"text": ""})
        rows.append({"head": name, "sub": "" if right else "in the first column of each head: it has no side", "cells": cells})  # fmt: skip
    cols = [{"label": "Structure"}]
    for head, _ in segs:
        cols += [{"label": f"{head}, left", "num": True}, {"label": "right", "num": True}]
    return {"id": "sizes", "title": f"The structures' sizes in three heads, both ports and the original the same: {ORIGINAL}", "columns": cols, "rows": rows,
            "note": f"Voxels of 1 mm³ with each label in `{OUT}`, counted in the files. The three programs' files hold the same labels, so there is one number for all. This is the program's own output: recon-all "
                    "edits it further (the corpus callosum, the cortex by the surfaces), so its final sizes differ."}  # fmt: skip


def examples(ctx: core.Context) -> tuple[list[dict], list, list]:
    adult = example(ctx, "label-ds000005", "ds000005-sub-01-classic", title="recon-all's call on ds000005: a name for every voxel", view="volume", plane="coronal",
                    caption="the crosshair in the left hippocampus.",
                    shows="Every voxel of the brain gets the label of one of {n} structures, {labelled} voxels in all.",
                    summary="Brightness alone cannot tell the hippocampus from the amygdala beside it, or the cortex of the temporal lobe below. The atlas knows from people labelled by hand which structure lies where, how bright it is there and which neighbours it has; the program looks for the labels that fit all three best, "
                    "and changes its mind voxel by voxel until nothing improves. FreeSurfer needs {minutes} minutes for this head.")  # fmt: skip
    child = example(ctx, "label-ds000228", "ds000228-sub-pixar008-classic", title="The call on a child of three and a half years", view="slices", plane="coronal",
                    caption="the crosshair in the left hippocampus.",
                    shows="The atlas was made from adults. The program first fits its brightness to this head, structure by structure, then labels {labelled} voxels.",
                    summary="The same command on a head whose white matter is still ripening.")  # fmt: skip
    glioma = example(ctx, "label-ds005003", "ds005003-sub-RS001-classic", title="The call on a brain with a glioma", view="slices", plane="axial", through=(-24.4, 40.0, 45.0),
                     caption="the crosshair in the tumour.",
                     shows="The atlas has no label for a tumour. Its voxels get the names of what the atlas expects there and of what is as bright: within 15 mm of the tumour's middle {cortex} % of them are called cortex and {white} % white matter.",
                     summary="The three slices go through the tumour, a 70 ml frontal glioma. That the ports agree with FreeSurfer here too says nothing about the labels being right.")  # fmt: skip
    made = [adult, child, glioma]
    return [m[0] for m in made], [m[1] for m in made], [("The adult", adult[2]), ("The child", child[2]), ("With a glioma", glioma[2])]  # fmt: skip


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    exs, entries, segs = examples(ctx)
    cases = page.merged(fs.cases_of(rep, "replica"), clean_cases(ctx, clean))
    heads = page.heads_table(rep, None, PROGRAM, "labels", "One call a run of the classic stream (version 8's gets its labels from a network). A call counts when every voxel has FreeSurfer's label, when the file of the labels' brightness is the same, and the exit status.")  # fmt: skip
    return page.document(ctx, TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=exs, entries=entries, tables=[sizes(segs), heads])  # fmt: skip


def clean_cases(ctx: core.Context, rec: dict) -> list[dict]:
    """The comparison suite's cases, with its own words for each."""
    text = fs.repo_file(ctx.repo, f"docs/validation/{CLEAN_RECORD}.md").read_text(encoding="utf-8")
    what = dict(re.findall(r"^\| `([^`]+)` \| \S+ \| [^|]+ \| (.+?) \|$", text, re.M))
    out = []
    for r in rec["results"]:
        ok, divergence = r["status"] == "pass", r["status"] == "expected-divergence"
        out.append({
            "id": r["case"], "category": {"head": "recon-all", "morphs": "recon-all", "threads": "options"}.get(r["category"], r["category"]),
            "description": what.get(r["case"], r["case"]), "command": "",
            "results": {"clean-room": {
                "outcome": "corrected" if divergence else r["status"], "verdict": "bit-identical" if ok else "d13" if divergence else "open",
                "checks": f"{r['checks_passed']}/{r['checks_total']}",
                "reason": r["reason"] or "FreeSurfer's labels, every voxel, its lines and its files",
            }},
        })  # fmt: skip
    return out
