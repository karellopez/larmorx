# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_fix_topology.toml: edit that.
"""``lx.freesurfer.mris_fix_topology``: FreeSurfer 8.2.0's ``mris_fix_topology``."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
from typing import Literal

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _engine
from larmorx.freesurfer._engine import Also, Argument, PathLike, Program, ProgramResult
from larmorx.freesurfer.formats import Surface

__all__ = ["MrisFixTopologyResult", "mris_fix_topology"]

PROGRAM = Program(
    "mris_fix_topology",
    (
        Argument("genetic", "-ga", "flag"),
        Argument("seed", "-seed", "int"),
        Argument("orig", "-orig", "str"),
        Argument("sphere", "-sphere", "str"),
        Argument("inflated", "-inflated", "str"),
        Argument("out", "-out", "str"),
        Argument("defect_name", "-defect", "str"),
        Argument("suffix", "-suffix", "str"),
        Argument("brain", "-brain", "str"),
        Argument("wm", "-wm", "str"),
        Argument("surf_folder", "-surf", "str"),
        Argument("mgz", "-mgz", "flag", off="-nomgz"),
        Argument("defects_only", "-diagonly", "flag"),
        Argument("correct_defect", "-correct_defect", "int"),
        Argument("smoothing", "-S", "int"),
        Argument("sphere_smooth", "-sphere_smooth", "int"),
        Argument("keep_intersections", "-int", "flag"),
        Argument("intersect", "-intersect", "int"),
        Argument("write_inflated", "-wi", "flag"),
        Argument("add_vertices", "-add", "flag", off="-noadd"),
        Argument("genetic_search", "-genetic", "flag"),
        Argument("optimize", "-optimize", "flag"),
        Argument("random_patches", "-random", "int"),
        Argument("patches", "-patches", "int"),
        Argument("generations", "-generations", "int"),
        Argument("niters", "-niters", "int"),
        Argument("weight_mri", "-mri", "float"),
        Argument("weight_volume", "-unmri", "float"),
        Argument("weight_curv", "-curv", "float"),
        Argument("weight_qcurv", "-qcurv", "float"),
        Argument("volume_resolution", "-vol", "int"),
        Argument("match", "-match", "int"),
        Argument("smooth_patch", "-smooth", "int"),
        Argument("select", "-select", "int"),
        Argument("eliminate", "-eliminate", "int"),
        Argument("keep", "-keep", "int"),
        Argument("ordering", "-variable", "int"),
        Argument("edge_table", "-edge_table", "int"),
        Argument("mappings", "-mappings", "int"),
        Argument("subject", None, "str"),
        Argument("hemisphere", None, "str", choices=("lh", "rh")),
    ),
    also=(
        Also(
            "output",
            "surface",
            "{subjects_dir}/{subject}/{surf_folder|surf}/{hemi}.{out|orig}{suffix|}",
        ),
        Also(
            "defect_labels",
            "values",
            "{subjects_dir}/{subject}/{surf_folder|surf}/{hemi}.{defect_name|defect}_labels",
        ),
    ),
    subjects=True,
)


@dataclass(frozen=True, eq=False, kw_only=True)
class MrisFixTopologyResult(ProgramResult):
    """What :func:`mris_fix_topology` gives. An output that was given a name is its file's ``Path``.

    Attributes
    ----------
    output
        The corrected surface.
    defect_labels
        The number of the defect each vertex of the sphere belongs to, 0 for none.
    log, messages, implementation
        :class:`~larmorx.freesurfer.ProgramResult`'s: what the program printed, and which one ran.
    """

    output: Surface | Path | None
    defect_labels: np.ndarray | Path | None


def mris_fix_topology(
    subject: str,
    hemisphere: Literal["lh", "rh"],
    *,
    genetic: bool = False,
    seed: int | None = None,
    orig: str | None = None,
    sphere: str | None = None,
    inflated: str | None = None,
    out: str | None = None,
    defect_name: str | None = None,
    suffix: str | None = None,
    brain: str | None = None,
    wm: str | None = None,
    surf_folder: str | None = None,
    mgz: bool | None = None,
    defects_only: bool = False,
    correct_defect: int | None = None,
    smoothing: int | None = None,
    sphere_smooth: int | None = None,
    keep_intersections: bool = False,
    intersect: int | None = None,
    write_inflated: bool = False,
    add_vertices: bool | None = None,
    genetic_search: bool = False,
    optimize: bool = False,
    random_patches: int | None = None,
    patches: int | None = None,
    generations: int | None = None,
    niters: int | None = None,
    weight_mri: float | None = None,
    weight_volume: float | None = None,
    weight_curv: float | None = None,
    weight_qcurv: float | None = None,
    volume_resolution: int | None = None,
    match: int | None = None,
    smooth_patch: int | None = None,
    select: int | None = None,
    eliminate: int | None = None,
    keep: int | None = None,
    ordering: int | None = None,
    edge_table: int | None = None,
    mappings: int | None = None,
    subjects_dir: PathLike | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MrisFixTopologyResult:
    """FreeSurfer's ``mris_fix_topology``: removes the holes and handles of a hemisphere's first
    surface, so that it has the topology of a sphere.

    A surface made from voxels has bridges between folds and holes through them, which the cortex
    has not. On the sphere (``?h.qsphere.nofix``) they show as places covered more than once; each
    of these defects is cut out and closed again, by a search among many patches (``genetic``) for
    the one that fits the brain's intensities and its neighbourhood best.

    recon-all runs it once a hemisphere on the subject's folder; ``?h.orig.premesh`` is its result,
    the surface from which the white and the outer surface are placed. A hemisphere takes half a
    minute to several minutes, by its defects.

    Parameters
    ----------
    subject
        The subject's name in the folder of the subjects.
    hemisphere
        The hemisphere.
    genetic
        ``-ga``. The search recon-all uses: patches that inherit from the best ones, generation
        after generation, with its settings.
    seed
        ``-seed``. The seed of the random choices (recon-all: 1234); the clock without it.
    orig
        ``-orig``. The surface that is corrected, by its name (``orig.nofix``).
    sphere
        ``-sphere``. Its sphere's name (``qsphere.nofix``).
    inflated
        ``-inflated``. Its inflated surface's name (``inflated.nofix``).
    out
        ``-out``. The corrected surface's name (``orig``).
    defect_name
        ``-defect``. The first part of the defect files' names (``defect``).
    suffix
        ``-suffix``. Added to the names of the outputs.
    brain
        ``-brain``. The volume of the brain, by its name in the subject's ``mri`` (``brain``).
    wm
        ``-wm``. The volume of the white matter, by its name (``wm``).
    surf_folder
        ``-surf``. The folder of the surfaces in the subject's (``surf``).
    mgz
        ``-mgz``, ``-nomgz``. The volumes' names end in ``.mgz`` (they do).
    defects_only
        ``-diagonly``. Finds the defects, writes their files and ends.
    correct_defect
        ``-correct_defect``. Corrects this defect alone.
    smoothing
        ``-S``. Smooths the corrected parts so many times (5; 0 with ``genetic``).
    sphere_smooth
        ``-sphere_smooth``. Smooths the sphere so many times first (5).
    keep_intersections
        ``-int``. Leaves the faces that cross each other at the end.
    intersect
        ``-intersect``. Says at the end whether faces cross (1), or not (0).
    write_inflated
        ``-wi``. Also writes the corrected inflated surface, under the name of the one it read.
    add_vertices
        ``-add``, ``-noadd``. Adds vertices to large patches (it does; not with ``genetic``).
    genetic_search
        ``-genetic``. That search with the options below as they are.
    optimize
        ``-optimize``. The settings of ``genetic``, whatever the search.
    random_patches
        ``-random``. Another search: so many patches at random.
    patches
        ``-patches``. The patches of a generation (10).
    generations
        ``-generations``. Generations without a better patch before a search ends (10).
    niters
        ``-niters``. Ends a search after so many patches.
    weight_mri
        ``-mri``. The weight of the intensities beside the surface (1).
    weight_volume
        ``-unmri``. The weight of the intensities in a volume around it (1; 10 with ``genetic``).
    weight_curv
        ``-curv``. The weight of the angle to the neighbours (1).
    weight_qcurv
        ``-qcurv``. The weight of the curvature (1).
    volume_resolution
        ``-vol``. The voxels of that volume a millimetre (2 with ``genetic``).
    match
        ``-match``. Moves a patch to the border seen in the image (1), or not (0).
    smooth_patch
        ``-smooth``. How a patch is smoothed: a way from 1 on, or not at all (0).
    select
        ``-select``. Begins the search with patches the sphere suggests (1), or with any (0).
    eliminate
        ``-eliminate``. Leaves out vertices that no good patch uses (1), or keeps them (0).
    keep
        ``-keep``. Keeps every vertex of a defect before the search (1), or not (0).
    ordering
        ``-variable``. How many vertices a patch keeps depends on the order they come in (1), or all
        are kept (0).
    edge_table
        ``-edge_table``. Uses a table of the edges made in advance (1), or not (0).
    mappings
        ``-mappings``. Tries several maps onto the sphere (not 0).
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
    MrisFixTopologyResult
        The files it wrote into the subject's ``surf`` folder: the corrected surface (``output``),
        and which defect each vertex belongs to. A failure raises :class:`RuntimeError` with the
        program's messages.
    """
    return _engine.call(PROGRAM, MrisFixTopologyResult, locals())
