# SPDX-License-Identifier: Apache-2.0
"""mris_sphere's evidence page: FreeSurfer 8.2.0's unfolding of a hemisphere onto a sphere, its replica
and its clean room, on recon-all's own calls (the pilot of FreeSurfer's pages, 2026-12-24).

The replica gives FreeSurfer's sphere; the clean room finds one of its own, as near to FreeSurfer's as
FreeSurfer's own runs with another seed are to each other: so each worked example shows FreeSurfer's
other runs beside the ports, on the same scale. FreeSurfer's spheres are its recorded run's and those
made for the clean room's specification (``validation/investigations/freesurfer-mris-sphere-compare``:
``s<k>`` another seed, ``e<k>`` the last bit of 1 % of the input's vertices changed); its band
(``band.json``) and the judged trial's figures come from that tool."""

from __future__ import annotations

import json
import re

import numpy as np

from larmorx_validation.evidence import common, core, surface, words
from larmorx_validation.evidence import freesurfer_mri_normalize as pages
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL = "freesurfer-mris-sphere"
PROGRAM = "mris_sphere"
ORIGINAL = fs.original_name(PROGRAM)
REPLICA_RECORD = "freesurfer-mris-sphere"
CLEAN_RECORD = "freesurfer-sphere"
COMPARE = "validation/investigations/freesurfer-mris-sphere-compare"
KEPT = "inputs/fs-sphere-compare"

HEADS = {
    "ds000005-sub-01": "an adult, 3 T",
    "ds000228-sub-pixar008": "a child of three and a half years",
    "ds002422-sub-02": "an adult, 1.5 T",
    "ds004173-sub-603309": "an adult, still",
    "ds005003-sub-RS001": "an adult with a glioma",
    "ds005454-sub-16": "an adult, 7 T",
}


def _kept(head: str, variant: str, call: str, hemi: str) -> str:
    return f"{KEPT}/{head}/{variant}/{call}-{hemi}/{head.split('-', 1)[1]}/surf"


def full_call(ctx: core.Context, head: str, hemi: str):
    """recon-all's full call: FreeSurfer's recorded sphere, its runs with the seeds 1 and 2, the ports."""
    sides = [
        Side("fs", "original", 4),
        Side("fs-s1", "original", 1, args=(("1234", "1"),), file=_kept(head, "s1", "full", hemi)),
        Side("fs-s2", "original", 1, args=(("1234", "2"),), file=_kept(head, "s2", "full", hemi)),
        Side("replica-fix", "replica", 4, "fix"),
        Side("replica", "replica", 4),
        Side("clean-fix", "clean-room", 4, "fix"),
        Side("clean-1", "clean-room", 1, "fix"),
    ]
    step = f"{PROGRAM}:{3 if hemi == 'lh' else 4}"
    e = fcache.entry(ctx.figures_context(), TOOL, f"full-{head}-{hemi}", f"recon-all's full {PROGRAM} call on {head}'s {hemi}: FreeSurfer 8.2.0 and LARMORX's ports",
                     fs.compute(f"{head}-classic", step, sides,
                                {f: f"surf/{hemi}.{f}" for f in ("inflated", "smoothwm", "sulc")}, {"sphere": f"surf/{hemi}.sphere"}))  # fmt: skip
    return e, sides


def quick_call(ctx: core.Context, head: str, hemi: str):
    """recon-all's quick call: FreeSurfer's recorded sphere, two runs on an input changed in its last bits."""
    sides = [
        Side("fs", "original", 4),
        Side("fs-e1", "original", 1, file=_kept(head, "e1", "quick", hemi)),
        Side("fs-e2", "original", 1, file=_kept(head, "e2", "quick", hemi)),
        Side("replica-fix", "replica", 4, "fix"),
        Side("replica", "replica", 4),
        Side("clean-fix", "clean-room", 4, "fix"),
        Side("clean-1", "clean-room", 1, "fix"),
    ]
    step = f"{PROGRAM}:{1 if hemi == 'lh' else 2}"
    e = fcache.entry(ctx.figures_context(), TOOL, f"quick-{head}-{hemi}", f"recon-all's quick {PROGRAM} call on {head}'s {hemi}: FreeSurfer 8.2.0 and LARMORX's ports",
                     fs.compute(f"{head}-classic", step, sides,
                                {f: f"surf/{hemi}.{f}" for f in ("inflated.nofix", "smoothwm.nofix")}, {"qsphere.nofix": f"surf/{hemi}.qsphere.nofix"}))  # fmt: skip
    return e, sides


