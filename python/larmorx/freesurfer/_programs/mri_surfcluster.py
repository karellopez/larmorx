# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_surfcluster.toml: edit that.
"""``lx.freesurfer.mri_surfcluster``: FreeSurfer 8.2.0's ``mri_surfcluster``."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Literal

import numpy as np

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
)
from larmorx.freesurfer.formats import Annotation

__all__ = ["MriSurfclusterResult", "mri_surfcluster"]

PROGRAM = Program(
    "mri_surfcluster",
    (
        Argument("values", "--in", "overlay", main=True),
        Argument("subject", "--subject", "str"),
        Argument("hemisphere", "--hemi", "str", choices=("lh", "rh")),
        Argument("output", "--sum", "text", out=True, main=True),
        Argument("surf", "--surf", "str"),
        Argument("surfpath", "--surfpath", "surface"),
        Argument("frame", "--frame", "int"),
        Argument("thmin", "--thmin", "float"),
        Argument("thmax", "--thmax", "float"),
        Argument("sign", "--sign", "str", choices=("abs", "pos", "neg")),
        Argument("no_adjust", "--no-adjust", "flag"),
        Argument("fdr", "--fdr", "float"),
        Argument("fdr_log10", "--fdr-log10", "float"),
        Argument("minarea", "--minarea", "float"),
        Argument("nclusters_max", "--nclusters-max", "int"),
        Argument("clabel", "--clabel", "label"),
        Argument("cortex", "--cortex", "flag"),
        Argument("mask", "--mask", "overlay"),
        Argument("mask_thresh", "--mask-thresh", "float"),
        Argument("mask_sign", "--mask-sign", "str", choices=("abs", "pos", "neg")),
        Argument("mask_inv", "--mask-inv", "flag"),
        Argument("csd", "--csd", "file", many=True),
        Argument("csd_out", "--csd-out", "text", out=True),
        Argument("csdpdf", "--csdpdf", "text", out=True),
        Argument("fwhm", "--fwhm", "float"),
        Argument("fwhmdat", "--fwhmdat", "file"),
        Argument("fwhm_map", "--fwhm-map", "overlay"),
        Argument("bonferroni", "--bonferroni", "int"),
        Argument("cwpvalthresh", "--cwpvalthresh", "float"),
        Argument("annot", "--annot", "str"),
        Argument("centroid", "--centroid", "flag"),
        Argument("sig2p_max", "--sig2p-max", "flag"),
        Argument("bonferroni_max", "--bonferroni-max", "int"),
        Argument("thresholded", "--o", "overlay", out=True),
        Argument("ocn", "--ocn", "overlay", out=True),
        Argument("cwsig", "--cwsig", "overlay", out=True),
        Argument("vwsig", "--vwsig", "overlay", out=True),
        Argument("vwsigmax", "--vwsigmax", "text", out=True),
        Argument("labels", "--olab", "str"),
        Argument("oannot", "--oannot", "annotation", out=True),
        Argument("pointset", "--pointset", "text", out=True),
        Argument("maxareafile", "--maxareafile", "text", out=True),
        Argument("maxcwpval", "--maxcwpval", "text", out=True),
        Argument("xfm", "--xfm", "str"),
        Argument("fixmni", "--fixmni", "flag", off="--nofixmni"),
        Argument(
            "use_avg_vertex_area", "--use-avg-vertex-area", "flag", off="--no-use-avg-vertex-area"
        ),
        Argument("no_fix_vertex_area", "--no-fix-vertex-area", "flag"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriSurfclusterResult(ProgramResult):
    """What :func:`mri_surfcluster` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The table of the clusters.
    csd_out
        Those files put together as one.
    csdpdf
        How the largest clusters and values of the simulations are spread, as a table.
    thresholded
        The map with 0 outside the clusters.
    ocn
        The number of each vertex' cluster.
    cwsig
        Four frames: -log10 of the cluster's probability with the sign of its largest value, the
        map, the map inside the clusters, the clusters' numbers. It needs ``csd`` or ``fwhm``.
    vwsig
        Each vertex' own significance, corrected by the simulations' largest values; it needs
        ``csd``.
    vwsigmax
        The largest of those.
    oannot
        The clusters as an annotation of random colours.
    pointset
        Where the largest values are, for freeview.
    maxareafile
        The first cluster's area.
    maxcwpval
        The first cluster's probability; 1.0 without a cluster.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: str | Path
    csd_out: str | Path | None
    csdpdf: str | Path | None
    thresholded: np.ndarray | Path | None
    ocn: np.ndarray | Path | None
    cwsig: np.ndarray | Path | None
    vwsig: np.ndarray | Path | None
    vwsigmax: str | Path | None
    oannot: Annotation | Path | None
    pointset: str | Path | None
    maxareafile: str | Path | None
    maxcwpval: str | Path | None


