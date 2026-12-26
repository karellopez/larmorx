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
        Argument("summary", "--sum", "text", out=True),
        Argument("cur_reg", "--cur-reg", "file"),
        Argument("target_volume", "--target-volume", "volume"),
        Argument("resampled", "--o", "volume", out=True),
        Argument("rotate", "--rot", "float float float"),
        Argument("translate", "--trans", "float float float"),
        Argument("scale", "--scale", "float float float"),
        Argument("shear", "--shear", "float float float"),
        Argument("rot_rand", "--rot-rand", "float"),
        Argument("trans_rand", "--trans-rand", "float"),
        Argument("noise", "--noise", "float"),
        Argument("seed", "--seed", "int"),
        Argument("frame", "--frame", "int"),
        Argument("mid_frame", "--mid-frame", "flag"),
        Argument("abs", "--abs", "flag", off="--no-abs"),
        Argument("fwhm", "--fwhm", "float"),
        Argument("surf", "--surf", "str"),
        Argument("lh_only", "--lh-only", "flag"),
        Argument("rh_only", "--rh-only", "flag"),
        Argument("gm_proj_frac", "--gm-proj-frac", "float"),
        Argument("gm_proj_abs", "--gm-proj-abs", "float"),
        Argument("wm_proj_frac", "--wm-proj-frac", "float"),
        Argument("wm_proj_abs", "--wm-proj-abs", "float"),
        Argument("no_cortex_label", "--no-cortex-label", "flag"),
        Argument("mask", "--mask", "flag", off="--no-mask"),
        Argument("lh_mask", "--lh-mask", "overlay"),
        Argument("rh_mask", "--rh-mask", "overlay"),
        Argument("label", "--label", "label"),
        Argument("interp", "--interp", "str"),
        Argument(
            "include_zero_voxels", "--include-zero-voxels", "flag", off="--exclude-zero-voxels"
        ),
        Argument("voxel_shift_map", "--vsm", "volume"),
        Argument("vsm_pedir", "--vsm-pedir", "int"),
        Argument("vsm_scale", "--vsm-scale", "float"),
        Argument("vsm_reg", "--vsm-reg", "file"),
        Argument("t1", "--T1", "flag"),
        Argument("t2", "--T2", "flag"),
        Argument("wm_gt_gm", "--wm-gt-gm", "float"),
        Argument("gm_gt_wm", "--gm-gt-wm", "float"),
        Argument("slope", "--slope", "float"),
        Argument("offset", "--c0", "float"),
        Argument("penalty_abs", "--penalty-abs", "flag"),
        Argument("ignore_neg", "--ignore-neg", "flag"),
        Argument("target_contrasts", "--targ-con", "overlay overlay"),
        Argument("dof", "--dof", "int"),
        Argument("nsub", "--nsub", "int"),
        Argument("nmax", "--nmax", "int"),
        Argument("tol", "--tol", "float"),
        Argument("tol1d", "--tol1d", "float"),
        Argument("search_one", "--1dpreopt", "float float float"),
        Argument("search_one_of", "--preopt-dim", "int"),
        Argument("brute", "--brute", "float float float"),
        Argument("brute_trans", "--brute_trans", "float float float"),
        Argument("subsamp_brute", "--subsamp-brute", "int"),
        Argument("search_costs", "--preopt-file", "text", out=True),
        Argument("search_only", "--preopt-only", "flag"),
        Argument("mincost", "--mincost", "text", out=True),
        Argument("initcost", "--initcost", "text", out=True),
        Argument("parameters", "--param", "text", out=True),
        Argument("rms", "--rms", "text", out=True),
        Argument("relcost", "--relcost", "text", out=True),
        Argument("evaluations", "--cost-eval", "text", out=True),
        Argument("surf_cost", "--surf-cost", "str"),
        Argument("surf_con", "--surf-con", "str"),
        Argument("init_surf_cost", "--init-surf-cost", "str"),
        Argument("init_surf_cost_only", "--init-surf-cost-only", "flag"),
        Argument("surf_cost_diff", "--surf-cost-diff", "str"),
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
    summary
        The summary, which the command writes beside the registration (``<registration>.sum``).
    resampled
        The moving volume on the grid of the subject's.
    search_costs
        The costs of these searches.
    mincost
        The final cost and the three mean values, as text.
    initcost
        The same at the start.
    parameters
        The parameters found, as text.
    rms
        How far the registration moved the surface, in mm, with the costs and parameters, as text.
    relcost
        The cost at the start over the mean cost around it; it ends there.
    evaluations
        Every evaluation of the cost, a line each.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: LinearTransform | Path
    summary: str | Path | None
    resampled: Image | Path | None
    search_costs: str | Path | None
    mincost: str | Path | None
    initcost: str | Path | None
    parameters: str | Path | None
    rms: str | Path | None
    relcost: str | Path | None
    evaluations: str | Path | None