def _open_tool(ctx: core.Context):
    """The specification's open tool: its measures of a sphere."""
    import importlib.util
    import sys

    path = ctx.repo / COMPARE / "sphere.py"
    spec = importlib.util.spec_from_file_location("freesurfer_mris_sphere_compare", path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = mod
    spec.loader.exec_module(mod)
    return mod


def _names(side: Side, call: str) -> tuple[str, str]:
    if side.who == "original":
        what = {"fs": "recon-all's own run", "fs-s1": "seed 1 in place of 1234", "fs-s2": "seed 2 in place of 1234",
                "fs-e1": "the last bit of 1 % of the input's vertices changed", "fs-e2": "the last bit of another 1 % changed"}[side.label]  # fmt: skip
        return ORIGINAL, what
    return fs.label(PROGRAM, side)


def _pairs(ctx: core.Context, call: str, head: str, hemi: str) -> tuple[float, float]:
    """The smallest and the largest average distance between two of FreeSurfer's five runs on a hemisphere
    (the open tool's ``band.json``: ten pairs; other seeds, or the input's last bits changed)."""
    b = json.loads((ctx.repo / COMPARE / "band.json").read_text(encoding="utf-8"))
    runs = b[call][f"{head} {hemi}"]
    first = "s" if call == "full" else "e"
    v = [r["displacement"]["turned_mean"] for k, r in runs.items() if k.startswith(first)]
    if len(v) != 10:
        raise ValueError(f"{call} {head} {hemi}: {len(v)} pairs, not ten")
    return min(v), max(v)


def example(ctx: core.Context, ex_id: str, call: str, entry, sides: list[Side], head: str, hemi: str, *,
            title: str, summary: str, shows: str, command: str) -> dict:  # fmt: skip
    info, d = entry.info(), entry.dir
    out = "sphere" if call == "full" else "qsphere.nofix"
    inflated, faces = fs.surface(d / "in" / ("inflated" if call == "full" else "inflated.nofix"))
    white, wf = fs.surface(d / "in" / ("smoothwm" if call == "full" else "smoothwm.nofix"))
    assert np.array_equal(faces, wf)
    ball = {}
    for s in sides:
        ball[s.label], f = fs.surface(d / s.label / out)
        assert np.array_equal(f, faces), s.label
    sf = surface.Surface(ctx, hemi, faces)
    sf.shape("own", "Its sphere", None)
    sf.shape("inflated", "Inflated", inflated)
    sf.shape("white", "Folded", white)
    if call == "full":
        fold = fs.curvature(d / "in" / "sulc")
        sf.paint(
            "folds",
            "Folds",
            fold,
            float(np.percentile(np.abs(fold), 90)),
            "folds",
            "mm",
            "the sulcal depth recon-all measured, valleys dark",
        )
    else:
        fold = surface.bends(white, faces)
        sf.paint(
            "folds",
            "Folds",
            fold,
            float(np.percentile(np.abs(fold), 90)),
            "folds",
            "mm",
            "how far each vertex lies below its neighbours, computed here from the folded surface, valleys dark",
        )
    sf.paint(
        "area",
        "Area change",
        None,
        2.0,
        "diverging",
        "",
        "log2 of a vertex's area on the sphere over its area on the folded surface: blue where the sphere shrinks it, apricot where it enlarges it, by up to 4 times",
    )
    sf.paint(
        "folded",
        "Folded faces",
        None,
        1.0,
        "sequential",
        "",
        "the faces that point inwards, the unfolding's faults, with the four rings of vertices around them, paler",
    )
    sf.add(
        "in",
        "input",
        "the input: " + ("inflated" if call == "full" else "inflated.nofix"),
        "the hemisphere's surface, inflated; the program unfolds it onto a sphere",
        {},
        shape="inflated",
    )

    def marks(x: np.ndarray) -> np.ndarray:
        """1 at the vertices of a folded face, less in the four rings around (a folded face is tiny on a
        sphere: without them nothing would be seen)."""
        m = np.zeros(len(x), dtype="<f4")
        m[faces[surface.folded(x, faces)].reshape(-1)] = 1.0
        for _ in range(4):
            ring = np.zeros(len(x), dtype="<f4")
            np.maximum.at(ring, faces.reshape(-1), np.repeat(m[faces].max(1), 3) * np.float32(0.8))
            m = np.maximum(m, ring)
        return m

    for s in sides:
        name, sub = _names(s, call)
        x = ball[s.label]
        sf.add(
            s.label,
            s.who,
            name,
            sub,
            {
                "position": x.reshape(-1),
                "area": surface.area_change(x, white, faces),
                "folded": marks(x),
            },
        )
    # the comparisons
    diffs = []

    def compare(a: str, b: str, kind: str, label: str, role: str, port: str) -> dict:
        m = core.compare(ball[a].reshape(-1), ball[b].reshape(-1))
        x = {"id": f"{a}-{b}", "a": a, "b": b, "kind": kind, "label": label, "role_label": role, "port": port, "links": [],
             "metrics": {"position": m}, "same": m["identical"]}  # fmt: skip
        if m["identical"]:
            x["map"] = {"mean": 0.0, "p95": 0.0, "max": 0.0, "at": 0, "scale": 0.0}
        else:
            v = surface.apart(ball[a], ball[b]).astype("<f4")
            x["map"] = {**core.blob(ctx, v), **surface.summary(v), "scale": 0.0}
            x["values"] = v
        diffs.append(x)
        return x

    others = [s.label for s in sides if s.who == "original" and s.label != "fs"]
    compare(
        "replica",
        "fs",
        "main",
        f"replica (reproduce, 4 threads) − {ORIGINAL}",
        "the replica against the original",
        "replica",
    )
    compare(
        "replica-fix",
        "fs",
        "main",
        f"replica (fix, 4 threads) − {ORIGINAL}",
        "the replica against the original",
        "replica",
    )
    clean = compare(
        "clean-fix",
        "fs",
        "main",
        f"clean room (fix, 4 threads) − {ORIGINAL}",
        "the clean room against the original",
        "clean-room",
    )
    compare(
        "clean-1",
        "clean-fix",
        "check",
        "clean room: 1 thread − 4 threads",
        "the clean room against itself: 1 and 4 threads",
        "clean-room",
    )
    own = [compare(o, "fs", "variability", f"{ORIGINAL}: {_names(next(s for s in sides if s.label == o), call)[1]} − recon-all's run",
                   "the original against itself: " + ("another seed" if call == "full" else "the input's last bits"), "original") for o in others]  # fmt: skip
    scale = max(float(np.percentile(x["values"], 99)) for x in [clean, *own])
    least, most = _pairs(ctx, call, head, hemi)
    for x in diffs:
        x["map"]["scale"] = 0.0 if x["same"] else scale
        if x is clean:
            # the vertex the page opens with: one that faces the reader, where the two spheres differ most
            towards = surface.unit(ball["fs"]) @ surface.camera(hemi, "lateral")[2]
            start = int(np.argmax(np.where(towards > 0.75, x["values"], -1.0)))
        same, m = x.pop("same"), x["map"]
        x.pop("values", None)
        if x["kind"] == "variability":
            x["verdict"] = None
            x["reason"] = (f"The yardstick: how far FreeSurfer's own answer moves when only {'the seed of its random numbers' if call == 'full' else 'the last bits of the input'} "
                           f"change{'s' if call == 'full' else ''}: {m['mean']:.2f} mm on average.")  # fmt: skip
        elif same:
            x["verdict"] = "bit-identical"
            x["reason"] = (
                "Every coordinate of every vertex, and the same faces."
                if x["kind"] == "main"
                else "The same sphere on 1 and on 4 threads, every coordinate."
            )
        elif x["port"] == "clean-room" and x["kind"] == "main":
            # one hemisphere, by FreeSurfer's own runs on it: no farther than its farthest two are apart
            x["verdict"] = "within-variability" if m["mean"] <= most else "open"
            x["reason"] = (
                f"Another sphere: {m['mean']:.2f} mm from FreeSurfer's on average. FreeSurfer's own five runs on this hemisphere lie {least:.2f} to {most:.2f} mm from each other. "
                + (
                    "The clean room draws its own random numbers and takes its own way to the result."
                    if m["mean"] <= most
                    else "So this sphere lies just beyond FreeSurfer's own spread here. The record's rule allows it: it judges the average over twelve hemispheres, which passes, "
                    "and holds a single one to twice FreeSurfer's largest distance on any (7.09 mm); the trial's table is below."
                )
            )
        else:
            x["verdict"], x["reason"] = "open", "The spheres differ; see the metrics."
    # each sphere by itself, by the open tool's measures
    tool = _open_tool(ctx)
    metric = tool.Metric(white.astype(np.float64), faces.astype(np.int64))
    rows, mine = [], {}
    for s in sides:
        q = tool.sphere_measures(ball[s.label].astype(np.float64), metric)
        mine[s.label] = q
        name, sub = _names(s, call)
        far = next((x["map"]["mean"] for x in diffs if x["a"] == s.label and x["b"] == "fs"), None)
        rows.append({"head": name, "sub": sub, "cells": [
            {"v": q["folded"], "fmt": "count"}, {"v": q["distance_error"], "fmt": "sig"}, {"v": q["area_error"], "fmt": "sig"},
            {"text": "–"} if far is None else {"v": far, "fmt": "sig"}]})  # fmt: skip
    table = {"id": f"{ex_id}-quality", "title": f"Each sphere by itself, both ports against the original: {ORIGINAL}",
             "columns": [{"label": "Sphere"}, {"label": "Folded faces", "num": True}, {"label": "Distance error, %", "num": True},
                         {"label": "Area error", "num": True}, {"label": "mm from FreeSurfer's recorded sphere, average", "num": True}],
             "rows": rows,
             "note": "Folded faces: those that point inwards. Distance error: how much the distances between vertices up to seven edges apart change from the folded surface to the sphere "
             "(370,000 pairs, the same for every sphere), as a share of those distances; no sphere can keep them all. Area error: the average of |log2| of each face's change of area. "
             f"The measures are the specification's ([its open tool](repo:{COMPARE}/README.md))."}  # fmt: skip
    # the stills
    default = {"output": "position", "shape": "own", "paint": "folds", "side": "lateral", "vertex": start,
               "panels": ["in", "fs", "replica-fix", "clean-fix"], "diffs": ["replica-fix-fs", "clean-fix-fs", *(x["id"] for x in own)],
               "compare": {"a": "fs", "b": "clean-fix"}}  # fmt: skip
    rot = surface.camera(hemi, "lateral")
    by = {x["id"]: x for x in diffs}
    post_p = {
        p: sf.poster(p, "inflated" if p == "in" else "own", "folds", rot) for p in default["panels"]
    }
    post_d, ranges = {}, {}
    for i in default["diffs"]:
        x = by[i]
        if x["map"].get("blob"):
            v = surface.apart(ball[x["a"]], ball[x["b"]])
            post_d[i] = sf.poster(x["b"], "own", "", rot, value=v, rng=scale)
            ranges[i] = scale
    panels = sf.panels
    ds = pages.data_of(head)
    sec = fs.seconds(info)
    times = "; ".join(
        f"{n} ({fs.threads(s.threads)}) {sec[s.label]:.0f}"
        for s in sides
        if sec[s.label]
        for n in [f"{_names(s, call)[0]}{', ' + s.mode if s.who != 'original' else ''}"]
    )
    f = mine["fs"]
    n_coord = 3 * len(inflated)
    order = {"panels": [p["id"] for p in panels], "groups": [
        ["The replica against the original", ["replica-fix-fs", "replica-fs"]],
        ["The clean room against the original", ["clean-fix-fs"]],
        ["The clean room against itself: thread counts", ["clean-1-clean-fix"]],
        ["The original against itself: the yardstick", [x["id"] for x in own]],
    ]}  # fmt: skip
    order["diffs"] = [i for _t, ids in order["groups"] for i in ids]
    return {
        "id": ex_id,
        "title": title,
        "summary": summary,
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {HEADS[head]}; the {'left' if hemi == 'lh' else 'right'} hemisphere, {len(inflated):,} vertices and {len(faces):,} faces. A cortical surface shows no face"},
            {"label": "Step", "text": f"recon-all's step {info['step'].split('-')[0].lstrip('0')} on this head (classic stream), its folder rebuilt as it was before the step"},
            {"label": "Command", "text": f"`{command}`"},
            {"label": "FreeSurfer's sphere", "text": f"{f['folded']:,} folded faces of {len(faces):,}; distance error {f['distance_error']:.1f} %, area error {f['area_error']:.2f}"},
            {"label": "Seconds", "text": f"{times}. FreeSurfer's is recon-all's own run; the ports ran beside other work (load {info['load']:.0f}): a first estimate"},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
        ],
        "surface": sf.describe(),
        "outputs": [{"id": "position", "label": "coordinates (mm)", "unit": "mm", "windows": []}],
        "panels": panels,
        "diffs": diffs,
        "default": default,
        "poster": {"aspect": 1, "panels": post_p, "diffs": post_d, "ranges": ranges,
                   "caption": f"The {'left' if hemi == 'lh' else 'right'} hemisphere from its outer side; the spheres painted with the folds of the cortex, valleys dark; the maps show how far apart two spheres put each vertex."},
        "chain": None,
        "tables": [table],
        "metrics_note": f"Δ is A − B in millimetres, over the {n_coord:,} coordinates (x, y, z of every vertex) as the files store them, on a sphere of radius 100 mm. Two spheres may also differ by "
        "a turn of the whole sphere, which the next program undoes; so the maps and the first three columns give the distance along the sphere after the best rotation, and the last two compare the files' numbers as they stand.",
        "provenance": common.provenance(info, f"{TOOL}/{entry.case}", [ds],
                                        [f"FreeSurfer's other runs: kept from the specification's comparison (`oracles/{KEPT}/{head}`), made with `{COMPARE}/sphere.py`"]),
        "order": order,
        "shows": {
            "text": shows.format(clean=clean["map"]["mean"], least=least, most=most)
            + ("" if clean["map"]["mean"] <= most else " So it lies just beyond FreeSurfer's own spread here; over twelve hemispheres the average is within it ([the trial](#trial))."),
            "verdicts": [{"diff": f"{p}-fs", "port": by[f"{p}-fs"]["port"], "verdict": by[f"{p}-fs"]["verdict"]} for p in ("replica-fix", "clean-fix")],
        },
    }  # fmt: skip


