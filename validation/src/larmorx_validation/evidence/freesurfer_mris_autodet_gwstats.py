# SPDX-License-Identifier: Apache-2.0
"""mris_autodet_gwstats' evidence page: the brightness limits by which FreeSurfer 8.2.0 will place a head's surfaces, its
replica and its clean room, on recon-all's own calls. The output is a file of forty numbers, so the page shows where they
come from (the image's brightness on both sides of a first surface) and the numbers head by head."""

from __future__ import annotations

import re
from dataclasses import replace

import numpy as np

from larmorx_validation.evidence import core, surface
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence import surface_cut as sc
from larmorx_validation.evidence.freesurfer_mris_place_surface import bright
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL = "freesurfer-mris-autodet-gwstats"
PROGRAM = "mris_autodet_gwstats"
ORIGINAL = fs.original_name(PROGRAM)
REPLICA_RECORD = "freesurfer-mris-autodet-gwstats"
CLEAN_RECORD = "freesurfer-gwstats"
SIDES = [
    Side("fs", "original", 4),
    Side("replica-fix", "replica", 4, "fix"),
    Side("replica", "replica", 4),
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
    Side("clean-1", "clean-room", 1),
]
IMAGE = "brain.finalsurfs.mgz"
HEADS = (
    ("ds000005-sub-01-classic", "an adult"),
    ("ds000228-sub-pixar008-classic", "a child of three and a half years"),
    ("ds000256-sub-CTS203-classic-t2pial", "an older child"),
    ("ds005003-sub-RS001-classic", "an adult with a glioma"),
)
#: The numbers shown: the file's name of each, what it is for.
NUMBERS = (
    ("white_mode", "the white matter's brightness: the peak 1 mm inside"),
    ("gray_mode", "the cortex's brightness: the peak 1 mm outside"),
    ("white_std", "how much the white matter's brightness spreads"),
    ("gray_std", "how much the cortex's spreads"),
    ("white_border_hi", "the white surface is looked for where the image is no brighter than this"),
    ("white_border_low", "and no darker than this"),
    ("white_outside_low", "just outside it, no darker than this"),
    ("pial_border_hi", "the pial surface is looked for where the image is no brighter than this"),
    ("pial_border_low", "and no darker than this"),
)


def numbers(text: str) -> dict[str, float]:
    """The file's numbers by name."""
    return {m[1]: float(m[2]) for m in re.finditer(r"^(\w+)\s+(-?[\d.]+)$", text, re.M)}


def step(ctx: core.Context, run: str, hemi: str):
    name = f"autodet.gw.stats.{hemi}.dat"
    sides = [replace(s) for s in SIDES]
    return fcache.entry(ctx.figures_context(), TOOL, f"{run}-{hemi}", f"recon-all's {PROGRAM} call on {run}, {hemi}: FreeSurfer 8.2.0's program and LARMORX's ports",
                        fs.compute(run, f"{PROGRAM}:{1 if hemi == 'lh' else 2}", sides, {IMAGE: f"mri/{IMAGE}", f"{hemi}.orig.premesh": f"surf/{hemi}.orig.premesh"}, {name: f"surf/{name}"}))  # fmt: skip


def measured(ctx: core.Context) -> tuple[list[dict], dict, list]:
    """The heads' numbers, the brightness on both sides of their surfaces, and the entries."""
    made, panels, entries = [], [], []
    x = list(range(20, 121))
    for run, who in HEADS:
        for hemi in ("lh", "rh"):
            entry = step(ctx, run, hemi)
            entries.append(entry)
            files = [entry.dir / s.label / f"autodet.gw.stats.{hemi}.dat" for s in SIDES]
            if any(f.read_bytes() != files[0].read_bytes() for f in files):
                raise ValueError(f"{run} {hemi}: other numbers")
            made.append({"run": run, "who": who, "hemi": hemi, "of": numbers(files[0].read_text(encoding="utf-8"))})  # fmt: skip
            if hemi == "rh":
                continue
            xyz, faces = fs.surface(entry.dir / "in" / f"{hemi}.orig.premesh")
            v, origin, side = sc.volume(entry.dir / "in" / IMAGE)
            volume = (
                np.minimum(v, 110),
                origin,
                side,
            )  # (the program cuts bright white matter at 110 first)
            n = surface.normals(xyz, faces)
            lines = []
            for label, mark, d in (("1 mm inside the surface", "original", -1.0), ("1 mm outside it", "input", 1.0)):  # fmt: skip
                h = np.bincount(np.rint(bright(volume, xyz + d * n)).astype(int), minlength=256)
                lines.append({"label": label, "mark": mark, "y": [round(float(100 * c / len(xyz)), 4) for c in h[x[0] : x[-1] + 1]]})  # fmt: skip
            panels.append(
                {"label": f"{who}: % of the vertices with each brightness", "series": lines}
            )
    apart = {
        m["who"]: m["of"]["white_mode"] - m["of"]["gray_mode"] for m in made if m["hemi"] == "lh"
    }
    chart = {
        "title": f"The image's brightness on both sides of the first surface: what `{PROGRAM}` reads", "x_label": "brightness", "x": x,
        "key": [{"label": s["label"], "mark": s["mark"]} for s in panels[0]["series"]], "panels": panels,
        "note": f"`{IMAGE}` 1 mm to each side of every vertex of the left hemisphere's first surface (`lh.orig.premesh`), measured here as the program does. The peak of the solid line is the white matter's brightness, that of the dotted one the cortex's; "
        f"the limits are worked out from the two. In the adult the peaks lie {apart['an adult']:.0f} apart, in the older child only {apart['an older child']:.0f}: there is less room for a border between them.",
    }  # fmt: skip
    return made, chart, entries


def table(made: list[dict]) -> dict:
    left = [m for m in made if m["hemi"] == "lh"]
    rows = [
        {"head": name, "sub": why, "cells": [{"text": f"{m['of'][name]:.1f}"} for m in left]}
        for name, why in NUMBERS
    ]
    return {"id": "limits", "title": f"The limits, head by head, both ports and the original the same: {ORIGINAL}",
            "columns": [{"label": "In the file"}, *({"label": m["who"], "num": True} for m in left)], "rows": rows,
            "note": f"The left hemispheres' files (`autodet.gw.stats.lh.dat`), here to one decimal. The files of FreeSurfer, of the replica and of the clean room are the same, byte for byte, in all {len(made)} calls shown here (both hemispheres of the four heads), by default and with `reproduce`."}  # fmt: skip


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    made, chart, entries = measured(ctx)
    cases = page.merged(
        fs.cases_of(rep, "replica"),
        page.clean_cases(ctx, clean, CLEAN_RECORD, {}, "FreeSurfer's two files of {head}, every byte, and every line of the log, in both modes"),
    )  # fmt: skip
    heads = page.heads_table(rep, clean, PROGRAM, "numbers", "Two calls a run, one for each hemisphere, in both streams. A call counts when the file it writes is FreeSurfer's, byte for byte, and the exit status is the same.")  # fmt: skip
    return page.document(ctx, TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=[], entries=entries, tables=[table(made), heads], notes={"lines": {"brightness": chart}})  # fmt: skip
