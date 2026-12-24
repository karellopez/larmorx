# SPDX-License-Identifier: Apache-2.0
"""The options FreeSurfer's own helps name: the table from the outside (a parser read by a script may miss a name; a help
names what a user would try). Each program is asked its help by its own words, through the oracle-output cache; an option
at the start of a line that no row holds becomes a row: an option after all (a first letter the parser takes, a script's
word), or a name of the help alone, which the program does not know."""

from __future__ import annotations

import dataclasses
import re
import tempfile
from pathlib import Path

from larmorx_validation.freesurfer import blackbox

#: What a program prints when it does not know an option.
UNKNOWN = re.compile(
    r"unknown|unrecogni[sz]ed|not recogni[sz]ed|not known|invalid option|illegal option|bad option|not a valid|no such option"
    r"|did you really mean --",
    re.I,
)
ASKED = (("--help",), ("-help",), ("--usage",), ("-u",), ())
_OPTION = r"-{1,2}[A-Za-z][\w+-]*"


@dataclasses.dataclass(frozen=True)
class Named:
    """An option of a help: its name, the words that follow it on its line."""

    name: str
    after: tuple[str, ...]


def texts(program: str, ws: Path, command: tuple[str, ...], refused: tuple[str, ...]) -> list[str]:
    """What the official program prints for each way to ask for its help."""
    probe = blackbox.Probe(
        program=program, cases=lambda *_: [], inputs={}, refused=refused, command=command
    )
    out = []
    with tempfile.TemporaryDirectory(prefix="lx-helps_") as t:
        nothing = Path(t) / "in"
        nothing.mkdir()
        for k, words in enumerate(ASKED):
            top = Path(t) / f"r{k}"
            top.mkdir()
            got = blackbox.run_side(
                probe, blackbox.Case("row", words), None, nothing, top, ws, timeout=60
            )
            said = f"{got[1]}\n{got[2]}"
            # (a program that names the word it did not know, alone on its line)
            out.append("\n".join(ln for ln in said.splitlines() if ln.strip() not in words))
    return out


def named(said: list[str]) -> list[Named]:
    """The options at the start of the helps' lines."""
    found: dict[str, Named] = {}
    for ln in "\n".join(said).splitlines():
        m = re.match(rf"\s*((?:{_OPTION}(?:\s*(?:,|/|\||\bor\b)\s*)?)+)(.*)", ln)
        if not m or m[2].startswith("("):  # (`-log10(...)`: a formula)
            continue
        # the values' words: up to a colon or a wide gap
        rest = re.split(r"\s{2,}|\s:\s?|:\s|\s-\s", m[2].strip() + "  ", maxsplit=1)[0]
        after = tuple(w for w in rest.split() if re.match(r"[<\[]?[\w.]+[>\]]?$", w))[:4]
        for n in re.findall(rf"(?<![\w-]){_OPTION}", m[1]):
            if n not in found or (after and not found[n].after):
                found[n] = Named(n, after)
    return list(found.values())


#: What a help says of an option that only debugs or watches a place.
DEBUGS = re.compile(r"debug|diagnos|\bwatch|Gdiag|DIAG_", re.I)


def debugging(said: list[str]) -> set[str]:
    """The options whose own help text (their line, and the deeper lines after it) speaks of debugging or of watching a voxel."""
    out: set[str] = set()
    now: tuple[str, ...] = ()
    depth = 0
    for ln in "\n".join(said).splitlines():
        m = re.match(rf"(\s*)((?:{_OPTION}(?:\s*(?:,|/|\||\bor\b)\s*)?)+)(.*)", ln)
        if m and not m[3].startswith("("):
            now = tuple(re.findall(rf"(?<![\w-]){_OPTION}", m[2]))
            depth = len(m[1].expandtabs())
        elif not ln.strip() or len(ln.expandtabs()) - len(ln.expandtabs().lstrip()) <= depth:
            now = ()
        if now and DEBUGS.search(ln):
            out |= {n.lower() for n in now}
    return out
