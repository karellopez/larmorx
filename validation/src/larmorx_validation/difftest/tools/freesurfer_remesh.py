# SPDX-License-Identifier: Apache-2.0
"""``mris_remesh``: the clean room (``crates/larmorx-fs-surfaces``, written from ``specs/mris_remesh.md``) against FreeSurfer 8.2.0's program, by
the clean-room implementers (FreeSurfer's program is run, never opened).

A case is one rough cube (:func:`larmorx_validation.parity.freesurfer_remesh.rough`), closed or with a few triangles missing, and a call that
remeshes it. Judged as the suite judges a line. Inputs are written under ``TMPDIR``; no run is stored in the oracle-output cache.
"""

from __future__ import annotations

from collections import Counter

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, group
from larmorx_validation.difftest.tools.freesurfer_place import case

NAME = "freesurfer-remesh"


def draw(d: gen.Draw) -> dict:
    subject = {
        "seed": d.seed(),
        "side": d.choice("side", (2, 3, 5, 8, 13)),
        # (in quarter steps equal lengths stay)
        "step": d.choice("step", (0, 0.25, 0.001)),
        "noise": d.choice("noise", (0.1, 0.3, 0.6)),
        "missing": d.choice("missing", (0, 0, 0, 0, 1, 3)),
    }
    target = d.choice("target", ("--remesh", "--edge-len", "--nvert", "--desired-face-area"))
    value = {
        "--remesh": [],
        "--edge-len": [d.choice("length", ("0.45", "0.8", "1.1", "1.9", "3"))],
        "--nvert": [d.choice("count", ("8", "30", "90", "400", "1500"))],
        "--desired-face-area": [d.choice("area", ("0.15", "0.4", "0.9", "2.5"))],
    }[target]
    given = [[target, *value]]
    if d.chance("iters", 0.8):
        given.append(["--iters", d.choice("rounds", ("0", "1", "2", "3", "7"))])
    groups = [group(w[0], *w) for w in given]
    return {"groups": groups, "inputs": {}, "options": [w[0] for w in given], "extra": {"subject": subject}}  # fmt: skip


def _run(case, checks) -> None:
    from larmorx_validation.parity import freesurfer_remesh as suite
    from larmorx_validation.parity.freesurfer_lines import compare_lines, folder
    from larmorx_validation.parity.harness import EXPECTED, Outcome

    if why := suite.available():
        raise Outcome("skipped", why)
    recipe = case.payload["recipe"]
    line = " ".join([*arguments(recipe), "-i", "lh.drawn", "-o", "lh.o"])
    ways: Counter[str] = Counter()
    with folder(lambda where: suite.rough(where / "lh.drawn", **recipe["extra"]["subject"])) as at:
        wrong = compare_lines(suite.PROGRAM, [line], at, ways)
    checks("the answer", not wrong, detail="; ".join(wrong)[:2000])
    corrected = [k for k in ways if k and k != "the same"]
    if not wrong and corrected:
        raise Outcome(EXPECTED, corrected[0])


def _unavailable() -> str:
    from larmorx_validation.parity import freesurfer_remesh as suite

    return suite.available()


#: mris_remesh's clean room against FreeSurfer 8.2.0.
TOOL = Tool(
    name=NAME,
    title="mris_remesh (clean room)",
    suite="freesurfer-remesh",
    implementations=("clean-room",),
    draw=draw,
    case=case,
    run=lambda impl: _run,
    exact=lambda impl: True,
    exact_checks=("the answer",),
    group_differences="implementation",
    timeout=300,
    weight=0.3,
    unavailable=_unavailable,
    family="freesurfer",
    notes="needs FreeSurfer 8.2.0's package",
)