def mri_segreg(
    moving: VolumeLike,
    output: PathLike | None = None,
    *,
    init_reg: TransformLike | None = None,
    regheader: str | None = None,
    subject: str | None = None,
    summary: PathLike | bool = False,
    cur_reg: PathLike | None = None,
    target_volume: VolumeLike | None = None,
    resampled: PathLike | bool = False,
    rotate: tuple[float, float, float] | None = None,
    translate: tuple[float, float, float] | None = None,
    scale: tuple[float, float, float] | None = None,
    shear: tuple[float, float, float] | None = None,
    rot_rand: float | None = None,
    trans_rand: float | None = None,
    noise: float | None = None,
    seed: int | None = None,
    frame: int | None = None,
    mid_frame: bool = False,
    abs: bool | None = None,
    fwhm: float | None = None,
    surf: str | None = None,
    lh_only: bool = False,
    rh_only: bool = False,
    gm_proj_frac: float | None = None,
    gm_proj_abs: float | None = None,
    wm_proj_frac: float | None = None,
    wm_proj_abs: float | None = None,
    no_cortex_label: bool = False,
    mask: bool | None = None,
    lh_mask: OverlayLike | None = None,
    rh_mask: OverlayLike | None = None,
    label: LabelLike | None = None,
    interp: str | None = None,
    include_zero_voxels: bool | None = None,
    voxel_shift_map: VolumeLike | None = None,
    vsm_pedir: int | None = None,
    vsm_scale: float | None = None,
    vsm_reg: PathLike | None = None,
    t1: bool = False,
    t2: bool = False,
    wm_gt_gm: float | None = None,
    gm_gt_wm: float | None = None,
    slope: float | None = None,
    offset: float | None = None,
    penalty_abs: bool = False,
    ignore_neg: bool = False,
    target_contrasts: tuple[OverlayLike, OverlayLike] | None = None,
    dof: int | None = None,
    nsub: int | None = None,
    nmax: int | None = None,
    tol: float | None = None,
    tol1d: float | None = None,
    search_one: tuple[float, float, float] | None = None,
    search_one_of: int | None = None,
    brute: tuple[float, float, float] | None = None,
    brute_trans: tuple[float, float, float] | None = None,
    subsamp_brute: int | None = None,
    search_costs: PathLike | bool = False,
    search_only: bool = False,
    mincost: PathLike | bool = False,
    initcost: PathLike | bool = False,
    parameters: PathLike | bool = False,
    rms: PathLike | bool = False,
    relcost: PathLike | bool = False,
    evaluations: PathLike | bool = False,
    surf_cost: str | None = None,
    surf_con: str | None = None,
    init_surf_cost: str | None = None,
    init_surf_cost_only: bool = False,
    surf_cost_diff: str | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriSegregResult:
    """FreeSurfer's ``mri_segreg``: moves a volume of a subject, such as a functional one, until its
    intensities differ most evenly across the border of the subject's white matter.

    At each vertex of the white surfaces it reads the volume a little inside the white matter and a
    little out in the cortex. The contrast between the two, in percent, costs little when it has the
    expected sign and is strong; the mean cost of all vertices is made as small as it gets by
    Powell's method, from a registration near the right one (Greve and Fischl, NeuroImage 2009). A
    search over shifts and turns can come before.

    ``bbregister`` runs it twice, first coarsely with a hundredth of the vertices, then with all;
    fMRIPrep reaches it through ``bbregister`` for every functional series, sMRIPrep for a
    T2-weighted image.

    Parameters
    ----------
    moving
        ``--mov``. The volume that is registered.
    output
        ``--out-reg``. The registration. Without a name it comes back in memory.
    init_reg
        ``--init-reg``. The registration it starts from; it names the subject.
    regheader
        ``--regheader``. Starts from the scanner coordinates of the two instead; the subject, by the
        name of its folder.
    subject
        ``--s``. The subject, where the registration given does not name the right one.
    summary
        ``--sum``. The summary, which the command writes beside the registration
        (``<registration>.sum``). ``True``: in memory.
    cur_reg
        ``--cur-reg``. The best registration so far, written each time there is a better one.
    target_volume
        ``--target-volume``. The volume the registration is to, instead of the subject's
        ``mri/orig.mgz``.
    resampled
        ``--o``. The moving volume on the grid of the subject's. ``True``: in memory.
    rotate
        ``--rot``. Turns the start by so many degrees about x, y and z.
    translate
        ``--trans``. Shifts the start by so many mm.
    scale
        ``--scale``. Scales the start.
    shear
        ``--shear``. Shears the start (xy, xz, yz).
    rot_rand
        ``--rot-rand``. Turns the start at random, by up to so many degrees about each axis.
    trans_rand
        ``--trans-rand``. Shifts the start at random, by up to so many mm along each axis.
    noise
        ``--noise``. Adds Gaussian noise of this standard deviation to the volume.
    seed
        ``--seed``. The seed of the random numbers.
    frame
        ``--frame``. The frame of the moving volume that is registered (0).
    mid_frame
        ``--mid-frame``. The frame in the middle.
    abs
        ``--abs``, ``--no-abs``. The absolute values of the volume.
    fwhm
        ``--fwhm``. Smooths the volume first, by so many mm.
    surf
        ``--surf``. The name of the surface (``white``).
    lh_only
        ``--lh-only``. The left hemisphere alone.
    rh_only
        ``--rh-only``. The right hemisphere alone.
    gm_proj_frac
        ``--gm-proj-frac``. Reads the gray matter at this part of the thickness outside the surface
        (0.5).
    gm_proj_abs
        ``--gm-proj-abs``. Reads it at this distance in mm instead.
    wm_proj_frac
        ``--wm-proj-frac``. Reads the white matter at this part of the thickness inside the surface.
    wm_proj_abs
        ``--wm-proj-abs``. Reads it so many mm inside (2).
    no_cortex_label
        ``--no-cortex-label``. The vertices outside the cortex count too.
    mask
        ``--mask``, ``--no-mask``. Leaves out the regions where a functional image is distorted, by
        the subject's parcellation.
    lh_mask
        ``--lh-mask``. The left hemisphere's mask: the vertices that count, 0.5 or more.
    rh_mask
        ``--rh-mask``. The right hemisphere's.
    label
        ``--label``. Only the vertices of this label, in both hemispheres.
    interp
        ``--interp``. How the volume is read: ``trilinear`` (it is), ``nearest``, ``cubic`` or
        ``sinc``.
    include_zero_voxels
        ``--include-zero-voxels``, ``--exclude-zero-voxels``. Vertices where the volume is exactly 0
        count too.
    voxel_shift_map
        ``--vsm``. A voxel-shift map: the volume's distortion is corrected while it is read.
    vsm_pedir
        ``--vsm-pedir``. The axis of that map: 1, 2 (it is) or 3, negative for the other direction.
    vsm_scale
        ``--vsm-scale``. The map times this number.
    vsm_reg
        ``--vsm-reg``. The registration of that map to the volume.
    t1
        ``--T1``. The white matter is brighter than the cortex.
    t2
        ``--T2``. The cortex is brighter than the white matter (it is).
    wm_gt_gm
        ``--wm-gt-gm``. The white matter is brighter, with this slope of the cost.
    gm_gt_wm
        ``--gm-gt-wm``. The cortex is brighter, with this slope of the cost.
    slope
        ``--slope``. How sharply the cost takes a contrast (0.5).
    offset
        ``--c0``. The contrast, in percent, in the middle of the cost (0).
    penalty_abs
        ``--penalty-abs``. The cost takes the size of the contrast alone.
    ignore_neg
        ``--ignore-neg``. A contrast below 0 costs the same whatever its size.
    target_contrasts
        ``--targ-con``. Contrasts to come near to instead, one a vertex: the left hemisphere's and
        the right's.
    dof
        ``--dof``. The parameters: 6, or 3 (shifts), 9 (with scales), 12 (with shears too).
    nsub
        ``--nsub``. Reads one vertex of so many (1).
    nmax
        ``--nmax``. The rounds of Powell's method at most (36).
    tol
        ``--tol``. It ends when a round changes the cost by less than this part of it (1e-8).
    tol1d
        ``--tol1d``. The same for the search along one line (1e-8).
    search_one
        ``--1dpreopt``. Searches one parameter first: from, to, step.
    search_one_of
        ``--preopt-dim``. Which one: 0 to 2 a shift, 3 to 5 a turn (2).
    brute
        ``--brute``. Searches the shifts and turns together first, each from, to, step (mm and
        degrees).
    brute_trans
        ``--brute_trans``. Another range for the shifts of that search.
    subsamp_brute
        ``--subsamp-brute``. That search reads one vertex of so many (100).
    search_costs
        ``--preopt-file``. The costs of these searches. ``True``: in memory.
    search_only
        ``--preopt-only``. Ends after them.
    mincost
        ``--mincost``. The final cost and the three mean values, as text. ``True``: in memory.
    initcost
        ``--initcost``. The same at the start. ``True``: in memory.
    parameters
        ``--param``. The parameters found, as text. ``True``: in memory.
    rms
        ``--rms``. How far the registration moved the surface, in mm, with the costs and parameters,
        as text. ``True``: in memory.
    relcost
        ``--relcost``. The cost at the start over the mean cost around it; it ends there. ``True``:
        in memory.
    evaluations
        ``--cost-eval``. Every evaluation of the cost, a line each. ``True``: in memory.
    surf_cost
        ``--surf-cost``. The name's beginning of files that hold each vertex's cost at the end.
    surf_con
        ``--surf-con``. The same for each vertex's contrast.
    init_surf_cost
        ``--init-surf-cost``. The same for each vertex's cost at the start.
    init_surf_cost_only
        ``--init-surf-cost-only``. Ends after those.
    surf_cost_diff
        ``--surf-cost-diff``. The same for the difference of the two costs.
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
        The registration (``output``); ``log`` holds the costs at the start and at the end, and the
        displacement of the surface. A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MriSegregResult, locals())
