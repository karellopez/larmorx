# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_euler_number.toml: edit that.
"""``lx.freesurfer.mris_euler_number``: FreeSurfer 8.2.0's ``mris_euler_number``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult, SurfaceLike

__all__ = ["MrisEulerNumberResult", "mris_euler_number"]

PROGRAM = Program(
    "mris_euler_number",
    (
        Argument("holes_file", "-O", "text", out=True),
        Argument("patch", "-P", "flag"),
        Argument("threshold", "-T", "float"),
        Argument("surface", None, "surface"),
    ),
    also=(Also("edited", "file", "{surface:file}.edit"),),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisEulerNumberResult(ProgramResult):
    """What :func:`mris_euler_number` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    holes_file
        The number of holes.
    edited
        With ``patch``: the surface without these links, a patch beside the surface's file.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    holes_file: str | Path | None
    edited: Path | None


def mris_euler_number(
    surface: SurfaceLike,
    *,
    holes_file: PathLike | bool = False,
    patch: bool = False,
    threshold: float | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisEulerNumberResult:
    """FreeSurfer's ``mris_euler_number``: counts the vertices, edges and triangles of a surface, and
    from them its holes.

    A sphere has two more vertices and triangles than edges; each hole or handle takes two away.
    recon-all runs it on the corrected surface, for its log.

    Parameters
    ----------
    surface
        The surface.
    holes_file
        ``-O``. The number of holes. ``True``: in memory.
    patch
        ``-P``. Cuts the links between vertices that are too steep first, and counts the borders of
        what is left.
    threshold
        ``-T``. How steep: the height of a link over the surface, by the square of its length along
        it (2).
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
    MrisEulerNumberResult
        What it printed (``log``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MrisEulerNumberResult, locals())
