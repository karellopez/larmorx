# SPDX-License-Identifier: Apache-2.0
"""Options an official FreeSurfer program is never started with, and larmorx's own words apart from FreeSurfer's.

With an option of debugging or of a watched voxel or vertex, or with a variable ``DIAG...``, FreeSurfer's programs
may print the whole licence file: a person's name, address and key. larmorx's own forms of these options are written
from the specifications and tested alone. Every tool here asks :func:`refuse` before it starts an official program.

At its end a program of larmorx tells which defects of FreeSurfer's it met, a line of standard error each
(``larmorx: upstream defect FS-...``): :func:`untold` takes them out of a comparison, :func:`told` names them.
"""

from __future__ import annotations

import re
from collections.abc import Iterable, Mapping

#: ``-debug_voxel``, ``--debug``, ``--debug-vertex``, ``-DEBUG_NODE``, ``-diag``, ``--gdiagno``, ``-v``, ``--watch...``
WATCHING = re.compile(r"^--?(g?diag|debug|watch|v$)", re.I)
VARIABLE = re.compile(r"^G?DIAG", re.I)
NOTICE = re.compile(r"^larmorx: .*\n?", re.M)
DEFECT = re.compile(r"\bFS-\d+\b")


def untold(text: str) -> str:
    """The text without larmorx's own lines."""
    return NOTICE.sub("", text)


def told(text: str) -> list[str]:
    """The defects larmorx's own lines name."""
    return sorted({d for line in NOTICE.findall(text) for d in DEFECT.findall(line)[:1]})


def explained(text: str, reason: str) -> bool:
    """Whether a run that corrects something told one of the defects ``reason`` names (or it names none)."""
    named = DEFECT.findall(reason)
    return not named or bool(set(named) & set(told(text)))


def watching(words: Iterable[object], env: Mapping[str, str] | None = None) -> list[str]:
    """The words of a call, and the names of its variables, that no official program may be given."""
    return [str(w) for w in words if WATCHING.match(str(w))] + [k for k in env or () if VARIABLE.match(k)]  # fmt: skip


def refuse(words: Iterable[object], env: Mapping[str, str] | None = None) -> None:
    """Raises ``ValueError`` for a call no official program may be given."""
    if found := watching(words, env):
        raise ValueError(
            f"{' '.join(found)}: an official FreeSurfer program is never started with this option or variable "
            "(it may print the licence file)"
        )
