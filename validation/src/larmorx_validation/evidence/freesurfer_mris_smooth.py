# SPDX-License-Identifier: Apache-2.0
"""mris_smooth's evidence page: FreeSurfer 8.2.0's smoothing of a hemisphere's surface, its replica and its
clean room, on recon-all's own calls: the surface as it was cut out of the voxels (ten averages) and the
white surface (three). Both ports give FreeSurfer's coordinates, so the examples show what the program does
to the surface: the angles between neighbouring faces, and how far each vertex moves."""

from __future__ import annotations

import numpy as np

from larmorx_validation.evidence import core, surface
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence import freesurfer_surface as cortex
from larmorx_validation.evidence.freesurfer_surface import SIDES, Out

TOOL = "freesurfer-mris-smooth"
PROGRAM = "mris_smooth"
REPLICA_RECORD = "freesurfer-mris-smooth"
CLEAN_RECORD = "freesurfer-smooth"
#: a call: its place among recon-all's (left, right), its input and output, its command
CALLS = {
    "first": ((1, 2), "orig.nofix", "smoothwm.nofix", "-nw -seed 1234"),
    "second": ((3, 4), "white.preaparc", "smoothwm", "-n 3 -nw -seed 1234"),
}


def example(ctx: core.Context, ex_id: str, call: str, head: str, hemi: str, *, title: str, summary: str, shows: str, zoom: float) -> tuple[dict, object]:  # fmt: skip
    places, source, target, options = CALLS[call]
    source, target, run = f"{hemi}.{source}", f"{hemi}.{target}", f"{head}-classic"
    out = Out("position", f"surf/{target}", "position", "Smoothed surface", "mm", "its x, y, z (mm), as the files store them",
              "How far apart A and B put each vertex")  # fmt: skip
    entry = cortex.step(ctx, TOOL, PROGRAM, f"{call}-{head}-{hemi}", run, f"{PROGRAM}:{places[hemi == 'rh']}", SIDES, [f"surf/{source}"], [out],
                        f"recon-all's {call} {PROGRAM} call, {hemi}")  # fmt: skip
    before, faces = fs.surface(entry.dir / "in" / source)
    runs = {}
    for s in SIDES:
        x, f = fs.surface(entry.dir / s.label / target)
        if not np.array_equal(f, faces):
            raise ValueError(f"{s.label}: other faces")
        runs[s.label] = {"position": x}
    after = runs["fs"]["position"]
    sf = surface.Surface(ctx, hemi, faces)
    sf.shape("own", "Smoothed", None)
    sf.shape("before", "As it was", before)
    # the angles: how much the faces around a vertex are tilted against each other
    angles = {k: surface.tilt(x, faces) for k, x in (("in", before), *((k, r["position"]) for k, r in runs.items()))}  # fmt: skip
    for k, r in runs.items():
        r["tilt"] = angles[k]
    top = float(np.percentile(angles["in"], 95))
    sf.paint("tilt", "Roughness", None, top, "sequential", "degrees", "the average angle between neighbouring faces around each vertex")  # fmt: skip
    fold = surface.bends(after, faces)
    sf.paint("folds", "Folds", fold, float(np.percentile(np.abs(fold), 90)), "folds", "mm",
             "how far each vertex of the smoothed surface lies below its neighbours, computed here, valleys dark")  # fmt: skip
    moved = np.linalg.norm(after.astype(np.float64) - before, axis=1)
    areas = [float(surface.vertex_areas(x, faces).sum()) / 100 for x in (before, after)]
    mean = [float(angles[k].mean()) for k in ("in", "fs")]
    numbers = {"rough": mean[0], "smooth": mean[1], "moved": float(moved.mean()), "far": float(np.percentile(moved, 99)), "most": float(moved.max()),
               "area0": areas[0], "area1": areas[1], "ports": "{ports}"}  # fmt: skip
    # the vertex the page opens at: on the outer side, amid the roughest neighbourhood that is no fault of the mesh
    towards = surface.normals(after, faces) @ surface.camera(hemi, "lateral")[2]
    near = np.linalg.norm(after - np.median(after, axis=0), axis=1)
    start = int(np.argmax(np.where((towards > 0.9) & (near < np.percentile(near, 60)), moved, -1.0)))  # fmt: skip
    ex = cortex.example(
        ctx, ex_id=ex_id, program=PROGRAM, tool=TOOL, entry=entry, sides=SIDES, head=head, hemi=hemi, faces=faces, sf=sf,
        source=(f"the input: {source}", "the surface as it was cut out of the white matter's voxels" if call == "first" else "the white surface, placed on the border of the white matter",
                {"position": before, "tilt": angles["in"]}, "before"),
        outs=[out], runs=runs, effect=("", f"What the program does: it moves each vertex {numbers['moved']:.2f} mm on average, 99 of 100 by less than {numbers['far']:.2f} mm, one by {numbers['most']:.1f} mm."),
        shape="own", paint="tilt", vertex=start, zoom=zoom, title=title, summary=summary, shows=shows.format(**numbers),
        command=f"{PROGRAM} {options} {source} {target}",
        note=f"Distances in millimetres, over the {len(before):,} vertices; *numbers that differ* counts the coordinates (x, y, z of every vertex) as the files store them. "
        "The records' threshold for both ports: every coordinate FreeSurfer's.",
        caption=f"The {cortex.side_name(hemi)} hemisphere from its outer side" + (f", {zoom:g} times enlarged" if zoom > 1 else "") + "; apricot: neighbouring faces at an angle. The first map shows how far the program moved each vertex.",
        facts=[
            {"label": "Roughness", "text": f"neighbouring faces meet at an angle of {mean[0]:.0f}° on average before and {mean[1]:.0f}° after"},
            {"label": "Area", "text": f"{areas[0]:,.0f} cm² before and {areas[1]:,.0f} cm² after: the steps' sides are gone"},
        ],
    )  # fmt: skip
    return ex, entry


