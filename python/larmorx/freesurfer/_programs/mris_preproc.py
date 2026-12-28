# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_preproc.toml: edit that.
"""``lx.freesurfer.mris_preproc``: FreeSurfer 8.2.0's ``mris_preproc``."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Literal

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Argument, PathLike, Program, ProgramResult, VolumeLike

__all__ = ["MrisPreprocResult", "mris_preproc"]

PROGRAM = Program(
    "mris_preproc",
    (
        Argument("subjects", "--s", "str", many=True),
        Argument("hemisphere", "--hemi", "str", choices=("lh", "rh")),
        Argument("meas", "--meas", "str"),
        Argument("output", "--out", "overlay", out=True, main=True),
        Argument("target", "--target", "str"),
        Argument("subjects_file", "--f", "file"),
        Argument("fsgd", "--fsgd", "file"),
        Argument("qdec", "--qdec", "file"),
        Argument("qdec_long", "--qdec-long", "file"),
        Argument("measdir", "--measdir", "str"),
        Argument("surfdir", "--surfdir", "str"),
        Argument("label", "--label", "str"),
        Argument("area", "--area", "str"),
        Argument("tal_xyz", "--tal-xyz", "str"),
        Argument("surface_values", "--is", "file", many=True),
        Argument("srcfmt", "--srcfmt", "str"),
        Argument("volumes", "--iv", "volume file", many=True),
        Argument("projfrac", "--projfrac", "float"),
        Argument("projfrac_max", "--projfrac-max", "float float float"),
        Argument("projfrac_avg", "--projfrac-avg", "float float float"),
        Argument("no_mask_non_cortex", "--no-mask-non-cortex", "flag"),
        Argument("session_file", "--sf", "file"),
        Argument("session_folders", "--df", "file"),
        Argument("analysis", "--analysis", "folder"),
        Argument("contrast", "--contrast", "str"),
        Argument("map", "--map", "str"),
        Argument("cvar", "--cvar", "flag"),
        Argument("offset", "--offset", "flag"),
        Argument("cache_in", "--cache-in", "str"),
        Argument("cache_out", "--cache-out", "str"),
        Argument("cache_out_only", "--cache-out-only", "folder", instead=True),
        Argument("cache_out_update", "--cache-out-update", "folder", instead=True),
        Argument("srchemi", "--srchemi", "str"),
        Argument("trghemi", "--trghemi", "str"),
        Argument("dual_hemi", "--dual-hemi", "flag"),
        Argument("xhemi", "--xhemi", "flag"),
        Argument("xhemi_only", "--xhemi-only", "flag"),
        Argument("surfreg", "--surfreg", "str"),
        Argument("srcsurfreg", "--srcsurfreg", "str"),
        Argument("trgsurfreg", "--trgsurfreg", "str"),
        Argument("jac", "--jac", "flag", off="--no-jac"),
        Argument("etiv", "--etiv", "flag"),
        Argument("fwhm", "--fwhm", "float"),
        Argument("smoothing_steps", "--niters", "int"),
        Argument("fwhm_src", "--fwhm-src", "float"),
        Argument("source_smoothing_steps", "--niters-src", "int"),
        Argument("cortex_only", "--cortex-only", "flag", off="--no-cortex-only"),
        Argument("mean", "--mean", "flag"),
        Argument("std", "--std", "flag"),
        Argument("paired_diff", "--paired-diff", "flag"),
        Argument("paired_diff_norm", "--paired-diff-norm", "flag"),
        Argument("paired_diff_norm1", "--paired-diff-norm1", "flag"),
        Argument("paired_diff_norm2", "--paired-diff-norm2", "flag"),
        Argument("no_prune", "--no-prune", "flag"),
        Argument("mgz", "--mgz", "flag"),
        Argument("reshape", "--reshape", "flag"),
        Argument("synth", "--synth", "flag"),
        Argument("no_hash", "--no-hash", "flag"),
        Argument("tmpdir", "--tmpdir", "folder"),
        Argument("keep_temporary", "--nocleanup", "flag"),
        Argument("log_file", "--log", "file"),
        Argument("nolog", "--nolog", "flag"),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisPreprocResult(ProgramResult):
    """What :func:`mris_preproc` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The group's map.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: np.ndarray | Path


