# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_mergelabels.toml: edit that.
"""``lx.freesurfer.mri_mergelabels``: FreeSurfer 8.2.0's ``mri_mergelabels``."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, LabelLike, PathLike, Program, ProgramResult
from larmorx.freesurfer.formats import Label

__all__ = ["MriMergelabelsResult", "mri_mergelabels"]

PROGRAM = Program(
    "mri_mergelabels",
    (
        Argument("labels", "-i", "label", many=True),
        Argument("output", "-o", "label", out=True, main=True),
        Argument("folder", "-d", "folder"),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriMergelabelsResult(ProgramResult):
    """What :func:`mri_mergelabels` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The label.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Label | Path


def mri_mergelabels(
    output: PathLike | None = None,
    *,
    labels: Sequence[LabelLike] = (),
    folder: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriMergelabelsResult:
    """FreeSurfer's ``mri_mergelabels``: puts the vertices of several labels together into one.

    A script of FreeSurfer's. A vertex that two labels hold stands twice in the result.
    ``label-cortex`` runs it.

    Parameters
    ----------
    output
        ``-o``. The label. Without a name it comes back in memory.
    labels
        ``-i``. The labels, two or more. As many as wanted.
    folder
        ``-d``. Every label of this folder too.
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
    MriMergelabelsResult
        The label (``output``). A failure raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriMergelabelsResult, locals())
