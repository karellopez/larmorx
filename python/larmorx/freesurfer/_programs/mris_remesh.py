# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_remesh.toml: edit that.
"""``lx.freesurfer.mris_remesh``: FreeSurfer 8.2.0's ``mris_remesh``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, SurfaceLike
from larmorx.freesurfer.formats import Surface

__all__ = ["MrisRemeshResult", "mris_remesh"]

PROGRAM = Program(
    "mris_remesh",
    (
        Argument("surface", "--input", "surface", main=True),
        Argument("output", "--output", "surface", out=True, main=True),
        Argument("remesh", "--remesh", "flag"),
        Argument("nvert", "--nvert", "int"),
        Argument("edge_len", "--edge-len", "float"),
        Argument("desired_face_area", "--desired-face-area", "float"),
        Argument("iters", "--iters", "int"),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisRemeshResult(ProgramResult):
    """What :func:`mris_remesh` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The surface with its new triangles.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Surface | Path


def mris_remesh(
    surface: SurfaceLike,
    output: PathLike | None = None,
    *,
    remesh: bool = False,
    nvert: int | None = None,
    edge_len: float | None = None,
    desired_face_area: float | None = None,
    iters: int | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisRemeshResult:
    """FreeSurfer's ``mris_remesh``: makes the triangles of a surface even in size, or fewer or more of
    them, without changing its shape.

    Long edges are cut, short ones closed, neighbours exchanged and the vertices moved along the
    surface, a few times over. One of ``remesh``, ``nvert``, ``edge_len`` and ``desired_face_area``
    says what is wanted.

    recon-all runs it once a hemisphere after the topology's correction: ``?h.orig`` from
    ``?h.orig.premesh``.

    Parameters
    ----------
    surface
        ``--input``. The surface.
    output
        ``--output``. The surface with its new triangles. Without a name it comes back in memory.
    remesh
        ``--remesh``. Edges of about the mean length it has.
    nvert
        ``--nvert``. About so many vertices.
    edge_len
        ``--edge-len``. Edges of about this length (mm).
    desired_face_area
        ``--desired-face-area``. Triangles of about this area (square mm).
    iters
        ``--iters``. How many times over (5; recon-all: 3).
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
    MrisRemeshResult
        The surface (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MrisRemeshResult, locals())
