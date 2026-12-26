# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_smooth.toml: edit that.
"""``lx.freesurfer.mris_smooth``: FreeSurfer 8.2.0's ``mris_smooth``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult, SurfaceLike
from larmorx.freesurfer.formats import Surface

__all__ = ["MrisSmoothResult", "mris_smooth"]

PROGRAM = Program(
    "mris_smooth",
    (
        Argument("iterations", "-n", "int"),
        Argument("averages", "-a", "int"),
        Argument("surface_alone", "-nw", "flag"),
        Argument("curvature_name", "-c", "str"),
        Argument("area_name", "-b", "str"),
        Argument("normalize", "-normalize", "flag"),
        Argument("rescale", "-r", "flag"),
        Argument("nbrs", "-nbrs", "int"),
        Argument("gaussian_norm", "-g", "float int"),
        Argument("momentum", "-m", "float"),
        Argument("gaussian_threshold", "-gt", "float"),
        Argument("dilations", "-d", "int"),
        Argument("passes", "-p", "int"),
        Argument("surface", None, "surface"),
        Argument("output", None, "surface", out=True, main=True),
    ),
    also=(
        Also("curvature", "values", "{surface:folder}/{hemi}.{curvature_name|curv}"),
        Also("area", "values", "{surface:folder}/{hemi}.{area_name|area}"),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisSmoothResult(ProgramResult):
    """What :func:`mris_smooth` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The smoothed surface. The curvature and the areas are written beside the input, as
        ``<hemisphere>.<curvature_name>`` and ``<hemisphere>.<area_name>``; with the output in
        memory they come back in memory, and nothing is written.
    curvature
        The mean curvature of each vertex; ``None`` when it is not written.
    area
        The area at each vertex; ``None`` when it is not written.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Surface | Path
    curvature: np.ndarray | Path | None
    area: np.ndarray | Path | None


def mris_smooth(
    surface: SurfaceLike,
    output: PathLike | None = None,
    *,
    iterations: int | None = None,
    averages: int | None = None,
    surface_alone: bool = False,
    curvature_name: str | None = None,
    area_name: str | None = None,
    normalize: bool = False,
    rescale: bool = False,
    nbrs: int | None = None,
    gaussian_norm: tuple[float, int] | None = None,
    momentum: float | None = None,
    gaussian_threshold: float | None = None,
    dilations: int | None = None,
    passes: int | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisSmoothResult:
    """FreeSurfer's ``mris_smooth``: smooths a surface by moving each vertex to the average of its
    neighbours, and measures its curvature and areas.

    recon-all smooths with it the surface that follows the voxels' sides, before its topology is
    mended, and the white surface, from which ``mris_inflate`` starts.

    Parameters
    ----------
    surface
        The surface; its name says the hemisphere (``lh.white``).
    output
        The smoothed surface. The curvature and the areas are written beside the input, as
        ``<hemisphere>.<curvature_name>`` and ``<hemisphere>.<area_name>``; with the output in
        memory they come back in memory, and nothing is written. Without a name it comes back in
        memory.
    iterations
        ``-n``. How many times the vertices are averaged (10).
    averages
        ``-a``. How many times the curvature is averaged (10).
    surface_alone
        ``-nw``. Writes neither the curvature nor the areas.
    curvature_name
        ``-c``. The curvature's name (``curv``).
    area_name
        ``-b``. The areas' name (``area``).
    normalize
        ``-normalize``. Normalizes the curvature: a mean of 0 and a standard deviation of 1.
    rescale
        ``-r``. Brings the surface back to its first area.
    nbrs
        ``-nbrs``. How many rings of neighbours the curvature is measured on (2).
    gaussian_norm
        ``-g``. Smooths where the Gaussian curvature is above the first number, and averages it so
        many times.
    momentum
        ``-m``. The momentum of that smoothing (0).
    gaussian_threshold
        ``-gt``. Smooths the most curved part of the surface alone: all but this part.
    dilations
        ``-d``. Adds so many rings of neighbours to that part (5).
    passes
        ``-p``. How many times over (1).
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
    MrisSmoothResult
        The smoothed surface (``output``), and its curvature and areas. A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MrisSmoothResult, locals())
