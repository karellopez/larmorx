# SPDX-License-Identifier: Apache-2.0
"""mris_inflate's evidence page: FreeSurfer 8.2.0's inflation of a hemisphere, its replica and its clean
room, on recon-all's own calls: the full call (the inflated surface and the sulcal depth) and the
quick one before the surface is repaired. Both ports give FreeSurfer's coordinates and depths, so the
examples show what the program does: which cortex the folds hide, and how it comes into sight."""

from __future__ import annotations

import re

import numpy as np

from larmorx_validation.evidence import core, surface
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence import freesurfer_surface as cortex
from larmorx_validation.evidence.common import oracles
from larmorx_validation.evidence.freesurfer_surface import SIDES, Out

TOOL = "freesurfer-mris-inflate"
PROGRAM = "mris_inflate"
ORIGINAL = fs.original_name(PROGRAM)
REPLICA_RECORD = "freesurfer-mris-inflate"
CLEAN_RECORD = "freesurfer-inflate"
RMS = re.compile(r"step (\d+): RMS=([\d.]+) \(target=([\d.]+)\)")


def outputs(hemi: str, quick: bool) -> list[Out]:
    name = f"surf/{hemi}.inflated" + (".nofix" if quick else "")
    out = [
        Out("position", name, "position", "Inflated surface", "mm", "its x, y, z (mm), as the files store them",
            "How far apart A and B put each vertex; one scale for all"),
    ]  # fmt: skip
    if not quick:
        out.append(
            Out("sulc", f"surf/{hemi}.sulc", "value", "Sulcal depth", "mm", "its sulcal depth, as the files store it",
                "The two depths' difference, A − B; one scale for all")
        )  # fmt: skip
    return out


def _small(share: float) -> str:
    return "less than 1 %" if share < 1 else f"{share:.0f} %"


def printed(ctx: core.Context, entry, sides, run: str, hemi: str, quick: bool) -> dict:
    """The surface's roughness after every fifth step, as each program prints it."""
    from larmorx_validation.parity.freesurfer_lines import said_in_log

    head = next(p for p in (oracles() / "freesurfer-8.2.0/runs" / run / "subjects").glob("*") if p.name != "fsaverage" and (p / "scripts").is_dir())  # fmt: skip
    out = f"{hemi}.inflated" + (".nofix" if quick else "")
    text = {"fs": "\n".join(said_in_log(head, PROGRAM, out))}
    for s in sides:
        if s.label in ("replica-fix", "clean-fix"):
            text[s.label] = (entry.dir / f"{s.label}.log").read_text(encoding="utf-8")
    rows = {k: [(int(a), float(b), float(c)) for a, b, c in RMS.findall(v)] for k, v in text.items()}  # fmt: skip
    steps = [r[0] for r in rows["fs"]]
    if len(steps) < 5 or any([r[0] for r in v] != steps for v in rows.values()):
        raise ValueError(f"{run} {out}: the programs' printed steps do not match")
    names = {"fs": (ORIGINAL, "original"), "replica-fix": ("replica, fix", "replica"), "clean-fix": ("clean room, fix", "clean-room")}  # fmt: skip
    series = [{"label": names[k][0], "mark": names[k][1], "y": [r[1] for r in rows[k]]} for k in names if k in rows]  # fmt: skip
    same = all(v == rows["fs"] for v in rows.values())
    return {
        "title": f"The surface gets smoother step by step, both ports against the original: {ORIGINAL}",
        "x_label": "step", "x": steps, "key": [{"label": s["label"], "mark": s["mark"]} for s in series],
        "panels": [{"label": "RMS height over the neighbours' plane", "series": series}],
        "note": f"How far the vertices lie above or below the plane through their neighbours, relative to the distance between them, as the programs print it while they run: {rows['fs'][0][1]:g} at the start and {rows['fs'][-1][1]:g} after {steps[-1]} steps; the program would stop earlier at {rows['fs'][0][2]:g}. "
        + ("The three lines lie on each other: the ports print FreeSurfer's numbers." if same else "The lines differ."),
    }  # fmt: skip


