# SPDX-License-Identifier: Apache-2.0
"""``mris_remove_intersection``: the clean room (``crates/larmorx-fs-topology``, written from ``specs/mris_remove_intersection.md``) against
FreeSurfer 8.2.0's program, by the clean-room implementers (FreeSurfer's program is run, never opened).

A case is a surface drawn for it and one of the program's four uses with its options, all from one seed
(:func:`larmorx_validation.parity.freesurfer_remove_intersection.draw`), judged as the suite judges a line. Inputs are written under ``TMPDIR``;
no run is stored in the oracle-output cache.
"""

from __future__ import annotations

from collections import Counter

import numpy as np

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, group
from larmorx_validation.difftest.tools.freesurfer_place import case

NAME = "freesurfer-remove-intersection"


def draw(d: gen.Draw) -> dict:
    from larmorx_validation.parity.freesurfer_remove_intersection import PROGRAM

    return {"groups": [group("program", PROGRAM)], "inputs": {}, "options": [PROGRAM], "extra": {"seed": d.seed()}}  # fmt: skip


def _run(case, checks) -> None:
    from larmorx_validation.parity import freesurfer_remove_intersection as suite
    from larmorx_validation.parity.freesurfer_lines import compare_lines, folder
    from larmorx_validation.parity.harness import EXPECTED, Outcome

    if why := suite.available():
        raise Outcome("skipped", why)
    lines, ways = [], Counter()

    def fill(where) -> None:
        lines.append(suite.draw(np.random.default_rng(case.payload["recipe"]["extra"]["seed"]), where))  # fmt: skip

    with folder(fill) as at:
        wrong = compare_lines(suite.PROGRAM, lines, at, ways, **suite.OF_LINES.more)
    checks("the answer", not wrong, detail="; ".join(wrong)[:2000])
    corrected = [k for k in ways if k and k != "the same"]
    if not wrong and corrected:
        raise Outcome(EXPECTED, corrected[0])


def _unavailable() -> str:
    from larmorx_validation.parity.freesurfer_remove_intersection import available

    return available()


#: The clean room against FreeSurfer 8.2.0's program.
TOOL = Tool(
    name=NAME,
    title="mris_remove_intersection (clean room)",
    suite="freesurfer-remove-intersection",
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
