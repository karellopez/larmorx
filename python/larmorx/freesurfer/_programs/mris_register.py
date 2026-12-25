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
from larmorx.freesurfer._engine import (
    AnnotationLike,
    Argument,
    LabelLike,
    PathLike,
    Program,
    ProgramResult,
    SurfaceLike,
    TransformLike,
)
from larmorx.freesurfer.formats import Surface

__all__ = ["MrisRegisterResult", "mris_register"]

PROGRAM = Program(
    "mris_register",
    (
        Argument("single_subject", "-1", "flag"),
        Argument("curv", "-curv", "flag", off="-nocurv"),
        Argument("inflated", "-inflated", "flag", off="-noinflated"),
        Argument("nosulc", "-nosulc", "flag"),
        Argument("norot", "-norot", "flag"),
        Argument("min_degrees", "-min_degrees", "float"),
        Argument("max_degrees", "-max_degrees", "float"),
        Argument("nangles", "-nangles", "int"),
        Argument("sigmas", "-sigma", "float", many=True),
        Argument("scales", "-multi_scale", "int"),
        Argument("averages", "-A", "int"),
        Argument("steps", "-N", "int"),
        Argument("tol", "-tol", "float"),
        Argument("corr", "-corr", "float"),
        Argument("dist", "-dist", "float"),
        Argument("area", "-area", "float"),
        Argument("parea", "-parea", "float"),
        Argument("nlarea", "-nlarea", "float"),
        Argument("spring", "-spring", "float"),
        Argument("laplacian", "-lap", "float"),
        Argument("distances", "-vnum", "float float"),
        Argument("nbrs", "-nbrs", "int"),
        Argument("map_scale", "-S", "float"),
        Argument("dt", "-dt", "float"),
        Argument("dt_inc", "-dt_inc", "float"),
        Argument("dt_dec", "-dt_dec", "float"),
        Argument("error_ratio", "-error_ratio", "float"),
        Argument("momentum", "-M", "float"),
        Argument("lm", "-lm", "flag"),
        Argument("search", "-search", "flag"),
        Argument("adaptive", "-adaptive", "flag"),
        Argument("topology", "-topology", "flag"),
        Argument("remove_negative", "-remove_negative", "int"),
        Argument("jacobian", "-jacobian", "values", out=True),
        Argument("annotation", "-annot", "annotation"),
        Argument("keep_label", "-keep-label", "label"),
        Argument("held_label", "-L", "label file str"),
        Argument("held_label_weight", "-E", "float"),
        Argument("rotate", "-rotate", "float float float"),
        Argument("rotation", "-reg", "transform"),
        Argument("reverse", "-reverse", "flag"),
        Argument("start", "-sreg", "file"),
        Argument("inflated_name", "-infname", "str"),
        Argument("sulc_name", "-sulc", "str"),
        Argument("sphere_name", "-canon", "str"),
        Argument("original", "-O", "str"),
        Argument("curv0", "-curv0", "str"),
        Argument("curv1", "-curv1", "str"),
        Argument("curv2", "-curv2", "str"),
        Argument("surf0", "-surf0", "str"),
        Argument("surf1", "-surf1", "str"),
        Argument("surf2", "-surf2", "str"),
        Argument("nsurfaces", "-nsurfaces", "int"),
        Argument("median", "-median", "flag"),
        Argument("nonorm", "-nonorm", "flag"),
        Argument("trinarize", "-trinarize", "float"),
        Argument("nonmax", "-nonmax", "flag"),
        Argument("curvature", "-C", "file"),
        Argument("overlays", "-overlay", "str int", many=True),
        Argument("distance_overlays", "-distance", "str int", many=True),
        Argument("overlay_folder", "-overlay-dir", "str"),
        Argument("overlay_weight", "-ocorr", "float"),
        Argument("frames", "-addframe", "int int float float", many=True),
        Argument("initial", "-init", "flag"),
        Argument("vsmooth", "-vsmooth", "flag"),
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
        How much larger each vertex's area became.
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
    single_subject: bool = False,
    curv: bool | None = None,
    inflated: bool | None = None,
    nosulc: bool = False,
    norot: bool = False,
    min_degrees: float | None = None,
    max_degrees: float | None = None,
    nangles: int | None = None,
    sigmas: Sequence[float] = (),
    scales: int | None = None,
    averages: int | None = None,
    steps: int | None = None,
    tol: float | None = None,
    corr: float | None = None,
    dist: float | None = None,
    area: float | None = None,
    parea: float | None = None,
    nlarea: float | None = None,
    spring: float | None = None,
    laplacian: float | None = None,
    distances: tuple[float, float] | None = None,
    nbrs: int | None = None,
    map_scale: float | None = None,
    dt: float | None = None,
    dt_inc: float | None = None,
    dt_dec: float | None = None,
    error_ratio: float | None = None,
    momentum: float | None = None,
    lm: bool = False,
    search: bool = False,
    adaptive: bool = False,
    topology: bool = False,
    remove_negative: int | None = None,
    jacobian: PathLike | bool = False,
    annotation: AnnotationLike | None = None,
    keep_label: LabelLike | None = None,
    held_label: tuple[LabelLike, PathLike, str] | None = None,
    held_label_weight: float | None = None,
    rotate: tuple[float, float, float] | None = None,
    rotation: TransformLike | None = None,
    reverse: bool = False,
    start: PathLike | None = None,
    inflated_name: str | None = None,
    sulc_name: str | None = None,
    sphere_name: str | None = None,
    original: str | None = None,
    curv0: str | None = None,
    curv1: str | None = None,
    curv2: str | None = None,
    surf0: str | None = None,
    surf1: str | None = None,
    surf2: str | None = None,
    nsurfaces: int | None = None,
    median: bool = False,
    nonorm: bool = False,
    trinarize: float | None = None,
    nonmax: bool = False,
    curvature: PathLike | None = None,
    overlays: Sequence[tuple[str, int]] = (),
    distance_overlays: Sequence[tuple[str, int]] = (),
    overlay_folder: str | None = None,
    overlay_weight: float | None = None,
    frames: Sequence[tuple[int, int, float, float]] = (),
    initial: bool = False,
    vsmooth: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisRegisterResult:
    """FreeSurfer's ``mris_register``: moves the vertices of a subject's sphere so that its folding
    lies on that of an atlas, the average of many subjects.

    The sphere is first turned as a whole to where the subject's folds meet the atlas's best; then
    the vertices move on it, from the large folds to the small ones: the inflated surface's
    curvature, the sulcal depth and the curvature of the smoothed white surface, each blurred less
    and less, held together by the distances and areas of the subject's own surface. All of these
    are read from the sphere's folder.

    recon-all runs it once a hemisphere with FreeSurfer's atlas of 40 subjects; ``?h.sphere.reg``,
    the result, is what ``mri_surf2surf`` and the labels of the cortex use.

    Parameters
    ----------
    surface
        The subject's sphere, in its folder with the other surfaces; its name says the hemisphere.
    template
        The atlas (a ``.tif`` of FreeSurfer's), or another subject's sphere with ``single_subject``.
    output
        The registered sphere. Without a name it comes back in memory.
    single_subject
        ``-1``. The template is another subject's sphere, beside its other surfaces.
    curv
        ``-curv``, ``-nocurv``. Ends with the curvature of the smoothed white surface (it does).
    inflated
        ``-inflated``, ``-noinflated``. Begins with the inflated surface's curvature, or not.
    nosulc
        ``-nosulc``. Neither turns the sphere as a whole nor uses the sulcal depth: the last surface
        alone.
    norot
        ``-norot``. Does not turn the sphere as a whole first.
    min_degrees
        ``-min_degrees``. The smallest angle of that search (0.5).
    max_degrees
        ``-max_degrees``. Its largest angle (64).
    nangles
        ``-nangles``. The angles tried on each side at every scale (8).
    sigmas
        ``-sigma``. The blurs of the maps, one after the other (4, 2, 1 and 0.5 mm). As many as
        wanted.
    scales
        ``-multi_scale``. Registers so many times, the rounds between with distances over ten rings.
    averages
        ``-A``. Over how many neighbours the movement is averaged at first (1024).
    steps
        ``-N``. The steps of each round (25); 0: only the turn as a whole.
    tol
        ``-tol``. The tolerance: how small a gain ends a round (0.5).
    corr
        ``-corr``. The weight of the folding (1).
    dist
        ``-dist``. The weight of the distances between neighbours (5).
    area
        ``-area``. The weight of the folded triangles' areas (0).
    parea
        ``-parea``. The weight of the triangles' areas (0.2; 0.1 once any weight is given).
    nlarea
        ``-nlarea``. The weight of a term that pushes folded triangles apart (1).
    spring
        ``-spring``. The weight of springs between neighbours (0).
    laplacian
        ``-lap``. The weight of a smooth movement (0).
    distances
        ``-vnum``. The distances that are compared: over so many rings of neighbours, and so many
        vertices a ring.
    nbrs
        ``-nbrs``. How many rings of neighbours the vertices next to each other are.
    map_scale
        ``-S``. With ``single_subject``: the size of the other subject's maps over 256 columns (1).
    dt
        ``-dt``. The size of a step (0.9).
    dt_inc
        ``-dt_inc``. The growth of an adaptive step (1).
    dt_dec
        ``-dt_dec``. Its cut (1).
    error_ratio
        ``-error_ratio``. The rise of the error at which it is cut (1.1).
    momentum
        ``-M``. Steps with this momentum.
    lm
        ``-lm``. Each step's length is searched for (it is).
    search
        ``-search``. Each step's length is searched for by halving.
    adaptive
        ``-adaptive``. Steps that grow while the error falls.
    topology
        ``-topology``. No step that folds a triangle.
    remove_negative
        ``-remove_negative``. Smooths away the triangles that are still folded at the end (1), or
        not (0).
    jacobian
        ``-jacobian``. How much larger each vertex's area became. ``True``: in memory.
    annotation
        ``-annot``. An annotation: its medial wall takes no part.
    keep_label
        ``-keep-label``. Only the vertices of this label take part.
    held_label
        ``-L``. A label held at its place by a classifier (its file) under this name.
    held_label_weight
        ``-E``. The weight of that label (10,000).
    rotate
        ``-rotate``. Turns the sphere first, by three angles (degrees).
    rotation
        ``-reg``. Turns the sphere first, by the rotation of a transform.
    reverse
        ``-reverse``. Mirrors the sphere first.
    start
        ``-sreg``. Starts from the positions of this sphere.
    inflated_name
        ``-infname``. The inflated surface's name in the folder (``inflated``); begins with it.
    sulc_name
        ``-sulc``. The sulcal depth's name in the folder (``sulc``).
    sphere_name
        ``-canon``. The canonical surface read, by its name without the hemisphere (``sphere``); its
        radius is used.
    original
        ``-O``. The name of the surface whose distances and areas are kept (``smoothwm``).
    curv0
        ``-curv0``. Another file of values in the place of the inflated surface's curvature.
    curv1
        ``-curv1``. Another in the place of the sulcal depth.
    curv2
        ``-curv2``. Another in the place of the white surface's curvature.
    surf0
        ``-surf0``. With ``single_subject``: the surface whose curvature is the first map of the
        other subject.
    surf1
        ``-surf1``. The same for the second map.
    surf2
        ``-surf2``. The same for the third map.
    nsurfaces
        ``-nsurfaces``. The features end before this number (3).
    median
        ``-median``. Features less their median, in place of their mean.
    nonorm
        ``-nonorm``. Leaves the values as they are.
    trinarize
        ``-trinarize``. Makes the values -1, 0 or 1, at this height.
    nonmax
        ``-nonmax``. Blurs the folding a little first (meant to keep its ridges alone: FS-1586).
    curvature
        ``-C``. Values read first; without an effect on the result.
    overlays
        ``-overlay``. Registers by this file of values, averaged so many times, instead of the
        folding. As many as wanted.
    distance_overlays
        ``-distance``. The same with a map of distances. As many as wanted.
    overlay_folder
        ``-overlay-dir``. The folder of those files beside the surfaces' (``label``).
    overlay_weight
        ``-ocorr``. The weight of the overlays after it (1).
    frames
        ``-addframe``. Registers by one more map: its number, its place in the atlas, its weight and
        the weight of its angles. As many as wanted.
    initial
        ``-init``. With several maps, registers twice.
    vsmooth
        ``-vsmooth``. Holds the vertices together where that matters most, not equally everywhere.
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
        The registered sphere (``output``), vertex for vertex the subject's, and ``jacobian``. A
        failure raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MrisRegisterResult, locals())
