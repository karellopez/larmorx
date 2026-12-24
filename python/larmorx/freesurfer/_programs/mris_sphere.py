# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_sphere.toml: edit that.
"""``lx.freesurfer.mris_sphere``: FreeSurfer 8.2.0's ``mris_sphere``."""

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
    SurfaceLike,
    TransformLike,
    VolumeLike,
)
from larmorx.freesurfer.formats import Surface

__all__ = ["MrisSphereResult", "mris_sphere"]

PROGRAM = Program(
    "mris_sphere",
    (
        Argument("quick", "-q", "flag"),
        Argument("max_passes", "-p", "int"),
        Argument("averages", "-a", "int"),
        Argument("steps", "-n", "int"),
        Argument("tol", "-tol", "float"),
        Argument("seed", "-seed", "int"),
        Argument("original", "-O", "str"),
        Argument("neighbors", "-vnum", "int int"),
        Argument("nbrs", "-nbrs", "int"),
        Argument("remove_negative", "-remove_negative", "int"),
        Argument("dist", "-dist", "float"),
        Argument("area", "-area", "float"),
        Argument("nlarea", "-NLAREA", "float"),
        Argument("parea", "-PAREA", "float"),
        Argument("nldist", "-NLDIST", "float"),
        Argument("angle", "-angle", "float"),
        Argument("curv", "-curv", "float"),
        Argument("spring", "-spring", "float"),
        Argument("tspring", "-tspring", "float"),
        Argument("radius", "-RADIUS", "float"),
        Argument("area_radius", "-RA", "flag"),
        Argument("lm", "-lm", "flag"),
        Argument("momentum", "-m", "float"),
        Argument("adaptive", "-adaptive", "flag"),
        Argument("dt", "-dt", "float"),
        Argument("shortest_step", "-B", "float"),
        Argument("error_ratio", "-error_ratio", "float"),
        Argument("dt_inc", "-dt_inc", "float"),
        Argument("dt_dec", "-dt_dec", "float"),
        Argument("inflate", "-i", "flag"),
        Argument("inflation_steps", "-in", "int"),
        Argument("inflation_averages", "-iavgs", "int"),
        Argument("inflation_dt", "-idt", "float"),
        Argument("inflation_tol", "-itol", "float"),
        Argument("inflation_area", "-iarea", "float"),
        Argument("inflation_nlarea", "-inlarea", "float"),
        Argument("inflation_spring", "-ispring", "float"),
        Argument("inflation_tspring", "-itspring", "float"),
        Argument("spring_norm", "-spring_norm", "float"),
        Argument("convex", "-convex", "float"),
        Argument("sphere", "-sphere", "float"),
        Argument("expand", "-expand", "float"),
        Argument("avgs", "-avgs", "int"),
        Argument("rotate", "-rotate", "float float float"),
        Argument("transform", "-T", "transform volume"),
        Argument("talairach", "-talairach", "flag", off="-notal"),
        Argument("left_right_reverse", "-left-right-reverse", "flag"),
        Argument("disturb", "-D", "float"),
        Argument("remove_vol_geom", "-remove-vol-geom", "flag"),
        Argument("surface", None, "surface"),
        Argument("output", None, "surface", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisSphereResult(ProgramResult):
    """What :func:`mris_sphere` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The sphere.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Surface | Path


def mris_sphere(
    surface: SurfaceLike,
    output: PathLike | None = None,
    *,
    quick: bool = False,
    max_passes: int | None = None,
    averages: int | None = None,
    steps: int | None = None,
    tol: float | None = None,
    seed: int | None = None,
    original: str | None = None,
    neighbors: tuple[int, int] | None = None,
    nbrs: int | None = None,
    remove_negative: int | None = None,
    dist: float | None = None,
    area: float | None = None,
    nlarea: float | None = None,
    parea: float | None = None,
    nldist: float | None = None,
    angle: float | None = None,
    curv: float | None = None,
    spring: float | None = None,
    tspring: float | None = None,
    radius: float | None = None,
    area_radius: bool = False,
    lm: bool = False,
    momentum: float | None = None,
    adaptive: bool = False,
    dt: float | None = None,
    shortest_step: float | None = None,
    error_ratio: float | None = None,
    dt_inc: float | None = None,
    dt_dec: float | None = None,
    inflate: bool = False,
    inflation_steps: int | None = None,
    inflation_averages: int | None = None,
    inflation_dt: float | None = None,
    inflation_tol: float | None = None,
    inflation_area: float | None = None,
    inflation_nlarea: float | None = None,
    inflation_spring: float | None = None,
    inflation_tspring: float | None = None,
    spring_norm: float | None = None,
    convex: float | None = None,
    sphere: float | None = None,
    expand: float | None = None,
    avgs: int | None = None,
    rotate: tuple[float, float, float] | None = None,
    transform: tuple[TransformLike, VolumeLike] | None = None,
    talairach: bool | None = None,
    left_right_reverse: bool = False,
    disturb: float | None = None,
    remove_vol_geom: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisSphereResult:
    """FreeSurfer's ``mris_sphere``: spreads a closed surface of the cortex over a sphere, and keeps
    the distances along it as well as a sphere allows.

    An inflated surface goes onto a sphere of radius 100 mm and unfolds there: a term for the
    distances to some of each vertex's neighbours and one for the triangles' areas move the
    vertices, coarsely first, and the last folds are smoothed out. recon-all runs it twice a
    hemisphere: quickly (``quick=True, max_passes=6, averages=128, seed=1234``) on
    ``?h.inflated.nofix``, where the places that stay folded show the holes of the surface that
    ``mris_fix_topology`` repairs; and in full (``seed=1234``) on ``?h.inflated``, which gives
    ``?h.sphere``, the start of the registration to the average brain. The full call also reads the
    surface before its inflation, ``?h.smoothwm``, beside the input.

    Parameters
    ----------
    surface
        The inflated surface; its name says the hemisphere (``lh.inflated``).
    output
        The sphere. Without a name it comes back in memory.
    quick
        ``-q``. The quick form: the surface is inflated to a sphere first, only folded triangles are
        pushed apart, and folds may stay.
    max_passes
        ``-p``. How many times the unfolding is repeated at most (1; 3 in the quick form, on which
        it has no effect).
    averages
        ``-a``. How many times the first steps are averaged over neighbours (1024; 32 in the quick
        form).
    steps
        ``-n``. The steps at each number of averages (25).
    tol
        ``-tol``. How little the error must fall for a stage to end (0.5; 0.1 in the quick form).
    seed
        ``-seed``. The seed that draws the neighbours; without it, another sphere at every run.
    original
        ``-O``. The surface whose distances and areas are kept, by its name without the hemisphere
        (``smoothwm``).
    neighbors
        ``-vnum``. How many rings of neighbours the distances are drawn from, and how many vertices
        of each (7 and 8).
    nbrs
        ``-nbrs``. How many rings around a vertex are taken whole (2; 1 in the quick form).
    remove_negative
        ``-remove_negative``. 0 leaves the triangles that stay folded (1; 0 in the quick form).
    dist
        ``-dist``. The weight of the distances (1; 0 in the quick form).
    area
        ``-area``. The weight of the triangles' areas (1; 0 in the quick form).
    nlarea
        ``-NLAREA``. The weight of a term that pushes folded triangles apart (0; 1 in the quick
        form).
    parea
        ``-PAREA``. The weight of the areas' part along the sphere (0).
    nldist
        ``-NLDIST``. The weight of a term for distances that became too short or too long (0).
    angle
        ``-angle``. The weight of the triangles' angles (0).
    curv
        ``-curv``. The weight of a term that makes the curvature even (0).
    spring
        ``-spring``. The weight of springs between neighbours (0).
    tspring
        ``-tspring``. The weight of the springs' part along the surface (0).
    radius
        ``-RADIUS``. The sphere's radius in mm (100).
    area_radius
        ``-RA``. The radius of the sphere that has the surface's own area.
    lm
        ``-lm``. Each step's length is found by a binary search.
    momentum
        ``-m``. Steps with this momentum, each of one length.
    adaptive
        ``-adaptive``. Steps whose length grows and shrinks with the error.
    dt
        ``-dt``. The length of a step (0.05).
    shortest_step
        ``-B``. With adaptive steps: the shortest step, as a part of ``-dt`` (1).
    error_ratio
        ``-error_ratio``. With adaptive steps: how much the error may grow before a step is taken
        back (1.03).
    dt_inc
        ``-dt_inc``. With adaptive steps: how a step grows after a good one (1.01).
    dt_dec
        ``-dt_dec``. With adaptive steps: how it shrinks after a bad one (0.99).
    inflate
        ``-i``. The surface is inflated to a sphere first, as in the quick form.
    inflation_steps
        ``-in``. The inflation's steps (1000; 300 in the quick form).
    inflation_averages
        ``-iavgs``. The inflation's averages (0).
    inflation_dt
        ``-idt``. The length of the inflation's steps (0.9).
    inflation_tol
        ``-itol``. The inflation's tolerance (1).
    inflation_area
        ``-iarea``. The inflation's weight of the areas (0).
    inflation_nlarea
        ``-inlarea``. The inflation's weight of the folded triangles (0).
    inflation_spring
        ``-ispring``. The inflation's weight of the springs (0).
    inflation_tspring
        ``-itspring``. The inflation's weight of the springs along the surface (0).
    spring_norm
        ``-spring_norm``. The inflation's weight of springs relative to the surface's size (1).
    convex
        ``-convex``. The inflation's weight of a term that pushes hollows out (1).
    sphere
        ``-sphere``. The inflation's weight of the pull to a sphere (0.025).
    expand
        ``-expand``. The inflation's weight of an outward push.
    avgs
        ``-avgs``. How many times the original surface is smoothed before it is measured (0).
    rotate
        ``-rotate``. Turns the surface first by these angles in degrees.
    transform
        ``-T``. Moves the surface first by a transform, whose space the volume gives.
    talairach
        ``-talairach``, ``-notal``. Moves the surface first to Talairach space, where it knows its
        transform.
    left_right_reverse
        ``-left-right-reverse``. Mirrors the surface first, left to right.
    disturb
        ``-D``. Moves every vertex by chance first, by up to this many mm.
    remove_vol_geom
        ``-remove-vol-geom``. The sphere without the geometry of the volume the surface comes from.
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
    MrisSphereResult
        The sphere (``output``): the input's vertices and triangles, in the same order. A failure
        raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MrisSphereResult, locals())