def example(ctx: core.Context, ex_id: str, head: str, hemi: str, *, quick: bool = False, title: str, summary: str, shows: str) -> tuple[dict, object]:  # fmt: skip
    run = f"{head}-classic"
    outs = outputs(hemi, quick)
    source = f"{hemi}.smoothwm" + (".nofix" if quick else "")
    which = {(True, "lh"): 1, (True, "rh"): 2, (False, "lh"): 3, (False, "rh"): 4}[(quick, hemi)]
    entry = cortex.step(ctx, TOOL, PROGRAM, f"{'quick' if quick else 'full'}-{head}-{hemi}", run, f"{PROGRAM}:{which}", SIDES, [f"surf/{source}"], outs,
                        f"recon-all's {'quick' if quick else 'full'} {PROGRAM} call, {hemi}")  # fmt: skip
    white, faces = fs.surface(entry.dir / "in" / source)
    runs = {}
    for s in SIDES:
        x, f = fs.surface(entry.dir / s.label / outs[0].base)
        if not np.array_equal(f, faces):
            raise ValueError(f"{s.label}: other faces")
        runs[s.label] = {"position": x}
        if not quick:
            runs[s.label]["sulc"] = fs.curvature(entry.dir / s.label / outs[1].base)
    sf = surface.Surface(ctx, hemi, faces)
    sf.shape("own", "Inflated", None)
    sf.shape("white", "Folded", white)
    fold = surface.bends(white, faces)
    blown = runs["fs"]["position"]
    buried = {"before": surface.in_folds(white, faces), "after": surface.in_folds(blown, faces)}
    area = surface.vertex_areas(white, faces)
    share = {k: 100 * float(area[v].sum() / area.sum()) for k, v in buried.items()}
    if not quick:
        depth = runs["fs"]["sulc"]
        sf.paint("sulc", "Sulcal depth", None, float(np.percentile(np.abs(depth), 90)), "folds", "mm",
                 "how deep each vertex lay, as each program wrote it: valleys dark, ridges light (the input has none yet: painted with its folds)", instead="folds")  # fmt: skip
    sf.paint("buried", "In the folds", buried["before"].astype("<f4"), 1.0, "sequential", "", "the cortex that looks onto another part of the cortex while the surface is folded: straight out from there one meets the fold's other bank", ends=("outside", "inside"))  # fmt: skip
    sf.paint("area", "Area change", None, 2.0, "diverging", "", "log2 of a vertex's area on the inflated surface over its area on the folded one: blue where it shrinks, apricot where it grows, by up to 4 times", instead="folds")  # fmt: skip
    sf.paint("folds", "Folds", fold, float(np.percentile(np.abs(fold), 90)), "folds", "mm",
             "how far each vertex of the folded surface lies below its neighbours, computed here, valleys dark")  # fmt: skip
    for r in runs.values():
        r["area"] = surface.area_change(r["position"], white, faces)
    lo, hi = np.percentile(surface.stretch(white, blown, faces), [5, 95])
    facts = [{"label": "In the folds", "text": f"{share['before']:.0f} % of the folded surface's area looks onto another part of the cortex (straight out, within 40 mm); of the inflated one, {_small(share['after'])}"},
             {"label": "Distances", "text": f"9 of 10 pairs of neighbouring vertices end up {lo:.2f} to {hi:.2f} times as far apart as they were; the whole area stays the same"}]  # fmt: skip
    if not quick:
        lo, hi = np.percentile(depth, [1, 99])
        facts.append({"label": "Sulcal depth", "text": f"{lo:.0f} to {hi:.0f} mm for 98 % of the vertices; the average is 0, and valleys are positive".replace("-", "−")})  # fmt: skip
    towards = surface.normals(blown, faces) @ surface.camera(hemi, "lateral")[2]
    start = int(np.argmax(np.where(towards > 0.9, fold if quick else depth, -np.inf)))
    ex = cortex.example(
        ctx, ex_id=ex_id, program=PROGRAM, tool=TOOL, entry=entry, sides=SIDES, head=head, hemi=hemi, faces=faces, sf=sf,
        source=(f"the input: {source}", "the surface with its holes, smoothed" if quick else "the hemisphere's folded surface, slightly smoothed", {"position": white}, "white"),
        outs=outs, runs=runs, effect=None, vertex=start, shape="own", paint="buried" if quick else "sulc", title=title, summary=summary,
        shows=shows.format(before=f"{share['before']:.0f} %", after=_small(share["after"]), ports="{ports}"),
        command=f"{PROGRAM} {'-no-save-sulc ' if quick else ''}{source} {outs[0].base}",
        note=f"Distances in millimetres, over the {len(white):,} vertices; *numbers that differ* counts the coordinates (x, y, z of every vertex) and the depths as the files store them. "
        "The records' threshold for both ports: every number FreeSurfer's.",
        caption=f"The {cortex.side_name(hemi)} hemisphere from its outer side" + ("; apricot: the cortex inside the folds." if quick else ", painted with its valleys (dark) and ridges (light)."),
        facts=facts, lines={"rms": printed(ctx, entry, SIDES, run, hemi, quick)},
    )  # fmt: skip
    return ex, entry


