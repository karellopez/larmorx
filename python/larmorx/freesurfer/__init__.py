# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's programs: ``lx.freesurfer``.

- :func:`mri_ca_register`: FreeSurfer 8.2.0's ``mri_ca_register``, the nonlinear registration of a
  head to a labelled atlas, from which recon-all labels the subcortical structures.
- :func:`talairach_avi`: FreeSurfer 8.2.0's ``talairach_avi``, recon-all's Talairach step: the
  affine transform from a head's scanner coordinates to MNI305's.
- :func:`getfullpath`, :func:`fs_temp_file`: the two small programs FreeSurfer's scripts call for
  file names: a file's full name, a new temporary file.
- :func:`mri_info`: a volume's header as FreeSurfer reads it.

FreeSurfer's programs get clean rooms in this package (Apache-2.0, each written from its spec in
``specs/``, ``docs/licensing.md``); their replicas get their own package, ``larmorx-freesurfer``,
later. ``talairach_avi`` has a clean room only.
"""

from larmorx.freesurfer.ca_register import CaRegisterResult, LabelIntensity, mri_ca_register
from larmorx.freesurfer.files import fs_temp_file, getfullpath
from larmorx.freesurfer.info import MriInfo, mri_info
from larmorx.freesurfer.talairach import TalairachResult, talairach_avi

__all__ = [
    "CaRegisterResult",
    "LabelIntensity",
    "MriInfo",
    "TalairachResult",
    "fs_temp_file",
    "getfullpath",
    "mri_ca_register",
    "mri_info",
    "talairach_avi",
]
