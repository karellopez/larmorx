# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_register.toml: edit that.
"""``lx.freesurfer.mris_register``: FreeSurfer 8.2.0's ``mris_register``."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, SurfaceLike
from larmorx.freesurfer.formats import Surface

__all__ = ["MrisRegisterResult", "mris_register"]

PROGRAM = Program(
    "mris_register",
    (
        Argument("curv", "-curv", "flag", off="-nocurv"),
        Argument("averages", "-a", "int"),
        Argument("steps", "-n", "int"),
        Argument("tol", "-tol", "float"),
        Argument("no_rotation", "-norot", "flag"),
        Argument("min_degrees", "-min_degrees", "float"),
        Argument("max_degrees", "-max_degrees", "float"),
        Argument("angles", "-nangles", "int"),
        Argument("dist", "-dist", "float"),
        Argument("parea", "-parea", "float"),
        Argument("nlarea", "-nlarea", "float"),
        Argument("area", "-area", "float"),
        Argument("spring", "-spring", "float"),
        Argument("correlation", "-corr", "float"),
        Argument("sigma", "-sigma", "float", many=True),
        Argument("remove_negative", "-remove_negative", "int"),
        Argument("jacobian", "-jacobian", "values", out=True),
        Argument("no_sulc", "-nosulc", "flag"),
        Argument("inflated", "-inflated", "flag", off="-noinflated"),
        Argument("inflated_name", "-infname", "str"),
        Argument("curv0", "-curv0", "str"),
        Argument("curv1", "-curv1", "str"),
        Argument("sulc", "-sulc", "str"),
        Argument("curv2", "-curv2", "str"),
        Argument("features", "-nsurfaces", "int"),
        Argument("original", "-O", "str"),
        Argument("canonical", "-canon", "str"),
        Argument("start", "-sreg", "str"),
        Argument("rotate", "-rotate", "float float float"),
        Argument("reverse", "-reverse", "flag"),
        Argument("trinarize", "-trinarize", "float"),
        Argument("median", "-median", "flag"),
        Argument("nonorm", "-nonorm", "flag"),
        Argument("neighbors", "-vnum", "int int"),
        Argument("nbrs", "-nbrs", "int"),
        Argument("subject", "-1", "flag"),
        Argument("subject_surface", "-surf2", "str"),
        Argument("map_scale", "-s", "float"),
        Argument("keep_label", "-keep-label", "file"),
        Argument("scales", "-multi_scale", "int"),
        Argument("keep_topology", "-topology", "flag"),
        Argument("varying_smoothness", "-vsmooth", "flag"),
        Argument("laplacian", "-lap", "float"),
        Argument("search", "-search", "flag"),
        Argument("momentum", "-m", "float"),
        Argument("adaptive", "-adaptive", "flag"),
        Argument("dt", "-dt", "float"),
        Argument("dt_inc", "-dt_inc", "float"),
        Argument("dt_dec", "-dt_dec", "float"),
        Argument("error_ratio", "-error_ratio", "float"),
        Argument("surface", None, "surface"),
        Argument("template", None, "file"),
        Argument("output", None, "surface", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisRegisterResult(ProgramResult):
    """What :func:`mris_register` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The registered sphere.
    jacobian
        How much larger every vertex's area became.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Surface | Path
    jacobian: np.ndarray | Path | None


