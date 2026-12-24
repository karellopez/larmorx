# SPDX-License-Identifier: Apache-2.0
"""Connectome Workbench's surface commands: ``lx.workbench``.

- :func:`create_signed_distance_volume`: ``wb_command -create-signed-distance-volume``
- :func:`metric_dilate`: ``wb_command -metric-dilate``
- :func:`metric_fill_holes`: ``wb_command -metric-fill-holes``
- :func:`metric_mask`: ``wb_command -metric-mask``
- :func:`metric_remove_islands`: ``wb_command -metric-remove-islands``
- :func:`metric_resample`: ``wb_command -metric-resample``
- :func:`surface_affine_regression`: ``wb_command -surface-affine-regression``
- :func:`surface_apply_affine`: ``wb_command -surface-apply-affine``
- :func:`surface_apply_warpfield`: ``wb_command -surface-apply-warpfield``
- :func:`surface_modify_sphere`: ``wb_command -surface-modify-sphere``
- :func:`surface_resample`: ``wb_command -surface-resample``
- :func:`surface_sphere_project_unproject`: ``wb_command -surface-sphere-project-unproject``
- :func:`volume_to_surface_mapping`: ``wb_command -volume-to-surface-mapping``

:class:`Metric` holds values on the vertices of a surface, :class:`Surface` a surface; both read and
write GIFTI files. :class:`Affine` holds an affine transform; volumes are :class:`larmorx.Image`. Connectome Workbench is GPL-2.0-or-later: the bit-exact replica of its commands
is in the ``larmorx-gpl`` package (GNU GPL version 3), a separate program these functions run.
"""

from larmorx.workbench._files import Affine, Metric, Surface
from larmorx.workbench.mapping import (
    Interpolation,
    MappedMetric,
    MyelinStyle,
    RibbonConstrained,
    VoxelWeights,
    volume_to_surface_mapping,
)
from larmorx.workbench.metric import (
    DilationMethod,
    ResampledMetric,
    ResamplingMethod,
    metric_dilate,
    metric_fill_holes,
    metric_mask,
    metric_remove_islands,
    metric_resample,
)
from larmorx.workbench.surface import (
    surface_affine_regression,
    surface_apply_affine,
    surface_apply_warpfield,
    surface_modify_sphere,
    surface_resample,
    surface_sphere_project_unproject,
)
from larmorx.workbench.volume import SignedDistance, Winding, create_signed_distance_volume

__all__ = [
    "Affine",
    "DilationMethod",
    "Interpolation",
    "MappedMetric",
    "Metric",
    "MyelinStyle",
    "ResampledMetric",
    "ResamplingMethod",
    "RibbonConstrained",
    "SignedDistance",
    "Surface",
    "VoxelWeights",
    "Winding",
    "create_signed_distance_volume",
    "metric_dilate",
    "metric_fill_holes",
    "metric_mask",
    "metric_remove_islands",
    "metric_resample",
    "surface_affine_regression",
    "surface_apply_affine",
    "surface_apply_warpfield",
    "surface_modify_sphere",
    "surface_resample",
    "surface_sphere_project_unproject",
    "volume_to_surface_mapping",
]
