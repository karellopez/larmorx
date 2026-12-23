# SPDX-License-Identifier: Apache-2.0
"""``wb_command``'s commands on surface files."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import replace

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName
from larmorx.workbench._files import PathLike, Surface, SurfaceLike
from larmorx.workbench._run import Call

__all__ = ["surface_apply_affine", "surface_sphere_project_unproject"]


def surface_apply_affine(
    surface: SurfaceLike,
    affine: PathLike | np.ndarray,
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
    numbers, or an array of 3 x 4 or 4 x 4: from millimetres to millimetres (NIfTI's world
    coordinates), or, with ``flirt=(source, target)``, the matrix FSL's FLIRT made between these two
    volumes. ``out``: also writes the result to this file; the other options as in
    :func:`larmorx.workbench.metric_mask`."""
    call = Call(implementation, upstream_defects, n_threads, provenance)
    with call.folder():
        args = [call.surface(surface, "in.surf.gii")]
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