def examples(ctx: core.Context) -> tuple[list[dict], list]:
    made = [
        example(ctx, "first-ds000005", "first", "ds000005-sub-01", "lh", zoom=3.5, title="recon-all's first call: the stairs of the voxels smoothed away",
                summary="The first surface runs along the sides of the white matter's voxels, cubes of 1 mm: it is all steps. The program puts every vertex at the average of itself and its neighbours, ten times. "
                "What is left are the folds.",
                shows="Neighbouring faces meet at {rough:.0f}° on average before and at {smooth:.0f}° after, and for that a vertex moves {moved:.2f} mm on average. {ports} FreeSurfer's surface, every coordinate."),
        example(ctx, "second-ds000005", "second", "ds000005-sub-01", "lh", zoom=3.5, title="The second call: the white surface, smoothed a little",
                summary="By now the surface lies on the border of the white matter. Three averages take out what is left of the noise; the inflation starts from the result.",
                shows="The angle between neighbouring faces goes from {rough:.0f}° to {smooth:.0f}° on average, and a vertex moves {moved:.2f} mm. {ports} FreeSurfer's surface, every coordinate."),
        example(ctx, "first-ds005003", "first", "ds005003-sub-RS001", "lh", zoom=1.0, title="The first call on a hemisphere with a glioma",
                summary="The whole hemisphere, not enlarged. A frontal tumour of about 70 ml pushes its folds aside, and its unrepaired surface has more faults than a healthy one's.",
                shows="Neighbouring faces meet at {rough:.0f}° on average before and at {smooth:.0f}° after. {ports} FreeSurfer's surface, every coordinate."),
    ]  # fmt: skip
    return [e for e, _ in made], [c for _, c in made]


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    exs, entries = examples(ctx)
    shown = {"calls-ds000005-sub-01-classic": "first-ds000005", "calls-ds005003-sub-RS001-classic": "first-ds005003"}  # fmt: skip
    cases = page.merged(
        fs.cases_of(rep, "replica"),
        page.clean_cases(ctx, clean, CLEAN_RECORD, shown, "FreeSurfer's four surfaces of {head}, every coordinate, in `reproduce` and in `fix`"),
    )  # fmt: skip
    heads = page.heads_table({"steps": rep["recorded_steps"], **rep}, clean, PROGRAM, "surface", "Four calls a run: the first and the second one of each hemisphere. A call counts when the surface it writes "
                             "holds FreeSurfer's coordinates and faces, every byte but the command line it keeps, and the exit status is the same.")  # fmt: skip
    return page.document(ctx, TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=exs, entries=entries, tables=[heads], both=True)  # fmt: skip
