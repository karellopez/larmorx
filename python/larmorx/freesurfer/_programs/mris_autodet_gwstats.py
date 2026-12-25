# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_autodet_gwstats.toml: edit that.
"""``lx.freesurfer.mris_autodet_gwstats``: FreeSurfer 8.2.0's ``mris_autodet_gwstats``."""

from __future__ import annotations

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
    SurfaceLike,
    VolumeLike,
)

__all__ = ["MrisAutodetGwstatsResult", "mris_autodet_gwstats"]

PROGRAM = Program(
    "mris_autodet_gwstats",
    (
        Argument("image", "--i", "volume"),
        Argument("output", "--o", "text", out=True, main=True),
        Argument("wm", "--wm", "volume"),
        Argument("surf", "--surf", "surface"),
        Argument("surfs", "--surfs", "surface surface"),
        Argument("lh_surf", "--lh-surf", "surface"),
        Argument("rh_surf", "--rh-surf", "surface"),
        Argument("min_border_white", "--min_border_white", "float"),
        Argument("max_border_white", "--max_border_white", "float"),
        Argument("min_gray_at_white_border", "--min_gray_at_white_border", "float"),
        Argument("max_gray", "--max_gray", "float"),
        Argument("max_gray_at_csf_border", "--max_gray_at_csf_border", "float"),
        Argument("min_gray_at_csf_border", "--min_gray_at_csf_border", "float"),
        Argument("max_csf", "--max_csf", "float"),
    ),
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisAutodetGwstatsResult(ProgramResult):
    """What :func:`mris_autodet_gwstats` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The limits.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: str | Path


def mris_autodet_gwstats(
    image: VolumeLike | None = None,
    output: PathLike | None = None,
    *,
    wm: VolumeLike | None = None,
    surf: SurfaceLike | None = None,
    surfs: tuple[SurfaceLike, SurfaceLike] | None = None,
    lh_surf: SurfaceLike | None = None,
    rh_surf: SurfaceLike | None = None,
    min_border_white: float | None = None,
    max_border_white: float | None = None,
    min_gray_at_white_border: float | None = None,
    max_gray: float | None = None,
    max_gray_at_csf_border: float | None = None,
    min_gray_at_csf_border: float | None = None,
    max_csf: float | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisAutodetGwstatsResult:
    """FreeSurfer's ``mris_autodet_gwstats``: finds the intensities that separate white matter, gray
    matter and what lies outside, from an image and a first surface.

    From the most frequent intensities on both sides of the surface it makes the limits between
    which ``mris_place_surface`` looks for the borders. recon-all runs it once a hemisphere, on
    ``?h.orig.premesh``.

    Parameters
    ----------
    image
        ``--i``. The image (``brain.finalsurfs.mgz``).
    output
        ``--o``. The limits. Without a name it comes back in memory.
    wm
        ``--wm``. The segmentation of the white matter (``wm.mgz``).
    surf
        ``--surf``. The surface; its name says the hemisphere.
    surfs
        ``--surfs``. Both hemispheres' surfaces, for one set of limits.
    lh_surf
        ``--lh-surf``. The left one alone.
    rh_surf
        ``--rh-surf``. The right one alone.
    min_border_white
        ``--min_border_white``. Sets this limit: the darkest border of the white surface.
    max_border_white
        ``--max_border_white``. Its brightest border.
    min_gray_at_white_border
        ``--min_gray_at_white_border``. The darkest gray matter beside it.
    max_gray
        ``--max_gray``. The brightest gray matter.
    max_gray_at_csf_border
        ``--max_gray_at_csf_border``. The brightest gray matter at the outer border.
    min_gray_at_csf_border
        ``--min_gray_at_csf_border``. The darkest there.
    max_csf
        ``--max_csf``. The brightest voxel outside the cortex.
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
    MrisAutodetGwstatsResult
        The limits, as the text file that ``mris_place_surface`` reads (``output``). A failure
        raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MrisAutodetGwstatsResult, locals())