def examples(ctx: core.Context) -> tuple[list[dict], list]:
    a, sa = full_call(ctx, "ds000005-sub-01", "lh")
    g, sg = full_call(ctx, "ds005003-sub-RS001", "lh")
    q, sq = quick_call(ctx, "ds000005-sub-01", "lh")
    exs = [
        example(ctx, "full-ds000005", "full", a, sa, "ds000005-sub-01", "lh", title="recon-all's full call: the left hemisphere of ds000005 unfolded onto a sphere",
                command="mris_sphere -seed 1234 lh.inflated lh.sphere",
                summary="Every person's cortex folds differently. To compare people, recon-all lays each hemisphere out on a sphere, keeping the distances between neighbouring points as well as "
                "a sphere can; the next program then turns and stretches that sphere until its folds match the average brain's. The program starts from random directions, so another "
                "seed gives another sphere, as good as the first: that is the measure for the clean room.",
                shows="The replica gives FreeSurfer's sphere, every coordinate of every vertex. The clean room finds a sphere of its own, {clean:.2f} mm from FreeSurfer's on average; five runs of "
                "FreeSurfer with other seeds lie {least:.2f} to {most:.2f} mm from each other. Neighbouring vertices are about 1 mm apart."),
        example(ctx, "full-ds005003", "full", g, sg, "ds005003-sub-RS001", "lh", title="The full call on a hemisphere with a glioma",
                command="mris_sphere -seed 1234 lh.inflated lh.sphere",
                summary="This hemisphere holds a frontal tumour of about 70 ml, so its folds are not a healthy brain's. The program knows nothing of that: it unfolds the surface it is given.",
                shows="The replica gives FreeSurfer's sphere, every coordinate. The clean room's lies {clean:.2f} mm from it on average; five runs of FreeSurfer with other seeds lie {least:.2f} to {most:.2f} mm from each other."),
        example(ctx, "quick-ds000005", "quick", q, sq, "ds000005-sub-01", "lh", title="recon-all's quick call: the same hemisphere before its holes are repaired",
                command="mris_sphere -q -p 6 -a 128 -seed 1234 lh.inflated.nofix lh.qsphere.nofix",
                summary="Earlier in recon-all the surface still has holes and handles, places where the white matter was cut wrongly. The quick call lays that surface out roughly; faces that stay folded on "
                "this sphere show the next program where the holes are. Paint the spheres with *Folded faces* to see them, and draw them on the inflated surface to see where on the cortex they lie.",
                shows="The replica gives FreeSurfer's sphere, every coordinate. The clean room's lies {clean:.2f} mm from it on average; FreeSurfer's own answers lie {least:.2f} to {most:.2f} mm from each other when the last bit of 1 % of "
                "the input's vertices changes."),
    ]  # fmt: skip
    return exs, [a, g, q]


