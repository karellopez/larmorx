# SPDX-License-Identifier: Apache-2.0
"""``mris_place_surface``: the clean room (``crates/larmorx-fs-surfaces``, written from
``specs/freesurfer-mris-place-surface.md`` and ``specs/mris_place_surface.md``) against FreeSurfer 8.2.0's program, by the
clean-room implementers (FreeSurfer's program is run, never opened).

A case is one small made head (:func:`larmorx_validation.parity.freesurfer_place_heads.make`: its size, voxels, directions,
type, folds, roughness, vertices on top of each other) and one of recon-all's three placements with some options more. Judged as the
suite judges a line: with ``reproduce`` the exit status, both streams and every file are FreeSurfer's; by default the same, or a
defect named. Inputs are written under ``TMPDIR``; no run is stored in the oracle-output cache.
"""

from __future__ import annotations

from collections import Counter
from collections.abc import Iterator

import numpy as np

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, deep, group

NAME = "freesurfer-place"
KINDS = {"uint8": np.uint8, "int16": np.int16, "float32": np.float32}
#: A head with nothing special.
PLAIN = {"size": 32, "steps": 3, "noise": 0.15, "folds": 0.12, "voxel": 1.0, "kind": "uint8", "oblique": False, "crush": False, "regions": False, "second": False}  # fmt: skip


def draw(d: gen.Draw) -> dict:
    head = {
        "size": d.choice("size", (28, 32, 40)),
        "steps": d.choice("steps", (1, 2, 3, 4, 5), (0.05, 0.15, 0.4, 0.2, 0.2)),
        "noise": d.choice("noise", (0.0, 0.05, 0.15, 0.4, 0.9)),
        "folds": d.integer("folds", 0, 24) / 100,
        "voxel": d.choice("voxel", (0.7, 0.8, 1.0, 1.3, 1.6), (0.1, 0.1, 0.6, 0.1, 0.1)),
        "kind": d.choice("kind", tuple(KINDS), (0.7, 0.15, 0.15)),
        "oblique": d.chance("oblique", 0.25),
        "crush": d.chance("crush", 0.3),
        "regions": d.chance("regions", 0.3),
        "second": d.chance("second", 0.08),
        "seed": d.seed(),
    }
    way = d.choice("way", ("first", "second", "pial"))
    if head["second"]:
        head |= {"size": 32, "steps": 3}
        way = "pial"
    if head["steps"] == 5:
        # (FreeSurfer needs a minute for so dense a surface on a larger head)
        head["size"] = 28
    from larmorx_validation.parity import freesurfer_place as suite

    groups = []
    for choice, chance in suite.CHOICES:
        name = choice.split(" {")[0]
        if not d.chance(name, chance) or ("overlay" in choice and not head["regions"]):
            continue
        if head["second"] and choice.startswith(suite.NOT_WITH_A_SECOND):
            continue

        def number(low: float, high: float, whole: bool, name: str = name) -> float:
            if whole:
                return d.integer(f"{name}: {low:g}", int(low), int(high))
            return low + (high - low) * d.integer(f"{name}: {low:g}", 0, 200) / 200

        words = suite.spelled(choice, number).split()
        groups.append(group(words[0], *words))
    if head["second"]:
        groups.append(group("--mmvol", "--mmvol", "r/mri/T2.mgz", "T2"))
    options = [way, *(g["args"][0] for g in groups)]
    return {"groups": groups, "inputs": {}, "options": options, "extra": {"head": head, "way": way}}


def shrink(recipe: dict) -> Iterator[dict]:
    """The recipe with one thing of its head made plain."""
    for key, value in PLAIN.items():
        if recipe["extra"]["head"][key] != value:
            r = deep(recipe)
            r["extra"]["head"][key] = value
            yield r


def case(recipe: dict, impl: str, *, cid: str | None = None, description: str | None = None, **kw):  # fmt: skip
    from larmorx_validation.difftest.tools import _ants
    from larmorx_validation.parity.harness import Case

    payload = {"recipe": recipe, **{k: v for k, v in kw.items() if k in ("expect", "reason", "tier")}}  # fmt: skip
    return Case(cid or _ants.case_id(recipe), "difftest", description or _ants.describe(recipe), payload)  # fmt: skip


def _run(case, checks) -> None:
    from larmorx_validation.parity import freesurfer_place as suite
    from larmorx_validation.parity.freesurfer_lines import compare_lines, folder
    from larmorx_validation.parity.harness import EXPECTED, Outcome

    if why := suite.available():
        raise Outcome("skipped", why)
    recipe = case.payload["recipe"]
    head = dict(recipe["extra"]["head"])
    how = {
        k: head[k]
        for k in ("size", "steps", "noise", "folds", "voxel", "crush", "regions", "second")
        if k in head
    }
    how["kind"] = KINDS[head["kind"]]
    if head["oblique"]:
        how["axes"] = suite.OBLIQUE
    line = suite.on("r", recipe["extra"]["way"], " ".join(arguments(recipe)))
    ways: Counter[str] = Counter()
    with folder(lambda where: suite.make(where / "r", seed=head["seed"], **how)) as at:
        wrong = compare_lines(
            suite.PROGRAM, [line], at, ways, mask=suite.mask, memory=suite.MEMORY, kept=suite.KEPT
        )
    checks("the answer", not wrong, detail="; ".join(wrong)[:2000])
    corrected = [k for k in ways if k and k != "the same"]
    if not wrong and corrected:
        raise Outcome(EXPECTED, corrected[0])


def _unavailable() -> str:
    from larmorx_validation.parity import freesurfer_place as suite

    return suite.available()


#: mris_place_surface's clean room against FreeSurfer 8.2.0.
TOOL = Tool(
    name=NAME,
    title="mris_place_surface (clean room)",
    suite="freesurfer-place",
    implementations=("clean-room",),
    draw=draw,
    case=case,
    run=lambda impl: _run,
    exact=lambda impl: True,
    exact_checks=("the answer",),
    shrink=shrink,
    group_differences="implementation",
    timeout=600,
    weight=1.0,
    unavailable=_unavailable,
    family="freesurfer",
    notes="needs FreeSurfer 8.2.0's package",
)
