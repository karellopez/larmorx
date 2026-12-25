# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_volsynth.toml: edit that.
"""``lx.freesurfer.mri_volsynth``: FreeSurfer 8.2.0's ``mri_volsynth``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
from typing import Literal

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import (
    Argument,
    PathLike,
    Program,
    ProgramResult,
    SurfaceLike,
    VolumeLike,
)
from larmorx.image import Image

__all__ = ["MriVolsynthResult", "mri_volsynth"]

PROGRAM = Program(
    "mri_volsynth",
    (
        Argument("template", "--template", "volume"),
        Argument("output", "--o", "volume", out=True, main=True),
        Argument("dim", "--dim", "int int int int"),
        Argument("dim_surf", "--dim-surf", "surface"),
        Argument("nframes", "--nframes", "int"),
        Argument("res", "--res", "float float float float"),
        Argument("vox_size", "--vox-size", "float float float"),
        Argument("tr", "--tr", "float"),
        Argument("cdircos", "--cdircos", "float float float"),
        Argument("rdircos", "--rdircos", "float float float"),
        Argument("sdircos", "--sdircos", "float float float"),
        Argument("c_ras", "--c_ras", "float float float"),
        Argument("p0", "--p0", "float float float"),
        Argument("pdf", "--pdf", "str"),
        Argument("seed", "--seed", "int"),
        Argument("seedfile", "--seedfile", "file"),
        Argument("gmean", "--gmean", "float"),
        Argument("gstd", "--gstd", "float"),
        Argument("dof", "--dof", "int"),
        Argument("dof_num", "--dof-num", "int"),
        Argument("val_a", "--val-a", "float"),
        Argument("val_b", "--val-b", "float"),
        Argument("vox_radius", "--vox-radius", "float"),
        Argument("mm_radius", "--mm-radius", "float"),
        Argument("sphere_center", "--sphere-center", "int int int"),
        Argument("delta_crsf", "--delta-crsf", "int int int int"),
        Argument("delta_val", "--delta-val", "float"),
        Argument("delta_val_off", "--delta-val-off", "float"),
        Argument("bb", "--bb", "int int int int int int"),
        Argument("checker", "--checker", "flag"),
        Argument("grid", "--grid", "int int int"),
        Argument("cube", "--cube", "float"),
        Argument("fwhm", "--fwhm", "float"),
        Argument("fft", "--fft", "flag"),
        Argument("rescale", "--rescale", "flag", off="--norescale"),
        Argument("nogmnnorm", "--nogmnnorm", "flag"),
        Argument("hsc", "--hsc", "float float"),
        Argument("offset", "--offset", "flag"),
        Argument("offset_mid", "--offset-mid", "flag"),
        Argument("spike", "--spike", "int"),
        Argument("abs", "--abs", "flag"),
        Argument("precision", "--precision", "str", choices=("uchar", "short", "int", "float")),
        Argument("ctab", "--ctab", "file"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriVolsynthResult(ProgramResult):
    """What :func:`mri_volsynth` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The volume.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path


