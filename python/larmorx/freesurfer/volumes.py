# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's programs that change a volume: ``mri_mask``, ``mri_make_uchar``, ``mri_pretess``,
``mri_edit_wm_with_aseg`` and ``mri_add_xform_to_header`` (FreeSurfer 8.2.0).

Clean rooms (``crates/larmorx-fs-volumes``, Apache-2.0, each written from ``specs/<program>.md``);
``implementation="replica"`` runs FreeSurfer's exact replicas, the program ``larmorx-freesurfer``.
"""

from __future__ import annotations

import os
import tempfile
from collections.abc import Sequence
from pathlib import Path
from typing import Any

from larmorx import _defects
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run
from larmorx.image import Image

__all__ = [
    "mri_add_xform_to_header",
    "mri_edit_wm_with_aseg",
    "mri_fix_amygdala_junction",
    "mri_fix_entorhinal_wm",
    "mri_make_uchar",
    "mri_mask",
    "mri_pretess",
]


def _result(output: str | os.PathLike[str] | None, folder: str) -> str:
    """Where a program writes its volume: ``output``, or a file of the temporary folder."""
    if output is None:
        return os.path.join(folder, "output.mgh")
    return os.path.abspath(os.fspath(output))


def mri_mask(
    image: Any,
    mask: Any,
    output: str | os.PathLike[str] | None = None,
    *,
    threshold: float | None = None,
    absolute: bool = False,
    invert: bool = False,
    value: float = 0.0,
    transfer: float | None = None,
    dilate: int = 0,
    erode: int = 0,
    bounding_box: int | Sequence[int] | None = None,
    square_box: int | None = None,
    crop_to_fov: Sequence[int] | None = None,
    crop_to_fov_mm: Sequence[int] | None = None,
    transform: str | os.PathLike[str] | None = None,
    transform_src: Any = None,
    transform_dst: Any = None,
    hemisphere: str | None = None,
    cerebellum: bool = True,
    samseg: bool = False,
    keep_mask_deletion_edits: bool = False,
    background_noise: tuple[float, int] | None = None,
    other_geometry: bool = True,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """FreeSurfer's ``mri_mask``: ``image`` with the voxels where ``mask`` is 0 set to 0, or cropped
    to the mask.

    Parameters
    ----------
    image, mask
        Files (``.mgz``, ``.mgh`` and NIfTI are read as they are) or images in memory. A mask on
        another grid is resampled, the nearest voxel's value (``other_geometry=False``: refused
        unless the sizes agree).
    output
        The file to write; the format its name gives.
    threshold
        First make the mask 1 above it and 0 elsewhere (``-T``); ``absolute``: of its absolute
        values (``-abs``).
    invert
        First make the mask 1 below ``threshold`` (0.5 without one) and 0 elsewhere.
    value
        What the voxels outside the mask become (``-oval``).
    transfer
        Instead: the voxels where the mask has this value take it (``-transfer``).
    dilate, erode
        How many times the mask is grown, then shrunk, by one voxel.
    bounding_box
        Crop to the box of the mask's voxels with this pad: one number, three (columns, rows,
        slices) or six (before and after each); ``-BB``, ``-BBM``, ``-BBMM``. The box is
        FreeSurfer's, whose last column, row and slice come one voxel early (FS-269).
    square_box
        Crop to a box with as many columns as rows and an odd number of slices (``-BBEQ``).
    crop_to_fov, crop_to_fov_mm
        Crop to a field of view around the mask's centre, in voxels or in mm.
    transform
        A transform's file between the mask's grid and the image's, in either direction; its two
        grids are ``transform_src`` and ``transform_dst`` where the file does not hold them.
    hemisphere, cerebellum
        The mask is a segmentation: keep the ``"left"`` or ``"right"`` hemisphere's labels, without
        the cerebellum's.
    samseg
        The mask is a segmentation of samseg: keep the brain.
    keep_mask_deletion_edits
        The voxels where the mask is 1 become 1 (``brainmask``'s edits).
    background_noise
        ``(scale, sign)``: random numbers where the mask is 0 (``-bgnoise``).

    Returns
    -------
    Image
        The masked image. Failures raise :class:`RuntimeError` with FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mri_mask", implementation)
    options: list[str] = []

    def add(name: str, *values: object) -> None:
        options.extend([name, *(str(v) for v in values)])

    for given, name in ((absolute, "-abs"), (invert, "-invert"), (samseg, "-samseg"), (not cerebellum, "-no_cerebellum"),
                        (keep_mask_deletion_edits, "-keep_mask_deletion_edits"), (not other_geometry, "-no-allow-diff-geom")):  # fmt: skip
        if given:
            add(name)
    if hemisphere is not None:
        if hemisphere not in ("left", "right"):
            raise ValueError(f"hemisphere must be 'left' or 'right', not {hemisphere!r}")
        add("-lh" if hemisphere == "left" else "-rh")
    if threshold is not None:
        add("-T", repr(float(threshold)))
    if value != 0:
        add("-oval", repr(float(value)))
    if transfer is not None:
        add("-transfer", repr(float(transfer)))
    if dilate:
        add("-dilate", int(dilate))
    if erode:
        add("-erode", int(erode))
    if bounding_box is not None:
        pads = [bounding_box] if isinstance(bounding_box, int) else [int(n) for n in bounding_box]
        names = {1: "-BB", 3: "-BBM", 6: "-BBMM"}
        if len(pads) not in names:
            raise ValueError("bounding_box takes one, three or six pads")
        add(names[len(pads)], *pads)
    if square_box is not None:
        add("-BBEQ", int(square_box))
    for fov, name in ((crop_to_fov, "-crop-to-fov"), (crop_to_fov_mm, "-crop-to-fov-mm")):
        if fov is not None:
            if len(fov) != 3:
                raise ValueError("a field of view has three sizes")
            add(name, *(int(n) for n in fov))
    if background_noise is not None:
        add("-bgnoise", repr(float(background_noise[0])), int(background_noise[1]))
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        if transform is not None:
            add("-xform", os.path.abspath(os.fspath(transform)))
        for end, name in ((transform_src, "-lta_src"), (transform_dst, "-lta_dst")):
            if end is not None:
                add(name, _run.volume(end, folder, nifti=True, name=f"{name[1:]}.mgh"))
        files = [
            _run.volume(image, folder, nifti=True, name="image.mgh", frames=True),
            _run.volume(mask, folder, nifti=True, name="mask.mgh", frames=True),
        ]
        out = _result(output, folder)
        _run.run(
            "mri_mask",
            [*options, *files, out],
            upstream_defects=upstream_defects,
            implementation=implementation,
            rounding=rounding,
        )
        return _run.read_volume(out)


def mri_make_uchar(
    image: Any,
    talairach: str | os.PathLike[str],
    output: str | os.PathLike[str] | None = None,
    *,
    first_percentile: float = 0.01,
    wm_percentile: float = 0.9,
    radius: float = 50.0,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """FreeSurfer's ``mri_make_uchar``: ``image`` as bytes, by the line that puts white matter near
    110.

    Parameters
    ----------
    image
        A file (``.mgz``, ``.mgh`` and NIfTI are read as they are) or an image in memory.
    talairach
        The transform to the Talairach space (``talairach.xfm``, or an ``.lta``): the voxels within
        ``radius`` mm of its origin are mostly brain, and the top of their intensities is white
        matter.
    output
        The file to write; the format its name gives.
    first_percentile, wm_percentile
        The share of those voxels below the intensity that becomes ``255 * first_percentile``
        (``-f``), and below white matter's (``-w``).
    radius
        In mm (``-r``).

    Returns
    -------
    Image
        8-bit. A volume whose intensities give no such line raises :class:`RuntimeError`, as other
        failures do.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mri_make_uchar", implementation)
    options = ["-f", repr(float(first_percentile)), "-w", repr(float(wm_percentile)), "-r", repr(float(radius))]  # fmt: skip
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        source = _run.volume(image, folder, nifti=True, name="image.mgh", frames=True)
        out = _result(output, folder)
        words = [*options, source, os.path.abspath(os.fspath(talairach)), out]
        _run.run(
            "mri_make_uchar",
            words,
            upstream_defects=upstream_defects,
            implementation=implementation,
            rounding=rounding,
        )
        return _run.read_volume(out)


def mri_pretess(
    segmentation: Any,
    label: str | int,
    intensities: Any,
    output: str | os.PathLike[str] | None = None,
    *,
    corners: bool = True,
    keep_edits: bool = False,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """FreeSurfer's ``mri_pretess``: a segmentation whose voxels of one label are joined by faces, as a
    surface around them needs. Where two of them touch at an edge or a corner only, the brighter
    voxels between them join the label.

    Parameters
    ----------
    segmentation
        A volume of bytes (any other becomes one): a file (``.mgz``, ``.mgh`` and NIfTI are read as
        they are) or an image in memory.
    label
        ``"wm"``: white matter, every voxel of 5 or more, and the voxels added are 215; a number from
        0 to 255: the voxels of that value.
    intensities
        A volume on the same grid that says which voxels are brighter (``norm.mgz``).
    output
        The file to write; the format its name gives.
    corners
        False: leave the voxels that touch at a corner (``-nocorners``).
    keep_edits
        The voxels of 255 and of 1 of the file ``output``, as it is before it is written, are kept:
        the edits of a person (``-keep``).

    Returns
    -------
    Image
        The segmentation. Failures raise :class:`RuntimeError` with FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mri_pretess", implementation)
    if keep_edits and output is None:
        raise ValueError("keep_edits keeps those of the file output: name it")
    options = [*([] if corners else ["-nocorners"]), *(["-keep"] if keep_edits else [])]
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        seg = _run.volume(segmentation, folder, nifti=True, name="seg.mgh", frames=True)
        norm = _run.volume(intensities, folder, nifti=True, name="norm.mgh")
        out = _result(output, folder)
        words = [*options, seg, str(label), norm, out]
        _run.run(
            "mri_pretess",
            words,
            upstream_defects=upstream_defects,
            implementation=implementation,
            rounding=rounding,
        )
        return _run.read_volume(out)


def mri_edit_wm_with_aseg(
    white_matter: Any,
    intensities: Any,
    segmentation: Any,
    output: str | os.PathLike[str] | None = None,
    *,
    keep_edits: str | None = None,
    fill_ventricles: bool = True,
    keep_dysplasia: bool = False,
    fill_white_matter: bool = False,
    hemisphere: str | None = None,
    subcortical_dilations: int | None = None,
    entorhinal: tuple[Any, int, float, float] | None = None,
    amygdala_junction: tuple[Any, float, float] | None = None,
    medial_structures: tuple[float, float] | None = None,
    lesions: Any = None,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """FreeSurfer's ``mri_edit_wm_with_aseg``: a segmentation of the white matter edited by the labels
    of the subcortical one, so that the surfaces drawn around it close where they should. Ventricles
    and deep grey structures are filled, the cerebellum is taken out, and the hippocampus and the
    amygdala are closed towards the cortex.

    Parameters
    ----------
    white_matter
        A volume of bytes, on from 5 (``wm.seg.mgz``): a file (``.mgz``, ``.mgh`` and NIfTI are read
        as they are) or an image in memory.
    intensities, segmentation
        The T1-weighted volume and the labels (``aseg.presurf.mgz``), on the same grid.
    output
        The file to write; the format its name gives.
    keep_edits
        The voxels of 255 and of 1, a person's edits, are kept: those of ``"input"``
        (``-keep-in``) or those of the file ``"output"`` as it is before it is written (``-keep``).
    fill_ventricles
        False: the lateral ventricles are filled only beside white matter (``-fillven 0``).
    keep_dysplasia
        Hypointensities outside the white matter are left as they are (``-fcd``).
    fill_white_matter
        The labels' white matter away from the cortex is on (``-fill-seg-wm``).
    hemisphere
        ``"left"`` or ``"right"``: the other one's labels are taken out (``-lh``, ``-rh``).
    subcortical_dilations
        The amygdala, the inferior lateral ventricle and the hippocampus further than this many
        voxels from white matter, cortex and unknown are taken out (``-fix-scm-ha``).
    entorhinal
        ``(labels, level, left, right)``: as :func:`mri_fix_entorhinal_wm` (``-fix-ento-wm``).
    amygdala_junction
        ``(segmentation, left, right)``: as :func:`mri_fix_amygdala_junction` (``-fix-acj``).
    medial_structures
        The values of the hippocampus, amygdala, inferior lateral ventricle and choroid plexus, left
        and right (``-keep-hailvcp``).
    lesions
        A volume whose labels 77, 78, 79 and 99 are lesions to turn on (``-wmsa``).

    Returns
    -------
    Image
        The edited white matter. Failures raise :class:`RuntimeError` with FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mri_edit_wm_with_aseg", implementation)
    kept = {None: [], "input": ["-keep-in"], "output": ["-keep"]}
    sides = {None: [], "left": ["-lh"], "right": ["-rh"]}
    if keep_edits not in kept:
        raise ValueError(f'keep_edits is "input", "output" or None, not {keep_edits!r}')
    if hemisphere not in sides:
        raise ValueError(f'hemisphere is "left", "right" or None, not {hemisphere!r}')
    if keep_edits == "output" and output is None:
        raise ValueError("keep_edits='output' keeps those of the file output: name it")
    options = [*kept[keep_edits], *sides[hemisphere]]
    options += [] if fill_ventricles else ["-fillven", "0"]
    options += ["-fcd"] if keep_dysplasia else []
    options += ["-fill-seg-wm"] if fill_white_matter else []
    if subcortical_dilations is not None:
        options += ["-fix-scm-ha", str(int(subcortical_dilations))]
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:

        def volume(image: Any, name: str) -> str:
            return _run.volume(image, folder, nifti=True, name=f"{name}.mgh")

        if entorhinal is not None:
            labels, level, *values = entorhinal
            words = [volume(labels, "entowm"), str(int(level)), *map(_number, values)]
            options += ["-fix-ento-wm", *words]
        if amygdala_junction is not None:
            labels, *values = amygdala_junction
            options += ["-fix-acj", volume(labels, "acj"), *map(_number, values)]
        if medial_structures is not None:
            options += ["-keep-hailvcp", *map(_number, medial_structures)]
        if lesions is not None:
            options += ["-wmsa", volume(lesions, "wmsa")]
        wm, brain = volume(white_matter, "wm"), volume(intensities, "brain")
        out = _result(output, folder)
        words = [*options, wm, brain, volume(segmentation, "aseg"), out]
        _run.run(
            "mri_edit_wm_with_aseg",
            words,
            upstream_defects=upstream_defects,
            implementation=implementation,
            rounding=rounding,
        )
        return _run.read_volume(out)


def _number(value: float) -> str:
    """A number as a word of a command line, to its last digit."""
    return repr(float(value))


def _stand_alone(
    option: str,
    labels: Any,
    values: Sequence[str],
    image: Any,
    output: str | os.PathLike[str] | None,
    implementation: ImplementationName,
    rounding: RoundingName,
    upstream_defects: UpstreamDefectsName,
) -> Image:
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        labels = _run.volume(labels, folder, nifti=True, name="labels.mgh")
        volume = _run.volume(image, folder, nifti=True, name="image.mgh", frames=True)
        out = _result(output, folder)
        words = [option, labels, *values, volume, out]
        _run.run(
            "mri_edit_wm_with_aseg",
            words,
            upstream_defects=upstream_defects,
            implementation=implementation,
            rounding=rounding,
        )
        return _run.read_volume(out)


def mri_fix_entorhinal_wm(
    image: Any,
    labels: Any,
    level: int,
    left: float,
    right: float,
    output: str | os.PathLike[str] | None = None,
    *,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """``mri_edit_wm_with_aseg -sa-fix-ento-wm``: the voxels of the entorhinal white matter's labels
    (``entowm.mgz``) set to a value for each hemisphere. ``level``: 1 the labels 3006 and 4006, 2 the
    labels 3201 and 4201, 3 both. Returns the image."""
    _defects.check(upstream_defects)
    _run.check_implementation("mri_edit_wm_with_aseg", implementation)
    values = [str(int(level)), _number(left), _number(right)]
    return _stand_alone(
        "-sa-fix-ento-wm", labels, values, image, output, implementation, rounding, upstream_defects
    )


def mri_fix_amygdala_junction(
    image: Any,
    segmentation: Any,
    left: float,
    right: float,
    output: str | os.PathLike[str] | None = None,
    *,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """``mri_edit_wm_with_aseg -sa-fix-acj``: the cortex' voxels beside the amygdala set to a value for
    each hemisphere. Returns the image."""
    _defects.check(upstream_defects)
    _run.check_implementation("mri_edit_wm_with_aseg", implementation)
    values = [_number(left), _number(right)]
    return _stand_alone(
        "-sa-fix-acj",
        segmentation,
        values,
        image,
        output,
        implementation,
        rounding,
        upstream_defects,
    )


def mri_add_xform_to_header(
    transform: str | os.PathLike[str],
    volume: str | os.PathLike[str],
    output: str | os.PathLike[str] | None = None,
    *,
    name_only: bool = False,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Path:
    """FreeSurfer's ``mri_add_xform_to_header``: the name of a transform's file in a volume's header.

    Parameters
    ----------
    transform
        The ``.xfm`` file; its name goes into the header as it is given.
    volume
        An ``.mgz`` or ``.mgh`` file.
    output
        The file to write (``volume`` itself when it is left out).
    name_only
        Do not read the transform (``-c``): it need not exist yet.

    Returns
    -------
    Path
        The file written. Failures raise :class:`RuntimeError` with FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mri_add_xform_to_header", implementation)
    out = Path(volume if output is None else output)
    words = [*(["-c"] if name_only else []), os.fspath(transform), os.fspath(volume), os.fspath(out)]  # fmt: skip
    _run.run(
        "mri_add_xform_to_header",
        words,
        upstream_defects=upstream_defects,
        implementation=implementation,
        rounding=rounding,
    )
    return out
