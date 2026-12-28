# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/rca-surfreg.toml: edit that.
"""``lx.freesurfer.rca_surfreg``: FreeSurfer 8.2.0's ``rca-surfreg``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult
from larmorx.freesurfer.formats import Surface

__all__ = ["RcaSurfregResult", "rca_surfreg"]

PROGRAM = Program(
    "rca-surfreg",
    (
        Argument("subject", "--s", "str", main=True),
        Argument("left", "--lh", "flag"),
        Argument("right", "--rh", "flag"),
        Argument("base", "--long", "str"),
        Argument("remove_negative", "--usenoneg", "flag"),
        Argument("atlases", "--tif-path", "folder"),
        Argument("atlas", "--tif-name", "str"),
        Argument("expert_options", "-expert", "file"),
        Argument("force", "--force", "flag", off="--no-force"),
        Argument("log", "--log", "file"),
    ),
    also=(
        Also("lh", "surface", "{subjects_dir}/{subject}/surf/lh.sphere.reg"),
        Also("rh", "surface", "{subjects_dir}/{subject}/surf/rh.sphere.reg"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class RcaSurfregResult(ProgramResult):
    """What :func:`rca_surfreg` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    lh
        The left hemisphere's registered sphere.
    rh
        The right hemisphere's registered sphere.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    lh: Surface | Path | None
    rh: Surface | Path | None


def rca_surfreg(
    subject: str,
    *,
    left: bool = False,
    right: bool = False,
    base: str | None = None,
    remove_negative: bool = False,
    atlases: PathLike | None = None,
    atlas: str | None = None,
    expert_options: PathLike | None = None,
    force: bool | None = None,
    log: PathLike | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> RcaSurfregResult:
    """FreeSurfer's ``rca-surfreg``: registers the sphere of each of a subject's hemispheres to the
    average folding pattern of the cortex.

    A script of FreeSurfer's around ``mris_register``: it finds the hemispheres whose registered
    sphere is missing or older than the surfaces it is made from, registers each to the folding
    atlas, and gives the result its second name, ``?h.fsaverage.sphere.reg``. recon-all runs it
    once, for both hemispheres; everything that compares cortices between people, atlas labels
    included, goes through the spheres it makes.

    The atlas is FreeSurfer's (``average/?h.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif`` in its
    folder), unless ``atlases`` names another folder.

    Parameters
    ----------
    subject
        ``--s``. The subject's name in the folder of the subjects.
    left
        ``--lh``. The left hemisphere alone (both without this and ``right``).
    right
        ``--rh``. The right hemisphere alone.
    base
        ``--long``. The subject is a time point of this base (a longitudinal study): its
        registration begins at the base's registered sphere.
    remove_negative
        ``--usenoneg``. Unfolds the faces that the registration left folded (``mris_register``'s
        ``remove_negative``).
    atlases
        ``--tif-path``. The folder of the atlases.
    atlas
        ``--tif-name``. The atlas's file in that folder, without its hemisphere (``lh.``, ``rh.``).
    expert_options
        ``-expert``. Lines of a program's name and options: those of ``mris_register`` are given to
        it.
    force
        ``--force``, ``--no-force``. Registers again even where the result is newer than what it is
        made from.
    log
        ``--log``. The log's file.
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
    RcaSurfregResult
        The registered spheres (``lh``, ``rh``). A failure raises :class:`RuntimeError` with the
        program's messages.
    """
    return _engine.call(PROGRAM, RcaSurfregResult, locals())
