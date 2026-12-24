# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_ca_label.toml: edit that.
"""``lx.freesurfer.mris_ca_label``: FreeSurfer 8.2.0's ``mris_ca_label``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
from typing import Literal

import numpy as np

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
    VolumeLike,
)
from larmorx.freesurfer.formats import Annotation

__all__ = ["MrisCaLabelResult", "mris_ca_label"]

PROGRAM = Program(
    "mris_ca_label",
    (
        Argument("cortex", "-l", "label"),
        Argument("aseg", "-aseg", "volume"),
        Argument("seed", "-seed", "int"),
        Argument("surface", "-orig", "str"),
        Argument("surf_folder", "-surf_dir", "str"),
        Argument("minarea", "-minarea", "float"),
        Argument("mode_filter", "-f", "int"),
        Argument("nbrs", "-nbrs", "int"),
        Argument("start", "-r", "annotation"),
        Argument("refine", "-long", "flag"),
        Argument("novar", "-novar", "flag"),
        Argument("color_table", "-t", "file"),
        Argument("probability", "-p", "overlay", out=True),
        Argument("subject", None, "str"),
        Argument("hemisphere", None, "str", choices=("lh", "rh")),
        Argument("sphere", None, "surface"),
        Argument("atlas", None, "file"),
        Argument("output", None, "annotation", out=True, main=True),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisCaLabelResult(ProgramResult):
    """What :func:`mris_ca_label` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The regions.
    probability
        Of each vertex's region, three values: how likely it is, how well the folding fits it, and
        how often it lies there.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Annotation | Path
    probability: np.ndarray | Path | None


def mris_ca_label(
    subject: str,
    hemisphere: Literal["lh", "rh"],
    sphere: SurfaceLike,
    atlas: PathLike,
    output: PathLike | None = None,
    *,
    cortex: LabelLike | None = None,
    aseg: VolumeLike | None = None,
    seed: int | None = None,
    surface: str | None = None,
    surf_folder: str | None = None,
    minarea: float | None = None,
    mode_filter: int | None = None,
    nbrs: int | None = None,
    start: AnnotationLike | None = None,
    refine: bool = False,
    novar: bool = False,
    color_table: PathLike | None = None,
    probability: PathLike | bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisCaLabelResult:
    """FreeSurfer's ``mris_ca_label``: gives each vertex of the cortex the name of its region, by an
    atlas of labelled brains.

    The atlas knows, for each place of the registered sphere, which regions lie there how often, how
    the cortex folds in each, and which regions lie side by side. Each vertex takes the likeliest
    one, and then again with its neighbours' until nothing changes; islands of a region go to what
    surrounds them.

    recon-all runs it three times a hemisphere: ``?h.aparc.annot`` (34 regions),
    ``?h.aparc.a2009s.annot`` and ``?h.aparc.DKTatlas.annot``.

    Parameters
    ----------
    subject
        The subject's name in the folder of the subjects.
    hemisphere
        The hemisphere.
    sphere
        The subject's registered sphere, a file (``lh.sphere.reg``).
    atlas
        The atlas, a ``.gcs`` of FreeSurfer's.
    output
        The regions. Without a name it comes back in memory.
    cortex
        ``-l``. The cortex's label: vertices outside it get no region.
    aseg
        ``-aseg``. The brain's segmentation, by which the midline is found.
    seed
        ``-seed``. The seed of the random order of the vertices (recon-all: 1234).
    surface
        ``-orig``. The surface whose folding is measured, by its name in the subject's folder
        (``smoothwm``).
    surf_folder
        ``-surf_dir``. The folder of the surfaces in the subject's (``surf``).
    minarea
        ``-minarea``. The islands smaller than this part of their region's area go (0.1).
    mode_filter
        ``-f``. How many times each vertex takes the region most of its neighbours have (10).
    nbrs
        ``-nbrs``. How many rings of neighbours the curvature is measured on (2).
    start
        ``-r``. Starts from this annotation instead of the atlas's first answer.
    refine
        ``-long``. With ``start``: improves it with the atlas.
    novar
        ``-novar``. Every region of the atlas gets the same spread.
    color_table
        ``-t``. Another table of names and colours.
    probability
        ``-p``. Of each vertex's region, three values: how likely it is, how well the folding fits
        it, and how often it lies there. ``True``: in memory.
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
    MrisCaLabelResult
        The annotation (``output``): each vertex's region, with the regions' names and colours. A
        failure raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MrisCaLabelResult, locals())
