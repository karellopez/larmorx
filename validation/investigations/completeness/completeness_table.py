# SPDX-License-Identifier: Apache-2.0
"""The completeness table shared by every family: rows, their states, the counts, the page.

A program is complete when it does everything its original does (CLAUDE.md, "What complete
means"). A family's script (``ants.py``) makes one :class:`Row` for every option, value,
operation, dimension, image kind and file format of the original, from the original's source
and from runs of both programs, and :func:`render` writes the page. Nothing in the page is
typed by hand.
"""

from __future__ import annotations

from collections import Counter
from collections.abc import Iterable, Sequence
from dataclasses import dataclass

#: state -> (whether it counts as complete, what it means)
STATES: dict[str, tuple[bool, str]] = {
    "same": (True, "both programs ran on the probe and wrote the same bytes"),
    "cases": (True, "passing parity cases use it (their number is given)"),
    "both fail": (True, "the original fails or crashes on the probe, and larmorx refuses it too"),
    "dead": (
        True,
        "the original refuses this whatever is given (the detail names its line), larmorx too",
    ),
    "memory": (
        True,
        "the original's file holds memory it never wrote, so no two runs agree; larmorx writes the "
        "rest alike and zeros there, and by default the right file",
    ),
    "empty": (
        True,
        "the original writes a file that holds nothing and that it cannot read back; larmorx says so and "
        "writes none",
    ),
    "differs": (False, "both ran on the probe and the results differ"),
    "refused": (False, "the original does it; larmorx answers that it does not support it yet"),
    "fails": (False, "the original does it; larmorx fails with another message"),
    "missing": (False, "larmorx has no such operation yet"),
    "unproved": (
        False,
        "both fail on the probe, and nothing the original accepts here has been tried",
    ),
    "no case": (False, "larmorx accepts it, and no parity case uses it: nothing proves it"),
}


@dataclass(frozen=True)
class Row:
    """One thing the original does, and what larmorx does about it."""

    program: str
    section: str  # "options", "operations", "dimensions and image kinds", "read", "write"
    item: str
    original: str  # where the original does it (file:line), or what its run gave
    state: str
    detail: str = ""

    def __post_init__(self) -> None:
        if self.state not in STATES:
            raise ValueError(f"unknown state {self.state!r}")

    @property
    def complete(self) -> bool:
        return STATES[self.state][0]


def _cell(text: str) -> str:
    return " ".join(text.replace("|", "\\|").split())


def markdown(header: Sequence[str], rows: Iterable[Sequence[object]]) -> list[str]:
    out = ["| " + " | ".join(header) + " |", "|" + "---|" * len(header)]
    out += ["| " + " | ".join(_cell(str(c)) for c in row) + " |" for row in rows]
    return out


def render(title: str, intro: Sequence[str], rows: Sequence[Row], notes: Sequence[str]) -> str:
    """The page: the states, the counts per program, then each program's rows by section."""
    programs = list(dict.fromkeys(r.program for r in rows))
    lines = [f"# {title}", "", *intro, "", "## The states", ""]
    lines += markdown(
        ["State", "Complete", "Meaning"],
        [(k, "yes" if v[0] else "no", v[1]) for k, v in STATES.items()],
    )
    lines += ["", "## The counts", ""]
    table = []
    for p in programs:
        mine = [r for r in rows if r.program == p]
        done = sum(r.complete for r in mine)
        counts = Counter(r.state for r in mine)
        table.append((p, len(mine), done, len(mine) - done, *(counts.get(s, 0) for s in STATES)))
    total = [sum(int(t[i]) for t in table) for i in range(1, len(table[0]))]
    table.append(("**all**", *total))
    lines += markdown(["Program", "Items", "Complete", "Open", *STATES], table)
    lines += ["", *notes]
    for p in programs:
        lines += ["", f"## {p}"]
        mine = [r for r in rows if r.program == p]
        for section in dict.fromkeys(r.section for r in mine):
            part = [r for r in mine if r.section == section]
            done = sum(r.complete for r in part)
            lines += ["", f"### {p}: {section} ({done} of {len(part)} complete)", ""]
            lines += markdown(
                ["Item", "In the original", "larmorx", "Detail"],
                [(r.item, r.original, r.state, r.detail) for r in part],
            )
    return "\n".join(lines) + "\n"
