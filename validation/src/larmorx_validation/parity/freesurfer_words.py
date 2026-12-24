# SPDX-License-Identifier: Apache-2.0
"""Options an official FreeSurfer program is never started with.

With an option of debugging or of a watched voxel or vertex, or with a variable ``DIAG...``, FreeSurfer's programs
may print the whole licence file: a person's name, address and key. larmorx's own forms of these options are written
from the specifications and tested alone. Every tool here asks :func:`refuse` before it starts an official program.
"""

from __future__ import annotations

import re
from collections.abc import Iterable, Mapping

#: ``-debug_voxel``, ``--debug``, ``--debug-vertex``, ``-DEBUG_NODE``, ``-diag``, ``--gdiagno``, ``-v``, ``--watch...``
WATCHING = re.compile(r"^--?(g?diag|debug|watch|v$)", re.I)
VARIABLE = re.compile(r"^G?DIAG", re.I)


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