# --------------------------------------------------------------------------------- the records


def trial(ctx: core.Context) -> dict:
    """The clean room's judged trial (its figures as the clean room's investigation reports them)."""
    text = fs.repo_file(
        ctx.repo,
        "validation/investigations/freesurfer-cleanroom-surfaces/README.md",
        "The judged trial",
    ).read_text(encoding="utf-8")
    part = text[text.index("## `mris_sphere`") :]
    rows, call = [], ""
    for line in part.splitlines():
        c = [x.strip() for x in line.strip("|").split("|")]
        if not line.startswith("|") or len(c) != 5 or set(line) <= set("|- ") or c[0] == "call":
            continue
        call = c[0] or call
        kind = "the full call" if call.startswith("full") else "the quick call"
        rows.append(
            {
                "head": kind,
                "sub": c[1],
                "cells": [
                    {"text": x.replace("-", "−") if re.match(r"^[-+]", x) else x}
                    for x in (c[4], c[2], c[3])
                ],
                "verdict": "within-variability",
            }
        )
        if len(rows) == 14:
            break
    return {"id": "trial", "title": f"The judged trial, the clean room against the original: {ORIGINAL}, 72 spheres of twelve hemispheres",
            "columns": [{"label": "Call, and what is measured"}, {"label": "FreeSurfer to itself"}, {"label": "clean room to FreeSurfer"}, {"label": "The limit, set before"}],
            "rows": rows,
            "note": "Averages over both hemispheres of six heads, three runs of the clean room each. The rule and its limits were written down before the clean room existed "
            "([the specification](repo:specs/freesurfer-mris-sphere.md), §6.3). *What comes after* is FreeSurfer's own next programs, run on the clean room's spheres."}  # fmt: skip


