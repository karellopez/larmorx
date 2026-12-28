# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_seg_diff.toml: edit that.
"""``lx.freesurfer.mri_seg_diff``: FreeSurfer 8.2.0's ``mri_seg_diff``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, VolumeLike
from larmorx.image import Image

__all__ = ["MriSegDiffResult", "mri_seg_diff"]

PROGRAM = Program(
    "mri_seg_diff",
    (
        Argument("segmentation", "--seg1", "volume", main=True),
        Argument("seg2", "--seg2", "volume"),
        Argument("diff", "--diff", "volume", out=True),
        Argument("diff_force", "--diff-force", "flag"),
        Argument("diff_in", "--diff-in", "volume"),
        Argument("merged", "--merged", "volume", out=True),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriSegDiffResult(ProgramResult):
    """What :func:`mri_seg_diff` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    diff
        Its value where the two differ, 256 elsewhere; not written where they are the same.
    merged
        The segmentation with the changes of ``diff_in``.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    diff: Image | Path | None
    merged: Image | Path | None


def mri_seg_diff(
    segmentation: VolumeLike,
    *,
    seg2: VolumeLike | None = None,
    diff: PathLike | bool = False,
    diff_force: bool = False,
    diff_in: VolumeLike | None = None,
    merged: PathLike | bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriSegDiffResult:
    """FreeSurfer's ``mri_seg_diff``: finds what was changed by hand from one segmentation to another,
    or puts such changes into a segmentation.

    With ``seg2`` and ``diff`` it writes where the two differ; with ``diff_in`` and ``merged`` it
    applies such a volume to a segmentation made anew. A voxel of 256 is one that was not changed.
    recon-all keeps the edits of ``aseg.mgz`` in this way when it makes the segmentation again
    (``aseg.manedit.mgz``).

    Parameters
    ----------
    segmentation
        ``--seg1``. The segmentation without the changes.
    seg2
        ``--seg2``. The one with them.
    diff
        ``--diff``. Its value where the two differ, 256 elsewhere; not written where they are the
        same. ``True``: in memory.
    diff_force
        ``--diff-force``. Written all the same.
    diff_in
        ``--diff-in``. Such changes.
    merged
        ``--merged``. The segmentation with the changes of ``diff_in``. ``True``: in memory.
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
    MriSegDiffResult
        The changes (``diff``), or the segmentation with them (``merged``). A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriSegDiffResult, locals())
