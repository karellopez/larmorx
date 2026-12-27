# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_concatenate_lta.toml: edit that.
"""``lx.freesurfer.mri_concatenate_lta``: FreeSurfer 8.2.0's ``mri_concatenate_lta``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import (
    Argument,
    PathLike,
    Program,
    ProgramResult,
    TransformLike,
    VolumeLike,
)
from larmorx.freesurfer.transforms import LinearTransform

__all__ = ["MriConcatenateLtaResult", "mri_concatenate_lta"]

PROGRAM = Program(
    "mri_concatenate_lta",
    (
        Argument("invert1", "-invert1", "flag"),
        Argument("invert2", "-invert2", "flag"),
        Argument("invertout", "-invertout", "flag"),
        Argument("out_type", "-out_type", "int"),
        Argument("tal", "-tal", "volume volume"),
        Argument("subject", "-subject", "str"),
        Argument("rmsdiff", "-rmsdiff", "float text", out=True, instead=True),
        Argument("first", None, "transform"),
        Argument("second", None, "transform"),
        Argument("output", None, "transform", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriConcatenateLtaResult(ProgramResult):
    """What :func:`mri_concatenate_lta` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The two in one; a name ending in ``.xfm`` gives MINC's form.
    rmsdiff
        No transform: how far the two are apart in a ball of this radius, in mm (Jenkinson's
        formula).
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: LinearTransform | Path
    rmsdiff: str | Path | None


def mri_concatenate_lta(
    first: TransformLike,
    second: TransformLike,
    output: PathLike | None = None,
    *,
    invert1: bool = False,
    invert2: bool = False,
    invertout: bool = False,
    out_type: int | None = None,
    tal: tuple[VolumeLike, VolumeLike] | None = None,
    subject: str | None = None,
    rmsdiff: tuple[float] | tuple[float, PathLike] | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriConcatenateLtaResult:
    """FreeSurfer's ``mri_concatenate_lta``: makes one linear transform of two, one applied after the
    other, or inverts one.

    The first maps volume 1 to volume 2, the second volume 2 to volume 3, and the result volume 1 to
    volume 3. ``identity.nofile`` as the second gives the first alone, inverted with ``invert1``.
    ``recon-all -long`` and ``-base`` make their transforms with it.

    Parameters
    ----------
    first
        The transform applied first.
    second
        The one applied after it (``identity.nofile``: none).
    output
        The two in one; a name ending in ``.xfm`` gives MINC's form. Without a name it comes back in
        memory.
    invert1
        ``-invert1``. The first one is inverted before.
    invert2
        ``-invert2``. The second one is.
    invertout
        ``-invertout``. The result is.
    out_type
        ``-out_type``. What the output's matrix goes between: 0 voxels (it does), 1 scanner
        coordinates, 14 tkregister's.
    tal
        ``-tal``. The volumes that a ``talairach.xfm``, the second transform, goes between.
    subject
        ``-subject``. The subject's name in the output.
    rmsdiff
        ``-rmsdiff``. No transform: how far the two are apart in a ball of this radius, in mm
        (Jenkinson's formula). With a file's name as one value more it is written there, else it
        comes back in memory.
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
    MriConcatenateLtaResult
        The transform (``output``), or the distance between the two (``rmsdiff``). A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriConcatenateLtaResult, locals())
