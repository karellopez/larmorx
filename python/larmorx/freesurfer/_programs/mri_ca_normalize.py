# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_ca_normalize.toml: edit that.
"""``lx.freesurfer.mri_ca_normalize``: FreeSurfer 8.2.0's ``mri_ca_normalize``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, VolumeLike
from larmorx.image import Image

__all__ = ["MriCaNormalizeResult", "mri_ca_normalize"]

PROGRAM = Program(
    "mri_ca_normalize",
    (
        Argument("mask", "-mask", "volume"),
        Argument("dilate", "-dilate", "int"),
        Argument("keep_edits", "-noedit", "int"),
        Argument("t2mask", "-t2mask", "volume float"),
        Argument("t2mask_regions", "-amask", "volume volume float"),
        Argument("regions", "-N", "int"),
        Argument("prior", "-prior", "float"),
        Argument("extra_norm", "-extra_norm", "float"),
        Argument("aseg", "-aseg", "volume float"),
        Argument("seg", "-seg", "volume"),
        Argument("longitudinal", "-long", "volume"),
        Argument("manual_points", "-F", "file"),
        Argument("manual_points_only", "-fonly", "file"),
        Argument("sigma", "-sigma", "float"),
        Argument("read_control_points", "-R", "volume"),
        Argument("control_points", "-C", "volume", out=True),
        Argument("samples", "-fsamples", "volume", out=True),
        Argument("samples_transformed", "-nsamples", "volume", out=True),
        Argument("lh", "-lh", "flag"),
        Argument("rh", "-rh", "flag"),
        Argument("nocerebellum", "-nocerebellum", "flag"),
        Argument("novar", "-novar", "flag"),
        Argument("renormalize", "-renorm", "file"),
        Argument("example", "-example", "volume volume"),
        Argument("flash", "-flash", "file"),
        Argument("tr", "-tr", "float"),
        Argument("te", "-te", "float"),
        Argument("flip_angle", "-alpha", "float"),
        Argument("image", None, "volume"),
        Argument("atlas", None, "file"),
        Argument("transform", None, "file"),
        Argument("output", None, "volume", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriCaNormalizeResult(ProgramResult):
    """What :func:`mri_ca_normalize` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The normalized volume.
    control_points
        The points that were used.
    samples
        The points of the last pass, with their structures.
    samples_transformed
        The points of every pass, moved to the head.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path
    control_points: Image | Path | None
    samples: Image | Path | None
    samples_transformed: Image | Path | None


def mri_ca_normalize(
    image: VolumeLike,
    atlas: PathLike,
    transform: PathLike,
    output: PathLike | None = None,
    *,
    mask: VolumeLike | None = None,
    dilate: int | None = None,
    keep_edits: int | None = None,
    t2mask: tuple[VolumeLike, float] | None = None,
    t2mask_regions: tuple[VolumeLike, VolumeLike, float] | None = None,
    regions: int | None = None,
    prior: float | None = None,
    extra_norm: float | None = None,
    aseg: tuple[VolumeLike, float] | None = None,
    seg: VolumeLike | None = None,
    longitudinal: VolumeLike | None = None,
    manual_points: PathLike | None = None,
    manual_points_only: PathLike | None = None,
    sigma: float | None = None,
    read_control_points: VolumeLike | None = None,
    control_points: PathLike | bool = False,
    samples: PathLike | bool = False,
    samples_transformed: PathLike | bool = False,
    lh: bool = False,
    rh: bool = False,
    nocerebellum: bool = False,
    novar: bool = False,
    renormalize: PathLike | None = None,
    example: tuple[VolumeLike, VolumeLike] | None = None,
    flash: PathLike | None = None,
    tr: float | None = None,
    te: float | None = None,
    flip_angle: float | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriCaNormalizeResult:
    """FreeSurfer's ``mri_ca_normalize``: brings the intensities of a head to those of a labelled
    atlas, structure by structure.

    Points that surely lie in one of the brain's larger structures are chosen through the atlas and
    its registration (``mri_em_register``), and the slow variation of intensity between what they
    show and what the atlas expects is taken out, in three passes from the whole brain to small
    regions.

    recon-all runs it once a head: ``norm.mgz``, its result, is what the structures are labelled on
    (``mri_ca_register``, ``mri_ca_label``) and what the white surface's program reads.

    Parameters
    ----------
    image
        The head (``nu.mgz``).
    atlas
        The atlas, a ``.gca`` of FreeSurfer's.
    transform
        The registration of the head to it, ``.lta`` or ``.m3z``.
    output
        The normalized volume. Without a name it comes back in memory.
    mask
        ``-mask``. The brain: voxels where it is 0 become 0.
    dilate
        ``-dilate``. Widens this mask by so many voxels first.
    keep_edits
        ``-noedit``. What was taken out of the mask by hand (its voxels of 1) stays in the head (1),
        or not (0).
    t2mask
        ``-t2mask``. A T2-weighted volume and a value: only voxels above it are used.
    t2mask_regions
        ``-amask``. The same with the regions of the brain (``aparc+aseg.mgz``) first.
    regions
        ``-N``. How many passes, and into how many parts along each axis a structure is cut in the
        last one (3).
    prior
        ``-prior``. How sure the atlas must be of a point's structure (0.6).
    extra_norm
        ``-extra_norm``. Lets the points' intensities lie further from the atlas's, by this part.
    aseg
        ``-aseg``. Begins with the white matter of this segmentation; the number is printed alone.
    seg
        ``-seg``. Uses the white matter of this segmentation instead of the atlas.
    longitudinal
        ``-long``. Takes the points in the structures of this segmentation, of another time point.
    manual_points
        ``-F``. Points of the white matter set by hand (``control.dat``), used beside the atlas's.
    manual_points_only
        ``-fonly``. The same, alone.
    sigma
        ``-sigma``. How smooth the variation of intensity is with such points (4).
    read_control_points
        ``-R``. Reads the points from this volume.
    control_points
        ``-C``. The points that were used. ``True``: in memory.
    samples
        ``-fsamples``. The points of the last pass, with their structures. ``True``: in memory.
    samples_transformed
        ``-nsamples``. The points of every pass, moved to the head. ``True``: in memory.
    lh
        ``-lh``. The left hemisphere alone.
    rh
        ``-rh``. The right hemisphere alone.
    nocerebellum
        ``-nocerebellum``. Leaves the cerebellum and the brain stem out.
    novar
        ``-novar``. Every structure of the atlas gets the same spread of intensities.
    renormalize
        ``-renorm``. Another file of the atlas's intensities.
    example
        ``-example``. The atlas's intensities from an example: a head and its segmentation.
    flash
        ``-flash``. The atlas's intensities from the tissues' physical properties, for the FLASH
        sequence.
    tr
        ``-tr``. The image's repetition time (ms), in place of its header's.
    te
        ``-te``. Its echo time (ms).
    flip_angle
        ``-alpha``. Its flip angle (degrees).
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
    MriCaNormalizeResult
        The normalized volume (``output``). A failure raises :class:`RuntimeError` with the
        program's messages.
    """
    return _engine.call(PROGRAM, MriCaNormalizeResult, locals())
