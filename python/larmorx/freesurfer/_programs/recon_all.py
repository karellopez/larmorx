# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/recon-all.toml: edit that.
"""``lx.freesurfer.recon_all``: FreeSurfer 8.2.0's ``recon-all``."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Literal

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult, VolumeLike

__all__ = ["ReconAllResult", "recon_all"]

PROGRAM = Program(
    "recon-all",
    (
        Argument("subject", "-s", "str", main=True),
        Argument("images", "-i", "volume", many=True),
        Argument("all_steps", "-all", "flag"),
        Argument("autorecon1", "-autorecon1", "flag"),
        Argument("autorecon2", "-autorecon2", "flag"),
        Argument("autorecon3", "-autorecon3", "flag"),
        Argument("v8", "-v8", "flag", off="-no-v8"),
        Argument("openmp", "-openmp", "int"),
        Argument("parallel", "-parallel", "flag"),
        Argument("hemisphere", "-hemi", "str", choices=("lh", "rh")),
        Argument("t2", "-T2", "file"),
        Argument("t2pial", "-T2pial", "flag"),
        Argument("flair", "-FLAIR", "file"),
        Argument("flairpial", "-FLAIRpial", "flag"),
        Argument("expert", "-expert", "file"),
        Argument("dontrun", "-dontrun", "flag"),
        Argument("flags", None, "str*"),
    ),
    also=(Also("folder", "folder", "{subjects_dir}/{subject}"),),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class ReconAllResult(ProgramResult):
    """What :func:`recon_all` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    folder
        The subject's folder.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    folder: Path | None


def recon_all(
    subject: str,
    *,
    images: Sequence[VolumeLike] = (),
    all_steps: bool = False,
    autorecon1: bool = False,
    autorecon2: bool = False,
    autorecon3: bool = False,
    v8: bool | None = None,
    openmp: int | None = None,
    parallel: bool = False,
    hemisphere: Literal["lh", "rh"] | None = None,
    t2: PathLike | None = None,
    t2pial: bool = False,
    flair: PathLike | None = None,
    flairpial: bool = False,
    expert: PathLike | None = None,
    dontrun: bool = False,
    flags: Sequence[str] | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> ReconAllResult:
    """FreeSurfer's ``recon-all``: makes a subject's whole anatomical analysis from T1-weighted images:
    the brain, its structures, the surfaces of the cortex and their regions, measured.

    It runs FreeSurfer's steps one after the other, each larmorx's own program: ``all_steps`` is the
    whole analysis, ``autorecon1``, ``autorecon2`` and ``autorecon3`` its three parts, and every
    step has a flag of its own (``flags``). ``v8=False`` is the classic stream, whose programs
    larmorx has; FreeSurfer 8's own (``v8``, what the command does by default) starts with neural
    networks that larmorx does not have yet and looks for in your own FreeSurfer. FreeSurfer's
    atlases are read from its folder (``FREESURFER_HOME``).

    A whole head takes one to two hours with four threads. **Threads**: as FreeSurfer's, from
    ``openmp`` alone; ``n_threads`` changes nothing here.

    Parameters
    ----------
    subject
        ``-s``. The subject: the name of its folder.
    images
        ``-i``. The T1-weighted images a new subject is made from; several are averaged. As many as
        wanted.
    all_steps
        ``-all``. Every step.
    autorecon1
        ``-autorecon1``. The first steps, to the brain without its skull.
    autorecon2
        ``-autorecon2``. The structures and the surface between white and gray matter.
    autorecon3
        ``-autorecon3``. The spheres, the regions, the outer surface and the tables.
    v8
        ``-v8``, ``-no-v8``. FreeSurfer 8's stream (it is); ``False``: the classic one.
    openmp
        ``-openmp``. The threads (1).
    parallel
        ``-parallel``. The two hemispheres side by side.
    hemisphere
        ``-hemi``. One hemisphere alone.
    t2
        ``-T2``. A T2-weighted image, for ``t2pial``.
    t2pial
        ``-T2pial``. The outer surface with its help.
    flair
        ``-FLAIR``. A FLAIR image, for ``flairpial``.
    flairpial
        ``-FLAIRpial``. The outer surface with its help.
    expert
        ``-expert``. A file of options for single programs, a program a line.
    dontrun
        ``-dontrun``. Prints the steps and runs none.
    flags
        Every other flag of the command, with its values, in order (``-autorecon-pial``,
        ``-noaseg``, ...).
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
    ReconAllResult
        The subject's folder (``folder``), and what the run printed (``log``, also in the folder's
        ``scripts/recon-all.log``). A failure raises :class:`RuntimeError` with the program's
        messages.
    """
    return _engine.call(PROGRAM, ReconAllResult, locals())
