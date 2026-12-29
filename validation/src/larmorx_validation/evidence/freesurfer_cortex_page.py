# SPDX-License-Identifier: Apache-2.0
"""What the evidence pages of the cortex's clean rooms share (crate larmorx-fs-cortex): registration to the surface, values between images
and surfaces, groups and clusters, smoothness. They are made like the pages of FreeSurfer's smaller programs (:mod:`freesurfer_clean_room`);
their times are their own (``page_times.py`` in the clean room's investigations)."""

from __future__ import annotations

import json
from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core, surface
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_clean_room import Program
from larmorx_validation.figures.core import sha256

TIMES = "validation/investigations/freesurfer-cleanroom-cortex/page_times.json"
THREADS = (1, 4, 8)


def compact(ctx: core.Context, m: clean.Mesh, exact: tuple[str, ...] = ()) -> surface.Surface:
    """The hemisphere of an example in the form that takes least room: inflated (a large one drawn smaller: the form holds 128 mm) and folded.
    ``exact``: values that are kept as the program wrote them."""
    sf = surface.Surface(ctx, m.hemi, m.faces, compact=True, exact=exact)
    small = np.float32(min(1.0, 127.0 / np.abs(m.inflated).max()))
    sf.shape("inflated", "Inflated", m.inflated * small)
    sf.shape("white", "Folded", m.white)
    return sf


def subject_of(run: str) -> str:
    return "sub-" + run.split("sub-")[1].split("-")[0]


def own(run: str, *names: str) -> dict[str, Path]:
    """Files of a recorded head, by their names under the subject's folder."""
    subject = subject_of(run)
    root = common.oracles() / "freesurfer-8.2.0/runs" / run / "subjects" / subject
    return {f"{subject}/{n}": root / n for n in names}


def values(path: Path) -> np.ndarray:
    """A file of one number a vertex."""
    return clean.read(path).reshape(-1).astype("<f4")


def timed(ctx: core.Context, programs: list[Program]) -> tuple[dict, list[dict]] | None:
    """The first times of these programs' calls, where they were taken (``page_times.py``)."""
    path = ctx.repo / TIMES
    if not path.is_file():
        return None
    data = json.loads(path.read_text(encoding="utf-8"))
    names = {p.name for p in programs}
    rows = [r for r in data["calls"] if r["program"] in names]
    return (data, rows) if rows else None


def when(data: dict) -> str:
    how = "on a machine with nothing else to do" if data["quiet"] else f"first times, on a machine busy with other work (32 threads, load {data['load']}); times on a quiet machine replace them"  # fmt: skip
    return f"{data['date']}, {how}. The two programs in turns, the least of {data['rounds']} runs each; FreeSurfer's one run where it takes more than half a minute."


def speed(ctx: core.Context, programs: list[Program]) -> dict | None:
    """The chart: both programs on one thread and on eight, whole programs."""
    if not (found := timed(ctx, programs)):
        return None
    data, rows = found
    series = [{"id": f"{port}|{n}", "label": f"{name}, {fs.threads(n)}", "mark": port if n == 1 else f"{port}-open", "port": port}
              for port, name in (("original", f"FreeSurfer {fs.VERSION}"), ("clean-room", "clean room")) for n in (1, 8)]  # fmt: skip
    out = []
    for r in rows:
        s = {f"{port}|{n}": r["seconds"][str(n)][port] for n in (1, 8) for port in ("original", "clean-room")}  # fmt: skip
        out.append({"label": f"{r['program']}: {r['label']}", "input": r["label"], "seconds": s, "speedup": s["original|8"] / s["clean-room|8"]})  # fmt: skip
    axis, ticks = common.ticks_log([v for r in out for v in r["seconds"].values()], " s")
    return {"title": f"Speed, clean rooms against the original: FreeSurfer {fs.VERSION}", "axis": axis, "ticks": ticks, "series": series, "rows": out, "note": when(data),
            "caption": "Seconds for the whole program (starting, reading, computing, writing), on a log scale. The factor is how many times faster the clean room is than FreeSurfer, both on eight threads."}  # fmt: skip


def times(ctx: core.Context, programs: list[Program]) -> dict | None:
    """The same with four threads too, as numbers."""
    if not (found := timed(ctx, programs)):
        return None
    data, rows = found
    out = []
    for r in rows:
        s = r["seconds"]
        cells = [{"text": f"{s[str(n)][port]:.3g}"} for port in ("original", "clean-room") for n in THREADS]  # fmt: skip
        faster = " · ".join(f"{s[str(n)]['original'] / s[str(n)]['clean-room']:.0f}" for n in THREADS)  # fmt: skip
        out.append({"head": f"`{r['program']}`", "sub": r["label"], "cells": [*cells, {"text": faster}]})  # fmt: skip
    columns = ["Call", *(f"{name}, {n}" for name in ("FreeSurfer", "clean room") for n in THREADS), "Times faster on 1 · 4 · 8 threads"]  # fmt: skip
    return common.table("times", f"Seconds on 1, 4 and 8 threads, clean rooms against the original: FreeSurfer {fs.VERSION}", columns, out, when(data))  # fmt: skip


def document(ctx: core.Context, tool: str, title: str, programs: list[Program], made: list[tuple[dict, object]], tables: list[tuple[dict, list]], shown: dict[str, dict[str, str]]) -> dict:  # fmt: skip
    """The page's JSON: ``made`` its examples and ``tables`` its tables, each with the runs it shows."""
    doc = clean.document(ctx, tool, title, programs, examples=[e for e, _ in made], entries=[*(c for _, c in made), *(c for _, cs in tables for c in cs)], tables=[t for t, _ in tables], shown=shown)  # fmt: skip
    path = ctx.repo / TIMES
    doc["speed"] = speed(ctx, programs)
    if table := times(ctx, programs):
        doc["tables"].append(table)
    doc["provenance"]["benchmarks"] = [{"path": TIMES, "sha256": sha256(path)}] if path.is_file() else []  # fmt: skip
    return doc
