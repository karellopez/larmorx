# SPDX-License-Identifier: Apache-2.0
"""What the evidence pages of recon-all's scripts share (``crates/larmorx-fs-scripts``, clean rooms beside FreeSurfer 8.2.0's own
scripts): an example whose outputs are numbers or labels on one hemisphere, a recorded step of recon-all each."""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx_validation.evidence import core, surface
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence import freesurfer_surface as cortex

TIMES = "validation/investigations/freesurfer-cleanroom-scripts/page_times.json"
#: The cortex's label, and what lies outside it.
CORTEX = {1: (199, 103, 23, "cortex")}


def map_of(path: Path) -> np.ndarray:
    """A map with a number a vertex (``.mgh``), as stored."""
    return clean.read(path).reshape(-1).astype("<f4")


def drawn(inflated: np.ndarray) -> np.ndarray:
    """An inflated surface as the page draws it: smaller where it is wider than the page's coordinates reach (128 mm to either side)."""
    wide = float(np.abs(inflated).max())
    return inflated if wide < 127 else (inflated * (127 / wide)).astype("<f4")


def label_of(count: int) -> Callable[[Path], np.ndarray]:
    """A label file as a number a vertex: 1 at its vertices, 0 at the others."""

    def read(path: Path) -> np.ndarray:
        out = np.zeros(count, dtype="<f4")
        out[np.loadtxt(path, skiprows=2, usecols=0, ndmin=1).astype(int)] = 1.0
        return out

    return read


@dataclass(frozen=True)
class Value:
    """An output with a number a vertex: its key on the page, its file in the subject's folder, how it is read and drawn."""

    id: str
    file: str
    name: str
    unit: str
    read: Callable[[Path], np.ndarray]
    where: str
    palette: str = "sequential"
    most: float | None = None  # the end of the colours; none: 98 of 100 values lie below it
    colors: dict | None = None


def on_a_hemisphere(ctx: core.Context, tool: str, program: str, ex_id: str, run: str, hemi: str, which: int, outs: list[Value], *, title: str, summary: str,
                    shows: str | Callable[[dict], str], command: str, side: str = "lateral", facts: Callable[[dict, object], list[dict]] | None = None,
                    more: dict[str, str] | None = None, vertex: Callable[[dict], np.ndarray] | None = None, tables: Callable[[object], list[dict]] | None = None,
                    source: str = "white") -> tuple[dict, object]:  # fmt: skip
    """The example and its cache entry. ``more``: further files the step writes (name -> file), for ``facts`` and ``tables``, which get
    FreeSurfer's values and the entry; ``vertex``: how much each vertex is wanted as the one the page opens with."""
    head = run.split("-classic")[0]
    m = clean.mesh(run, hemi)
    sides = clean.SIDES
    files = {Path(o.file).name: o.file for o in outs}
    entry = clean.step(ctx, tool, f"{ex_id}-{hemi}", run, f"{program}:{which}", sides, {f"{hemi}.{source}": f"surf/{hemi}.{source}"}, {**files, **(more or {})})  # fmt: skip
    runs = {s.label: {o.id: o.read(entry.dir / s.label / Path(o.file).name) for o in outs} for s in sides}  # fmt: skip
    own = runs["fs"]
    sf = surface.Surface(ctx, hemi, m.faces, compact=True, exact=[o.id for o in outs])
    sf.shape("inflated", "Inflated", drawn(m.inflated))
    sf.shape("white", "Folded", m.white)
    for o in outs:
        end = o.most or float(np.percentile(np.abs(own[o.id]), 98))
        note = "as each program wrote it (the input has none: painted with its folds)"
        sf.paint(o.id, o.name, None, end, "regions" if o.colors else o.palette, o.unit, note, instead="folds", colors=o.colors)  # fmt: skip
    m.fold(sf)
    first = outs[0]
    info = entry.info()
    wanted = vertex(own) if vertex else own[first.id]
    ex = cortex.example(
        ctx, ex_id=ex_id, program=program, tool=tool, entry=entry, sides=sides, head=head, hemi=hemi, faces=m.faces, sf=sf,
        source=(f"the input: {hemi}.{source}", "the hemisphere, inflated", {}, "inflated"),
        outs=[cortex.Out(o.id, o.file, "value", o.name, o.unit, o.where, "The two values' difference, A − B", {str(k): c[3] for k, c in o.colors.items()} if o.colors else None) for o in outs],
        runs=runs, effect=None, shape="inflated", paint=first.id, vertex=clean.facing(m, wanted, side), side=side, times=clean.seconds(program, sides, info),
        title=title, summary=summary, shows=shows(own) if callable(shows) else shows, command=command,
        note=f"Δ is A − B over the {len(m.white):,} vertices of the hemisphere, in the files' own numbers. The record's threshold: every value FreeSurfer's.",
        caption=f"The {cortex.side_name(hemi)} hemisphere, inflated, from its {'outer' if side == 'lateral' else 'inner'} side.",
        facts=facts(own, entry) if facts else [], tables=tables(entry) if tables else None,
    )  # fmt: skip
    return ex, entry


def same_lines(entry, name: str, hide: Callable[[bytes], bytes] = lambda b: b) -> None:
    """A text that every side wrote with the same lines (``hide``: what differs between any two runs taken out), or the export stops."""
    texts = {r["label"]: hide((entry.dir / r["label"] / name).read_bytes()) for r in entry.info()["runs"]}  # fmt: skip
    if len(set(texts.values())) != 1:
        raise ValueError(f"{entry.case}: {name} differs between {', '.join(texts)}")


def minutes(entry, label: str) -> float:
    return fs.seconds(entry.info())[label] / 60


@dataclass(frozen=True)
class Group(clean.Program):
    """Several scripts that share a record: one chart and one list of cases for all of them."""

    @property
    def id(self) -> str:
        return self.name.replace(" ", "-")
