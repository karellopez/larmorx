# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_topo_fixer.toml: edit that.
"""``lx.freesurfer.mris_topo_fixer``: FreeSurfer 8.2.0's ``mris_topo_fixer``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
from typing import Literal

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult
from larmorx.freesurfer.formats import Surface

__all__ = ["MrisTopoFixerResult", "mris_topo_fixer"]

PROGRAM = Program(
    "mris_topo_fixer",
    (
        Argument("orig_name", "-orig_name", "str"),
        Argument("out_name", "-out_name", "str"),
        Argument("seed", "-seed", "int"),
        Argument("fast", "-fast", "flag"),
        Argument("minimal", "-minimal", "flag"),
        Argument("pct", "-pct", "float"),
        Argument("nmin", "-nmin", "int"),
        Argument("loop_pct", "-loop_pct", "float"),
        Argument("smooth", "-smooth", "int"),
        Argument("match", "-match", "int"),
        Argument("weight_mri", "-mri", "float"),
        Argument("weight_volume", "-unmri", "float"),
        Argument("weight_curv", "-curv", "float"),
        Argument("weight_qcurv", "-qcurv", "float"),
        Argument("usual_contrast", "-usual_contrast", "flag"),
        Argument("inverted_contrast", "-inverted_contrast", "flag"),
        Argument("detect_contrast", "-detect_contrast", "flag"),
        Argument("keep_intersections", "-int", "flag"),
        Argument("ascii", "-asc", "flag"),
        Argument("subject", None, "str"),
        Argument("hemisphere", None, "str", choices=("lh", "rh")),
        Argument("defect", None, "int"),
    ),
    also=(
        Also("output", "surface", "{subjects_dir}/{subject}/surf/{hemi}.{out_name|orig_corrected}"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisTopoFixerResult(ProgramResult):
    """What :func:`mris_topo_fixer` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The corrected surface.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Surface | Path | None


def mris_topo_fixer(
    subject: str,
    hemisphere: Literal["lh", "rh"],
    *,
    orig_name: str | None = None,
    out_name: str | None = None,
    seed: int | None = None,
    fast: bool = False,
    minimal: bool = False,
    pct: float | None = None,
    nmin: int | None = None,
    loop_pct: float | None = None,
    smooth: int | None = None,
    match: int | None = None,
    weight_mri: float | None = None,
    weight_volume: float | None = None,
    weight_curv: float | None = None,
    weight_qcurv: float | None = None,
    usual_contrast: bool = False,
    inverted_contrast: bool = False,
    detect_contrast: bool = False,
    keep_intersections: bool = False,
    ascii: bool = False,
    defect: int | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisTopoFixerResult:
    """FreeSurfer's ``mris_topo_fixer``: removes the holes and handles of a surface of the cortex by
    cutting along short loops.

    Another way than ``mris_fix_topology``'s, which recon-all takes when it is asked for
    (``-use-new-fixer``). For each hole or handle many loops are tried, and the cut that fits the
    image best is kept.

    Parameters
    ----------
    subject
        The subject's name in the folder of the subjects.
    hemisphere
        The hemisphere.
    orig_name
        ``-orig_name``. The surface that is corrected, by its name (``orig``).
    out_name
        ``-out_name``. The corrected surface's name (``orig_corrected``).
    seed
        ``-seed``. The seed of the random choices.
    fast
        ``-fast``. Fewer tries.
    minimal
        ``-minimal``. One try a defect, the shortest loop.
    pct
        ``-pct``. How many loops are tried, as a part of the defect's triangles (0.15).
    nmin
        ``-nmin``. So many more are always tried (10).
    loop_pct
        ``-loop_pct``. At least this part of the triangles is tried, and ``nmin`` (0.4).
    smooth
        ``-smooth``. How a patch is smoothed: a way from 1 on, or not at all (0).
    match
        ``-match``. Moves a patch to the border seen in the image (1), or not (0).
    weight_mri
        ``-mri``. The weight of the intensities beside the surface (0).
    weight_volume
        ``-unmri``. The weight of the intensities in a volume around it (1).
    weight_curv
        ``-curv``. The weight of the angle to the neighbours (4).
    weight_qcurv
        ``-qcurv``. The weight of the curvature (0).
    usual_contrast
        ``-usual_contrast``. White matter is brighter than gray matter (else it is found out).
    inverted_contrast
        ``-inverted_contrast``. White matter is darker.
    detect_contrast
        ``-detect_contrast``. Which it is, is found out (it is).
    keep_intersections
        ``-int``. Lets faces cross each other.
    ascii
        ``-asc``. Writes the surface as text (its name with ``.asc``).
    defect
        Corrects this defect alone.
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
    MrisTopoFixerResult
        The corrected surface's file in the subject's ``surf`` folder (``output``). A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MrisTopoFixerResult, locals())