def band(ctx: core.Context) -> dict:
    """FreeSurfer's own spread and distortion, hemisphere by hemisphere (the open tool's ``band.json``)."""
    b = json.loads((ctx.repo / COMPARE / "band.json").read_text(encoding="utf-8"))
    rows = []
    for name in b["full"]:
        full, quick = b["full"][name], b["quick"][name]
        head, hemi = name.rsplit(" ", 1)

        def mean(runs: dict, keep) -> float:
            return float(
                np.mean([r["displacement"]["turned_mean"] for k, r in runs.items() if keep(k)])
            )

        seeds = mean(full, lambda k: k.startswith("s"))
        bits = mean(quick, lambda k: k.startswith("e"))
        ref = next(iter(full.values()))["reference"]
        rows.append({"head": head, "sub": f"{HEADS.get(head, '')}; {'left' if hemi == 'lh' else 'right'}", "cells": [
            {"v": ref["folded"], "fmt": "count"}, {"v": ref["distance_error"], "fmt": "sig"}, {"v": seeds, "fmt": "sig"}, {"v": bits, "fmt": "sig"}]})  # fmt: skip
    return {"id": "band", "title": f"Variability, the original against itself: {ORIGINAL} on twelve hemispheres",
            "columns": [{"label": "Hemisphere"}, {"label": "Folded faces of the recorded sphere", "num": True}, {"label": "Its distance error, %", "num": True},
                        {"label": "Full call: mm between runs with other seeds", "num": True}, {"label": "Quick call: mm when the input's last bits change", "num": True}],
            "rows": rows,
            "note": "Averages over the vertices and over the pairs of FreeSurfer's five runs of each call on each hemisphere, along the sphere (radius 100 mm), after the best rotation. "
            f"From [`band.json`](repo:{COMPARE}/README.md)."}  # fmt: skip


