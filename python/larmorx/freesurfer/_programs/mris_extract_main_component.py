# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_extract_main_component.toml: edit that.
"""``lx.freesurfer.mris_extract_main_component``: FreeSurfer 8.2.0's ``mris_extract_main_component``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, SurfaceLike
from larmorx.freesurfer.formats import Surface

__all__ = ["MrisExtractMainComponentResult", "mris_extract_main_component"]

PROGRAM = Program(
    "mris_extract_main_component",
    (
        Argument("surface", None, "surface"),
        Argument("output", None, "surface", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisExtractMainComponentResult(ProgramResult):
    """What :func:`mris_extract_main_component` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        Its largest part.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Surface | Path


def mris_extract_main_component(
    surface: SurfaceLike,
    output: PathLike | None = None,
    *,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisExtractMainComponentResult:
    """FreeSurfer's ``mris_extract_main_component``: keeps the largest connected part of a surface and
    drops the others.

    recon-all runs it on the first surface of each hemisphere (``?h.orig.nofix``), in place.

    Parameters
    ----------
    surface
        The surface.
    output
        Its largest part. Without a name it comes back in memory.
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
    MrisExtractMainComponentResult
        The surface (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MrisExtractMainComponentResult, locals())
