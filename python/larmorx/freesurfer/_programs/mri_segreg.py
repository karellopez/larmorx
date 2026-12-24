# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_segreg.toml: edit that.
"""``lx.freesurfer.mri_segreg``: FreeSurfer 8.2.0's ``mri_segreg``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import (
    Argument,
    LabelLike,
    OverlayLike,
    PathLike,
    Program,
    ProgramResult,
    TransformLike,
    VolumeLike,
)
from larmorx.freesurfer.transforms import LinearTransform
from larmorx.image import Image

__all__ = ["MriSegregResult", "mri_segreg"]

PROGRAM = Program(
    "mri_segreg",
    (
        Argument("moving", "--mov", "volume", main=True),
        Argument("output", "--out-reg", "transform", out=True, main=True),
        Argument("init_reg", "--init-reg", "transform"),
        Argument("regheader", "--regheader", "str"),
        Argument("subject", "--s", "str"),
        Argument("contrast_t1", "--T1", "flag"),
        Argument("contrast_t2", "--T2", "flag"),
        Argument("dof", "--dof", "int"),
        Argument("surf", "--surf", "str"),
        Argument("lh_only", "--lh-only", "flag"),
        Argument("rh_only", "--rh-only", "flag"),
        Argument("label", "--label", "label"),
        Argument("no_cortex_label", "--no-cortex-label", "flag"),
        Argument("mask", "--mask", "flag", off="--no-mask"),
        Argument("lh_mask", "--lh-mask", "overlay"),
        Argument("rh_mask", "--rh-mask", "overlay"),
        Argument("gm_proj_frac", "--gm-proj-frac", "float"),
        Argument("gm_proj_abs", "--gm-proj-abs", "float"),
        Argument("wm_proj_frac", "--wm-proj-frac", "float"),
        Argument("wm_proj_abs", "--wm-proj-abs", "float"),
        Argument("interp", "--interp", "str"),
        Argument(
            "exclude_zero_voxels", "--exclude-zero-voxels", "flag", off="--include-zero-voxels"
        ),
        Argument("frame", "--frame", "int"),
        Argument("mid_frame", "--mid-frame", "flag"),
        Argument("abs", "--abs", "flag", off="--no-abs"),
        Argument("fwhm", "--fwhm", "float"),
        Argument("vsm", "--vsm", "volume"),
        Argument("vsm_pedir", "--vsm-pedir", "int"),
        Argument("vsm_scale", "--vsm-scale", "float"),
        Argument("vsm_reg", "--vsm-reg", "transform"),
        Argument("target_volume", "--target-volume", "volume"),
        Argument("rot", "--rot", "float float float"),
        Argument("trans", "--trans", "float float float"),
        Argument("scale", "--scale", "float float float"),
        Argument("shear", "--shear", "float float float"),
        Argument("rot_rand", "--rot-rand", "float"),
        Argument("trans_rand", "--trans-rand", "float"),
        Argument("noise", "--noise", "float"),
        Argument("seed", "--seed", "int"),
        Argument("brute", "--brute", "float float float"),
        Argument("brute_trans", "--brute_trans", "float float float"),
        Argument("subsamp_brute", "--subsamp-brute", "int"),
        Argument("preopt", "--1dpreopt", "float float float"),
        Argument("preopt_dim", "--preopt-dim", "int"),
        Argument("preopt_only", "--preopt-only", "flag"),
        Argument("nsub", "--nsub", "int"),
        Argument("nmax", "--nmax", "int"),
        Argument("tol", "--tol", "float"),
        Argument("tol1d", "--tol1d", "float"),
        Argument("slope", "--slope", "float"),
        Argument("offset", "--c0", "float"),
        Argument("gm_gt_wm", "--gm-gt-wm", "float"),
        Argument("wm_gt_gm", "--wm-gt-gm", "float"),
        Argument("penalty_abs", "--penalty-abs", "flag"),
        Argument("ignore_neg", "--ignore-neg", "flag"),
        Argument("targ_con", "--targ-con", "overlay overlay"),
        Argument("resampled", "--o", "volume", out=True),
        Argument("summary", "--sum", "text", out=True),
        Argument("cur_reg", "--cur-reg", "transform", out=True),
        Argument("mincost", "--mincost", "text", out=True),
        Argument("initcost", "--initcost", "text", out=True),
        Argument("param", "--param", "text", out=True),
        Argument("rms", "--rms", "text", out=True),
        Argument("relcost", "--relcost", "text", out=True),
        Argument("cost_eval", "--cost-eval", "text", out=True),
        Argument("preopt_file", "--preopt-file", "text", out=True),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriSegregResult(ProgramResult):
    """What :func:`mri_segreg` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The registration.
    resampled
        The volume on the anatomical volume's grid.
    summary
        What was done and found; beside the registration's file without a name.
    cur_reg
        The best registration so far, while it runs.
    mincost
        The least cost, and the mean intensities and the contrast there.
    initcost
        The same at the start.
    param
        The parameters found.
    rms
        How far the vertices moved (mm).
    relcost
        The cost at the end by the costs around it.
    cost_eval
        The cost at every step of the search.
    preopt_file
        The costs of the first search.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: LinearTransform | Path
    resampled: Image | Path | None
    summary: str | Path | None
    cur_reg: LinearTransform | Path | None
    mincost: str | Path | None
    initcost: str | Path | None
    param: str | Path | None
    rms: str | Path | None
    relcost: str | Path | None
    cost_eval: str | Path | None
    preopt_file: str | Path | None


