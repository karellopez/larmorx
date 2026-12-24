# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_ca_normalize.toml: edit that.
"""``lx.freesurfer.mri_ca_normalize``: FreeSurfer 8.2.0's ``mri_ca_normalize``."""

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
    TransformLike,
    VolumeLike,
)
from larmorx.image import Image

__all__ = ["MriCaNormalizeResult", "mri_ca_normalize"]

PROGRAM = Program(
    "mri_ca_normalize",
    (
        Argument("mask", "-mask", "volume"),
        Argument("keep_edited", "-noedit", "int"),
        Argument("dilate", "-dilate", "int"),
        Argument("t2mask", "-t2mask", "volume float"),
        Argument("amask", "-amask", "volume volume float"),
        Argument("passes", "-n", "int"),
        Argument("prior", "-prior", "float"),
        Argument("extra_norm", "-extra_norm", "float"),
        Argument("control_points", "-c", "volume", out=True),
        Argument("read_control_points", "-r", "volume"),
        Argument("points_file", "-f", "file"),
        Argument("points_file_only", "-fonly", "file"),
        Argument("sigma", "-sigma", "float"),
        Argument("aseg", "-aseg", "volume float"),
        Argument("seg", "-seg", "volume"),
        Argument("long", "-long", "volume"),
        Argument("lh", "-lh", "flag"),
        Argument("rh", "-rh", "flag"),
        Argument("nocerebellum", "-nocerebellum", "flag"),
        Argument("novar", "-novar", "flag"),
        Argument("renorm", "-renorm", "file"),
        Argument("example", "-example", "volume volume"),
        Argument("flash", "-flash", "file"),
        Argument("tr", "-tr", "float"),
        Argument("te", "-te", "float"),
        Argument("alpha", "-alpha", "float"),
        Argument("samples", "-fsamples", "volume", out=True),
        Argument("used_samples", "-nsamples", "volume", out=True),
        Argument("image", None, "volume"),
        Argument("atlas", None, "file"),
        Argument("transform", None, "transform"),
        Argument("output", None, "volume", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriCaNormalizeResult(ProgramResult):
    """What :func:`mri_ca_normalize` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The evened head.
    control_points
        The control points of every pass: their labels, then the brightness they should have.
    samples
        Every point the atlas is sure of, by its label; beside it, two volumes for each structure
        say why a point was taken or left.
    used_samples
        The last pass's control points, by their labels.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path
    control_points: Image | Path | None
    samples: Image | Path | None
    used_samples: Image | Path | None


def mri_ca_normalize(
    image: VolumeLike,
    atlas: PathLike,
    transform: TransformLike,
    output: PathLike | None = None,
    *,
    mask: VolumeLike | None = None,
    keep_edited: int | None = None,
    dilate: int | None = None,
    t2mask: tuple[VolumeLike, float] | None = None,
    amask: tuple[VolumeLike, VolumeLike, float] | None = None,
    passes: int | None = None,
    prior: float | None = None,
    extra_norm: float | None = None,
    control_points: PathLike | bool = False,
    read_control_points: VolumeLike | None = None,
    points_file: PathLike | None = None,
    points_file_only: PathLike | None = None,
    sigma: float | None = None,
    aseg: tuple[VolumeLike, float] | None = None,
    seg: VolumeLike | None = None,
    long: VolumeLike | None = None,
    lh: bool = False,
    rh: bool = False,
    nocerebellum: bool = False,
    novar: bool = False,
    renorm: PathLike | None = None,
    example: tuple[VolumeLike, VolumeLike] | None = None,
    flash: PathLike | None = None,
    tr: float | None = None,
    te: float | None = None,
    alpha: float | None = None,
    samples: PathLike | bool = False,
    used_samples: PathLike | bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriCaNormalizeResult:
    """FreeSurfer's ``mri_ca_normalize``: evens the brightness of a head, so that its white matter is
    equally bright everywhere, by an atlas of the brain.

    An atlas laid on the head by its transform says where white matter is almost certain. Where the
    head is even there, the program takes control points: points whose brightness is known. A smooth
    field through them says how much too dark or too bright each place is, and the head is divided
    by it; this is done three times, with more regions each time. recon-all runs it on ``nu.mgz``
    between ``mri_em_register`` and ``mri_ca_register``, which gives ``norm.mgz``.

    Parameters
    ----------
    image
        The head.
    atlas
        The atlas (``.gca``), for example recon-all's ``RB_all_2020-01-02.gca``.
    transform
        From the head's voxels to the atlas's: a linear transform (``.lta``) or a morph (``.m3z``).
    output
        The evened head. Without a name it comes back in memory.
    mask
        ``-mask``. The brain: the head is 0 outside it. Its voxels of 1 are ones a person has taken
        out.
    keep_edited
        ``-noedit``. 1: the mask's voxels of 1 stay part of it (0).
    dilate
        ``-dilate``. Makes the mask wider by so many voxels (0).
    t2mask
        ``-t2mask``. A T2-weighted image on the head's grid, and how bright fluid is in it: what it
        shows to lie outside the brain is left out. FreeSurfer crashes without a segmentation
        (``-amask``).
    amask
        ``-amask``. The same with a segmentation of the brain (``aparc+aseg.mgz``), first.
    passes
        ``-n``. How many times the head is evened; the k-th time each structure is cut in k regions
        on each axis (3).
    prior
        ``-prior``. How sure the atlas must be of a structure where a control point lies (0.6).
    extra_norm
        ``-extra_norm``. Widens the range of brightness a control point may have, 88 to 132, by this
        share (0).
    control_points
        ``-c``. The control points of every pass: their labels, then the brightness they should
        have. ``True``: in memory.
    read_control_points
        ``-r``. Control points such a volume holds, in place of those the atlas finds.
    points_file
        ``-f``. Control points a person has set (``control.dat``), besides the atlas's.
    points_file_only
        ``-fonly``. Such points alone.
    sigma
        ``-sigma``. How smooth the field is with points of a file, in voxels (4).
    aseg
        ``-aseg``. A segmentation of the head: its white matter evens the head once before the atlas
        does; the number is only printed.
    seg
        ``-seg``. The segmentation's white matter alone evens the head; the atlas and the transform
        are not read.
    long
        ``-long``. The segmentation of the subject's template: the inner voxels of its white matter
        are the control points.
    lh
        ``-lh``. The right hemisphere's structures are left out of the atlas.
    rh
        ``-rh``. The left hemisphere's structures are left out.
    nocerebellum
        ``-nocerebellum``. The cerebellum and the brain stem are left out.
    novar
        ``-novar``. Every structure's brightness varies by the same amount (a variance of 25),
        whatever the atlas says.
    renorm
        ``-renorm``. How bright some structures are in this kind of image: a list of labels and
        intensities.
    example
        ``-example``. Another head of this kind of image and its segmentation, whose brightness the
        atlas takes.
    flash
        ``-flash``. T1 and proton density of some structures: the atlas takes the brightness the
        head's sequence gives them.
    tr
        ``-tr``. The head's repetition time in ms, instead of its file's.
    te
        ``-te``. Its echo time in ms.
    alpha
        ``-alpha``. Its flip angle in degrees.
    samples
        ``-fsamples``. Every point the atlas is sure of, by its label; beside it, two volumes for
        each structure say why a point was taken or left. ``True``: in memory.
    used_samples
        ``-nsamples``. The last pass's control points, by their labels. ``True``: in memory.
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
        The evened head (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MriCaNormalizeResult, locals())
