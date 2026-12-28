# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_compile_edits.toml: edit that.
"""``lx.freesurfer.mri_compile_edits``: FreeSurfer 8.2.0's ``mri_compile_edits``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult
from larmorx.image import Image

__all__ = ["MriCompileEditsResult", "mri_compile_edits"]

PROGRAM = Program(
    "mri_compile_edits",
    (
        Argument("subject", None, "str"),
        Argument("output", None, "volume", out=True, main=True, absent=True),
    ),
    also=(Also("table", "text", "{subjects_dir}/{subject}/mri/mri_compile_edits_LUT"),),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriCompileEditsResult(ProgramResult):
    """What :func:`mri_compile_edits` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        Each voxel's kind of edit: 1 and 2 in the white matter (off, on), 3 and 4 in the brain, 5 in
        its mask, 6 and 7 for the final surfaces, 8 in the segmentation.
    table
        The colour table of the kinds.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path | None
    table: str | Path | None


def mri_compile_edits(
    subject: str,
    output: PathLike | None = None,
    *,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriCompileEditsResult:
    """FreeSurfer's ``mri_compile_edits``: puts every edit made by hand to a subject's volumes into one
    volume, a number for each kind of edit.

    It looks at ``brain.mgz``, ``wm.mgz`` and ``brain.finalsurfs.mgz`` for voxels switched off (1)
    and on (255), and at ``brainmask.mgz`` and ``aseg.mgz`` for those that differ from the automatic
    ones. The colour table it writes beside them says what each number means. ``recon-all
    -show-edits`` runs it.

    Parameters
    ----------
    subject
        The subject.
    output
        Each voxel's kind of edit: 1 and 2 in the white matter (off, on), 3 and 4 in the brain, 5 in
        its mask, 6 and 7 for the final surfaces, 8 in the segmentation. Without a name it comes
        back in memory.
    subjects_dir
        The folder of the subjects; this process's ``SUBJECTS_DIR`` without it.
    n_threads
        The threads, 0 every processor. The result does not depend on it.
    implementation
        ``"replica"``, FreeSurfer's program translated, which the package ``larmorx-freesurfer``
        brings; the only one there is (``"auto"`` runs it).
    rounding
        ``"auto"``, ``"exact"`` or ``"original"``: whose last bits the exponentials, sines and the
        like have (``docs/architecture.md``).
    upstream_defects
        ``"fix"``, or ``"reproduce"`` for FreeSurfer's result bit for bit where a defect of its is
        corrected.

    Returns
    -------
    MriCompileEditsResult
        The volume of the edits (``output``), or ``None`` for a subject without any. A failure
        raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriCompileEditsResult, locals())
