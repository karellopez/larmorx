# SPDX-License-Identifier: Apache-2.0
"""mris_expand's evidence page: FreeSurfer 8.2.0's surface at a share of the cortex's thickness (the one in the middle, which
sMRIPrep asks for) and at a distance in millimetres, beside the clean room, on recorded heads. It is no step of recon-all, so the
export runs both programs itself (:func:`freesurfer_clean_room.calls`; FreeSurfer's need some minutes to half an hour each)."""

from __future__ import annotations

import json
import re

import numpy as np

from larmorx_validation.evidence import core, surface
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence import freesurfer_surface as cortex
from larmorx_validation.evidence import surface_cut as sc
from larmorx_validation.evidence.freesurfer_clean_room import CALLED, Call, Program
from larmorx_validation.figures.core import sha256

TOOL = "freesurfer-mris-expand"
PROGRAM = "mris_expand"
ORIGINAL = fs.original_name(PROGRAM)
RECORD = "freesurfer-expand"
REPLICA_RECORD = "freesurfer-mris-expand"
#: Both programs in turns: ``validation/investigations/freesurfer-cleanroom-place/speed/expand_times.py``.
TIMES = "validation/investigations/freesurfer-cleanroom-place/speed/expand_times.json"
T1 = "brain.finalsurfs.mgz"
#: Farther than this from the plain middle of the two surfaces, a vertex counts as put elsewhere (the files keep about 0.00001 mm).
ELSEWHERE = 0.001


