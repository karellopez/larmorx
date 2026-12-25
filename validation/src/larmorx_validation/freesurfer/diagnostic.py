# SPDX-License-Identifier: Apache-2.0
"""What no official FreeSurfer program is ever given.

FreeSurfer's licence check prints the licence file (a person's e-mail address and keys) while the diagnostic level is above 0, and
many options raise it, some without saying so (``-v <vertex>``). So an official program never gets an option that speaks of
diagnostics or debugging, nor one that watches a voxel or a vertex, nor a ``DIAG...`` variable. larmorx's own programs may: they read
no licence.
"""

from __future__ import annotations

import re
from collections.abc import Iterable, Mapping
from pathlib import Path

#: An option that says it.
WORD = re.compile(r"diag|debug|dbg|watch", re.I)
#: The programs whose ``-v <vertex>`` (``--v``) sets the diagnostic level.
VERTEX = frozenset(
    [
        "mri_em_register",
        "mri_ca_normalize",
        "mri_ca_register",
        "mri_ca_label",
        "mris_smooth",
        "mris_inflate",
        "mris_sphere",
        "mris_fix_topology",
        "mris_topo_fixer",
        "mris_remove_intersection",
        "mris_curvature",
        "mris_register",
        "mris_jacobian",
        "mrisp_paint",
        "mris_ca_label",
        "mris_anatomical_stats",
        "mris_expand",
        "mri_vol2surf",
    ]
)
#: The programs whose ``-w <n>`` writes a diagnostic volume or surface every ``n`` steps.
WRITES = frozenset(
    [
        "mri_em_register",
        "mri_ca_normalize",
        "mri_ca_register",
        "mri_pretess",
        "mris_smooth",
        "mris_inflate",
        "mris_sphere",
        "mris_register",
        "mrisp_paint",
        "mris_expand",
    ]
)
#: Other names that watch a voxel or debug, by program (its source or its help says so).
SHORT = {
    "mri_normalize": ("d", "v"),
    "mri_fuse_segmentations": ("d",),
    "mri_ca_register": ("write_grad",),
    "mri_surf2volseg": ("crs-test",),
    "mris_calc": ("verbosity",),
    "fscalc": ("verbosity",),
}


def is_diagnostic(program: str, word: str) -> bool:
    """Whether ``word`` is an option of ``program`` no official run may have."""
    if not word.startswith("-"):
        return False
    name = word.lstrip("-").lower()
    program = program.rsplit("/", 1)[-1]
    return (
        WORD.search(name) is not None
        or (name == "v" and program in VERTEX)
        or (name == "w" and program in WRITES)
        or name in SHORT.get(program, ())
    )


def found(program: str, words: Iterable[str], env: Mapping[str, str] | None = None) -> list[str]:
    """The words of a call, and the variables, that no official run may have."""
    return [w for w in words if is_diagnostic(program, w)] + [
        k for k in env or () if k.upper().startswith(("DIAG", "GDIAG"))
    ]


def refuse(program: str, words: Iterable[str], env: Mapping[str, str] | None = None) -> None:
    """Raises ``ValueError`` for a call no official program may be given."""
    if bad := found(program, words, env):
        raise ValueError(
            f"{' '.join(bad)}: an official FreeSurfer program is never started with this option or variable "
            "(it may print the licence file)"
        )


def _licence_lines(env: Mapping[str, str]) -> list[bytes]:
    """The licence file's own lines (its address, its keys), read in place and kept nowhere."""
    home = env.get("FREESURFER_HOME", "")
    for name in (env.get("FS_LICENSE"), f"{home}/license.txt", f"{home}/.license"):
        try:
            text = Path(name or "").read_bytes()
        except OSError:
            continue
        return [line.strip() for line in text.splitlines() if len(line.strip()) >= 9]
    return []


def no_licence(env: Mapping[str, str], *streams: bytes | None) -> None:
    """Raises ``RuntimeError`` when a program's output holds a line of the licence file: a second net under
    :func:`refuse`. The message shows nothing of it, and the caller keeps nothing of the run."""
    said = [s for s in streams if s]
    if said and any(line in s for line in _licence_lines(env) for s in said):
        raise RuntimeError(
            "an official FreeSurfer program printed lines of its licence file: the output is not kept and not shown; "
            "find the option that did it and add it to larmorx_validation.freesurfer.diagnostic"
        )
