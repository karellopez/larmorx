# SPDX-License-Identifier: Apache-2.0
"""The settings that no official program of FreeSurfer is ever given: with any of them its licence check
prints the licence file (a person's name, address and key) on its output. A tool that runs official
programs asks :func:`refused` before it starts one, and counts the case as not run; larmorx's side of
such an option is written from the specification and compared with nothing (the rule of 2026-12-24)."""

from __future__ import annotations

import re
from collections.abc import Iterable

#: What an official line says in place of the program's output.
REFUSED = (
    "NOT RUN (a debug or diagnostic setting: the official program would print the licence file)"
)

#: Options in any case, with one dash or two: ``-debug``, ``--debug-vertex``, ``-diag``, ``--gdiag_no``, ...
_WORD = re.compile(r"-{1,2}(\w+-)*(debug|g?diag)", re.IGNORECASE)
_VARIABLE = re.compile(r"G?DIAG", re.IGNORECASE)


def refused(args: Iterable[str], env: Iterable[str] = (), watch: Iterable[str] = ()) -> str | None:
    """The first word of a command line, or variable of its environment, that must never reach an
    official program (``None``: it may run). ``watch`` names the program's own options for a watched
    voxel or vertex and for snapshots (``-v``, ``-w``), in any case."""
    watched = {w.lower() for w in watch}
    for a in args:
        if _WORD.match(a) or a.lower() in watched:
            return a
    return next((v for v in env if _VARIABLE.match(v)), None)
