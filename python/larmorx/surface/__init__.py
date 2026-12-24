# SPDX-License-Identifier: Apache-2.0
"""larmorx's own methods on cortical surfaces: ``lx.surface``.

- :func:`register`: lays a person's cortex, drawn on a sphere, over a standard one (fsLR) until
  the folds of both agree; what larmorx uses where fMRIPrep runs MSM. It is no port of a program: its
  method comes from published papers (``crates/larmorx-surface-registration/PROVENANCE.md``).
- :func:`lesion_weight`: what a lesion hides of it, from a mask on the person's image.
- :func:`read_surface`, :func:`read_map`: GIFTI files and FreeSurfer's own; :class:`Surface`.

The same tool runs from the command line as ``larmorx surface register ...``.
"""

from larmorx.surface.registration import (
    DISTORTIONS,
    Surface,
    SurfaceRegistration,
    lesion_weight,
    read_map,
    read_surface,
    register,
)

__all__ = [
    "DISTORTIONS",
    "Surface",
    "SurfaceRegistration",
    "lesion_weight",
    "read_map",
    "read_surface",
    "register",
]
