# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_volmask.toml: edit that.
"""``lx.freesurfer.mris_volmask``: FreeSurfer 8.2.0's ``mris_volmask``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult

__all__ = ["MrisVolmaskResult", "mris_volmask"]

PROGRAM = Program(
    "mris_volmask",
    (
        Argument("surf_white", "--surf_white", "str"),
        Argument("surf_pial", "--surf_pial", "str"),
        Argument("aseg_name", "--aseg_name", "str"),
        Argument("out_root", "--out_root", "str"),
        Argument("label_background", "--label_background", "int"),
        Argument("label_left_white", "--label_left_white", "int"),
        Argument("label_left_ribbon", "--label_left_ribbon", "int"),
        Argument("label_right_white", "--label_right_white", "int"),
        Argument("label_right_ribbon", "--label_right_ribbon", "int"),
        Argument("save_ribbon", "--save_ribbon", "flag"),
        Argument("save_distance", "--save_distance", "flag"),
        Argument("cap_distance", "--cap_distance", "float"),
        Argument("lh_only", "--lh-only", "flag"),
        Argument("rh_only", "--rh-only", "flag"),
        Argument("parallel", "--parallel", "flag"),
        Argument("edit_aseg", "--edit_aseg", "flag"),
        Argument("subject", None, "str"),
    ),
    also=(
        Also("ribbon", "file", "{subjects_dir}/{subject}/mri/{out_root|ribbon}.mgz"),
        Also("left_ribbon", "file", "{subjects_dir}/{subject}/mri/lh.{out_root|ribbon}.mgz"),
        Also("right_ribbon", "file", "{subjects_dir}/{subject}/mri/rh.{out_root|ribbon}.mgz"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisVolmaskResult(ProgramResult):
    """What :func:`mris_volmask` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    ribbon
        The mask, in the subject's folder; ``None`` with ``edit_aseg``.
    left_ribbon
        The left hemisphere's ribbon, with ``save_ribbon``.
    right_ribbon
        The right one's.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    ribbon: Path | None
    left_ribbon: Path | None
    right_ribbon: Path | None


def mris_volmask(
    subject: str,
    *,
    surf_white: str | None = None,
    surf_pial: str | None = None,
    aseg_name: str | None = None,
    out_root: str | None = None,
    label_background: int | None = None,
    label_left_white: int | None = None,
    label_left_ribbon: int | None = None,
    label_right_white: int | None = None,
    label_right_ribbon: int | None = None,
    save_ribbon: bool = False,
    save_distance: bool = False,
    cap_distance: float | None = None,
    lh_only: bool = False,
    rh_only: bool = False,
    parallel: bool = False,
    edit_aseg: bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisVolmaskResult:
    """FreeSurfer's ``mris_volmask``: labels every voxel of a head by where its centre lies between the
    surfaces: in the white matter, in the cortex, or outside.

    A voxel inside a hemisphere's white surface is white matter, one between the white and the pial
    surface cortex. recon-all writes ``mri/ribbon.mgz`` with it, and each hemisphere's ribbon alone;
    what measures the cortex in volumes starts there.

    Parameters
    ----------
    subject
        The subject: the name of its folder.
    surf_white
        ``--surf_white``. The inner surfaces' name after ``lh.`` and ``rh.`` (``white``).
    surf_pial
        ``--surf_pial``. The outer surfaces' (``pial``).
    aseg_name
        ``--aseg_name``. The volume of the subject's ``mri`` folder that gives the grid of voxels,
        without ``.mgz`` (``aseg``).
    out_root
        ``--out_root``. The outputs' name (``ribbon``).
    label_background
        ``--label_background``. The label outside both hemispheres (0).
    label_left_white
        ``--label_left_white``. The left white matter's (20).
    label_left_ribbon
        ``--label_left_ribbon``. The left cortex's (10).
    label_right_white
        ``--label_right_white``. The right white matter's (120).
    label_right_ribbon
        ``--label_right_ribbon``. The right cortex's (110).
    save_ribbon
        ``--save_ribbon``. Also writes each hemisphere's ribbon: 1 in it, 0 elsewhere.
    save_distance
        ``--save_distance``. Also writes each voxel's distance to each surface, in voxels, above 0
        inside: ``lh.dwhite.ribbon.mgz`` and so on.
    cap_distance
        ``--cap_distance``. The largest distance measured (3): a voxel farther away gets it.
    lh_only
        ``--lh-only``. The left hemisphere alone.
    rh_only
        ``--rh-only``. The right hemisphere alone.
    parallel
        ``--parallel``. Says that the surfaces are measured at once; ``n_threads`` gives the
        threads, with or without it.
    edit_aseg
        ``--edit_aseg``. Writes no mask, but the segmentation with its cortex set from the surfaces:
        ``aseg.ribbon.mgz``.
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
    MrisVolmaskResult
        The files it wrote in the subject's ``mri`` folder: the mask (``ribbon``), and each
        hemisphere's ribbon with ``save_ribbon`` (``left_ribbon``, ``right_ribbon``). A failure
        raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MrisVolmaskResult, locals())
