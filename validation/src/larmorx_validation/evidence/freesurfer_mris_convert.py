# SPDX-License-Identifier: Apache-2.0
"""mris_convert's evidence page: FreeSurfer 8.2.0's conversions of a surface, of the values, labels and regions on it, into other
formats, beside the clean room: the calls sMRIPrep makes (every surface and map of fMRIPrep's derivatives comes from one) and the
program's other uses, on a recorded head."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence import freesurfer_surface as cortex
from larmorx_validation.evidence.freesurfer_clean_room import CALLED, ROUNDED, Call, Program

TOOL, PROGRAM = "freesurfer-mris-convert", "mris_convert"
PROGRAMS = [Program(PROGRAM, "freesurfer-surface-convert")]
RUN, HEAD = "ds000005-sub-01-classic", "ds000005-sub-01"
WHITE = "s/surf/lh.white"
#: What a call needs beside the white surface: the head's files, by a word of the call.
NEEDS = {"thickness": "surf/lh.thickness", "curv": "surf/lh.curv", "sulc": "surf/lh.sulc", "aparc": "label/lh.aparc.annot", "cortex.label": "label/lh.cortex.label", "pial": "surf/lh.pial", "rh.white": "surf/rh.white",
         "--volume": "surf/lh.pial", "sphere.reg": "surf/lh.sphere.reg", "inflated": "surf/lh.inflated", "-t": "mri/transforms/talairach.xfm"}  # fmt: skip
#: The table's calls: who makes them, the words, the file written.
LINES = (
    ("sMRIPrep", "a surface, for fMRIPrep's derivatives", f"--to-scanner {WHITE} lh.white.gii", "lh.white.gii"),
    ("sMRIPrep", "the outer surface", "--to-scanner s/surf/lh.pial lh.pial.gii", "lh.pial.gii"),
    ("sMRIPrep", "the registered sphere", "s/surf/lh.sphere.reg lh.sphere.reg.gii", "lh.sphere.reg.gii"),
    ("sMRIPrep", "a number a vertex: the thickness", f"-c s/surf/lh.thickness {WHITE} lh.thickness.gii", "lh.thickness.gii"),
    ("sMRIPrep", "the folds' depth", f"-c s/surf/lh.sulc {WHITE} lh.sulc.gii", "lh.sulc.gii"),
    ("", "regions with their colours", f"--annot s/label/lh.aparc.annot {WHITE} lh.aparc.gii", "lh.aparc.gii"),
    ("", "a label", f"--label s/label/lh.cortex.label cortex {WHITE} lh.cortex.gii", "lh.cortex.gii"),
    ("vertexvol", "the volume between the two surfaces at each vertex", "--volume s lh lh.volume.mgh", "lh.volume.mgh"),
    ("", "the area at each vertex", f"--area {WHITE} lh.area.mgh", "lh.area.mgh"),
    ("", "the surface's normals", f"-n {WHITE} lh.normals.mgh", "lh.normals.mgh"),
    ("", "text", f"{WHITE} lh.white.asc", "lh.white.asc"),
    ("", "a VTK file", f"{WHITE} lh.white.vtk", "lh.white.vtk"),
    ("", "an STL file, for a printer", f"{WHITE} lh.white.stl", "lh.white.stl"),
    ("", "a finer surface: every triangle made four", f"--upsample 1 1 {WHITE} lh.white.fine", "lh.white.fine"),
    ("", "the angles between the triangles, the largest at each vertex", f"--max-edge-stat {WHITE} 2 lh.angle.mgh", "lh.angle.mgh"),
    ("", "both hemispheres in one file", f"--combinesurfs {WHITE} s/surf/rh.white both.gii", "both.gii"),
)  # fmt: skip


def file(name: str) -> Path:
    return clean.recorded_file(RUN, name)


def convert(ctx: core.Context, case: str, words: str, out: str, sides: list | None = None):
    files = {WHITE: file("surf/lh.white")}
    for word, name in NEEDS.items():
        if word in words.split() or (not word.startswith("-") and word in words):
            files[f"s/{name}"] = file(name)
    return clean.calls(ctx, TOOL, case, f"{PROGRAM} {words} on {RUN}: FreeSurfer 8.2.0's program and LARMORX's clean room", Call((PROGRAM, *words.split()), files, {out: out}), sides)  # fmt: skip


def same_file(a: Path, b: Path) -> bool:
    """The same bytes; of a GIFTI file and of a surface's text, the same without their date and with the packed numbers unpacked."""
    from larmorx_validation.parity.freesurfer_lines import undated

    x, y = a.read_bytes(), b.read_bytes()
    return x == y or undated(x) == undated(y)


