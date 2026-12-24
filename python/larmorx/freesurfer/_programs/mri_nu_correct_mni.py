# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_nu_correct.mni.toml: edit that.
"""``lx.freesurfer.mri_nu_correct_mni``: FreeSurfer 8.2.0's ``mri_nu_correct.mni``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, VolumeLike
from larmorx.image import Image

__all__ = ["MriNuCorrectMniResult", "mri_nu_correct_mni"]

PROGRAM = Program(
    "mri_nu_correct.mni",
    (
        Argument("image", "--i", "volume", main=True),
        Argument("output", "--o", "volume", out=True, main=True),
        Argument("ants_n4", "--ants-n4", "flag", off="--no-ants-n4"),
        Argument("mask", "--mask", "volume"),
        Argument("mask_dilate", "--mask-dilate", "int"),
        Argument("uchar", "--uchar", "file"),
        Argument("ants_no_char", "--ants-no-char", "flag"),
        Argument(
            "ants_n4_replace_zeros",
            "--ants-n4-replace-zeros",
            "flag",
            off="--no-ants-n4-replace-zeros",
        ),
        Argument("rescale", "--rescale", "flag", off="--no-rescale"),
        Argument("float", "--float", "flag", off="--no-float"),
        Argument("cm", "--cm", "flag"),
        Argument("repetitions", "--n", "int"),
        Argument("proto_iters", "--proto-iters", "int"),
        Argument("stop", "--stop", "float"),
        Argument("distance", "--distance", "float"),
        Argument("fwhm", "--fwhm", "float"),
        Argument("shrink", "--shrink", "int"),
        Argument("lambda_", "--lambda", "float"),
        Argument("log", "--log", "file"),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriNuCorrectMniResult(ProgramResult):
    """What :func:`mri_nu_correct_mni` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The corrected head. The script's log is written beside it.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path


def mri_nu_correct_mni(
    image: VolumeLike,
    output: PathLike | None = None,
    *,
    ants_n4: bool | None = None,
    mask: VolumeLike | None = None,
    mask_dilate: int | None = None,
    uchar: PathLike | None = None,
    ants_no_char: bool = False,
    ants_n4_replace_zeros: bool | None = None,
    rescale: bool | None = None,
    float: bool | None = None,
    cm: bool = False,
    repetitions: int | None = None,
    proto_iters: int | None = None,
    stop: float | None = None,
    distance: float | None = None,
    fwhm: float | None = None,
    shrink: int | None = None,
    lambda_: float | None = None,
    log: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriNuCorrectMniResult:
    """FreeSurfer's ``mri_nu_correct.mni``: takes the slow variation of intensity out of a head, with
    ANTs' N4, and keeps its mean.

    A script of FreeSurfer's around ``AntsN4BiasFieldCorrectionFs``, ``mri_binarize``,
    ``mri_concat``, ``fscalc`` and ``mri_make_uchar``, which run here in one process. recon-all runs
    it on ``orig.mgz``, which gives ``orig_nu.mgz`` for the Talairach step, and with that step's
    transform (``uchar``), which gives ``nu.mgz``.

    Parameters
    ----------
    image
        ``--i``. The head.
    output
        ``--o``. The corrected head. The script's log is written beside it. Without a name it comes
        back in memory.
    ants_n4
        ``--ants-n4``, ``--no-ants-n4``. ANTs' N4, as recon-all calls it. Without it the script asks
        for MNI's ``nu_correct``, a program of its own that FreeSurfer does not bring any more.
    mask
        ``--mask``. A mask: the variation is measured where it is not 0.
    mask_dilate
        ``--mask-dilate``. Grows the mask by so many voxels first.
    uchar
        ``--uchar``. The transform to Talairach space (``talairach.xfm``): the result as bytes,
        white matter near 110, from the voxels near the brain's centre.
    ants_no_char
        ``--ants-no-char``. N4's result is not made of bytes.
    ants_n4_replace_zeros
        ``--ants-n4-replace-zeros``, ``--no-ants-n4-replace-zeros``. Zeros of the head become small
        random numbers for N4 (they do not).
    rescale
        ``--rescale``, ``--no-rescale``. Gives the result the head's mean intensity (it does).
    float
        ``--float``, ``--no-float``. Computes with 32-bit numbers (it does).
    cm
        ``--cm``. Keeps the head's smallest voxel size where the steps put it on recon-all's grid.
    repetitions
        ``--n``. The repetitions of MNI's program (1).
    proto_iters
        ``--proto-iters``. The iterations of MNI's program.
    stop
        ``--stop``. The threshold at which MNI's program stops.
    distance
        ``--distance``. The distance between the points of its spline, in mm.
    fwhm
        ``--fwhm``. The width of its deconvolution.
    shrink
        ``--shrink``. How much smaller it makes the head.
    lambda_
        ``--lambda``. The smoothness of its spline.
    log
        ``--log``. The log's name (``mri_nu_correct.mni.log`` beside the output).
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
    MriNuCorrectMniResult
        The corrected head (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MriNuCorrectMniResult, locals())
