# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_coreg.toml: edit that.
"""``lx.freesurfer.mri_coreg``: FreeSurfer 8.2.0's ``mri_coreg``."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import (
    Argument,
    PathLike,
    Program,
    ProgramResult,
    TransformLike,
    VolumeLike,
)
from larmorx.freesurfer.transforms import LinearTransform
from larmorx.image import Image

__all__ = ["MriCoregResult", "mri_coreg"]

PROGRAM = Program(
    "mri_coreg",
    (
        Argument("moving", "--mov", "volume", main=True),
        Argument("reference", "--ref", "volume"),
        Argument("output", "--reg", "transform", out=True, main=True),
        Argument("register_dat", "--regdat", "file"),
        Argument("subject", "--s", "str"),
        Argument("ref_mask", "--ref-mask", "volume"),
        Argument("no_ref_mask", "--no-ref-mask", "flag"),
        Argument("mov_mask", "--mov-mask", "volume"),
        Argument("dof", "--dof", "int"),
        Argument("zscale", "--zscale", "flag"),
        Argument("xz_plane", "--xztrans+yrot", "flag"),
        Argument("xy_plane", "--xytrans+zrot", "flag"),
        Argument("xy_plane_affine", "--xytrans+zrot+xyscale+xyshear", "flag"),
        Argument("separations", "--sep", "int", many=True),
        Argument("ftol", "--ftol", "float"),
        Argument("linmintol", "--linmintol", "float"),
        Argument("nitersmax", "--nitersmax", "int"),
        Argument("bf", "--bf", "flag", off="--no-bf"),
        Argument("bf_lim", "--bf-lim", "float"),
        Argument("bf_nsamp", "--bf-nsamp", "int"),
        Argument("sat", "--sat", "float"),
        Argument("seed", "--seed", "int"),
        Argument("no_coord_dither", "--no-coord-dither", "flag"),
        Argument("no_intensity_dither", "--no-intensity-dither", "flag"),
        Argument("no_dither", "--no-dither", "flag"),
        Argument("mov_idither", "--mov-idither", "volume"),
        Argument("no_smooth", "--no-smooth", "flag"),
        Argument("ref_fwhm", "--ref-fwhm", "float"),
        Argument("mov_oob", "--mov-oob", "flag", off="--no-mov-oob"),
        Argument("cras0", "--cras0", "flag", off="--no-cras0"),
        Argument("centroid", "--centroid", "flag"),
        Argument("trans", "--trans", "float float float"),
        Argument("rot", "--rot", "float float float"),
        Argument("scale", "--scale", "float float float"),
        Argument("shear", "--shear", "float float float"),
        Argument("init_reg", "--init-reg", "transform"),
        Argument("init_reg_save", "--init-reg-save", "transform", out=True),
        Argument("ras2ras", "--ras2ras", "flag"),
        Argument("conf_ref", "--conf-ref", "flag"),
        Argument("params", "--params", "text", out=True),
        Argument("final_cost", "--final-cost", "text", out=True),
        Argument("log_cost", "--log-cost", "text", out=True),
        Argument("movout", "--movout", "volume", out=True),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriCoregResult(ProgramResult):
    """What :func:`mri_coreg` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The transform.
    init_reg_save
        The transform it starts from.
    params
        The parameters found, as text.
    final_cost
        The last value of the cost, as text.
    log_cost
        Every value of the cost, as text.
    movout
        The moving volume after its mask.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: LinearTransform | Path
    init_reg_save: LinearTransform | Path | None
    params: str | Path | None
    final_cost: str | Path | None
    log_cost: str | Path | None
    movout: Image | Path | None


