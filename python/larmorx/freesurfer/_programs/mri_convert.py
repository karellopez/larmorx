# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_convert.toml: edit that.
"""``lx.freesurfer.mri_convert``: FreeSurfer 8.2.0's ``mri_convert``."""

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

__all__ = ["MriConvertResult", "mri_convert"]

PROGRAM = Program(
    "mri_convert",
    (
        Argument("in_type", "-it", "str"),
        Argument("out_type", "-ot", "str"),
        Argument("conform", "-c", "flag"),
        Argument("conform_dc", "--conform-dc", "flag"),
        Argument("conform_min", "-cm", "flag"),
        Argument("conform_size", "-cs", "float"),
        Argument("cw256", "--cw256", "flag"),
        Argument("reslice_like", "-rl", "volume"),
        Argument("like", "--like", "volume"),
        Argument("template_type", "-tt", "str"),
        Argument("apply_transform", "-at", "transform"),
        Argument("apply_inverse_transform", "-ait", "file"),
        Argument("devolvexfm", "--devolvexfm", "str"),
        Argument(
            "resample_type",
            "-rt",
            "str",
            choices=("interpolate", "nearest", "vote", "weighted", "cubic"),
        ),
        Argument("out_data_type", "-odt", "str", choices=("uchar", "short", "int", "float", "rgb")),
        Argument("no_scale", "-ns", "int"),
        Argument("scale", "-sc", "float"),
        Argument("out_scale", "-osc", "float"),
        Argument("rescale", "--rescale", "float"),
        Argument("rescale_voxel", "--rescale-voxel", "int int int"),
        Argument("upper_thresh", "-ut", "float"),
        Argument("invert_contrast", "--invert_contrast", "int"),
        Argument("outside_val", "-oval", "int"),
        Argument("fwhm", "--fwhm", "float"),
        Argument("frames", "-f", "int*"),
        Argument("mid_frame", "--mid-frame", "flag"),
        Argument("nth_frame", "-nth", "int"),
        Argument("nskip", "--nskip", "int"),
        Argument("ndrop", "--ndrop", "int"),
        Argument("fsubsample", "--fsubsample", "int int int"),
        Argument("split", "--split", "flag"),
        Argument("voxsize", "-vs", "float float float"),
        Argument("downsample", "-ds", "float float float"),
        Argument("downsample2", "-ds2", "flag"),
        Argument("upsample", "--upsample", "int"),
        Argument("reduce", "--reduce", "int"),
        Argument("antialias", "--antialias", "flag"),
        Argument("reorder", "-r", "int int int"),
        Argument("reorder4", "-r4", "int int int int"),
        Argument("shift", "--shift", "int int int"),
        Argument("crop", "--crop", "int int int"),
        Argument("cropsize", "--cropsize", "int int int"),
        Argument("slice_crop", "--slice-crop", "int int"),
        Argument("cutends", "--cutends", "int"),
        Argument("slice_reverse", "--slice-reverse", "flag"),
        Argument("slice_bias", "--slice-bias", "float"),
        Argument("left_right_reverse", "--left-right-reverse", "flag"),
        Argument("left_right_reverse_pix", "--left-right-reverse-pix", "flag"),
        Argument("left_right_swap_label", "--left-right-swap-label", "flag"),
        Argument("left_right_swap_label_table", "--left-right-swap-label-table", "file file"),
        Argument("left_right_mirror", "--left-right-mirror", "str", choices=("lh", "rh")),
        Argument("left_right_keep", "--left-right-keep", "str", choices=("lh", "rh")),
        Argument("flip_cols", "--flip-cols", "flag"),
        Argument("in_orientation", "-io", "str"),
        Argument("out_orientation", "-oo", "str"),
        Argument("in_i_size", "-iis", "float"),
        Argument("in_j_size", "-ijs", "float"),
        Argument("in_k_size", "-iks", "float"),
        Argument("in_i_direction", "-iid", "float float float"),
        Argument("in_j_direction", "-ijd", "float float float"),
        Argument("in_k_direction", "-ikd", "float float float"),
        Argument("in_center", "-ic", "float float float"),
        Argument("delta_in_center", "-dic", "float float float"),
        Argument("out_i_size", "-ois", "float"),
        Argument("out_j_size", "-ojs", "float"),
        Argument("out_k_size", "-oks", "float"),
        Argument("out_i_direction", "-oid", "float float float"),
        Argument("out_j_direction", "-ojd", "float float float"),
        Argument("out_k_direction", "-okd", "float float float"),
        Argument("out_i_count", "-oni", "int"),
        Argument("out_j_count", "-onj", "int"),
        Argument("out_k_count", "-onk", "int"),
        Argument("out_center", "-oc", "float float float"),
        Argument("sphinx", "--sphinx", "flag"),
        Argument("autoalign", "--autoalign", "file"),
        Argument("tr", "-tr", "float"),
        Argument("te", "-te", "float"),
        Argument("ti", "-TI", "float"),
        Argument("flip_angle", "-flip_angle", "float"),
        Argument("ctab", "--ctab", "file"),
        Argument("no_ctab", "--no-ctab", "flag"),
        Argument("erode_seg", "--erode-seg", "int"),
        Argument("dil_seg", "--dil-seg", "int"),
        Argument("dil_seg_mask", "--dil-seg-mask", "volume"),
        Argument("delete_cmds", "--delete-cmds", "flag"),
        Argument("new_transform_fname", "--new-transform-fname", "str"),
        Argument("nochange", "-nc", "flag"),
        Argument("store_orig_ras2vox", "-so", "flag"),
        Argument("force_ras_good", "--force_ras_good", "flag"),
        Argument("no_dwi", "--no-dwi", "flag"),
        Argument("bvec_scanner", "--bvec-scanner", "flag"),
        Argument("bvec_voxel", "--bvec-voxel", "flag"),
        Argument("no_rescale_dicom", "--no-rescale-dicom", "flag"),
        Argument("no_analyze_rescale", "--no-analyze-rescale", "flag"),
        Argument("first_dicom", "--first-dicom", "file"),
        Argument("mra", "--mra", "flag"),
        Argument("dcm2niix", "-dcm2niix", "flag", off="-no-dcm2niix"),
        Argument("zgez", "-zgez", "flag", off="-nozgez"),
        Argument("in_stats_table", "--in_stats_table", "flag"),
        Argument("out_stats_table", "--out_stats_table", "flag"),
        Argument("image", None, "volume"),
        Argument("output", None, "volume", out=True, main=True),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriConvertResult(ProgramResult):
    """What :func:`mri_convert` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The volume that is written.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path


def mri_convert(
    image: VolumeLike,
    output: PathLike | None = None,
    *,
    in_type: str | None = None,
    out_type: str | None = None,
    conform: bool = False,
    conform_dc: bool = False,
    conform_min: bool = False,
    conform_size: float | None = None,
    cw256: bool = False,
    reslice_like: VolumeLike | None = None,
    like: VolumeLike | None = None,
    template_type: str | None = None,
    apply_transform: TransformLike | None = None,
    apply_inverse_transform: PathLike | None = None,
    devolvexfm: str | None = None,
    resample_type: Literal["interpolate", "nearest", "vote", "weighted", "cubic"] | None = None,
    out_data_type: Literal["uchar", "short", "int", "float", "rgb"] | None = None,
    no_scale: int | None = None,
    scale: float | None = None,
    out_scale: float | None = None,
    rescale: float | None = None,
    rescale_voxel: tuple[int, int, int] | None = None,
    upper_thresh: float | None = None,
    invert_contrast: int | None = None,
    outside_val: int | None = None,
    fwhm: float | None = None,
    frames: Sequence[int] | None = None,
    mid_frame: bool = False,
    nth_frame: int | None = None,
    nskip: int | None = None,
    ndrop: int | None = None,
    fsubsample: tuple[int, int, int] | None = None,
    split: bool = False,
    voxsize: tuple[float, float, float] | None = None,
    downsample: tuple[float, float, float] | None = None,
    downsample2: bool = False,
    upsample: int | None = None,
    reduce: int | None = None,
    antialias: bool = False,
    reorder: tuple[int, int, int] | None = None,
    reorder4: tuple[int, int, int, int] | None = None,
    shift: tuple[int, int, int] | None = None,
    crop: tuple[int, int, int] | None = None,
    cropsize: tuple[int, int, int] | None = None,
    slice_crop: tuple[int, int] | None = None,
    cutends: int | None = None,
    slice_reverse: bool = False,
    slice_bias: float | None = None,
    left_right_reverse: bool = False,
    left_right_reverse_pix: bool = False,
    left_right_swap_label: bool = False,
    left_right_swap_label_table: tuple[PathLike, PathLike] | None = None,
    left_right_mirror: Literal["lh", "rh"] | None = None,
    left_right_keep: Literal["lh", "rh"] | None = None,
    flip_cols: bool = False,
    in_orientation: str | None = None,
    out_orientation: str | None = None,
    in_i_size: float | None = None,
    in_j_size: float | None = None,
    in_k_size: float | None = None,
    in_i_direction: tuple[float, float, float] | None = None,
    in_j_direction: tuple[float, float, float] | None = None,
    in_k_direction: tuple[float, float, float] | None = None,
    in_center: tuple[float, float, float] | None = None,
    delta_in_center: tuple[float, float, float] | None = None,
    out_i_size: float | None = None,
    out_j_size: float | None = None,
    out_k_size: float | None = None,
    out_i_direction: tuple[float, float, float] | None = None,
    out_j_direction: tuple[float, float, float] | None = None,
    out_k_direction: tuple[float, float, float] | None = None,
    out_i_count: int | None = None,
    out_j_count: int | None = None,
    out_k_count: int | None = None,
    out_center: tuple[float, float, float] | None = None,
    sphinx: bool = False,
    autoalign: PathLike | None = None,
    tr: float | None = None,
    te: float | None = None,
    ti: float | None = None,
    flip_angle: float | None = None,
    ctab: PathLike | None = None,
    no_ctab: bool = False,
    erode_seg: int | None = None,
    dil_seg: int | None = None,
    dil_seg_mask: VolumeLike | None = None,
    delete_cmds: bool = False,
    new_transform_fname: str | None = None,
    nochange: bool = False,
    store_orig_ras2vox: bool = False,
    force_ras_good: bool = False,
    no_dwi: bool = False,
    bvec_scanner: bool = False,
    bvec_voxel: bool = False,
    no_rescale_dicom: bool = False,
    no_analyze_rescale: bool = False,
    first_dicom: PathLike | None = None,
    mra: bool = False,
    dcm2niix: bool | None = None,
    zgez: bool | None = None,
    in_stats_table: bool = False,
    out_stats_table: bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriConvertResult:
    """FreeSurfer's ``mri_convert``: reads a volume in any format FreeSurfer knows, DICOM included,
    changes its grid, type, frames or header, and writes it in another.

    The output's name says its format (``.mgz``, ``.nii.gz``, ...). Without options the voxels stay
    as they are. ``conform`` makes recon-all's grid: 256 voxels of 1 mm a side in coronal slices,
    one byte a voxel; ``reslice_like`` takes the grid of another volume, ``apply_transform`` puts
    the volume through a transform first.

    recon-all starts with it, on every T1-weighted image, and runs it wherever a volume changes its
    format.

    Parameters
    ----------
    image
        The volume: a file, one file of a DICOM series, or an image in memory.
    output
        The volume that is written. Without a name it comes back in memory.
    in_type
        ``-it``. The input's format, when its name does not say it.
    out_type
        ``-ot``. The output's format, when its name does not say it.
    conform
        ``-c``. On recon-all's grid: 256 voxels of 1 mm a side, coronal slices, one byte a voxel.
    conform_dc
        ``--conform-dc``. The same with the input's own axes.
    conform_min
        ``-cm``. The same with voxels of the input's smallest side.
    conform_size
        ``-cs``. The same with voxels of so many mm.
    cw256
        ``--cw256``. 256 voxels a side with ``conform_min`` or ``conform_size``, whatever the head's
        size.
    reslice_like
        ``-rl``. The output gets this volume's grid.
    like
        ``--like``. The output gets this volume's grid and header, and one frame.
    template_type
        ``-tt``. That volume's format, when its name does not say it.
    apply_transform
        ``-at``. Puts the volume through this transform.
    apply_inverse_transform
        ``-ait``. Puts it through the inverse of this one.
    devolvexfm
        ``--devolvexfm``. Takes that transform for this subject's Talairach transform, and the
        centres of the volumes out of it.
    resample_type
        ``-rt``. How a value between voxels is made (``interpolate``: trilinear).
    out_data_type
        ``-odt``. The output's type.
    no_scale
        ``-ns``. 1: values are not scaled to fit the output's type.
    scale
        ``-sc``. Every value times this number.
    out_scale
        ``-osc``. The same, after everything else.
    rescale
        ``--rescale``. Scales the values so that their mean is this number.
    rescale_voxel
        ``--rescale-voxel``. Divides the output by the value of this voxel.
    upper_thresh
        ``-ut``. Values above this are set to it.
    invert_contrast
        ``--invert_contrast``. Exchanges bright and dark in the values above this, of a volume of
        one byte a voxel.
    outside_val
        ``-oval``. The value of voxels that the input does not reach, above 0 (0).
    fwhm
        ``--fwhm``. Smooths the volume, by so many mm.
    frames
        ``-f``. These frames alone, from 0.
    mid_frame
        ``--mid-frame``. The frame in the middle alone.
    nth_frame
        ``-nth``. Reads this frame alone.
    nskip
        ``--nskip``. Leaves out so many frames at the start.
    ndrop
        ``--ndrop``. Leaves out so many frames at the end.
    fsubsample
        ``--fsubsample``. The frames from the first, in steps of the second, up to the third (-1:
        the last).
    split
        ``--split``. Each frame into a file of its own (``<output>0000.<ending>`` and on), and no
        ``output``.
    voxsize
        ``-vs``. The voxels' sides, in mm.
    downsample
        ``-ds``. The voxels' sides times these numbers.
    downsample2
        ``-ds2``. Joins two voxels along each axis into one.
    upsample
        ``--upsample``. Cuts each voxel into so many along each axis.
    reduce
        ``--reduce``. Halves the volume's sides so many times, smoothing first.
    antialias
        ``--antialias``. Smooths first where ``voxsize`` makes voxels larger.
    reorder
        ``-r``. The axes in another order: 1, 2 and 3, negative for the other direction.
    reorder4
        ``-r4``. The same with the frames as the fourth.
    shift
        ``--shift``. Shifts the voxels along the axes.
    crop
        ``--crop``. Cuts out a box around this voxel.
    cropsize
        ``--cropsize``. The box's sides (256 each).
    slice_crop
        ``--slice-crop``. The slices from the first to the second alone.
    cutends
        ``--cutends``. Leaves out so many slices at both ends.
    slice_reverse
        ``--slice-reverse``. The slices in the reverse order.
    slice_bias
        ``--slice-bias``. A brightness that changes along the slices.
    left_right_reverse
        ``--left-right-reverse``. Exchanges left and right in the header.
    left_right_reverse_pix
        ``--left-right-reverse-pix``. Exchanges left and right in the voxels.
    left_right_swap_label
        ``--left-right-swap-label``. Gives each label of a segmentation the other side's number.
    left_right_swap_label_table
        ``--left-right-swap-label-table``. The same by tables of one's own: the left hemisphere's
        labels and the right's, as text.
    left_right_mirror
        ``--left-right-mirror``. Makes the other half a mirror of this one.
    left_right_keep
        ``--left-right-keep``. Keeps this half alone.
    flip_cols
        ``--flip-cols``. The columns in the reverse order.
    in_orientation
        ``-io``. The input's orientation, in three letters (``RAS``: right, anterior, superior
        first), whatever its header says.
    out_orientation
        ``-oo``. The output's orientation.
    in_i_size
        ``-iis``. The input's voxels' side along the first axis, whatever its header says.
    in_j_size
        ``-ijs``. Along the second.
    in_k_size
        ``-iks``. Along the third.
    in_i_direction
        ``-iid``. The direction of the input's first axis.
    in_j_direction
        ``-ijd``. Of its second.
    in_k_direction
        ``-ikd``. Of its third.
    in_center
        ``-ic``. The input's centre.
    delta_in_center
        ``-dic``. Moves the input's centre by so much.
    out_i_size
        ``-ois``. The output's voxels' side along its first axis.
    out_j_size
        ``-ojs``. Along the second.
    out_k_size
        ``-oks``. Along the third.
    out_i_direction
        ``-oid``. The direction of the output's first axis.
    out_j_direction
        ``-ojd``. Of its second.
    out_k_direction
        ``-okd``. Of its third.
    out_i_count
        ``-oni``. The output's number of voxels along its first axis.
    out_j_count
        ``-onj``. Along the second.
    out_k_count
        ``-onk``. Along the third.
    out_center
        ``-oc``. The output's centre.
    sphinx
        ``--sphinx``. The animal lay on its front: turns the header's axes.
    autoalign
        ``--autoalign``. A matrix of the scanner's automatic alignment, as text, kept in the
        output's header.
    tr
        ``-tr``. The repetition time in the output's header, in ms.
    te
        ``-te``. The echo time, in ms.
    ti
        ``-TI``. The inversion time, in ms.
    flip_angle
        ``-flip_angle``. The flip angle.
    ctab
        ``--ctab``. The output gets this table of names and colours.
    no_ctab
        ``--no-ctab``. The output gets none.
    erode_seg
        ``--erode-seg``. Takes so many layers of voxels off each region of a segmentation.
    dil_seg
        ``--dil-seg``. Adds so many layers to each.
    dil_seg_mask
        ``--dil-seg-mask``. Adds them only where this volume is not 0.
    delete_cmds
        ``--delete-cmds``. Leaves the commands that made the volume out of the file.
    new_transform_fname
        ``--new-transform-fname``. The name of the Talairach transform that the output's header
        holds.
    nochange
        ``-nc``. Keeps the input's type, whatever the grid it is put on has.
    store_orig_ras2vox
        ``-so``. Keeps the input's own coordinates in the header.
    force_ras_good
        ``--force_ras_good``. Goes on with FreeSurfer's standard orientation where the input says
        none.
    no_dwi
        ``--no-dwi``. Does not read a diffusion series' directions.
    bvec_scanner
        ``--bvec-scanner``. Those directions in scanner coordinates.
    bvec_voxel
        ``--bvec-voxel``. Those directions along the voxels' axes.
    no_rescale_dicom
        ``--no-rescale-dicom``. DICOM values without the header's slope and intercept.
    no_analyze_rescale
        ``--no-analyze-rescale``. ANALYZE values without the header's scale.
    first_dicom
        ``--first-dicom``. The name of the series' first file is written to this one.
    mra
        ``--mra``. The distance between slices from the DICOM header's slice thickness.
    dcm2niix
        ``-dcm2niix``, ``-no-dcm2niix``. Reads DICOM by dcm2niix's way (it does).
    zgez
        ``-zgez``, ``-nozgez``. Sets the offset of a GE volume's slices to 0.
    in_stats_table
        ``--in_stats_table``. The input is a table of statistics.
    out_stats_table
        ``--out_stats_table``. The output is one.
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
    MriConvertResult
        The volume (``output``). A failure raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriConvertResult, locals())