def examples(ctx: core.Context) -> tuple[list[dict], list]:
    made = [
        example(ctx, "full-ds000005", "ds000005-sub-01", "lh", title="recon-all's full call: the left hemisphere of ds000005 inflated",
                summary="More than half of the cortex lies inside its folds, where no map could show it. The program lets the surface swell like a crumpled balloon, while springs keep neighbouring points about as far apart as "
                "they were. How far each vertex travels outwards on the way is its sulcal depth: later programs find the same folds in different people by it.",
                shows="Folded, {before} of this cortex looks onto another part of the cortex; inflated, {after}. {ports} FreeSurfer's inflated surface and FreeSurfer's sulcal depth, every number."),
        example(ctx, "full-ds000228", "ds000228-sub-pixar008", "rh", title="The full call on a child of three and a half years, the right hemisphere",
                summary="A smaller brain, folded as much as the adult's.",
                shows="Folded, {before} of this cortex looks onto another part of it; inflated, {after}. {ports} FreeSurfer's surface and depths, every number."),
        example(ctx, "full-ds005003", "ds005003-sub-RS001", "lh", title="The full call on a hemisphere with a glioma",
                summary="A frontal tumour of about 70 ml pushes this hemisphere's folds aside. The program knows nothing of it: it inflates the surface it is given.",
                shows="Folded, {before} of this cortex looks onto another part of it; inflated, {after}. {ports} FreeSurfer's surface and depths, every number."),
        example(ctx, "quick-ds000005", "ds000005-sub-01", "lh", quick=True, title="The first call: the same hemisphere before its holes are repaired",
                summary="Earlier in recon-all the surface still has holes and handles, where the white matter was cut wrongly. It is inflated in that state too, without the sulcal depth (`-no-save-sulc`): "
                "the program that finds the holes starts from an inflated surface.",
                shows="Folded, {before} of the unrepaired surface looks onto another part of it; inflated, {after}. {ports} FreeSurfer's surface, every coordinate."),
    ]  # fmt: skip
    return [e for e, _ in made], [c for _, c in made]


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    exs, entries = examples(ctx)
    shown = {f"calls-{h}-classic": e for h, e in (("ds000005-sub-01", "full-ds000005"), ("ds000228-sub-pixar008", "full-ds000228"), ("ds005003-sub-RS001", "full-ds005003"))}  # fmt: skip
    cases = page.merged(
        fs.cases_of(rep, "replica"),
        page.clean_cases(ctx, clean, CLEAN_RECORD, shown, "FreeSurfer's four surfaces and two sulcal depths of {head}, every number, in `reproduce` and in `fix`"),
    )  # fmt: skip
    heads = page.heads_table({"steps": rep["recorded_steps"], **rep}, clean, PROGRAM, "surface", "Four calls a run: the quick one and the full one of each hemisphere. A call counts when the surface and the sulcal depth it writes "
                             "hold FreeSurfer's coordinates, faces and depths, every byte but the command line the surface keeps, and the exit status is the same.")  # fmt: skip
    return page.document(ctx, TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=exs, entries=entries, tables=[heads])  # fmt: skip
