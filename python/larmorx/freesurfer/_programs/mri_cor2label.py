# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_cor2label.toml: edit that.
"""``lx.freesurfer.mri_cor2label``: FreeSurfer 8.2.0's ``mri_cor2label``."""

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
    VolumeLike,
)
from larmorx.freesurfer.formats import Label

__all__ = ["MriCor2labelResult", "mri_cor2label"]

PROGRAM = Program(
    "mri_cor2label",
    (
        Argument("values", "--i", "volume", main=True),
        Argument("output", "--l", "label", out=True, main=True),
        Argument("id", "--id", "int"),
        Argument("thresh", "--thresh", "float"),
        Argument("stat", "--stat", "flag"),
        Argument("surface", "--surf-path", "surface"),
        Argument("opt", "--opt", "float float volume"),
        Argument("remove_holes_islands", "--remove-holes-islands", "flag"),
        Argument("dilate", "--dilate", "int"),
        Argument("erode", "--erode", "int"),
        Argument("ring", "--ring", "int"),
        Argument("volume", "--v", "text", out=True),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriCor2labelResult(ProgramResult):
    """What :func:`mri_cor2label` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The label.
    volume
        The number of points and their volume (cubic mm).
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Label | Path
    volume: str | Path | None


def mri_cor2label(
    values: VolumeLike,
    output: PathLike | None = None,
    *,
    id: int | None = None,
    thresh: float | None = None,
    stat: bool = False,
    surface: SurfaceLike | None = None,
    opt: tuple[float, float, VolumeLike] | None = None,
    remove_holes_islands: bool = False,
    dilate: int | None = None,
    erode: int | None = None,
    ring: int | None = None,
    volume: PathLike | bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriCor2labelResult:
    """FreeSurfer's ``mri_cor2label``: makes a label from the voxels of a volume, or the vertices of an
    overlay, that have a value.

    Name the surface with ``surface`` when the values are one a vertex. recon-all runs it inside
    ``label-cortex``.

    Parameters
    ----------
    values
        ``--i``. The values: a volume, or a file of one a vertex.
    output
        ``--l``. The label. Without a name it comes back in memory.
    id
        ``--id``. The value looked for.
    thresh
        ``--thresh``. Every value from this one up instead.
    stat
        ``--stat``. Every value but 0, which the label's points keep.
    surface
        ``--surf-path``. The surface the values belong to.
    opt
        ``--opt``. Looks for the threshold itself, in such steps, at which the voxels above it sum
        up in the volume to the first number.
    remove_holes_islands
        ``--remove-holes-islands``. Keeps the largest patch alone and closes its holes, on a
        surface.
    dilate
        ``--dilate``. Makes the label larger by so many rings of neighbours, on a surface.
    erode
        ``--erode``. Makes it smaller.
    ring
        ``--ring``. Keeps the ring of so many neighbours around it alone.
    volume
        ``--v``. The number of points and their volume (cubic mm). ``True``: in memory.
    subjects_dir
        The folder of the subjects; this process's ``SUBJECTS_DIR`` without it.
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
    MriCor2labelResult
        The label (``output``). A failure raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriCor2labelResult, locals())
