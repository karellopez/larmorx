# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's programs that lead from a head's intensities to its white matter: ``mri_normalize`` and
``mri_segment`` (FreeSurfer 8.2.0).

Clean rooms (``crates/larmorx-fs-volumes``, Apache-2.0, each written from ``specs/<program>.md``);
``implementation="replica"`` runs FreeSurfer's exact replicas, the program ``larmorx-freesurfer``.
"""

from __future__ import annotations

import os
import tempfile
from typing import Any

from larmorx import _defects
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run
from larmorx.image import Image

__all__ = ["mri_normalize", "mri_segment"]

#: The kinds of scan that change the programs' intensities.
_SCANS = {"mprage": "-mprage", "washu-mprage": "-washu_mprage"}


def _scan(scan: str | None) -> list[str]:
    if scan is None:
        return []
    if scan not in _SCANS:
        raise ValueError(f"scan must be one of {', '.join(map(repr, _SCANS))}, not {scan!r}")
    return [_SCANS[scan]]


def _numbers(**given: float | None) -> list[str]:
    """Options with one number each, those that are given."""
    return [w for name, v in given.items() if v is not None for w in (f"-{name}", repr(v))]


def _result(output: str | os.PathLike[str] | None, folder: str) -> str:
    if output is None:
        return os.path.join(folder, "output.mgh")
    return os.path.abspath(os.fspath(output))


def mri_normalize(
    image: Any,
    output: str | os.PathLike[str] | None = None,
    *,
    scan: str | None = None,
    segmentation: Any = None,
    mask: Any = None,
    control_points: str | os.PathLike[str] | None = None,
    only_control_points: bool = False,
    one_dimensional: bool = True,
    max_gradient: float | None = None,
    passes: int = 2,
    above: float | None = None,
    below: float | None = None,
    sigma: float | None = None,
    gentle: bool = False,
    prune: bool = False,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
    n_threads: int = 1,
) -> Image:
    """FreeSurfer's ``mri_normalize``: a T1-weighted head whose white matter lies around 110 everywhere.

    Voxels that are surely white matter are looked for (or given); the slow change of their intensities
    over the head is spread to every voxel and smoothed; the head is divided by it. The search and the
    division are repeated.

    Parameters
    ----------
    image
        The head (``nu.mgz``, ``norm.mgz``): a file (``.mgz``, ``.mgh`` and NIfTI are read as they are) or an
        image in memory.
    output
        The file to write; the format its name gives.
    scan
        ``"mprage"`` (MGH's MP-RAGE) or ``"washu-mprage"`` (one with dark grey matter): control points may be
        up to 15 or 22 below 110, instead of 10.
    segmentation
        The subcortical labels (``aseg.presurf.mgz``): the first division takes the middle of their white
        matter for control points, instead of the peaks of slabs of the head.
    mask
        Voxels where it is 0 become 0 first.
    control_points
        A file of points in the white matter that a person set (``control.dat``).
    only_control_points
        Those points alone: no other is looked for.
    one_dimensional
        False: without the first step, which works on slabs of the head from top to bottom.
    max_gradient
        The largest change of the white matter's peak from a slab to the next (1).
    passes
        How often control points are looked for again and the head divided.
    above, below
        How far a control point may lie above (25) and below (10) 110.
    sigma
        The Gaussian that smooths the field, in voxels (8).
    gentle
        The passes look for fewer, surer points.
    prune
        Points that look like grey matter near the fluid are taken out.
    n_threads
        The result does not depend on it.

    Returns
    -------
    Image
        8-bit. Failures raise :class:`RuntimeError` with FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mri_normalize", implementation)
    if only_control_points and control_points is None:
        raise ValueError("only_control_points needs control_points")
    # (no random number changes the result: the seed keeps a message away)
    options = ["-seed", "1234", *_scan(scan), "-n", str(int(passes))]
    options += _numbers(g=max_gradient, a=above, b=below, sigma=sigma)
    options += [*([] if one_dimensional else ["-no1d"]), *(["-gentle"] if gentle else [])]
    options += ["-p", "1"] if prune else []
    if control_points is not None:
        points = os.path.abspath(os.fspath(control_points))
        if not os.path.exists(points):
            raise FileNotFoundError(f"control points {points} do not exist")
        options += ["-fonly" if only_control_points else "-f", points]
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        for option, volume in (("-aseg", segmentation), ("-mask", mask)):
            if volume is not None:
                name = f"{option[1:]}.mgh"
                options += [option, _run.volume(volume, folder, nifti=True, name=name)]
        source = _run.volume(image, folder, nifti=True, name="image.mgh")
        out = _result(output, folder)
        _run.run("mri_normalize", [*options, source, out], upstream_defects=upstream_defects, implementation=implementation, rounding=rounding,
                 n_threads=n_threads)  # fmt: skip
        return _run.read_volume(out)


def mri_segment(
    image: Any,
    output: str | os.PathLike[str] | None = None,
    *,
    scan: str | None = None,
    window_mm: float | None = None,
    wm_low: float | None = None,
    wm_high: float | None = None,
    gray_low: float | None = None,
    gray_high: float | None = None,
    automatic: bool = True,
    border_passes: int = 1,
    thicken: bool = True,
    strand_thickness: int = 4,
    strands: int = 20,
    remove_strands: bool = True,
    fill_basal_ganglia: bool = False,
    fill_ventricles: bool = False,
    keep_edits: bool = False,
    statistics_file: str | os.PathLike[str] | None = None,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
    n_threads: int = 1,
) -> Image:
    """FreeSurfer's ``mri_segment``: the white matter of a head that ``mri_normalize`` has made even.

    Voxels are white or not by their intensity; those between are decided by the histogram around them,
    then by the plane through them along which the intensities change least, and at the border by the two
    tissues around it. Strands of single voxels go, thin sheets of white matter are thickened.

    Parameters
    ----------
    image
        The brain (``brain.mgz``, or recon-all's ``antsdn.brain.mgz``), white matter near 110: a file
        (``.mgz``, ``.mgh`` and NIfTI are read as they are) or an image in memory.
    output
        The file to write; the format its name gives.
    scan
        ``"mprage"`` (MGH's MP-RAGE) or ``"washu-mprage"`` (one with dark grey matter): other limits.
    window_mm
        The width of the windows around a voxel in mm (recon-all: 13; without it 11 voxels).
    wm_low, wm_high, gray_low, gray_high
        The tissues' limits: the least and the highest white matter, the least and the highest grey matter.
        ``wm_low`` and ``gray_high`` come from the head's own statistics unless they are given.
    automatic
        False: the limits as they are, without the statistics.
    border_passes
        How often the voxels at the border are decided again.
    thicken, strand_thickness, strands
        Whether thin sheets of white matter are thickened, how thin (mm), and how many of the largest.
    remove_strands
        False: white voxels with fewer than two white neighbours stay.
    fill_basal_ganglia, fill_ventricles
        Join these structures to the white matter (a coronal volume).
    keep_edits
        The voxels of 255 and of 1 of the file ``output``, as it is before it is written, are kept: the
        edits of a person.
    statistics_file
        Where the tissues' statistics are written (``segment.dat``); nowhere by default.
    n_threads
        The result does not depend on it.

    Returns
    -------
    Image
        8-bit: the intensities of the white matter, 0 elsewhere, 230 and 255 in voxels that were added.
        Failures raise :class:`RuntimeError` with FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mri_segment", implementation)
    if keep_edits and output is None:
        raise ValueError("keep_edits keeps those of the file output: name it")
    options = _scan(scan)
    options += _numbers(wsizemm=window_mm, wm_low=wm_low, wm_hi=wm_high, gray_low=gray_low)
    options += [*_numbers(gray_hi=gray_high), *([] if automatic else ["-noauto"])]
    options += ["-n", str(int(border_passes)), "-t", str(int(strand_thickness))]
    options += ["-nseg", str(int(strands)), *([] if thicken else ["-thicken", "0"])]
    options += [] if remove_strands else ["-no1d_remove"]
    options += ["-fillbg"] if fill_basal_ganglia else []
    options += ["-fillv"] if fill_ventricles else []
    options += ["-keep"] if keep_edits else []
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        log = os.path.join(folder, "segment.dat") if statistics_file is None else statistics_file
        options += ["-dat", os.path.abspath(os.fspath(log))]
        source = _run.volume(image, folder, nifti=True, name="image.mgh")
        out = _result(output, folder)
        _run.run("mri_segment", [*options, source, out], upstream_defects=upstream_defects, implementation=implementation, rounding=rounding,
                 n_threads=n_threads)  # fmt: skip
        return _run.read_volume(out)
