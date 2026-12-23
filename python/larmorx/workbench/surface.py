# SPDX-License-Identifier: Apache-2.0
"""``wb_command``'s commands on surface files."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import replace

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName
from larmorx.image import Image
from larmorx.workbench._files import Affine, MetricLike, PathLike, Surface, SurfaceLike
from larmorx.workbench._run import Call
from larmorx.workbench.metric import ResamplingMethod, area_options

__all__ = [
    "surface_affine_regression",
    "surface_apply_affine",
    "surface_apply_warpfield",
    "surface_modify_sphere",
    "surface_resample",
    "surface_sphere_project_unproject",
]


def surface_affine_regression(
    source: SurfaceLike,
    target: SurfaceLike,
    *,
    out: PathLike | None = None,
    n_threads: int = 0,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Affine:
    """``wb_command -surface-affine-regression``: the affine that brings the vertices of one surface
    nearest to another's of the same mesh, by least squares.

    ``source`` and ``target`` are files or :class:`Surface` objects; the result goes from
    millimetres to millimetres (:func:`surface_apply_affine` takes it), its numbers with ten
    decimals, as the program writes them. It shrinks the source a little when the two do not match
    exactly. ``out``: also writes the text file; the other options as in
    :func:`larmorx.workbench.metric_mask`."""
    call = Call(implementation, upstream_defects, n_threads, True)
    with call.folder():
        args = [
            call.surface(source, "in.surf.gii"),
            call.surface(target, "target.surf.gii"),
            "out.txt",
        ]
        call.run("surface-affine-regression", args)
        matrix = np.loadtxt(call.keep("out.txt", out), ndmin=2)
    return Affine(matrix, call.implementation, call.log)


def surface_apply_warpfield(
    surface: SurfaceLike,
    warpfield: PathLike | Image,
    *,
    fnirt_forward: PathLike | None = None,
    out: PathLike | None = None,
    provenance: bool = True,
    n_threads: int = 0,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Surface:
    """``wb_command -surface-apply-warpfield``: a surface with each vertex moved by a field of
    displacements.

    ``warpfield``: a NIfTI file or a :class:`larmorx.Image` of three maps, the displacements in
    millimetres along x, y and z. A surface needs the *inverse* of the field that moves the volume it
    lies in. ``fnirt_forward``: the field is FNIRT's, and this is the file of the forward one, whose
    header says what its numbers mean. A vertex outside the field is an error. The other options as
    in :func:`larmorx.workbench.metric_mask`."""
    call = Call(implementation, upstream_defects, n_threads, provenance)
    with call.folder():
        args = [
            call.surface(surface, "in.surf.gii"),
            call.volume(warpfield, "warp.nii"),
            "out.surf.gii",
        ]
        if fnirt_forward is not None:
            args += ["-fnirt", call.path(fnirt_forward)]
        call.run("surface-apply-warpfield", args)
        result = Surface.load(call.keep("out.surf.gii", out))
    return replace(result, implementation=call.implementation, log=call.log)


def surface_modify_sphere(
    sphere: SurfaceLike,
    radius: float,
    *,
    recenter: bool = False,
    out: PathLike | None = None,
    provenance: bool = True,
    n_threads: int = 0,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Surface:
    """``wb_command -surface-modify-sphere``: a sphere with every vertex at one distance (``radius``,
    in millimetres) from the origin. ``recenter``: the middle of its bounding box goes to the origin
    first. The other options as in :func:`larmorx.workbench.metric_mask`."""
    call = Call(implementation, upstream_defects, n_threads, provenance)
    with call.folder():
        args = [call.surface(sphere, "in.surf.gii"), repr(float(radius)), "out.surf.gii"]
        call.run("surface-modify-sphere", args + ["-recenter"] * recenter)
        result = Surface.load(call.keep("out.surf.gii", out))
    return replace(result, implementation=call.implementation, log=call.log)


def surface_resample(
    surface: SurfaceLike,
    current_sphere: SurfaceLike,
    new_sphere: SurfaceLike,
    method: ResamplingMethod = "BARYCENTRIC",
    *,
    area_surfs: tuple[SurfaceLike, SurfaceLike] | None = None,
    area_metrics: tuple[MetricLike, MetricLike] | None = None,
    bypass_sphere_check: bool = False,
    out: PathLike | None = None,
    provenance: bool = True,
    n_threads: int = 0,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Surface:
    """``wb_command -surface-resample``: a surface taken to another mesh over two spheres in register.

    ``current_sphere`` has the surface's mesh, ``new_sphere`` the mesh to go to; Workbench recommends
    ``"BARYCENTRIC"`` for surfaces. The other options as in
    :func:`larmorx.workbench.metric_resample`."""
    call = Call(implementation, upstream_defects, n_threads, provenance)
    with call.folder():
        args = [
            call.surface(surface, "in.surf.gii"),
            call.surface(current_sphere, "current.surf.gii"),
            call.surface(new_sphere, "new.surf.gii"),
            method,
            "out.surf.gii",
            *area_options(call, area_surfs, area_metrics),
        ]
        call.run("surface-resample", args + ["-bypass-sphere-check"] * bypass_sphere_check)
        result = Surface.load(call.keep("out.surf.gii", out))
    return replace(result, implementation=call.implementation, log=call.log)


def surface_apply_affine(
    surface: SurfaceLike,
    affine: PathLike | Affine | np.ndarray,
    *,
    flirt: tuple[PathLike, PathLike] | None = None,
    out: PathLike | None = None,
    provenance: bool = True,
    n_threads: int = 0,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Surface:
    """``wb_command -surface-apply-affine``: a surface moved by an affine transform.

    ``surface`` is a file or a :class:`Surface`; ``affine`` a text file of three or four rows of four
    numbers, an :class:`Affine`, or an array of 3 x 4 or 4 x 4: from millimetres to millimetres (NIfTI's world
    coordinates), or, with ``flirt=(source, target)``, the matrix FSL's FLIRT made between these two
    volumes. ``out``: also writes the result to this file; the other options as in
    :func:`larmorx.workbench.metric_mask`."""
    call = Call(implementation, upstream_defects, n_threads, provenance)
    with call.folder():
        args = [call.surface(surface, "in.surf.gii")]
        if isinstance(affine, Affine):
            affine = affine.matrix
        if isinstance(affine, np.ndarray):
            args.append(call.text(_affine_text(affine), "affine.txt"))
        else:
            args.append(call.path(affine))
        args.append("out.surf.gii")
        if flirt is not None:
            source, target = flirt
            args += ["-flirt", call.path(source), call.path(target)]
        call.run("surface-apply-affine", args)
        result = Surface.load(call.keep("out.surf.gii", out))
    return replace(result, implementation=call.implementation, log=call.log)


def surface_sphere_project_unproject(
    sphere_in: SurfaceLike,
    sphere_project_to: SurfaceLike,
    sphere_unproject_from: SurfaceLike,
    *,
    out: PathLike | None = None,
    provenance: bool = True,
    n_threads: int = 0,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Surface:
    """``wb_command -surface-sphere-project-unproject``: a sphere moved as a registration moves
    another one.

    The registration is a pair of spheres of one mesh: ``sphere_project_to`` before it, aligned with
    ``sphere_in``, and ``sphere_unproject_from`` after it. Each vertex of ``sphere_in`` goes where
    the triangle of ``sphere_project_to`` nearest to it went. All three are files or
    :class:`Surface` objects, spheres around the origin of any radius; the result is
    ``sphere_in``'s mesh at a radius of 100 mm, with ``sphere_unproject_from``'s structure. The
    other options as in :func:`larmorx.workbench.metric_mask`."""
    call = Call(implementation, upstream_defects, n_threads, provenance)
    with call.folder():
        args = [
            call.surface(sphere_in, "in.surf.gii"),
            call.surface(sphere_project_to, "to.surf.gii"),
            call.surface(sphere_unproject_from, "from.surf.gii"),
            "out.surf.gii",
        ]
        call.run("surface-sphere-project-unproject", args)
        result = Surface.load(call.keep("out.surf.gii", out))
    return replace(result, implementation=call.implementation, log=call.log)


def _affine_text(affine: np.ndarray) -> str:
    """The matrix as text, each number as the 32-bit one the program computes with."""
    values = np.asarray(affine, dtype=float)
    if values.shape not in ((3, 4), (4, 4)):
        raise ValueError(f"an affine has 3 x 4 or 4 x 4 numbers, not the shape {values.shape}")
    if not np.isfinite(values).all():
        raise ValueError("an affine must be finite")
    rows: list[Sequence[float]] = values.tolist()
    return "".join(" ".join(repr(x) for x in r) + "\n" for r in rows)
