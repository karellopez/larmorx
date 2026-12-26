# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_fwhm.toml: edit that.
"""``lx.freesurfer.mri_fwhm``: FreeSurfer 8.2.0's ``mri_fwhm``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, VolumeLike
from larmorx.image import Image

__all__ = ["MriFwhmResult", "mri_fwhm"]

PROGRAM = Program(
    "mri_fwhm",
    (
        Argument("image", "--i", "volume", main=True),
        Argument("output", "--o", "volume", out=True),
        Argument("smooth_only", "--smooth-only", "flag"),
        Argument("fwhm", "--fwhm", "float"),
        Argument("gstd", "--gstd", "float"),
        Argument("fwhmc", "--fwhmc", "float"),
        Argument("fwhmr", "--fwhmr", "float"),
        Argument("fwhms", "--fwhms", "float"),
        Argument("fwhmf", "--fwhmf", "float"),
        Argument("to_fwhm", "--to-fwhm", "float"),
        Argument("to_gstd", "--to-gstd", "float"),
        Argument("to_fwhm_tol", "--to-fwhm-tol", "float"),
        Argument("to_fwhm_nmax", "--to-fwhm-nmax", "int"),
        Argument("to_fwhm_file", "--to-fwhm-file", "text", out=True),
        Argument("g2", "--g2", "float float"),
        Argument("g2c", "--g2c", "float float"),
        Argument("g2r", "--g2r", "float float"),
        Argument("g2s", "--g2s", "float float"),
        Argument("median", "--median", "int"),
        Argument("mb_rad", "--mb-rad", "float float"),
        Argument("mb_tan", "--mb-tan", "float float"),
        Argument("mask", "--mask", "volume"),
        Argument("mask_thresh", "--mask-thresh", "float"),
        Argument("auto_mask", "--auto-mask", "float"),
        Argument("mask_inv", "--mask-inv", "flag"),
        Argument("nerode", "--nerode", "int"),
        Argument("out_mask", "--out-mask", "volume", out=True),
        Argument("detrend", "--detrend", "int"),
        Argument("regressors", "--X", "file"),
        Argument("sqr", "--sqr", "flag"),
        Argument("inorm", "--inorm", "flag"),
        Argument("save_detrended", "--save-detrended", "flag"),
        Argument("save_unmasked", "--save-unmasked", "flag"),
        Argument("summary", "--sum", "text", out=True),
        Argument("dat", "--dat", "text", out=True),
        Argument("fwhmdat", "--fwhmdat", "text", out=True),
        Argument("fwhmvolmn", "--fwhmvolmn", "text", out=True),
        Argument("fwhmvol", "--fwhmvol", "volume", out=True),
        Argument("ar1", "--ar1", "volume", out=True),
        Argument("ar1red", "--ar1red", "volume", out=True),
        Argument("ar_n", "--arN", "int volume", out=True),
        Argument("ar2", "--ar2", "flag"),
        Argument("sum_of_squares", "--sum2", "text", out=True, instead=True),
        Argument("synth", "--synth", "flag", off="--nosynth"),
        Argument("synth_frames", "--synth-frames", "int"),
        Argument("seed", "--seed", "int"),
        Argument("tr", "--tr", "float"),
        Argument("nframesmin", "--nframesmin", "int"),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriFwhmResult(ProgramResult):
    """What :func:`mri_fwhm` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The smoothed volumes.
    to_fwhm_file
        What was tried.
    out_mask
        The mask that was used.
    summary
        The whole report.
    dat
        The width (mm).
    fwhmdat
        The three axes' widths.
    fwhmvolmn
        The means of the map of the widths.
    fwhmvol
        The width at each voxel, a frame for each axis.
    ar1
        The likeness of each voxel to its six neighbours.
    ar1red
        Its mean along each axis.
    ar_n
        The likeness at 0 to so many voxels' distance.
    sum_of_squares
        The sum of the squares of all voxels, and nothing else.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path | None
    to_fwhm_file: str | Path | None
    out_mask: Image | Path | None
    summary: str | Path | None
    dat: str | Path | None
    fwhmdat: str | Path | None
    fwhmvolmn: str | Path | None
    fwhmvol: Image | Path | None
    ar1: Image | Path | None
    ar1red: Image | Path | None
    ar_n: Image | Path | None
    sum_of_squares: str | Path | None


