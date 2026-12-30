# SPDX-License-Identifier: Apache-2.0
"""mris_curvature's evidence page: FreeSurfer 8.2.0's curvatures of a hemisphere's surface, its replica and
its clean room, on recon-all's own calls: the white surface's and the inflated one's (made comparable between people). Each
writes a number a vertex for the mean and the Gaussian curvature; both ports give FreeSurfer's numbers."""

from __future__ import annotations

import numpy as np

from larmorx_validation.evidence import core, surface
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence import freesurfer_surface as cortex
from larmorx_validation.evidence.freesurfer_surface import SIDES, Out

TOOL = "freesurfer-mris-curvature"
PROGRAM = "mris_curvature"
REPLICA_RECORD = "freesurfer-mris-curvature"
CLEAN_RECORD = "freesurfer-curvature"
WHITE = f"{PROGRAM} -w -seed 1234"
INFLATED = f"{PROGRAM} -seed 1234 -thresh .999 -n -a 5 -w -distances 10 10"


def example(ctx: core.Context, ex_id: str, call: str, head: str, hemi: str, *, title: str, summary: str, shows: str) -> tuple[dict, object]:  # fmt: skip
    white = call == "white"
    source, run = f"{hemi}.{'white.preaparc' if white else 'inflated'}", f"{head}-classic"
    unit = ("1/mm", "1/mm²") if white else ("", "")
    outs = [
        Out("H", f"surf/{source}.H", "value", "Mean curvature", unit[0], "its mean curvature, as the files store it", "The two values' difference, A − B"),
        Out("K", f"surf/{source}.K", "value", "Gaussian curvature", unit[1], "its Gaussian curvature, as the files store it", "The two values' difference, A − B"),
    ]  # fmt: skip
    place = {(True, "lh"): 1, (False, "lh"): 2, (True, "rh"): 3, (False, "rh"): 4}[(white, hemi)]
    entry = cortex.step(ctx, TOOL, PROGRAM, f"{call}-{head}-{hemi}", run, f"{PROGRAM}:{place}", SIDES, [f"surf/{source}"], outs,
                        f"recon-all's {PROGRAM} call on the {call} surface, {hemi}")  # fmt: skip
    own, faces = fs.surface(entry.dir / "in" / source)
    # the same mesh in its other shape, from the finished head
    other, f2 = fs.surface(page.finished(run, f"surf/{hemi}.{'inflated' if white else 'white.preaparc'}"))  # fmt: skip
    if not np.array_equal(faces, f2):
        raise ValueError(f"{run}: another mesh")
    runs = {s.label: {o.id: fs.curvature(entry.dir / s.label / o.base) for o in outs} for s in SIDES}  # fmt: skip
    folded = own if white else other
    sf = surface.Surface(ctx, hemi, faces)
    sf.shape("inflated", "Inflated", other if white else own)
    sf.shape("white", "Folded", folded)
    fold = surface.bends(folded, faces)
    H, K = runs["fs"]["H"], runs["fs"]["K"]
    lim = {o.id: float(np.percentile(np.abs(v), 90)) for o, v in zip(outs, (H, K), strict=True)}
    plain = " (the input has none: painted with its folds)"
    if white:
        sf.paint("H", "Mean curvature", None, lim["H"], "diverging", unit[0], "as each program wrote it: apricot in the valleys, blue on the ridges" + plain, instead="folds")  # fmt: skip
        sf.paint("K", "Gaussian curvature", None, lim["K"], "diverging", unit[1], "as each program wrote it: apricot where the surface is a cap or a cup, blue where it is a saddle" + plain, instead="folds")  # fmt: skip
    else:
        sf.paint("H", "Mean curvature", None, lim["H"], "diverging", "", "as each program wrote it, in standard deviations from the average" + plain, instead="folds")  # fmt: skip
        sf.paint("K", "Gaussian curvature", None, lim["K"], "diverging", "", "as each program wrote it, in standard deviations from the average" + plain, instead="folds")  # fmt: skip
    sf.paint("folds", "Folds", fold, float(np.percentile(np.abs(fold), 90)), "folds", "mm",
             "how far each vertex of the folded surface lies below its neighbours, computed here, valleys dark")  # fmt: skip
    towards = surface.normals(own, faces) @ surface.camera(hemi, "lateral")[2]
    start = int(np.argmax(np.where(towards > 0.95, np.where(np.abs(H) < 4 * lim["H"], H, 0), -np.inf)))  # fmt: skip
    lo, hi = np.percentile(H, [5, 95])
    klo, khi = np.percentile(K, [5, 95])
    numbers = {"n": 2 * len(H), "valley": 100 * float((H > 0).mean()), "saddle": 100 * float((K < 0).mean()), "ports": "{ports}"}  # fmt: skip
    facts = [{"label": "Mean curvature", "text": f"{lo:.2g} to {hi:.2g}{' ' + unit[0] if unit[0] else ''} for 9 of 10 vertices".replace("-", "−")},
             {"label": "Gaussian curvature", "text": f"{klo:.2g} to {khi:.2g}{' ' + unit[1] if unit[1] else ''} for 9 of 10 vertices".replace("-", "−")}]  # fmt: skip
    ex = cortex.example(
        ctx, ex_id=ex_id, program=PROGRAM, tool=TOOL, entry=entry, sides=SIDES, head=head, hemi=hemi, faces=faces, sf=sf,
        source=(f"the input: {source}", "the white surface, on the border of the white matter" if white else "the hemisphere, inflated", {}, "white" if white else "inflated"),
        outs=outs, runs=runs, effect=None, shape="white" if white else "inflated", paint="H", vertex=start, title=title, summary=summary, shows=shows.format(**numbers),
        command=f"{WHITE if white else INFLATED} {source}",
        note=f"Δ is A − B, over the {len(H):,} values of each file, one a vertex, as stored. The records' threshold for both ports: every value FreeSurfer's.",
        caption=f"The {cortex.side_name(hemi)} hemisphere from its outer side, " + ("painted with its mean curvature: apricot in the valleys, blue on the ridges." if white else "inflated, painted with the mean curvature it keeps."),
        facts=facts,
    )  # fmt: skip
    return ex, entry


