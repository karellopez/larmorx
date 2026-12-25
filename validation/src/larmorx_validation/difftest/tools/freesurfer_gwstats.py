# SPDX-License-Identifier: Apache-2.0
"""``mris_autodet_gwstats``: the clean room (``crates/larmorx-fs-surfaces``, written from ``specs/mris_autodet_gwstats.md``)
against FreeSurfer 8.2.0's program, by the clean-room implementers (FreeSurfer's program is run, never opened).

A case is one small made head (:func:`larmorx_validation.parity.freesurfer_place_heads.make`) and a call on one of its surfaces
or on two, with some limits given. Judged as the suite judges a line. Inputs are written under ``TMPDIR``; no run is stored in the
oracle-output cache.
"""

from __future__ import annotations

from collections import Counter

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, group
from larmorx_validation.difftest.tools.freesurfer_place import KINDS, case

NAME = "freesurfer-gwstats"


def draw(d: gen.Draw) -> dict:
    from larmorx_validation.parity import freesurfer_gwstats as suite

    head = {
        "size": d.choice("size", (24, 28, 32, 40)),
        "steps": d.choice("steps", (1, 2, 3, 4)),
        "noise": d.choice("noise", (0.0, 0.15, 0.4, 0.9)),
        "folds": d.integer("folds", 0, 24) / 100,
        "voxel": d.choice("voxel", (0.7, 0.8, 1.0, 1.3, 1.6)),
        "kind": d.choice("kind", tuple(KINDS)),
        "oblique": d.chance("oblique", 0.25),
        "crush": d.chance("crush", 0.3),
        "seed": d.seed(),
    }
    way = d.choice("way", tuple(suite.WAYS))
    groups = []
    for choice, chance in suite.CHOICES:
        name = choice.split(" {")[0]
        if not d.chance(name, chance):
            continue

        def number(low: float, high: float, whole: bool, name: str = name) -> float:
            if whole:
                return d.integer(name, int(low), int(high))
            return low + (high - low) * d.integer(name, 0, 200) / 200

        words = suite.spelled(choice, number).split()
        groups.append(group(words[0], *words))
    options = [way, *(g["args"][0] for g in groups)]
    return {"groups": groups, "inputs": {}, "options": options, "extra": {"head": head, "way": way}}


def _run(case, checks) -> None:
    from larmorx_validation.parity import freesurfer_gwstats as suite
    from larmorx_validation.parity.freesurfer_lines import compare_lines, folder
    from larmorx_validation.parity.harness import EXPECTED, Outcome

    if why := suite.available():
        raise Outcome("skipped", why)
    recipe = case.payload["recipe"]
    head = dict(recipe["extra"]["head"])
    how = {k: head[k] for k in ("size", "steps", "noise", "folds", "voxel", "crush")}
    how["kind"] = KINDS[head["kind"]]
    if head["oblique"]:
        how["axes"] = suite.OBLIQUE
    line = " ".join([suite.WAYS[recipe["extra"]["way"]], *arguments(recipe)])
    ways: Counter[str] = Counter()
    with folder(lambda where: suite.make(where / "r", seed=head["seed"], **how)) as at:
        wrong = compare_lines(suite.PROGRAM, [line], at, ways, mask=suite.mask, memory=suite.MEMORY)
    checks("the answer", not wrong, detail="; ".join(wrong)[:2000])
    corrected = [k for k in ways if k and k != "the same"]
    if not wrong and corrected:
        raise Outcome(EXPECTED, corrected[0])


def _unavailable() -> str:
    from larmorx_validation.parity import freesurfer_gwstats as suite

    return suite.available()


#: mris_autodet_gwstats' clean room against FreeSurfer 8.2.0.
TOOL = Tool(
    name=NAME,
    title="mris_autodet_gwstats (clean room)",
    suite="freesurfer-gwstats",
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
