# SPDX-License-Identifier: Apache-2.0
"""``wb_command``'s commands that write volumes."""

from __future__ import annotations

import os
from dataclasses import dataclass
from typing import Literal

import numpy as np

from larmorx._defects import UpstreamDefectsName
from larmorx._replica import Implementation, ImplementationName
from larmorx.image import Image
from larmorx.io.nifti import load
from larmorx.workbench._files import PathLike, SurfaceLike
from larmorx.workbench._run import Call

__all__ = ["SignedDistance", "Winding", "create_signed_distance_volume"]

#: How the side of a point is found: by the crossings of a ray upwards from it (an odd count; more
#: inwards than outwards; any that do not cancel) or by the nearest triangles' normals.
Winding = Literal["EVEN_ODD", "NEGATIVE", "NONZERO", "NORMALS"]


@dataclass(frozen=True, eq=False)
class SignedDistance:
    """``distance``: each voxel's distance to the surface in millimetres, negative inside, or the
    fill value; ``roi``: 1 where it was computed, when it was asked for."""

    distance: Image
    roi: Image | None = None
    #: What made it.
    implementation: Implementation | None = None
    #: The messages of the program that made it.
    log: str = ""


def create_signed_distance_volume(
    surface: SurfaceLike,
    reference: PathLike | Image,
    *,
    fill_value: float = 0.0,
    exact_limit: float = 5.0,
    approx_limit: float = 20.0,
    approx_neighborhood: int = 2,
    winding: Winding = "EVEN_ODD",
    roi: bool = False,
    out: PathLike | None = None,
    roi_out: PathLike | None = None,
    provenance: bool = True,
    n_threads: int = 0,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> SignedDistance:
    """``wb_command -create-signed-distance-volume``: how far each voxel of a volume is from a
    surface, negative inside it.

    ``surface`` is a file or a :class:`larmorx.workbench.Surface`; ``reference`` a NIfTI file or a
    :class:`larmorx.Image` with the grid of the output. The distance is exact, to the nearest point
    of any triangle, up to ``exact_limit`` mm and approximate from there to ``approx_limit`` mm, by
    steps to voxels up to ``approx_neighborhood`` away; the other voxels get ``fill_value``.
    ``winding``: how the inside is found (:data:`larmorx.workbench.Winding`). ``roi``: also the
    voxels that have a distance. ``out`` and ``roi_out`` also write the volumes to these files
    (``.nii.gz`` or ``.nii``); the other options as in :func:`larmorx.workbench.metric_mask`."""
    call = Call(implementation, upstream_defects, n_threads, provenance)
    with call.folder():
        name = "out" + _ending(out)
        args = [call.surface(surface, "in.surf.gii"), call.grid(reference, "grid.nii"), name]
        roi_name = "out.roi" + _ending(roi_out)
        if roi or roi_out is not None:
            args += ["-roi-out", roi_name]
        for switch, value, default in (
            ("-fill-value", float(fill_value), 0.0),
            ("-exact-limit", float(exact_limit), 5.0),
            ("-approx-limit", float(approx_limit), 20.0),
            ("-approx-neighborhood", int(approx_neighborhood), 2),
            ("-winding", winding, "EVEN_ODD"),
        ):
            if value != default:
                args += [switch, str(value)]
        call.run("create-signed-distance-volume", args)
        distance = _held(call.keep(name, out), call.implementation)
        region = None
        if roi or roi_out is not None:
            region = _held(call.keep(roi_name, roi_out), call.implementation)
    return SignedDistance(distance, region, call.implementation, call.log)


def _ending(out: PathLike | None) -> str:
    """The ending of the file the program writes: as ``out``'s."""
    return ".nii.gz" if out is not None and os.fspath(out).endswith(".gz") else ".nii"


def _held(path: str, implementation: Implementation) -> Image:
    """A volume in memory; the file may go."""
    image = load(path)
    return image.replace(data=np.array(image.data), implementation=implementation)
