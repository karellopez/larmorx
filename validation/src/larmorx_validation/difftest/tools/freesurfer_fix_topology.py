# SPDX-License-Identifier: Apache-2.0
"""``mris_fix_topology``: the clean room (``crates/larmorx-fs-topology``, written from ``specs/mris_fix_topology.md`` and
``specs/freesurfer-mris-fix-topology.md``) against FreeSurfer 8.2.0's program, by the clean-room implementers (FreeSurfer's program is run,
never opened; never with ``-diag``, ``-diagonly`` or ``-v``).

A case is one small made subject (:func:`larmorx_validation.parity.freesurfer_fix_topology.make`) and a call that corrects its first
surface. Judged as the suite judges a line. Inputs are written under ``TMPDIR``; no run is stored in the oracle-output cache.
"""

from __future__ import annotations

from collections import Counter

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, group
from larmorx_validation.difftest.tools.freesurfer_place import case

NAME = "freesurfer-fix-topology"
SEARCHES = ("-ga", "-ga -add", "-genetic -noadd", "-noadd", "-add", "-random 9 -noadd")


def draw(d: gen.Draw) -> dict:
    from larmorx_validation.parity import freesurfer_fix_topology as suite

    side = d.integer("side", 7, 16)
    subject = {
        "side": side,
        "tubes": d.integer("tubes", 0, 3),
        "folds": d.integer("folds", 0, 4 * side - 20),
        "holes": int(d.chance("holes", 0.2)),
        "radius": d.choice("radius", (5.0, 8.0, 10.0)),
        "dent": d.choice("dent", (0.1, 0.2, 0.5)),
        "seed": d.seed(),
    }
    search = d.choice("search", SEARCHES)
    groups = [group("search", *search.split()), group("-seed", "-seed", str(d.integer("draws", 1, 9999)))]  # fmt: skip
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
    options = [w for g in groups for w in g["args"] if w[:1] == "-" and not w[1:].isdigit()]
    return {"groups": groups, "inputs": {}, "options": options, "extra": {"subject": subject}}


def _run(case, checks) -> None:
    from larmorx_validation.parity import freesurfer_fix_topology as suite
    from larmorx_validation.parity.freesurfer_lines import compare_lines, folder
    from larmorx_validation.parity.harness import EXPECTED, Outcome

    if why := suite.available():
        raise Outcome("skipped", why)
    recipe = case.payload["recipe"]
    line = suite.on("r", " ".join(["-verbose_low", *arguments(recipe)]))
    ways: Counter[str] = Counter()

    def fill(where) -> None:
        suite.make(where / "r", **recipe["extra"]["subject"])
        (where / "out").mkdir()

    with folder(fill) as at:
        wrong = compare_lines(suite.PROGRAM, [line], at, ways, mask=suite.mask)
    checks("the answer", not wrong, detail="; ".join(wrong)[:2000])
    corrected = [k for k in ways if k and k != "the same"]
    if not wrong and corrected:
        raise Outcome(EXPECTED, corrected[0])


def _unavailable() -> str:
    from larmorx_validation.parity import freesurfer_fix_topology as suite

    return suite.available()


#: mris_fix_topology's clean room against FreeSurfer 8.2.0.
TOOL = Tool(
    name=NAME,
    title="mris_fix_topology (clean room)",
    suite="freesurfer-fix-topology",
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
