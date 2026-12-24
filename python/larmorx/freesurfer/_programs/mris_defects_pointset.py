# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_defects_pointset.toml: edit that.
"""``lx.freesurfer.mris_defects_pointset``: FreeSurfer 8.2.0's ``mris_defects_pointset``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import (
    Argument,
    LabelLike,
    PathLike,
    Program,
    ProgramResult,
    SurfaceLike,
    ValuesLike,
)

__all__ = ["MrisDefectsPointsetResult", "mris_defects_pointset"]

PROGRAM = Program(
    "mris_defects_pointset",
    (
        Argument("surface", "--surf", "surface", main=True),
        Argument("defects", "--defects", "values", main=True),
        Argument("output", "--out", "text", out=True, main=True),
        Argument("label", "--label", "label"),
        Argument("control", "--control", "flag"),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisDefectsPointsetResult(ProgramResult):
    """What :func:`mris_defects_pointset` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The points.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: str | Path


def mris_defects_pointset(
    surface: SurfaceLike,
    defects: ValuesLike,
    output: PathLike | None = None,
    *,
    label: LabelLike | None = None,
    control: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisDefectsPointsetResult:
    """FreeSurfer's ``mris_defects_pointset``: makes a file of points, one in the middle of each defect
    of a surface, to look at them in a viewer.

    The defects are those ``mris_fix_topology`` found. recon-all makes the file through
    ``defect2seg``, for quality control.

    Parameters
    ----------
    surface
        ``--surf``. The surface before its topology was corrected (``lh.orig.nofix``).
    defects
        ``--defects``. Each vertex's defect, 0 for none (``lh.defect_labels``).
    output
        ``--out``. The points. Without a name it comes back in memory.
    label
        ``--label``. Only the defects' vertices in this label.
    control
        ``--control``. The points in FreeSurfer's older format.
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
    MrisDefectsPointsetResult
        The points, as the text of a JSON file (``output``). A failure raises :class:`RuntimeError`
        with the program's messages.
    """
    return _engine.call(PROGRAM, MrisDefectsPointsetResult, locals())
