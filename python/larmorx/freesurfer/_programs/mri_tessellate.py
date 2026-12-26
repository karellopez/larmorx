# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_tessellate.toml: edit that.
"""``lx.freesurfer.mri_tessellate``: FreeSurfer 8.2.0's ``mri_tessellate``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, VolumeLike
from larmorx.freesurfer.formats import Surface

__all__ = ["MriTessellateResult", "mri_tessellate"]

PROGRAM = Program(
    "mri_tessellate",
    (
        Argument("all_values", "-A", "flag"),
        Argument("hippocampus", "-H", "flag"),
        Argument("scanner_coordinates", "-N", "flag"),
        Argument("new", "-new", "flag", off="-no-new"),
        Argument("max_vertices", "-maxv", "int"),
        Argument("image", None, "volume"),
        Argument("value", None, "int"),
        Argument("output", None, "surface", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriTessellateResult(ProgramResult):
    """What :func:`mri_tessellate` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The surface.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Surface | Path


def mri_tessellate(
    image: VolumeLike,
    value: int,
    output: PathLike | None = None,
    *,
    all_values: bool = False,
    hippocampus: bool = False,
    scanner_coordinates: bool = False,
    new: bool | None = None,
    max_vertices: int | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriTessellateResult:
    """FreeSurfer's ``mri_tessellate``: makes a surface of triangles that follows the sides of a
    volume's voxels of one value.

    recon-all makes the first surface of each hemisphere with it, around the filled white matter
    (``?h.orig.nofix``), which is then smoothed, unfolded and corrected.

    Parameters
    ----------
    image
        The volume.
    value
        The value of the voxels the surface goes around (recon-all: 255 for the left hemisphere, 127
        for the right one).
    output
        The surface. Without a name it comes back in memory.
    all_values
        ``-A``. Goes around the voxels of every value, wherever it changes.
    hippocampus
        ``-H``. The same for the hippocampus's values, in scanner coordinates.
    scanner_coordinates
        ``-N``. Writes the surface in scanner coordinates.
    new
        ``-new``, ``-no-new``. Another way of FreeSurfer's to make the surface, which numbers its
        vertices otherwise.
    max_vertices
        ``-maxv``. The most vertices it may have.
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
    MriTessellateResult
        The surface (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MriTessellateResult, locals())
