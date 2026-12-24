# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_curvature.toml: edit that.
"""``lx.freesurfer.mris_curvature``: FreeSurfer 8.2.0's ``mris_curvature``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult, SurfaceLike

__all__ = ["MrisCurvatureResult", "mris_curvature"]

PROGRAM = Program(
    "mris_curvature",
    (
        Argument("write", "-w", "flag"),
        Argument("larger", "-max", "flag"),
        Argument("smaller", "-min", "flag"),
        Argument("between", "-diff", "flag"),
        Argument("quotient", "-ratio", "flag"),
        Argument("by_sum", "-contrast", "flag"),
        Argument("stretched", "-stretch", "flag"),
        Argument("folded", "-neg", "flag"),
        Argument("averages", "-A", "int"),
        Argument("normalize", "-N", "flag"),
        Argument("median", "-median", "flag"),
        Argument("thresh", "-thresh", "float"),
        Argument("nbrs", "-nbrs", "int"),
        Argument("distances", "-distances", "int int"),
        Argument("within", "-distance", "float"),
        Argument("seed", "-seed", "int"),
        Argument("map", "-param", "file"),
        Argument("patch", "-P", "flag"),
        Argument("suffix", "-suffix", "str"),
        Argument("surface", None, "surface"),
    ),
    also=(
        Also("mean", "values", "{surface:file}{suffix|}.H"),
        Also("gaussian", "values", "{surface:file}{suffix|}.K"),
        Also("maximum", "values", "{surface:file}{suffix|}.max"),
        Also("minimum", "values", "{surface:file}{suffix|}.min"),
        Also("difference", "values", "{surface:file}{suffix|}.diff"),
        Also("ratio", "values", "{surface:file}{suffix|}.ratio"),
        Also("contrast", "values", "{surface:file}{suffix|}.contrast"),
        Also("stretch", "values", "{surface:file}{suffix|}.stretch"),
        Also("negative", "values", "{surface:file}{suffix|}.neg"),
        Also("parameterized", "values", "{surface:file}{suffix|}.param"),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisCurvatureResult(ProgramResult):
    """What :func:`mris_curvature` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    mean
        The mean curvature.
    gaussian
        The Gaussian curvature.
    maximum
        The larger principal curvature.
    minimum
        The smaller one.
    difference
        Their distance.
    ratio
        Their ratio.
    contrast
        Their difference by their sum.
    stretch
        The stretch.
    negative
        The curvature at folded triangles.
    parameterized
        The values read from ``map``.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    mean: np.ndarray | Path | None
    gaussian: np.ndarray | Path | None
    maximum: np.ndarray | Path | None
    minimum: np.ndarray | Path | None
    difference: np.ndarray | Path | None
    ratio: np.ndarray | Path | None
    contrast: np.ndarray | Path | None
    stretch: np.ndarray | Path | None
    negative: np.ndarray | Path | None
    parameterized: np.ndarray | Path | None


def mris_curvature(
    surface: SurfaceLike,
    *,
    write: bool = False,
    larger: bool = False,
    smaller: bool = False,
    between: bool = False,
    quotient: bool = False,
    by_sum: bool = False,
    stretched: bool = False,
    folded: bool = False,
    averages: int | None = None,
    normalize: bool = False,
    median: bool = False,
    thresh: float | None = None,
    nbrs: int | None = None,
    distances: tuple[int, int] | None = None,
    within: float | None = None,
    seed: int | None = None,
    map: PathLike | None = None,
    patch: bool = False,
    suffix: str | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisCurvatureResult:
    """FreeSurfer's ``mris_curvature``: measures how a surface bends at each vertex: its mean and
    Gaussian curvatures, and others made from them.

    The program writes its files beside the surface's, with an ending for each (``lh.white.H``,
    ``lh.white.K``); given a surface in memory the values come back in memory. recon-all runs it
    twice a hemisphere: on the white surface, and on the inflated one, whose mean curvature is the
    first map that spheres are registered by.

    Parameters
    ----------
    surface
        The surface; its name begins with the hemisphere (``lh.white``).
    write
        ``-w``. The mean and the Gaussian curvature.
    larger
        ``-max``. The larger of the two principal curvatures.
    smaller
        ``-min``. The smaller one.
    between
        ``-diff``. How far the two lie apart.
    quotient
        ``-ratio``. The one by the other.
    by_sum
        ``-contrast``. Their difference by their sum.
    stretched
        ``-stretch``. How far each vertex's neighbours lie from where they were on ``?h.smoothwm``
        beside the surface.
    folded
        ``-neg``. The curvature at folded triangles.
    averages
        ``-A``. Averages the values over neighbours so many times (0).
    normalize
        ``-N``. Brings the values to a mean of 0 and a standard deviation of 1.
    median
        ``-median``. Does so by the median.
    thresh
        ``-thresh``. Cuts the values off at the level that this part of the vertices stays below
        (0.999).
    nbrs
        ``-nbrs``. How many rings of neighbours the curvature is measured on (2).
    distances
        ``-distances``. Also takes neighbours further away: up to so many rings, so many of each.
    within
        ``-distance``. Or all within so many mm, on a sphere.
    seed
        ``-seed``. The seed of the random choice of those neighbours (recon-all: 1234).
    map
        ``-param``. Reads the values from a map on the sphere instead (an atlas's ``.tif``, or a
        file of ``mrisp_paint``).
    patch
        ``-P``. The surface is a patch.
    suffix
        ``-suffix``. Put into the files' names before the ending.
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
    MrisCurvatureResult
        One value a vertex for each kind asked for. A failure raises :class:`RuntimeError` with the
        program's messages.
    """
    return _engine.call(PROGRAM, MrisCurvatureResult, locals())
