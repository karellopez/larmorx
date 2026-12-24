# SPDX-License-Identifier: Apache-2.0
"""``wb_command -volume-to-surface-mapping``."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Literal

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName
from larmorx.image import Image
from larmorx.workbench._files import Metric, MetricLike, PathLike, SurfaceLike
from larmorx.workbench._run import Call
from larmorx.workbench.volume import held

__all__ = [
    "Interpolation",
    "MappedMetric",
    "MyelinStyle",
    "RibbonConstrained",
    "VoxelWeights",
    "volume_to_surface_mapping",
]

#: How a volume's value at a place is found: from the eight voxels around it, by cubic splines, or the
#: value of the voxel it lies in.
Interpolation = Literal["trilinear", "cubic", "enclosing"]
_NAMES = {"trilinear": "TRILINEAR", "cubic": "CUBIC", "enclosing": "ENCLOSING_VOXEL"}


@dataclass(frozen=True, eq=False)
class RibbonConstrained:
    """The mean of the voxels in the column of cortex around each vertex, each weighted by the part of
    it inside the column: the method for cortical data.

    ``inner`` and ``outer`` are the two sides of the ribbon, with the mapped surface's mesh (white and
    pial)."""

    inner: SurfaceLike
    outer: SurfaceLike
    #: Only voxels where this volume is above 0 count, on the mapped volume's grid.
    volume_roi: PathLike | Image | None = None
    #: Its values are weights.
    weighted: bool = False
    #: Vertices whose column meets no voxel get a value from others up to this many millimetres away
    #: along the surface: a weighted mean, or the nearest one's (``dilate_nearest``).
    dilate_missing: float | None = None
    dilate_nearest: bool = False
    #: A voxel is looked at in this many points along each axis.
    voxel_subdiv: int = 3
    #: Columns that end halfway to the neighbours, without overlap.
    thin_columns: bool = False
    #: A voxel counts less with its distance from the mapped surface: a Gaussian whose sigma is the
    #: cortex's thickness times this.
    gaussian: float | None = None
    #: Values between the voxels at the points inside the column, instead of whole voxels.
    interpolate: Interpolation | None = None


@dataclass(frozen=True, eq=False)
class MyelinStyle:
    """The mean of the ribbon's voxels in a cylinder around each vertex along its normal, as high as the
    cortex is thick and with that radius, weighted by a Gaussian of their distance to the vertex."""

    #: Above 0 in the hemisphere's cortical ribbon, on the mapped volume's grid.
    ribbon_roi: PathLike | Image
    #: The cortex's thickness at each vertex, in millimetres.
    thickness: MetricLike
    #: The Gaussian's sigma in millimetres.
    sigma: float
    #: The box of version 1.2.3 and older, without the cylinder's side.
    legacy_bug: bool = False


@dataclass(frozen=True, eq=False)
class VoxelWeights:
    """A vertex's voxels: ``indices`` (i, j, k from 0, a row each) and ``weights``, six digits each as
    the program writes them."""

    indices: np.ndarray
    weights: np.ndarray


@dataclass(frozen=True, eq=False)
class MappedMetric(Metric):
    """A volume's maps on a surface. What :class:`RibbonConstrained` was asked for besides:
    ``bad_vertices``: 1 where a vertex's column met no voxel; ``weights_volume``: one vertex's weights
    as a volume; ``voxel_weights``: every vertex's."""

    bad_vertices: Metric | None = None
    weights_volume: Image | None = None
    voxel_weights: tuple[VoxelWeights, ...] | None = None


