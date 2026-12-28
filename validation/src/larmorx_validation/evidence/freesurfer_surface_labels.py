# SPDX-License-Identifier: Apache-2.0
"""Labels on the cortex's surface: FreeSurfer 8.2.0's mri_label2label (a label of one head on another, and the label of the whole
cortex) and mris_label2annot (labels joined into one annotation) beside their clean rooms, on recon-all's own calls."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from larmorx_validation.evidence import core
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_surface as cortex
from larmorx_validation.evidence.freesurfer_clean_room import SIDES, Program

TOOL = "freesurfer-surface-labels"
LABEL, ANNOT = "mri_label2label", "mris_label2annot"
PROGRAMS = [Program(LABEL, "freesurfer-label2label"), Program(ANNOT, "freesurfer-label2annot")]


def vertices(path: Path, count: int, what: str) -> np.ndarray:
    """A label file as a number a vertex: 1 (``in``) or its last column (``value``) at its vertices, 0 at the others."""
    rows = np.loadtxt(path, skiprows=2, ndmin=2)
    out = np.zeros(count, dtype="<f4")
    out[rows[:, 0].astype(int)] = 1.0 if what == "in" else rows[:, 4]
    return out


def lines(path: Path) -> list[bytes]:
    """A label file's lines, but the first, which names the program that wrote it and the subject's folder."""
    return path.read_bytes().split(b"\n")[1:]


def example(ctx: core.Context, ex_id: str, run: str, hemi: str, program: str, which: int, out: str, *, kind: str, title: str, summary: str, shows: str, command: str, name: str, side: str = "lateral",
            facts=None, source: str = "white", colour: tuple = (199, 103, 23)) -> tuple[dict, object]:  # fmt: skip
    head = run.split("-classic")[0]
    m = clean.mesh(run, hemi)
    n = len(m.white)
    entry = clean.step(ctx, TOOL, f"{ex_id}-{hemi}", run, f"{program}:{which}", SIDES, {f"{hemi}.white": f"surf/{hemi}.{source}"}, {out: f"label/{out}"})  # fmt: skip
    colors = None
    if kind == "annotation":
        import nibabel.freesurfer as nfs

        read, tables = {}, {}
        for s in SIDES:
            index, table, names = nfs.read_annot(str(entry.dir / s.label / out))
            read[s.label], tables[s.label] = index.astype("<f4"), (table.tobytes(), tuple(names))
        if len(set(tables.values())) != 1:
            raise ValueError(f"{run}: another colour table")
        index, table, names = nfs.read_annot(str(entry.dir / "fs" / out))
        colors = {k: (*(int(c) for c in table[k][:3]), names[k].decode()) for k in range(len(names)) if (index == k).any() and names[k] != b"unknown"}  # fmt: skip
    else:
        read = {s.label: vertices(entry.dir / s.label / out, n, kind) for s in SIDES}
        for s in SIDES:
            if lines(entry.dir / s.label / out) != lines(entry.dir / "fs" / out):
                raise ValueError(f"{run}: {s.label}: another label file")
        if kind == "in":
            colors = {1: (*colour, name)}
    sf = m.surface(ctx)
    note = "as each program wrote it (the input has none: painted with its folds)"
    if colors:
        sf.paint(
            "value",
            name if kind == "annotation" else "The label",
            None,
            1.0,
            "regions",
            "",
            note,
            instead="folds",
            colors=colors,
        )
    else:
        sf.paint(
            "value", name, None, float(read["fs"].max()), "sequential", "", note, instead="folds"
        )
    m.fold(sf)
    outs = [
        cortex.Out(
            "value",
            f"label/{out}",
            "value",
            name,
            "",
            "its value in each program's file",
            "The two values' difference, A − B",
            {str(k): c[3] for k, c in colors.items()} if colors else None,
        )
    ]
    own = read["fs"]
    inside = own >= 0 if kind == "annotation" else own != 0
    marked = np.isin(own, list(colors)) if kind == "annotation" else inside
    ex = cortex.example(
        ctx, ex_id=ex_id, program=program, tool=TOOL, entry=entry, sides=SIDES, head=head, hemi=hemi, faces=m.faces, sf=sf,
        source=(f"the input: {hemi}.{source}", "the hemisphere, inflated", {}, "inflated"), outs=outs, runs={k: {"value": v} for k, v in read.items()}, effect=None, shape="inflated", paint="value",
        vertex=clean.facing(m, own if kind == "value" else marked, side), side=side, times=clean.seconds(program, SIDES, entry.info()), title=title, summary=summary, shows=shows.format(inside=f"{int(marked.sum()):,}", n=f"{n:,}"), command=command,
        note=f"Δ is A − B over the {n:,} vertices of the hemisphere. The record's threshold: every line of the file FreeSurfer's.",
        caption=f"The {cortex.side_name(hemi)} hemisphere, inflated, from its {'outer' if side == 'lateral' else 'inner'} side.",
        facts=[*(facts or []), {"label": "The file", "text": f"`{out}`: {int(marked.sum()):,} of {n:,} vertices" + (f" in {len(colors)} regions; the colour table inside is the same too" if kind == "annotation" else ", each with its coordinates; every line of the text is the same")}],
    )  # fmt: skip
    return ex, entry


def export(ctx: core.Context) -> dict:
    made = [
        example(ctx, "cortex-ds000005", "ds000005-sub-01-classic", "lh", LABEL, 1, "lh.cortex+hipamyg.label", kind="in", name="cortex, with hippocampus and amygdala", side="medial", source="white.preaparc",
                title="The label of the whole cortex", command=f"{LABEL} --label-cortex ../surf/lh.white.preaparc aseg.presurf.mgz 1 ../label/lh.cortex+hipamyg.label",
                summary="A hemisphere's surface is closed, so a part of it runs where there is no cortex: through the corpus callosum and along the thalamus. The program looks at the labels of the volume around each vertex and leaves that part out. Everything recon-all measures afterwards is measured inside this label.",
                shows="{inside} of {n} vertices are cortex, the same ones for FreeSurfer and for the clean room."),
        example(ctx, "v1-ds000005", "ds000005-sub-01-classic", "lh", LABEL, 12, "lh.V1_exvivo.label", kind="value", name="Probability of V1", side="medial",
                title="A label of the average brain on a head: the primary visual cortex", command=f"{LABEL} --srcsubject fsaverage --srclabel lh.V1_exvivo.label --trgsubject sub-01 --trglabel ./lh.V1_exvivo.label --hemi lh --regmethod surface",
                summary="The label was made from brains whose visual cortex was mapped after death; each vertex carries how often it belonged to V1. The two heads' surfaces were aligned as spheres before, so each vertex of the label finds the nearest one on the new head, and the other way round where vertices were left over.",
                shows="{inside} vertices carry the label, the same ones with the same numbers."),
        example(ctx, "areas-ds000005", "ds000005-sub-01-classic", "lh", ANNOT, 2, "lh.BA_exvivo.annot", kind="annotation", name="Areas",
                title="Fourteen labels joined into one annotation", command=f"{ANNOT} --s sub-01 --hemi lh --ctab colortable_BA.txt --l lh.BA1_exvivo.label --l lh.BA2_exvivo.label ... --a BA_exvivo --maxstatwinner --noverbose",
                summary="Fourteen labels like the one above, each made for one area. Where several claim a vertex, the one with the highest probability wins.",
                shows="{inside} vertices belong to an area, each to the same one in both files."),
        example(ctx, "areas-ds005003", "ds005003-sub-RS001-classic", "lh", ANNOT, 2, "lh.BA_exvivo.annot", kind="annotation", name="Areas",
                title="The same areas on a hemisphere with a glioma", command=f"{ANNOT} --s sub-RS001 --hemi lh --ctab colortable_BA.txt --l lh.BA1_exvivo.label --l lh.BA2_exvivo.label ... --a BA_exvivo --maxstatwinner --noverbose",
                summary="The tumour lies in the frontal lobe and pushes its folds aside.",
                shows="{inside} vertices belong to an area, each to the same one in both files."),
    ]  # fmt: skip
    shown = {LABEL: {"recorded-ds000005-sub-01-classic": "v1-ds000005"}, ANNOT: {"recorded-ds000005-sub-01-classic": "areas-ds000005", "recorded-ds005003-sub-RS001-classic": "areas-ds005003"}}  # fmt: skip
    return clean.document(ctx, TOOL, "mri_label2label and mris_label2annot", PROGRAMS, examples=[e for e, _ in made], entries=[c for _, c in made], tables=[], shown=shown)  # fmt: skip