def mri_fwhm(
    image: VolumeLike,
    *,
    output: PathLike | bool = False,
    smooth_only: bool = False,
    fwhm: float | None = None,
    gstd: float | None = None,
    fwhmc: float | None = None,
    fwhmr: float | None = None,
    fwhms: float | None = None,
    fwhmf: float | None = None,
    to_fwhm: float | None = None,
    to_gstd: float | None = None,
    to_fwhm_tol: float | None = None,
    to_fwhm_nmax: int | None = None,
    to_fwhm_file: PathLike | bool = False,
    g2: tuple[float, float] | None = None,
    g2c: tuple[float, float] | None = None,
    g2r: tuple[float, float] | None = None,
    g2s: tuple[float, float] | None = None,
    median: int | None = None,
    mb_rad: tuple[float, float] | None = None,
    mb_tan: tuple[float, float] | None = None,
    mask: VolumeLike | None = None,
    mask_thresh: float | None = None,
    auto_mask: float | None = None,
    mask_inv: bool = False,
    nerode: int | None = None,
    out_mask: PathLike | bool = False,
    detrend: int | None = None,
    regressors: PathLike | None = None,
    sqr: bool = False,
    inorm: bool = False,
    save_detrended: bool = False,
    save_unmasked: bool = False,
    summary: PathLike | bool = False,
    dat: PathLike | bool = False,
    fwhmdat: PathLike | bool = False,
    fwhmvolmn: PathLike | bool = False,
    fwhmvol: PathLike | bool = False,
    ar1: PathLike | bool = False,
    ar1red: PathLike | bool = False,
    ar_n: tuple[int] | tuple[int, PathLike] | None = None,
    ar2: bool = False,
    sum_of_squares: PathLike | bool = False,
    synth: bool | None = None,
    synth_frames: int | None = None,
    seed: int | None = None,
    tr: float | None = None,
    nframesmin: int | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriFwhmResult:
    """FreeSurfer's ``mri_fwhm``: measures how smooth a series of volumes is, or smooths a volume by a
    Gaussian or to a wanted smoothness.

    The smoothness is the width at half its height of the Gaussian that would give noise the
    likeness between neighbours that is found in the images over time, along each axis. Give one of
    the reports (``dat``, ``summary``, ...) for a measurement, or ``output`` with ``fwhm`` or
    ``to_fwhm`` for a smoothed volume.

    Parameters
    ----------
    image
        ``--i``. The volumes, a frame for each time.
    output
        ``--o``. The smoothed volumes. ``True``: in memory.
    smooth_only
        ``--smooth-only``. Smooths and measures nothing.
    fwhm
        ``--fwhm``. Smooths by a Gaussian of this width (mm).
    gstd
        ``--gstd``. The same by its standard deviation (mm).
    fwhmc
        ``--fwhmc``. Smooths along the first axis alone, by this width.
    fwhmr
        ``--fwhmr``. Along the second one.
    fwhms
        ``--fwhms``. Along the third one.
    fwhmf
        ``--fwhmf``. Smooths over the frames, by this width in units of the repetition time.
    to_fwhm
        ``--to-fwhm``. Smooths until the volumes are this smooth (mm).
    to_gstd
        ``--to-gstd``. The same by the standard deviation.
    to_fwhm_tol
        ``--to-fwhm-tol``. How close to it (0.5 mm).
    to_fwhm_nmax
        ``--to-fwhm-nmax``. After how many tries at most (20).
    to_fwhm_file
        ``--to-fwhm-file``. What was tried. ``True``: in memory.
    g2
        ``--g2``. Smooths by two Gaussians: how much the first one counts, and the second one's
        width.
    g2c
        ``--g2c``. The same along the first axis alone.
    g2r
        ``--g2r``. Along the second one.
    g2s
        ``--g2s``. Along the third one.
    median
        ``--median``. The middle value of so many voxels along each axis, instead.
    mb_rad
        ``--mb-rad``. Blurs along the radius, as a head's nodding does: how much, and how it grows
        with the distance.
    mb_tan
        ``--mb-tan``. The same across the radius.
    mask
        ``--mask``. Measures inside this mask.
    mask_thresh
        ``--mask-thresh``. Its voxels above this count (0.5).
    auto_mask
        ``--auto-mask``. Makes the mask: where the mean image lies above this part of its own mean.
    mask_inv
        ``--mask-inv``. The mask's other side.
    nerode
        ``--nerode``. Makes the mask smaller by so many voxels.
    out_mask
        ``--out-mask``. The mask that was used. ``True``: in memory.
    detrend
        ``--detrend``. Takes the mean (0), a straight line (1) or a curve (2) out of each voxel's
        course.
    regressors
        ``--X``. Takes these courses out instead, a matrix in MATLAB's old format.
    sqr
        ``--sqr``. Squares the volumes first.
    inorm
        ``--inorm``. Brings the mask's voxels to a mean of 0 and a deviation of 1, when smoothing.
    save_detrended
        ``--save-detrended``. The volumes that are written lack the trend too.
    save_unmasked
        ``--save-unmasked``. They are smoothed without the mask.
    summary
        ``--sum``. The whole report. ``True``: in memory.
    dat
        ``--dat``. The width (mm). ``True``: in memory.
    fwhmdat
        ``--fwhmdat``. The three axes' widths. ``True``: in memory.
    fwhmvolmn
        ``--fwhmvolmn``. The means of the map of the widths. ``True``: in memory.
    fwhmvol
        ``--fwhmvol``. The width at each voxel, a frame for each axis. ``True``: in memory.
    ar1
        ``--ar1``. The likeness of each voxel to its six neighbours. ``True``: in memory.
    ar1red
        ``--ar1red``. Its mean along each axis. ``True``: in memory.
    ar_n
        ``--arN``. The likeness at 0 to so many voxels' distance. With a file's name as one value
        more it is written there, else it comes back in memory.
    ar2
        ``--ar2``. Prints the likeness at two voxels' distance.
    sum_of_squares
        ``--sum2``. The sum of the squares of all voxels, and nothing else. ``True``: in memory.
    synth
        ``--synth``, ``--nosynth``. Noise on the volumes' grid instead of the volumes.
    synth_frames
        ``--synth-frames``. So many frames of it.
    seed
        ``--seed``. Its seed.
    tr
        ``--tr``. The repetition time (ms), in place of the header's.
    nframesmin
        ``--nframesmin``. Fewer frames than this are refused (10).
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
    MriFwhmResult
        The smoothed volume (``output``), and the reports and maps that were asked for. A failure
        raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriFwhmResult, locals())
