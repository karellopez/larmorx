# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's ``mri_fill`` (FreeSurfer 8.2.0): the white matter as two hemispheres.

A clean room (``crates/larmorx-fs-volumes``, Apache-2.0, written from ``specs/mri_fill.md``);
``implementation="replica"`` runs FreeSurfer's exact replica, the program ``larmorx-freesurfer``.
"""

from __future__ import annotations

import os
import tempfile
from collections.abc import Sequence
from typing import Any, Literal

from larmorx import _defects
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run
from larmorx.image import Image

__all__ = ["mri_fill"]


def mri_fill(
    white_matter: Any,
    output: str | os.PathLike[str] | None = None,
    *,
    segmentation: Any = None,
    transform: str | os.PathLike[str] | None = None,
    right_value: int = 127,
    left_value: int = 255,
    hemisphere: Literal["left", "right"] | None = None,
    corpus_callosum: Sequence[float] | None = None,
    pons: Sequence[float] | None = None,
    colour_table: str | os.PathLike[str] | None = None,
    planes_file: str | os.PathLike[str] | None = None,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
    n_threads: int = 1,
) -> Image:
    """FreeSurfer's ``mri_fill``: the white matter's two halves, each filled with a value of its own.

    With a segmentation each voxel of white matter goes to the side of the nearest structure of one, the
    brainstem and the cerebellum go, and of each side the largest connected part stays, without holes.
    Without one the white matter is cut by two planes, through the corpus callosum and the pons, and each
    half is filled from a point in it.

    Parameters
    ----------
    white_matter
        The white matter (``wm.mgz``): a file (``.mgz``, ``.mgh`` and NIfTI are read as they are) or an
        image in memory. Voxels of 255 were added by hand, voxels of 1 taken out.
    output
        The file to write; the format its name gives.
    segmentation
        Labels of the structures on the same grid (``aseg.presurf.mgz``), a file or an image in memory.
    transform
        The file of the transform to Talairach space (``talairach.lta``); without it the volume's own
        coordinates are taken for it.
    right_value, left_value
        The hemispheres' values in the result.
    hemisphere
        The only side to fill.
    corpus_callosum, pons
        A point of each in Talairach space, mm, where the planes go through (searched by default).
    colour_table
        A colour table's file, which the output then holds.
    planes_file
        Where the planes' places are written (recon-all's ``ponscc.cut.log``).
    n_threads
        The result does not depend on it.

    Returns
    -------
    Image
        8-bit: ``left_value``, ``right_value`` and 0. Failures raise :class:`RuntimeError` with
        FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mri_fill", implementation)
    options: list[str] = []
    for option, file in (("-a", planes_file), ("-xform", transform), ("-ctab", colour_table)):
        if file is not None:
            options += [option, os.path.abspath(os.fspath(file))]
    for option, point in (("-C", corpus_callosum), ("-P", pons)):
        if point is not None:
            options += [option, *(repr(float(v)) for v in point)]
    options += ["-rval", str(int(right_value)), "-lval", str(int(left_value))]
    if hemisphere is not None:
        if hemisphere not in ("left", "right"):
            raise ValueError(f'hemisphere must be "left" or "right", not {hemisphere!r}')
        options.append(f"-{hemisphere[0]}honly")
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        if segmentation is not None:
            labels = _run.volume(segmentation, folder, nifti=True, name="labels.mgh")
            options += ["-segmentation", labels]
        source = _run.volume(white_matter, folder, nifti=True, name="white.mgh")
        out = (
            os.path.join(folder, "filled.mgh")
            if output is None
            else os.path.abspath(os.fspath(output))
        )
        _run.run("mri_fill", [*options, source, out], upstream_defects=upstream_defects, implementation=implementation, rounding=rounding,
                 n_threads=n_threads)  # fmt: skip
        return _run.read_volume(out)
