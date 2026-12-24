# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_vol2surf.toml: edit that.
"""``lx.freesurfer.mri_vol2surf``: FreeSurfer 8.2.0's ``mri_vol2surf``."""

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
    PathLike,
    Program,
    ProgramResult,
    TransformLike,
    VolumeLike,
)
from larmorx.image import Image

__all__ = ["MriVol2surfResult", "mri_vol2surf"]

PROGRAM = Program(
    "mri_vol2surf",
    (
        Argument("volume", "--mov", "volume", main=True),
        Argument("hemisphere", "--hemi", "str", main=True, choices=("lh", "rh")),
        Argument("output", "--o", "overlay", out=True, main=True),
        Argument("reg", "--reg", "transform"),
        Argument("regheader", "--regheader", "str"),
        Argument("ref", "--ref", "str"),
        Argument("mni152reg", "--mni152reg", "flag"),
        Argument("rot", "--rot", "float float float"),
        Argument("trans", "--trans", "float float float"),
        Argument("srcsubject", "--srcsubject", "str"),
        Argument("surf", "--surf", "str"),
        Argument("inflated", "--inflated", "flag"),
        Argument("projfrac", "--projfrac", "float"),
        Argument("projdist", "--projdist", "float"),
        Argument("projfrac_avg", "--projfrac-avg", "float float float"),
        Argument("projfrac_max", "--projfrac-max", "float float float"),
        Argument("projdist_avg", "--projdist-avg", "float float float"),
        Argument("projdist_max", "--projdist-max", "float float float"),
        Argument("thickness", "--thickness", "str"),
        Argument("projopt", "--projopt", "str"),
        Argument("interp", "--interp", "str", choices=("nearest", "trilinear", "sinc", "cubic")),
        Argument("float2int", "--float2int", "str", choices=("round", "floor", "tkreg")),
        Argument("fixtkreg", "--fixtkreg", "flag", off="--nofixtkreg"),
        Argument("use_new", "--use-new", "flag"),
        Argument("voxel_shift_map", "--vsm", "volume"),
        Argument("vsm_pedir", "--vsm-pedir", "int"),
        Argument("vsm_reg", "--vsm-reg", "file"),
        Argument("fwhm", "--fwhm", "float"),
        Argument("surf_fwhm", "--surf-fwhm", "float"),
        Argument("trgsubject", "--trgsubject", "str"),
        Argument("icoorder", "--icoorder", "int"),
        Argument("surfreg", "--surfreg", "str"),
        Argument("mapmethod", "--mapmethod", "str", choices=("nnfr", "nnf")),
        Argument("hash", "--hash", "flag", off="--nohash"),
        Argument("cortex", "--cortex", "flag"),
        Argument("mask", "--mask", "label"),
        Argument("frame", "--frame", "int"),
        Argument("scale", "--scale", "float"),
        Argument("out_type", "--out_type", "str"),
        Argument("src_type", "--src_type", "str"),
        Argument("default_type", "--default_type", "str"),
        Argument("reshape", "--reshape", "flag", off="--noreshape"),
        Argument("reshape3d", "--reshape3d", "flag"),
        Argument("rf", "--rf", "int"),
        Argument("rft", "--rft", "int"),
        Argument("voxel_hits", "--srchit", "volume", out=True),
        Argument("srchit_type", "--srchit_type", "str"),
        Argument("nvox", "--nvox", "text", out=True),
        Argument("srchits", "--srchits", "file"),
        Argument("trghits", "--trghits", "file"),
        Argument("srcsynth", "--srcsynth", "int"),
        Argument("srcsynth_index", "--srcsynth-index", "flag"),
        Argument("seedfile", "--seedfile", "file"),
        Argument("copy_ctab", "--copy-ctab", "flag"),
        Argument("vg_thresh", "--vg-thresh", "float"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MriVol2surfResult(ProgramResult):
    """What :func:`mri_vol2surf` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The values.
    voxel_hits
        How many vertices each voxel was read for.
    nvox
        How many voxels were read, as text.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: np.ndarray | Path
    voxel_hits: Image | Path | None
    nvox: str | Path | None


def mri_vol2surf(
    volume: VolumeLike,
    hemisphere: Literal["lh", "rh"],
    output: PathLike | None = None,
    *,
    reg: TransformLike | None = None,
    regheader: str | None = None,
    ref: str | None = None,
    mni152reg: bool = False,
    rot: tuple[float, float, float] | None = None,
    trans: tuple[float, float, float] | None = None,
    srcsubject: str | None = None,
    surf: str | None = None,
    inflated: bool = False,
    projfrac: float | None = None,
    projdist: float | None = None,
    projfrac_avg: tuple[float, float, float] | None = None,
    projfrac_max: tuple[float, float, float] | None = None,
    projdist_avg: tuple[float, float, float] | None = None,
    projdist_max: tuple[float, float, float] | None = None,
    thickness: str | None = None,
    projopt: str | None = None,
    interp: Literal["nearest", "trilinear", "sinc", "cubic"] | None = None,
    float2int: Literal["round", "floor", "tkreg"] | None = None,
    fixtkreg: bool | None = None,
    use_new: bool = False,
    voxel_shift_map: VolumeLike | None = None,
    vsm_pedir: int | None = None,
    vsm_reg: PathLike | None = None,
    fwhm: float | None = None,
    surf_fwhm: float | None = None,
    trgsubject: str | None = None,
    icoorder: int | None = None,
    surfreg: str | None = None,
    mapmethod: Literal["nnfr", "nnf"] | None = None,
    hash: bool | None = None,
    cortex: bool = False,
    mask: LabelLike | None = None,
    frame: int | None = None,
    scale: float | None = None,
    out_type: str | None = None,
    src_type: str | None = None,
    default_type: str | None = None,
    reshape: bool | None = None,
    reshape3d: bool = False,
    rf: int | None = None,
    rft: int | None = None,
    voxel_hits: PathLike | bool = False,
    srchit_type: str | None = None,
    nvox: PathLike | bool = False,
    srchits: PathLike | None = None,
    trghits: PathLike | None = None,
    srcsynth: int | None = None,
    srcsynth_index: bool = False,
    seedfile: PathLike | None = None,
    copy_ctab: bool = False,
    vg_thresh: float | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MriVol2surfResult:
    """FreeSurfer's ``mri_vol2surf``: reads a volume at the vertices of a subject's surface, or along
    their normals, on that subject's surface or another's.

    Each vertex, or points between the white and pial surfaces on its normal, is taken through the
    registration into the volume, and the volume's value there is the vertex's; several points are
    averaged, or their largest value taken. The values may then move to the vertices of another
    subject or of ``fsaverage``.

    fMRIPrep samples every functional series with it, recon-all the intensities on both sides of the
    white surface (inside ``pctsurfcon``).

    Parameters
    ----------
    volume
        ``--mov``. The volume.
    hemisphere
        ``--hemi``. The hemisphere.
    output
        ``--o``. The values. Without a name it comes back in memory.
    reg
        ``--reg``. The registration from the volume to the subject's anatomy: a ``register.dat``, or
        a transform in either direction. This or ``regheader`` is needed.
    regheader
        ``--regheader``. The subject, whose scanner coordinates and the volume's are taken as the
        same.
    ref
        ``--ref``. That subject's volume (``orig.mgz``).
    mni152reg
        ``--mni152reg``. The registration of MNI152's 2 mm template to ``fsaverage``, from
        FreeSurfer's folder.
    rot
        ``--rot``. Rotations applied after the registration, in degrees.
    trans
        ``--trans``. Translations applied after it, in mm.
    srcsubject
        ``--srcsubject``. The subject, instead of the one the registration names.
    surf
        ``--surf``. The surface, by its name in the subject's folder (``white``).
    inflated
        ``--inflated``. The inflated surface.
    projfrac
        ``--projfrac``. Reads at this part of the thickness along the normal.
    projdist
        ``--projdist``. Reads at this distance along the normal, in mm.
    projfrac_avg
        ``--projfrac-avg``. Averages the points from the first to the second part of the thickness,
        in steps of the third.
    projfrac_max
        ``--projfrac-max``. The largest value of those points.
    projdist_avg
        ``--projdist-avg``. Averages the points from the first to the second distance, in steps of
        the third.
    projdist_max
        ``--projdist-max``. The largest value of those.
    thickness
        ``--thickness``. The thickness, by its name in the subject's folder (``thickness``).
    projopt
        ``--projopt``. The gray matter's value by least squares from the voxels' parts of gray and
        white matter: the name's beginning of the volumes of those parts.
    interp
        ``--interp``. How a value between voxels is made (``nearest``).
    float2int
        ``--float2int``. How a point becomes a voxel (``round``).
    fixtkreg
        ``--fixtkreg``, ``--nofixtkreg``. Mends a registration made for ``tkreg``'s way (it does).
    use_new
        ``--use-new``. The second way to read the volume, which knows voxel-shift maps.
    voxel_shift_map
        ``--vsm``. A voxel-shift map: the volume's distortion is corrected while it is read.
    vsm_pedir
        ``--vsm-pedir``. The axis of that map: 1, 2 (it is) or 3, negative for the other direction.
    vsm_reg
        ``--vsm-reg``. The registration of that map to the volume.
    fwhm
        ``--fwhm``. The volume is smoothed first, by so many mm.
    surf_fwhm
        ``--surf-fwhm``. The values are smoothed on the surface, by so many mm.
    trgsubject
        ``--trgsubject``. The subject whose vertices get the values (``fsaverage``), or ``ico`` for
        an icosahedron.
    icoorder
        ``--icoorder``. The order of that icosahedron (7: 163842 vertices).
    surfreg
        ``--surfreg``. The registration of the two subjects' surfaces (``sphere.reg``).
    mapmethod
        ``--mapmethod``. Whether every vertex of the source counts (``nnfr``, it does) or each
        target takes its nearest alone (``nnf``).
    hash
        ``--hash``, ``--nohash``. Finds the nearest vertices with a table (it does).
    cortex
        ``--cortex``. 0 outside the cortex.
    mask
        ``--mask``. 0 outside this label.
    frame
        ``--frame``. One frame of the volume alone.
    scale
        ``--scale``. Every value times this number.
    out_type
        ``--out_type``. The output's format, when its name does not say it (``paint``: a paint
        file).
    src_type
        ``--src_type``. The volume's format, when its name does not say it.
    default_type
        ``--default_type``. The format of names that say nothing.
    reshape
        ``--reshape``, ``--noreshape``. Gives the output several columns and slices, for formats
        that hold no long rows.
    reshape3d
        ``--reshape3d``. The shape 42 x 47 x 83, for the 163842 vertices of ``fsaverage``.
    rf
        ``--rf``. The slices of that shape.
    rft
        ``--rft``. About so many slices (20).
    voxel_hits
        ``--srchit``. How many vertices each voxel was read for. ``True``: in memory.
    srchit_type
        ``--srchit_type``. The format of that volume.
    nvox
        ``--nvox``. How many voxels were read, as text. ``True``: in memory.
    srchits
        ``--srchits``. How many target vertices each source vertex gave its value to, as a paint
        file.
    trghits
        ``--trghits``. How many source vertices each target vertex got a value from, as a paint
        file.
    srcsynth
        ``--srcsynth``. Noise from this seed instead of the volume's values.
    srcsynth_index
        ``--srcsynth-index``. The voxels' numbers instead of the volume's values.
    seedfile
        ``--seedfile``. The seed is written to this file.
    copy_ctab
        ``--copy-ctab``. The output gets the volume's colour table.
    vg_thresh
        ``--vg-thresh``. How far two volumes' geometries may differ and count as the same (0.001).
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
    MriVol2surfResult
        One value a vertex (``output``): an array ``(vertices,)``, or ``(vertices, frames)`` of a
        series. A name in ``.gii`` or ``.mgh`` gives that format. A failure raises
        :class:`RuntimeError` with the program's messages.
    """
    return _engine.call(PROGRAM, MriVol2surfResult, locals())