def clean_cases(ctx: core.Context, rec: dict) -> list[dict]:
    text = fs.repo_file(ctx.repo, f"docs/validation/{CLEAN_RECORD}.md").read_text(encoding="utf-8")
    what = dict(re.findall(r"^\| `([^`]+)` \| \w+ \| [^|]+ \| (.+?) \|$", text, re.M))
    out = []
    for r in rec["results"]:
        name, n = (
            r["case"],
            next(
                (
                    re.match(r"(\d+) lines", k)
                    for k in r.get("measured", {})
                    if re.match(r"\d+ lines", k)
                ),
                None,
            ),
        )
        near, ok = name.startswith("near-"), r["status"] == "pass"
        verdict = "open" if not ok else "within-variability" if near else "bit-identical"
        far = next(
            (
                v
                for k, v in {**r.get("measured", {}), **r.get("reported", {})}.items()
                if "mm" in k and isinstance(v, int | float)
            ),
            None,
        )
        why = (
            "another sphere, within the record's limits"
            + (
                f": {far:.2f} mm from FreeSurfer's recorded one on average"
                if far is not None
                else ""
            )
            if near
            else "FreeSurfer's sphere, every coordinate it kept, taken operation by operation (the clean room's exact way)"
            if name.startswith("exact-")
            else "FreeSurfer's exit status, lines and files, every one, in `reproduce`"
        )
        case = {"id": name, "category": "recon-all" if r["category"] == "recorded" else r["category"],
                "description": (f"{n.group(1)} command lines: " if n else "") + what.get(name, ""), "command": "",
                "results": {"clean-room": {"outcome": r["status"], "verdict": verdict, "checks": f"{r['checks_passed']}/{r['checks_total']}", "reason": why}}}  # fmt: skip
        shown = {
            "near-full-ds000005-sub-01-classic": "full-ds000005",
            "near-quick-ds000005-sub-01-classic": "quick-ds000005",
            "near-full-ds005003-sub-RS001-classic": "full-ds005003",
        }
        if name in shown:
            case["example"] = shown[name]
        out.append(case)
    return out


