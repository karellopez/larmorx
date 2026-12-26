# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_convert.toml: edit that.
"""``lx.freesurfer.mris_convert``: FreeSurfer 8.2.0's ``mris_convert``."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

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
    ValuesLike,
    VolumeLike,
)
from larmorx.freesurfer.formats import Surface

__all__ = ["MrisConvertResult", "mris_convert"]

PROGRAM = Program(
    "mris_convert",
    (
        Argument("overlays", "-c", "values*"),
        Argument("mergegifti", "--mergegifti", "flag"),
        Argument("annot", "--annot", "annotation"),
        Argument("ctab", "--ctab", "file"),
        Argument("da_num", "--da_num", "int"),
        Argument("no_writect", "--no-writect", "flag"),
        Argument("parcstats", "--parcstats", "file"),
        Argument("label", "--label", "label str"),
        Argument("labelstats", "--labelstats", "file"),
        Argument("functional", "-f", "volume"),
        Argument("patch", "-p", "flag"),
        Argument("patch_positions", "-o", "file"),
        Argument("normals", "-n", "flag"),
        Argument("neighbors", "-v", "flag"),
        Argument("positions", "-a", "flag"),
        Argument("combine", "--combinesurfs", "flag"),
        Argument("splitgifti", "--splitgifti", "flag"),
        Argument("giftioutdir", "--giftioutdir", "folder"),
        Argument("to_scanner", "--to-scanner", "flag"),
        Argument("to_tkr", "--to-tkr", "flag"),
        Argument("cras_add", "--cras_add", "flag"),
        Argument("cras_subtract", "--cras_subtract", "flag"),
        Argument("to_surf", "--to-surf", "file"),
        Argument("vol_geom", "--vol-geom", "volume"),
        Argument("remove_vol_geom", "--remove-vol-geom", "flag"),
        Argument("center", "--center", "flag"),
        Argument("left_right_rev", "--left-right-rev", "flag"),
        Argument("upsample", "--upsample", "int int"),
        Argument("scale", "-s", "float"),
        Argument("rescale", "-r", "flag"),
        Argument("talairach_subject", "-t", "file"),
        Argument("delete_cmds", "--delete-cmds", "flag"),
        Argument("surface", None, "surface"),
        Argument("second", None, "surface"),
        Argument("output", None, "surface", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisConvertResult(ProgramResult):
    """What :func:`mris_convert` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        What is written.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Surface | Path


def mris_convert(
    surface: SurfaceLike,
    output: PathLike | None = None,
    *,
    overlays: Sequence[ValuesLike] | None = None,
    mergegifti: bool = False,
    annot: AnnotationLike | None = None,
    ctab: PathLike | None = None,
    da_num: int | None = None,
    no_writect: bool = False,
    parcstats: PathLike | None = None,
    label: tuple[LabelLike, str] | None = None,
    labelstats: PathLike | None = None,
    functional: VolumeLike | None = None,
    patch: bool = False,
    patch_positions: PathLike | None = None,
    normals: bool = False,
    neighbors: bool = False,
    positions: bool = False,
    combine: bool = False,
    splitgifti: bool = False,
    giftioutdir: PathLike | None = None,
    to_scanner: bool = False,
    to_tkr: bool = False,
    cras_add: bool = False,
    cras_subtract: bool = False,
    to_surf: PathLike | None = None,
    vol_geom: VolumeLike | None = None,
    remove_vol_geom: bool = False,
    center: bool = False,
    left_right_rev: bool = False,
    upsample: tuple[int, int] | None = None,
    scale: float | None = None,
    rescale: bool = False,
    talairach_subject: PathLike | None = None,
    delete_cmds: bool = False,
    second: SurfaceLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisConvertResult:
    """FreeSurfer's ``mris_convert``: writes a surface in another format or coordinate space, or its
    overlays, its annotation, a label, its normals as files of their own.

    The output's name says its format: ``.gii`` is GIFTI, ``.asc`` text, a volume's name the
    vertices' positions as a volume; another name is FreeSurfer's own. What is written is the
    surface, unless an option asks for something that belongs to it.

    sMRIPrep writes every surface, thickness and curvature of recon-all as GIFTI with it.

    Parameters
    ----------
    surface
        The surface, in any format FreeSurfer reads.
    output
        What is written. Without a name it comes back in memory.
    overlays
        ``-c``. Overlays, one value a vertex: the output is these, in its own format.
    mergegifti
        ``--mergegifti``. All the overlays into one GIFTI file.
    annot
        ``--annot``. An annotation: the output is this one, in its own format.
    ctab
        ``--ctab``. That annotation's table of names and colours (GIFTI).
    da_num
        ``--da_num``. Which of a GIFTI file's data arrays is the annotation.
    no_writect
        ``--no-writect``. The annotation without its table.
    parcstats
        ``--parcstats``. A text of a region's name and a number a line: the output is each vertex's
        region's number.
    label
        ``--label``. A label and its name: the output is an annotation of that one region.
    labelstats
        ``--labelstats``. The label's values, as GIFTI.
    functional
        ``-f``. A volume of one value a vertex: the output is this one, in its own format.
    patch
        ``-p``. The input is a patch.
    patch_positions
        ``-o``. The surface the patch's positions are taken from (``orig``).
    normals
        ``-n``. The output is each vertex's normal, as text.
    neighbors
        ``-v``. The output is each vertex's neighbours, as text.
    positions
        ``-a``. The output is the positions alone, as text.
    combine
        ``--combinesurfs``. The output is the two surfaces as one.
    splitgifti
        ``--splitgifti``. Each overlay of a GIFTI file into a file of its own; statistics of one
        kind that follow one another into one, ``<file>.<kind>.gii``.
    giftioutdir
        ``--giftioutdir``. The folder for those files.
    to_scanner
        ``--to-scanner``. The positions in scanner coordinates.
    to_tkr
        ``--to-tkr``. The positions in FreeSurfer's surface coordinates.
    cras_add
        ``--cras_add``. Adds the volume's centre to the positions.
    cras_subtract
        ``--cras_subtract``. Subtracts it.
    to_surf
        ``--to-surf``. The positions of this surface instead, which has the same vertices.
    vol_geom
        ``--vol-geom``. The surface gets this volume's geometry.
    remove_vol_geom
        ``--remove-vol-geom``. The surface without a volume's geometry.
    center
        ``--center``. Moves the middle of the surface to 0.
    left_right_rev
        ``--left-right-rev``. Exchanges left and right.
    upsample
        ``--upsample``. Divides edges so many times, in this order: 0 as they are found, 1 the
        longest first, 2 the shortest, 3 those of the largest triangles, 4 of the smallest.
    scale
        ``-s``. Every position times this number.
    rescale
        ``-r``. A group's average surface at the average area of its members.
    talairach_subject
        ``-t``. Applies this subject's Talairach transform.
    delete_cmds
        ``--delete-cmds``. Leaves the commands that made the surface out of the file.
    second
        The other surface, with ``combine``.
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
    MrisConvertResult
        The surface (``output``), in memory without a name. Overlays, annotations, labels and every
        other format need a name. A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MrisConvertResult, locals())
