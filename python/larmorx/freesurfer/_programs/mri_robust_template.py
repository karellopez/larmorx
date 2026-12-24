# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_robust_template.toml: edit that.
"""``lx.freesurfer.mri_robust_template``: FreeSurfer 8.2.0's ``mri_robust_template``."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, VolumeLike
from larmorx.image import Image

__all__ = ["MriRobustTemplateResult", "mri_robust_template"]

PROGRAM = Program(
    "mri_robust_template",
    (
        Argument("volumes", "--mov", "volume*", main=True),
        Argument("output", "--template", "volume", out=True, main=True),
        Argument("satit", "--satit", "flag"),
        Argument("sat", "--sat", "float"),
        Argument("average", "--average", "int"),
        Argument("transforms", "--lta", "file*"),
        Argument("mapmov", "--mapmov", "file*"),
        Argument("mapmovhdr", "--mapmovhdr", "file*"),
        Argument("weights", "--weights", "file*"),
        Argument("oneminusw", "--oneminusw", "flag"),
        Argument("masks", "--masks", "volume*"),
        Argument("ixforms", "--ixforms", "file*"),
        Argument("affine", "--affine", "flag"),
        Argument("transonly", "--transonly", "flag"),
        Argument("iscale", "--iscale", "flag"),
        Argument("iscaleonly", "--iscaleonly", "flag"),
        Argument("iscalein", "--iscalein", "file*"),
        Argument("iscaleout", "--iscaleout", "file*"),
        Argument("inittp", "--inittp", "int"),
        Argument("fixtp", "--fixtp", "flag"),
        Argument("noit", "--noit", "flag"),
        Argument("seed", "--seed", "int"),
        Argument("cras", "--cras", "flag"),
        Argument("maxit", "--maxit", "int"),
        Argument("epsit", "--epsit", "float"),
        Argument("pairmaxit", "--pairmaxit", "int"),
        Argument("pairepsit", "--pairepsit", "float"),
        Argument("highit", "--highit", "int"),
        Argument("nomulti", "--nomulti", "flag"),
        Argument("subsample", "--subsample", "int"),
        Argument("leastsquares", "--leastsquares", "flag"),
        Argument("finalnearest", "--finalnearest", "flag"),
        Argument("conform", "--conform", "file"),
        Argument("allow_diff_vox_size", "--allow-diff-vox-size", "flag"),
        Argument("res_thresh", "--res-thresh", "float"),
        Argument("frobnorm_thresh", "--frobnorm-thresh", "float"),
        Argument("floattype", "--floattype", "flag"),
        Argument("doubleprec", "--doubleprec", "flag"),
        Argument("vox2vox", "--vox2vox", "flag"),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriRobustTemplateResult(ProgramResult):
    """What :func:`mri_robust_template` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The average.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path