def implementation(cases: list[dict], impl: str, record: str) -> dict:
    name = impl.replace("-", " ")
    return common.implementation(cases, impl, f"{name} against the original: {ORIGINAL} (standard comparison)", name, f"docs/validation/{record}.md", "experimental",
                                 title=f"Agreement, {name} against the original: FreeSurfer `{PROGRAM}` {fs.VERSION}", comparison="standard comparison", port=impl)  # fmt: skip


def export(ctx: core.Context) -> dict:
    rep = pages._load(ctx, REPLICA_RECORD)
    clean = (
        pages._load(ctx, CLEAN_RECORD)
        if fs.repo_file(ctx.repo, f"docs/validation/{CLEAN_RECORD}.json").is_file()
        else None
    )
    exs, entries = examples(ctx)
    cs = fs.cases_of(rep, "replica")
    impls = [implementation(cs, "replica", REPLICA_RECORD)]
    records = pages._source(
        ctx, REPLICA_RECORD, {**rep, "larmorx_commit": rep["commit"], "generated": rep["date"]}
    )
    if clean:
        cs = pages.merged(cs, clean_cases(ctx, clean))
        impls.append(implementation(cs, "clean-room", CLEAN_RECORD))
        records += pages._source(ctx, CLEAN_RECORD, clean)
    return {
        "schema": 1,
        "tool": TOOL,
        "title": PROGRAM,
        "provenance": {
            "exporter": core.tree_hash(ctx.repo, "validation/src/larmorx_validation/evidence"),
            "records": records,
            "benchmarks": [],
            "cache": [fcache.provenance(x) for x in entries],
            "command": f"python -m larmorx_validation evidence {TOOL} --site <site>",
        },
        "implementations": impls,
        "category_labels": pages.CATEGORIES,
        "cases": cs,
        "cases_total": len(cs),
        "tables": [trial(ctx), band(ctx)] if clean else [band(ctx)],
        "examples": exs,
        "speed": pages.speed_chart(rep.get("speed", []), PROGRAM, rep.get("speed_note", "")),
        "presentation": words.PRESENTATION,
    }
