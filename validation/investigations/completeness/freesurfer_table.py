# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's completeness pages: the rows, their states, one line a program, the page of each program."""

from __future__ import annotations

import getpass
import socket
from collections import Counter
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

#: state -> (whether it is complete, what it means). ``None``: it can never be compared.
STATES: dict[str, tuple[bool | None, str]] = {
    "same": (True, "FreeSurfer accepted the call, and larmorx gave the same exit status, files and text"),
    "dead": (True, "no value of it can work in FreeSurfer (why is said), and larmorx says no alike"),
    "differs": (False, "FreeSurfer accepted the call; larmorx's result is another one"),
    "refused": (False, "FreeSurfer does it; larmorx answers that it is not ported yet"),
    "not shown": (False, "nothing tried so far was accepted by FreeSurfer (what it said is given), or nothing was tried yet"),
    "help only": (True, "FreeSurfer's help names it, its program does not know it; larmorx refuses it alike"),
    "diagnostic": (None, "a diagnostic or debugging setting, or a voxel or vertex to watch: no official program is ever given one (many "
                         "make its licence check print the licence file), so it is written from the source and not compared"),
}  # fmt: skip
#: The clean room's states: its results may differ from FreeSurfer's within what its own record allows.
CLEAN: dict[str, tuple[bool, str]] = {
    "same": (True, "it ran the same call and wrote the same bytes"),
    "near": (True, "it ran the same call; its results differ by the numbers given (its own validation record judges them)"),
    "refused": (False, "it says that it does not do this yet"),
    "fails": (False, "it failed where FreeSurfer did not"),
    "not asked": (False, "FreeSurfer accepted no call yet, so there was none to give it"),
}  # fmt: skip


#: The same row's call with a recorded head's files in the place of its small ones.
HEAD: dict[str, tuple[bool | None, str]] = {
    "yes": (True, "both programs ran it on a whole head's files (a volume of 256 x 256 x 256, surfaces of 120,000 vertices) and gave "
                  "the same"),
    "differs": (False, "on a whole head larmorx's result is another one"),
    "long": (None, "FreeSurfer needs more than the time given here for one call on a head: the recorded heads' own steps, replayed, show "
                   "the program there"),
    "refused": (None, "FreeSurfer refuses the call on a head's files (what it said is given)"),
    "-": (None, "the call reads no file a head has, or it only prints"),
}  # fmt: skip


@dataclass(frozen=True)
class Row:
    """One thing a program does: the replica's state of it and the clean room's (empty: there is no clean room)."""

    program: str
    section: str
    item: str
    where: str
    state: str
    detail: str = ""
    clean: str = ""
    clean_detail: str = ""
    head: str = ""
    head_detail: str = ""

    def __post_init__(self) -> None:
        if (
            self.state not in STATES
            or (self.clean and self.clean not in CLEAN)
            or (self.head and self.head not in HEAD)
        ):
            raise ValueError(f"unknown state {self.state!r}, {self.clean!r} or {self.head!r}")


#: Names of this machine that a program's text may hold (a public page never does).
PRIVATE = {
    getpass.getuser(): "<user>",
    socket.gethostname(): "<machine>",
    str(Path.home()): "<home>",
}


def cell(text: object) -> str:
    out = " ".join(str(text).replace("|", "\\|").replace("\0", "").split())
    for name, shown in sorted(PRIVATE.items(), key=lambda kv: -len(kv[0])):
        out = out.replace(name, shown)
    return out


def table(header: Sequence[str], rows: Sequence[Sequence[object]]) -> list[str]:
    out = ["| " + " | ".join(header) + " |", "|" + "---|" * len(header)]
    return out + ["| " + " | ".join(cell(c) for c in r) + " |" for r in rows]


def names_of(rows: Sequence[Row], most: int = 12) -> str:
    items = [r.item.split(" (")[0] for r in rows]
    more = f" and {len(items) - most} more" if len(items) > most else ""
    return ", ".join(items[:most]) + more


def missing(rows: Sequence[Row]) -> str:
    """What a program still lacks, in words."""
    said = []
    for state, words in (
        ("refused", "not ported"), ("differs", "another result"), ("not shown", "not shown yet"),
    ):  # fmt: skip
        if part := [r for r in rows if r.state == state]:
            said.append(f"{words}: {names_of(part)}")
    if part := [r for r in rows if r.head == "differs"]:
        said.append(f"another result on a whole head: {names_of(part)}")
    return "; ".join(said) or "nothing"


