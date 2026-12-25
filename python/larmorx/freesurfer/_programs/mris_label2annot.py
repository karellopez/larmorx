# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_label2annot.toml: edit that.
"""``lx.freesurfer.mris_label2annot``: FreeSurfer 8.2.0's ``mris_label2annot``."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Literal

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, LabelLike, PathLike, Program, ProgramResult
from larmorx.freesurfer.formats import Annotation

__all__ = ["MrisLabel2annotResult", "mris_label2annot"]

PROGRAM = Program(
    "mris_label2annot",
    (
        Argument("subject", "--s", "str", main=True),
        Argument("hemisphere", "--h", "str", main=True, choices=("lh", "rh")),
        Argument("output", "--annot-path", "annotation", out=True, main=True),
        Argument("ctab", "--ctab", "file"),
        Argument("labels", "--l", "label", many=True),
        Argument("ldir", "--ldir", "folder"),
        Argument("ldir_default", "--ldir-default", "flag"),
        Argument("maxstatwinner", "--maxstatwinner", "flag"),
        Argument("thresh", "--thresh", "float"),
        Argument("do_unknown_stat", "--do-unknown-stat", "flag"),
        Argument("no_unknown", "--no-unknown", "flag"),
        Argument("dilate_into_unknown", "--dilate-into-unknown", "str"),
        Argument("surf", "--surf", "str"),
        Argument("nhits", "--nhits", "overlay", out=True),
        Argument("table", "--prn-ctab", "text", out=True),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisLabel2annotResult(ProgramResult):
    """What :func:`mris_label2annot` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The annotation.
    nhits
        How many labels each vertex is in.
    table
        The table that was used.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Annotation | Path
    nhits: np.ndarray | Path | None
    table: str | Path | None


def mris_label2annot(
    subject: str,
    hemisphere: Literal["lh", "rh"],
    output: PathLike | None = None,
    *,
    ctab: PathLike | None = None,
    labels: Sequence[LabelLike] = (),
    ldir: PathLike | None = None,
    ldir_default: bool = False,
    maxstatwinner: bool = False,
    thresh: float | None = None,
    do_unknown_stat: bool = False,
    no_unknown: bool = False,
    dilate_into_unknown: str | None = None,
    surf: str | None = None,
    nhits: PathLike | bool = False,
    table: PathLike | bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisLabel2annotResult:
    """FreeSurfer's ``mris_label2annot``: puts labels of a hemisphere together into one annotation,
    with the names and colours of a table.

    Each label is a region of the annotation, found in the table by its name. Where labels overlap,
    the later one wins, or with ``maxstatwinner`` the one with the larger value at the vertex.

    recon-all runs it three times a hemisphere, for the Brodmann areas and the visual cortex
    (``?h.BA_exvivo.annot``).

    Parameters
    ----------
    subject
        ``--s``. The subject's name in the folder of the subjects.
    hemisphere
        ``--h``. The hemisphere.
    output
        ``--annot-path``. The annotation. Without a name it comes back in memory.
    ctab
        ``--ctab``. The table of names and colours; needed.
    labels
        ``--l``. The labels, each named as its region in the table (``lh.V1_exvivo.label``); without
        any, every region of the table with a file in ``ldir``. As many as wanted.
    ldir
        ``--ldir``. The folder where the labels of the table are looked for (this one).
    ldir_default
        ``--ldir-default``. Looks for them in the subject's ``label`` folder.
    maxstatwinner
        ``--maxstatwinner``. Where labels overlap, the larger value wins.
    thresh
        ``--thresh``. Leaves a label's vertices with a value below this out.
    do_unknown_stat
        ``--do-unknown-stat``. No region where all the labels' values together leave more to none of
        them.
    no_unknown
        ``--no-unknown``. Vertices without a label get no region at all, instead of the table's
        first.
    dilate_into_unknown
        ``--dilate-into-unknown``. This region grows over all vertices beside it that have none.
    surf
        ``--surf``. The surface whose vertices are counted, by its name in the subject's folder
        (``orig``).
    nhits
        ``--nhits``. How many labels each vertex is in. ``True``: in memory.
    table
        ``--prn-ctab``. The table that was used. ``True``: in memory.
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
    MrisLabel2annotResult
        The annotation (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MrisLabel2annotResult, locals())