def volume_to_surface_mapping(
    volume: PathLike | Image,
    surface: SurfaceLike,
    method: Interpolation | RibbonConstrained | MyelinStyle,
    *,
    subvolume: int | str | None = None,
    bad_vertices: bool = False,
    weights_of: int | None = None,
    voxel_weights: bool = False,
    out: PathLike | None = None,
    bad_vertices_out: PathLike | None = None,
    provenance: bool = True,
    n_threads: int = 0,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> MappedMetric:
    """``wb_command -volume-to-surface-mapping``: a volume's values on a surface, a column for each map.

    ``volume`` is a NIfTI file or a :class:`larmorx.Image`, ``surface`` a file or a
    :class:`larmorx.workbench.Surface` in the volume's millimetres. ``method``: ``"trilinear"``,
    ``"cubic"`` or ``"enclosing"`` for the value at each vertex, or
    :class:`larmorx.workbench.RibbonConstrained` or :class:`larmorx.workbench.MyelinStyle` with their
    settings. ``subvolume``: only this map, by its number from 1 or by its name. With
    ``RibbonConstrained``: ``bad_vertices``, ``weights_of`` (a vertex, from 0) and ``voxel_weights`` ask
    for the results of these names (the last two not with ``interpolate``). ``out`` and
    ``bad_vertices_out`` also write these files; the other options as in
    :func:`larmorx.workbench.metric_mask`."""
    ribbon = isinstance(method, RibbonConstrained)
    with_bad = bad_vertices or bad_vertices_out is not None
    if not ribbon and (with_bad or weights_of is not None or voxel_weights):
        raise ValueError("bad_vertices, weights_of and voxel_weights belong to RibbonConstrained")
    call = Call(implementation, upstream_defects, n_threads, provenance)
    with call.folder():
        args = [call.volume(volume, "in.nii"), call.surface(surface, "in.surf.gii"), "out.func.gii"]
        if isinstance(method, RibbonConstrained):
            args += _ribbon(call, method)
            if with_bad:
                args += ["-bad-vertices-out", "out.bad.func.gii"]
            if weights_of is not None:
                args += ["-output-weights", str(int(weights_of)), "out.weights.nii"]
            if voxel_weights:
                args += ["-output-weights-text", "out.weights.txt"]
        elif isinstance(method, MyelinStyle):
            args += [
                "-myelin-style",
                call.volume(method.ribbon_roi, "roi.nii"),
                call.metric(method.thickness, "thickness.func.gii"),
                repr(float(method.sigma)),
                *["-legacy-bug"] * method.legacy_bug,
            ]
        elif method in _NAMES:
            args.append(f"-{method}")
        else:
            raise ValueError(
                "method must be 'trilinear', 'cubic', 'enclosing', a RibbonConstrained or a "
                f"MyelinStyle, not {method!r}"
            )
        if subvolume is not None:
            args += ["-subvol-select", str(subvolume)]
        call.run("volume-to-surface-mapping", args)
        result = Metric.load(call.keep("out.func.gii", out))
        bad = None
        if with_bad:
            bad = Metric.load(call.keep("out.bad.func.gii", bad_vertices_out))
        one = None
        if weights_of is not None:
            one = held(call.keep("out.weights.nii", None), call.implementation)
        every = _weights(call.keep("out.weights.txt", None)) if voxel_weights else None
    return MappedMetric(
        result.data,
        result.names,
        result.structure,
        result.metadata,
        call.implementation,
        call.log,
        bad,
        one,
        every,
    )


def _ribbon(call: Call, method: RibbonConstrained) -> list[str]:
    """The arguments of ``-ribbon-constrained``."""
    args = [
        "-ribbon-constrained",
        call.surface(method.inner, "inner.surf.gii"),
        call.surface(method.outer, "outer.surf.gii"),
    ]
    if method.volume_roi is not None:
        args += ["-volume-roi", call.volume(method.volume_roi, "roi.nii")]
        args += ["-weighted"] * method.weighted
    elif method.weighted:
        raise ValueError("weighted needs volume_roi")
    if method.dilate_missing is not None:
        args += ["-dilate-missing", repr(float(method.dilate_missing))]
        args += ["-nearest"] * method.dilate_nearest
    elif method.dilate_nearest:
        raise ValueError("dilate_nearest needs dilate_missing")
    if method.voxel_subdiv != 3:
        args += ["-voxel-subdiv", str(int(method.voxel_subdiv))]
    args += ["-thin-columns"] * method.thin_columns
    if method.gaussian is not None:
        args += ["-gaussian", repr(float(method.gaussian))]
    if method.interpolate is not None:
        if method.interpolate not in _NAMES:
            raise ValueError(f"interpolate must be one of {', '.join(_NAMES)}, not {method.interpolate!r}")  # fmt: skip
        args += ["-interpolate", _NAMES[method.interpolate]]
    return args


def _weights(path: str) -> tuple[VoxelWeights, ...]:
    """The text of every vertex's weights."""
    out = []
    with open(path, encoding="utf-8") as f:
        for line in f:
            fields = np.array([float(x) for x in line.split(",")[2:]]).reshape(-1, 4)
            out.append(VoxelWeights(fields[:, :3].astype(np.int64), fields[:, 3]))
    return tuple(out)
