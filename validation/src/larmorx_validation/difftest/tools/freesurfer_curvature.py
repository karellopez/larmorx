# SPDX-License-Identifier: Apache-2.0
"""``mris_curvature``: the clean room (``crates/larmorx-fs-surfaces``, written from ``specs/freesurfer-mris-curvature.md`` and
``specs/mris_curvature.md``) against FreeSurfer 8.2.0's program, by the clean-room implementers (FreeSurfer's program is run, never
opened).

A case is one small made surface (:func:`larmorx_validation.parity.freesurfer_curvature.make`), or a patch of it in one of its five
kinds of file, and a call that measures it. Judged as
the suite judges a line. Inputs are written under ``TMPDIR``; no run is stored in the oracle-output cache.
"""

from __future__ import annotations

from collections import Counter

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, group
from larmorx_validation.difftest.tools.freesurfer_place import case

NAME = "freesurfer-curvature"


def draw(d: gen.Draw) -> dict:
    from larmorx_validation.parity import freesurfer_curvature as suite

    surface = {
        "steps": d.choice("steps", (1, 2, 3, 4, 5)),
        "size": d.choice("size", (6.0, 12.0, 25.0, 70.0)),
        "noise": d.choice("noise", (0.0, 0.1, 0.4, 1.0)),
        "folds": d.integer("folds", 0, 24) / 100,
        "crush": d.chance("crush", 0.3),
        "seed": d.seed(),
    }
    groups = [group("-seed", "-seed", str(d.integer("-seed", 1, 1 << 20)))]
    for k, (choice, chance) in enumerate(suite.CHOICES):
        name = f"{choice.split(' ')[0]}.{k}"
        if not d.chance(name, chance):
            continue

        def number(low: float, high: float, whole: bool, name: str = name) -> float:
            if whole:
                return d.integer(name, int(low), int(high))
            return low + (high - low) * d.integer(name, 0, 200) / 200

        words = suite.spelled(choice, number).split()
        groups.append(group(words[0], *words))
    of = "in"
    if d.chance("-p", 0.3):
        groups.append(group("-p", "-p"))
        of = d.choice("patch", ("patch", "old", "text.asc", "some.label", "some.mgz"))
    options = [g["args"][0] for g in groups]
    extra = {"surface": surface, "of": of}
    return {"groups": groups, "inputs": {}, "options": options, "extra": extra}


def _run(case, checks) -> None:
    from larmorx_validation.parity import freesurfer_curvature as suite
    from larmorx_validation.parity.freesurfer_lines import compare_lines, folder
    from larmorx_validation.parity.harness import EXPECTED, Outcome

    if why := suite.available():
        raise Outcome("skipped", why)
    recipe = case.payload["recipe"]
    # (a patch only where its option stands: a case made shorter may have lost it)
    words = arguments(recipe)
    of = recipe["extra"].get("of", "in") if "-p" in words else "in"
    line = " ".join([*words, f"r/lh.{of}"])
    ways: Counter[str] = Counter()
    with folder(lambda where: suite.make(where / "r", **recipe["extra"]["surface"])) as at:
        wrong = compare_lines(suite.PROGRAM, [line], at, ways, memory=suite.MEMORY, crashes=suite.CRASHES)  # fmt: skip
    checks("the answer", not wrong, detail="; ".join(wrong)[:2000])
    corrected = [k for k in ways if k and k != "the same"]
    if not wrong and corrected:
        raise Outcome(EXPECTED, corrected[0])


def _unavailable() -> str:
    from larmorx_validation.parity import freesurfer_curvature as suite

    return suite.available()


#: mris_curvature's clean room against FreeSurfer 8.2.0.
TOOL = Tool(
    name=NAME,
    title="mris_curvature (clean room)",
    suite="freesurfer-curvature",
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