def mris_register(
    surface: SurfaceLike,
    template: PathLike,
    output: PathLike | None = None,
    *,
    curv: bool | None = None,
    averages: int | None = None,
    steps: int | None = None,
    tol: float | None = None,
    no_rotation: bool = False,
    min_degrees: float | None = None,
    max_degrees: float | None = None,
    angles: int | None = None,
    dist: float | None = None,
    parea: float | None = None,
    nlarea: float | None = None,
    area: float | None = None,
    spring: float | None = None,
    correlation: float | None = None,
    sigma: Sequence[float] = (),
    remove_negative: int | None = None,
    jacobian: PathLike | bool = False,
    no_sulc: bool = False,
    inflated: bool | None = None,
    inflated_name: str | None = None,
    curv0: str | None = None,
    curv1: str | None = None,
    sulc: str | None = None,
    curv2: str | None = None,
    features: int | None = None,
    original: str | None = None,
    canonical: str | None = None,
    start: str | None = None,
    rotate: tuple[float, float, float] | None = None,
    reverse: bool = False,
    trinarize: float | None = None,
    median: bool = False,
    nonorm: bool = False,
    neighbors: tuple[int, int] | None = None,
    nbrs: int | None = None,
    subject: bool = False,
    subject_surface: str | None = None,
    map_scale: float | None = None,
    keep_label: PathLike | None = None,
    scales: int | None = None,
    keep_topology: bool = False,
    varying_smoothness: bool = False,
    laplacian: float | None = None,
    search: bool = False,
    momentum: float | None = None,
    adaptive: bool = False,
    dt: float | None = None,
    dt_inc: float | None = None,
    dt_dec: float | None = None,
    error_ratio: float | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisRegisterResult:
    """FreeSurfer's ``mris_register``: moves a subject's spherical surface until its folds lie on those
    of an average brain.

    The sphere is turned as a whole to where the sulcal depth fits the average one best; then its
    vertices move along it, coarsely first, so that the sulcal depth and after it the curvature of
    the smoothed white surface fit the atlas's maps at four widths of blurring, while the distances
    and areas of the cortex change as little as possible. recon-all runs it once a hemisphere on
    ``?h.sphere`` and FreeSurfer's folding atlas, which gives ``?h.sphere.reg``: the parcellations
    and every map between subjects go through it. Beside the sphere it reads the subject's
    ``?h.sulc`` and ``?h.smoothwm``.

    Parameters
    ----------
    surface
        The subject's sphere; its name says the hemisphere (``lh.sphere``), and its folder holds the
        subject's other surfaces.
    template
        The atlas: a TIFF file with a page for every map (FreeSurfer's ``?h.folding.atlas...tif``),
        or a volume with a slice for each.
    output
        The registered sphere. Without a name it comes back in memory.
    curv
        ``-curv``, ``-nocurv``. The curvature of the smoothed white surface as the second feature
        (as without it).
    averages
        ``-a``. How many times the first steps at each width are averaged over neighbours (1024).
    steps
        ``-n``. The steps at each number of averages (25); 0: the first rotation alone.
    tol
        ``-tol``. How little the error must fall for a stage to end (0.5).
    no_rotation
        ``-norot``. Without the first rotation.
    min_degrees
        ``-min_degrees``. The first rotation's smallest step in degrees (0.5).
    max_degrees
        ``-max_degrees``. The largest angle looked at, in degrees, with 0 in the middle (64).
    angles
        ``-nangles``. How many angles are looked at around the best at a time (8).
    dist
        ``-dist``. The weight of the distances (5).
    parea
        ``-parea``. The weight of the triangles' areas (0.2; 0.1 once any weight is given).
    nlarea
        ``-nlarea``. The weight of a term that pushes folded triangles apart (1).
    area
        ``-area``. The weight of the folded triangles' areas (0).
    spring
        ``-spring``. The weight of springs between neighbours (0; 0.5 for the last feature).
    correlation
        ``-corr``. The weight of the fit to the atlas (1; a twentieth of it for the last feature).
    sigma
        ``-sigma``. A width of blurring in pixels of the atlas's maps, in place of 4, 2, 1 and 0.5;
        up to ten. As many as wanted.
    remove_negative
        ``-remove_negative``. 0 leaves the triangles that stay folded (1).
    jacobian
        ``-jacobian``. How much larger every vertex's area became. ``True``: in memory.
    no_sulc
        ``-nosulc``. Without the sulcal depth and the first rotation.
    inflated
        ``-inflated``, ``-noinflated``. The curvature of the inflated surface (``?h.inflated.H``) as
        the first feature.
    inflated_name
        ``-infname``. The inflated surface's name; its curvature ``?h.<name>.H`` is the first
        feature.
    curv0
        ``-curv0``. The file of the inflated surface's curvature, without the hemisphere
        (``inflated.H``).
    curv1
        ``-curv1``. The file of the sulcal depth, without the hemisphere (``sulc``).
    sulc
        ``-sulc``. The same as ``-curv1``.
    curv2
        ``-curv2``. The file of the last feature, in place of the smoothed white surface's
        curvature.
    features
        ``-nsurfaces``. The features end before this number (3).
    original
        ``-O``. The surface whose distances, areas and curvature are used, by its name without the
        hemisphere (``smoothwm``).
    canonical
        ``-canon``. The canonical surface read, by its name without the hemisphere (``sphere``).
    start
        ``-sreg``. A surface of the same folder whose positions are the start.
    rotate
        ``-rotate``. Turns the surface first by these angles in degrees.
    reverse
        ``-reverse``. Mirrors the surface first, left to right.
    trinarize
        ``-trinarize``. Features that are files cut to -1, 0 and 1 at this size.
    median
        ``-median``. Features less their median, in place of their mean.
    nonorm
        ``-nonorm``. Features as they are.
    neighbors
        ``-vnum``. How many rings of neighbours distances are drawn from, and how many vertices of
        each.
    nbrs
        ``-nbrs``. How many rings around a vertex are in use before the registration (1).
    subject
        ``-1``. The template is another subject's sphere, whose folder holds its features, in place
        of an atlas.
    subject_surface
        ``-surf2``. With ``subject``: the other subject's surface whose curvature is the last
        feature (``smoothwm``).
    map_scale
        ``-s``. With ``subject``: the size of its maps over 256 columns (1).
    keep_label
        ``-keep-label``. A label: only its vertices are registered, the others stay where they are.
    scales
        ``-multi_scale``. So many registrations first, whose distances weigh five times less each
        time, then as many less one with distances over ten rings.
    keep_topology
        ``-topology``. Each step moves one vertex after the other and turns no triangle over.
    varying_smoothness
        ``-vsmooth``. The distances weigh less, and the fit more, where a vertex's surroundings hold
        their distances badly.
    laplacian
        ``-lap``. The weight of a term that lets neighbours move alike (0).
    search
        ``-search``. Each step's length is found by a binary search.
    momentum
        ``-m``. Steps with this momentum, each of one length.
    adaptive
        ``-adaptive``. Steps whose length grows and shrinks with the error.
    dt
        ``-dt``. The length of a step (0.9).
    dt_inc
        ``-dt_inc``. With adaptive steps: how a step grows after a good one (1).
    dt_dec
        ``-dt_dec``. With adaptive steps: how it shrinks after a bad one (1).
    error_ratio
        ``-error_ratio``. With adaptive steps: how much the error may grow before a step is taken
        back (1.1).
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
    MrisRegisterResult
        The registered sphere (``output``): the input's vertices and triangles, in the same order. A
        failure raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MrisRegisterResult, locals())
