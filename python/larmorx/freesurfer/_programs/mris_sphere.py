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
        Argument("seed", "-seed", "int"),
        Argument("original", "-O", "str"),
        Argument("passes", "-P", "int"),
        Argument("averages", "-A", "int"),
        Argument("steps", "-N", "int"),
        Argument("inflate", "-I", "flag"),
        Argument("load_only", "-L", "flag"),
        Argument("radius", "-RADIUS", "float"),
        Argument("area_radius", "-RA", "flag"),
        Argument("dist", "-dist", "float"),
        Argument("area", "-area", "float"),
        Argument("curv", "-curv", "float"),
        Argument("spring", "-spring", "float"),
        Argument("tspring", "-tspring", "float"),
        Argument("angle", "-angle", "float"),
        Argument("nlarea", "-NLAREA", "float"),
        Argument("parea", "-PAREA", "float"),
        Argument("nldist", "-NLDIST", "float"),
        Argument("distances", "-vnum", "int int"),
        Argument("nbrs", "-nbrs", "int"),
        Argument("tol", "-tol", "float"),
        Argument("dt", "-dt", "float"),
        Argument("step_scale", "-B", "float"),
        Argument("momentum", "-M", "float"),
        Argument("lm", "-lm", "flag"),
        Argument("adaptive", "-adaptive", "flag"),
        Argument("error_ratio", "-error_ratio", "float"),
        Argument("dt_inc", "-dt_inc", "float"),
        Argument("dt_dec", "-dt_dec", "float"),
        Argument("remove_negative", "-remove_negative", "int"),
        Argument("smooth_original", "-avgs", "int"),
        Argument("rotate", "-rotate", "float float float"),
        Argument("talairach", "-talairach", "flag", off="-notal"),
        Argument("transform", "-T", "transform volume"),
        Argument("left_right_reverse", "-left-right-reverse", "flag"),
        Argument("disturb", "-D", "float"),
        Argument("scale", "-S", "float"),
        Argument("inflation_steps", "-in", "int"),
        Argument("inflation_averages", "-iavgs", "int"),
        Argument("inflation_tolerance", "-itol", "float"),
        Argument("inflation_dt", "-idt", "float"),
        Argument("inflation_sphere", "-sphere", "float"),
        Argument("inflation_spring_norm", "-spring_norm", "float"),
        Argument("inflation_spring", "-ispring", "float"),
        Argument("inflation_tspring", "-itspring", "float"),
        Argument("inflation_area", "-iarea", "float"),
        Argument("inflation_nlarea", "-inlarea", "float"),
        Argument("inflation_convexity", "-convex", "float"),
        Argument("inflation_expansion", "-expand", "float"),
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
    seed: int | None = None,
    original: str | None = None,
    passes: int | None = None,
    averages: int | None = None,
    steps: int | None = None,
    inflate: bool = False,
    load_only: bool = False,
    radius: float | None = None,
    area_radius: bool = False,
    dist: float | None = None,
    area: float | None = None,
    curv: float | None = None,
    spring: float | None = None,
    tspring: float | None = None,
    angle: float | None = None,
    nlarea: float | None = None,
    parea: float | None = None,
    nldist: float | None = None,
    distances: tuple[int, int] | None = None,
    nbrs: int | None = None,
    tol: float | None = None,
    dt: float | None = None,
    step_scale: float | None = None,
    momentum: float | None = None,
    lm: bool = False,
    adaptive: bool = False,
    error_ratio: float | None = None,
    dt_inc: float | None = None,
    dt_dec: float | None = None,
    remove_negative: int | None = None,
    smooth_original: int | None = None,
    rotate: tuple[float, float, float] | None = None,
    talairach: bool | None = None,
    transform: tuple[TransformLike, VolumeLike] | None = None,
    left_right_reverse: bool = False,
    disturb: float | None = None,
    scale: float | None = None,
    inflation_steps: int | None = None,
    inflation_averages: int | None = None,
    inflation_tolerance: float | None = None,
    inflation_dt: float | None = None,
    inflation_sphere: float | None = None,
    inflation_spring_norm: float | None = None,
    inflation_spring: float | None = None,
    inflation_tspring: float | None = None,
    inflation_area: float | None = None,
    inflation_nlarea: float | None = None,
    inflation_convexity: float | None = None,
    inflation_expansion: float | None = None,
    remove_vol_geom: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisSphereResult:
    """FreeSurfer's ``mris_sphere``: unfolds an inflated surface of the cortex onto a sphere, with as
    little change of its distances and areas as it can.

    The inflated surface is pushed onto a sphere of 100 mm; then its vertices slide on it, against
    folded triangles first and then towards the distances and areas of the original surface
    (``?h.smoothwm``), which is read from the surface's folder. The sphere is where subjects are
    compared (``mris_register``).

    recon-all runs it twice a hemisphere: quickly (``quick``) for the topology's correction, which
    gives ``?h.qsphere.nofix``, and in full, which gives ``?h.sphere``.

    Parameters
    ----------
    surface
        The inflated surface; its name says the hemisphere. In memory it has no folder, so only
        ``quick`` can use it.
    output
        The sphere. Without a name it comes back in memory.
    quick
        ``-q``. The quick form: triangles unfolded, distances left; it reads no other surface.
    seed
        ``-seed``. The seed of the random choice of the distances that are compared (recon-all:
        1234); the clock without it.
    original
        ``-O``. The original surface's name in the surface's folder (``smoothwm``).
    passes
        ``-P``. How many passes the unfolding makes (1; 3 with ``quick``).
    averages
        ``-A``. Over how many neighbours the movement is averaged at first (1024; 32 with
        ``quick``).
    steps
        ``-N``. The steps of each round (25).
    inflate
        ``-I``. Inflates the surface to a sphere first, as ``quick`` does.
    load_only
        ``-L``. Reads and prepares only, and writes nothing.
    radius
        ``-RADIUS``. The sphere's radius (100 mm).
    area_radius
        ``-RA``. The radius of the sphere that has the surface's area.
    dist
        ``-dist``. The weight of the distances between neighbours (1).
    area
        ``-area``. The weight of the triangles' areas (1).
    curv
        ``-curv``. The weight of the curvature (0).
    spring
        ``-spring``. The weight of springs between neighbours (0).
    tspring
        ``-tspring``. The weight of the springs' part along the surface (0).
    angle
        ``-angle``. The weight of the triangles' angles (0).
    nlarea
        ``-NLAREA``. The weight of the areas that counts folded triangles most (0; 1 with
        ``quick``).
    parea
        ``-PAREA``. The weight of the areas compared as a whole (0).
    nldist
        ``-NLDIST``. The weight of the distances that counts the short ones most (0).
    distances
        ``-vnum``. The distances that are compared: over so many rings of neighbours, and so many
        vertices a ring (7 and 8).
    nbrs
        ``-nbrs``. How many rings of neighbours the vertices next to each other are (2).
    tol
        ``-tol``. The tolerance: how small a gain ends a round (0.5; 0.1 with ``quick``).
    dt
        ``-dt``. The size of a step (0.05).
    step_scale
        ``-B``. Multiplies the step.
    momentum
        ``-M``. Steps with this momentum instead of the search for each step's length.
    lm
        ``-lm``. Each step's length is searched for by halving.
    adaptive
        ``-adaptive``. Steps that grow while the error falls.
    error_ratio
        ``-error_ratio``. The rise of the error at which such a step is cut (1.03).
    dt_inc
        ``-dt_inc``. The growth of such a step (1.01).
    dt_dec
        ``-dt_dec``. Its cut (0.99).
    remove_negative
        ``-remove_negative``. Smooths away the triangles that are still folded at the end (1), or
        not (0).
    smooth_original
        ``-avgs``. Smooths the original surface so many times before its distances are measured (0).
    rotate
        ``-rotate``. Turns the surface first, by three angles (degrees).
    talairach
        ``-talairach``, ``-notal``. First moves the surface to Talairach space, where it knows its
        transform.
    transform
        ``-T``. Moves the surface through a transform first, with the volume it belongs to.
    left_right_reverse
        ``-left-right-reverse``. Mirrors the surface first.
    disturb
        ``-D``. Shakes the vertices by so many mm first.
    scale
        ``-S``. A scale of the brain that the unfolding counts with (1).
    inflation_steps
        ``-in``. The steps of the inflation (1000; 300 with ``quick``).
    inflation_averages
        ``-iavgs``. Its averages (0).
    inflation_tolerance
        ``-itol``. Its tolerance (1).
    inflation_dt
        ``-idt``. Its step (0.9).
    inflation_sphere
        ``-sphere``. The inflation's weight of the pull towards the sphere (0.025).
    inflation_spring_norm
        ``-spring_norm``. Its weight of the springs, relative to the surface's size (1).
    inflation_spring
        ``-ispring``. Its weight of plain springs (0).
    inflation_tspring
        ``-itspring``. Its weight of the springs' part along the surface (0).
    inflation_area
        ``-iarea``. Its weight of the triangles' areas (0).
    inflation_nlarea
        ``-inlarea``. The same, folded triangles most (0).
    inflation_convexity
        ``-convex``. Its weight of a push outwards where the surface is hollow (1).
    inflation_expansion
        ``-expand``. Its weight of a push outwards everywhere (0).
    remove_vol_geom
        ``-remove-vol-geom``. Writes the sphere without the geometry of its volume.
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
        The sphere (``output``), vertex for vertex the surface's. A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MrisSphereResult, locals())
