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


def speed(ctx: core.Context, programs: list[Program]) -> dict | None:
    """The two programs in turns on 1, 4 and 8 threads (``page_times.py``), whole programs, the least of the rounds. FreeSurfer's times on
    several threads only where its program has threads."""
    path = ctx.repo / TIMES
    if not path.is_file():
        return None
    data = json.loads(path.read_text(encoding="utf-8"))
    names = {p.name for p in programs}
    rows = [r for r in data["calls"] if r["program"] in names]
    if not rows:
        return None
    marks = {1: "", 4: "-open", 8: "-small"}
    series = [{"id": f"{port}|{n}", "label": f"{name}, {fs.threads(n)}", "mark": f"{port}{marks[n]}" if n < 8 else f"{port}-open", "port": port}
              for port, name in (("original", f"FreeSurfer {fs.VERSION}"), ("clean-room", "clean room")) for n in THREADS]  # fmt: skip
    out = []
    for r in rows:
        s = {f"{port}|{n}": r["seconds"][str(n)][port] for n in THREADS for port in ("original", "clean-room") if r["seconds"][str(n)].get(port)}  # fmt: skip
        best = next(s[f"original|{n}"] for n in (8, 4, 1) if f"original|{n}" in s)
        out.append({"label": f"{r['program']}: {r['label']}", "input": r["label"], "seconds": s, "speedup": best / s["clean-room|8"]})  # fmt: skip
    axis, ticks = common.ticks_log([v for r in out for v in r["seconds"].values()], " s")
    return {"title": f"Speed, clean rooms against the original: FreeSurfer {fs.VERSION}", "axis": axis, "ticks": ticks, "series": series, "rows": out,
            "note": f"{data['date']}, "
            + ("on a machine with nothing else to do" if data["quiet"] else f"first times, on a machine busy with other work (32 threads, load {data['load']}); times on a quiet machine replace them")
            + f". The two programs in turns, the least of {data['rounds']} runs each; FreeSurfer's one run where it takes more than half a minute.",
            "caption": "Seconds for the whole program (starting, reading, computing, writing), on a log scale. The factor is how many times faster the clean room is on eight threads than FreeSurfer on eight, or on one where its program has no threads."}  # fmt: skip


def document(ctx: core.Context, tool: str, title: str, programs: list[Program], made: list[tuple[dict, object]], tables: list[tuple[dict, list]], shown: dict[str, dict[str, str]]) -> dict:  # fmt: skip
    """The page's JSON: ``made`` its examples and ``tables`` its tables, each with the runs it shows."""
    doc = clean.document(ctx, tool, title, programs, examples=[e for e, _ in made], entries=[*(c for _, c in made), *(c for _, cs in tables for c in cs)], tables=[t for t, _ in tables], shown=shown)  # fmt: skip
    timed = ctx.repo / TIMES
    doc["speed"] = speed(ctx, programs)
    doc["provenance"]["benchmarks"] = [{"path": TIMES, "sha256": sha256(timed)}] if timed.is_file() else []  # fmt: skip
    return doc
