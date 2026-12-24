# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's ``mri_cc`` (FreeSurfer 8.2.0): the corpus callosum in a segmentation, in parts.

A clean room (``crates/larmorx-fs-volumes``, Apache-2.0, written from ``specs/mri_cc.md``);
``implementation="replica"`` runs FreeSurfer's exact replica, the program ``larmorx-freesurfer``.
"""

from __future__ import annotations

import math
import os
import shutil
import tempfile
from typing import Any

from larmorx import _defects
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run
from larmorx.image import Image

__all__ = ["mri_cc"]


def mri_cc(
    segmentation: Any,
    intensities: Any,
    output: str | os.PathLike[str] | None = None,
    *,
    transform: str | os.PathLike[str] | None = None,
    divisions: int = 5,
    half_thickness: int = 2,
    fornix: bool = False,
    max_rotation: float = 7.0,
    skip: int = 0,
    force: bool = False,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
    n_threads: int = 1,
) -> Image:
    """FreeSurfer's ``mri_cc``: labels the corpus callosum between the hemispheres' white matter, in parts
    along its length.

    The plane between the hemispheres is found and the volume made upright; the callosum is the white
    matter of either side that touches the other's there, a slab around its best slice, without the fornix.

    Parameters
    ----------
    segmentation
        Labels of the structures (``aseg.auto_noCCseg.mgz``), a file (``.mgz``, ``.mgh`` and NIfTI are
        read as they are) or an image in memory: 2 and 41 are the left and the right white matter, 3 and
        42 their cortex.
    intensities
        The normalised volume (``norm.mgz``) on the same grid: white matter below 40 is not looked at.
    output
        The file to write; the format its name gives.
    transform
        Where the transform to the upright volume is written (recon-all's ``cc_up.lta``).
    divisions
        How many parts. With five, labels 251 (the back) to 255 (the front); with another number, from
        230 on.
    half_thickness
        How many columns the slab goes on each side of its middle one.
    fornix
        The fornix is labelled too (250).
    max_rotation
        How far the plane is turned at most, each way, in degrees.
    skip
        The voxels left out between those that the plane's search looks at.
    force
        A segmentation that holds a callosum already is taken.
    n_threads
        The result does not depend on it.

    Returns
    -------
    Image
        The segmentation with the callosum's labels. Failures raise :class:`RuntimeError` with
        FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mri_cc", implementation)
    if not math.isfinite(max_rotation):
        raise ValueError(f"max_rotation must be a number of degrees, not {max_rotation}")
    if skip < 0:
        raise ValueError(f"skip must be 0 or more, not {skip}")
    options = ["-d", str(int(divisions)), "-t", str(int(half_thickness)), "-m", repr(float(max_rotation))]  # fmt: skip
    options += ["-s", str(int(skip))]
    if transform is not None:
        options += ["-lta", os.path.abspath(os.fspath(transform))]
    options += [name for name, is_set in (("-f", fornix), ("-force", force)) if is_set]
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        # (the program finds its volumes in a subject's folder, and writes there)
        folder = os.path.realpath(folder)
        mri = os.path.join(folder, "subject", "mri")
        os.makedirs(mri)
        for option, image, name in (("-aseg", segmentation, "labels.mgh"), ("-norm", intensities, "intensities.mgh")):  # fmt: skip
            source = os.path.realpath(_run.volume(image, mri, nifti=True, name=name))
            named = _seen_from(mri, source)
            if named is None:
                named = f"copy-{os.path.basename(source)}"
                shutil.copyfile(source, os.path.join(mri, named))
            options += [option, named]
        target = None if output is None else os.path.abspath(os.fspath(output))
        named = "out.mgh" if target is None else _seen_from(mri, target)
        if named is None:
            named = f"out-{os.path.basename(str(target))}"
        words = [*options, "-o", named, "-sdir", folder, "subject"]
        _run.run(
            "mri_cc",
            words,
            upstream_defects=upstream_defects,
            implementation=implementation,
            rounding=rounding,
            n_threads=n_threads,
        )
        made = os.path.join(mri, named)
        if target is not None and os.path.dirname(named) == "":
            shutil.move(made, target)
        return _run.read_volume(target or made)


def _seen_from(folder: str, path: str) -> str | None:
    """A file's name from a folder, none where there is none (another drive) or it would be longer than
    the program's names."""
    folder_of = os.path.realpath(os.path.dirname(path))
    try:
        name = os.path.relpath(os.path.join(folder_of, os.path.basename(path)), folder)
    except ValueError:
        return None
    return name if len(os.fsencode(folder)) + len(os.fsencode(name)) < 1000 else None