def mri_surfcluster(
    values: OverlayLike,
    output: PathLike | None = None,
    *,
    subject: str | None = None,
    hemisphere: Literal["lh", "rh"] | None = None,
    surf: str | None = None,
    surfpath: SurfaceLike | None = None,
    frame: int | None = None,
    thmin: float | None = None,
    thmax: float | None = None,
    sign: Literal["abs", "pos", "neg"] | None = None,
    no_adjust: bool = False,
    fdr: float | None = None,
    fdr_log10: float | None = None,
    minarea: float | None = None,
    nclusters_max: int | None = None,
    clabel: LabelLike | None = None,
    cortex: bool = False,
    mask: OverlayLike | None = None,
    mask_thresh: float | None = None,
    mask_sign: Literal["abs", "pos", "neg"] | None = None,
    mask_inv: bool = False,
    csd: Sequence[PathLike] = (),
    csd_out: PathLike | bool = False,
    csdpdf: PathLike | bool = False,
    fwhm: float | None = None,
    fwhmdat: PathLike | None = None,
    fwhm_map: OverlayLike | None = None,
    bonferroni: int | None = None,
    cwpvalthresh: float | None = None,
    annot: str | None = None,
    centroid: bool = False,
    sig2p_max: bool = False,
    bonferroni_max: int | None = None,
    thresholded: PathLike | bool = False,
    ocn: PathLike | bool = False,
    cwsig: PathLike | bool = False,
    vwsig: PathLike | bool = False,
    vwsigmax: PathLike | bool = False,
    labels: str | None = None,
    oannot: PathLike | bool = False,
    pointset: PathLike | bool = False,
    maxareafile: PathLike | bool = False,
    maxcwpval: PathLike | bool = False,
    xfm: str | None = None,
    fixmni: bool | None = None,
    use_avg_vertex_area: bool | None = None,
    no_fix_vertex_area: bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriSurfclusterResult:
    """FreeSurfer's ``mri_surfcluster``: finds the clusters of a map on a surface, connected vertices
    whose value passes a threshold, and lists them with their size, their place and their
    probability.

    A map of a group analysis (mostly -log10 of a probability at each vertex) is cut at a threshold
    (``thmin``, or a false discovery rate, ``fdr``); vertices above it that are neighbours make a
    cluster. The table lists each cluster's largest value and its vertex, its area in mm², where the
    largest value is in Talairach space, the count of its vertices and, with an annotation, the
    region the largest value is in.

    A cluster's probability is counted in simulations of noise that ``mri_glmfit --sim`` made
    (``csd``: the share of them whose largest cluster was at least as large), or comes from the
    theory of Gaussian random fields for a map of a known smoothness (``fwhm``). The clusters can be
    written as maps, as labels and as an annotation. ``mri_glmfit-sim`` runs it for every contrast
    of a group analysis.

    Parameters
    ----------
    values
        ``--in``. The map: a value a vertex, in a volume or as an array.
    output
        ``--sum``. The table of the clusters. Without a name it comes back in memory.
    subject
        ``--subject``. The subject whose surface the map is on (``fsaverage``).
    hemisphere
        ``--hemi``. The hemisphere.
    surf
        ``--surf``. The surface (``white``).
    surfpath
        ``--surfpath``. A surface of its own instead of a subject's; the places in the table are
        then the surface's own.
    frame
        ``--frame``. The map's frame (0).
    thmin
        ``--thmin``. The threshold: values of at least this size.
    thmax
        ``--thmax``. And of at most this size.
    sign
        ``--sign``. Which values count: by their size (``abs``), the positive or the negative ones.
    no_adjust
        ``--no-adjust``. Takes the threshold as it is for one sign too. Without it log10(2) is taken
        off: the map is read as -log10 of a two-sided test's probability.
    fdr
        ``--fdr``. The threshold by this false discovery rate instead of ``thmin``; the map holds
        -log10 of probabilities.
    fdr_log10
        ``--fdr-log10``. The same, the rate given as its -log10.
    minarea
        ``--minarea``. Leaves out clusters smaller than this, in mm²; not with ``csd``.
    nclusters_max
        ``--nclusters-max``. Only the largest clusters, at most so many.
    clabel
        ``--clabel``. Looks only at the vertices of this label.
    cortex
        ``--cortex``. Looks only at the subject's cortex.
    mask
        ``--mask``. Looks only where this map's values are above ``mask_thresh``.
    mask_thresh
        ``--mask-thresh``. The mask's threshold (0.5).
    mask_sign
        ``--mask-sign``. Whether the mask's values count by their size or by their sign.
    mask_inv
        ``--mask-inv``. Looks outside the label or the mask instead.
    csd
        ``--csd``. Files of simulations of ``mri_glmfit --sim``: each cluster gets its probability
        with its 90 % limits. As many as wanted.
    csd_out
        ``--csd-out``. Those files put together as one. ``True``: in memory.
    csdpdf
        ``--csdpdf``. How the largest clusters and values of the simulations are spread, as a table.
        ``True``: in memory.
    fwhm
        ``--fwhm``. The map's smoothness in mm: each cluster gets its probability by the theory of
        random fields.
    fwhmdat
        ``--fwhmdat``. The same, the first number of a file.
    fwhm_map
        ``--fwhm-map``. A map of the smoothness: areas count less where it is smoother than its
        mean.
    bonferroni
        ``--bonferroni``. Corrects the probabilities for so many maps (2 for two hemispheres).
    cwpvalthresh
        ``--cwpvalthresh``. Leaves out clusters with a larger probability.
    annot
        ``--annot``. Names the region of each cluster's largest value by this annotation
        (``aparc``).
    centroid
        ``--centroid``. The table has the mean place of each cluster's vertices, not that of its
        largest value.
    sig2p_max
        ``--sig2p-max``. The table has each largest value as a probability.
    bonferroni_max
        ``--bonferroni-max``. Those probabilities times this number.
    thresholded
        ``--o``. The map with 0 outside the clusters. ``True``: in memory.
    ocn
        ``--ocn``. The number of each vertex' cluster. ``True``: in memory.
    cwsig
        ``--cwsig``. Four frames: -log10 of the cluster's probability with the sign of its largest
        value, the map, the map inside the clusters, the clusters' numbers. It needs ``csd`` or
        ``fwhm``. ``True``: in memory.
    vwsig
        ``--vwsig``. Each vertex' own significance, corrected by the simulations' largest values; it
        needs ``csd``. ``True``: in memory.
    vwsigmax
        ``--vwsigmax``. The largest of those. ``True``: in memory.
    labels
        ``--olab``. Writes a label for each cluster: ``<this>-0001.label`` and on; without a folder
        into the subject's.
    oannot
        ``--oannot``. The clusters as an annotation of random colours. ``True``: in memory.
    pointset
        ``--pointset``. Where the largest values are, for freeview. ``True``: in memory.
    maxareafile
        ``--maxareafile``. The first cluster's area. ``True``: in memory.
    maxcwpval
        ``--maxcwpval``. The first cluster's probability; 1.0 without a cluster. ``True``: in
        memory.
    xfm
        ``--xfm``. The transform to Talairach space in the subject's ``mri/transforms``
        (``talairach.xfm``).
    fixmni
        ``--fixmni``, ``--nofixmni``. Turns the MNI305 places into Talairach's (it does).
    use_avg_vertex_area
        ``--use-avg-vertex-area``, ``--no-use-avg-vertex-area``. Every vertex counts the surface's
        mean area.
    no_fix_vertex_area
        ``--no-fix-vertex-area``. A vertex' area is half its triangles', not a third, as in older
        versions.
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
    MriSurfclusterResult
        The table of the clusters as text (``output``): lines that begin with ``#`` say what was
        done, and a row a cluster. A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MriSurfclusterResult, locals())
