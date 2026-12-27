# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/talairach_afd.toml: edit that.
"""``lx.freesurfer.talairach_afd``: FreeSurfer 8.2.0's ``talairach_afd``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, TransformLike

__all__ = ["TalairachAfdResult", "talairach_afd"]

PROGRAM = Program(
    "talairach_afd",
    (
        Argument("xfm", "-xfm", "transform"),
        Argument("subj", "-subj", "folder"),
        Argument("threshold", "-T", "float"),
        Argument("afd", "-afd", "folder"),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class TalairachAfdResult(ProgramResult):
    """What :func:`talairach_afd` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------

    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """


def talairach_afd(
    *,
    xfm: TransformLike | None = None,
    subj: PathLike | None = None,
    threshold: float | None = None,
    afd: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> TalairachAfdResult:
    """FreeSurfer's ``talairach_afd``: checks a Talairach transform against FreeSurfer's training set
    of 591 good ones, and fails for an outlier.

    It says how likely the transform's scales, shears and turns are among those of the set (its
    translation does not count). A transform below ``threshold`` is a failure, as every other:
    ``RuntimeError``, whose message holds the two numbers. recon-all's step "Talairach Failure
    Detection" runs it with 0.005. The training set stands in FreeSurfer's own folder
    (``$FREESURFER_HOME/fsafd``): ``afd`` names another.

    Parameters
    ----------
    xfm
        ``-xfm``. The transform.
    subj
        ``-subj``. A subject's folder instead, whose ``mri/transforms/talairach.xfm`` it is.
    threshold
        ``-T``. The probability below which it fails (0.01).
    afd
        ``-afd``. A training set's folder: its mean, its covariances and its probabilities.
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
    TalairachAfdResult
        What it says of a good transform (``log``). A failure raises :class:`RuntimeError` with the
        program's messages.
    """
    return _engine.call(PROGRAM, TalairachAfdResult, locals())