def missing_clean(rows: Sequence[Row]) -> str:
    said = []
    for state, words in (("refused", "it says no to"), ("fails", "it fails at")):
        if part := [r for r in rows if r.clean == state]:
            said.append(f"{words}: {names_of(part, 8)}")
    if n := sum(r.clean == "not asked" for r in rows):
        said.append(f"not asked yet: {n}")
    return "; ".join(said) or "nothing"


def front(
    rows: Sequence[Row], order: Sequence[str], intro: Sequence[str], untouched: Sequence[str]
) -> str:
    """The page for a reader: a line a program."""
    lines = ["# FreeSurfer's programs: what is complete and what is missing", "", *intro, ""]
    out, totals = [], Counter()
    for p in order:
        mine = [r for r in rows if r.program == p]
        if not mine:
            continue
        n = Counter(r.state for r in mine)
        done = sum(n[s] for s in STATES if STATES[s][0])
        open_ = sum(n[s] for s in STATES if STATES[s][0] is False)
        heads = Counter(r.head for r in mine)
        apart = heads["differs"]
        clean = [r for r in mine if r.clean]
        ok = sum(CLEAN[r.clean][0] for r in clean)
        words = missing(mine) if open_ or apart else "nothing"
        if n["diagnostic"]:
            words += f" ({n['diagnostic']} diagnostic settings are never compared)"
        out.append((f"[{p}](freesurfer/{p}.md)",
                    "yes" if not open_ and not apart else "**no**", f"{done} of {done + open_}",
                    f"{heads['yes']} of {heads['yes'] + apart}" if heads["yes"] + apart else "-", words,
                    f"{ok} of {len(clean)}" if clean else "no clean room", missing_clean(clean) if clean else ""))  # fmt: skip
        totals.update(
            done=done,
            open=open_,
            programs=1,
            complete=not open_ and not apart,
            whole_head=heads["yes"],
            head_apart=apart,
            clean=bool(clean),
            whole=bool(clean) and ok == len(clean),
        )
    lines += [
        f"{totals['programs']} programs have a replica in larmorx; {totals['complete']} of them do everything looked at here, "
        f"{totals['programs'] - totals['complete']} still have an open row; {totals['done']} of {totals['done'] + totals['open']} rows are "
        f"shown, {totals['whole_head']} of them on a whole head too ({totals['head_apart']} differ there). {totals['clean']} programs have a clean room; {totals['whole']} of them take every row. A program is complete when both "
        "columns say so.", "",
    ]  # fmt: skip
    lines += table(
        [
            "Program",
            "Replica complete",
            "Rows shown",
            "On a whole head",
            "What the replica lacks",
            "Clean room",
            "What the clean room lacks",
        ],
        out,
    )
    if untouched:
        lines += ["", "## Programs of recon-all without a replica", "", *untouched]
    lines += ["", "## The states", ""]
    word = {True: "yes", False: "no", None: "never compared"}
    lines += table(
        ["State", "Complete", "Meaning"], [(k, word[v[0]], v[1]) for k, v in STATES.items()]
    )
    lines += ["", "On a whole head:", ""]
    lines += table(
        ["State", "Complete", "Meaning"], [(k, word[v[0]], v[1]) for k, v in HEAD.items()]
    )
    lines += ["", "The clean room's:", ""]
    lines += table(
        ["State", "Complete", "Meaning"], [(k, word[v[0]], v[1]) for k, v in CLEAN.items()]
    )
    return "\n".join(lines) + "\n"


def details(program: str, rows: Sequence[Row], intro: Sequence[str]) -> str:
    """Every row of a program, by section."""
    lines = [f"# {program}, option by option", "", *intro]
    clean = any(r.clean for r in rows)
    for section in dict.fromkeys(r.section for r in rows):
        part = [r for r in rows if r.section == section]
        done = sum(STATES[r.state][0] is True for r in part)
        never = sum(STATES[r.state][0] is None for r in part)
        count = f"{done} of {len(part) - never}" + (f", {never} never compared" if never else "")
        lines += ["", f"## {section[0].upper()}{section[1:]} ({count})", ""]
        heads = any(r.head and r.head != "-" for r in part)
        names = ["Item", "In the source", "Replica", "The call, or what is open"]
        names += ["On a whole head"] if heads else []
        names += ["Clean room", "How near, or what it says"] if clean else []
        cells = []
        for r in part:
            c = [r.item, r.where, r.state, r.detail]
            if heads:
                c.append(r.head + (f": {r.head_detail}" if r.head_detail else "") or "-")
            if clean:
                c += [r.clean or "-", r.clean_detail]
            cells.append(c)
        lines += table(names, cells)
    return "\n".join(lines) + "\n"