def table(ctx: core.Context) -> tuple[dict, list]:
    rows, entries = [], []
    for k, (who, what, words, out) in enumerate(LINES):
        e = convert(ctx, f"call-{k + 1:02d}", words, out)
        entries.append(e)
        info = e.info()
        exits = {r["label"]: r["exit"] for r in info["runs"]}
        good = {
            s.label: same_file(e.dir / s.label / out, e.dir / "fs" / out)
            and clean.said(e, s.label) == clean.said(e, "fs")
            and exits[s.label] == exits["fs"]
            for s in CALLED[1:]
        }
        verdict = "bit-identical" if all(good.values()) else "open"
        size = (e.dir / "fs" / out).stat().st_size
        if verdict == "open" and good["clean"] and good["clean-4"]:
            again = convert(
                ctx, f"call-{k + 1:02d}-maths", words, out, [CALLED[0], ROUNDED, *CALLED[1:]]
            )
            entries.append(again)
            if same_file(again.dir / "clean-fix" / out, again.dir / "fs-cr" / out):
                verdict = "identical-cr"
        says = {
            "bit-identical": "the same file, both modes",
            "identical-cr": "the same with `reproduce`; by default the file FreeSurfer writes with correctly rounded maths",
            "open": "another file",
        }[verdict]
        rows.append({"head": what[0].upper() + what[1:], "sub": f"{who} makes this call" if who else "", "cells": [{"text": f"`{words.replace('s/surf/', '').replace('s/label/', '')}`"}, {"text": f"{size / 1e6:.1f} MB"}, {"text": says}], "verdict": verdict})  # fmt: skip
    return common.table("calls", f"One surface, sixteen conversions, clean room against the original: {fs.original_name(PROGRAM)}", ["What is written", "Call", {"label": "The file", "num": True}, "clean room, 1 and 4 threads"], rows,
                        "The left hemisphere of ds000005. Compared: every byte of the file; of a GIFTI file every number after unpacking and every word but its date (how tightly the numbers are packed is free). Also the lines on the screen and the exit status."), entries  # fmt: skip


def example(ctx: core.Context, m: clean.Mesh, entry, sf, *, ex_id: str, runs: dict, out: cortex.Out, source: tuple, title: str, summary: str, shows: str, command: str, shape: str, paint: str, vertex: int, facts: list, caption: str, side: str = "lateral") -> dict:  # fmt: skip
    return cortex.example(
        ctx, ex_id=ex_id, program=PROGRAM, tool=TOOL, entry=entry, sides=CALLED, head=HEAD, hemi="lh", faces=m.faces, sf=sf, source=source, outs=[out], runs=runs, effect=None, shape=shape, paint=paint, vertex=vertex, side=side,
        title=title, summary=summary, shows=shows, command=command, note=f"Δ is A − B over the {len(m.white):,} vertices, read from the files. The record's threshold: every number and word of the file FreeSurfer's.", caption=caption, facts=facts,
        where=clean.step_facts({}, "") | {"text": "one of sMRIPrep's, on a recorded head's files" if "scanner" in command else "not one of recon-all's: run for this page on a recorded head's files"}, times=clean.seconds(PROGRAM, CALLED, entry.info()),
    )  # fmt: skip


