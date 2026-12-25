# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/defect2seg.toml: edit that.
"""``lx.freesurfer.defect2seg``: FreeSurfer 8.2.0's ``defect2seg``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult
from larmorx.image import Image

__all__ = ["Defect2segResult", "defect2seg"]

PROGRAM = Program(
    "defect2seg",
    (
        Argument("subject", "--s", "str", main=True),
        Argument("cortex", "--cortex", "flag", off="--no-cortex"),
        Argument("lh_only", "--lh-only", "flag"),
        Argument("rh_only", "--rh-only", "flag"),
        Argument("log", "--log", "file"),
    ),
    also=(
        Also("volume", "volume", "{subjects_dir}/{subject}/mri/surface.defects.mgz"),
        Also("lh_points", "file", "{subjects_dir}/{subject}/surf/lh.defects.pointset"),
        Also("rh_points", "file", "{subjects_dir}/{subject}/surf/rh.defects.pointset"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class Defect2segResult(ProgramResult):
    """What :func:`defect2seg` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    volume
        The defects.
    lh_points
        The middle of each defect of the left hemisphere, as ``mris_defects_pointset`` writes it.
    rh_points
        Those of the right one.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    volume: Image | Path | None
    lh_points: Path | None
    rh_points: Path | None


def defect2seg(
    subject: str,
    *,
    cortex: bool | None = None,
    lh_only: bool = False,
    rh_only: bool = False,
    log: PathLike | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Defect2segResult:
    """FreeSurfer's ``defect2seg``: makes a volume of the defects that the topology's correction found,
    each with a number of its own.

    A script of FreeSurfer's for quality control: the defects of the left hemisphere are 1001, 1002,
    ..., those of the right one 2001, 2002, .... recon-all runs it once a head.

    Parameters
    ----------
    subject
        ``--s``. The subject's name in the folder of the subjects.
    cortex
        ``--cortex``, ``--no-cortex``. Only what lies in the cortex.
    lh_only
        ``--lh-only``. The left hemisphere alone.
    rh_only
        ``--rh-only``. The right hemisphere alone.
    log
        ``--log``. The log's file.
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
    Defect2segResult
        The volume's file, and each hemisphere's file of points, in the subject's folder. A failure
        raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, Defect2segResult, locals())