def examples(ctx: core.Context) -> tuple[list[dict], list]:
    made = [
        example(ctx, "white-ds000005", "white", "ds000005-sub-01", "lh", title="recon-all's first call: the white surface of ds000005",
                summary="For each vertex the program fits a small bent sheet through its neighbours and reads two numbers from it. The mean curvature says which way the surface bends, into a valley or over a ridge. The Gaussian curvature "
                "tells a cap or a cup from a saddle. Draw the surfaces *Inflated* to see the valleys' floors.",
                shows="At {valley:.0f} % of the vertices the surface bends into a valley, at the others over a ridge; {saddle:.0f} % lie on a saddle. {ports} FreeSurfer's two curvature files, all {n:,} values."),
        example(ctx, "inflated-ds000005", "inflated", "ds000005-sub-01", "lh", title="The second call: the inflated surface, measured so that people can be compared",
                summary="The inflated surface keeps only the large shapes. The program measures them over a wide neighbourhood (10 vertices at each of 10 distances, drawn at random from a seed), averages five times and gives the values "
                "as standard deviations from the average. recon-all's registration starts from this map: it shows the shapes that everybody has.",
                shows="{ports} FreeSurfer's two files, all {n:,} values, the random draws included."),
        example(ctx, "inflated-ds005003", "inflated", "ds005003-sub-RS001", "lh", title="The second call on a hemisphere with a glioma",
                summary="A frontal tumour of about 70 ml pushes this hemisphere's folds aside, and the inflated surface keeps some of that.",
                shows="{ports} FreeSurfer's two files, all {n:,} values."),
        example(ctx, "white-ds000228", "white", "ds000228-sub-pixar008", "rh", title="The first call on a child of three and a half years, the right hemisphere",
                summary="A smaller brain, folded as much as the adult's.",
                shows="{ports} FreeSurfer's two files, all {n:,} values."),
    ]  # fmt: skip
    return [e for e, _ in made], [c for _, c in made]


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    exs, entries = examples(ctx)
    shown = {"calls-ds000005-sub-01-classic": "white-ds000005", "calls-ds005003-sub-RS001-classic": "inflated-ds005003", "calls-ds000228-sub-pixar008-classic": "white-ds000228"}  # fmt: skip
    cases = page.merged(
        fs.cases_of(rep, "replica"),
        page.clean_cases(ctx, clean, CLEAN_RECORD, shown, "FreeSurfer's eight files of {head}, every value, in `reproduce` and in `fix`"),
    )  # fmt: skip
    heads = page.heads_table(rep, clean, PROGRAM, "values", "Four calls a run: the white surface and the inflated one of each hemisphere, two files each. A call counts when both hold FreeSurfer's values, every byte, "
                             "and the exit status is the same.")  # fmt: skip
    return page.document(ctx, TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=exs, entries=entries, tables=[heads], both=True)  # fmt: skip