def apart(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    return np.linalg.norm(a.astype(np.float64) - b, axis=1)


def _number(v: float, form: str) -> dict:
    return {"text": format(v, form)}


def _positions(entry, name: str, faces: np.ndarray) -> dict[str, dict]:
    runs = {}
    for s in CALLED:
        x, f = fs.surface(entry.dir / s.label / name)
        if not np.array_equal(f, faces):
            raise ValueError(f"{s.label}: other faces")
        runs[s.label] = {"position": x}
    return runs


def _cut(run: str, hemi: str, text: str, target: str, pial: np.ndarray) -> sc.Cut:
    image = sc.Image("t1", "T1", f"{T1}: the T1-weighted image without the skull, normalised, in which the two surfaces were placed", page.finished(run, f"mri/{T1}"), (15, 135))  # fmt: skip
    lines = [
        sc.Line("in", f"the white surface: {hemi}.white", "input"),
        sc.Line("shapes:pial", f"the pial surface: {hemi}.pial", "other"),
        sc.Line("fs", f"FreeSurfer: {target}", "original"),
        sc.Line("clean-fix", "clean room", "clean-room"),
    ]
    return sc.Cut([image], lines, fields=(20, 40, 90), around=[pial], note=text)


def _facing(after: np.ndarray, faces: np.ndarray, hemi: str, wanted: np.ndarray) -> int:
    """The vertex where ``wanted`` is largest, on the outer side and not at its edge."""
    towards = surface.normals(after, faces) @ surface.camera(hemi, "lateral")[2]
    near = np.linalg.norm(after - np.median(after, axis=0), axis=1)
    return int(np.argmax(np.where((towards > 0.8) & (near < np.percentile(near, 60)), wanted, -np.inf)))  # fmt: skip


def middle(ctx: core.Context, ex_id: str, head: str, hemi: str, *, title: str, summary: str) -> tuple[dict, object]:  # fmt: skip
    """sMRIPrep's call: half of the thickness."""
    run, source, target = f"{head}-classic", f"{hemi}.white", f"{hemi}.midthickness"
    files = {f"{hemi}.{x}": page.finished(run, f"surf/{hemi}.{x}") for x in ("white", "pial", "sphere", "thickness")}  # fmt: skip
    call = Call((PROGRAM, "-thickness", source, "0.5", target), files, {target: target})
    entry = clean.calls(ctx, TOOL, f"{ex_id}-{hemi}", f"sMRIPrep's {PROGRAM} call on {run}'s files: FreeSurfer 8.2.0's program and LARMORX's clean room", call)  # fmt: skip
    before, faces = fs.surface(entry.dir / "in" / source)
    pial, _ = fs.surface(entry.dir / "in" / f"{hemi}.pial")
    thick = fs.curvature(entry.dir / "in" / f"{hemi}.thickness")
    runs = _positions(entry, target, faces)
    after = runs["fs"]["position"]
    half = (before.astype(np.float64) + pial) / 2
    use = apart(before, pial) > 0
    sf = surface.Surface(ctx, hemi, faces, compact=True)
    sf.shape("own", "The middle", None)
    sf.shape("before", "White", before)
    sf.shape("pial", "Pial", pial)
    sf.paint("thickness", "Thickness", thick - 2.5, 1.5, "diverging", "", f"thin cortex blue, thick cortex apricot ({hemi}.thickness, one of the inputs)", ends=("1 mm", "4 mm"))  # fmt: skip
    fold = surface.bends(after, faces)
    sf.paint("folds", "Folds", fold, float(np.percentile(np.abs(fold), 90)), "folds", "mm", "how far each vertex of the middle surface lies below its neighbours, computed here, valleys dark")  # fmt: skip
    moved = apart(after, before)
    off = apart(after, half)
    rows = []
    for name, x, verdict in ((ORIGINAL, after, None), ("clean room", runs["clean-fix"]["position"], True), ("the plain middle of the two surfaces, computed here", half, None)):  # fmt: skip
        a, b, c = apart(x, before)[use], apart(x, pial)[use], apart(x, half)
        same = verdict and np.array_equal(x, after)
        rows.append({"head": name, "cells": [_number(a.mean(), ".4f"), _number(b.mean(), ".4f"), _number(int((c > ELSEWHERE).sum()), ","), _number(c.max(), ".2f"),
                                             {"verdict": "bit-identical" if same else "open"} if verdict else {"text": "–"}]})  # fmt: skip
    table = {
        "id": "middle", "title": f"Where the surface in the middle lies: {ORIGINAL} and the clean room",
        "columns": [{"label": "Surface"}, *({"label": x, "num": True} for x in ("mm from the white surface", "mm from the pial surface", f"vertices more than {ELSEWHERE} mm off the plain middle", "the farthest, mm")),
                    {"label": "Verdict"}],
        "rows": rows, "note": f"The first two: averages over the {int(use.sum()):,} vertices where the cortex has a thickness.",
    }  # fmt: skip
    ex = cortex.example(
        ctx, ex_id=ex_id, program=PROGRAM, tool=TOOL, entry=entry, sides=CALLED, head=head, hemi=hemi, faces=faces, sf=sf,
        source=(f"an input: {source}", "the white surface, on the border between white matter and cortex", {"position": before}, "before"),
        outs=[cortex.Out("position", f"surf/{target}", "position", "Middle surface", "mm", "its x, y, z (mm), here to 0.01 mm", "How far apart A and B put each vertex")],
        runs=runs, effect=("", f"What the program does: it moves each vertex {moved.mean():.2f} mm on average, 99 of 100 by less than {np.percentile(moved, 99):.2f} mm, one by {moved.max():.1f} mm."),
        shape="own", paint="thickness", vertex=_facing(after, faces, hemi, -np.abs(moved - np.percentile(moved, 90))), title=title, summary=summary,
        shows=f"A vertex moves {moved[use].mean():.2f} mm outwards on average, half of the {apart(before, pial)[use].mean():.2f} mm to its own point of the pial surface. {{ports}} FreeSurfer's surface, every coordinate of its {len(before):,} vertices, "
        f"also of the {int((off > ELSEWHERE).sum()):,} that FreeSurfer's search puts elsewhere than in the plain middle.",
        command=" ".join(call.argv), where=clean.step_facts({}, "") | {"text": "sMRIPrep's own (no step of recon-all), run for this page on a recorded head's files"},
        times=clean.seconds(PROGRAM, CALLED, entry.info()),
        note=f"Distances in millimetres, over the {len(before):,} vertices; *numbers that differ* counts the coordinates (x, y, z of every vertex) as the files store them. "
        "The record's threshold: every coordinate FreeSurfer's.",
        caption=f"The {cortex.side_name(hemi)} hemisphere's middle surface from its outer side, painted with the cortex's thickness. The first map shows how far the program moved each vertex.",
        facts=[{"label": "Thickness", "text": f"{thick[use].mean():.2f} mm on average. It is measured to the nearest point of the other surface, so it is less than the way to a vertex's own point"},
               {"label": "The plain middle", "text": f"{int((off > ELSEWHERE).sum()):,} of {len(before):,} vertices lie more than {ELSEWHERE} mm from the point halfway between the two surfaces, one by {off.max():.2f} mm: a table below"}],
        tables=[table], cut=_cut(run, hemi, "Yellow: the white surface; green: the pial one. FreeSurfer's middle surface is the wide light line; the clean room's are the dashes in it: they follow the same line.", target, pial),
    )  # fmt: skip
    return ex, entry


def distance(ctx: core.Context, ex_id: str, head: str, hemi: str, mm: int, *, title: str, summary: str) -> tuple[dict, object]:  # fmt: skip
    """A surface moved outwards by a distance, as far as the folds leave room."""
    run, source, target = f"{head}-classic", f"{hemi}.white", f"{hemi}.expanded"
    call = Call((PROGRAM, source, str(mm), target), {source: page.finished(run, f"surf/{source}")}, {target: target})  # fmt: skip
    entry = clean.calls(ctx, TOOL, f"{ex_id}-{hemi}", f"{PROGRAM} by {mm} mm on {run}'s white surface: FreeSurfer 8.2.0's program and LARMORX's clean room", call)  # fmt: skip
    before, faces = fs.surface(entry.dir / "in" / source)
    pial, _ = fs.surface(page.finished(run, f"surf/{hemi}.pial"))
    runs = _positions(entry, target, faces)
    after = runs["fs"]["position"]
    for r in runs.values():
        r["moved"] = apart(r["position"], before).astype("<f4")
    moved = runs["fs"]["moved"].astype(np.float64)
    short = moved < 0.9 * mm
    sf = surface.Surface(ctx, hemi, faces, compact=True)
    sf.shape("own", "Expanded", None)
    sf.shape("before", "White", before)
    sf.shape("pial", "Pial", pial)
    sf.paint("moved", "How far it moved", None, float(mm), "sequential", "mm", f"how far each vertex lies from where it was: pale where the folds left less room than {mm} mm")  # fmt: skip
    fold = surface.bends(before, faces)
    sf.paint("folds", "Folds", fold, float(np.percentile(np.abs(fold), 90)), "folds", "mm", "how far each vertex of the white surface lies below its neighbours, computed here, valleys dark")  # fmt: skip
    areas = [float(surface.vertex_areas(x, faces).sum()) / 100 for x in (before, after)]
    ex = cortex.example(
        ctx, ex_id=ex_id, program=PROGRAM, tool=TOOL, entry=entry, sides=CALLED, head=head, hemi=hemi, faces=faces, sf=sf,
        source=(f"the input: {source}", "the white surface, on the border between white matter and cortex", {"position": before, "moved": np.zeros(len(before), "<f4")}, "before"),
        outs=[cortex.Out("position", f"surf/{target}", "position", "Expanded surface", "mm", "its x, y, z (mm), here to 0.01 mm", "How far apart A and B put each vertex")],
        runs=runs, effect=("", f"What the program does: it moves each vertex {moved.mean():.2f} mm on average, the {int(short.sum()):,} of the narrow folds by less than {0.9 * mm:.1f} mm."),
        shape="own", paint="moved", vertex=_facing(after, faces, hemi, np.where(short, -np.abs(moved - 0.7 * mm), -9.0)), title=title, summary=summary,
        shows=f"{100 * short.mean():.0f} of 100 vertices are held back: they move less than {0.9 * mm:.1f} of the {mm} mm. {{ports}} FreeSurfer's surface, every coordinate.",
        command=" ".join(call.argv), where=clean.step_facts({}, ""), times=clean.seconds(PROGRAM, CALLED, entry.info()),
        note=f"Distances in millimetres, over the {len(before):,} vertices; *numbers that differ* counts the coordinates (x, y, z of every vertex) as the files store them. "
        "The record's threshold: every coordinate FreeSurfer's.",
        caption=f"The {cortex.side_name(hemi)} hemisphere, moved outwards, from its outer side: pale where it was held back. The first map shows how far the program moved each vertex.",
        facts=[{"label": "Area", "text": f"{areas[0]:,.0f} cm² before and {areas[1]:,.0f} cm² after"}],
        cut=_cut(run, hemi, f"Yellow: the white surface; green: the pial one, for comparison (the program does not read it). The wide light line is FreeSurfer's surface {mm} mm out, the dashes in it the clean room's: where two banks of a fold are near each other, both stop before they meet.", target, pial),
    )  # fmt: skip
    return ex, entry


def examples(ctx: core.Context) -> tuple[list[dict], list]:
    made = [
        middle(ctx, "middle-ds000005", "ds000005-sub-01", "lh", title="The surface in the middle of the cortex",
               summary="The call of sMRIPrep, and so of fMRIPrep: half of the cortex's thickness outwards from the white surface. Data from the cortex are drawn on this surface, and the grey matter of a CIFTI file lies on it."),
        distance(ctx, "distance-ds000005", "ds000005-sub-01", "lh", 2, title="Two millimetres outwards, as far as the folds allow",
                 summary="Without `-thickness` the number is a distance in millimetres, the same for every vertex. In a narrow fold the two banks would meet before that; the program stops them there, so that the surface never passes through itself."),
        middle(ctx, "middle-ds005003", "ds005003-sub-RS001", "rh", title="The same call on the head with a glioma",
               summary="A larger surface, from a head whose folds a frontal tumour of about 70 ml pushes aside."),
    ]  # fmt: skip
    return [e for e, _ in made], [c for _, c in made]


# ----------------------------------------------------------------------------------- the records


def cases_of(ctx: core.Context, rec: dict) -> list[dict]:
    """The clean room's record as the case explorer lists it."""
    out = page.clean_cases(ctx, rec, RECORD, {"call-ds000005-sub-01-classic-lh": "middle-ds000005"}, "")  # fmt: skip
    for c in out:
        if c["category"] == "recon-all":
            hemi = "left" if c["id"].endswith("lh") else "right"
            head = c["id"].removeprefix("call-")[:-3]
            c["category"] = "heads"
            c["description"] = f"sMRIPrep's call on {head}, the {hemi} hemisphere"
            c["results"]["clean-room"]["reason"] = (
                "every vertex's coordinates and every line FreeSurfer prints, in `reproduce` and in `fix`"
            )
        c["description"] = re.sub(r"^(\d+) command lines: \1 lines drawn", r"\1 command lines drawn", c["description"])  # fmt: skip
        c["results"] = {PROGRAM.replace("_", "-"): c["results"].pop("clean-room")}
    return out


def heads_table(rep: dict, rec: dict) -> dict:
    """sMRIPrep's call on every recorded head that the two records hold."""
    done = {r["case"].removeprefix("call-"): r["status"] == "pass" for r in rec["results"] if r["case"].startswith("call-")}  # fmt: skip
    rows = []
    for h in rep["heads"]:
        key = f"{h['head']}-classic-{h['hemi']}"
        good = {m: h[m]["same surface"] and h[m]["same output"] for m in ("reproduce", "fix")}
        mine = done.pop(key, None)
        rows.append({"head": h["head"], "sub": f"{cortex.side_name(h['hemi'])} hemisphere, classic stream", "cells": [
            {"v": h["vertices"], "fmt": "count"}, *({"text": "every coordinate" if good[m] else "others"} for m in ("reproduce", "fix")),
            {"text": "every coordinate, both modes" if mine else "not in its record" if mine is None else "others"}], "verdict": "bit-identical" if all(good.values()) and mine is not False else "open"})  # fmt: skip
    for key, good in done.items():
        head, stream, hemi = re.match(r"(.+?)-(classic-base|classic|v8)-(lh|rh)$", key).groups()
        stream = {"v8": "FreeSurfer 8's stream", "classic-base": "the template of two sessions"}.get(stream, "classic stream")  # fmt: skip
        run = key[:-3]
        n = len(fs.surface(page.finished(run, f"surf/{hemi}.white"))[0])
        rows.append({"head": head, "sub": f"{cortex.side_name(hemi)} hemisphere, {stream}", "cells": [
            {"v": n, "fmt": "count"}, {"text": "not in its record"}, {"text": "not in its record"}, {"text": "every coordinate, both modes" if good else "others"}], "verdict": "bit-identical" if good else "open"})  # fmt: skip
    return {"id": "heads", "title": f"sMRIPrep's call on recorded heads, both ports against the original: {ORIGINAL}",
            "columns": [{"label": "Head"}, {"label": "Vertices", "num": True}, {"label": "replica, reproduce: FreeSurfer's"}, {"label": "replica, fix: FreeSurfer's"}, {"label": "clean room: FreeSurfer's"}],
            "rows": rows, "note": "What the two records hold. FreeSurfer needs a quarter to three quarters of an hour for one of these calls, so each record has its own choice of heads. A call counts when every vertex lies where FreeSurfer puts it and every line of the output is the same, "
            "but for the time and the memory it took."}  # fmt: skip


def speed(ctx: core.Context) -> dict | None:
    path = ctx.repo / TIMES
    if not path.is_file():
        return None
    data = json.loads(path.read_text(encoding="utf-8"))
    note = f"{data['date']}, " + ("on a machine with nothing else to do" if data["quiet"] else f"first times, on a machine busy with other work (32 threads, load {data['load']}); times on a quiet machine replace them") \
        + f". The two programs in turns, the least of {data['rounds']} runs of the clean room and FreeSurfer's one run."  # fmt: skip
    out = page.speed_chart(data["calls"], PROGRAM, note)
    out["title"] = f"Speed, the clean room against the original: {ORIGINAL}"
    out["caption"] = "Seconds for the whole program (starting, reading, computing, writing), on a log scale. The factor is how many times faster the clean room is than FreeSurfer, both on four threads."  # fmt: skip
    return out


def export(ctx: core.Context) -> dict:
    rep, rec = page.load(ctx, REPLICA_RECORD), page.load(ctx, RECORD)
    exs, entries = examples(ctx)
    program = Program(PROGRAM, RECORD, replica=REPLICA_RECORD)
    out = clean.document(ctx, TOOL, PROGRAM, [program], examples=exs, entries=entries, tables=[heads_table(rep, rec)])  # fmt: skip
    cases = cases_of(ctx, rec)
    timed = ctx.repo / TIMES
    out["cases"], out["cases_total"] = cases, len(cases)
    out["implementations"] = [clean.implementation(cases, program)]
    out["category_labels"] = {**clean.CATEGORIES, "heads": "sMRIPrep's call on recorded heads"}
    dated = {**rep, "larmorx_commit": rep["commit"], "generated": rep["date"]}
    out["provenance"]["records"] = [*page.source(ctx, REPLICA_RECORD, dated), *page.source(ctx, RECORD, rec)]  # fmt: skip
    out["provenance"]["benchmarks"] = [{"path": TIMES, "sha256": sha256(timed)}] if timed.is_file() else []  # fmt: skip
    out["speed"] = speed(ctx)
    return out
