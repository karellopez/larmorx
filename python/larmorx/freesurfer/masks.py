# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's ``mri_binarize`` (FreeSurfer 8.2.0): a volume as a mask, by a range of intensities or by
labels.

A clean room (``crates/larmorx-fs-volumes``, Apache-2.0, written from ``specs/mri_binarize.md``);
``implementation="replica"`` runs FreeSurfer's exact replica, the program ``larmorx-freesurfer``.
"""

from __future__ import annotations

import os
import tempfile
from collections.abc import Mapping, Sequence
from typing import Any

from larmorx import _defects
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run
from larmorx.image import Image

__all__ = ["mri_binarize"]

#: The lists of FreeSurfer's structures that have a name.
STRUCTURES = ("wm", "ctx-wm", "all-wm", "ventricles", "wm+vcsf", "gm", "subcort-gm", "scm-lh", "scm-rh")  # fmt: skip
#: How far a voxel's neighbours go when a mask is shrunk.
_NEIGHBOURS = {"face": "--erode-face", "edge": "--erode-edge", "corner": "--erode-corner"}


def mri_binarize(
    image: Any,
    output: str | os.PathLike[str] | None = None,
    *,
    minimum: float | None = None,
    maximum: float | None = None,
    min_of_mean: float | None = None,
    max_of_mean: float | None = None,
    top_percent: float | None = None,
    match: Sequence[int] = (),
    structures: str | None = None,
    inside: int = 1,
    outside: int = 0,
    mask: Any = None,
    mask_threshold: float = 0.5,
    merge: Any = None,
    absolute: bool = False,
    frame: int | None = None,
    zero_edges: bool = False,
    dilate: int = 0,
    erode: int = 0,
    erode_neighbours: str = "corner",
    remove_islands: bool = False,
    fill_holes: bool = False,
    fix_topology: bool = False,
    bounding_box: int | None = None,
    replace: Mapping[int, int] | None = None,
    uint8: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """FreeSurfer's ``mri_binarize``: ``inside`` where ``image`` is in a range or has one of some labels,
    ``outside`` elsewhere; or, with ``replace`` alone, its labels replaced.

    Parameters
    ----------
    image
        A file (``.mgz``, ``.mgh`` and NIfTI are read as they are) or an image in memory.
    output
        The file to write; the format its name gives.
    minimum, maximum
        The range, both ends in it (``--min``, ``--max``); ``min_of_mean`` and ``max_of_mean`` give an
        end as a multiple of the volume's mean (``--rmin``, ``--rmax``), ``top_percent`` the
        minimum that leaves so many percent of the voxels (``--pct``).
    match, structures
        Labels instead of a range (``--match``); ``structures`` adds those of ``"wm"``, ``"gm"``,
        ``"ventricles"``, ``"all-wm"``, ``"wm+vcsf"``, ``"subcort-gm"``, ``"scm-lh"`` or ``"scm-rh"``
        (``"gm"`` makes everything 1 that is not in its list, and the two last keep the largest
        island and fill its holes).
    inside, outside
        The two values (``--binval``, ``--binvalnot``).
    mask, mask_threshold
        Voxels where this volume is below the threshold are ``outside``.
    merge
        A volume whose values the voxels out of the range get, instead of ``outside``.
    absolute
        The image's absolute values are taken.
    frame
        One frame only (every one without it).
    zero_edges
        The volume's outermost voxels are ``outside``.
    dilate, erode, erode_neighbours
        How many times the mask is grown, then shrunk, by one voxel; it is shrunk where a neighbour
        by a ``"face"``, an ``"edge"`` or a ``"corner"`` is out of it.
    remove_islands, fill_holes
        Only the largest of its islands stays; the holes in it become ``inside``.
    fix_topology
        Voxels are added until the mask's surface is one sphere, as few as FreeSurfer finds.
    bounding_box
        Crop to the mask's box with this pad (``--bb``).
    replace
        ``{label: other label}``, in order: each applied to what the ones before made.
    uint8
        The output is of bytes, not of 32-bit integers.
    n_threads
        0: every logical CPU. The result does not depend on it.

    Returns
    -------
    Image
        The mask. Failures raise :class:`RuntimeError` with FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mri_binarize", implementation)
    n = int(n_threads)
    if n < 0:
        raise ValueError(f"n_threads must be 0 (all) or positive, not {n_threads}")
    if structures is not None and structures not in STRUCTURES:
        raise ValueError(f"structures must be one of {', '.join(STRUCTURES)}, not {structures!r}")
    if erode_neighbours not in _NEIGHBOURS:
        raise ValueError(f"erode_neighbours must be 'face', 'edge' or 'corner', not {erode_neighbours!r}")  # fmt: skip
    options: list[str] = []
    numbers = (("--min", minimum), ("--max", maximum), ("--rmin", min_of_mean), ("--rmax", max_of_mean),
               ("--pct", top_percent))  # fmt: skip
    for name, value in numbers:
        if value is not None:
            options += [name, repr(float(value))]
    if len(match) > 0:
        options += ["--match", *(str(int(v)) for v in match)]
    if structures is not None:
        options.append(f"--{structures}")
    if structures != "gm" or (inside, outside) != (1, 0):
        options += ["--binval", str(int(inside)), "--binvalnot", str(int(outside))]
    if frame is not None:
        options += ["--frame", str(int(frame))]
    flags = ((absolute, "--abs"), (zero_edges, "--zero-edges"), (uint8, "--uchar"),
             (remove_islands, "--remove-islands"), (fill_holes, "--fill-holes"),
             (fix_topology, "--fix-vol-topo"))  # fmt: skip
    options += [name for given, name in flags if given]
    for name, count in (("--dilate", dilate), (_NEIGHBOURS[erode_neighbours], erode)):
        if count:
            options += [name, str(int(count))]
    if bounding_box is not None:
        options += ["--bb", str(int(bounding_box))]
    chosen = len(match) > 0 or structures is not None or any(v is not None for _, v in numbers)
    for label, other in (replace or {}).items():
        options += ["--replace" if chosen else "--replaceonly", str(int(label)), str(int(other))]
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        source = _run.volume(image, folder, nifti=True, name="image.mgh", frames=True)
        if mask is not None:
            options += ["--mask", _run.volume(mask, folder, nifti=True, name="mask.mgh")]
            options += ["--mask-thresh", repr(float(mask_threshold))]
        if merge is not None:
            options += ["--merge", _run.volume(merge, folder, nifti=True, name="merge.mgh", frames=True)]  # fmt: skip
        out = os.path.join(folder, "output.mgh") if output is None else os.path.abspath(os.fspath(output))  # fmt: skip
        words = ["--noverbose", "--i", source, "--o", out, *options]
        _run.run("mri_binarize", words, upstream_defects=upstream_defects, implementation=implementation, rounding=rounding, n_threads=n or os.cpu_count() or 1)  # fmt: skip
        return _run.read_volume(out)
