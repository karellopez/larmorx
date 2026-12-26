# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_surf2volseg.toml: edit that.
"""``lx.freesurfer.mri_surf2volseg``: FreeSurfer 8.2.0's ``mri_surf2volseg``."""

from __future__ import annotations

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
    VolumeLike,
)
from larmorx.image import Image

__all__ = ["MriSurf2volsegResult", "mri_surf2volseg"]

PROGRAM = Program(
    "mri_surf2volseg",
    (
        Argument("segmentation", "--i", "volume", main=True),
        Argument("output", "--o", "volume", out=True, main=True),
        Argument("label_cortex", "--label-cortex", "flag"),
        Argument("label_wm", "--label-wm", "flag"),
        Argument("fix_presurf_with_ribbon", "--fix-presurf-with-ribbon", "volume"),
        Argument("lh_white", "--lh-white", "surface"),
        Argument("lh_pial", "--lh-pial", "surface"),
        Argument("lh_cortex_mask", "--lh-cortex-mask", "label"),
        Argument("lh_annot", "--lh-annot", "annotation int"),
        Argument("rh_white", "--rh-white", "surface"),
        Argument("rh_pial", "--rh-pial", "surface"),
        Argument("rh_cortex_mask", "--rh-cortex-mask", "label"),
        Argument("rh_annot", "--rh-annot", "annotation int"),
        Argument("lh", "--lh", "flag"),
        Argument("rh", "--rh", "flag"),
        Argument("hypo_as_wm", "--hypo-as-wm", "flag", off="--no-hypo-as-wm"),
        Argument("rip_unknown", "--rip-unknown", "flag"),
        Argument("label_wm_unknown", "--label-wm-unknown", "int int"),
        Argument("wmparc_dmax", "--wmparc-dmax", "float"),
        Argument("nhops", "--nhops", "int"),
        Argument("hashres", "--hashres", "float"),
        Argument("onto", "--src", "volume"),
        Argument("ctab", "--ctab", "file"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriSurf2volsegResult(ProgramResult):
    """What :func:`mri_surf2volseg` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The completed segmentation.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path


def mri_surf2volseg(
    segmentation: VolumeLike,
    output: PathLike | None = None,
    *,
    label_cortex: bool = False,
    label_wm: bool = False,
    fix_presurf_with_ribbon: VolumeLike | None = None,
    lh_white: SurfaceLike | None = None,
    lh_pial: SurfaceLike | None = None,
    lh_cortex_mask: LabelLike | None = None,
    lh_annot: tuple[AnnotationLike, int] | None = None,
    rh_white: SurfaceLike | None = None,
    rh_pial: SurfaceLike | None = None,
    rh_cortex_mask: LabelLike | None = None,
    rh_annot: tuple[AnnotationLike, int] | None = None,
    lh: bool = False,
    rh: bool = False,
    hypo_as_wm: bool | None = None,
    rip_unknown: bool = False,
    label_wm_unknown: tuple[int, int] | None = None,
    wmparc_dmax: float | None = None,
    nhops: int | None = None,
    hashres: float | None = None,
    onto: VolumeLike | None = None,
    ctab: PathLike | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriSurf2volsegResult:
    """FreeSurfer's ``mri_surf2volseg``: gives the voxels of a segmentation the regions of the cortex,
    or of the white matter beneath it, from the surfaces.

    Each voxel of the cortex takes the region of the surface's vertex that lies nearest
    (``label_cortex``), and each of the white matter that of the region above it, up to 5 mm away
    (``label_wm``). ``fix_presurf_with_ribbon`` makes the segmentation agree with the surfaces
    first.

    recon-all runs it five times a head: ``aseg.mgz``, ``aparc+aseg.mgz`` and its two like, and
    ``wmparc.mgz`` are its results.

    Parameters
    ----------
    segmentation
        ``--i``. The segmentation that is completed.
    output
        ``--o``. The completed segmentation. Without a name it comes back in memory.
    label_cortex
        ``--label-cortex``. Gives the cortex its regions.
    label_wm
        ``--label-wm``. Gives the white matter the regions above it.
    fix_presurf_with_ribbon
        ``--fix-presurf-with-ribbon``. Makes the segmentation agree with the surfaces, as
        ``mris_volmask`` drew them (``ribbon.mgz``).
    lh_white
        ``--lh-white``. The left hemisphere's white surface.
    lh_pial
        ``--lh-pial``. Its outer surface.
    lh_cortex_mask
        ``--lh-cortex-mask``. Its cortex; the rest of the surface gives no region.
    lh_annot
        ``--lh-annot``. Its regions, and the number added to theirs (1000 for the cortex, 3000 for
        the white matter).
    rh_white
        ``--rh-white``. The right hemisphere's white surface.
    rh_pial
        ``--rh-pial``. Its outer surface.
    rh_cortex_mask
        ``--rh-cortex-mask``. Its cortex.
    rh_annot
        ``--rh-annot``. Its regions, and the number added to theirs (2000, 4000).
    lh
        ``--lh``. The left hemisphere alone.
    rh
        ``--rh``. The right hemisphere alone.
    hypo_as_wm
        ``--hypo-as-wm``, ``--no-hypo-as-wm``. Dark spots of the white matter count as white matter
        (they do with ``label_wm``).
    rip_unknown
        ``--rip-unknown``. Leaves the vertices outside the cortex out of the search (they are, but
        with ``fix_presurf_with_ribbon``).
    label_wm_unknown
        ``--label-wm-unknown``. The numbers of white matter too far from the cortex, left and right
        (5001 and 5002).
    wmparc_dmax
        ``--wmparc-dmax``. How far the regions reach into the white matter (5 mm).
    nhops
        ``--nhops``. How many rings of neighbours vote for the region (5).
    hashres
        ``--hashres``. The size of the cells the vertices are searched in (16 mm).
    onto
        ``--src``. Writes the changed voxels into a copy of this volume.
    ctab
        ``--ctab``. The table of names and colours put into the output (FreeSurfer's).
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
    MriSurf2volsegResult
        The segmentation (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MriSurf2volsegResult, locals())