def mri_coreg(
    moving: VolumeLike,
    reference: VolumeLike | None = None,
    output: PathLike | None = None,
    *,
    register_dat: PathLike | None = None,
    subject: str | None = None,
    ref_mask: VolumeLike | None = None,
    no_ref_mask: bool = False,
    mov_mask: VolumeLike | None = None,
    dof: int | None = None,
    zscale: bool = False,
    xz_plane: bool = False,
    xy_plane: bool = False,
    xy_plane_affine: bool = False,
    separations: Sequence[int] = (),
    ftol: float | None = None,
    linmintol: float | None = None,
    nitersmax: int | None = None,
    bf: bool | None = None,
    bf_lim: float | None = None,
    bf_nsamp: int | None = None,
    sat: float | None = None,
    seed: int | None = None,
    no_coord_dither: bool = False,
    no_intensity_dither: bool = False,
    no_dither: bool = False,
    mov_idither: VolumeLike | None = None,
    no_smooth: bool = False,
    ref_fwhm: float | None = None,
    mov_oob: bool | None = None,
    cras0: bool | None = None,
    centroid: bool = False,
    trans: tuple[float, float, float] | None = None,
    rot: tuple[float, float, float] | None = None,
    scale: tuple[float, float, float] | None = None,
    shear: tuple[float, float, float] | None = None,
    init_reg: TransformLike | None = None,
    init_reg_save: PathLike | bool = False,
    ras2ras: bool = False,
    conf_ref: bool = False,
    params: PathLike | bool = False,
    final_cost: PathLike | bool = False,
    log_cost: PathLike | bool = False,
    movout: PathLike | bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriCoregResult:
    """FreeSurfer's ``mri_coreg``: registers two volumes of a head by their joint histogram, as SPM's
    coregistration does: a rigid transform, or up to 12 parameters.

    The transform that makes the two volumes' intensities say most about each other (the normalized
    mutual information) is searched for with Powell's method, first on a coarse grid of voxels, then
    on a finer one. fMRIPrep runs it to start ``bbregister`` with a functional volume and the
    anatomy.

    Parameters
    ----------
    moving
        ``--mov``. The volume that moves.
    reference
        ``--ref``. The volume it is registered to; with ``subject``, that subject's
        ``brainmask.mgz`` without it.
    output
        ``--reg``. The transform. Without a name it comes back in memory.
    register_dat
        ``--regdat``. The transform as ``register.dat`` too.
    subject
        ``--s``. A subject: its ``brainmask.mgz`` is the reference and its ``aparc+aseg.mgz`` the
        reference's mask.
    ref_mask
        ``--ref-mask``. Only voxels of the reference where this volume is not 0 count.
    no_ref_mask
        ``--no-ref-mask``. No mask of the reference with ``subject``.
    mov_mask
        ``--mov-mask``. Only voxels of the moving volume where this volume is not 0 count.
    dof
        ``--dof``. The parameters: 6 (rigid, the default), 7 (one scale), 9 (three scales) or 12
        (affine).
    zscale
        ``--zscale``. Rigid, and a scale along the third axis.
    xz_plane
        ``--xztrans+yrot``. Two translations and the rotation in the plane of the first and third
        axes.
    xy_plane
        ``--xytrans+zrot``. Two translations and the rotation in the plane of the first two axes.
    xy_plane_affine
        ``--xytrans+zrot+xyscale+xyshear``. The same with two scales and a shear.
    separations
        ``--sep``. The distances between the voxels that are read, one search for each (4, then 2).
        As many as wanted.
    ftol
        ``--ftol``. The search ends when the cost changes by less than this part of it (1e-7).
    linmintol
        ``--linmintol``. The same for the search along one line (0.001).
    nitersmax
        ``--nitersmax``. The search's rounds at most (4).
    bf
        ``--bf``, ``--no-bf``. First tries translations and rotations over a range (it does).
    bf_lim
        ``--bf-lim``. That range, in mm and degrees either way (30).
    bf_nsamp
        ``--bf-nsamp``. The tries in that range (30).
    sat
        ``--sat``. Intensities above this percentile count as its value (99.99).
    seed
        ``--seed``. The seed of the small random shifts of positions and intensities (53).
    no_coord_dither
        ``--no-coord-dither``. No random shifts of the positions.
    no_intensity_dither
        ``--no-intensity-dither``. No random shifts of the intensities.
    no_dither
        ``--no-dither``. Neither.
    mov_idither
        ``--mov-idither``. The moving volume's shifts of intensity, instead of random ones.
    no_smooth
        ``--no-smooth``. The volumes are not smoothed first.
    ref_fwhm
        ``--ref-fwhm``. The reference alone is smoothed, by so many mm.
    mov_oob
        ``--mov-oob``, ``--no-mov-oob``. Voxels that fall out of the moving volume count as 0 (they
        are left out).
    cras0
        ``--cras0``, ``--no-cras0``. The search starts with the volumes' centres on each other (it
        does); ``False``: with their scanner coordinates.
    centroid
        ``--centroid``. It starts with the centres of the intensities on each other.
    trans
        ``--trans``. Translations to start from, in mm; from the scanner coordinates then.
    rot
        ``--rot``. Rotations to start from, in degrees.
    scale
        ``--scale``. Scales to start from.
    shear
        ``--shear``. Shears to start from.
    init_reg
        ``--init-reg``. A transform to start from.
    init_reg_save
        ``--init-reg-save``. The transform it starts from. ``True``: in memory.
    ras2ras
        ``--ras2ras``. The file's matrix is between scanner coordinates, not between voxels; the
        same transform.
    conf_ref
        ``--conf-ref``. The reference is first put on recon-all's grid.
    params
        ``--params``. The parameters found, as text. ``True``: in memory.
    final_cost
        ``--final-cost``. The last value of the cost, as text. ``True``: in memory.
    log_cost
        ``--log-cost``. Every value of the cost, as text. ``True``: in memory.
    movout
        ``--movout``. The moving volume after its mask. ``True``: in memory.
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
    MriCoregResult
        The transform from the moving volume's scanner coordinates to the reference's (``output``).
        A failure raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriCoregResult, locals())
