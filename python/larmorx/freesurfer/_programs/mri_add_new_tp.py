# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_add_new_tp.toml: edit that.
"""``lx.freesurfer.mri_add_new_tp``: FreeSurfer 8.2.0's ``mri_add_new_tp``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult
from larmorx.freesurfer.transforms import LinearTransform
from larmorx.image import Image

__all__ = ["MriAddNewTpResult", "mri_add_new_tp"]

PROGRAM = Program(
    "mri_add_new_tp",
    (
        Argument("base", None, "str"),
        Argument("time_point", None, "str"),
    ),
    also=(
        Also("mean", "volume", "{subjects_dir}/{base}/mri/norm.with_{time_point}.mgz"),
        Also(
            "to_base",
            "transform",
            "{subjects_dir}/{base}/mri/transforms/{time_point}_to_{base}.lta",
        ),
        Also(
            "from_base",
            "transform",
            "{subjects_dir}/{base}/mri/transforms/{base}_to_{time_point}.lta",
        ),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriAddNewTpResult(ProgramResult):
    """What :func:`mri_add_new_tp` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    mean
        The mean of all time points with the new one, which the base does not use.
    to_base
        From the time point to the base.
    from_base
        From the base to the time point.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    mean: Image | Path | None
    to_base: LinearTransform | Path | None
    from_base: LinearTransform | Path | None


def mri_add_new_tp(
    base: str,
    time_point: str,
    *,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriAddNewTpResult:
    """FreeSurfer's ``mri_add_new_tp``: adds a time point to a subject's finished longitudinal base
    without making the base again.

    The new time point is registered to the base, and its transforms and its name are added to the
    base's folder; the base's volumes stay as they are. How much the mean volume would have changed
    is said in ``mri/norm.with_<time point>.ssd.txt``. ``recon-all -long <time point> <base>
    -addtp`` runs it.

    Parameters
    ----------
    base
        The base.
    time_point
        The time point, whose recon-all is finished.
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
    MriAddNewTpResult
        The files added to the base's folder. A failure raises :class:`RuntimeError` with the
        program's messages.
    """
    return _engine.call(PROGRAM, MriAddNewTpResult, locals())
