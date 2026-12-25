# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/bbregister.toml: edit that.
"""``lx.freesurfer.bbregister``: FreeSurfer 8.2.0's ``bbregister``."""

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
    TransformLike,
    VolumeLike,
)
from larmorx.freesurfer.transforms import LinearTransform
from larmorx.image import Image

__all__ = ["BbregisterResult", "bbregister"]

PROGRAM = Program(
    "bbregister",
    (
        Argument("moving", "--mov", "volume", main=True),
        Argument("subject", "--s", "str"),
        Argument("output", "--lta", "transform", out=True, main=True),
        Argument("register_dat", "--reg", "file"),
        Argument("fsl_matrix", "--fslmat", "text", out=True),
        Argument("t1", "--t1", "flag"),
        Argument("t2", "--t2", "flag"),
        Argument("abs", "--abs", "flag"),
        Argument("init_reg", "--init-reg", "transform"),
        Argument("s_from_reg", "--s-from-reg", "file"),
        Argument("init_coreg", "--init-coreg", "flag"),
        Argument("init_header", "--init-header", "flag"),
        Argument("init_rr", "--init-rr", "flag"),
        Argument("init_best", "--init-best", "flag", off="--no-init-best"),
        Argument("init_best_header", "--init-best-header", "flag"),
        Argument("init_best_rr", "--init-best-rr", "flag"),
        Argument("init_best_coreg", "--init-best-coreg", "flag"),
        Argument("init_reg_out", "--init-reg-out", "file"),
        Argument("intermediate", "--int", "volume"),
        Argument("coreg_dof", "--coreg-dof", "int"),
        Argument("coreg_ref_mask", "--coreg-ref-mask", "flag", off="--no-coreg-ref-mask"),
        Argument("fsvol", "--fsvol", "str"),
        Argument("dof6", "--6", "flag"),
        Argument("dof9", "--9", "flag"),
        Argument("dof12", "--12", "flag"),
        Argument("frame", "--frame", "int"),
        Argument("mid_frame", "--mid-frame", "flag"),
        Argument("template_out", "--template-out", "volume", out=True),
        Argument("fwhm", "--fwhm", "float"),
        Argument("gm_proj_frac", "--gm-proj-frac", "float"),
        Argument("gm_proj_abs", "--gm-proj-abs", "float"),
        Argument("wm_proj_abs", "--wm-proj-abs", "float"),
        Argument("proj_abs", "--proj-abs", "float"),
        Argument("surf", "--surf", "str"),
        Argument("lh_only", "--lh-only", "flag"),
        Argument("rh_only", "--rh-only", "flag"),
        Argument("label", "--label", "label"),
        Argument("mask", "--mask", "file file"),
        Argument("epi_mask", "--epi-mask", "flag", off="--no-epi-mask"),
        Argument("no_cortex_label", "--no-cortex-label", "flag"),
        Argument("voxel_shift_map", "--vsm", "volume"),
        Argument("vsm_pedir", "--vsm-pedir", "int"),
        Argument("vsm_reg", "--vsm-reg", "file"),
        Argument("vsm_mul", "--vsm-mul", "float"),
        Argument(
            "include_zero_voxels", "--include-zero-voxels", "flag", off="--no-include-zero-voxels"
        ),
        Argument("target_volume", "--target-volume", "volume"),
        Argument("nearest", "--nearest", "flag"),
        Argument("trilinear", "--trilinear", "flag"),
        Argument("slope1", "--slope1", "float"),
        Argument("slope2", "--slope2", "float"),
        Argument("offset2", "--offset2", "float"),
        Argument("brute1max", "--brute1max", "float"),
        Argument("brute1delta", "--brute1delta", "float"),
        Argument("subsamp1", "--subsamp1", "int"),
        Argument("no_brute2", "--no-brute2", "flag"),
        Argument("no_pass1", "--no-pass1", "flag"),
        Argument("nsub", "--nsub", "int"),
        Argument("nmax", "--nmax", "int"),
        Argument("tol", "--tol", "float"),
        Argument("tol1d", "--tol1d", "float"),
        Argument("rand_init", "--rand-init", "float"),
        Argument("no_save_cur_reg", "--no-save-cur-reg", "flag"),
        Argument("initcost", "--initcost", "text", out=True),
        Argument("rms", "--rms", "text", out=True),
        Argument("rms0", "--rms0", "text", out=True),
        Argument("init_surf_cost", "--init-surf-cost", "str"),
        Argument("init_surf_cost_only", "--init-surf-cost-only", "flag"),
        Argument("surf_cost", "--surf-cost", "str"),
        Argument("surf_con", "--surf-con", "str"),
        Argument("resampled", "--o", "volume", out=True),
        Argument("cost_fail", "--cost-fail", "float"),
        Argument("tmp", "--tmp", "folder"),
        Argument("keep_temporary", "--no-cleanup", "flag"),
        Argument("nolog", "--nolog", "flag"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class BbregisterResult(ProgramResult):
    """What :func:`bbregister` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The registration.
    fsl_matrix
        The registration as FSL's matrix.
    template_out
        That frame.
    initcost
        The cost of the registration it started with, as text.
    rms
        How far the registration moves the surface from its start, in mm, as text.
    rms0
        The same distance as the second pass measures it, from its own start, as text.
    resampled
        The moving volume on the subject's grid.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: LinearTransform | Path
    fsl_matrix: str | Path | None
    template_out: Image | Path | None
    initcost: str | Path | None
    rms: str | Path | None
    rms0: str | Path | None
    resampled: Image | Path | None


def bbregister(
    moving: VolumeLike,
    subject: str | None = None,
    output: PathLike | None = None,
    *,
    register_dat: PathLike | None = None,
    fsl_matrix: PathLike | bool = False,
    t1: bool = False,
    t2: bool = False,
    abs: bool = False,
    init_reg: TransformLike | None = None,
    s_from_reg: PathLike | None = None,
    init_coreg: bool = False,
    init_header: bool = False,
    init_rr: bool = False,
    init_best: bool | None = None,
    init_best_header: bool = False,
    init_best_rr: bool = False,
    init_best_coreg: bool = False,
    init_reg_out: PathLike | None = None,
    intermediate: VolumeLike | None = None,
    coreg_dof: int | None = None,
    coreg_ref_mask: bool | None = None,
    fsvol: str | None = None,
    dof6: bool = False,
    dof9: bool = False,
    dof12: bool = False,
    frame: int | None = None,
    mid_frame: bool = False,
    template_out: PathLike | bool = False,
    fwhm: float | None = None,
    gm_proj_frac: float | None = None,
    gm_proj_abs: float | None = None,
    wm_proj_abs: float | None = None,
    proj_abs: float | None = None,
    surf: str | None = None,
    lh_only: bool = False,
    rh_only: bool = False,
    label: LabelLike | None = None,
    mask: tuple[PathLike, PathLike] | None = None,
    epi_mask: bool | None = None,
    no_cortex_label: bool = False,
    voxel_shift_map: VolumeLike | None = None,
    vsm_pedir: int | None = None,
    vsm_reg: PathLike | None = None,
    vsm_mul: float | None = None,
    include_zero_voxels: bool | None = None,
    target_volume: VolumeLike | None = None,
    nearest: bool = False,
    trilinear: bool = False,
    slope1: float | None = None,
    slope2: float | None = None,
    offset2: float | None = None,
    brute1max: float | None = None,
    brute1delta: float | None = None,
    subsamp1: int | None = None,
    no_brute2: bool = False,
    no_pass1: bool = False,
    nsub: int | None = None,
    nmax: int | None = None,
    tol: float | None = None,
    tol1d: float | None = None,
    rand_init: float | None = None,
    no_save_cur_reg: bool = False,
    initcost: PathLike | bool = False,
    rms: PathLike | bool = False,
    rms0: PathLike | bool = False,
    init_surf_cost: str | None = None,
    init_surf_cost_only: bool = False,
    surf_cost: str | None = None,
    surf_con: str | None = None,
    resampled: PathLike | bool = False,
    cost_fail: float | None = None,
    tmp: PathLike | None = None,
    keep_temporary: bool = False,
    nolog: bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> BbregisterResult:
    """FreeSurfer's ``bbregister``: registers a volume of a subject, such as a functional one, to the
    subject's anatomy by the boundary between white and gray matter.

    A rigid transform (or one of up to 12 parameters) is searched for that makes the volume's
    intensities differ most, and in the right direction, across the subject's white surface:
    brighter inside on a T1-weighted image, brighter outside on a T2-weighted or functional one. It
    starts from a registration given to it, or one it makes first (``mri_coreg``'s without a
    choice), and runs two passes of ``mri_segreg``. The contrast must be said: ``t1`` or ``t2``.

    fMRIPrep registers every functional series with it, sMRIPrep a T2-weighted image.

    Parameters
    ----------
    moving
        ``--mov``. The volume that is registered.
    subject
        ``--s``. The subject, by the name of its folder; the registration given as ``init_reg``
        names one too.
    output
        ``--lta``. The registration. Without a name it comes back in memory.
    register_dat
        ``--reg``. The registration as ``register.dat`` too; the command writes one beside
        ``output`` in any case.
    fsl_matrix
        ``--fslmat``. The registration as FSL's matrix. ``True``: in memory.
    t1
        ``--t1``. The white matter is brighter than the cortex.
    t2
        ``--t2``. The cortex is brighter than the white matter.
    abs
        ``--abs``. The cortex is brighter; the second pass takes the size of the difference alone.
    init_reg
        ``--init-reg``. The registration it starts from.
    s_from_reg
        ``--s-from-reg``. Takes the subject from this registration.
    init_coreg
        ``--init-coreg``. Starts with ``mri_coreg`` (it does when nothing is said).
    init_header
        ``--init-header``. Starts with the scanner coordinates of the two.
    init_rr
        ``--init-rr``. Starts with ``mri_robust_register``.
    init_best
        ``--init-best``, ``--no-init-best``. Tries the ways to start and goes on with the best.
    init_best_header
        ``--init-best-header``. One of the ways ``init_best`` tries: the scanner coordinates.
    init_best_rr
        ``--init-best-rr``. The same: ``mri_robust_register``.
    init_best_coreg
        ``--init-best-coreg``. The same: ``mri_coreg``.
    init_reg_out
        ``--init-reg-out``. A copy of the registration it started with.
    intermediate
        ``--int``. A volume between the two, registered first: of the same place as the moving one,
        with more of the head.
    coreg_dof
        ``--coreg-dof``. The parameters of the first registration by ``mri_coreg`` (6).
    coreg_ref_mask
        ``--coreg-ref-mask``, ``--no-coreg-ref-mask``. That registration looks at the brain alone
        (it does where the subject has ``aparc+aseg.mgz``).
    fsvol
        ``--fsvol``. The subject's volume that ``init_rr`` registers to (``brainmask``).
    dof6
        ``--6``. Six parameters, a rigid transform (it is).
    dof9
        ``--9``. Nine parameters: with three scales.
    dof12
        ``--12``. Twelve parameters: with three shears too.
    frame
        ``--frame``. The frame of the moving volume that is registered (0).
    mid_frame
        ``--mid-frame``. The frame in the middle.
    template_out
        ``--template-out``. That frame. ``True``: in memory.
    fwhm
        ``--fwhm``. That frame is smoothed first, by so many mm (the program ``mri_fwhm`` must be
        found).
    gm_proj_frac
        ``--gm-proj-frac``. Reads the gray matter at this part of the thickness outside the white
        surface (0.5).
    gm_proj_abs
        ``--gm-proj-abs``. Reads it at this distance in mm instead.
    wm_proj_abs
        ``--wm-proj-abs``. Reads the white matter so many mm inside (2).
    proj_abs
        ``--proj-abs``. The same distance for both.
    surf
        ``--surf``. The name of the surface (``white``).
    lh_only
        ``--lh-only``. The left hemisphere alone.
    rh_only
        ``--rh-only``. The right hemisphere alone.
    label
        ``--label``. Only the vertices of this label.
    mask
        ``--mask``. The left and the right hemisphere's masks: the vertices that count.
    epi_mask
        ``--epi-mask``, ``--no-epi-mask``. Leaves out the regions where a functional image loses its
        signal.
    no_cortex_label
        ``--no-cortex-label``. The vertices outside the cortex count too.
    voxel_shift_map
        ``--vsm``. A voxel-shift map: the volume's distortion is corrected while it is read.
    vsm_pedir
        ``--vsm-pedir``. The axis of that map: 1, 2 (it is) or 3, negative for the other direction.
    vsm_reg
        ``--vsm-reg``. The registration of that map to the volume.
    vsm_mul
        ``--vsm-mul``. The map times this number.
    include_zero_voxels
        ``--include-zero-voxels``, ``--no-include-zero-voxels``. Voxels of 0 count too.
    target_volume
        ``--target-volume``. The volume the registration is to, instead of the subject's own.
    nearest
        ``--nearest``. The nearest voxel's value.
    trilinear
        ``--trilinear``. Between the voxels (it is).
    slope1
        ``--slope1``. How sharply the first pass takes the difference (0.5).
    slope2
        ``--slope2``. The same for the second pass (0.5).
    offset2
        ``--offset2``. The difference, in percent, that costs nothing in the second pass (0).
    brute1max
        ``--brute1max``. The first pass tries shifts and rotations up to this, in mm and degrees
        (4).
    brute1delta
        ``--brute1delta``. In steps of this (4).
    subsamp1
        ``--subsamp1``. The first pass reads one vertex of so many (100).
    no_brute2
        ``--no-brute2``. The second pass tries nothing around its start.
    no_pass1
        ``--no-pass1``. No first pass.
    nsub
        ``--nsub``. The second pass reads one vertex of so many (1).
    nmax
        ``--nmax``. The second pass's rounds at most (36).
    tol
        ``--tol``. The second pass ends when the cost changes by less than this part of it (1e-8).
    tol1d
        ``--tol1d``. The same for the search along one line (0.001).
    rand_init
        ``--rand-init``. Starts from a random shift and rotation up to this.
    no_save_cur_reg
        ``--no-save-cur-reg``. The second pass does not keep its registration on the way.
    initcost
        ``--initcost``. The cost of the registration it started with, as text. ``True``: in memory.
    rms
        ``--rms``. How far the registration moves the surface from its start, in mm, as text.
        ``True``: in memory.
    rms0
        ``--rms0``. The same distance as the second pass measures it, from its own start, as text.
        ``True``: in memory.
    init_surf_cost
        ``--init-surf-cost``. The name's beginning of files that hold each vertex's cost at the
        start.
    init_surf_cost_only
        ``--init-surf-cost-only``. Ends after those.
    surf_cost
        ``--surf-cost``. The name's beginning of files that hold each vertex's cost at the end.
    surf_con
        ``--surf-con``. The same for each vertex's contrast.
    resampled
        ``--o``. The moving volume on the subject's grid. ``True``: in memory.
    cost_fail
        ``--cost-fail``. Ends as a failure when the final cost is above this.
    tmp
        ``--tmp``. The folder for what it writes on the way, which it keeps.
    keep_temporary
        ``--no-cleanup``. Keeps that folder.
    nolog
        ``--nolog``. No log beside the registration.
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
    BbregisterResult
        The transform from the volume to the subject's anatomy (``output``); its cost is in ``log``,
        in the line ``MinCost:``. A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, BbregisterResult, locals())
