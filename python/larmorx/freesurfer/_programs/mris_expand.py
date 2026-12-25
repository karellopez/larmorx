# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_expand.toml: edit that.
"""``lx.freesurfer.mris_expand``: FreeSurfer 8.2.0's ``mris_expand``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import (
    Argument,
    LabelLike,
    OverlayLike,
    PathLike,
    Program,
    ProgramResult,
    SurfaceLike,
    VolumeLike,
)
from larmorx.freesurfer.formats import Surface

__all__ = ["MrisExpandResult", "mris_expand"]

PROGRAM = Program(
    "mris_expand",
    (
        Argument("thickness", "-thickness", "flag"),
        Argument("parts", "-tmap", "overlay"),
        Argument("thickness_name", "-thickness_name", "str"),
        Argument("pial_name", "-pial", "str"),
        Argument("label", "-label", "label"),
        Argument("intensity", "-intensity", "float volume"),
        Argument("averages", "-navgs", "int int"),
        Argument("stages", "-N", "int"),
        Argument("smoothing", "-A", "int"),
        Argument("dt", "-T", "float"),
        Argument("nbrs", "-nbrs", "int"),
        Argument("original", "-O", "str"),
        Argument("spring", "-S", "float"),
        Argument("location", "-location", "float"),
        Argument("nspring", "-nspring", "float"),
        Argument("tspring", "-tspring", "float"),
        Argument("spring_norm", "-spring_norm", "float"),
        Argument("curv", "-curv", "float"),
        Argument("angle", "-angle", "float"),
        Argument("convex", "-convex", "float"),
        Argument("norm", "-norm", "float"),
        Argument("max_spring", "-max_spring", "float"),
        Argument("surface", None, "surface"),
        Argument("distance", None, "float"),
        Argument("output", None, "surface", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisExpandResult(ProgramResult):
    """What :func:`mris_expand` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The moved surface.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Surface | Path


def mris_expand(
    surface: SurfaceLike,
    distance: float,
    output: PathLike | None = None,
    *,
    thickness: bool = False,
    parts: OverlayLike | None = None,
    thickness_name: str | None = None,
    pial_name: str | None = None,
    label: LabelLike | None = None,
    intensity: tuple[float, VolumeLike] | None = None,
    averages: tuple[int, int] | None = None,
    stages: int | None = None,
    smoothing: int | None = None,
    dt: float | None = None,
    nbrs: int | None = None,
    original: str | None = None,
    spring: float | None = None,
    location: float | None = None,
    nspring: float | None = None,
    tspring: float | None = None,
    spring_norm: float | None = None,
    curv: float | None = None,
    angle: float | None = None,
    convex: float | None = None,
    norm: float | None = None,
    max_spring: float | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisExpandResult:
    """FreeSurfer's ``mris_expand``: moves a surface outwards by a distance, or by a part of the
    cortex's thickness, without letting it pass through itself.

    sMRIPrep, and so fMRIPrep, makes the surface in the middle of the cortex with it: half the
    thickness from the white one. The thickness, the outer surface and the sphere are read from the
    surface's folder.

    Parameters
    ----------
    surface
        The surface; for ``thickness`` a file in the subject's folder.
    distance
        How far: mm, or with ``thickness`` a part of the cortex's thickness.
    output
        The moved surface. Without a name it comes back in memory.
    thickness
        ``-thickness``. The distance is a part of the cortex's thickness.
    parts
        ``-tmap``. Another part for each vertex.
    thickness_name
        ``-thickness_name``. The thickness's name in the surface's folder (``thickness``).
    pial_name
        ``-pial``. The outer surface's name in the surface's folder (``pial``).
    label
        ``-label``. Only the vertices of this label move.
    intensity
        ``-intensity``. A vertex stops where this volume falls to the number.
    averages
        ``-navgs``. Over how many neighbours the movement is averaged at first and at the end (16
        and 0).
    stages
        ``-N``. Goes in so many stages (1).
    smoothing
        ``-A``. Smooths the surface so many times after each (0).
    dt
        ``-T``. The size of a step (0.25).
    nbrs
        ``-nbrs``. How many rings of neighbours the curvature and the distances are measured on (2).
    original
        ``-O``. The surface whose areas and angles are kept, by its name.
    spring
        ``-S``. The weight of springs between neighbours (0.05).
    location
        ``-location``. The weight of the pull to where the vertex should go (1).
    nspring
        ``-nspring``. The weight of the springs' part along the normal (0).
    tspring
        ``-tspring``. The weight of their part along the surface (0).
    spring_norm
        ``-spring_norm``. The weight of springs relative to the surface's size (0).
    curv
        ``-curv``. The weight of a smooth curvature (0).
    angle
        ``-angle``. The weight of the triangles' angles (0).
    convex
        ``-convex``. The weight of a push outwards where the surface is hollow (0).
    norm
        ``-norm``. The weight of even normals (0).
    max_spring
        ``-max_spring``. The weight of the longest springs (0).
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
    MrisExpandResult
        The moved surface (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MrisExpandResult, locals())
