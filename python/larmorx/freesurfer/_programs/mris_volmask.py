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
from larmorx.image import Image

__all__ = ["MrisVolmaskResult", "mris_volmask"]

PROGRAM = Program(
    "mris_volmask",
    (
        Argument("label_left_white", "--label_left_white", "int"),
        Argument("label_left_ribbon", "--label_left_ribbon", "int"),
        Argument("label_right_white", "--label_right_white", "int"),
        Argument("label_right_ribbon", "--label_right_ribbon", "int"),
        Argument("label_background", "--label_background", "int"),
        Argument("aseg_name", "--aseg_name", "str"),
        Argument("surf_white", "--surf_white", "str"),
        Argument("surf_pial", "--surf_pial", "str"),
        Argument("name", "--out_root", "str"),
        Argument("save_ribbon", "--save_ribbon", "flag"),
        Argument("save_distance", "--save_distance", "flag"),
        Argument("cap_distance", "--cap_distance", "float"),
        Argument("edit_aseg", "--edit_aseg", "flag"),
        Argument("lh_only", "--lh-only", "flag"),
        Argument("rh_only", "--rh-only", "flag"),
        Argument("parallel", "--parallel", "flag"),
        Argument("subject", None, "str"),
    ),
    also=(
        Also("ribbon", "volume", "{subjects_dir}/{subject}/mri/{name|ribbon}.mgz"),
        Also("lh_ribbon", "volume", "{subjects_dir}/{subject}/mri/lh.{name|ribbon}.mgz"),
        Also("rh_ribbon", "volume", "{subjects_dir}/{subject}/mri/rh.{name|ribbon}.mgz"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisVolmaskResult(ProgramResult):
    """What :func:`mris_volmask` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    ribbon
        The four parts.
    lh_ribbon
        The left hemisphere's cortex; ``None`` without ``save_ribbon``.
    rh_ribbon
        The right hemisphere's.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    ribbon: Image | Path | None
    lh_ribbon: Image | Path | None
    rh_ribbon: Image | Path | None


def mris_volmask(
    subject: str,
    *,
    label_left_white: int | None = None,
    label_left_ribbon: int | None = None,
    label_right_white: int | None = None,
    label_right_ribbon: int | None = None,
    label_background: int | None = None,
    aseg_name: str | None = None,
    surf_white: str | None = None,
    surf_pial: str | None = None,
    name: str | None = None,
    save_ribbon: bool = False,
    save_distance: bool = False,
    cap_distance: float | None = None,
    edit_aseg: bool = False,
    lh_only: bool = False,
    rh_only: bool = False,
    parallel: bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisVolmaskResult:
    """FreeSurfer's ``mris_volmask``: labels every voxel of a subject by where it lies between the
    surfaces: white matter, cortex, or outside.

    A voxel belongs to the cortex when its centre lies between the white and the outer surface of a
    hemisphere. recon-all runs it once a head, with its own numbers for the four parts (2 and 3, 41
    and 42); ``ribbon.mgz`` is what the segmentation is corrected with.

    Parameters
    ----------
    subject
        The subject's name in the folder of the subjects.
    label_left_white
        ``--label_left_white``. The number of the left hemisphere's white matter (20).
    label_left_ribbon
        ``--label_left_ribbon``. The number of its cortex (10).
    label_right_white
        ``--label_right_white``. The number of the right hemisphere's white matter (120).
    label_right_ribbon
        ``--label_right_ribbon``. The number of its cortex (110).
    label_background
        ``--label_background``. The number of everything else (0).
    aseg_name
        ``--aseg_name``. The volume whose grid is used, by its name in the subject's ``mri``
        (``aseg``).
    surf_white
        ``--surf_white``. The white surfaces' name (``white``).
    surf_pial
        ``--surf_pial``. The outer surfaces' name (``pial``).
    name
        ``--out_root``. The name of the files it writes (``ribbon``).
    save_ribbon
        ``--save_ribbon``. Also writes each hemisphere's cortex as a mask.
    save_distance
        ``--save_distance``. Also writes how far each voxel lies from each surface.
    cap_distance
        ``--cap_distance``. The largest distance that is measured, in voxels (3).
    edit_aseg
        ``--edit_aseg``. Corrects the segmentation by the surfaces instead (``aseg.ribbon.mgz``).
    lh_only
        ``--lh-only``. The left hemisphere alone.
    rh_only
        ``--rh-only``. The right hemisphere alone.
    parallel
        ``--parallel``. The surfaces side by side.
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
        The files it wrote into the subject's ``mri`` folder. A failure raises :class:`RuntimeError`
        with the program's messages.
    """
    return _engine.call(PROGRAM, MrisVolmaskResult, locals())
