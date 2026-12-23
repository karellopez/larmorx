# SPDX-License-Identifier: Apache-2.0
"""Connectome Workbench's surface commands: ``lx.workbench``.

- :func:`metric_mask`: ``wb_command -metric-mask``
- :func:`surface_apply_affine`: ``wb_command -surface-apply-affine``
- :func:`surface_sphere_project_unproject`: ``wb_command -surface-sphere-project-unproject``

:class:`Metric` holds values on the vertices of a surface, :class:`Surface` a surface; both read and
write GIFTI files. Connectome Workbench is GPL-2.0-or-later: the bit-exact replica of its commands
is in the ``larmorx-gpl`` package (GNU GPL version 3), a separate program these functions run.
"""

from larmorx.workbench._files import Metric, Surface
from larmorx.workbench.metric import metric_mask
from larmorx.workbench.surface import surface_apply_affine, surface_sphere_project_unproject

__all__ = [
    "Metric",
    "Surface",
    "metric_mask",
    "surface_apply_affine",
    "surface_sphere_project_unproject",
]
