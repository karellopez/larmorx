# SPDX-License-Identifier: Apache-2.0
"""The steps of recon-all's longitudinal way: FreeSurfer 8.2.0's mri_fuse_segmentations (one segmentation from every session's),
mri_map_cpdat (control points carried to another space) and mri_add_new_tp (a session added to a finished template) beside their
clean rooms, on one person's two sessions."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_clean_room import (
    CALLED,
    ONE,
    ROUNDED,
    Call,
    Layer,
    Program,
)
from larmorx_validation.evidence.freesurfer_transforms import matrix, told

TOOL = "freesurfer-longitudinal"
FUSE, MAP, ADD = "mri_fuse_segmentations", "mri_map_cpdat", "mri_add_new_tp"
PROGRAMS = [
    Program(FUSE, "freesurfer-small-volumes", prefix=FUSE),
    Program(MAP, "freesurfer-small-transforms", prefix=MAP),
    Program(ADD, "freesurfer-small-volumes", prefix=ADD),
]
LONG, BASE = "ds000114-sub-01-classic-long", "ds000114-sub-01-classic-base"
TP = {"test": "ds000114-sub-01-classic-tp1", "retest": "ds000114-sub-01-classic-tp2"}
STRUCTURES = (
    ("Thalamus", (10, 49)),
    ("Caudate", (11, 50)),
    ("Putamen", (12, 51)),
    ("Pallidum", (13, 52)),
    ("Hippocampus", (17, 53)),
    ("Amygdala", (18, 54)),
    ("Accumbens", (26, 58)),
    ("Lateral ventricles", (4, 43)),
    ("Brain stem", (16,)),
)


def fused(ctx: core.Context) -> tuple[dict, object]:
    entry = clean.step(ctx, TOOL, "fused", LONG, f"{FUSE}:1", ONE, {"norm.mgz": "mri/norm.mgz"}, {"aseg.fused.mgz": "mri/aseg.fused.mgz"})  # fmt: skip
    own = clean.read(entry.dir / "fs" / "aseg.fused.mgz")
    each = {
        k: clean.read(clean.recorded_file(run, f"sub-01_ses-{k}/mri/aseg.presurf.mgz"))
        for k, run in TP.items()
    }
    rows = []
    for name, labels in STRUCTURES:
        n = [int(np.count_nonzero(np.isin(v, labels))) for v in (each["test"], each["retest"], own)]
        rows.append(
            {
                "head": name,
                "sub": "both sides" if len(labels) == 2 else "",
                "cells": [common.cell(v, "count") for v in n],
            }
        )
    table = common.table("fused-structures", f"The structures' sizes in each session and fused: {fs.original_name(FUSE)}", ["Structure", {"label": "First session", "num": True}, {"label": "Second session", "num": True}, {"label": "Fused", "num": True}], rows,
                         "Voxels of 1 mm³, counted in the files (`aseg.presurf.mgz` of each session in its own space, `aseg.fused.mgz` in the template's). The clean room's volume is FreeSurfer's, so its counts are these.")  # fmt: skip
    return clean.volumes(
        ctx, ex_id="fused-ds000114", tool=TOOL, program=FUSE, entry=entry, sides=ONE, head="ds000114-sub-01", base=Layer("norm", "norm.mgz", "an input: norm.mgz", "the first session in the template's space"), layers=[], out="aseg.fused.mgz", unit="",
        title="Two sessions' segmentations made one", view="volume", plane="coronal", caption="the crosshair in the hippocampus.", at=lambda a: clean.most(np.isin(a["fs"], (17, 53)), "coronal"),
        summary="Two scans of one person rarely get exactly the same labels, and a measure of change should not follow that noise. Before a session is processed again from the person's template, its labels start from a vote: every session's segmentation is brought into the template's space, and each voxel takes the label with the most votes, a session counting more where its brightness is nearer to this session's.",
        shows="The clean room's volume is FreeSurfer's, every voxel, on one thread and on four.", tables=[table],
        command=f"{FUSE} -a <test>/aseg.presurf.mgz <retest>/aseg.presurf.mgz -c <test>/aseg.auto_noCCseg.mgz <retest>/aseg.auto_noCCseg.mgz -n <test>/norm.mgz <retest>/norm.mgz -t <test>_to_<base>.lta <retest>_to_<base>.lta norm.mgz aseg.fused.mgz",
        facts=[{"label": "The labels", "text": f"{int(np.count_nonzero(own)):,} voxels with one of {len(np.unique(own)) - 1} labels"}],
    ), entry  # fmt: skip


POINTS = "-31.5 -12.25 40\n22 -35.5 18.75\n-8.5 44 12\ninfo\nnumpoints 3\nuseRealRAS 0\n"


def mapped(ctx: core.Context) -> tuple[dict, object]:
    lta = "sub-01_ses-test_to_sub-01_base.lta"

    def points(where: Path) -> None:
        (where / "control.dat").write_text(POINTS, encoding="utf-8")

    e = clean.calls(ctx, TOOL, "points", f"{MAP} on three points and a transform of {BASE}: FreeSurfer 8.2.0's program and LARMORX's clean room",
                    Call((MAP, "-in", "control.dat", "-out", "mapped.dat", "-lta", lta), {lta: clean.recorded_file(BASE, f"sub-01_base/mri/transforms/{lta}")}, {"mapped.dat": "mapped.dat"}, prepare=points))  # fmt: skip
    text = {s.label: (e.dir / s.label / "mapped.dat").read_text(encoding="utf-8") for s in CALLED}
    same = len(set(text.values())) == 1
    rows = [{"head": f"point {k + 1}", "cells": [{"text": f"`{a}`"}, {"text": f"`{' '.join(b.split())}`"}, {"text": "the same" if same else "other numbers"}], "verdict": "bit-identical" if same else "open"}
            for k, (a, b) in enumerate(zip(POINTS.splitlines()[:3], text["fs"].splitlines()[:3], strict=True))]  # fmt: skip
    return common.table("points", f"Control points carried from a session to the template, clean room against the original: FreeSurfer `{MAP}` 8.2.0", ["", "In the session (mm)", "In the template, FreeSurfer's file", "clean room, both modes, 1 and 4 threads"], rows,
                        "Three points made for this page (recon-all's recorded heads have none), and the recorded way from ds000114's first session to the template: `mri_map_cpdat -in control.dat -out mapped.dat -lta <session>_to_<base>.lta`."), e  # fmt: skip


def added(ctx: core.Context) -> tuple[dict, object]:
    b, old, new = "sub-01_base", "sub-01_ses-test", "sub-01_ses-retest"
    files = {f"{b}/mri/norm.mgz": clean.recorded_file(BASE, f"{b}/mri/norm.mgz"), f"{b}/mri/transforms/{old}_to_{b}.lta": clean.recorded_file(BASE, f"{b}/mri/transforms/{old}_to_{b}.lta"),
             f"{old}/mri/norm.mgz": clean.recorded_file(TP["test"], f"{old}/mri/norm.mgz"), f"{new}/mri/norm.mgz": clean.recorded_file(TP["retest"], f"{new}/mri/norm.mgz")}  # fmt: skip

    def tps(where: Path) -> None:
        (where / b / "base-tps").write_text(f"{old}\n", encoding="utf-8")

    there, back = f"{b}/mri/transforms/{new}_to_{b}.lta", f"{b}/mri/transforms/{b}_to_{new}.lta"
    sides = [CALLED[0], ROUNDED, *CALLED[1:]]
    e = clean.calls(ctx, TOOL, "added", f"{ADD}: ds000114's second session added to a template that knows only the first: FreeSurfer 8.2.0's program, as built and with correctly rounded maths, and LARMORX's clean room",
                    Call((ADD, b, new), files, {"there.lta": there, "back.lta": back, "base-tps": f"{b}/base-tps", "ssd.txt": f"{b}/mri/norm.with_{new}.ssd.txt"}, prepare=tps), sides)  # fmt: skip
    rows = []
    for name, out in ((f"`{new}_to_{b}.lta`: the new session's way to the template", "there.lta"), (f"`{b}_to_{new}.lta`: the way back", "back.lta")):  # fmt: skip
        clean_ones = [told(e.dir / s.label / out) for s in sides if s.who == "clean-room"]
        as_built, rounded = told(e.dir / "fs" / out), told(e.dir / "fs-cr" / out)
        verdict = (
            "bit-identical"
            if all(x == as_built for x in clean_ones)
            else "identical-cr"
            if all(x == rounded for x in clean_ones)
            else "open"
        )
        says = {
            "bit-identical": "the same",
            "identical-cr": "the same once FreeSurfer's maths are correctly rounded",
            "open": "other numbers",
        }[verdict]
        rows += [{"head": name if k == 0 else "", "sub": f"row {k + 1}", "cells": [{"text": f"`{x}`"}, {"text": f"`{y}`"}, {"text": says}], "verdict": verdict} for k, (x, y) in enumerate(zip(matrix(e.dir / "fs" / out), matrix(e.dir / clean_side(sides) / out), strict=True))]  # fmt: skip
    for name, out in (
        ("the list of sessions, `base-tps`", "base-tps"),
        ("how far the template moves when it is made again: the squared differences", "ssd.txt"),
    ):
        text = {
            s.label: " ".join((e.dir / s.label / out).read_text(encoding="utf-8").split())
            for s in sides
        }
        ours = {text[s.label] for s in sides if s.who == "clean-room"}
        verdict = (
            "bit-identical"
            if ours == {text["fs"]}
            else "identical-cr"
            if ours == {text["fs-cr"]}
            else "open"
        )
        rows.append({"head": name, "cells": [{"text": f"`{text['fs']}`"}, {"text": f"`{text['clean-fix']}`"}, {"text": "the same" if verdict == "bit-identical" else "the same once FreeSurfer's maths are correctly rounded" if verdict == "identical-cr" else "another"}], "verdict": verdict})  # fmt: skip
    return common.table("added", f"A session added to a finished template, clean room against the original: FreeSurfer `{ADD}` 8.2.0", ["What it writes", "FreeSurfer", "clean room", ""], rows,
                        "ds000114's template, told for this page that it knows the first session only; the second is added. The program registers it to the template, makes the template once more from both to see how far that moves it, and writes the transforms."), e  # fmt: skip


def clean_side(sides: list) -> str:
    return next(s.label for s in sides if s.who == "clean-room")


def export(ctx: core.Context) -> dict:
    ex, a = fused(ctx)
    points, b = mapped(ctx)
    new, c = added(ctx)
    return clean.document(ctx, TOOL, "The longitudinal steps", PROGRAMS, examples=[ex], entries=[a, b, c], tables=[points, new], shown={FUSE: {"mri_fuse_segmentations on a head-calls": "fused-ds000114"}})  # fmt: skip
