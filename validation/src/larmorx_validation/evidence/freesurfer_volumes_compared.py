# SPDX-License-Identifier: Apache-2.0
"""Volumes compared and edited: FreeSurfer 8.2.0's mri_diff (whether two volumes differ and where), mri_seg_diff (which labels
changed) and mri_compile_edits (what a person changed by hand) beside their clean rooms, on a recorded head's volumes."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_clean_room import CALLED, Call, Layer, Program

TOOL = "freesurfer-volumes-compared"
DIFF, SEG, EDITS = "mri_diff", "mri_seg_diff", "mri_compile_edits"
RECORD = "freesurfer-small-volumes"
PROGRAMS = [Program(p, RECORD, prefix=p) for p in (DIFF, SEG, EDITS)]
RUN, HEAD = "ds000005-sub-01-classic", "ds000005-sub-01"
BASE = Layer("brain", "brain.mgz", "the head: brain.mgz", "to see where one is; not an input")


def file(name: str) -> Path:
    return clean.recorded_file(RUN, f"mri/{name}")


def report(ex_id: str, program: str, entry, names: dict[str, str]) -> dict:
    """What the program says, line by line, FreeSurfer's and the clean room's. ``names``: the start of a line -> what it tells."""
    rows = []
    every = {
        s.label: [x for x in clean.said(entry, s.label).splitlines() if x.strip()] for s in CALLED
    }
    for line in every["fs"]:
        what = next((v for k, v in names.items() if line.startswith(k) or k in line), None)
        if what is None:
            continue
        same = all(line in every[s.label] for s in CALLED)
        rows.append({"head": what, "cells": [{"text": f"`{line.strip()}`"}, {"text": "the same line" if same else "another line"}], "verdict": "bit-identical" if same else "open"})  # fmt: skip
    return common.table(f"{ex_id}-says", f"What it says, clean room against the original: {fs.original_name(program)}", ["Line", "FreeSurfer", "clean room, both modes, 1 and 4 threads"], rows)  # fmt: skip


def difference(ctx: core.Context) -> tuple[dict, object]:
    entry = clean.calls(ctx, TOOL, "diff-nu-norm", f"{DIFF} on two volumes of {RUN}: FreeSurfer 8.2.0's program and LARMORX's clean room",
                        Call((DIFF, "nu.mgz", "norm.mgz", "--pix-only", "--ssd", "--rms", "--diff", "difference.mgz"), {f: file(f) for f in ("nu.mgz", "norm.mgz", "brain.mgz")}, {"difference.mgz": "difference.mgz"}, status=(106,)))  # fmt: skip
    table = report("diff", DIFF, entry, {"sum of squared": "the sum of the squared differences", "root mean": "their root mean", "diffcount": "voxels that differ", "maxdiff": "the largest difference and where"})  # fmt: skip
    return clean.volumes(
        ctx, ex_id="diff-ds000005", tool=TOOL, program=DIFF, entry=entry, sides=CALLED, head=HEAD, base=Layer("norm", "norm.mgz", "an input: norm.mgz", "the brightness evened with the atlas"),
        layers=[Layer("nu", "nu.mgz", "the other input: nu.mgz", "the head before that")], out="difference.mgz", labels=False, unit="", view="slices", plane="coronal", region=clean.read(entry.dir / "in" / "brain.mgz") > 0,
        title="Two volumes of one head: what evening the brightness changed", caption="the difference is largest where the image was darkest.",
        summary="`nu.mgz` is a head after the first correction of its brightness, `norm.mgz` the same head after the second, with the atlas. The program tells whether two volumes differ, counts, adds up, and writes the difference as a volume.",
        shows="The clean room's difference volume is FreeSurfer's, every voxel, and so are its lines and its exit status (106: the values differ).",
        command=f"{DIFF} nu.mgz norm.mgz --pix-only --ssd --rms --diff difference.mgz", facts=[], tables=[table],
    ), entry  # fmt: skip


def labels(ctx: core.Context) -> tuple[dict, object]:
    entry = clean.calls(ctx, TOOL, "segdiff-callosum", f"{SEG} on two segmentations of {RUN}: FreeSurfer 8.2.0's program and LARMORX's clean room",
                        Call((SEG, "--seg1", "aseg.auto_noCCseg.mgz", "--seg2", "aseg.auto.mgz", "--diff", "changed.mgz"), {f: file(f) for f in ("aseg.auto_noCCseg.mgz", "aseg.auto.mgz", "brain.mgz")}, {"changed.mgz": "changed.mgz"}))  # fmt: skip
    own = clean.read(entry.dir / "fs" / "changed.mgz")
    n = int(np.count_nonzero(own != 256))
    return clean.volumes(
        ctx, ex_id="segdiff-ds000005", tool=TOOL, program=SEG, entry=entry, sides=CALLED, head=HEAD, base=BASE,
        layers=[Layer("one", "aseg.auto_noCCseg.mgz", "an input: aseg.auto_noCCseg.mgz", "the structures without the corpus callosum", True), Layer("two", "aseg.auto.mgz", "the other input: aseg.auto.mgz", "with it, in five parts", True)],
        out="changed.mgz", unit="", view="slices", plane="sagittal", plain=256, first="one", at=lambda a: clean.most((a["fs"] != 256) & (a["fs"] != 0), "sagittal"),
        title="Which labels changed: the corpus callosum's step", caption="the crosshair in the corpus callosum.",
        summary="recon-all labels the structures first and finds the corpus callosum afterwards. The program compares the two volumes: a voxel whose label changed keeps the new one, every other gets 256. The second use, `--merge`, puts such changes back into a segmentation made anew, so that a correction by hand is kept.",
        shows=f"{n:,} voxels changed, the same ones with the same labels in both files.", command=f"{SEG} --seg1 aseg.auto_noCCseg.mgz --seg2 aseg.auto.mgz --diff changed.mgz",
        facts=[{"label": "What changed", "text": f"{n:,} of {own.size:,} voxels, all of them the corpus callosum's five parts"}],
    ), entry  # fmt: skip


KINDS = {1: "white matter taken out", 2: "white matter added", 3: "brain taken out", 4: "brain added", 5: "brain mask changed", 6: "final surfaces' volume, taken out", 7: "final surfaces' volume, added", 8: "segmentation changed"}  # fmt: skip
COLOURS = {1: (0, 0, 255), 2: (255, 0, 0), 3: (0, 255, 255), 4: (255, 255, 0), 5: (0, 64, 255), 6: (0, 128, 255), 7: (255, 128, 0), 8: (255, 255, 128)}  # fmt: skip


def by_hand(where: Path) -> None:
    """Three edits as a person makes them: a ball of the brain mask rubbed out at the top of the head (1), one of the white matter rubbed out at
    the front (1), and one painted in beside the left hippocampus (255)."""
    import nibabel as nib

    def ball(shape, centre, radius):
        grid = np.ogrid[tuple(slice(n) for n in shape)]
        return sum((g - c) ** 2 for g, c in zip(grid, centre, strict=True)) <= radius**2

    def edit(name: str, choose) -> None:
        img = nib.load(str(where / "s/mri" / name))
        a = np.asanyarray(img.dataobj).copy()
        for on, value in choose(a):
            a[on] = value
        nib.save(nib.MGHImage(a, img.affine, img.header), str(where / "s/mri" / name))

    aseg = np.asanyarray(nib.load(str(where / "s/mri/aseg.mgz")).dataobj)

    def mask(a):
        at = np.argwhere(a > 0)
        top = at[at[:, 1] <= at[:, 1].min() + 4]
        return [(ball(a.shape, np.median(top, axis=0), 7) & (a > 0), 1)]

    def white(a):
        at = np.argwhere(a > 5)
        front = at[at[:, 2] >= np.percentile(at[:, 2], 98)]
        return [
            (ball(a.shape, np.median(front, axis=0), 5) & (a > 5), 1),
            (ball(a.shape, np.argwhere(aseg == 17).mean(0), 5) & (a < 5), 255),
        ]

    edit("brainmask.mgz", mask)
    edit("wm.mgz", white)


def edits(ctx: core.Context) -> tuple[dict, object]:
    names = ("brain", "wm", "brainmask", "brainmask.auto", "brain.finalsurfs", "aseg", "aseg.auto")
    entry = clean.calls(ctx, TOOL, "edits-by-hand", f"{EDITS} on {RUN}'s volumes with three edits made for this page: FreeSurfer 8.2.0's program and LARMORX's clean room",
                        Call((EDITS, "s", "edits.mgz"), {f"s/mri/{n}.mgz": file(f"{n}.mgz") for n in names}, {"edits.mgz": "edits.mgz"}, prepare=by_hand))  # fmt: skip
    own = clean.read(entry.dir / "fs" / "edits.mgz")
    table = report("edits", EDITS, entry, {" in brain.mgz": "in `brain.mgz`", " in wm.mgz": "in `wm.mgz`", " in brainmask.mgz": "in `brainmask.mgz`", " in brain.finalsurfs.mgz": "in `brain.finalsurfs.mgz`", " in aseg.mgz": "in `aseg.mgz`", "mri_compile_edits_found": "all of them"})  # fmt: skip
    n = {k: int(np.count_nonzero(own == k)) for k in KINDS}
    return clean.volumes(
        ctx, ex_id="edits-ds000005", tool=TOOL, program=EDITS, entry=entry, sides=CALLED, head=HEAD, base=Layer("brain", "s/mri/brain.mgz", "an input: brain.mgz", "one of the volumes that a person may edit"),
        layers=[], out="edits.mgz", unit="", view="slices", plane="sagittal", colors={str(k): [*COLOURS[k], KINDS[k]] for k in KINDS if n[k]}, at=lambda a: clean.most(a["fs"] == 5, "sagittal"),
        title="Every edit made by hand, in one volume", caption="the crosshair where a piece of the brain mask was rubbed out.",
        summary="Where recon-all goes wrong a person rubs voxels out or paints them in, in one of five volumes. The program looks through all five and gathers the edits, each kind with its own number. Nobody edited this head: for this page a ball was rubbed out of the brain mask at the top of the head, another out of the white matter at the front, and one painted into it beside the left hippocampus. "
        "An edit is known only by its value, or by a difference between two volumes: voxels that are 1 in `brain.mgz` by themselves, and labels that recon-all's own later steps changed, count too.",
        shows="The clean room finds the same voxels with the same numbers, and writes the same table of colours.", command=f"{EDITS} <subject> edits.mgz", tables=[table],
        facts=[{"label": "The edits", "text": "; ".join(f"{KINDS[k]}: {v:,}" for k, v in n.items() if v) + " voxels"}],
    ), entry  # fmt: skip


def export(ctx: core.Context) -> dict:
    made = [difference(ctx), labels(ctx), edits(ctx)]
    shown = {DIFF: {"mri_diff on a head-calls": "diff-ds000005"}, SEG: {"mri_seg_diff on a head-calls": "segdiff-ds000005"}, EDITS: {"mri_compile_edits on a head-calls": "edits-ds000005"}}  # fmt: skip
    return clean.document(ctx, TOOL, "Volumes compared and edited", PROGRAMS, examples=[e for e, _ in made], entries=[c for _, c in made], tables=[], shown=shown)  # fmt: skip
