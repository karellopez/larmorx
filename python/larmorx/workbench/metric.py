# SPDX-License-Identifier: Apache-2.0
"""``wb_command``'s commands on metric files."""

from __future__ import annotations

from dataclasses import replace

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName
from larmorx.workbench._files import Metric, MetricLike, PathLike
from larmorx.workbench._run import Call

__all__ = ["metric_mask"]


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
