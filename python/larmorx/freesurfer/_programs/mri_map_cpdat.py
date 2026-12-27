# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_map_cpdat.toml: edit that.
"""``lx.freesurfer.mri_map_cpdat``: FreeSurfer 8.2.0's ``mri_map_cpdat``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, TransformLike

__all__ = ["MriMapCpdatResult", "mri_map_cpdat"]

PROGRAM = Program(
    "mri_map_cpdat",
    (
        Argument("points", "-in", "file"),
        Argument("output", "-out", "text", out=True, main=True),
        Argument("lta", "-lta", "transform"),
        Argument("tomni305", "-tomni305", "str"),
        Argument("frommni305", "-frommni305", "str"),
        Argument("slf", "-slf", "file"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriMapCpdatResult(ProgramResult):
    """What :func:`mri_map_cpdat` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The points in the other space.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: str | Path


def mri_map_cpdat(
    points: PathLike | None = None,
    output: PathLike | None = None,
    *,
    lta: TransformLike | None = None,
    tomni305: str | None = None,
    frommni305: str | None = None,
    slf: PathLike | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriMapCpdatResult:
    """FreeSurfer's ``mri_map_cpdat``: maps a file of control points to another volume's space by a
    linear transform.

    ``recon-all -long`` brings the control points of a time point to its longitudinal run with it.
    With ``tomni305`` and ``frommni305`` the transform is a subject's own to the MNI305 space
    (``talairach.xfm``); ``slf`` gathers the points of many subjects there.

    Parameters
    ----------
    points
        ``-in``. The points (``tmp/control.dat``).
    output
        ``-out``. The points in the other space. Without a name it comes back in memory.
    lta
        ``-lta``. The transform.
    tomni305
        ``-tomni305``. A subject, whose points go to the MNI305 space.
    frommni305
        ``-frommni305``. A subject, to whose space points of the MNI305 space go.
    slf
        ``-slf``. A list of subjects: every point of all of them in the MNI305 space.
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
    MriMapCpdatResult
        The points (``output``). A failure raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriMapCpdatResult, locals())
