# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_anatomical_stats.toml: edit that.
"""``lx.freesurfer.mris_anatomical_stats``: FreeSurfer 8.2.0's ``mris_anatomical_stats``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
from typing import Literal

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
)
from larmorx.freesurfer.formats import StatsTable

__all__ = ["MrisAnatomicalStatsResult", "mris_anatomical_stats"]

PROGRAM = Program(
    "mris_anatomical_stats",
    (
        Argument("table", "-f", "stats", out=True, main=True),
        Argument("annotation", "-a", "annotation"),
        Argument("label", "-l", "label"),
        Argument("cortex", "-cortex", "label"),
        Argument("color_table", "-c", "text", out=True),
        Argument("th3", "-th3", "flag", off="-no-th3"),
        Argument("noglobal", "-noglobal", "flag"),
        Argument("nsmooth", "-nsmooth", "int"),
        Argument("thickness", "-t", "str"),
        Argument("thickness_range", "-i", "float float"),
        Argument("white", "-white", "str"),
        Argument("pial", "-pial", "str"),
        Argument("tabular", "-b", "flag"),
        Argument("log", "-log", "file"),
        Argument("noheader", "-noheader", "flag"),
        Argument("crosscheck", "-crosscheck", "flag"),
        Argument("mgz", "-mgz", "flag", off="-COR"),
        Argument("volume", "-m", "str"),
        Argument("histograms", "-h", "file"),
        Argument("subject", None, "str"),
        Argument("hemisphere", None, "str", choices=("lh", "rh")),
        Argument("surface", None, "str"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisAnatomicalStatsResult(ProgramResult):
    """What :func:`mris_anatomical_stats` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    table
        The table.
    color_table
        The annotation's names and colours, as a table.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    table: StatsTable | Path
    color_table: str | Path | None


def mris_anatomical_stats(
    subject: str,
    hemisphere: Literal["lh", "rh"],
    table: PathLike | None = None,
    *,
    annotation: AnnotationLike | None = None,
    label: LabelLike | None = None,
    cortex: LabelLike | None = None,
    color_table: PathLike | bool = False,
    th3: bool | None = None,
    noglobal: bool = False,
    nsmooth: int | None = None,
    thickness: str | None = None,
    thickness_range: tuple[float, float] | None = None,
    white: str | None = None,
    pial: str | None = None,
    tabular: bool = False,
    log: PathLike | None = None,
    noheader: bool = False,
    crosscheck: bool = False,
    mgz: bool | None = None,
    volume: str | None = None,
    histograms: PathLike | None = None,
    surface: str | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisAnatomicalStatsResult:
    """FreeSurfer's ``mris_anatomical_stats``: measures the cortex of a hemisphere, region by region:
    vertices, area, gray-matter volume, thickness, curvatures.

    It reads a subject's folder of recon-all: the surfaces (``white``, ``pial``), the thickness and
    an annotation that says which region each vertex belongs to. recon-all's ``?h.aparc.stats``,
    ``?h.aparc.a2009s.stats`` and their like are its tables.

    Parameters
    ----------
    subject
        The subject's name in the folder of the subjects.
    hemisphere
        The hemisphere.
    table
        ``-f``. The table. Without a name it comes back in memory.
    annotation
        ``-a``. The annotation whose regions are measured; the whole hemisphere without it.
    label
        ``-l``. A label, by its name in the subject's folder or as a file, measured alone.
    cortex
        ``-cortex``. The label of the cortex: its vertices, area and mean thickness go into the
        table's head.
    color_table
        ``-c``. The annotation's names and colours, as a table. ``True``: in memory.
    th3
        ``-th3``, ``-no-th3``. The gray-matter volume between the surfaces, vertex by vertex (it
        is); else the area times the thickness.
    noglobal
        ``-noglobal``. No measures of the whole brain in the table's head (they need the volumes of
        the subject).
    nsmooth
        ``-nsmooth``. Averages the thickness over neighbours so many times first (0).
    thickness
        ``-t``. The thickness, by its name in the subject's folder (``thickness``).
    thickness_range
        ``-i``. Only vertices with a thickness in this range count (0 to 20 mm).
    white
        ``-white``. The name of the inner surface (``white``).
    pial
        ``-pial``. The name of the outer surface (``pial``).
    tabular
        ``-b``. The printed lines as a table, a region a line.
    log
        ``-log``. A text file that the printed measures are added to.
    noheader
        ``-noheader``. No head in that text file.
    crosscheck
        ``-crosscheck``. Compares the regions' sum of vertices and area with the cortex's, and
        prints both.
    mgz
        ``-mgz``, ``-COR``. The volumes' names end in ``.mgz`` (they do).
    volume
        ``-m``. The volume of ``histograms``, by its name in the subject's folder (``T1``).
    histograms
        ``-h``. Reads that volume and makes this file, which stays empty, as FreeSurfer's.
    surface
        The surface that is measured, by its name in the subject's folder (``white``).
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
    MrisAnatomicalStatsResult
        The table (``table``: its columns, and the brain's measures of its head). A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MrisAnatomicalStatsResult, locals())
