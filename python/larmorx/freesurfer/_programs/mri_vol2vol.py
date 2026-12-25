# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_vol2vol.toml: edit that.
"""``lx.freesurfer.mri_vol2vol``: FreeSurfer 8.2.0's ``mri_vol2vol``."""

from __future__ import annotations

from collections.abc import Sequence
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
    TransformLike,
    VolumeLike,
)
from larmorx.image import Image

__all__ = ["MriVol2volResult", "mri_vol2vol"]

PROGRAM = Program(
    "mri_vol2vol",
    (
        Argument("moving", "--mov", "volume", main=True),
        Argument("target", "--targ", "volume"),
        Argument("output", "--o", "volume", out=True, main=True),
        Argument("reg", "--reg", "transform"),
        Argument("lta", "--lta", "file"),
        Argument("lta_inv", "--lta-inv", "file"),
        Argument("fsl", "--fsl", "file*"),
        Argument("xfm", "--xfm", "file"),
        Argument("regheader", "--regheader", "flag"),
        Argument("mni152reg", "--mni152reg", "flag"),
        Argument("subject", "--s", "str"),
        Argument("subject_name", "--subject", "str"),
        Argument("inv", "--inv", "flag"),
        Argument("tal", "--tal", "flag"),
        Argument("talres", "--talres", "int"),
        Argument("talxfm", "--talxfm", "str"),
        Argument("fstarg", "--fstarg", "str*"),
        Argument("rot", "--rot", "float float float"),
        Argument("trans", "--trans", "float float float"),
        Argument("shear", "--shear", "float float float"),
        Argument("reg_final", "--reg-final", "file"),
        Argument("save_reg", "--save-reg", "flag", off="--no-save-reg"),
        Argument("interp", "--interp", "str", choices=("trilinear", "nearest", "sinc", "cubic")),
        Argument(
            "precision", "--precision", "str", choices=("uchar", "short", "int", "long", "float")
        ),
        Argument("keep_precision", "--keep-precision", "flag"),
        Argument("no_resample", "--no-resample", "flag"),
        Argument("no_resample_scale", "--no-resample-scale", "int"),
        Argument("fill_average", "--fill-average", "flag"),
        Argument("fill_conserve", "--fill-conserve", "flag"),
        Argument("fill_upsample", "--fill-upsample", "int"),
        Argument("downsample", "--downsample", "int int int"),
        Argument("crop", "--crop", "float"),
        Argument("slice_crop", "--slice-crop", "int int"),
        Argument("slice_reverse", "--slice-reverse", "flag"),
        Argument("slice_bias", "--slice-bias", "float"),
        Argument("mul", "--mul", "float"),
        Argument("voxel_shift_map", "--vsm", "volume"),
        Argument("vsm_pedir", "--vsm-pedir", "int"),
        Argument("vsm_reg", "--vsm-reg", "file"),
        Argument("new", "--new", "flag"),
        Argument("morph", "--morph", "flag"),
        Argument("m3z", "--m3z", "str"),
        Argument("inv_morph", "--inv-morph", "flag"),
        Argument("m3z_is_a_file", "--noDefM3zPath", "flag"),
        Argument("filter", "--filter", "flag"),
        Argument("displacement", "--disp", "volume", out=True),
        Argument("cost", "--cost", "file"),
        Argument("soap", "--soap", "volume int"),
        Argument("synth", "--synth", "flag"),
        Argument("seed", "--seed", "int"),
        Argument("delta", "--delta", "flag"),
        Argument("kernel", "--kernel", "flag"),
        Argument("mr", "--mr", "flag", off="--nomr"),
        Argument("ctab", "--ctab", "file"),
        Argument("copy_ctab", "--copy-ctab", "flag"),
        Argument("vg_thresh", "--vg-thresh", "float"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriVol2volResult(ProgramResult):
    """What :func:`mri_vol2vol` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The resampled volume.
    displacement
        How far the transform moves each voxel, in mm.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path
    displacement: Image | Path | None


def mri_vol2vol(
    moving: VolumeLike,
    target: VolumeLike | None = None,
    output: PathLike | None = None,
    *,
    reg: TransformLike | None = None,
    lta: PathLike | None = None,
    lta_inv: PathLike | None = None,
    fsl: Sequence[PathLike] | None = None,
    xfm: PathLike | None = None,
    regheader: bool = False,
    mni152reg: bool = False,
    subject: str | None = None,
    subject_name: str | None = None,
    inv: bool = False,
    tal: bool = False,
    talres: int | None = None,
    talxfm: str | None = None,
    fstarg: Sequence[str] | None = None,
    rot: tuple[float, float, float] | None = None,
    trans: tuple[float, float, float] | None = None,
    shear: tuple[float, float, float] | None = None,
    reg_final: PathLike | None = None,
    save_reg: bool | None = None,
    interp: Literal["trilinear", "nearest", "sinc", "cubic"] | None = None,
    precision: Literal["uchar", "short", "int", "long", "float"] | None = None,
    keep_precision: bool = False,
    no_resample: bool = False,
    no_resample_scale: int | None = None,
    fill_average: bool = False,
    fill_conserve: bool = False,
    fill_upsample: int | None = None,
    downsample: tuple[int, int, int] | None = None,
    crop: float | None = None,
    slice_crop: tuple[int, int] | None = None,
    slice_reverse: bool = False,
    slice_bias: float | None = None,
    mul: float | None = None,
    voxel_shift_map: VolumeLike | None = None,
    vsm_pedir: int | None = None,
    vsm_reg: PathLike | None = None,
    new: bool = False,
    morph: bool = False,
    m3z: str | None = None,
    inv_morph: bool = False,
    m3z_is_a_file: bool = False,
    filter: bool = False,
    displacement: PathLike | bool = False,
    cost: PathLike | None = None,
    soap: tuple[VolumeLike, int] | None = None,
    synth: bool = False,
    seed: int | None = None,
    delta: bool = False,
    kernel: bool = False,
    mr: bool | None = None,
    ctab: PathLike | None = None,
    copy_ctab: bool = False,
    vg_thresh: float | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriVol2volResult:
    """FreeSurfer's ``mri_vol2vol``: resamples a volume onto the grid of another one through a
    registration, an affine transform or a warp of recon-all's.

    It takes a registration in FreeSurfer's, FSL's or MNI's formats, or the two volumes' scanner
    coordinates (``regheader``). With ``inv`` the target is resampled onto the moving volume's grid
    instead. It can also leave the voxels as they are and rewrite the header alone
    (``no_resample``), fill larger voxels with the average of smaller ones (``fill_average``), or
    carry a volume through recon-all's warp to its atlas (``morph``) and back (``inv_morph``).

    ``bbregister`` and FreeSurfer 8's scripts run it.

    Parameters
    ----------
    moving
        ``--mov``. The volume that is resampled.
    target
        ``--targ``. The volume whose grid it gets.
    output
        ``--o``. The resampled volume. Without a name it comes back in memory.
    reg
        ``--reg``. The registration from the moving volume to the target: a ``register.dat`` or an
        LTA.
    lta
        ``--lta``. The same, an LTA file (``.lta``).
    lta_inv
        ``--lta-inv``. An LTA file of the other direction.
    fsl
        ``--fsl``. FSL's matrix; with a second one, the first without the second's part.
    xfm
        ``--xfm``. MNI's ``.xfm``, between scanner coordinates.
    regheader
        ``--regheader``. The two volumes' scanner coordinates are the same.
    mni152reg
        ``--mni152reg``. The registration of MNI152's 2 mm template to ``fsaverage``; the template
        of ``FSLDIR`` is the target.
    subject
        ``--s``. The subject; the moving volume is on its grid.
    subject_name
        ``--subject``. The subject's name alone.
    inv
        ``--inv``. The target is resampled onto the moving volume's grid.
    tal
        ``--tal``. Resamples to Talairach space, through the subject's transform.
    talres
        ``--talres``. Its voxels: 1 or 2 mm.
    talxfm
        ``--talxfm``. That transform's name (``talairach.xfm``).
    fstarg
        ``--fstarg``. The target is the subject's volume: its name, or an empty list for
        ``orig.mgz``.
    rot
        ``--rot``. Rotations applied after the registration, in degrees.
    trans
        ``--trans``. Translations applied after it, in mm.
    shear
        ``--shear``. Shears applied after it.
    reg_final
        ``--reg-final``. The registration with those, written to this file.
    save_reg
        ``--save-reg``, ``--no-save-reg``. Writes the output's registration beside it.
    interp
        ``--interp``. How a value between voxels is made (``trilinear``).
    precision
        ``--precision``. The output's type (``float``).
    keep_precision
        ``--keep-precision``. The moving volume's type.
    no_resample
        ``--no-resample``. The voxels stay as they are and the header alone is changed.
    no_resample_scale
        ``--no-resample-scale``. The same, and whether the voxels' sizes may change in the header
        (1) or not (0).
    fill_average
        ``--fill-average``. Each output voxel is the average of the moving voxels in it.
    fill_conserve
        ``--fill-conserve``. Each output voxel is their sum.
    fill_upsample
        ``--fill-upsample``. Each moving voxel is cut into so many along each side for that (2).
    downsample
        ``--downsample``. Joins so many voxels along each axis into one, by their average.
    crop
        ``--crop``. Without a target: the box around the moving volume's voxels above 0, with voxels
        smaller by this factor.
    slice_crop
        ``--slice-crop``. The slices from the first to the second alone.
    slice_reverse
        ``--slice-reverse``. The slices in the reverse order.
    slice_bias
        ``--slice-bias``. A brightness that changes along the slices (1).
    mul
        ``--mul``. Every value times this number.
    voxel_shift_map
        ``--vsm``. A voxel-shift map: the volume's distortion is corrected while it is read.
    vsm_pedir
        ``--vsm-pedir``. The axis of that map: 1, 2 (it is) or 3, negative for the other direction.
    vsm_reg
        ``--vsm-reg``. The registration of that map to the volume.
    new
        ``--new``. The second way to resample, which knows voxel-shift maps.
    morph
        ``--morph``. Through the subject's warp onto its atlas.
    m3z
        ``--m3z``. That warp's name (``talairach.m3z``).
    inv_morph
        ``--inv-morph``. Through the warp the other way: from the atlas to the subject.
    m3z_is_a_file
        ``--noDefM3zPath``. The warp's name is a file's, not one of the subject's folder.
    filter
        ``--filter``. Each voxel of a warped segmentation gets the commonest label around it.
    displacement
        ``--disp``. How far the transform moves each voxel, in mm. ``True``: in memory.
    cost
        ``--cost``. A number for how well gray and white matter differ in the result is added to
        this text file.
    soap
        ``--soap``. Fills the volume from the voxels where this one is not 0, by averaging
        neighbours so many times.
    synth
        ``--synth``. Noise instead of the moving volume's values.
    seed
        ``--seed``. The seed of that noise.
    delta
        ``--delta``. Writes how far each voxel moves instead of the volume.
    kernel
        ``--kernel``. Writes each voxel's eight trilinear weights instead of the volume.
    mr
        ``--mr``, ``--nomr``. The output keeps the target's echo and repetition times.
    ctab
        ``--ctab``. The output gets this table of names and colours.
    copy_ctab
        ``--copy-ctab``. The output gets the moving volume's table.
    vg_thresh
        ``--vg-thresh``. How far two volumes' geometries may differ and count as the same (0.001).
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
    MriVol2volResult
        The volume on its new grid (``output``). A failure raises :class:`RuntimeError` with the
        program's messages.
    """
    return _engine.call(PROGRAM, MriVol2volResult, locals())