def mri_robust_template(
    volumes: Sequence[VolumeLike],
    output: PathLike | None = None,
    *,
    satit: bool = False,
    sat: float | None = None,
    average: int | None = None,
    transforms: Sequence[PathLike] | None = None,
    mapmov: Sequence[PathLike] | None = None,
    mapmovhdr: Sequence[PathLike] | None = None,
    weights: Sequence[PathLike] | None = None,
    oneminusw: bool = False,
    masks: Sequence[VolumeLike] | None = None,
    ixforms: Sequence[PathLike] | None = None,
    affine: bool = False,
    transonly: bool = False,
    iscale: bool = False,
    iscaleonly: bool = False,
    iscalein: Sequence[PathLike] | None = None,
    iscaleout: Sequence[PathLike] | None = None,
    inittp: int | None = None,
    fixtp: bool = False,
    noit: bool = False,
    seed: int | None = None,
    cras: bool = False,
    maxit: int | None = None,
    epsit: float | None = None,
    pairmaxit: int | None = None,
    pairepsit: float | None = None,
    highit: int | None = None,
    nomulti: bool = False,
    subsample: int | None = None,
    leastsquares: bool = False,
    finalnearest: bool = False,
    conform: PathLike | None = None,
    allow_diff_vox_size: bool = False,
    res_thresh: float | None = None,
    frobnorm_thresh: float | None = None,
    floattype: bool = False,
    doubleprec: bool = False,
    vox2vox: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriRobustTemplateResult:
    """FreeSurfer's ``mri_robust_template``: registers several volumes of a head to each other and
    averages them, and gives no weight to what differs between them.

    Each volume is registered to the average of all, the average is made again, until neither moves:
    no volume is favoured. The registrations are ``mri_robust_register``'s; ``satit`` or ``sat`` is
    needed.

    recon-all averages several T1-weighted images of a session with it, its longitudinal stream
    makes a subject's own template, fMRIPrep its anatomical reference.

    Parameters
    ----------
    volumes
        ``--mov``. The volumes.
    output
        ``--template``. The average. Without a name it comes back in memory.
    satit
        ``--satit``. Finds how large a difference may be before it counts little.
    sat
        ``--sat``. That size instead: smaller leaves more out.
    average
        ``--average``. How they are averaged: 0 the mean, 1 the median (it is), 2 and 3 Tukey's
        biweight.
    transforms
        ``--lta``. The transforms, a file for each volume.
    mapmov
        ``--mapmov``. The volumes on the average's grid, a file for each.
    mapmovhdr
        ``--mapmovhdr``. The volumes with their voxels as they were and the transform in the header,
        a file for each.
    weights
        ``--weights``. How little each voxel counted, a file for each volume.
    oneminusw
        ``--oneminusw``. How much instead.
    masks
        ``--masks``. Only voxels where these are not 0, a mask for each volume.
    ixforms
        ``--ixforms``. The transforms it starts from, a file for each volume.
    affine
        ``--affine``. Twelve parameters instead of a rigid transform's six.
    transonly
        ``--transonly``. Translations alone.
    iscale
        ``--iscale``. The intensities may differ by a factor, which is found too.
    iscaleonly
        ``--iscaleonly``. Those factors alone, and no transforms.
    iscalein
        ``--iscalein``. The factors it starts from, a file for each volume.
    iscaleout
        ``--iscaleout``. The factors that were found, a file for each volume.
    inittp
        ``--inittp``. The volume the first average is made on, from 1; 0: from all as they are; one
        is drawn without it.
    fixtp
        ``--fixtp``. Registers the others to that volume, and does not average again.
    noit
        ``--noit``. The first average alone.
    seed
        ``--seed``. The seed of that draw.
    cras
        ``--cras``. The average's centre is the mean of the volumes'.
    maxit
        ``--maxit``. The rounds over all volumes at most (5).
    epsit
        ``--epsit``. Ends when no transform changes by more than this (0.03).
    pairmaxit
        ``--pairmaxit``. The rounds of each registration on each resolution at most (5).
    pairepsit
        ``--pairepsit``. The end of each registration (0.01).
    highit
        ``--highit``. The rounds on the highest resolution at most.
    nomulti
        ``--nomulti``. The highest resolution alone.
    subsample
        ``--subsample``. Reads a part of the voxels where every side has more than this.
    leastsquares
        ``--leastsquares``. Large differences count as they are.
    finalnearest
        ``--finalnearest``. The nearest voxels' values for the last average.
    conform
        ``--conform``. The average on recon-all's grid too, in this file.
    allow_diff_vox_size
        ``--allow-diff-vox-size``. The volumes' voxels may be of different sizes.
    res_thresh
        ``--res-thresh``. How far the voxels' sizes may differ and count as the same.
    frobnorm_thresh
        ``--frobnorm-thresh``. How far the volumes' axes may.
    floattype
        ``--floattype``. Works in 32-bit numbers whatever the volumes' types.
    doubleprec
        ``--doubleprec``. Works in 64-bit numbers.
    vox2vox
        ``--vox2vox``. The files' matrices are between voxels; the same transforms.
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
    MriRobustTemplateResult
        The average (``output``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, MriRobustTemplateResult, locals())
