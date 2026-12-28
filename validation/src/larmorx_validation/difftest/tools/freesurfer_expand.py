# SPDX-License-Identifier: Apache-2.0
"""``mris_expand``: the clean room (``crates/larmorx-fs-surfaces``, written from ``specs/mris_expand.md``) against FreeSurfer 8.2.0's program, by the clean-room
implementers (FreeSurfer's program is run, never opened; never with ``-v`` or ``-w``).

A case is one small made head (:func:`larmorx_validation.parity.freesurfer_expand.make`: 66 or 258 vertices) and a call that expands its white
surface. Judged as the suite judges a line. Inputs are written under ``TMPDIR``; no run is stored in the oracle-output cache.
"""

from __future__ import annotations

from collections import Counter

import numpy as np

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, group
from larmorx_validation.difftest.tools.freesurfer_place import case

NAME = "freesurfer-expand"


def draw(d: gen.Draw) -> dict:
    from larmorx_validation.parity import freesurfer_expand as suite

    rng = np.random.default_rng(d.seed())
    surface = suite.drawn_surface(rng)
    words = suite.drawn(rng)
    # (each option with its values)
    groups, last = [], words[-3:]
    for w in words[:-3]:
        if w.startswith("-") and not w[1:2].isdigit():
            groups.append([w])
        else:
            groups[-1].append(w)
    return {
        "groups": [group(g[0], *g) for g in groups],
        "inputs": {},
        "options": [g[0] for g in groups],
        "extra": {"surface": surface, "last": last},
    }


def _run(case, checks) -> None:
    from larmorx_validation.parity import freesurfer_expand as suite
    from larmorx_validation.parity.freesurfer_lines import compare_lines, folder
    from larmorx_validation.parity.harness import EXPECTED, Outcome

    if why := suite.available():
        raise Outcome("skipped", why)
    recipe = case.payload["recipe"]
    line = " ".join([*arguments(recipe), *recipe["extra"]["last"]])
    ways: Counter[str] = Counter()

    def fill(where) -> None:
        head = where / "r"
        suite.shares(head, suite.make(head, "lh", **recipe["extra"]["surface"]))
        suite.volume(where / "t1.mgz", 3)

    with folder(fill) as at:
        wrong = compare_lines(suite.PROGRAM, [line], at, ways, mask=suite.mask, memory=suite.MEMORY)  # fmt: skip
    checks("the answer", not wrong, detail="; ".join(wrong)[:2000])
    corrected = [k for k in ways if k and k != "the same"]
    if not wrong and corrected:
        raise Outcome(EXPECTED, corrected[0])


def _unavailable() -> str:
    from larmorx_validation.parity import freesurfer_expand as suite

    return suite.available()


#: mris_expand's clean room against FreeSurfer 8.2.0.
TOOL = Tool(
    name=NAME,
    title="mris_expand (clean room)",
    suite="freesurfer-expand",
    implementations=("clean-room",),
    draw=draw,
    case=case,
    run=lambda impl: _run,
    exact=lambda impl: True,
    exact_checks=("the answer",),
    group_differences="implementation",
    timeout=600,
    weight=0.3,
    unavailable=_unavailable,
    family="freesurfer",
    notes="needs FreeSurfer 8.2.0's package",
)
