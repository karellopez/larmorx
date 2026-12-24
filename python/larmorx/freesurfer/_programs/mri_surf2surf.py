# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_surf2surf.toml: edit that.
"""``lx.freesurfer.mri_surf2surf``: FreeSurfer 8.2.0's ``mri_surf2surf``."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Literal

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import (
    AnnotationLike,
    Argument,
    LabelLike,
    OverlayLike,
    PathLike,
    Program,
    ProgramResult,
    VolumeLike,
)

__all__ = ["MriSurf2surfResult", "mri_surf2surf"]

PROGRAM = Program(
    "mri_surf2surf",
    (
        Argument("srcsubject", "--srcsubject", "str"),
        Argument("trgsubject", "--trgsubject", "str"),
        Argument("hemisphere", "--hemi", "str", choices=("lh", "rh")),
        Argument("output", "--tval", "overlay", out=True, main=True),
        Argument("sval", "--sval", "overlay"),
        Argument("sfmt", "--sfmt", "str"),
        Argument("sval_xyz", "--sval-xyz", "str"),
        Argument("sval_tal_xyz", "--sval-tal-xyz", "str"),
        Argument("sval_nxyz", "--sval-nxyz", "str"),
        Argument("sval_area", "--sval-area", "str"),
        Argument("sval_rip", "--sval-rip", "str"),
        Argument("sval_annot", "--sval-annot", "annotation"),
        Argument("tval_xyz", "--tval-xyz", "volume"),
        Argument("subject", "--s", "str"),
        Argument("srchemi", "--srchemi", "str"),
        Argument("trghemi", "--trghemi", "str"),
        Argument("srcicoorder", "--srcicoorder", "int"),
        Argument("trgicoorder", "--trgicoorder", "int"),
        Argument("surfreg", "--surfreg", "str"),
        Argument("srcsurfreg", "--srcsurfreg", "str"),
        Argument("trgsurfreg", "--trgsurfreg", "str"),
        Argument("dual_hemi", "--dual-hemi", "flag"),
        Argument("projfrac", "--projfrac", "str float"),
        Argument("projabs", "--projabs", "str float"),
        Argument("reg", "--reg", "file*"),
        Argument("reg_inv", "--reg-inv", "file"),
        Argument("reg_inv_lrrev", "--reg-inv-lrrev", "file"),
        Argument("mul", "--mul", "float"),
        Argument("div", "--div", "float"),
        Argument("synth", "--synth", "flag"),
        Argument("seed", "--seed", "int"),
        Argument("ones", "--ones", "flag"),
        Argument("norm_var", "--norm-var", "flag"),
        Argument("fwhm_src", "--fwhm-src", "float"),
        Argument("fwhm", "--fwhm", "float"),
        Argument("nsmooth_in", "--nsmooth-in", "int"),
        Argument("nsmooth_out", "--nsmooth-out", "int"),
        Argument("label_src", "--label-src", "label"),
        Argument("label_trg", "--label-trg", "label"),
        Argument("label_invert", "--label-invert", "flag"),
        Argument("cortex", "--cortex", "flag", off="--no-cortex"),
        Argument("prune", "--prune", "flag", off="--no-prune"),
        Argument("prune_thr", "--prune_thr", "float"),
        Argument("mapmethod", "--mapmethod", "str", choices=("nnfr", "nnf")),
        Argument("jac", "--jac", "flag"),
        Argument("hash", "--hash", "flag", off="--nohash"),
        Argument("new", "--new", "flag", off="--old"),
        Argument("srchits", "--srchits", "file"),
        Argument("srcdist", "--srcdist", "file"),
        Argument("trghits", "--trghits", "file"),
        Argument("trgdist", "--trgdist", "overlay", out=True),
        Argument("vtxmap", "--vtxmap", "text", out=True),
        Argument("tfmt", "--tfmt", "str"),
        Argument("frame", "--frame", "int"),
        Argument("reshape", "--reshape", "flag", off="--noreshape"),
        Argument("reshape_factor", "--reshape-factor", "int"),
        Argument("reshape3d", "--reshape3d", "flag"),
        Argument("split", "--split", "flag"),
        Argument("no_rev_face_order", "--no-rev-face-order", "flag"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriSurf2surfResult(ProgramResult):
    """What :func:`mri_surf2surf` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The values on the target.
    trgdist
        How far the nearest vertex was, for the target's vertices; with ``new=False``.
    vtxmap
        Each target vertex and the source vertex it got its value from, as text; with ``new=False``.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: np.ndarray | Path
    trgdist: np.ndarray | Path | None
    vtxmap: str | Path | None


