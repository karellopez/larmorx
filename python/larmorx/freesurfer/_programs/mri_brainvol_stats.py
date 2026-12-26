# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_brainvol_stats.toml: edit that.
"""``lx.freesurfer.mri_brainvol_stats``: FreeSurfer 8.2.0's ``mri_brainvol_stats``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult
from larmorx.freesurfer.formats import StatsTable

__all__ = ["MriBrainvolStatsResult", "mri_brainvol_stats"]

PROGRAM = Program(
    "mri_brainvol_stats",
    (Argument("subject", "--subject", "str", main=True),),
    also=(Also("table", "stats", "{subjects_dir}/{subject}/stats/brainvol.stats"),),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriBrainvolStatsResult(ProgramResult):
    """What :func:`mri_brainvol_stats` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    table
        The volumes.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    table: StatsTable | Path | None


def mri_brainvol_stats(
    subject: str,
    *,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriBrainvolStatsResult:
    """FreeSurfer's ``mri_brainvol_stats``: measures the volumes of the brain and its large parts:
    cortex, white matter, ventricles, cerebellum.

    It needs a subject whose surfaces and segmentation (``aseg.mgz``) are finished. The volumes of
    the cortex and the white matter are those between and inside the surfaces, the others are counts
    of voxels. recon-all runs it once a head; the tables of ``mri_segstats`` and
    ``mris_anatomical_stats`` take their first lines from its file.

    Parameters
    ----------
    subject
        ``--subject``. The subject's name in the folder of the subjects.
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
    MriBrainvolStatsResult
        The table in the subject's folder (``table``, ``stats/brainvol.stats``). A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriBrainvolStatsResult, locals())
