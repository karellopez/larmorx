# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_normalize.toml: edit that.
"""``lx.freesurfer.mri_normalize``: FreeSurfer 8.2.0's ``mri_normalize``."""

from __future__ import annotations

from collections.abc import Sequence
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
    TransformLike,
    VolumeLike,
)
from larmorx.image import Image

__all__ = ["MriNormalizeResult", "mri_normalize"]

PROGRAM = Program(
    "mri_normalize",
    (
        Argument("mprage", "-mprage", "flag"),
        Argument("washu_mprage", "-washu_mprage", "flag"),
        Argument("t1", "-T1", "flag"),
        Argument("t2", "-T2", "flag"),
        Argument("aseg", "-aseg", "volume"),
        Argument("mask", "-mask", "volume"),
        Argument("noskull", "-noskull", "flag"),
        Argument("max_gradient", "-g", "float"),
        Argument("passes", "-n", "int"),
        Argument("above", "-a", "float"),
        Argument("below", "-b", "float"),
        Argument("prune", "-p", "int"),
        Argument("no1d", "-no1d", "flag"),
        Argument("sigma", "-sigma", "float"),
        Argument("gentle", "-gentle", "flag"),
        Argument("gentle_cp", "-gentle-cp", "flag", off="-no-gentle-cp"),
        Argument("snr", "-snr", "flag", off="-nosnr"),
        Argument("conform", "-conform", "flag", off="-noconform"),
        Argument("nonmax_suppress", "-nonmax_suppress", "int"),
        Argument("min_dist", "-min_dist", "float"),
        Argument("erode", "-erode", "int"),
        Argument("surfaces", "-surface", "surface transform", many=True),
        Argument("interior", "-interior", "surface surface"),
        Argument("atlas", "-atlas", "file transform int"),
        Argument("renorm", "-renorm", "volume"),
        Argument("checknorm", "-checknorm", "volume float float"),
        Argument("mask_orig", "-mask_orig", "volume float"),
        Argument("mask_sigma", "-mask_sigma", "float float"),
        Argument("grad", "-grad", "float"),
        Argument("control_file", "-f", "file"),
        Argument("fonly", "-fonly", "file"),
        Argument("label", "-label", "file"),
        Argument("lonly", "-lonly", "file"),
        Argument("read", "-r", "volume volume"),
        Argument("longitudinal", "-l", "volume volume"),
        Argument("write", "-w", "file file"),
        Argument("control_points", "-C", "volume", out=True),
        Argument("monkey", "-monkey", "flag"),
        Argument("seed", "-seed", "int"),
        Argument("image", None, "volume"),
        Argument("output", None, "volume", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriNormalizeResult(ProgramResult):
    """What :func:`mri_normalize` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The volume of 110, of bytes.
    control_points
        The control points, as a volume.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path
    control_points: Image | Path | None


def mri_normalize(
    image: VolumeLike,
    output: PathLike | None = None,
    *,
    mprage: bool = False,
    washu_mprage: bool = False,
    t1: bool = False,
    t2: bool = False,
    aseg: VolumeLike | None = None,
    mask: VolumeLike | None = None,
    noskull: bool = False,
    max_gradient: float | None = None,
    passes: int | None = None,
    above: float | None = None,
    below: float | None = None,
    prune: int | None = None,
    no1d: bool = False,
    sigma: float | None = None,
    gentle: bool = False,
    gentle_cp: bool | None = None,
    snr: bool | None = None,
    conform: bool | None = None,
    nonmax_suppress: int | None = None,
    min_dist: float | None = None,
    erode: int | None = None,
    surfaces: Sequence[tuple[SurfaceLike, TransformLike]] = (),
    interior: tuple[SurfaceLike, SurfaceLike] | None = None,
    atlas: tuple[PathLike, TransformLike, int] | None = None,
    renorm: VolumeLike | None = None,
    checknorm: tuple[VolumeLike, float, float] | None = None,
    mask_orig: tuple[VolumeLike, float] | None = None,
    mask_sigma: tuple[float, float] | None = None,
    grad: float | None = None,
    control_file: PathLike | None = None,
    fonly: PathLike | None = None,
    label: PathLike | None = None,
    lonly: PathLike | None = None,
    read: tuple[VolumeLike, VolumeLike] | None = None,
    longitudinal: tuple[VolumeLike, VolumeLike] | None = None,
    write: tuple[PathLike, PathLike] | None = None,
    control_points: PathLike | bool = False,
    monkey: bool = False,
    seed: int | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriNormalizeResult:
    """FreeSurfer's ``mri_normalize``: brings a head's white matter to an intensity of 110 everywhere.

    Voxels of white matter are found (control points), the bias between them and 110 is spread over
    the volume and smoothed, and the volume is multiplied by it. recon-all runs it twice in its
    classic stream: on ``nu.mgz``, which gives ``T1.mgz``, and with the subcortical labels and the
    brain mask on ``norm.mgz``, which gives ``brain.mgz``.

    Parameters
    ----------
    image
        The head; the volume of ``orig.mgz`` without its slow variation of intensity in recon-all.
    output
        The volume of 110, of bytes. Without a name it comes back in memory.
    mprage
        ``-mprage``. The scan is an MP-RAGE like MGH's: gray matter is dark, so points up to 15
        below 110 are taken.
    washu_mprage
        ``-washu_mprage``. The scan is an MP-RAGE like Washington University's: points up to 22
        below 110 are taken.
    t1
        ``-T1``. The scan has T1 contrast.
    t2
        ``-T2``. The scan has T2 or proton-density contrast.
    aseg
        ``-aseg``. The subcortical labels, which say where white matter is; no slice-wise step is
        run then.
    mask
        ``-mask``. Voxels where this volume is 0 are left out.
    noskull
        ``-noskull``. The head has no skull any more.
    max_gradient
        ``-g``. The slice-wise step's largest change of intensity from slice to slice (1).
    passes
        ``-n``. The passes over the volume (2).
    above
        ``-a``. How far above 110 a control point's intensity may be (25).
    below
        ``-b``. How far below 110 a control point's intensity may be (10).
    prune
        ``-p``. Points far from the others in intensity are taken away again (1), or not (0).
    no1d
        ``-no1d``. No slice-wise step first.
    sigma
        ``-sigma``. The width of the smoothing of the bias, in voxels (8).
    gentle
        ``-gentle``. Gentler passes over the volume.
    gentle_cp
        ``-gentle-cp``, ``-no-gentle-cp``. The gentle pass takes the control points of a file into
        account (it does).
    snr
        ``-snr``, ``-nosnr``. Each control point weighs by the signal to noise around it (it does
        not).
    conform
        ``-conform``, ``-noconform``. The volume first put on recon-all's grid, 256³ voxels of 1 mm
        (it is not).
    nonmax_suppress
        ``-nonmax_suppress``. Of neighbouring control points only the one farthest from the boundary
        stays (1), or all (0).
    min_dist
        ``-min_dist``. With surfaces: how far from the boundary a control point must be, in mm
        (2.5).
    erode
        ``-erode``. With surfaces: how many voxels their inside is shrunk by (0).
    surfaces
        ``-surface``. A surface of the white matter and the transform from it to the volume
        (``"identity.nofile"``: none is needed); the control points are the voxels inside it. At
        most ten. As many as wanted.
    interior
        ``-interior``. The white surfaces of the two hemispheres: what is inside them becomes a
        control point.
    atlas
        ``-atlas``. A labelled atlas (``.gca``), the transform to it, and how far from its brain a
        point may be, in voxels.
    renorm
        ``-renorm``. The control points are the voxels that are 110 in this volume.
    checknorm
        ``-checknorm``. A volume and a range: points out of the range in it are no control points.
    mask_orig
        ``-mask_orig``. A volume and a threshold: points below it in that volume are no control
        points.
    mask_sigma
        ``-mask_sigma``. Points where the volume, smoothed by the first number (mm), is below the
        second are no control points.
    grad
        ``-grad``. Points where the gradient is above this are no control points.
    control_file
        ``-f``. Control points a person placed (``control.dat``), beside those found.
    fonly
        ``-fonly``. A person's control points alone; no slice-wise step.
    label
        ``-label``. The vertices of this label as control points, beside those found.
    lonly
        ``-lonly``. The vertices of this label alone; no slice-wise step.
    read
        ``-r``. The control points and the bias of an earlier run, read instead of found.
    longitudinal
        ``-l``. The same for the longitudinal stream; no slice-wise step.
    write
        ``-w``. Two volumes to write, the control points and the bias.
    control_points
        ``-C``. The control points, as a volume. ``True``: in memory.
    monkey
        ``-monkey``. No slice-wise step, one pass: give the control points with ``control_file``.
    seed
        ``-seed``. The seed of the random numbers (recon-all's is 1234); without it the clock's, as
        FreeSurfer's.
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
    MriNormalizeResult
        The volume of 110 (``output``), and the control points when they are asked for. A failure
        raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriNormalizeResult, locals())