def mri_surf2surf(
    srcsubject: str | None = None,
    trgsubject: str | None = None,
    hemisphere: Literal["lh", "rh"] | None = None,
    output: PathLike | None = None,
    *,
    sval: OverlayLike | None = None,
    sfmt: str | None = None,
    sval_xyz: str | None = None,
    sval_tal_xyz: str | None = None,
    sval_nxyz: str | None = None,
    sval_area: str | None = None,
    sval_rip: str | None = None,
    sval_annot: AnnotationLike | None = None,
    tval_xyz: VolumeLike | None = None,
    subject: str | None = None,
    srchemi: str | None = None,
    trghemi: str | None = None,
    srcicoorder: int | None = None,
    trgicoorder: int | None = None,
    surfreg: str | None = None,
    srcsurfreg: str | None = None,
    trgsurfreg: str | None = None,
    dual_hemi: bool = False,
    projfrac: tuple[str, float] | None = None,
    projabs: tuple[str, float] | None = None,
    reg: Sequence[PathLike] | None = None,
    reg_inv: PathLike | None = None,
    reg_inv_lrrev: PathLike | None = None,
    mul: float | None = None,
    div: float | None = None,
    synth: bool = False,
    seed: int | None = None,
    ones: bool = False,
    norm_var: bool = False,
    fwhm_src: float | None = None,
    fwhm: float | None = None,
    nsmooth_in: int | None = None,
    nsmooth_out: int | None = None,
    label_src: LabelLike | None = None,
    label_trg: LabelLike | None = None,
    label_invert: bool = False,
    cortex: bool | None = None,
    prune: bool | None = None,
    prune_thr: float | None = None,
    mapmethod: Literal["nnfr", "nnf"] | None = None,
    jac: bool = False,
    hash: bool | None = None,
    new: bool | None = None,
    srchits: PathLike | None = None,
    srcdist: PathLike | None = None,
    trghits: PathLike | None = None,
    trgdist: PathLike | bool = False,
    vtxmap: PathLike | bool = False,
    tfmt: str | None = None,
    frame: int | None = None,
    reshape: bool | None = None,
    reshape_factor: int | None = None,
    reshape3d: bool = False,
    split: bool = False,
    no_rev_face_order: bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriSurf2surfResult:
    """FreeSurfer's ``mri_surf2surf``: takes values that belong to the vertices of one subject's
    surface to the vertices of another's, by the two spheres that recon-all registered.

    Each target vertex gets the value of the source vertex nearest to it on the registered spheres;
    source vertices that are nearest to none are averaged in (``nnfr``). The values can be smoothed
    or masked on the way. They may also be what a surface itself holds: its positions, its normals,
    or an annotation.

    ``bbregister`` measures with it how far two registrations move the white surface apart.

    Parameters
    ----------
    srcsubject
        ``--srcsubject``. The subject the values are of, or ``ico`` for an icosahedron.
    trgsubject
        ``--trgsubject``. The subject whose vertices get them, or ``ico``.
    hemisphere
        ``--hemi``. The hemisphere.
    output
        ``--tval``. The values on the target. Without a name it comes back in memory.
    sval
        ``--sval``. The values: a volume with a voxel a vertex, a file of one value a vertex with
        ``sfmt``, or an array.
    sfmt
        ``--sfmt``. That file's format, when its name does not say it: ``curv`` for ``lh.thickness``
        and its like, which is then looked for in the subject's folder too.
    sval_xyz
        ``--sval-xyz``. Takes the positions of this surface of the source subject (``white``).
    sval_tal_xyz
        ``--sval-tal-xyz``. The same in Talairach space.
    sval_nxyz
        ``--sval-nxyz``. Takes that surface's normals.
    sval_area
        ``--sval-area``. Takes the area at each vertex.
    sval_rip
        ``--sval-rip``. Takes the marks of vertices that are cut away.
    sval_annot
        ``--sval-annot``. Takes an annotation, by its name in the subject's folder (``aparc.annot``)
        or as a file: the nearest vertex's region.
    tval_xyz
        ``--tval-xyz``. Writes the positions as a surface, with this volume's geometry.
    subject
        ``--s``. One subject for both.
    srchemi
        ``--srchemi``. The source's hemisphere, when it is another.
    trghemi
        ``--trghemi``. The target's.
    srcicoorder
        ``--srcicoorder``. The order of the source's icosahedron.
    trgicoorder
        ``--trgicoorder``. The order of the target's.
    surfreg
        ``--surfreg``. The registered spheres' name (``sphere.reg``).
    srcsurfreg
        ``--srcsurfreg``. The source's, when it is another.
    trgsurfreg
        ``--trgsurfreg``. The target's.
    dual_hemi
        ``--dual-hemi``. The source's sphere is the one registered across the hemispheres
        (``lh.rh.sphere.reg``).
    projfrac
        ``--projfrac``. Moves the positions along the normals by a part of the thickness: its name,
        and the part.
    projabs
        ``--projabs``. Moves them by a distance: a name that is not read, and mm.
    reg
        ``--reg``. A registration that the positions are taken through, and the volume it is of
        where the file does not name it.
    reg_inv
        ``--reg-inv``. The same, the other way round.
    reg_inv_lrrev
        ``--reg-inv-lrrev``. The same with left and right exchanged.
    mul
        ``--mul``. Every value times this number.
    div
        ``--div``. Every value divided by it.
    synth
        ``--synth``. Noise instead of the values.
    seed
        ``--seed``. The seed of that noise.
    ones
        ``--ones``. 1 instead of every value.
    norm_var
        ``--norm-var``. Divides the noise by its standard deviation after the smoothing.
    fwhm_src
        ``--fwhm-src``. Smooths on the source's surface, by so many mm.
    fwhm
        ``--fwhm``. Smooths on the target's surface, by so many mm.
    nsmooth_in
        ``--nsmooth-in``. Smooths on the source's surface by averaging neighbours so many times.
    nsmooth_out
        ``--nsmooth-out``. The same on the target's.
    label_src
        ``--label-src``. Only the vertices of this label of the source count.
    label_trg
        ``--label-trg``. 0 outside this label of the target.
    label_invert
        ``--label-invert``. The vertices outside those labels instead.
    cortex
        ``--cortex``, ``--no-cortex``. The labels of the cortex, for both.
    prune
        ``--prune``, ``--no-prune``. Leaves vertices that are 0 in the source out of the smoothing.
    prune_thr
        ``--prune_thr``. What counts as 0 for that.
    mapmethod
        ``--mapmethod``. Whether every vertex of the source counts (``nnfr``, it does) or each
        target takes its nearest alone (``nnf``).
    jac
        ``--jac``. Shares each value over the vertices it goes to, so that the sum stays (for areas
        and volumes).
    hash
        ``--hash``, ``--nohash``. Finds the nearest vertices with a table (it does).
    new
        ``--new``, ``--old``. The newer program for the mapping (it is).
    srchits
        ``--srchits``. How many target vertices each source vertex gave its value to, as a paint
        file; with ``new=False``.
    srcdist
        ``--srcdist``. How far the nearest vertex was, for the source's vertices, as a paint file;
        with ``new=False``.
    trghits
        ``--trghits``. How many source vertices each target vertex got a value from, as a paint
        file; with ``new=False``.
    trgdist
        ``--trgdist``. How far the nearest vertex was, for the target's vertices; with
        ``new=False``. ``True``: in memory.
    vtxmap
        ``--vtxmap``. Each target vertex and the source vertex it got its value from, as text; with
        ``new=False``. ``True``: in memory.
    tfmt
        ``--tfmt``. The output's format, when its name does not say it (``curv``: one value a
        vertex, into the subject's folder).
    frame
        ``--frame``. One frame of the values alone.
    reshape
        ``--reshape``, ``--noreshape``. Gives the output several columns and slices, for formats
        that hold no long rows.
    reshape_factor
        ``--reshape-factor``. About so many slices (6).
    reshape3d
        ``--reshape3d``. The shape 42 x 47 x 83, for the 163842 vertices of ``fsaverage``.
    split
        ``--split``. Each frame into a file of its own (``<output>0000.<ending>`` and on), and no
        ``output``.
    no_rev_face_order
        ``--no-rev-face-order``. Does not turn the triangles when positions go through a transform
        that exchanges left and right.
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
    MriSurf2surfResult
        One value a vertex (``output``): an array ``(vertices,)``, or ``(vertices, frames)``. A
        surface (``sval_xyz`` with ``tval_xyz``) or an annotation (``sval_annot``) needs a name for
        ``output``. A failure raises :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriSurf2surfResult, locals())
