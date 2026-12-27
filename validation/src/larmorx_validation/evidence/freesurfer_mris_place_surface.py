# SPDX-License-Identifier: Apache-2.0
"""mris_place_surface's evidence page: FreeSurfer 8.2.0's placement of the white and the pial surface, its replica and
its clean room, on recon-all's own calls: the first white surface, the pial surface, and the pial surface placed again
on a T2-weighted image. Both ports give FreeSurfer's coordinates, so the examples show what the program does: each
surface on its mesh, and in the image it was placed in, cut through any vertex (:mod:`surface_cut`)."""

from __future__ import annotations

from dataclasses import replace

import numpy as np

from larmorx_validation.evidence import core, surface
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence import freesurfer_surface as cortex
from larmorx_validation.evidence import surface_cut as sc
from larmorx_validation.evidence.freesurfer_surface import SIDES, Out

TOOL = "freesurfer-mris-place-surface"
PROGRAM = "mris_place_surface"
REPLICA_RECORD = "freesurfer-mris-place-surface"
CLEAN_RECORD = "freesurfer-place"
ORIGINAL = fs.original_name(PROGRAM)
T1 = "brain.finalsurfs.mgz"
#: A call: its place among recon-all's (left, right), its input and output, and its options on the page.
CALLS = {
    "white": ((1, 2), "orig", "white.preaparc", "--white ... --nsmooth 5"),
    "pial": ((5, 6), "white", "pial.T1", "--pial ... --nsmooth 0 --rip-label ... --pin-medial-wall ... --repulse-surf {h}.white --white-surf {h}.white"),
    "t2": ((7, 8), "pial.T1", "pial.T2", "--pial ... --nsmooth 0 --rip-label ... --repulse-surf {h}.white --white-surf {h}.white --mmvol T2.mgz T2"),
}  # fmt: skip


def bright(volume: tuple[np.ndarray, np.ndarray, np.ndarray], xyz: np.ndarray) -> np.ndarray:
    """The image's value at each point, between its eight nearest voxels."""
    from scipy.ndimage import map_coordinates

    v, origin, side = volume
    at = ((xyz.astype(np.float64) - origin) / side).T
    return map_coordinates(v.astype(np.float64), at, order=1).astype("<f4")


def profile(volume, xyz: np.ndarray, faces: np.ndarray, use: np.ndarray, steps: np.ndarray) -> list[float]:  # fmt: skip
    """The image's average value on the way through a surface, along each vertex's normal."""
    n = surface.normals(xyz, faces)
    return [round(float(bright(volume, xyz + d * n)[use].mean()), 3) for d in steps]


def _profiles(volume, series: list[tuple[str, str, np.ndarray]], faces: np.ndarray, use: np.ndarray, note: str) -> dict:  # fmt: skip
    steps = np.arange(-3.0, 3.01, 0.25)
    rows = [{"label": name, "mark": mark, "y": profile(volume, x, faces, use, steps)} for name, mark, x in series]  # fmt: skip
    return {
        "title": f"The image's brightness on the way through the surface, both ports against the original: {ORIGINAL}",
        "x_label": "millimetres from the surface, inwards to the left, outwards to the right", "x": [float(s) for s in steps],
        "key": [{"label": r["label"], "mark": r["mark"]} for r in rows],
        "panels": [{"label": "average brightness", "series": rows}], "note": note,
    }  # fmt: skip


