# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/avi2talxfm.toml: edit that.
"""``lx.freesurfer.avi2talxfm``: FreeSurfer 8.2.0's ``avi2talxfm``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, VolumeLike

__all__ = ["Avi2talxfmResult", "avi2talxfm"]

PROGRAM = Program(
    "avi2talxfm",
    (
        Argument("volume", None, "volume"),
        Argument("target", None, "volume"),
        Argument("vox2vox", None, "file"),
        Argument("output", None, "text", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class Avi2talxfmResult(ProgramResult):
    """What :func:`avi2talxfm` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        From the volume's scanner coordinates to the target's.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: str | Path


def avi2talxfm(
    volume: VolumeLike,
    target: VolumeLike,
    vox2vox: PathLike,
    output: PathLike | None = None,
    *,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Avi2talxfmResult:
    """FreeSurfer's ``avi2talxfm``: makes a ``talairach.xfm`` of a transform between the voxels of two
    volumes.

    The matrix is the one that Washington University's registration leaves (``talairach_avi``): from
    the target's voxels to the volume's.

    Parameters
    ----------
    volume
        The volume that was registered.
    target
        What it was registered to.
    vox2vox
        The matrix, four rows of numbers; lines with a ``#`` are passed over.
    output
        From the volume's scanner coordinates to the target's. Without a name it comes back in
        memory.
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
    Avi2talxfmResult
        The transform (``output``), MINC's text. A failure raises :class:`RuntimeError` with the
        program's messages.
    """
    return _engine.call(PROGRAM, Avi2talxfmResult, locals())