def mri_segreg(
    moving: VolumeLike,
    output: PathLike | None = None,
    *,
    init_reg: TransformLike | None = None,
    regheader: str | None = None,
    subject: str | None = None,
    contrast_t1: bool = False,
    contrast_t2: bool = False,
    dof: int | None = None,
    surf: str | None = None,
    lh_only: bool = False,
    rh_only: bool = False,
    label: LabelLike | None = None,
    no_cortex_label: bool = False,
    mask: bool | None = None,
    lh_mask: OverlayLike | None = None,
    rh_mask: OverlayLike | None = None,
    gm_proj_frac: float | None = None,
    gm_proj_abs: float | None = None,
    wm_proj_frac: float | None = None,
    wm_proj_abs: float | None = None,
    interp: str | None = None,
    exclude_zero_voxels: bool | None = None,
    frame: int | None = None,
    mid_frame: bool = False,
    abs: bool | None = None,
    fwhm: float | None = None,
    vsm: VolumeLike | None = None,
    vsm_pedir: int | None = None,
    vsm_scale: float | None = None,
    vsm_reg: TransformLike | None = None,
    target_volume: VolumeLike | None = None,
    rot: tuple[float, float, float] | None = None,
    trans: tuple[float, float, float] | None = None,
    scale: tuple[float, float, float] | None = None,
    shear: tuple[float, float, float] | None = None,
    rot_rand: float | None = None,
    trans_rand: float | None = None,
    noise: float | None = None,
    seed: int | None = None,
    brute: tuple[float, float, float] | None = None,
    brute_trans: tuple[float, float, float] | None = None,
    subsamp_brute: int | None = None,
    preopt: tuple[float, float, float] | None = None,
    preopt_dim: int | None = None,
    preopt_only: bool = False,
    nsub: int | None = None,
    nmax: int | None = None,
    tol: float | None = None,
    tol1d: float | None = None,
    slope: float | None = None,
    offset: float | None = None,
    gm_gt_wm: float | None = None,
    wm_gt_gm: float | None = None,
    penalty_abs: bool = False,
    ignore_neg: bool = False,
    targ_con: tuple[OverlayLike, OverlayLike] | None = None,
    resampled: PathLike | bool = False,
    summary: PathLike | bool = False,
    cur_reg: PathLike | bool = False,
    mincost: PathLike | bool = False,
    initcost: PathLike | bool = False,
    param: PathLike | bool = False,
    rms: PathLike | bool = False,
    relcost: PathLike | bool = False,
    cost_eval: PathLike | bool = False,
    preopt_file: PathLike | bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriSegregResult:
    """FreeSurfer's ``mri_segreg``: registers a volume to a subject by its white surface: along it the
    image must change from white to gray matter.

    The step of ``bbregister`` that does its work: it begins from a registration that is already
    close, and finds the shift and turn at which the image is brightest on one side of the surface
    and darker on the other, vertex by vertex. ``bbregister`` finds the start itself, and is what
    fMRIPrep runs.

    Parameters
    ----------
    moving
        ``--mov``. The volume.
    output
        ``--out-reg``. The registration. Without a name it comes back in memory.
    init_reg
        ``--init-reg``. The registration it begins from, a file that names the subject
        (``register.dat``, ``.lta``).
    regheader
        ``--regheader``. Begins from the scanner coordinates of the volume and of this subject
        instead.
    subject
        ``--s``. The subject, instead of the one ``init_reg`` names.
    contrast_t1
        ``--T1``. White matter is brighter than gray matter, as in a T1-weighted image.
    contrast_t2
        ``--T2``. White matter is darker, as in a T2-weighted or a BOLD image (it is).
    dof
        ``--dof``. What may change: 6 (shift and turn), 9 (sizes too), 12 (angles too), 3 (the shift
        alone).
    surf
        ``--surf``. The surface, by its name in the subject's folder (``white``).
    lh_only
        ``--lh-only``. The left hemisphere alone.
    rh_only
        ``--rh-only``. The right hemisphere alone.
    label
        ``--label``. Only the vertices of this label count.
    no_cortex_label
        ``--no-cortex-label``. The vertices outside the cortex count too.
    mask
        ``--mask``, ``--no-mask``. Leaves the regions out where the image is distorted most.
    lh_mask
        ``--lh-mask``. Leaves the left hemisphere's vertices out where this is 0.
    rh_mask
        ``--rh-mask``. Leaves the right hemisphere's vertices out where this is 0.
    gm_proj_frac
        ``--gm-proj-frac``. Where the gray matter is read: a part of the cortex's thickness outwards
        (0.5).
    gm_proj_abs
        ``--gm-proj-abs``. Or so many mm outwards.
    wm_proj_frac
        ``--wm-proj-frac``. Where the white matter is read: a part of the thickness inwards.
    wm_proj_abs
        ``--wm-proj-abs``. Or so many mm inwards (2).
    interp
        ``--interp``. How the volume is read between its voxels: ``trilinear``, ``nearest``,
        ``cubic`` or ``sinc``.
    exclude_zero_voxels
        ``--exclude-zero-voxels``, ``--include-zero-voxels``. Vertices where the volume is 0, or
        ends, do not count (they do not).
    frame
        ``--frame``. The frame of a volume of several (0).
    mid_frame
        ``--mid-frame``. The frame in the middle.
    abs
        ``--abs``, ``--no-abs``. The volume's values without their sign.
    fwhm
        ``--fwhm``. Smooths the volume first (mm).
    vsm
        ``--vsm``. A map of the shifts that a distorted image needs, in voxels.
    vsm_pedir
        ``--vsm-pedir``. Their axis: 1, 2 or 3, or below 0 for the other direction.
    vsm_scale
        ``--vsm-scale``. Multiplies them.
    vsm_reg
        ``--vsm-reg``. The registration of the map to the volume.
    target_volume
        ``--target-volume``. The anatomical volume, instead of the subject's ``orig.mgz``.
    rot
        ``--rot``. Turns the start by three angles first (degrees).
    trans
        ``--trans``. Moves it first (mm).
    scale
        ``--scale``. Changes its sizes first.
    shear
        ``--shear``. Changes its angles first.
    rot_rand
        ``--rot-rand``. Turns it by chance, up to so many degrees.
    trans_rand
        ``--trans-rand``. Moves it by chance, up to so many mm.
    noise
        ``--noise``. Adds noise of this standard deviation to the volume.
    seed
        ``--seed``. The seed of these random numbers.
    brute
        ``--brute``. Tries every shift and turn in a grid first: from, to and step (mm and degrees).
    brute_trans
        ``--brute_trans``. Another grid for the shifts.
    subsamp_brute
        ``--subsamp-brute``. Every so many vertices count in that search (100).
    preopt
        ``--1dpreopt``. Tries one of the parameters alone first: from, to and step.
    preopt_dim
        ``--preopt-dim``. Which one, from 0 to 5 (2).
    preopt_only
        ``--preopt-only``. Ends after that search.
    nsub
        ``--nsub``. Every so many vertices count (1).
    nmax
        ``--nmax``. The most rounds of the search (36).
    tol
        ``--tol``. How small a gain ends it (1e-8).
    tol1d
        ``--tol1d``. The same along one direction (1e-8).
    slope
        ``--slope``. How fast the cost of a vertex rises with a wrong contrast (0.5).
    offset
        ``--c0``. The contrast at which it rises, in percent (0).
    gm_gt_wm
        ``--gm-gt-wm``. Gray matter is brighter, and this slope.
    wm_gt_gm
        ``--wm-gt-gm``. White matter is brighter, and this slope.
    penalty_abs
        ``--penalty-abs``. Another cost: the contrast's size, whatever its sign.
    ignore_neg
        ``--ignore-neg``. Another: vertices with the wrong sign do not count.
    targ_con
        ``--targ-con``. The contrast each vertex should have, left and right.
    resampled
        ``--o``. The volume on the anatomical volume's grid. ``True``: in memory.
    summary
        ``--sum``. What was done and found; beside the registration's file without a name. ``True``:
        in memory.
    cur_reg
        ``--cur-reg``. The best registration so far, while it runs. ``True``: in memory.
    mincost
        ``--mincost``. The least cost, and the mean intensities and the contrast there. ``True``: in
        memory.
    initcost
        ``--initcost``. The same at the start. ``True``: in memory.
    param
        ``--param``. The parameters found. ``True``: in memory.
    rms
        ``--rms``. How far the vertices moved (mm). ``True``: in memory.
    relcost
        ``--relcost``. The cost at the end by the costs around it. ``True``: in memory.
    cost_eval
        ``--cost-eval``. The cost at every step of the search. ``True``: in memory.
    preopt_file
        ``--preopt-file``. The costs of the first search. ``True``: in memory.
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
    MriSegregResult
        The registration (``output``), and the measures asked for. A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriSegregResult, locals())
