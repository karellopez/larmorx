# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_label2label.toml: edit that.
"""``lx.freesurfer.mri_label2label``: FreeSurfer 8.2.0's ``mri_label2label``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
from typing import Literal

import numpy as np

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
    SurfaceLike,
    TransformLike,
    VolumeLike,
)
from larmorx.freesurfer.formats import Label

__all__ = ["MriLabel2labelResult", "mri_label2label"]

PROGRAM = Program(
    "mri_label2label",
    (
        Argument("label", "--srclabel", "label", main=True),
        Argument("srcsubject", "--srcsubject", "str"),
        Argument("trgsubject", "--trgsubject", "str"),
        Argument("output", "--trglabel", "label", out=True, main=True),
        Argument("regmethod", "--regmethod", "str", choices=("surface", "volume")),
        Argument("hemisphere", "--hemi", "str", choices=("lh", "rh")),
        Argument("srchemi", "--srchemi", "str"),
        Argument("trghemi", "--trghemi", "str"),
        Argument("subject", "--s", "str"),
        Argument("trgsurface", "--trgsurface", "str"),
        Argument("surfreg", "--surfreg", "str"),
        Argument("srcsurfreg", "--srcsurfreg", "str"),
        Argument("trgsurfreg", "--trgsurfreg", "str"),
        Argument("srcsurfreg_file", "--srcsurfreg-file", "file"),
        Argument("trgsurfreg_file", "--trgsurfreg-file", "file"),
        Argument("srcicoorder", "--srcicoorder", "int"),
        Argument("trgicoorder", "--trgicoorder", "int"),
        Argument("revmap", "--revmap", "flag", off="--norevmap"),
        Argument("hash", "--hash", "flag", off="--nohash"),
        Argument("hashres", "--hashres", "float"),
        Argument("projabs", "--projabs", "float"),
        Argument("projfrac", "--projfrac", "float"),
        Argument("src_invert", "--src-invert", "flag"),
        Argument("trg_invert", "--trg-invert", "flag"),
        Argument("dilate", "--dilate", "int"),
        Argument("erode", "--erode", "int"),
        Argument("open", "--open", "int"),
        Argument("close", "--close", "int"),
        Argument("ring", "--ring", "int"),
        Argument("srcmask", "--srcmask", "overlay float"),
        Argument("srcmasksign", "--srcmasksign", "str", choices=("abs", "pos", "neg")),
        Argument("srcmaskframe", "--srcmaskframe", "int"),
        Argument("reg", "--reg", "transform"),
        Argument("xfm", "--xfm", "transform"),
        Argument("xfm_invert", "--xfm-invert", "flag"),
        Argument("to_scanner", "--to-scanner", "volume"),
        Argument("to_tkr", "--to-tkr", "volume"),
        Argument("scanner", "--scanner", "flag"),
        Argument("outmask", "--outmask", "overlay", out=True),
        Argument("outstat", "--outstat", "overlay", out=True),
        Argument("sample", "--sample", "surface"),
        Argument("paint", "--paint", "float str"),
        Argument("dminmin", "--dminmin", "overlay", out=True),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriLabel2labelResult(ProgramResult):
    """What :func:`mri_label2label` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The label on the target.
    outmask
        1 at the target label's vertices, 0 elsewhere.
    outstat
        The label's values at its vertices.
    dminmin
        With ``paint``, the vertex nearest to any point.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Label | Path
    outmask: np.ndarray | Path | None
    outstat: np.ndarray | Path | None
    dminmin: np.ndarray | Path | None


