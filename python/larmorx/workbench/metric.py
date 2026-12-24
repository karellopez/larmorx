# SPDX-License-Identifier: Apache-2.0
"""``wb_command``'s commands on metric files."""

from __future__ import annotations

from dataclasses import dataclass, replace
from typing import Literal

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName
from larmorx.workbench._files import Metric, MetricLike, PathLike, SurfaceLike
from larmorx.workbench._run import Call

__all__ = [
    "DilationMethod",
    "ResampledMetric",
    "ResamplingMethod",
    "metric_dilate",
    "metric_fill_holes",
    "metric_mask",
    "metric_remove_islands",
    "metric_resample",
]

#: How values go to another mesh: ``ADAP_BARY_AREA`` shares each vertex's area out whole, so that
#: all data count when the new mesh is coarser; ``BARYCENTRIC`` takes the nearest triangle's.
ResamplingMethod = Literal["ADAP_BARY_AREA", "BARYCENTRIC"]

#: Where a dilation takes a value from: a mean of the good vertices near by, each weighted by its area
#: over a power of its distance; the nearest one; or a straight line between the two with the steepest
#: slope across the bad vertex.
DilationMethod = Literal["weighted", "nearest", "linear"]


def metric_mask(
    metric: MetricLike,
    mask: MetricLike,
    *,
    column: int | str | None = None,
    out: PathLike | None = None,
    provenance: bool = True,
    n_threads: int = 0,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Metric:
    """``wb_command -metric-mask``: a metric with zeros wherever the mask's first column is zero,
    negative or NaN.

    ``metric`` and ``mask`` are files, :class:`Metric` objects or arrays with a row for each vertex.
    ``column``: only this column, by its number from 1 or by its name. ``out``: also writes the
    result to this file. ``provenance``: whether the file says how it was made. The result does not
    depend on ``n_threads`` (0: every logical CPU). Connectome Workbench is GPL-2.0-or-later: its
    replica is the ``larmorx-gpl`` package's program, run as a separate process
    (:class:`larmorx.ReplicaNotFoundError` when it is not installed). Its defects are corrected and
    named by an :class:`larmorx.UpstreamDefectWarning`; ``upstream_defects="reproduce"`` gives
    Workbench's files bit for bit."""
    call = Call(implementation, upstream_defects, n_threads, provenance)
    with call.folder():
        args = [call.metric(metric, "in.func.gii"), call.metric(mask, "mask.func.gii")]
        args.append("out.func.gii")
        if column is not None:
            args += ["-column", str(column)]
        call.run("metric-mask", args)
        result = Metric.load(call.keep("out.func.gii", out))
    return replace(result, implementation=call.implementation, log=call.log)


def metric_dilate(
    metric: MetricLike,
    surface: SurfaceLike,
    distance: float,
    method: DilationMethod = "weighted",
    *,
    bad_vertices: MetricLike | None = None,
    match_maps: bool = False,
    data_roi: MetricLike | None = None,
    column: int | str | None = None,
    exponent: float = 6.0,
    corrected_areas: MetricLike | None = None,
    legacy_cutoff: bool = False,
    out: PathLike | None = None,
    provenance: bool = True,
    n_threads: int = 0,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Metric:
    """``wb_command -metric-dilate``: new values for bad vertices from the good ones around them.

    Bad are the vertices whose value is 0 or, with ``bad_vertices``, those where that metric's first
    column is above 0 (``match_maps``: each column's own). A bad vertex looks up to ``distance``
    millimetres along ``surface``, at its neighbours at least, and becomes 0 when none is good.
    ``data_roi``: only vertices where this is above 0 are good. ``method``
    (:data:`larmorx.workbench.DilationMethod`); ``exponent`` and ``legacy_cutoff`` (the rule of
    version 1.3.2 for how far a mean looks) are the weighted mean's. ``corrected_areas``: the
    vertices' areas on the surfaces of which this one is the mean, which lengths and weights then
    follow. ``column``: only this one, by its number from 1 or by its name. The other options as in
    :func:`larmorx.workbench.metric_mask`."""
    if method not in ("weighted", "nearest", "linear"):
        raise ValueError(f"method must be 'weighted', 'nearest' or 'linear', not {method!r}")
    if match_maps and bad_vertices is None:
        raise ValueError("match_maps needs bad_vertices")
    call = Call(implementation, upstream_defects, n_threads, provenance)
    with call.folder():
        args = [
            call.metric(metric, "in.func.gii"),
            call.surface(surface, "in.surf.gii"),
            repr(float(distance)),
            "out.func.gii",
        ]
        if bad_vertices is not None:
            args += ["-bad-vertex-roi", call.metric(bad_vertices, "bad.func.gii")]
            args += ["-match-maps"] * match_maps
        if data_roi is not None:
            args += ["-data-roi", call.metric(data_roi, "data.func.gii")]
        if column is not None:
            args += ["-column", str(column)]
        if method != "weighted":
            args.append(f"-{method}")
        if exponent != 6.0:
            args += ["-exponent", repr(float(exponent))]
        if corrected_areas is not None:
            args += ["-corrected-areas", call.metric(corrected_areas, "areas.func.gii")]
        call.run("metric-dilate", args + ["-legacy-cutoff"] * legacy_cutoff)
        result = Metric.load(call.keep("out.func.gii", out))
    return replace(result, implementation=call.implementation, log=call.log)


def metric_fill_holes(
    surface: SurfaceLike,
    metric: MetricLike,
    *,
    corrected_areas: MetricLike | None = None,
    out: PathLike | None = None,
    provenance: bool = True,
    n_threads: int = 0,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Metric:
    """``wb_command -metric-fill-holes``: a region (the values above 0) with every connected part of
    its outside but the largest filled in, as zeros and ones, each column by itself.

    ``surface``: a file or a :class:`larmorx.workbench.Surface` whose vertices the values are on.
    ``corrected_areas``: the vertices' areas, instead of the surface's own. The other options as in
    :func:`larmorx.workbench.metric_mask`."""
    call = Call(implementation, upstream_defects, n_threads, provenance)
    return _region(call, "metric-fill-holes", surface, metric, corrected_areas, out)


def metric_remove_islands(
    surface: SurfaceLike,
    metric: MetricLike,
    *,
    corrected_areas: MetricLike | None = None,
    out: PathLike | None = None,
    provenance: bool = True,
    n_threads: int = 0,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Metric:
    """``wb_command -metric-remove-islands``: the largest connected part of a region (the values above
    0), as zeros and ones, each column by itself. The options as in
    :func:`larmorx.workbench.metric_fill_holes`."""
    call = Call(implementation, upstream_defects, n_threads, provenance)
    return _region(call, "metric-remove-islands", surface, metric, corrected_areas, out)


def _region(
    call: Call,
    command: str,
    surface: SurfaceLike,
    metric: MetricLike,
    areas: MetricLike | None,
    out: PathLike | None,
) -> Metric:
    with call.folder():
        args = [call.surface(surface, "in.surf.gii"), call.metric(metric, "in.func.gii")]
        args.append("out.func.gii")
        if areas is not None:
            args += ["-corrected-areas", call.metric(areas, "areas.func.gii")]
        call.run(command, args)
        result = Metric.load(call.keep("out.func.gii", out))
    return replace(result, implementation=call.implementation, log=call.log)


@dataclass(frozen=True, eq=False)
class ResampledMetric(Metric):
    """A metric on another mesh; ``valid``: 1 at the vertices that got data, when it was asked for."""

    valid: Metric | None = None


def metric_resample(
    metric: MetricLike,
    current_sphere: SurfaceLike,
    new_sphere: SurfaceLike,
    method: ResamplingMethod,
    *,
    area_surfs: tuple[SurfaceLike, SurfaceLike] | None = None,
    area_metrics: tuple[MetricLike, MetricLike] | None = None,
    current_roi: MetricLike | None = None,
    valid_roi: bool = False,
    largest: bool = False,
    bypass_sphere_check: bool = False,
    out: PathLike | None = None,
    valid_roi_out: PathLike | None = None,
    provenance: bool = True,
    n_threads: int = 0,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> ResampledMetric:
    """``wb_command -metric-resample``: a metric taken to another mesh over two spheres in register.

    ``current_sphere`` has the metric's mesh, ``new_sphere`` the mesh to go to; ``method`` is
    ``"ADAP_BARY_AREA"`` (for ordinary data; it needs the vertices' areas, from two surfaces,
    ``area_surfs``, or two metrics, ``area_metrics``, the current one first) or ``"BARYCENTRIC"``.
    ``current_roi``: only the vertices where its first column is above 0 have data. ``largest``:
    the value of the vertex with the largest weight, not the mean. ``valid_roi``: also which
    vertices got data. ``bypass_sphere_check``: the two "spheres" may be any two surfaces that
    follow one another. ``out`` and ``valid_roi_out`` also write these files; the other options as
    in :func:`larmorx.workbench.metric_mask`."""
    call = Call(implementation, upstream_defects, n_threads, provenance)
    with call.folder():
        args = [
            call.metric(metric, "in.func.gii"),
            call.surface(current_sphere, "current.surf.gii"),
            call.surface(new_sphere, "new.surf.gii"),
            method,
            "out.func.gii",
            *area_options(call, area_surfs, area_metrics),
        ]
        if current_roi is not None:
            args += ["-current-roi", call.metric(current_roi, "roi.func.gii")]
        with_valid = valid_roi or valid_roi_out is not None
        if with_valid:
            args += ["-valid-roi-out", "out.valid.func.gii"]
        args += ["-largest"] * largest + ["-bypass-sphere-check"] * bypass_sphere_check
        call.run("metric-resample", args)
        result = Metric.load(call.keep("out.func.gii", out))
        valid = None
        if with_valid:
            valid = Metric.load(call.keep("out.valid.func.gii", valid_roi_out))
            valid = replace(valid, implementation=call.implementation)
    return ResampledMetric(
        result.data,
        result.names,
        result.structure,
        result.metadata,
        call.implementation,
        call.log,
        valid,
    )


def area_options(
    call: Call,
    surfaces: tuple[SurfaceLike, SurfaceLike] | None,
    metrics: tuple[MetricLike, MetricLike] | None,
) -> list[str]:
    """The arguments that give a resampling the vertices' areas."""
    args: list[str] = []
    if surfaces is not None:
        a, b = surfaces
        args += ["-area-surfs", call.surface(a, "a.surf.gii"), call.surface(b, "b.surf.gii")]
    if metrics is not None:
        c, d = metrics
        args += ["-area-metrics", call.metric(c, "a.func.gii"), call.metric(d, "b.func.gii")]
    return args
