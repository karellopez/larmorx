# SPDX-License-Identifier: Apache-2.0
"""The small programs around the cortex's first surface (``mri_tessellate``, ``mris_extract_main_component``, ``mris_euler_number``,
``mris_defects_pointset``): the clean rooms (``crates/larmorx-fs-topology``, written from their texts in ``specs/``) against FreeSurfer 8.2.0's
programs, by the clean-room implementers (FreeSurfer's programs are run, never opened).

A case is one program, a volume or a surface drawn for it and its options, all from one seed
(:data:`larmorx_validation.parity.freesurfer_first_surface.DRAWN`), judged as the suite judges a line. Inputs are written under ``TMPDIR``; no
run is stored in the oracle-output cache.
"""

from __future__ import annotations

from collections import Counter

import numpy as np

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, group
from larmorx_validation.difftest.tools.freesurfer_place import case

NAME = "freesurfer-first-surface"


def draw(d: gen.Draw) -> dict:
    from larmorx_validation.parity import freesurfer_first_surface as suite

    program = d.choice("program", suite.PROGRAMS)
    return {"groups": [group("program", program)], "inputs": {}, "options": [program], "extra": {"program": program, "seed": d.seed()}}  # fmt: skip


def _run(case, checks) -> None:
    from larmorx_validation.parity import freesurfer_first_surface as suite
    from larmorx_validation.parity.freesurfer_lines import compare_lines, folder
    from larmorx_validation.parity.harness import EXPECTED, Outcome

    if why := suite.available():
        raise Outcome("skipped", why)
    extra = case.payload["recipe"]["extra"]
    ways: Counter[str] = Counter()
    lines = []

    def fill(where) -> None:
        rng = np.random.default_rng(extra["seed"])
        lines.append(suite.DRAWN[extra["program"]](rng, where))

    with folder(fill) as at:
        wrong = compare_lines(extra["program"], lines, at, ways, mask=suite.mask)
    checks("the answer", not wrong, detail="; ".join(wrong)[:2000])
    corrected = [k for k in ways if k and k != "the same"]
    if not wrong and corrected:
        raise Outcome(EXPECTED, corrected[0])


def _unavailable() -> str:
    from larmorx_validation.parity import freesurfer_first_surface as suite

    return suite.available()


#: The four programs' clean rooms against FreeSurfer 8.2.0.
TOOL = Tool(
    name=NAME,
    title="mri_tessellate, mris_extract_main_component, mris_euler_number, mris_defects_pointset (clean rooms)",
    suite="freesurfer-first-surface",
    implementations=("clean-room",),
    draw=draw,
    case=case,
    run=lambda impl: _run,
    exact=lambda impl: True,
    exact_checks=("the answer",),
    group_differences="implementation",
    timeout=120,
    weight=0.2,
    unavailable=_unavailable,
    family="freesurfer",
    notes="needs FreeSurfer 8.2.0's package",
)
