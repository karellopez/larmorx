# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_watershed.toml: edit that.
"""``lx.freesurfer.mri_watershed``: FreeSurfer 8.2.0's ``mri_watershed``."""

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
from larmorx.image import Image

__all__ = ["MriWatershedResult", "mri_watershed"]

PROGRAM = Program(
    "mri_watershed",
    (
        Argument("t1", "-T1", "flag"),
        Argument("not1", "-noT1", "flag"),
        Argument("brain_atlas", "-brain_atlas", "file transform"),
        Argument("atlas", "-atlas", "flag"),
        Argument("no_ta", "-no_ta", "flag"),
        Argument("no_wta", "-no_wta", "flag"),
        Argument("no_seedpt", "-no_seedpt", "flag"),
        Argument("preflooding_height", "-h", "int"),
        Argument("threshold", "-t", "int"),
        Argument("less", "-less", "flag"),
        Argument("more", "-more", "flag"),
        Argument("wat", "-wat", "flag"),
        Argument("wat_temp", "-wat+temp", "flag"),
        Argument("first_temp", "-first_temp", "flag"),
        Argument("no_analysis", "-n", "flag"),
        Argument("preweight", "-w", "float"),
        Argument("basin_prior", "-b", "float"),
        Argument("seed_points", "-s", "int int int", many=True),
        Argument("centre", "-c", "int int int"),
        Argument("radius", "-r", "int"),
        Argument("intensities", "-man", "int int int"),
        Argument("dark", "-dark", "int"),
        Argument("xthresh", "-xthresh", "float"),
        Argument("masks", "-mask", "volume file", many=True),
        Argument("xmask", "-xmask", "volume"),
        Argument("keep", "-keep", "file file file"),
        Argument("label", "-LABEL", "flag"),
        Argument("surf", "-surf", "file"),
        Argument("brainsurf", "-brainsurf", "file"),
        Argument("shk_br_surf", "-shk_br_surf", "int file"),
        Argument("usesras", "-useSRAS", "flag"),
        Argument("copy", "-copy", "flag"),
        Argument("rusage", "-rusage", "file"),
        Argument("image", None, "volume"),
        Argument("output", None, "volume", out=True, main=True),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriWatershedResult(ProgramResult):
    """What :func:`mri_watershed` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The head with 0 outside the brain.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Image | Path


def mri_watershed(
    image: VolumeLike,
    output: PathLike | None = None,
    *,
    t1: bool = False,
    not1: bool = False,
    brain_atlas: tuple[PathLike, TransformLike] | None = None,
    atlas: bool = False,
    no_ta: bool = False,
    no_wta: bool = False,
    no_seedpt: bool = False,
    preflooding_height: int | None = None,
    threshold: int | None = None,
    less: bool = False,
    more: bool = False,
    wat: bool = False,
    wat_temp: bool = False,
    first_temp: bool = False,
    no_analysis: bool = False,
    preweight: float | None = None,
    basin_prior: float | None = None,
    seed_points: Sequence[tuple[int, int, int]] = (),
    centre: tuple[int, int, int] | None = None,
    radius: int | None = None,
    intensities: tuple[int, int, int] | None = None,
    dark: int | None = None,
    xthresh: float | None = None,
    masks: Sequence[tuple[VolumeLike, PathLike]] = (),
    xmask: VolumeLike | None = None,
    keep: tuple[PathLike, PathLike, PathLike] | None = None,
    label: bool = False,
    surf: PathLike | None = None,
    brainsurf: PathLike | None = None,
    shk_br_surf: tuple[int, PathLike] | None = None,
    usesras: bool = False,
    copy: bool = False,
    rusage: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriWatershedResult:
    """FreeSurfer's ``mri_watershed``: takes the skull, the scalp and everything else around the brain
    away from a T1-weighted head.

    The head's intensities are flooded from the brightest voxels down, as water fills basins, which
    separates the brain from what touches it; then a balloon grows inside the head until it lies on
    the brain, held by what an atlas knows of the brain's shape. recon-all runs it on ``T1.mgz``
    with the atlas and the transform of ``mri_em_register -skull``, which gives
    ``brainmask.auto.mgz``.

    Parameters
    ----------
    image
        The head; white matter near 110 with ``t1``.
    output
        The head with 0 outside the brain. Without a name it comes back in memory.
    t1
        ``-T1``. The head is one whose white matter was brought to 110 (``T1.mgz``).
    not1
        ``-noT1``. Whether it is one is not looked at.
    brain_atlas
        ``-brain_atlas``. A labelled atlas with its skull (``.gca``) and the transform from the head
        to it: where the brain is, how large and how bright.
    atlas
        ``-atlas``. The atlas is also used to correct the brain's surface.
    no_ta
        ``-no_ta``. The atlas's regions do not steer the balloon.
    no_wta
        ``-no_wta``. The atlas's weights do not steer the balloon.
    no_seedpt
        ``-no_seedpt``. The atlas gives no points to flood from in the cerebellum.
    preflooding_height
        ``-h``. How much higher than its surroundings a basin's rim must be to hold the water, in
        percent (25).
    threshold
        ``-t``. How sure a border between two basins must be to stay (100).
    less
        ``-less``. A smaller brain: the balloon ends further inside.
    more
        ``-more``. A larger brain: the balloon ends further outside.
    wat
        ``-wat``. The flooding only, no balloon.
    wat_temp
        ``-wat+temp``. The flooding and the balloon's first shape only.
    first_temp
        ``-first_temp``. The flooding, the balloon's first shape and its fit to the image around it.
    no_analysis
        ``-n``. The basins are not joined by what they hold.
    preweight
        ``-w``. How much bright voxels count before the flooding (off).
    basin_prior
        ``-b``. How far the basins may keep apart (off).
    seed_points
        ``-s``. A voxel in the brain to flood from. At most 30. As many as wanted.
    centre
        ``-c``. The brain's centre, in voxels, instead of the one found.
    radius
        ``-r``. The brain's radius, in voxels, instead of the one found.
    intensities
        ``-man``. The intensities of fluid, of the border and of gray matter, instead of those
        found.
    dark
        ``-dark``. Moves the brain's surface to the darkest points near it, so many times.
    xthresh
        ``-xthresh``. Voxels above this are taken out of the brain.
    masks
        ``-mask``. Another volume to cut the same way, and the file to write. As many as wanted.
    xmask
        ``-xmask``. Voxels where this volume is not 0 are taken out of the brain.
    keep
        ``-keep``. The brain of an earlier run, the same after a person's edits, and the file for
        this run's brain with those edits.
    label
        ``-LABEL``. The output holds a number for each tissue (0 outside, scalp, skull, fluid, gray
        and white matter, fat) instead of the head.
    surf
        ``-surf``. Writes the surfaces of the brain, the skull and the scalp, their names starting
        with this.
    brainsurf
        ``-brainsurf``. Writes the brain's surface, its name starting with this.
    shk_br_surf
        ``-shk_br_surf``. Writes the brain's surface moved inwards by so many mm, its name starting
        with the second.
    usesras
        ``-useSRAS``. Those surfaces in the coordinates of FreeSurfer's surfaces.
    copy
        ``-copy``. Only copies the head.
    rusage
        ``-rusage``. A file for what the run used of the machine.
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
    MriWatershedResult
        The head with 0 outside the brain (``output``). A failure raises :class:`RuntimeError` with
        the program's messages.
    """
    return _engine.call(PROGRAM, MriWatershedResult, locals())
