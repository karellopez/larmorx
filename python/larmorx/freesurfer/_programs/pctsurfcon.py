# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/pctsurfcon.toml: edit that.
"""``lx.freesurfer.pctsurfcon``: FreeSurfer 8.2.0's ``pctsurfcon``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import (
    Also,
    Argument,
    PathLike,
    Program,
    ProgramResult,
    TransformLike,
    VolumeLike,
)
from larmorx.freesurfer.formats import StatsTable

__all__ = ["PctsurfconResult", "pctsurfcon"]

PROGRAM = Program(
    "pctsurfcon",
    (
        Argument("subject", "--s", "str", main=True),
        Argument("lh_only", "--lh-only", "flag"),
        Argument("rh_only", "--rh-only", "flag"),
        Argument("volume_name", "--fsvol", "str"),
        Argument("image", "--mov", "volume"),
        Argument("reg", "--reg", "transform"),
        Argument("name", "--b", "str"),
        Argument("gm_proj_frac", "--gm-proj-frac", "float"),
        Argument("gm_proj_abs", "--gm-proj-abs", "float"),
        Argument("wm_proj_abs", "--wm-proj-abs", "float"),
        Argument("no_mask", "--no-mask", "flag"),
        Argument("pial", "--pial", "flag"),
        Argument("neg", "--neg", "flag", off="--pos"),
        Argument("nearest", "--nearest", "flag"),
    ),
    also=(
        Also("lh_map", "overlay", "{subjects_dir}/{subject}/surf/lh.{name|w-g.pct}.mgh"),
        Also("rh_map", "overlay", "{subjects_dir}/{subject}/surf/rh.{name|w-g.pct}.mgh"),
        Also("lh_table", "stats", "{subjects_dir}/{subject}/stats/lh.{name|w-g.pct}.stats"),
        Also("rh_table", "stats", "{subjects_dir}/{subject}/stats/rh.{name|w-g.pct}.stats"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class PctsurfconResult(ProgramResult):
    """What :func:`pctsurfcon` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    lh_map
        The left hemisphere's map.
    rh_map
        The right hemisphere's.
    lh_table
        The left hemisphere's regions.
    rh_table
        The right hemisphere's.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    lh_map: np.ndarray | Path | None
    rh_map: np.ndarray | Path | None
    lh_table: StatsTable | Path | None
    rh_table: StatsTable | Path | None


def pctsurfcon(
    subject: str,
    *,
    lh_only: bool = False,
    rh_only: bool = False,
    volume_name: str | None = None,
    image: VolumeLike | None = None,
    reg: TransformLike | None = None,
    name: str | None = None,
    gm_proj_frac: float | None = None,
    gm_proj_abs: float | None = None,
    wm_proj_abs: float | None = None,
    no_mask: bool = False,
    pial: bool = False,
    neg: bool | None = None,
    nearest: bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> PctsurfconResult:
    """FreeSurfer's ``pctsurfcon``: measures at each vertex how much brighter the white matter is than
    the gray matter above it, in percent.

    A script of FreeSurfer's, which recon-all runs once a hemisphere: the image is read 1 mm inside
    the white surface and at 30 % of the cortex's thickness outside it. A poor contrast points at a
    poor image, or a surface in the wrong place.

    Parameters
    ----------
    subject
        ``--s``. The subject's name in the folder of the subjects.
    lh_only
        ``--lh-only``. The left hemisphere alone.
    rh_only
        ``--rh-only``. The right hemisphere alone.
    volume_name
        ``--fsvol``. The image, by its name in the subject's ``mri`` (``rawavg``).
    image
        ``--mov``. Another image instead.
    reg
        ``--reg``. The registration from that image to the subject, a file; without it its scanner
        coordinates count.
    name
        ``--b``. The files' name (``w-g.pct``).
    gm_proj_frac
        ``--gm-proj-frac``. Where the gray matter is read: at this part of the cortex's thickness
        (0.3).
    gm_proj_abs
        ``--gm-proj-abs``. Or so many mm outside the white surface.
    wm_proj_abs
        ``--wm-proj-abs``. Where the white matter is read: so many mm inside it (1).
    no_mask
        ``--no-mask``. Also where there is no cortex.
    pial
        ``--pial``. Around the outer surface instead of the white one.
    neg
        ``--neg``, ``--pos``. Gray matter less white matter.
    nearest
        ``--nearest``. Reads the nearest voxel, instead of between voxels.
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
    PctsurfconResult
        The files of the map and of its table by region in the subject's folder. A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, PctsurfconResult, locals())
