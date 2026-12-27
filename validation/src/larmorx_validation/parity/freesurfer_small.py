# SPDX-License-Identifier: Apache-2.0
"""Several small programs in one parity suite: each program's lines (:class:`~larmorx_validation.parity.freesurfer_lines.Lines`) as
cases named after it."""

from __future__ import annotations

from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome

Programs = dict[str, Lines]


def cases(programs: Programs, tier: str) -> list[Case]:
    if available():
        return []
    return [
        Case(f"{name}-{c.id}", c.category, f"{name}: {c.description}", (name, c))
        for name, lines in programs.items()
        for c in lines.cases(tier)
    ]


def run_case(programs: Programs, case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    name, inner = case.payload
    programs[name].run(inner, checks)


def chosen(programs: Programs) -> int:
    """How many chosen lines the programs have."""
    return sum(len(lines) for p in programs.values() for _, lines in p.groups.values())
