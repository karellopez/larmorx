# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_jacobian.toml: edit that.
"""``lx.freesurfer.mris_jacobian``: FreeSurfer 8.2.0's ``mris_jacobian``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, SurfaceLike

__all__ = ["MrisJacobianResult", "mris_jacobian"]

PROGRAM = Program(
    "mris_jacobian",
    (
        Argument("log", "-log", "flag"),
        Argument("invert", "-invert", "flag"),
        Argument("noscale", "-N", "flag"),
        Argument("surface", None, "surface"),
        Argument("mapped", None, "surface"),
        Argument("output", None, "values", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisJacobianResult(ProgramResult):
    """What :func:`mris_jacobian` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The second area by the first.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: np.ndarray | Path


def mris_jacobian(
    surface: SurfaceLike,
    mapped: SurfaceLike,
    output: PathLike | None = None,
    *,
    log: bool = False,
    invert: bool = False,
    noscale: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisJacobianResult:
    """FreeSurfer's ``mris_jacobian``: measures how much larger or smaller each vertex's area is on one
    surface than on another with the same vertices.

    Between a white surface and its registered sphere it says how much the cortex was stretched to
    meet the atlas; both areas are taken by the surfaces' whole. recon-all runs it once a hemisphere
    (``?h.jacobian_white``).

    Parameters
    ----------
    surface
        The surface.
    mapped
        The same vertices elsewhere, a file (``lh.sphere.reg``).
    output
        The second area by the first. Without a name it comes back in memory.
    log
        ``-log``. Its logarithm (to the base 10).
    invert
        ``-invert``. Values below 1 become -1 by the value.
    noscale
        ``-N``. The areas as they are, not by the surfaces' whole.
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
    MrisJacobianResult
        One value a vertex (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MrisJacobianResult, locals())
