# SPDX-License-Identifier: Apache-2.0
"""A worked example of a FreeSurfer program that changes a cortical surface or writes values on it
(mris_inflate, mris_smooth, mris_curvature): one recorded step of recon-all, FreeSurfer's output
beside the ports', on one mesh (:mod:`surface`). Both ports give FreeSurfer's numbers in these
programs, so what an example shows is mostly what the program does, with the comparisons beside it."""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass, replace
from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core, surface, surface_cut
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

#: FreeSurfer at 4 threads and at 1 (two recorded runs of recon-all), each port by default and with
#: ``reproduce``, the clean room at 1 thread too.
SIDES = [
    Side("fs", "original", 4),
    Side("fs-1", "original", 1, recording="{}-1thread"),
    Side("replica-fix", "replica", 4, "fix"),
    Side("replica", "replica", 4),
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
    Side("clean-1", "clean-room", 1),
]


@dataclass(frozen=True)
class Out:
    """One output of a program: a surface's coordinates (``position``) or a number a vertex (``value``)."""

    id: str  # the panels' array and the comparisons' key
    file: str  # the file, relative to the subject's folder
    kind: str
    name: str  # on the viewer's button
    unit: str
    where: str  # the line above a vertex's numbers
    map_note: str = ""  # what the comparisons' maps show
    names: dict[str, str] | None = None  # a value's name (a region's)

    @property
    def base(self) -> str:
        return Path(self.file).name


def side_name(hemi: str) -> str:
    return "left" if hemi == "lh" else "right"


def step(ctx: core.Context, tool: str, program: str, case: str, run: str, which: str, sides: list[Side], inputs: list[str], outs: list[Out],
         what: str):  # fmt: skip
    """The step's figures-cache entry: ``which`` its place ("mris_inflate:3")."""
    sides = [replace(s, recording=s.recording.format(run)) for s in sides]
    return fcache.entry(ctx.figures_context(), tool, case, f"{what} on {run}: FreeSurfer 8.2.0's program and LARMORX's ports",
                        fs.compute(run, which, sides, {Path(f).name: f for f in inputs}, {o.base: o.file for o in outs}))  # fmt: skip


def comparisons(ctx: core.Context, program: str, sides: list[Side], outs: list[Out], values: dict[str, dict[str, np.ndarray]],
                effect: tuple[str, str] | None, compact: bool = False, tune: Callable[[list[dict]], list[dict]] | None = None,
                judge: Callable[[dict], dict | None] | None = None) -> list[dict]:  # fmt: skip
    """Every comparison with its numbers and its maps, an output each. ``values``: run -> output -> array;
    ``effect``: the words of FreeSurfer's output less its input (the run ``in``); ``compact``: a distance's map is computed
    by the viewer, from the two surfaces. ``tune``: a page's own list of comparisons, made of the usual one; ``judge``: its
    verdict and reason (none: the usual ones) for a comparison with numbers that differ."""
    diffs = fs.comparisons(program, sides, "fs")
    if tune:
        diffs = tune(diffs)
    if effect:
        diffs.append({"id": "fs-in", "a": "fs", "b": "in", "kind": "effect", "label": f"{fs.original_name(program)} − its input", "port": "original", "links": [],
                      "role_label": "the original against its input: what the program changed", "on": "a"})  # fmt: skip
    for x in diffs:
        x["metrics"], x["maps"] = {}, {}
        for o in outs:
            a, b = (values[x[k]].get(o.id) for k in ("a", "b"))
            if a is None or b is None:
                continue
            m = core.compare(a.reshape(-1), b.reshape(-1))
            x["metrics"][o.id] = m
            if m["identical"]:
                x["maps"][o.id] = {"mean": 0.0, "p95": 0.0, "max": 0.0, "at": 0, "scale": 0.0}
                continue
            d = a.astype(np.float64) - b.astype(np.float64)
            v = (d if o.kind == "value" else np.linalg.norm(d.reshape(-1, 3), axis=1)).astype("<f4")
            kept = {"from": [f"{x[k]}:{o.id}" for k in ("a", "b")]} if compact and o.kind == "position" else core.blob(ctx, v)  # fmt: skip
            x["maps"][o.id] = {**kept, **surface.summary(np.abs(v)), "scale": float(np.percentile(np.abs(v), 99))}  # fmt: skip
    same = {x["id"]: all(m["identical"] for m in x["metrics"].values()) for x in diffs}
    files = " and in ".join(f"`{o.base}`" for o in outs)
    fs.exact_verdicts([x for x in diffs if x["kind"] != "effect"], same, files, program)
    if judge:
        for x in diffs:
            if x["kind"] != "effect":
                x.update(judge(x) or {})
    if effect:
        diffs[-1]["verdict"], diffs[-1]["reason"] = None, effect[1]
    return diffs


