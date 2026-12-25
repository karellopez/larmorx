# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mrisp_paint.toml: edit that.
"""``lx.freesurfer.mrisp_paint``: FreeSurfer 8.2.0's ``mrisp_paint``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, SurfaceLike

__all__ = ["MrispPaintResult", "mrisp_paint"]

PROGRAM = Program(
    "mrisp_paint",
    (
        Argument("frame", "-F", "int"),
        Argument("averages", "-A", "int"),
        Argument("normalize", "-N", "flag"),
        Argument("square_root", "-S", "flag"),
        Argument("map", None, "file"),
        Argument("sphere", None, "surface"),
        Argument("output", None, "values", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrispPaintResult(ProgramResult):
    """What :func:`mrisp_paint` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The map's values.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: np.ndarray | Path


def mrisp_paint(
    map: PathLike,
    sphere: SurfaceLike,
    output: PathLike | None = None,
    *,
    frame: int | None = None,
    averages: int | None = None,
    normalize: bool = False,
    square_root: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrispPaintResult:
    """FreeSurfer's ``mrisp_paint``: reads a map on the sphere, such as an atlas's folding, at the
    vertices of a registered sphere.

    recon-all reads with it the average folding of the atlas at each vertex of the subject
    (``?h.avg_curv``).

    Parameters
    ----------
    map
        The map, a ``.tif`` of FreeSurfer's atlases.
    sphere
        The registered sphere.
    output
        The map's values. Without a name it comes back in memory.
    frame
        ``-F``. Which of the map's pages (0; the atlas of folding has three for each of its
        measures).
    averages
        ``-A``. Averages the values over neighbours so many times (0).
    normalize
        ``-N``. Divides them by the root of the next page, the spread between subjects.
    square_root
        ``-S``. Their square roots.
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
    MrispPaintResult
        One value a vertex (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MrispPaintResult, locals())