def example(ctx: core.Context, ex_id: str, call: str, head: str, hemi: str, *, stream: str = "classic", title: str, summary: str, shows: str, zoom: float,
            side: str = "lateral") -> tuple[dict, object]:  # fmt: skip
    places, source, target, options = CALLS[call]
    source, target, run = f"{hemi}.{source}", f"{hemi}.{target}", f"{head}-{stream}"
    second = call == "t2"
    inputs = [f"surf/{source}", f"mri/{T1}", *(["surf/" + f"{hemi}.white", "mri/T2.mgz"] if second else [])]  # fmt: skip
    out = Out("position", f"surf/{target}", "position", "Placed surface", "mm", "its x, y, z (mm), here to 0.01 mm",
              "How far apart A and B put each vertex")  # fmt: skip
    sides = [replace(s) for s in SIDES if not (second and s.label == "fs-1")]
    entry = cortex.step(ctx, TOOL, PROGRAM, f"{call}-{head}-{hemi}", run, f"{PROGRAM}:{places[hemi == 'rh']}", sides, inputs, [out],
                        f"recon-all's {PROGRAM} call for {target}")  # fmt: skip
    before, faces = fs.surface(entry.dir / "in" / source)
    runs = {}
    for s in sides:
        x, f = fs.surface(entry.dir / s.label / target)
        if not np.array_equal(f, faces):
            raise ValueError(f"{s.label}: other faces")
        runs[s.label] = {"position": x}
    after = runs["fs"]["position"]
    t1 = sc.volume(entry.dir / "in" / T1)
    moved = np.linalg.norm(after.astype(np.float64) - before, axis=1)
    use = moved > 0
    sf = surface.Surface(ctx, hemi, faces, compact=True)
    sf.shape("own", "Placed", None)
    sf.shape("before", "As it was", before)
    numbers = {"moved": float(moved.mean()), "far": float(np.percentile(moved, 99)), "most": float(moved.max()), "still": int((~use).sum()), "ports": "{ports}",
               "vertices": len(before)}  # fmt: skip
    numbers["minutes"] = fs.seconds(entry.info())["fs"] / 60
    lines, extra = {}, []
    if call == "white":
        value = {k: bright(t1, x) for k, x in (("in", before), *((k, r["position"]) for k, r in runs.items()))}  # fmt: skip
        middle = float(np.median(value["fs"]))
        for k, r in runs.items():
            r["bright"] = value[k] - middle
        sf.paint("bright", "Brightness", None, 20.0, "diverging", "", f"how much brighter (apricot) or darker (blue) than {middle:.0f} the image is where the vertex lies",
                 ends=(f"{middle - 20:.0f}", f"{middle + 20:.0f}"))  # fmt: skip
        arrays, paint = {"position": before, "bright": value["in"] - middle}, "bright"
        text = ("the smoothed border of the white matter's voxels, its holes repaired", "The input")
    else:
        white = before if call == "pial" else fs.surface(entry.dir / "in" / f"{hemi}.white")[0]
        thick = fs.curvature(page.finished(run, f"surf/{hemi}.thickness"))
        sf.paint("thickness", "Thickness", thick - 2.5, 1.5, "diverging", "", f"thin cortex blue, thick cortex apricot: FreeSurfer's own map ({hemi}.thickness), which the same program makes of the two finished surfaces",
                 ends=("1 mm", "4 mm"))  # fmt: skip
        arrays, paint = {"position": before}, "thickness"
        numbers["thick"] = float(thick[use].mean())
        text = (("the white surface, on the border between white matter and cortex", "The white surface")
                if call == "pial" else ("the pial surface as it was placed on the T1-weighted image", "The pial surface of the T1"))  # fmt: skip
        if second:
            sf.shape("white", "The white surface", white)
            extra = [sc.Line("shapes:white", "the white surface", "other")]
    if not second:
        fold = surface.bends(before if call == "pial" else after, faces)
        sf.paint("folds", "Folds", fold, float(np.percentile(np.abs(fold), 90)), "folds", "mm", "how far each vertex lies below its neighbours, computed here, valleys dark")  # fmt: skip
    if call == "pial":
        marks = [("the white surface", "input", before), (ORIGINAL, "original", after), ("replica, fix", "replica", runs["replica-fix"]["position"]),
                 ("clean room, fix", "clean-room", runs["clean-fix"]["position"])]  # fmt: skip
        lines["profile"] = _profiles(t1, marks, faces, use, f"`{T1}`, the average over the {int(use.sum()):,} vertices of the cortex. Through the white surface the image falls from white matter "
                                     "to cortex, and the surface lies where it falls fastest. The pial surface lies where the cortex gives way to the dark fluid around it; farther out the next fold begins. "
                                     "The lines of FreeSurfer and of both ports lie on each other: the surfaces are the same.")  # fmt: skip
    # the vertex the page opens at: on the side looked at, not at its edge, moved as few others are
    towards = surface.normals(after, faces) @ surface.camera(hemi, side)[2]
    near = np.linalg.norm(after - np.median(after, axis=0), axis=1)
    goal = float(np.percentile(moved, 90 if call == "pial" else 99.5))
    start = int(np.argmin(np.where((towards > 0.8) & (near < np.percentile(near, 60)), np.abs(moved - goal), np.inf)))  # fmt: skip
    numbers["here"] = float(moved[start])
    images = [sc.Image("t1", "T1", f"{T1}: the T1-weighted image without the skull, normalised, as the program reads it", entry.dir / "in" / T1, (15, 135))]  # fmt: skip
    if second:
        images.insert(0, sc.Image("t2", "T2", "T2.mgz: the T2-weighted image on the same voxels, normalised; shown to 5 mm around the brain", entry.dir / "in" / "T2.mgz", (20, 300), brain=entry.dir / "in" / T1))  # fmt: skip
    drawn = [
        *extra,
        sc.Line("in", f"{text[1].lower().replace('the t1', 'the T1')}: {source}", "input"),
        sc.Line("fs", f"FreeSurfer: {target}", "original"),
        sc.Line("replica-fix", "replica", "replica"),
        sc.Line("clean-fix", "clean room", "clean-room"),
    ]
    ex = cortex.example(
        ctx, ex_id=ex_id, program=PROGRAM, tool=TOOL, entry=entry, sides=sides, head=head, hemi=hemi, faces=faces, sf=sf,
        source=(f"the input: {source}", text[0], arrays, "before"),
        outs=[out], runs=runs, effect=("", f"What the program does: it moves each vertex {numbers['moved']:.2f} mm on average, 99 of 100 by less than {numbers['far']:.2f} mm, one by {numbers['most']:.1f} mm."),
        shape="own", paint=paint, vertex=start, zoom=zoom, side=side, title=title, summary=summary.format(**numbers), shows=shows.format(**numbers),
        command=f"{PROGRAM} --i {source} --o {target} --invol {T1} --wm wm.mgz --seg aseg.presurf.mgz {options.format(h=hemi)}",
        note=f"Distances in millimetres, over the {len(before):,} vertices; *numbers that differ* counts the coordinates (x, y, z of every vertex) as the files store them. "
        "The records' threshold for both ports: every coordinate FreeSurfer's.",
        caption=f"The {cortex.side_name(hemi)} hemisphere from its {'outer' if side == 'lateral' else 'inner'} side" + (f", {zoom:g} times enlarged" if zoom > 1 else "") + ". The first map shows how far the program moved each vertex.",
        facts=[], lines=lines or None,
        cut=sc.Cut(images, drawn, fields=(40, 90), around=[fs.surface(page.finished(run, f"surf/{hemi}.pial"))[0]], note="FreeSurfer's line is wide and light; the ports' are dashes in it, blue the replica's, orange the clean room's: they follow the same line."),
    )  # fmt: skip
    return ex, entry