def mri_volsynth(
    template: VolumeLike | None = None,
    output: PathLike | None = None,
    *,
    dim: tuple[int, int, int, int] | None = None,
    dim_surf: SurfaceLike | None = None,
    nframes: int | None = None,
    res: tuple[float, float, float, float] | None = None,
    vox_size: tuple[float, float, float] | None = None,
    tr: float | None = None,
    cdircos: tuple[float, float, float] | None = None,
    rdircos: tuple[float, float, float] | None = None,
    sdircos: tuple[float, float, float] | None = None,
    c_ras: tuple[float, float, float] | None = None,
    p0: tuple[float, float, float] | None = None,
    pdf: str | None = None,
    seed: int | None = None,
    seedfile: PathLike | None = None,
    gmean: float | None = None,
    gstd: float | None = None,
    dof: int | None = None,
    dof_num: int | None = None,
    val_a: float | None = None,
    val_b: float | None = None,
    vox_radius: float | None = None,
    mm_radius: float | None = None,
    sphere_center: tuple[int, int, int] | None = None,
    delta_crsf: tuple[int, int, int, int] | None = None,
    delta_val: float | None = None,
    delta_val_off: float | None = None,
    bb: tuple[int, int, int, int, int, int] | None = None,
    checker: bool = False,
    grid: tuple[int, int, int] | None = None,
    cube: float | None = None,
    fwhm: float | None = None,
    fft: bool = False,
    rescale: bool | None = None,
    nogmnnorm: bool = False,
    hsc: tuple[float, float] | None = None,
    offset: bool = False,
    offset_mid: bool = False,
    spike: int | None = None,
    abs: bool = False,
    precision: Literal["uchar", "short", "int", "float"] | None = None,
    ctab: PathLike | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriVolsynthResult:
    """FreeSurfer's ``mri_volsynth``: makes a volume of random numbers of a chosen distribution, or of
    a known shape: a sphere, a cube, a grid, a single voxel.

    The grid is that of a ``template``, or is said by ``dim`` and ``res``. ``pdf`` names what fills
    it. The random numbers come from ``seed``; without one every run gives others. recon-all's
    ``mri_volsynth`` calls make volumes of ones, for masks.

    Parameters
    ----------
    template
        ``--template``. The volume whose grid it gets.
    output
        ``--o``. The volume. Without a name it comes back in memory.
    dim
        ``--dim``. The voxels along the three axes, and the frames.
    dim_surf
        ``--dim-surf``. As many voxels as this surface has vertices, in one row.
    nframes
        ``--nframes``. The frames.
    res
        ``--res``. The voxels' sides in mm, and the repetition time (1, 1, 1, 2).
    vox_size
        ``--vox-size``. The voxels' sides, with the template's extent in mm kept.
    tr
        ``--tr``. The repetition time, in ms.
    cdircos
        ``--cdircos``. The direction of the first axis (1, 0, 0).
    rdircos
        ``--rdircos``. Of the second (0, 1, 0).
    sdircos
        ``--sdircos``. Of the third (0, 0, 1).
    c_ras
        ``--c_ras``. The centre (0, 0, 0).
    p0
        ``--p0``. The first voxel's place instead.
    pdf
        ``--pdf``. What fills it (``gaussian``): random numbers ``uniform``, ``chi2``, ``z``, ``t``
        or ``F``; ``const`` (the value ``val_a``), ``sphere``, ``delta`` (one voxel), ``voxcrs``
        (each voxel's own indices), ...; the specification lists all.
    seed
        ``--seed``. The seed of the random numbers; the clock's without it.
    seedfile
        ``--seedfile``. The seed is written to this file.
    gmean
        ``--gmean``. The normal numbers' mean (0).
    gstd
        ``--gstd``. Their standard deviation (1).
    dof
        ``--dof``. The degrees of freedom of ``t``, and of ``F``'s denominator (20).
    dof_num
        ``--dof-num``. Of ``F``'s numerator (2).
    val_a
        ``--val-a``. The value of a shape (1).
    val_b
        ``--val-b``. The value around it (0).
    vox_radius
        ``--vox-radius``. The sphere's radius, in voxels.
    mm_radius
        ``--mm-radius``. The same in mm.
    sphere_center
        ``--sphere-center``. The sphere's centre, as a voxel.
    delta_crsf
        ``--delta-crsf``. The single voxel, and its frame.
    delta_val
        ``--delta-val``. Its value (1).
    delta_val_off
        ``--delta-val-off``. The other voxels' (0).
    bb
        ``--bb``. A box: its first voxel, and its sides.
    checker
        ``--checker``. A checkerboard.
    grid
        ``--grid``. Lines every so many voxels along each axis (8, 8, 2).
    cube
        ``--cube``. The middle and the eight corners of a cube of so many mm.
    fwhm
        ``--fwhm``. Smooths it, by so many mm.
    fft
        ``--fft``. Smooths by Fourier transforms.
    rescale
        ``--rescale``, ``--norescale``. Brings the values back to their mean and standard deviation
        after that (it does).
    nogmnnorm
        ``--nogmnnorm``. The smoothing's weights as they are, not with a sum of 1.
    hsc
        ``--hsc``. Multiplies each frame by a number drawn between these two.
    offset
        ``--offset``. Adds the template's first frame to every frame.
    offset_mid
        ``--offset-mid``. Adds its middle frame.
    spike
        ``--spike``. Sets this frame to 1e9.
    abs
        ``--abs``. The absolute values.
    precision
        ``--precision``. The type (``float``).
    ctab
        ``--ctab``. The output gets this table of names and colours.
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
    MriVolsynthResult
        The volume (``output``). A failure raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriVolsynthResult, locals())