def mris_preproc(
    subjects: Sequence[str] = (),
    output: PathLike | None = None,
    *,
    hemisphere: Literal["lh", "rh"] | None = None,
    meas: str | None = None,
    target: str | None = None,
    subjects_file: PathLike | None = None,
    fsgd: PathLike | None = None,
    qdec: PathLike | None = None,
    qdec_long: PathLike | None = None,
    measdir: str | None = None,
    surfdir: str | None = None,
    label: str | None = None,
    area: str | None = None,
    tal_xyz: str | None = None,
    surface_values: Sequence[PathLike] = (),
    srcfmt: str | None = None,
    volumes: Sequence[tuple[VolumeLike, PathLike]] = (),
    projfrac: float | None = None,
    projfrac_max: tuple[float, float, float] | None = None,
    projfrac_avg: tuple[float, float, float] | None = None,
    no_mask_non_cortex: bool = False,
    session_file: PathLike | None = None,
    session_folders: PathLike | None = None,
    analysis: PathLike | None = None,
    contrast: str | None = None,
    map: str | None = None,
    cvar: bool = False,
    offset: bool = False,
    cache_in: str | None = None,
    cache_out: str | None = None,
    cache_out_only: PathLike | None = None,
    cache_out_update: PathLike | None = None,
    srchemi: str | None = None,
    trghemi: str | None = None,
    dual_hemi: bool = False,
    xhemi: bool = False,
    xhemi_only: bool = False,
    surfreg: str | None = None,
    srcsurfreg: str | None = None,
    trgsurfreg: str | None = None,
    jac: bool | None = None,
    etiv: bool = False,
    fwhm: float | None = None,
    smoothing_steps: int | None = None,
    fwhm_src: float | None = None,
    source_smoothing_steps: int | None = None,
    cortex_only: bool | None = None,
    mean: bool = False,
    std: bool = False,
    paired_diff: bool = False,
    paired_diff_norm: bool = False,
    paired_diff_norm1: bool = False,
    paired_diff_norm2: bool = False,
    no_prune: bool = False,
    mgz: bool = False,
    reshape: bool = False,
    synth: bool = False,
    no_hash: bool = False,
    tmpdir: PathLike | None = None,
    keep_temporary: bool = False,
    log_file: PathLike | None = None,
    nolog: bool = False,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisPreprocResult:
    """FreeSurfer's ``mris_preproc``: takes a map of each subject of a group, such as the thickness of
    the cortex, to a common surface and puts them together in one file, a frame a subject.

    Each subject's values are taken to the common subject's vertices by the registered spheres
    (``mri_surf2surf``), a volume's after it was read at the subject's own surface
    (``mri_vol2surf``); the maps are put one behind the other, or their mean, their spread or the
    differences of pairs is taken (``mri_concat``), and the result is smoothed on the common
    surface. Vertices outside the cortex are 0 and stay out of the smoothing.

    It prepares a group for ``mri_glmfit``. ``recon-all -qcache`` runs it once for each hemisphere
    and measure.

    Parameters
    ----------
    subjects
        ``--s``. The subjects, by the names of their folders, in the order of the frames. As many as
        wanted.
    output
        ``--out``. The group's map. Without a name it comes back in memory.
    hemisphere
        ``--hemi``. The hemisphere.
    meas
        ``--meas``. The measure: a file of the subject's ``surf`` folder without the hemisphere
        (``thickness``, ``area``, ``volume``, ``sulc``).
    target
        ``--target``. The common subject (``fsaverage``). For one whose name does not begin so, the
        subjects' spheres are those registered to it (``<target>.sphere.reg``).
    subjects_file
        ``--f``. A file that names the subjects, as many as it has words.
    fsgd
        ``--fsgd``. A group's descriptor file: the subjects of its lines ``Input``.
    qdec
        ``--qdec``. A table with the subjects in its first column.
    qdec_long
        ``--qdec-long``. The same with a time point and its base in the first two columns: ``<time
        point>.long.<base>``.
    measdir
        ``--measdir``. The folder of the measure in the subject's, when it is not ``surf``.
    surfdir
        ``--surfdir``. The folder of the measure and of the maps kept (``surf``).
    label
        ``--label``. Takes a file of the subject's ``label`` folder, an annotation or a volume of
        codes: each vertex gets the nearest vertex's.
    area
        ``--area``. Takes the area at each vertex of this surface (``white``); the total area stays
        the same.
    tal_xyz
        ``--tal-xyz``. Takes the vertices' positions on this surface in MNI305 space, three frames a
        subject.
    surface_values
        ``--is``. A file of values for each subject, in the subjects' order. As many as wanted.
    srcfmt
        ``--srcfmt``. The format of those files, when their names do not say it (``curv``, ``w``).
    volumes
        ``--iv``. A volume for each subject, and the registration that names the subject. As many as
        wanted.
    projfrac
        ``--projfrac``. Reads the volumes at this part of the thickness (0, the white surface).
    projfrac_max
        ``--projfrac-max``. Takes the largest value along the thickness: from, to, step.
    projfrac_avg
        ``--projfrac-avg``. Takes the mean along the thickness: from, to, step.
    no_mask_non_cortex
        ``--no-mask-non-cortex``. Reads the volumes outside the cortex too.
    session_file
        ``--sf``. FS-FAST's sessions: a file with their names.
    session_folders
        ``--df``. The folders the sessions are in.
    analysis
        ``--analysis``. FS-FAST's analysis.
    contrast
        ``--contrast``. The contrast of that analysis.
    map
        ``--map``. The map of that contrast (``ces``).
    cvar
        ``--cvar``. Takes the contrast's variance (``cesvar``).
    offset
        ``--offset``. Takes the analysis' mean offset (``h-offset``).
    cache_in
        ``--cache-in``. Takes maps that an earlier run kept on the common surface, by the name it
        gave them.
    cache_out
        ``--cache-out``. Keeps each subject's map in its ``surf`` folder under this name, smoothed.
    cache_out_only
        ``--cache-out-only``. Only that; this folder holds the files on the way.
    cache_out_update
        ``--cache-out-update``. Only the maps that are missing.
    srchemi
        ``--srchemi``. The subjects' hemisphere, when it is another.
    trghemi
        ``--trghemi``. The common subject's hemisphere.
    dual_hemi
        ``--dual-hemi``. The subjects' spheres are those registered across the hemispheres
        (``lh.rh.sphere.reg``).
    xhemi
        ``--xhemi``. Each subject and its mirrored self (``<subject>/xhemi``), one after the other.
    xhemi_only
        ``--xhemi-only``. The mirrored ones alone.
    surfreg
        ``--surfreg``. The registered spheres' name (``sphere.reg``).
    srcsurfreg
        ``--srcsurfreg``. The subjects', when it is another.
    trgsurfreg
        ``--trgsurfreg``. The common subject's.
    jac
        ``--jac``, ``--no-jac``. Keeps the total of the values, not their mean (it does for
        ``area``, ``area.mid``, ``area.pial`` and ``volume``).
    etiv
        ``--etiv``. Divides each subject's values by its intracranial volume.
    fwhm
        ``--fwhm``. Smooths the result on the common surface, by so many mm.
    smoothing_steps
        ``--niters``. Smooths it by so many averages with the neighbours instead.
    fwhm_src
        ``--fwhm-src``. Smooths each subject's values on its own surface first, by so many mm.
    source_smoothing_steps
        ``--niters-src``. The same by so many averages.
    cortex_only
        ``--cortex-only``, ``--no-cortex-only``. Only the cortex counts (it does).
    mean
        ``--mean``. The mean of the subjects.
    std
        ``--std``. Their standard deviation.
    paired_diff
        ``--paired-diff``. The first subject less the second, the third less the fourth, and so on.
    paired_diff_norm
        ``--paired-diff-norm``. Those differences over the pair's mean.
    paired_diff_norm1
        ``--paired-diff-norm1``. Over the pair's first.
    paired_diff_norm2
        ``--paired-diff-norm2``. Over its second.
    no_prune
        ``--no-prune``. A vertex that is 0 in one subject keeps the others' values.
    mgz
        ``--mgz``. The files between, and the maps kept, are compressed.
    reshape
        ``--reshape``. The result's vertices are spread over three dimensions.
    synth
        ``--synth``. Noise instead of the values.
    no_hash
        ``--no-hash``. Every vertex compared with every other: slow, the same.
    tmpdir
        ``--tmpdir``. The folder for the files on the way.
    keep_temporary
        ``--nocleanup``. Keeps that folder.
    log_file
        ``--log``. The log's name.
    nolog
        ``--nolog``. No log beside the result.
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
    MrisPreprocResult
        The group's map (``output``): an array ``(vertices, subjects)``; one frame for a mean or a
        spread, one a pair for differences. A failure raises :class:`RuntimeError` with the
        program's messages.
    """
    return _engine.call(PROGRAM, MrisPreprocResult, locals())
