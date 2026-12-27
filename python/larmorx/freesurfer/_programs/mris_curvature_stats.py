# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_curvature_stats.toml: edit that.
"""``lx.freesurfer.mris_curvature_stats``: FreeSurfer 8.2.0's ``mris_curvature_stats``."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Literal

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, LabelLike, PathLike, Program, ProgramResult

__all__ = ["MrisCurvatureStatsResult", "mris_curvature_stats"]

PROGRAM = Program(
    "mris_curvature_stats",
    (
        Argument("table", "-o", "text", out=True, main=True),
        Argument("surface", "-F", "str"),
        Argument("own", "-G", "flag"),
        Argument("discrete", "--discrete", "flag", off="--continuous"),
        Argument("signed_principals", "--signedPrincipals", "flag"),
        Argument("shape_index", "--shapeIndex", "flag"),
        Argument("label", "-l", "label"),
        Argument("extremes", "-m", "flag"),
        Argument("averages", "-a", "int"),
        Argument("scale", "-c", "float"),
        Argument("low", "-d", "float"),
        Argument("high", "-e", "float"),
        Argument("normalize", "-n", "flag"),
        Argument("zero_vertex", "-z", "int"),
        Argument("post_scale", "--postScale", "float"),
        Argument("below", "--lowPassFilter", "float"),
        Argument("from_size", "--highPassFilter", "float"),
        Argument("gaussian_below", "--lowPassFilterGaussian", "float"),
        Argument("gaussian_from", "--highPassFilterGaussian", "float"),
        Argument("filter_label", "--filterLabel", "file"),
        Argument("regional_percentages", "--regionalPercentages", "flag"),
        Argument("over_area", "--vertexAreaNormalize", "flag"),
        Argument("times_area", "--vertexAreaWeigh", "flag"),
        Argument("over_area_share", "--vertexAreaNormalizeFrac", "flag"),
        Argument("times_area_share", "--vertexAreaWeighFrac", "flag"),
        Argument("write_curvatures", "--writeCurvatureFiles", "flag"),
        Argument("bins", "-h", "int"),
        Argument("bins_in_shares", "-p", "int"),
        Argument("bin_size", "-b", "float"),
        Argument("bins_from", "-i", "float"),
        Argument("bins_to", "-j", "float"),
        Argument("max_ulps", "-q", "int"),
        Argument("subject", None, "str"),
        Argument("hemisphere", None, "str", choices=("lh", "rh")),
        Argument("curvatures", None, "str", many=True),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisCurvatureStatsResult(ProgramResult):
    """What :func:`mris_curvature_stats` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    table
        The table: added to the end of a file that is there; the curvatures' files are written too
        (``write_curvatures``).
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    table: str | Path


def mris_curvature_stats(
    subject: str,
    hemisphere: Literal["lh", "rh"],
    table: PathLike | None = None,
    *,
    surface: str | None = None,
    own: bool = False,
    discrete: bool | None = None,
    signed_principals: bool = False,
    shape_index: bool = False,
    label: LabelLike | None = None,
    extremes: bool = False,
    averages: int | None = None,
    scale: float | None = None,
    low: float | None = None,
    high: float | None = None,
    normalize: bool = False,
    zero_vertex: int | None = None,
    post_scale: float | None = None,
    below: float | None = None,
    from_size: float | None = None,
    gaussian_below: float | None = None,
    gaussian_from: float | None = None,
    filter_label: PathLike | None = None,
    regional_percentages: bool = False,
    over_area: bool = False,
    times_area: bool = False,
    over_area_share: bool = False,
    times_area_share: bool = False,
    write_curvatures: bool = False,
    bins: int | None = None,
    bins_in_shares: int | None = None,
    bin_size: float | None = None,
    bins_from: float | None = None,
    bins_to: float | None = None,
    max_ulps: int | None = None,
    curvatures: Sequence[str] = (),
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisCurvatureStatsResult:
    """FreeSurfer's ``mris_curvature_stats``: measures how a whole surface bends: the mean, the
    extremes and the integrals of curvature files and of the surface's own curvatures.

    The surface's own curvatures are those of the polyhedron it is, or of a curved sheet fitted
    around each vertex: the Gaussian and the mean curvature, the two principal ones and what is made
    of them (sharpness, curvedness, bending energy, folding and shape index). recon-all runs it once
    a hemisphere (``?h.curv.stats``).

    Parameters
    ----------
    subject
        The subject's name in the folder of the subjects.
    hemisphere
        The hemisphere.
    table
        ``-o``. The table: added to the end of a file that is there; the curvatures' files are
        written too (``write_curvatures``). Without a name it comes back in memory.
    surface
        ``-F``. The surface, by its name in the subject's folder (``smoothwm``).
    own
        ``-G``. The surface's own curvatures.
    discrete
        ``--discrete``, ``--continuous``. Those of the polyhedron (they are); else of a curved sheet
        fitted around each vertex.
    signed_principals
        ``--signedPrincipals``. The first principal curvature is the greater one, not the one of
        greater size.
    shape_index
        ``--shapeIndex``. The shape index too.
    label
        ``-l``. Only the vertices of this label.
    extremes
        ``-m``. The smallest and the largest value, and where.
    averages
        ``-a``. Averages a file's values over neighbours so many times (0).
    scale
        ``-c``. Multiplies a file's distances from its mean.
    low
        ``-d``. With ``high``: a file's values are stretched to this range.
    high
        ``-e``. The other end of that range.
    normalize
        ``-n``. A file's values less their mean, over their deviation.
    zero_vertex
        ``-z``. This vertex counts as 0.
    post_scale
        ``--postScale``. Multiplies the integrals' means.
    below
        ``--lowPassFilter``. Only values smaller than this, whatever their sign.
    from_size
        ``--highPassFilter``. Only values at least as large as this, whatever their sign.
    gaussian_below
        ``--lowPassFilterGaussian``. Only where the Gaussian curvature is smaller than this.
    gaussian_from
        ``--highPassFilterGaussian``. Only where the Gaussian curvature is at least as large as
        this.
    filter_label
        ``--filterLabel``. The vertices that count, as a label.
    regional_percentages
        ``--regionalPercentages``. Shares of the vertices that count, not of the whole surface.
    over_area
        ``--vertexAreaNormalize``. Values over the vertex's area.
    times_area
        ``--vertexAreaWeigh``. Values times the vertex's area.
    over_area_share
        ``--vertexAreaNormalizeFrac``. Values over the vertex's share of the whole area.
    times_area_share
        ``--vertexAreaWeighFrac``. Values times the vertex's share of the whole area.
    write_curvatures
        ``--writeCurvatureFiles``. The curvatures as files beside the surface (``?h.smoothwm.K.crv``
        and its kin).
    bins
        ``-h``. A histogram of so many bins.
    bins_in_shares
        ``-p``. The same in shares of the vertices.
    bin_size
        ``-b``. The size of a bin.
    bins_from
        ``-i``. Where the histogram begins.
    bins_to
        ``-j``. Where it ends.
    max_ulps
        ``-q``. A value this many steps of a float beside a bin counts in it (0).
    curvatures
        Curvature files, by their names in the subject's folder (``curv``). As many as wanted.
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
    MrisCurvatureStatsResult
        The table as text (``table``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MrisCurvatureStatsResult, locals())
