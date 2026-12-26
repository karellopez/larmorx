# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_remove_intersection.toml: edit that.
"""``lx.freesurfer.mris_remove_intersection``: FreeSurfer 8.2.0's ``mris_remove_intersection``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, SurfaceLike
from larmorx.freesurfer.formats import Surface

__all__ = ["MrisRemoveIntersectionResult", "mris_remove_intersection"]

PROGRAM = Program(
    "mris_remove_intersection",
    (
        Argument("fill_holes", "-fill-holes", "flag", off="-no-fill-holes"),
        Argument("surface", None, "surface"),
        Argument("output", None, "surface", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisRemoveIntersectionResult(ProgramResult):
    """What :func:`mris_remove_intersection` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The surface without crossing triangles.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Surface | Path


def mris_remove_intersection(
    surface: SurfaceLike,
    output: PathLike | None = None,
    *,
    fill_holes: bool | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisRemoveIntersectionResult:
    """FreeSurfer's ``mris_remove_intersection``: moves the vertices of a surface where it passes
    through itself, until it does not.

    The vertices of the triangles that cross others are smoothed, with more and more of their
    neighbours, until no triangles cross or nothing more helps; the rest of the surface stays as it
    is. recon-all runs it once a hemisphere, on ``?h.orig``, in place.

    Parameters
    ----------
    surface
        The surface.
    output
        The surface without crossing triangles. Without a name it comes back in memory.
    fill_holes
        ``-fill-holes``, ``-no-fill-holes``. Small patches inside the crossing parts are smoothed
        too.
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
    MrisRemoveIntersectionResult
        The surface (``output``); ``log`` says how many triangles crossed. A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MrisRemoveIntersectionResult, locals())