def example(ctx: core.Context, *, ex_id: str, program: str, tool: str, entry, sides: list[Side], head: str, hemi: str, faces: np.ndarray, sf: surface.Surface,
            source: tuple[str, str, dict, str], outs: list[Out], runs: dict[str, dict[str, np.ndarray]], effect: tuple[str, str] | None,
            shape: str, paint: str, title: str, summary: str, shows: str | Callable[[dict], str], command: str, note: str, caption: str,
            facts: list[dict], side: str = "lateral", zoom: float = 1.0, vertex: int | None = None, lines: dict | None = None,
            tables: list | None = None, cut: surface_cut.Cut | None = None, tune: Callable[[list[dict]], list[dict]] | None = None,
            judge: Callable[[dict], dict | None] | None = None, where: dict | None = None, times: str = "",
            names: dict[str, tuple[str, str]] | None = None, shown: tuple[list[str], list[str]] = ([], [])) -> dict:  # fmt: skip
    """The example's JSON. ``source``: the input panel's name, its line, its arrays and the shape it is drawn on; ``runs``:
    a run's arrays (its outputs and its own paints); ``shows``: the sentence, or a function of the comparisons; ``cut``: the
    image cut through the chosen vertex, with these surfaces' lines (a panel's or ``shapes:<id>``). ``tune`` and ``judge``:
    see :func:`comparisons`; ``where`` and ``times``: the facts on the call and its seconds when it is no recorded step; ``names``: a run's
    own name and second line; ``shown``: further runs and comparisons that the page shows at first."""
    info = entry.info()
    name, sub, arrays, on = source
    sf.add("in", "input", name, sub, arrays, shape=on)
    for s in sides:
        label, line = (names or {}).get(s.label) or fs.label(program, s)
        sf.add(s.label, s.who, label, line, runs[s.label])
    diffs = comparisons(
        ctx, program, sides, outs, {"in": arrays, **runs}, effect, sf.compact, tune, judge
    )
    by = {x["id"]: x for x in diffs}
    ports = [s.label for s in sides if s.who != "original" and s.mode == "fix"]
    first = outs[0]
    if vertex is None:  # the vertex facing the reader that the program moved most
        towards = surface.normals(runs["fs"]["position"].reshape(-1, 3), faces) @ surface.camera(hemi, side)[2]  # fmt: skip
        d = np.linalg.norm((runs["fs"]["position"].astype(np.float64) - arrays["position"]).reshape(-1, 3), axis=1)  # fmt: skip
        vertex = int(np.argmax(np.where(towards > 0.8, d, -1.0)))
    default = {"output": first.id, "shape": shape, "paint": paint, "side": side, "vertex": vertex, "zoom": zoom, "panels": ["in", "fs", *shown[0], *ports],
               "diffs": [*(["fs-in"] if effect else []), *(f"{p}-fs" for p in ports), *shown[1]], "compare": {"a": "in" if effect else "fs", "b": "fs" if effect else ports[-1]}}  # fmt: skip
    rot = surface.camera(hemi, side)
    near = {"zoom": zoom, "at": vertex}
    post_p = {
        p["id"]: sf.poster(p["id"], p.get("shape", shape), paint, rot, **near)
        for p in sf.panels
        if p["id"] in default["panels"]
    }
    post_d, ranges = {}, {}
    for i in default["diffs"]:
        x = by[i]
        m = x["maps"].get(first.id)
        if m and (m.get("blob") or m.get("from")):
            on_ = x.get("on", "b")
            p = next(q for q in sf.panels if q["id"] == x[on_])
            d = (runs[x["a"]] if x["a"] != "in" else arrays)[first.id].astype(np.float64) - (runs[x["b"]] if x["b"] != "in" else arrays)[first.id]  # fmt: skip
            v = d if first.kind == "value" else np.linalg.norm(d.reshape(-1, 3), axis=1)
            post_d[i] = sf.poster(p["id"], p.get("shape", shape), "", rot, value=v, rng=m["scale"], signed=first.kind == "value", **near)  # fmt: skip
            ranges[i] = m["scale"]
    cuts = {}
    if cut:
        named = {x.of: sf.values[x.of if ":" in x.of else f"{x.of}:position"] for x in cut.lines}
        cuts["cut"], cut_still = surface_cut.store(ctx, cut, named, faces, vertex)
    ds = page.data_of(head)
    extra = [["The original against its input: what the program changed", ["fs-in"]]] if effect else []  # fmt: skip
    accounted = ("bit-identical", "identical-cr", "d13") if judge else ("bit-identical",)
    good = all(x["verdict"] in accounted for x in diffs if x["kind"] == "main")
    n_ports = "Both ports give" if len(ports) == 2 else "The clean room gives" if ports == ["clean-fix"] else "The replica gives"  # fmt: skip
    text = shows(by) if callable(shows) else shows
    return {
        "id": ex_id, "title": title, "summary": summary,
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {page.HEADS[head]}; the {side_name(hemi)} hemisphere, {sf.count:,} vertices and {len(faces):,} faces. A cortical surface shows no face"},
            where or {"label": "Step", "text": f"recon-all's step {info['step'].split('-')[0].lstrip('0')} on this head (classic stream), its folder rebuilt as it was before the step"},
            {"label": "Command", "text": f"`{command}`"},
            *facts,
            {"label": "Seconds", "text": times or page.seconds(program, sides, info)},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
        ],
        "surface": sf.describe(),
        "outputs": [{"id": o.id, "kind": o.kind, "name": o.name, "label": f"{o.base}: {o.name.lower()}", "unit": o.unit, "windows": [], "where": o.where, "map_note": o.map_note, **({"names": o.names} if o.names else {})} for o in outs],
        "panels": sf.panels, "diffs": diffs, "default": default,
        "poster": {"aspect": 1, "panels": post_p, "diffs": post_d, "ranges": ranges, "caption": caption, **({"cut": cut_still} if cut else {})},
        "chain": None, "metrics_note": note,
        "provenance": common.provenance(info, f"{tool}/{entry.case}", [ds]),
        "order": fs.order(sf.panels, diffs, extra),
        "shows": {
            "text": text.replace("{ports}", n_ports).replace(", and Both", ", and both") if good else "The outputs differ; see the metrics.",
            "verdicts": [{"diff": f"{p}-fs", "port": by[f"{p}-fs"]["port"], "verdict": by[f"{p}-fs"]["verdict"]} for p in ports],
        },
        **cuts,
        **({"lines": lines} if lines else {}),
        **({"tables": tables} if tables else {}),
    }  # fmt: skip