def examples(ctx: core.Context) -> tuple[list[dict], list]:
    made = [
        example(ctx, "pial-ds000005", "pial", "ds000005-sub-01", "lh", zoom=1.0, title="The pial surface: from the white matter's border out to the cortex's",
                summary="The program starts from the finished white surface and moves every vertex outwards until the image says that the cortex ends. The two banks of a fold often touch, with no dark line between them; "
                "there the surface's own forces keep it smooth and keep it from passing through itself. The distance between the two surfaces is the cortex's thickness.",
                shows="A vertex moves {moved:.1f} mm outwards on average; the cortex is {thick:.2f} mm thick. {ports} FreeSurfer's surface, every coordinate of its {vertices:,} vertices."),
        example(ctx, "white-ds000005", "white", "ds000005-sub-01", "lh", zoom=2.5, title="The first white surface: from the voxels to the image",
                summary="The input still follows the voxels that an earlier step called white matter, smoothed. The program moves it to where the image itself falls fastest from the white matter's brightness to the cortex's, "
                "between the voxels too.",
                shows="A vertex moves {moved:.2f} mm on average, one by {most:.1f} mm; the marked one by {here:.1f} mm. {ports} FreeSurfer's surface, every coordinate."),
        example(ctx, "t2-ds000256", "t2", "ds000256-sub-CTS203", "lh", stream="classic-t2pial", zoom=1.0, title="A second image: the pial surface placed again on a T2",
                summary="On a T1-weighted image the membranes and vessels around the brain can be as bright as the cortex; on a T2-weighted one they are dark. With `-T2pial` recon-all calls the program once more for each hemisphere: it starts from the "
                "pial surface of the T1 and looks for the cortex's end on the T2. It is recon-all's longest call: {minutes:.0f} minutes here for FreeSurfer, on four threads.",
                shows="The second image moves a vertex {moved:.2f} mm on average, one by {most:.1f} mm. {ports} FreeSurfer's surface, every coordinate."),
    ]  # fmt: skip
    return [e for e, _ in made], [c for _, c in made]


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    exs, entries = examples(ctx)
    shown = {"calls-ds000005-sub-01-classic": "pial-ds000005", "calls-ds000256-sub-CTS203-classic-t2pial": "t2-ds000256"}  # fmt: skip
    cases = page.merged(
        fs.cases_of(rep, "replica"),
        page.clean_cases(ctx, clean, CLEAN_RECORD, shown, "every surface and map of {head}, every coordinate and value, and every line of the log, in `reproduce` and in `fix`"),
    )  # fmt: skip
    heads = page.heads_table(rep, clean, PROGRAM, "surfaces and maps", "recon-all's calls of a run: the first white surface, the white surface and the pial one of each hemisphere (with a T2, the pial one again), and the maps of curvature, area and "
                             "thickness the same program makes. A call counts when the file it writes holds FreeSurfer's values, every byte but the command line it keeps, and the exit status is the same.")  # fmt: skip
    return page.document(ctx, TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=exs, entries=entries, tables=[heads])  # fmt: skip
