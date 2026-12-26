# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_relabel_hypointensities.toml: edit that.
"""``lx.freesurfer.mri_relabel_hypointensities``: FreeSurfer 8.2.0's ``mri_relabel_hypointensities``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, VolumeLike
from larmorx.image import Image

__all__ = ["MriRelabelHypointensitiesResult", "mri_relabel_hypointensities"]

PROGRAM = Program(
    "mri_relabel_hypointensities",
    (
        Argument("lh_only", "-lh", "flag"),
        Argument("rh_only", "-rh", "flag"),
        Argument("segmentation", None, "volume"),
        Argument("surfaces", None, "folder"),
        Argument("output", None, "volume", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriRelabelHypointensitiesResult(ProgramResult):
    """What :func:`mri_relabel_hypointensities` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The segmentation with these voxels as 77.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path


def mri_relabel_hypointensities(
    segmentation: VolumeLike,
    surfaces: PathLike,
    output: PathLike | None = None,
    *,
    lh_only: bool = False,
    rh_only: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriRelabelHypointensitiesResult:
    """FreeSurfer's ``mri_relabel_hypointensities``: gives voxels labelled as cortex that lie inside
    the white surface the label of dark white matter.

    Lesions and dark white matter look like cortex in a T1-weighted image, but the white surface
    goes around them. Dark voxels that touch the cortex become cortex. recon-all runs it once a
    head, before the segmentation is completed by the surfaces.

    Parameters
    ----------
    segmentation
        The segmentation.
    surfaces
        The folder of the subject's surfaces, with ``lh.white`` and ``rh.white``.
    output
        The segmentation with these voxels as 77. Without a name it comes back in memory.
    lh_only
        ``-lh``. The left hemisphere alone.
    rh_only
        ``-rh``. The right hemisphere alone.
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
    MriRelabelHypointensitiesResult
        The segmentation (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MriRelabelHypointensitiesResult, locals())
