# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_label2vol.toml: edit that.
"""``lx.freesurfer.mri_label2vol``: FreeSurfer 8.2.0's ``mri_label2vol``."""

from __future__ import annotations

from collections.abc import Sequence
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
    TransformLike,
    VolumeLike,
)
from larmorx.image import Image

__all__ = ["MriLabel2volResult", "mri_label2vol"]

PROGRAM = Program(
    "mri_label2vol",
    (
        Argument("template", "--temp", "volume"),
        Argument("output", "--o", "volume", out=True, main=True),
        Argument("labels", "--label", "label", many=True),
        Argument("annotation", "--annot", "annotation"),
        Argument("seg", "--seg", "volume"),
        Argument("aparc_aseg", "--aparc+aseg", "flag"),
        Argument("reg", "--reg", "transform"),
        Argument("regheader", "--regheader", "volume*"),
        Argument("identity", "--identity", "flag"),
        Argument("invertmtx", "--invertmtx", "flag"),
        Argument("native_vox2ras", "--native-vox2ras", "flag"),
        Argument("tkr_template", "--tkr-template", "volume"),
        Argument("subject", "--subject", "str"),
        Argument("hemisphere", "--hemi", "str", choices=("lh", "rh")),
        Argument("surf", "--surf", "str"),
        Argument("proj", "--proj", "str float float float"),
        Argument("fillthresh", "--fillthresh", "float"),
        Argument("labvoxvol", "--labvoxvol", "float"),
        Argument("offset", "--offset", "int"),
        Argument("stat_thresh", "--stat-thresh", "float"),
        Argument("label_stat", "--label-stat", "volume", out=True),
        Argument("hits", "--hits", "volume", out=True),
        Argument("pvf", "--pvf", "volume", out=True),
        Argument("upsample", "--upsample", "int"),
        Argument("resmm", "--resmm", "float"),
        Argument("new_aseg2vol", "--new-aseg2vol", "flag", off="--no-new-aseg2vol"),
        Argument("lta", "--lta", "file"),
        Argument("ttype", "--ttype", "flag"),
        Argument("ttype_head", "--ttype+head", "flag"),
        Argument("fill_ribbon", "--fill-ribbon", "flag"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriLabel2volResult(ProgramResult):
    """What :func:`mri_label2vol` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The labels as a volume.
    label_stat
        The labels' values at the voxels they fill.
    hits
        How many points fell into each voxel, a frame for each label.
    pvf
        How much of each voxel each label fills.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path
    label_stat: Image | Path | None
    hits: Image | Path | None
    pvf: Image | Path | None


def mri_label2vol(
    template: VolumeLike | None = None,
    output: PathLike | None = None,
    *,
    labels: Sequence[LabelLike] = (),
    annotation: AnnotationLike | None = None,
    seg: VolumeLike | None = None,
    aparc_aseg: bool = False,
    reg: TransformLike | None = None,
    regheader: Sequence[VolumeLike] | None = None,
    identity: bool = False,
    invertmtx: bool = False,
    native_vox2ras: bool = False,
    tkr_template: VolumeLike | None = None,
    subject: str | None = None,
    hemisphere: Literal["lh", "rh"] | None = None,
    surf: str | None = None,
    proj: tuple[str, float, float, float] | None = None,
    fillthresh: float | None = None,
    labvoxvol: float | None = None,
    offset: int | None = None,
    stat_thresh: float | None = None,
    label_stat: PathLike | bool = False,
    hits: PathLike | bool = False,
    pvf: PathLike | bool = False,
    upsample: int | None = None,
    resmm: float | None = None,
    new_aseg2vol: bool | None = None,
    lta: PathLike | None = None,
    ttype: bool = False,
    ttype_head: bool = False,
    fill_ribbon: bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriLabel2volResult:
    """FreeSurfer's ``mri_label2vol``: puts labels, the regions of an annotation, or a segmentation
    onto the grid of a volume, such as a functional one.

    A label's points go through the registration into the volume, and a voxel gets the label's
    number where enough of it is filled (``fillthresh``). With ``proj`` they are taken along the
    surface's normals, so that a region of the surface fills the cortex. One of ``labels``,
    ``annotation``, ``seg`` and ``aparc_aseg`` is needed, and one of ``reg``, ``regheader`` and
    ``identity``.

    recon-all runs it where a segmentation goes onto another grid.

    Parameters
    ----------
    template
        ``--temp``. The volume whose grid the output gets.
    output
        ``--o``. The labels as a volume. Without a name it comes back in memory.
    labels
        ``--label``. The labels, each a number from 1 on. As many as wanted.
    annotation
        ``--annot``. An annotation: its regions; needs ``subject`` and ``hemisphere``.
    seg
        ``--seg``. A segmentation.
    aparc_aseg
        ``--aparc+aseg``. The subject's segmentation of cortex and white matter by region.
    reg
        ``--reg``. The registration from the volume to the subject's anatomy.
    regheader
        ``--regheader``. The scanner coordinates of the volume and of this one are the same; an
        empty list for ``seg``.
    identity
        ``--identity``. No registration: the labels' coordinates are the volume's.
    invertmtx
        ``--invertmtx``. The registration's inverse.
    native_vox2ras
        ``--native-vox2ras``. The labels' points are in the volume's scanner coordinates.
    tkr_template
        ``--tkr-template``. The labels' points are in this volume's surface coordinates.
    subject
        ``--subject``. The subject, for a surface.
    hemisphere
        ``--hemi``. The hemisphere.
    surf
        ``--surf``. The surface the points are taken along the normals of (``white``).
    proj
        ``--proj``. Points along the normals: ``frac`` (parts of the thickness) or ``abs`` (mm), the
        first, the last and the step.
    fillthresh
        ``--fillthresh``. How much of a voxel must be filled, from 0 to 1 (0: a single point is
        enough).
    labvoxvol
        ``--labvoxvol``. The volume of a label's point, in cubic mm (1).
    offset
        ``--offset``. Adds this to every region's number (0).
    stat_thresh
        ``--stat-thresh``. Only a label's points with a value above this.
    label_stat
        ``--label-stat``. The labels' values at the voxels they fill. ``True``: in memory.
    hits
        ``--hits``. How many points fell into each voxel, a frame for each label. ``True``: in
        memory.
    pvf
        ``--pvf``. How much of each voxel each label fills. ``True``: in memory.
    upsample
        ``--upsample``. Divides a segmentation's voxels into so many along each axis first.
    resmm
        ``--resmm``. Divides them into voxels of so many mm.
    new_aseg2vol
        ``--new-aseg2vol``, ``--no-new-aseg2vol``. The newer way to resample a segmentation.
    lta
        ``--lta``. The registration of that way.
    ttype
        ``--ttype``. The parts a voxel is filled by are counted by kinds of tissue.
    ttype_head
        ``--ttype+head``. The same with the head's tissues.
    fill_ribbon
        ``--fill-ribbon``. Fills the cortex's ribbon with the regions of its nearest vertices, on
        the subject's own grid.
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
    MriLabel2volResult
        The volume of labels (``output``): 1, 2, ... in the labels' order, or the regions' numbers.
        A failure raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriLabel2volResult, locals())
