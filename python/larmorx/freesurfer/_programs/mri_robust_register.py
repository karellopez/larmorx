# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_robust_register.toml: edit that.
"""``lx.freesurfer.mri_robust_register``: FreeSurfer 8.2.0's ``mri_robust_register``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
from typing import Literal

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, VolumeLike
from larmorx.freesurfer.transforms import LinearTransform
from larmorx.image import Image

__all__ = ["MriRobustRegisterResult", "mri_robust_register"]

PROGRAM = Program(
    "mri_robust_register",
    (
        Argument("moving", "--mov", "volume", main=True),
        Argument("reference", "--dst", "volume", main=True),
        Argument("output", "--lta", "transform", out=True, main=True),
        Argument("satit", "--satit", "flag"),
        Argument("sat", "--sat", "float"),
        Argument("wlimit", "--wlimit", "float"),
        Argument("affine", "--affine", "flag"),
        Argument("isoscale", "--isoscale", "flag"),
        Argument("transonly", "--transonly", "flag"),
        Argument("iscale", "--iscale", "flag"),
        Argument("iscaleonly", "--iscaleonly", "flag"),
        Argument(
            "cost",
            "--cost",
            "str",
            choices=(
                "ROB",
                "ROBENT",
                "MI",
                "NMI",
                "ECC",
                "NCC",
                "SCR",
                "TB",
                "LNCC",
                "SAD",
                "SB",
                "LS",
            ),
        ),
        Argument("ixform", "--ixform", "file"),
        Argument("initorient", "--initorient", "flag"),
        Argument("initscaling", "--initscaling", "flag"),
        Argument("noinit", "--noinit", "flag"),
        Argument("nosym", "--nosym", "flag"),
        Argument("maxit", "--maxit", "int"),
        Argument("highit", "--highit", "int"),
        Argument("epsit", "--epsit", "float"),
        Argument("nomulti", "--nomulti", "flag"),
        Argument("maxsize", "--maxsize", "int"),
        Argument("minsize", "--minsize", "int"),
        Argument("subsample", "--subsample", "int"),
        Argument("powelltol", "--powelltol", "float"),
        Argument("maskmov", "--maskmov", "volume"),
        Argument("maskdst", "--maskdst", "volume"),
        Argument("whitebgmov", "--whitebgmov", "flag"),
        Argument("whitebgdst", "--whitebgdst", "flag"),
        Argument("uchar", "--uchar", "flag"),
        Argument("floattype", "--floattype", "flag"),
        Argument("doubleprec", "--doubleprec", "flag"),
        Argument("sobel", "--sobel", "flag"),
        Argument("entradius", "--entradius", "int"),
        Argument("entball", "--entball", "flag"),
        Argument("entcorrection", "--entcorrection", "flag"),
        Argument("iscalein", "--iscalein", "file"),
        Argument("iscaleout", "--iscaleout", "file"),
        Argument("vox2vox", "--vox2vox", "flag"),
        Argument("mapmov", "--mapmov", "volume", out=True),
        Argument("mapmovhdr", "--mapmovhdr", "volume", out=True),
        Argument("weights", "--weights", "volume", out=True),
        Argument("oneminusw", "--oneminusw", "flag"),
        Argument("halfmov", "--halfmov", "volume", out=True),
        Argument("halfdst", "--halfdst", "volume", out=True),
        Argument("halfweights", "--halfweights", "volume", out=True),
        Argument("halfmovlta", "--halfmovlta", "transform", out=True),
        Argument("halfdstlta", "--halfdstlta", "transform", out=True),
        Argument("entmov", "--entmov", "volume", out=True),
        Argument("entdst", "--entdst", "volume", out=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriRobustRegisterResult(ProgramResult):
    """What :func:`mri_robust_register` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The transform.
    mapmov
        The moving volume on the reference's grid.
    mapmovhdr
        The moving volume with its voxels as they were and the transform in its header.
    weights
        How little each voxel counted, from 0 to 1, on the reference's grid.
    halfmov
        The moving volume half way.
    halfdst
        The reference half way.
    halfweights
        The weights half way.
    halfmovlta
        The moving volume's transform to that place.
    halfdstlta
        The reference's.
    entmov
        The moving volume's entropy.
    entdst
        The reference's entropy.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: LinearTransform | Path
    mapmov: Image | Path | None
    mapmovhdr: Image | Path | None
    weights: Image | Path | None
    halfmov: Image | Path | None
    halfdst: Image | Path | None
    halfweights: Image | Path | None
    halfmovlta: LinearTransform | Path | None
    halfdstlta: LinearTransform | Path | None
    entmov: Image | Path | None
    entdst: Image | Path | None


