# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's programs: ``lx.freesurfer``.

- :func:`mri_ca_label`: FreeSurfer 8.2.0's ``mri_ca_label``, every voxel of a head labelled with its
  brain structure: recon-all's subcortical labels.
- :func:`mri_ca_normalize`: a head whose white matter is equally bright everywhere, by an atlas of the
  brain: recon-all's step between ``mri_em_register`` and ``mri_ca_register``.
- :func:`mri_ca_register`: FreeSurfer 8.2.0's ``mri_ca_register``, the nonlinear registration of a
  head to a labelled atlas, from which recon-all labels the subcortical structures.
- :func:`mri_em_register`: FreeSurfer 8.2.0's ``mri_em_register``, the affine registration of a head
  to that atlas, which recon-all runs before it.
- :func:`talairach_avi`: FreeSurfer 8.2.0's ``talairach_avi``, recon-all's Talairach step: the
  affine transform from a head's scanner coordinates to MNI305's.
- :func:`getfullpath`, :func:`fs_temp_file`: the two small programs FreeSurfer's scripts call for
  file names: a file's full name, a new temporary file.
- :func:`mri_info`: a volume's header as FreeSurfer reads it.
- :func:`mri_mask`, :func:`mri_make_uchar`, :func:`mri_add_xform_to_header`: a volume masked or
  cropped, as bytes with white matter near 110, with a transform's name in its header.
- :func:`mri_binarize`: a volume as a mask, by a range of intensities or by labels.
- :func:`mri_normalize`: a head whose white matter lies around 110 everywhere;
  :func:`mri_segment`: its white matter.
- :func:`mri_pretess`: a segmentation whose voxels are joined by faces.
- :func:`mris_calc`, :func:`mris_calc_stats`: arithmetic on the values of volumes and curvature
  files, and their statistics.
- :func:`mri_edit_wm_with_aseg`: the white matter edited by the subcortical labels;
- :func:`mri_cc`: the corpus callosum labelled in a segmentation, in parts;
- :func:`mri_fill`: the white matter as two hemispheres, each filled with a value of its own;
  :func:`mri_fix_entorhinal_wm`, :func:`mri_fix_amygdala_junction`: two of its edits alone.
- :func:`ants_n4_bias_field_correction_fs`, :func:`ants_denoise_image_fs`: a volume without its slow
  variation of intensity (N4), and denoised.
- :func:`lta_convert`: a linear transform from one program's file to another's.

- :func:`mri_watershed`, :func:`mri_nu_correct_mni`, :func:`mris_inflate`, :func:`mris_sphere`,
  :func:`mri_coreg`, :func:`mris_anatomical_stats`: a head without its skull, a head without its slow
  variation of intensity, a surface inflated, a surface spread over a sphere, two volumes
  registered, the cortex measured;
  :func:`mri_convert`, :func:`mri_vol2vol`, :func:`bbregister`: a volume in another format or grid, on the
  grid of another one, registered to a subject by its white surface; :func:`mri_vol2surf`,
  :func:`mri_surf2surf`, :func:`mris_convert`: a volume read at a surface's vertices, values on another
  subject's vertices, a surface in another format or space.
- :class:`Surface`, :class:`Label`, :class:`Annotation`, :class:`StatsTable` and the functions that read
  and write them, :func:`read_values`, :func:`write_values`: what these programs read and write beside
  volumes.

The functions above the last two points run clean rooms, which are part of this package (Apache-2.0,
each written from its spec in ``specs/``, ``docs/licensing.md``), or with
``implementation="replica"`` (and with ``"auto"``, where it is found) FreeSurfer's exact replicas, the
program of the package ``larmorx-freesurfer``. The functions of the last point but one have a replica
only: they are written from one description a program (``validation/wrappers/``), as those of
FreeSurfer's other programs will be. ``talairach_avi`` has a clean room only.
"""

from larmorx.freesurfer import _programs
from larmorx.freesurfer._engine import ProgramResult
from larmorx.freesurfer._programs import *  # noqa: F403
from larmorx.freesurfer.ca_label import CaLabelResult, mri_ca_label
from larmorx.freesurfer.ca_register import CaRegisterResult, LabelIntensity, mri_ca_register
from larmorx.freesurfer.calc import CalcStatistics, mris_calc, mris_calc_stats
from larmorx.freesurfer.cc import mri_cc
from larmorx.freesurfer.concat import mri_concat
from larmorx.freesurfer.em_register import EmRegisterResult, mri_em_register
from larmorx.freesurfer.files import fs_temp_file, getfullpath
from larmorx.freesurfer.fill import mri_fill
from larmorx.freesurfer.formats import (
    Annotation,
    Label,
    Measure,
    StatsTable,
    Surface,
    read_annotation,
    read_label,
    read_stats,
    read_surface,
    read_values,
    write_annotation,
    write_label,
    write_surface,
    write_values,
)
from larmorx.freesurfer.info import MriInfo, mri_info
from larmorx.freesurfer.itk import ants_denoise_image_fs, ants_n4_bias_field_correction_fs
from larmorx.freesurfer.masks import mri_binarize
from larmorx.freesurfer.segstats import SegmentationStatistics, SegmentStatistics, mri_segstats
from larmorx.freesurfer.talairach import TalairachResult, talairach_avi
from larmorx.freesurfer.transforms import LinearTransform, lta_convert
from larmorx.freesurfer.volumes import (
    mri_add_xform_to_header,
    mri_edit_wm_with_aseg,
    mri_fix_amygdala_junction,
    mri_fix_entorhinal_wm,
    mri_make_uchar,
    mri_mask,
    mri_pretess,
)
from larmorx.freesurfer.white import mri_normalize, mri_segment

__all__ = [
    "Annotation",
    "CaLabelResult",
    "CaRegisterResult",
    "CalcStatistics",
    "EmRegisterResult",
    "Label",
    "LabelIntensity",
    "LinearTransform",
    "Measure",
    "MriInfo",
    "ProgramResult",
    "SegmentStatistics",
    "SegmentationStatistics",
    "StatsTable",
    "Surface",
    "TalairachResult",
    "ants_denoise_image_fs",
    "ants_n4_bias_field_correction_fs",
    "fs_temp_file",
    "getfullpath",
    "lta_convert",
    "mri_add_xform_to_header",
    "mri_binarize",
    "mri_ca_label",
    "mri_ca_register",
    "mri_cc",
    "mri_concat",
    "mri_edit_wm_with_aseg",
    "mri_em_register",
    "mri_fill",
    "mri_fix_amygdala_junction",
    "mri_fix_entorhinal_wm",
    "mri_info",
    "mri_make_uchar",
    "mri_mask",
    "mri_normalize",
    "mri_pretess",
    "mri_segment",
    "mri_segstats",
    "mris_calc",
    "mris_calc_stats",
    "read_annotation",
    "read_label",
    "read_stats",
    "read_surface",
    "read_values",
    "talairach_avi",
    "write_annotation",
    "write_label",
    "write_surface",
    "write_values",
]
__all__ += _programs.__all__
