# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_inflate.toml: edit that.
"""``lx.freesurfer.mris_inflate``: FreeSurfer 8.2.0's ``mris_inflate``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult, SurfaceLike
from larmorx.freesurfer.formats import Surface

__all__ = ["MrisInflateResult", "mris_inflate"]

PROGRAM = Program(
    "mris_inflate",
    (
        Argument("steps", "-n", "int"),
        Argument("averages", "-a", "int"),
        Argument("target_height", "-f", "float"),
        Argument("dist", "-dist", "float"),
        Argument("spring_norm", "-spring_norm", "float"),
        Argument("spring", "-spring", "float"),
        Argument("nspring", "-nspring", "float"),
        Argument("tspring", "-tspring", "float"),
        Argument("curv", "-curv", "float"),
        Argument("angle", "-angle", "float"),
        Argument("area", "-area", "float"),
        Argument("sphere", "-sphere", "float"),
        Argument("explode", "-explode", "float"),
        Argument("dt", "-dt", "float"),
        Argument("momentum", "-m", "float"),
        Argument("lm", "-lm", "flag"),
        Argument("tol", "-tol", "float"),
        Argument("avgs", "-avgs", "int"),
        Argument("nbrs", "-nbrs", "int"),
        Argument("sulc", "-sulc", "str"),
        Argument("save_sulc", "-save-sulc", "flag", off="-no-save-sulc"),
        Argument("mm", "-mm", "flag"),
        Argument("scale", "-scale", "int"),
        Argument("lh", "-lh", "flag"),
        Argument("rh", "-rh", "flag"),
        Argument("talairach", "-T", "flag"),
        Argument("name", "-name", "str"),
        Argument("rusage", "-rusage", "file"),
        Argument("surface", None, "surface"),
        Argument("output", None, "surface", out=True, main=True),
    ),
    also=(Also("sulcal_depth", "values", "{folder}/{hemi}.{sulc|sulc}"),),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisInflateResult(ProgramResult):
    """What :func:`mris_inflate` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The inflated surface. The sulcal depth is written beside it, as ``<hemisphere>.<sulc>``.
    sulcal_depth
        The sulcal depth of each vertex; ``None`` when it is not written.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Surface | Path
    sulcal_depth: np.ndarray | Path | None


def mris_inflate(
    surface: SurfaceLike,
    output: PathLike | None = None,
    *,
    steps: int | None = None,
    averages: int | None = None,
    target_height: float | None = None,
    dist: float | None = None,
    spring_norm: float | None = None,
    spring: float | None = None,
    nspring: float | None = None,
    tspring: float | None = None,
    curv: float | None = None,
    angle: float | None = None,
    area: float | None = None,
    sphere: float | None = None,
    explode: float | None = None,
    dt: float | None = None,
    momentum: float | None = None,
    lm: bool = False,
    tol: float | None = None,
    avgs: int | None = None,
    nbrs: int | None = None,
    sulc: str | None = None,
    save_sulc: bool | None = None,
    mm: bool = False,
    scale: int | None = None,
    lh: bool = False,
    rh: bool = False,
    talairach: bool = False,
    name: str | None = None,
    rusage: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisInflateResult:
    """FreeSurfer's ``mris_inflate``: inflates a surface of the cortex: the folds open, and each vertex
    says how deep it lay in them.

    The vertices move under springs that make the surface smooth and a term that keeps the distances
    between neighbours. How far each vertex moves along the surface's normal is its sulcal depth,
    ``?h.sulc``. recon-all runs it on ``?h.smoothwm.nofix``, for the topology's correction, and on
    ``?h.smoothwm``, which gives ``?h.inflated`` and ``?h.sulc``.

    Parameters
    ----------
    surface
        The surface; its name says the hemisphere (``lh.smoothwm``).
    output
        The inflated surface. The sulcal depth is written beside it, as ``<hemisphere>.<sulc>``.
        Without a name it comes back in memory.
    steps
        ``-n``. The steps of each pass (10).
    averages
        ``-a``. How many times the first pass averages the gradient over neighbours (16); each pass
        halves it.
    target_height
        ``-f``. The height above its neighbours, relative to their distance, at which a surface
        counts as smooth and the run ends (0.015).
    dist
        ``-dist``. The weight of the distances between neighbours (0.1).
    spring_norm
        ``-spring_norm``. The weight of the springs, relative to the surface's size (1).
    spring
        ``-spring``. The weight of plain springs (0).
    nspring
        ``-nspring``. The weight of the springs' part along the normal (0).
    tspring
        ``-tspring``. The weight of the springs' part along the surface (0).
    curv
        ``-curv``. The weight of a term that makes the curvature even (0).
    angle
        ``-angle``. The weight of the triangles' angles in the reported error (0).
    area
        ``-area``. The weight of the triangles' areas in the reported error (0).
    sphere
        ``-sphere``. Inflates to a sphere with this weight.
    explode
        ``-explode``. Lets the surface tear where the stress passes this threshold.
    dt
        ``-dt``. The size of a step (0.9).
    momentum
        ``-m``. The momentum, how much of a step the next one keeps (0.9).
    lm
        ``-lm``. Each step's length is searched for instead.
    tol
        ``-tol``. The tolerance of the inflation to a sphere (0.0001).
    avgs
        ``-avgs``. How many times the vertices are averaged over their neighbours before the
        inflation (0).
    nbrs
        ``-nbrs``. How many rings of neighbours the distances are kept to (2).
    sulc
        ``-sulc``. The sulcal depth's name (``sulc``).
    save_sulc
        ``-save-sulc``, ``-no-save-sulc``. The sulcal depth is written (it is).
    mm
        ``-mm``. The sulcal depth without the subtraction of its mean.
    scale
        ``-scale``. The surface is brought back to its first area at the end (1), or not (0).
    lh
        ``-lh``. The surface is of the left hemisphere, whatever its name says.
    rh
        ``-rh``. The surface is of the right hemisphere, whatever its name says.
    talairach
        ``-T``. First moves the surface to Talairach space, where it knows its transform.
    name
        ``-name``. The name that the run's log and snapshots start with.
    rusage
        ``-rusage``. A file for what the run used of the machine.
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
    MrisInflateResult
        The inflated surface (``output``) and the sulcal depth of its vertices (``sulcal_depth``). A
        failure raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MrisInflateResult, locals())