def scanner(ctx: core.Context, m: clean.Mesh) -> tuple[dict, object]:
    import nibabel as nib

    e = convert(ctx, "to-scanner", LINES[0][2], LINES[0][3])
    runs = {
        s.label: {
            "position": nib.load(str(e.dir / s.label / LINES[0][3])).darrays[0].data.astype("<f4")
        }
        for s in CALLED
    }
    shift = runs["fs"]["position"].astype(np.float64) - m.white
    move = shift.mean(0)
    sf = m.surface(ctx)
    sf.shape("own", "Each file's own", None)
    m.fold(sf)
    return example(
        ctx, m, e, sf, ex_id="scanner-ds000005", runs=runs, out=cortex.Out("position", LINES[0][3], "position", "Coordinates", "mm", "its place in each program's file", "How far apart the two files put a vertex"),
        source=("the input: lh.white", "FreeSurfer's format, in its own coordinates", {"position": m.white}, ""), title="A surface for fMRIPrep's derivatives", shape="own", paint="folds", vertex=clean.facing(m, m.folds > np.percentile(m.folds, 97)),
        summary="FreeSurfer keeps its surfaces in a format and in coordinates of its own, with the origin in the middle of the volume. Other programs want GIFTI files in the scanner's coordinates. sMRIPrep, the part of fMRIPrep that prepares the anatomy, converts every surface with this call.",
        shows="All coordinates in the clean room's file are FreeSurfer's, every bit, and so is every word around them.", command=f"{PROGRAM} --to-scanner lh.white lh.white.surf.gii", caption="The left hemisphere from its outer side, painted with its folds.",
        facts=[{"label": "The move", "text": f"every vertex by ({', '.join(f'{v:.3f}' for v in move)}) mm".replace("-", "−")}],
    ), e  # fmt: skip


def regions(ctx: core.Context, m: clean.Mesh) -> tuple[dict, object]:
    import nibabel as nib

    words, out = LINES[5][2], LINES[5][3]
    e = convert(ctx, "regions", words, out)
    files = {s.label: nib.load(str(e.dir / s.label / out)) for s in CALLED}
    runs = {k: {"value": g.darrays[0].data.astype("<f4")} for k, g in files.items()}
    own = runs["fs"]["value"]
    table = {
        x.key: (*(round(255 * v) for v in (x.red, x.green, x.blue)), x.label)
        for x in files["fs"].labeltable.labels
    }
    used = {
        int(k): table[k]
        for k in np.unique(own).astype(int)
        if k in table and table[k][3] not in ("unknown", "???", "corpuscallosum")
    }
    sf = m.surface(ctx)
    sf.paint(
        "value",
        "Regions",
        None,
        1.0,
        "regions",
        "",
        "as each program wrote them (the input here: the surface, painted with its folds)",
        instead="folds",
        colors=used,
    )
    m.fold(sf)
    return example(
        ctx, m, e, sf, ex_id="regions-ds000005", runs=runs, out=cortex.Out("value", out, "value", "Region", "", "its region's number in each program's file", "The two numbers' difference, A − B"),
        source=("an input: lh.white", "the surface; the other input is lh.aparc.annot", {}, "inflated"), title="The regions of the cortex in a GIFTI file", shape="inflated", paint="value", vertex=clean.facing(m, own == 24 if (own == 24).any() else own > 0),
        summary="recon-all writes the regions of the cortex as an annotation, FreeSurfer's own format. As a GIFTI file they can be opened by other viewers, with the same names and colours.",
        shows="Every vertex has FreeSurfer's region, and the table of names and colours is FreeSurfer's, word for word.", command=f"{PROGRAM} --annot lh.aparc.annot lh.white lh.aparc.gii", caption="The left hemisphere, inflated, from its outer side.",
        facts=[{"label": "The regions", "text": f"{len(used)}, on {int(np.isin(own, list(used)).sum()):,} of {len(own):,} vertices"}],
    ), e  # fmt: skip


def export(ctx: core.Context) -> dict:
    m = clean.mesh(RUN, "lh")
    made = [scanner(ctx, m), regions(ctx, m)]
    rows, more = table(ctx)
    return clean.document(ctx, TOOL, PROGRAM, PROGRAMS, examples=[e for e, _ in made], entries=[*(c for _, c in made), *more], tables=[rows], shown={PROGRAM: {"whole-ds000005-sub-01-classic": "scanner-ds000005"}})  # fmt: skip
