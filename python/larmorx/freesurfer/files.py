# SPDX-License-Identifier: Apache-2.0
"""``getfullpath`` and ``fs_temp_file``: the two small programs that FreeSurfer's scripts call for
file names (FreeSurfer 8.2.0).

Both are clean rooms (``crates/larmorx-fs-volumes``, Apache-2.0, written from ``specs/getfullpath.md`` and ``specs/fs_temp_file.md``);
``implementation="replica"`` runs FreeSurfer's exact replica, the program ``larmorx-freesurfer``.
"""

from __future__ import annotations

import os

from larmorx import _defects
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run

__all__ = ["fs_temp_file", "getfullpath"]


def getfullpath(
    name: str | os.PathLike[str],
    *,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> str:
    """FreeSurfer's ``getfullpath``: the full name of the file ``name``, which need not exist.

    The physical path of its folder (every link resolved), ``/`` and the name's last component; a
    relative name starts in the current folder. The last component is kept as it is: a link there is
    not followed, and ``folder/..`` gives ``<folder>/..``. (On Windows folders are separated by ``/``
    in the answer.)

    FreeSurfer's program is a shell script that reads the name again as shell words, so that a blank
    or a pattern in it changes the answer or ends the script; ``upstream_defects="reproduce"`` gives
    its answer, the default takes the name as given (FS-1173 to FS-1176, each with an
    :class:`larmorx.UpstreamDefectWarning` when it matters).

    A folder that does not exist or cannot be entered raises :class:`RuntimeError` with the
    program's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("getfullpath", implementation)
    out = _run.run(
        "getfullpath",
        [os.fspath(name)],
        upstream_defects=upstream_defects,
        implementation=implementation,
        rounding=rounding,
    )
    return out.removesuffix("\n")


def fs_temp_file(
    suffix: str = "",
    *,
    base: str | os.PathLike[str] | None = None,
    scratch: bool = False,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> str:
    """FreeSurfer's ``fs_temp_file``: makes a new empty file and returns its name,
    ``<folder>/tmp.XXXXXX<suffix>`` (six unpredictable letters or digits). The caller deletes it.

    The folder is ``base`` (``--base``), else the first of the variables ``FS_TMPDIR``, ``TMPDIR``,
    ``TMP``, ``TEMP`` and ``TEMPDIR`` that names a folder a file can be made in, else ``/tmp``.
    ``scratch`` (``--scratch``) puts ``/scratch`` in ``FS_TMPDIR``'s place when that is not set. On
    Unix only its owner can read or write the file.

    A ``base`` that cannot be used raises :class:`RuntimeError`; FreeSurfer makes the file in another
    folder and says nothing (FS-1171), which ``upstream_defects="reproduce"`` does.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("fs_temp_file", implementation)
    args = ["--suffix", suffix] if suffix else []
    if base is not None:
        args += ["--base", os.fspath(base)]
    if scratch:
        args.append("--scratch")
    folders = ("FS_TMPDIR", "TMPDIR", "TMP", "TEMP", "TEMPDIR")
    out = _run.run(
        "fs_temp_file",
        args,
        upstream_defects=upstream_defects,
        implementation=implementation,
        rounding=rounding,
        variables=folders,
    )
    return out.removesuffix("\n")