def mri_robust_register(
    moving: VolumeLike,
    reference: VolumeLike,
    output: PathLike | None = None,
    *,
    satit: bool = False,
    sat: float | None = None,
    wlimit: float | None = None,
    affine: bool = False,
    isoscale: bool = False,
    transonly: bool = False,
    iscale: bool = False,
    iscaleonly: bool = False,
    cost: Literal[
        "ROB", "ROBENT", "MI", "NMI", "ECC", "NCC", "SCR", "TB", "LNCC", "SAD", "SB", "LS"
    ]
    | None = None,
    ixform: PathLike | None = None,
    initorient: bool = False,
    initscaling: bool = False,
    noinit: bool = False,
    nosym: bool = False,
    maxit: int | None = None,
    highit: int | None = None,
    epsit: float | None = None,
    nomulti: bool = False,
    maxsize: int | None = None,
    minsize: int | None = None,
    subsample: int | None = None,
    powelltol: float | None = None,
    maskmov: VolumeLike | None = None,
    maskdst: VolumeLike | None = None,
    whitebgmov: bool = False,
    whitebgdst: bool = False,
    uchar: bool = False,
    floattype: bool = False,
    doubleprec: bool = False,
    sobel: bool = False,
    entradius: int | None = None,
    entball: bool = False,
    entcorrection: bool = False,
    iscalein: PathLike | None = None,
    iscaleout: PathLike | None = None,
    vox2vox: bool = False,
    mapmov: PathLike | bool = False,
    mapmovhdr: PathLike | bool = False,
    weights: PathLike | bool = False,
    oneminusw: bool = False,
    halfmov: PathLike | bool = False,
    halfdst: PathLike | bool = False,
    halfweights: PathLike | bool = False,
    halfmovlta: PathLike | bool = False,
    halfdstlta: PathLike | bool = False,
    entmov: PathLike | bool = False,
    entdst: PathLike | bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriRobustRegisterResult:
    """FreeSurfer's ``mri_robust_register``: registers two volumes of a head, and gives no weight to
    the regions where they differ, such as a jaw that moved or a lesion that grew.

    The differences of intensity are summed so that large ones count little (Tukey's biweight), and
    both volumes are moved to a place half way between them, so that neither is favoured. How large
    a difference must be to count little is found by the program (``satit``) or given (``sat``): one
    of the two is needed with the robust cost. The other costs, mutual information among them, are
    for volumes of different contrasts.

    recon-all's longitudinal stream registers the time points of a subject with it, fMRIPrep T1- and
    T2-weighted images.

    Parameters
    ----------
    moving
        ``--mov``. The volume that moves.
    reference
        ``--dst``. The volume it is registered to.
    output
        ``--lta``. The transform. Without a name it comes back in memory.
    satit
        ``--satit``. Finds how large a difference may be before it counts little.
    sat
        ``--sat``. That size instead: smaller leaves more out (4.685 is Tukey's own).
    wlimit
        ``--wlimit``. The part of the weights that ``satit`` lets be left out (0.16).
    affine
        ``--affine``. Twelve parameters instead of a rigid transform's six.
    isoscale
        ``--isoscale``. A rigid transform and one scale.
    transonly
        ``--transonly``. Translations alone.
    iscale
        ``--iscale``. The intensities of the two may differ by a factor, which is found too.
    iscaleonly
        ``--iscaleonly``. That factor alone, and no transform.
    cost
        ``--cost``. What makes two volumes alike: ``ROB`` (it is), ``ROBENT`` (the same on images of
        the entropy around each voxel), or ``MI``, ``NMI``, ``ECC``, ``SCR`` (from the joint
        histogram), ``NCC``, ``LNCC``, ``LS``, ``SAD``, ``TB``, ``SB``.
    ixform
        ``--ixform``. The transform it starts from.
    initorient
        ``--initorient``. Starts with the two heads' orientations from their moments.
    initscaling
        ``--initscaling``. Starts with a scale from the volumes' sizes.
    noinit
        ``--noinit``. Starts with the scanner coordinates of the two.
    nosym
        ``--nosym``. Moves the one volume to the other, not both half way.
    maxit
        ``--maxit``. The rounds on each resolution at most (5).
    highit
        ``--highit``. The rounds on the highest resolution at most.
    epsit
        ``--epsit``. Ends when the transform changes by less than this (0.01).
    nomulti
        ``--nomulti``. The highest resolution alone.
    maxsize
        ``--maxsize``. Leaves out resolutions with more voxels a side than this.
    minsize
        ``--minsize``. Leaves out those with fewer.
    subsample
        ``--subsample``. Reads a part of the voxels where every side has more than this.
    powelltol
        ``--powelltol``. The end of the search with the other costs (1e-5).
    maskmov
        ``--maskmov``. Only voxels of the moving volume where this one is not 0.
    maskdst
        ``--maskdst``. The same for the reference.
    whitebgmov
        ``--whitebgmov``. The moving volume's background is white.
    whitebgdst
        ``--whitebgdst``. The reference's is.
    uchar
        ``--uchar``. First makes both volumes of one byte a voxel.
    floattype
        ``--floattype``. Works in 32-bit numbers whatever the volumes' types.
    doubleprec
        ``--doubleprec``. Works in 64-bit numbers.
    sobel
        ``--sobel``. Registers the volumes' edges.
    entradius
        ``--entradius``. The radius of the neighbourhood whose entropy is taken with ``ROBENT``.
    entball
        ``--entball``. A ball instead of a box for that.
    entcorrection
        ``--entcorrection``. Another way to count that entropy.
    iscalein
        ``--iscalein``. The factor of intensity it starts from.
    iscaleout
        ``--iscaleout``. The factor that was found, written to this file.
    vox2vox
        ``--vox2vox``. The file's matrix is between voxels; the same transform.
    mapmov
        ``--mapmov``. The moving volume on the reference's grid. ``True``: in memory.
    mapmovhdr
        ``--mapmovhdr``. The moving volume with its voxels as they were and the transform in its
        header. ``True``: in memory.
    weights
        ``--weights``. How little each voxel counted, from 0 to 1, on the reference's grid.
        ``True``: in memory.
    oneminusw
        ``--oneminusw``. How much instead.
    halfmov
        ``--halfmov``. The moving volume half way. ``True``: in memory.
    halfdst
        ``--halfdst``. The reference half way. ``True``: in memory.
    halfweights
        ``--halfweights``. The weights half way. ``True``: in memory.
    halfmovlta
        ``--halfmovlta``. The moving volume's transform to that place. ``True``: in memory.
    halfdstlta
        ``--halfdstlta``. The reference's. ``True``: in memory.
    entmov
        ``--entmov``. The moving volume's entropy. ``True``: in memory.
    entdst
        ``--entdst``. The reference's entropy. ``True``: in memory.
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
    MriRobustRegisterResult
        The transform from the moving volume to the reference (``output``). A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriRobustRegisterResult, locals())
