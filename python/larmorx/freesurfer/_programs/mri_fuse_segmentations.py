# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_fuse_segmentations.toml: edit that.
"""``lx.freesurfer.mri_fuse_segmentations``: FreeSurfer 8.2.0's ``mri_fuse_segmentations``."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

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

__all__ = ["MriFuseSegmentationsResult", "mri_fuse_segmentations"]

PROGRAM = Program(
    "mri_fuse_segmentations",
    (
        Argument("aseg", "--aseg", "volume", main=True, many=True),
        Argument("nocc", "--nocc", "volume", main=True, many=True),
        Argument("norm", "--norm", "volume", main=True, many=True),
        Argument("trx", "--trx", "transform", many=True),
        Argument("sigma", "--sigma", "float"),
        Argument("input", None, "volume"),
        Argument("output", None, "volume", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriFuseSegmentationsResult(ProgramResult):
    """What :func:`mri_fuse_segmentations` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The segmentation.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path


def mri_fuse_segmentations(
    aseg: Sequence[VolumeLike],
    nocc: Sequence[VolumeLike],
    norm: Sequence[VolumeLike],
    input: VolumeLike,
    output: PathLike | None = None,
    *,
    trx: Sequence[TransformLike] = (),
    sigma: float | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriFuseSegmentationsResult:
    """FreeSurfer's ``mri_fuse_segmentations``: fuses the segmentations of a subject's time points into
    the first estimate of a longitudinal one.

    At each voxel every time point votes for its label, the more the nearer its intensity is to the
    input's (Sabuncu et al., MICCAI 2009). ``recon-all -long`` starts the segmentation of a time
    point from it (``aseg.fused.mgz``).

    Parameters
    ----------
    aseg
        ``--aseg``. Each time point's segmentation. As many as wanted.
    nocc
        ``--nocc``. Each time point's segmentation without the corpus callosum. As many as wanted.
    norm
        ``--norm``. Each time point's intensities. As many as wanted.
    input
        The intensities of the time point the result is for, or the base's.
    output
        The segmentation. Without a name it comes back in memory.
    trx
        ``--trx``. Each time point's transform to the input (``identity.nofile``: none); left out
        where all are in one space. As many as wanted.
    sigma
        ``--sigma``. How far an intensity may be from the input's: the width of a normal curve (3).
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
    MriFuseSegmentationsResult
        The fused segmentation (``output``). A failure raises :class:`RuntimeError` with the
        program's messages.
    """
    return _engine.call(PROGRAM, MriFuseSegmentationsResult, locals())
