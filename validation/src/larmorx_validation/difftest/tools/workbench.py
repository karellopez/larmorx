# SPDX-License-Identifier: Apache-2.0
"""``wb_command``'s commands under random testing, one line each, by the lines that their parity suites draw
(``larmorx_validation.parity.workbench``: ``Command.draw`` makes the files and gives the line, ``compare`` runs
Connectome Workbench and larmorx in both modes and judges). Open to clean-room implementers, as the suites are.

What FreeSurfer's bridge does for a probe (:mod:`larmorx_validation.difftest.probes`) this module does for a
command: the recipe is the seed of the line and its words, and shrinking takes options away one at a time. A clean
room's descriptor is ``line_tool(name, implementation="clean-room")``: its answers are judged by value
(:mod:`larmorx_validation.parity.workbench_values`).

``LARMORX_WORKBENCH_BIN`` names the candidate, as for the suites. A recipe holds no files: a permanent case stays what it is as
long as its command's ``draw`` function does.
"""

from __future__ import annotations

import re
import tempfile
from pathlib import Path

import numpy as np

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, required
from larmorx_validation.difftest.probes import OPTION
from larmorx_validation.difftest.probes import _shrink as fewer_options

#: What is wrong with an answer (``workbench.compare``), as the name of a failed check.
_WHAT = re.compile(r"(reproduce|default): (status|files|out|err|file \S+|[\w -]+)")
_NOTHING_CHANGED = "a defect named where nothing changed"


def failed(problem: str) -> tuple[str, str]:
    """A problem's check and its detail."""
    if problem.startswith(_NOTHING_CHANGED):
        named = ", ".join(dict.fromkeys(re.findall(r"defect (WB-\d+)", problem)))
        return "D13 fix pass", f"{named}: no values changed"
    m = _WHAT.match(problem)
    return (f"{m[1]}: {m[2]}" if m else problem.split(";")[0].split("(")[0].strip()), problem


def line_tool(
    name: str, *, implementation: str = "replica", timeout: float = 300.0, weight: float = 1.0
) -> Tool:
    """The tool of the command ``name`` (``metric-mask``)."""
    suite = f"workbench-{name}"

    def command():
        from larmorx_validation.parity import workbench

        return workbench.commands()[suite]

    def draw(d: gen.Draw) -> dict:
        seed = d.seed()
        with tempfile.TemporaryDirectory(prefix="lx-workbench_") as where:
            line = command().draw(np.random.default_rng(seed), Path(where))
        words = line.split()
        return {
            "groups": [required("words", *words)],
            "options": sorted({w for w in words if OPTION.match(w)}),
            "extra": {"seed": seed},
        }

    def case(recipe: dict, impl: str, *, cid=None, description=None, case_prefix=None, **kw):
        from larmorx_validation.difftest.tools import _ants
        from larmorx_validation.parity.harness import Case

        payload = {"recipe": recipe, **kw}
        return Case(cid or _ants.case_id(recipe), "difftest", description or _ants.describe(recipe), payload)  # fmt: skip

    def run(case, checks) -> None:
        from larmorx_validation.difftest import runner
        from larmorx_validation.parity import workbench

        recipe = case.payload["recipe"]
        what = command()
        rng = np.random.default_rng(recipe["extra"]["seed"])
        clean_room = implementation == "clean-room"
        at = workbench.Folder(lambda where: what.draw(rng, where), clean_room=clean_room)
        try:
            line = " ".join(arguments(recipe))
            problem, how = workbench.compare(what, line, at, by_value=clean_room)
        finally:
            at.close()
        if problem:
            name, detail = failed(problem)
            checks(name, False, detail=detail)
        elif how.startswith("Workbench reads memory"):
            runner.note_defects(*re.findall(r"WB-\d+", how))
            checks("reproduce: what memory held", False, detail=how)
        else:
            # (a correction that larmorx names is what the suites' own lines count as agreeing too)
            checks("how they compare", True, metric="line", value=how, threshold="reported")

    def unavailable() -> str:
        from larmorx_validation.parity import workbench

        return workbench.available(clean_room=implementation == "clean-room")

    return Tool(
        name=suite if implementation == "replica" else f"{suite}-{implementation}",
        title=f"wb_command -{name} ({'replica' if implementation == 'replica' else 'clean room'})",
        suite=suite if implementation == "replica" else f"{suite}-{implementation}",
        implementations=(implementation,),
        draw=draw,
        case=case,
        run=lambda impl: run,
        exact=lambda impl: False,
        exact_checks=(),
        shrink=fewer_options,
        timeout=timeout,
        weight=weight,
        unavailable=unavailable,
        family="workbench",
    )


METRIC_MASK = line_tool("metric-mask")
METRIC_FILL_HOLES = line_tool("metric-fill-holes")
METRIC_REMOVE_ISLANDS = line_tool("metric-remove-islands")
METRIC_RESAMPLE = line_tool("metric-resample", weight=2)
METRIC_DILATE = line_tool("metric-dilate", weight=2)
VOLUME_TO_SURFACE_MAPPING = line_tool("volume-to-surface-mapping", weight=3)
CREATE_SIGNED_DISTANCE_VOLUME = line_tool("create-signed-distance-volume", weight=2)
SURFACE_AFFINE_REGRESSION = line_tool("surface-affine-regression")
SURFACE_APPLY_AFFINE = line_tool("surface-apply-affine")
SURFACE_APPLY_WARPFIELD = line_tool("surface-apply-warpfield")
SURFACE_MODIFY_SPHERE = line_tool("surface-modify-sphere")
SURFACE_RESAMPLE = line_tool("surface-resample")
SURFACE_SPHERE_PROJECT_UNPROJECT = line_tool("surface-sphere-project-unproject")
