# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's programs on the calls their black-box probes draw: ``larmorx-freesurfer``'s replicas against
FreeSurfer 8.2.0's official programs (:mod:`larmorx_validation.difftest.probes`).

The cases of every tier are the permanent cases random testing left (``validation/difftest/cases/freesurfer-*/``);
``smoke`` adds the first call of the programs that take less than a second, ``standard`` the first two calls of
every program (seed ``parity``). FreeSurfer's runs come from the oracle-output cache. A program's own record holds
the calls people chose, hundreds of drawn ones and the recorded heads; this suite keeps what was found.
"""

from __future__ import annotations

from larmorx_validation.difftest import core, permanent, tools
from larmorx_validation.parity.harness import Case, CheckList, Suite

SUITE = "freesurfer-probes"
SEED = "parity"
#: Programs whose case takes less than a second.
QUICK = (
    "freesurfer-avi-qa",
    "freesurfer-mri-matrix-multiply",
    "freesurfer-mri-surf2surf",
    "freesurfer-talairach-afd",
)


def names() -> list[str]:
    """The tools of random testing whose cases run here."""
    return [n for n in tools.names() if n.startswith("freesurfer-") and tools.get(n).suite == SUITE]


def available() -> str:
    """Why nothing can run here, or ``""``."""
    why = [tools.get(n).unavailable() for n in names()]
    return why[0] if all(why) else ""


def cases(tier: str) -> list[Case]:
    if tier not in permanent.TIERS:
        return []
    out = []
    for name in names():
        tool = tools.get(name)
        if tool.unavailable():
            continue
        out += permanent.cases(name, tier)
        drawn = 2 if tier != "smoke" else 1 if name in QUICK else 0
        for n in range(drawn):
            recipe = core.make_recipe(tool, SEED, n)
            out.append(tool.case(recipe, tool.implementations[0]))
    return out


def run_case(case: Case, checks: CheckList) -> None:
    tool = tools.get(case.payload["recipe"]["tool"])
    tool.run(tool.implementations[0])(case, checks)


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer's programs on drawn calls",
        tool="larmorx-freesurfer (the replicas of crates-freesurfer)",
        reference="FreeSurfer 8.2.0's official programs, through the oracle-output cache",
        thresholds=[
            ("exit status, both streams, the files written", "identical with `reproduce`"),
            ("the default", "identical, or different with the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes='How a program joins: `docs/validation/difftest.md`, "FreeSurfer\'s programs".',
    )
