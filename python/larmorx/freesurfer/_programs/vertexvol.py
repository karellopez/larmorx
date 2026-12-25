# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/vertexvol.toml: edit that.
"""``lx.freesurfer.vertexvol``: FreeSurfer 8.2.0's ``vertexvol``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult

__all__ = ["VertexvolResult", "vertexvol"]

PROGRAM = Program(
    "vertexvol",
    (
        Argument("subject", "--s", "str", main=True),
        Argument("left", "--lh", "flag"),
        Argument("right", "--rh", "flag"),
        Argument("th3", "--th3", "flag", off="--no-th3"),
    ),
    also=(
        Also("lh_volume", "values", "{subjects_dir}/{subject}/surf/lh.volume"),
        Also("rh_volume", "values", "{subjects_dir}/{subject}/surf/rh.volume"),
        Also("lh_area", "values", "{subjects_dir}/{subject}/surf/lh.area.mid"),
        Also("rh_area", "values", "{subjects_dir}/{subject}/surf/rh.area.mid"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class VertexvolResult(ProgramResult):
    """What :func:`vertexvol` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    lh_volume
        The left hemisphere's volume.
    rh_volume
        The right hemisphere's.
    lh_area
        The left hemisphere's area half way.
    rh_area
        The right hemisphere's.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    lh_volume: np.ndarray | Path | None
    rh_volume: np.ndarray | Path | None
    lh_area: np.ndarray | Path | None
    rh_area: np.ndarray | Path | None


def vertexvol(
    subject: str,
    *,
    left: bool = False,
    right: bool = False,
    th3: bool | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> VertexvolResult:
    """FreeSurfer's ``vertexvol``: measures the volume of the cortex at each vertex of a hemisphere,
    between the white and the outer surface.

    A script of FreeSurfer's, which recon-all runs once a hemisphere: it makes ``?h.volume``, and
    ``?h.area.mid``, the area half way between the two surfaces.

    Parameters
    ----------
    subject
        ``--s``. The subject's name in the folder of the subjects.
    left
        ``--lh``. The left hemisphere.
    right
        ``--rh``. The right hemisphere.
    th3
        ``--th3``, ``--no-th3``. The volume of the space between the surfaces, vertex by vertex (it
        is); else the area times the thickness.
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
    VertexvolResult
        The files of the volume and of the area in the subject's ``surf`` folder. A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, VertexvolResult, locals())