def mri_label2label(
    label: LabelLike,
    srcsubject: str | None = None,
    trgsubject: str | None = None,
    output: PathLike | None = None,
    *,
    regmethod: Literal["surface", "volume"] | None = None,
    hemisphere: Literal["lh", "rh"] | None = None,
    srchemi: str | None = None,
    trghemi: str | None = None,
    subject: str | None = None,
    trgsurface: str | None = None,
    surfreg: str | None = None,
    srcsurfreg: str | None = None,
    trgsurfreg: str | None = None,
    srcsurfreg_file: PathLike | None = None,
    trgsurfreg_file: PathLike | None = None,
    srcicoorder: int | None = None,
    trgicoorder: int | None = None,
    revmap: bool | None = None,
    hash: bool | None = None,
    hashres: float | None = None,
    projabs: float | None = None,
    projfrac: float | None = None,
    src_invert: bool = False,
    trg_invert: bool = False,
    dilate: int | None = None,
    erode: int | None = None,
    open: int | None = None,
    close: int | None = None,
    ring: int | None = None,
    srcmask: tuple[OverlayLike, float] | None = None,
    srcmasksign: Literal["abs", "pos", "neg"] | None = None,
    srcmaskframe: int | None = None,
    reg: TransformLike | None = None,
    xfm: TransformLike | None = None,
    xfm_invert: bool = False,
    to_scanner: VolumeLike | None = None,
    to_tkr: VolumeLike | None = None,
    scanner: bool = False,
    outmask: PathLike | bool = False,
    outstat: PathLike | bool = False,
    sample: SurfaceLike | None = None,
    paint: tuple[float, str] | None = None,
    dminmin: PathLike | bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriLabel2labelResult:
    """FreeSurfer's ``mri_label2label``: takes a label, some vertices of a subject's surface, to
    another subject, by the registered spheres or by a transform of the volumes.

    By the surface, each vertex of the label goes to the target's vertex nearest to it on the
    registered spheres, and each target vertex whose nearest one is in the label joins it
    (``revmap``). By the volume, the label's points go through a transform.

    recon-all takes ``fsaverage``'s labels of Brodmann's areas and of the visual cortex to each
    subject with it.

    Parameters
    ----------
    label
        ``--srclabel``. The label.
    srcsubject
        ``--srcsubject``. The subject it is of, or ``ico`` for an icosahedron.
    trgsubject
        ``--trgsubject``. The subject it goes to, or ``ico``.
    output
        ``--trglabel``. The label on the target. Without a name it comes back in memory.
    regmethod
        ``--regmethod``. By the registered spheres, or by the volumes. This or ``reg`` is needed.
    hemisphere
        ``--hemi``. The hemisphere.
    srchemi
        ``--srchemi``. The source's, when it is another.
    trghemi
        ``--trghemi``. The target's.
    subject
        ``--s``. One subject for both.
    trgsurface
        ``--trgsurface``. The surface whose positions the label gets (``white``).
    surfreg
        ``--surfreg``. The registered spheres' name (``sphere.reg``).
    srcsurfreg
        ``--srcsurfreg``. The source's, when it is another.
    trgsurfreg
        ``--trgsurfreg``. The target's.
    srcsurfreg_file
        ``--srcsurfreg-file``. The source's sphere, by its file.
    trgsurfreg_file
        ``--trgsurfreg-file``. The target's.
    srcicoorder
        ``--srcicoorder``. The order of the source's icosahedron.
    trgicoorder
        ``--trgicoorder``. The order of the target's.
    revmap
        ``--revmap``, ``--norevmap``. Target vertices whose nearest source vertex is in the label
        join it (they do).
    hash
        ``--hash``, ``--nohash``. Finds the nearest vertices with a table (it does).
    hashres
        ``--hashres``. That table's cells, in mm (16).
    projabs
        ``--projabs``. Moves the label's points along the target's normals, by so many mm.
    projfrac
        ``--projfrac``. Moves them by this part of the thickness.
    src_invert
        ``--src-invert``. The vertices that are not in the source's label.
    trg_invert
        ``--trg-invert``. The vertices that are not in the target's.
    dilate
        ``--dilate``. Adds so many rings of neighbours to the result.
    erode
        ``--erode``. Takes so many off.
    open
        ``--open``. Takes so many off, then adds them.
    close
        ``--close``. Adds so many, then takes them off.
    ring
        ``--ring``. So many rings around the label, without it.
    srcmask
        ``--srcmask``. The source vertices where these values pass this threshold, instead of a
        label.
    srcmasksign
        ``--srcmasksign``. Which values pass: the size's (``abs``), above, or below 0.
    srcmaskframe
        ``--srcmaskframe``. The frame of those values (0).
    reg
        ``--reg``. The transform of the volumes, a registration; the method is the volume's then.
    xfm
        ``--xfm``. The same, by a transform between scanner coordinates.
    xfm_invert
        ``--xfm-invert``. Its inverse.
    to_scanner
        ``--to-scanner``. Writes the positions in scanner coordinates, by this volume.
    to_tkr
        ``--to-tkr``. Takes the label's positions from this volume's scanner coordinates to
        FreeSurfer's surface coordinates first.
    scanner
        ``--scanner``. Says in the file that the positions are scanner coordinates.
    outmask
        ``--outmask``. 1 at the target label's vertices, 0 elsewhere. ``True``: in memory.
    outstat
        ``--outstat``. The label's values at its vertices. ``True``: in memory.
    sample
        ``--sample``. Fills the label up on this surface.
    paint
        ``--paint``. Finds each point's nearest vertex on this surface, up to so many mm away,
        instead of the spheres'.
    dminmin
        ``--dminmin``. With ``paint``, the vertex nearest to any point. ``True``: in memory.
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
    MriLabel2labelResult
        The label on the target (``output``). A failure raises :class:`RuntimeError` with the
        program's messages.
    """
    return _engine.call(PROGRAM, MriLabel2labelResult, locals())
