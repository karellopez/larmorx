# SPDX-License-Identifier: Apache-2.0
"""Several small programs in one parity suite: each program's lines (:class:`~larmorx_validation.parity.freesurfer_lines.Lines`) as
cases named after it."""

from __future__ import annotations

import shlex
from dataclasses import replace
from pathlib import Path

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_recorded_calls
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome

Programs = dict[str, Lines]


def head(run: str, where: Path, folder: str = "h") -> None:
    """A recorded subject's volumes, transforms and lists in ``where/<folder>``, as links: they are read there, and what a program
    writes beside them stays in the case's own folder. (``run``: ``<recording>/<subject>``; nothing without the recordings.)"""
    recording, _, subject = run.partition("/")
    ws = workspace()
    source = ws / freesurfer_recorded_calls.RUNS / recording / "subjects" / subject if ws else None
    if source is None or not source.is_dir():
        return
    for part in ("mri", "mri/transforms"):
        (where / folder / part).mkdir(parents=True, exist_ok=True)
        for file in sorted((source / part).iterdir()):
            if file.is_file():
                (where / folder / part / file.name).symlink_to(file)


def recorded(program: str, heads: list[str], first: int | None = None) -> list[Case]:
    """recon-all's own calls of ``program`` on recorded heads."""
    there = {p.name for p in (workspace() / freesurfer_recorded_calls.RUNS).iterdir()} if freesurfer_recorded_calls.heads() else set()  # fmt: skip
    what = f"{program}: recon-all's calls on a recorded head"
    return [
        Case(
            f"{program}-recorded-{h}",
            "recorded",
            what,
            (program, Case(h, "recorded", what, ("recorded", h, [1, 4, 2][k % 3], first))),
        )
        for k, h in enumerate(heads)
        if h in there
    ]


def cases(programs: Programs, tier: str) -> list[Case]:
    if available():
        return []
    return [
        Case(f"{name}-{c.id}", c.category, f"{name}: {c.description}", (name, c))
        for name, lines in programs.items()
        for c in lines.cases(tier)
    ]


def run_case(programs: Programs, case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    name, inner = case.payload
    if inner.payload[0] == "recorded":
        freesurfer_recorded_calls.run(name, inner, checks)
    else:
        programs[name].run(inner, checks)


def with_home(lines: Lines, preload: str = "") -> Lines:
    """The lines with FreeSurfer's folder in ``FREESURFER_HOME`` for larmorx too, for a program that names it or asks for it.
    ``preload``: a library whose functions the official program takes before the C library's (the registrations' complex numbers, as the
    project has decided them: :func:`~larmorx_validation.parity.freesurfer_robust_register.decided`)."""
    before = f"FREESURFER_HOME={shlex.quote(freesurfer_env().get('FREESURFER_HOME', ''))} "
    before = f"LD_PRELOAD={shlex.quote(str(preload))} {before}" if preload else before
    groups = {k: (what, [before + x for x in some]) for k, (what, some) in lines.groups.items()}
    return replace(lines, groups=groups, draw=lambda rng, where: before + lines.draw(rng, where))


def chosen(programs: Programs) -> int:
    """How many chosen lines the programs have."""
    return sum(len(lines) for p in programs.values() for _, lines in p.groups.values())
