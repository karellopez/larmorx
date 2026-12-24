# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/label-cortex.toml: edit that.
"""``lx.freesurfer.label_cortex``: FreeSurfer 8.2.0's ``label-cortex``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult
from larmorx.freesurfer.formats import Label

__all__ = ["LabelCortexResult", "label_cortex"]

PROGRAM = Program(
    "label-cortex",
    (
        Argument("subject", "--s", "str", main=True),
        Argument("left", "--lh", "flag"),
        Argument("right", "--rh", "flag"),
        Argument("fix_ga", "--fix-ga", "flag", off="--no-fix-ga"),
        Argument("hip_amyg", "--hip-amyg", "flag", off="--no-hip-amyg"),
        Argument("thresh", "--thresh", "float"),
        Argument("force", "--force", "flag", off="--no-force"),
        Argument("log", "--log", "file"),
    ),
    also=(
        Also("lh", "label", "{subjects_dir}/{subject}/label/lh.cortex.label"),
        Also("rh", "label", "{subjects_dir}/{subject}/label/rh.cortex.label"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class LabelCortexResult(ProgramResult):
    """What :func:`label_cortex` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    lh
        The left hemisphere's label.
    rh
        The right hemisphere's label.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    lh: Label | Path | None
    rh: Label | Path | None


def label_cortex(
    subject: str,
    *,
    left: bool = False,
    right: bool = False,
    fix_ga: bool | None = None,
    hip_amyg: bool | None = None,
    thresh: float | None = None,
    force: bool | None = None,
    log: PathLike | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> LabelCortexResult:
    """FreeSurfer's ``label-cortex``: makes the label of a hemisphere's cortex: every vertex but those
    of the midline and around the hippocampus.

    A script of FreeSurfer's: the vertices that lie on something other than cortex in the subject's
    segmentation are left out. recon-all runs it once a hemisphere; in version 8's stream with
    ``fix_ga``.

    Parameters
    ----------
    subject
        ``--s``. The subject's name in the folder of the subjects.
    left
        ``--lh``. The left hemisphere alone (both without this and ``right``).
    right
        ``--rh``. The right hemisphere alone.
    fix_ga
        ``--fix-ga``, ``--no-fix-ga``. Adds the gyrus ambiens, which the segmentation of the
        hippocampus takes from the cortex (needs ``mri/entowm.mgz``).
    hip_amyg
        ``--hip-amyg``, ``--no-hip-amyg``. Also makes the label with the hippocampus and the
        amygdala (``?h.cortex+hipamyg.label``).
    thresh
        ``--thresh``. How much a vertex of the gyrus ambiens must face the middle (0.01).
    force
        ``--force``, ``--no-force``. Makes the labels again even where they are newer than what they
        are made from.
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
    LabelCortexResult
        The label's file (``lh``, ``rh``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, LabelCortexResult, locals())
