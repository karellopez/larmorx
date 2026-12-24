# SPDX-License-Identifier: Apache-2.0
"""``mri_info``: what a volume's header says (FreeSurfer 8.2.0).

A clean room (``crates/larmorx-fs-volumes``, Apache-2.0, written from ``specs/mri_info.md``);
``implementation="replica"`` gives the report of FreeSurfer's exact replica, the program
``larmorx-freesurfer``.
"""

from __future__ import annotations

import tempfile
from dataclasses import dataclass, field
from typing import Any

import numpy as np

from larmorx import _core, _defects
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run

__all__ = ["MriInfo", "mri_info"]


@dataclass(frozen=True, eq=False)
class MriInfo:
    """A volume's header. Names of the options of ``mri_info`` that print each value in brackets.

    Attributes
    ----------
    shape
        Columns, rows, slices and frames (``--dim``).
    voxel_size
        Of columns, rows and slices, in mm (``--res``).
    data_type
        ``uchar``, ``short``, ``ushrt``, ``int``, ``long``, ``float``, ``tensor`` or
        ``float complex`` (``--type``); ``None`` for a type without a name.
    tr, te, ti
        Repetition, echo and inversion time, in ms.
    flip_angle
        In radians (``--fa``).
    field_strength
        In tesla; 0 when the file does not say.
    phase_encoding
        The phase-encoding direction (``ROW``, ``COL``, ...: ``--pedir``), or ``None``.
    dof
        Degrees of freedom: how many volumes were averaged, for some programs.
    fov
        The field of view, in mm.
    vox2ras
        Voxel indices to scanner coordinates (RAS+, mm), 4 × 4 (``--vox2ras``).
    vox2ras_tkr
        Voxel indices to the coordinates of FreeSurfer's surfaces, 4 × 4 (``--vox2ras-tkr``).
    ras_good
        Whether the file holds the volume's place in the scanner (``--ras_good``); without it
        FreeSurfer assumes coronal slices around 0.
    orientation
        The directions the three axes point to, such as ``LIA`` (``--orientation``).
    slice_direction
        ``sagittal``, ``coronal``, ``axial`` or ``unknown`` (``--slicedirection``).
    conformed
        Whether the volume is on recon-all's grid: 256³ voxels of 1 mm, coronal
        (``--conformed``).
    intent
        ``MRI``, ``LABEL``, ``SHAPE``, ``WARP``, ``WARP_INV``, ``TIME_SERIES`` or ``UNKNOWN``.
    talairach_xfm
        The name of the Talairach transform in the header; empty without one.
    command_lines
        The commands that made the file (``--cmds``).
    report
        The text that ``mri_info`` prints without options.
    """

    shape: tuple[int, int, int, int]
    voxel_size: tuple[float, float, float]
    data_type: str | None
    tr: float
    te: float
    ti: float
    flip_angle: float
    field_strength: float
    phase_encoding: str | None
    dof: int
    fov: float
    vox2ras: np.ndarray
    vox2ras_tkr: np.ndarray
    ras_good: bool
    orientation: str
    slice_direction: str
    conformed: bool
    intent: str
    talairach_xfm: str
    command_lines: tuple[str, ...]
    report: str = field(repr=False)


def mri_info(
    image: Any,
    *,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriInfo:
    """FreeSurfer's ``mri_info``: the header of ``image`` as FreeSurfer reads it.

    ``image`` is the name of an ``.mgz``, ``.mgh`` or NIfTI file, read as it is (its voxels are not kept);
    anything else larmorx takes as an image (another format's file, an
    :class:`~larmorx.image.Image`, a nibabel image, ``(array, affine)``) is first written as an
    ``.mgh`` file, its first volume.

    The header's values are read by larmorx in every case, with all their digits; ``report`` is the
    text of the implementation chosen, and ``rounding`` the replica's option.

    The command ``larmorx freesurfer mri_info`` takes every option of FreeSurfer's program. A file
    that cannot be read raises :class:`RuntimeError` with FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    chosen = _run.choose("mri_info", implementation)
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        name = _run.volume(image, folder, nifti=True)
        env = _run.environment(upstream_defects)
        facts, code, out, err = _core.freesurfer_header(name, env)
        if chosen is not None:
            # (its messages and notices stand for those of the reader above)
            out, _, _ = _run.run_chosen("mri_info", [name], chosen, upstream_defects=upstream_defects, rounding=rounding)  # fmt: skip
            err = ""
    _run.messages("mri_info", code, out, err)
    assert facts is not None
    for key in ("shape", "voxel_size", "command_lines"):
        facts[key] = tuple(facts[key])
    for key in ("vox2ras", "vox2ras_tkr"):
        facts[key] = np.array(facts[key], dtype=float)
    return MriInfo(**facts, report=out)
