# SPDX-License-Identifier: Apache-2.0
"""The descriptors of every tool under differential random testing.

Adding a tool is one short module with a :class:`~larmorx_validation.difftest.core.Tool`
(``TOOL``, or several named in :data:`TOOLS`), registered here: how to draw a case, which parity
suite's runner decides it, which implementations run.
"""

from __future__ import annotations

import importlib

from larmorx_validation import renamed
from larmorx_validation.difftest.core import Tool

#: tool name -> (module in this package, attribute).
TOOLS: dict[str, tuple[str, str]] = {
    "nifti-io": ("nifti_io", "TOOL"),
    "itk-transforms": ("itk_transforms", "TOOL"),
    "ants-apply-transforms": ("ants_apply_transforms", "TOOL"),
    "ants-image-math": ("ants_image_math", "TOOL"),
    "ants-threshold-image": ("ants_filters", "THRESHOLD"),
    "ants-image-formats": ("ants_image_formats", "FORMATS"),
    "ants-multiply-images": ("ants_filters", "MULTIPLY"),
    "ants-smooth-image": ("ants_filters", "SMOOTH"),
    "ants-resample-image": ("ants_filters", "RESAMPLE"),
    "ants-resample-image-by-spacing": ("ants_filters", "BY_SPACING"),
    "ants-n4": ("ants_threaded", "N4"),
    "ants-denoise": ("ants_threaded", "DENOISE"),
    "ants-registration": ("ants_registration", "TOOL"),
    "ants-ai": ("ants_ai", "AI"),
    "ants-affine-initializer": ("ants_ai", "AFFINE_INITIALIZER"),
    "ants-atropos": ("ants_atropos", "TOOL"),
    "afni-tshift": ("afni_tshift", "TOOL"),
    "afni-automask": ("afni_masks", "AUTOMASK"),
    "afni-unifize": ("afni_masks", "UNIFIZE"),
    "afni-volreg": ("afni_volreg", "TOOL"),
    "afni-volreg-original": ("afni_volreg_clean_room", "TOOL"),
    "mri-hmc": ("mri_hmc", "ORIGINAL"),
    "surface-register": ("surface_register", "TOOL"),
    "fsl-mcflirt": ("mri_hmc", "REPLICA"),
    "fsl-bet": ("fsl_bet", "TOOL"),
    "fsl-flirt": ("fsl_flirt", "TOOL"),
    "fsl-flirt-programs": ("fsl_flirt", "PROGRAMS"),
    "fsl-flirt-part3": ("fsl_flirt", "PART3"),
    "fsl-flirt-original": ("fsl_flirt", "ORIGINAL"),
    "fsl-fast": ("fsl_fast", "TOOL"),
    "fsl-fast-original": ("fsl_fast_clean_room", "TOOL"),
    "fsl-topup": ("fsl_topup", "TOOL"),
    "fsl-topup-original": ("fsl_topup_clean_room", "TOOL"),
    "fsl-maths": ("fsl_avwutils", "MATHS"),
    "fsl-stats": ("fsl_avwutils", "STATS_TOOL"),
    "fsl-maths-original": ("fsl_avwutils_clean_room", "MATHS"),
    "fsl-stats-original": ("fsl_avwutils_clean_room", "STATS_TOOL"),
    "fsl-prelude": ("fsl_prelude", "TOOL"),
    "fsl-prelude-original": ("fsl_prelude_clean_room", "TOOL"),
    "resample-series": ("resample_series", "TOOL"),
    "sdcflows-fieldmap": ("sdcflows_fieldmap", "TOOL"),
    "tedana-t2smap": ("tedana_t2smap", "TOOL"),
    "tedana-t2smap-original": ("tedana_t2smap_clean_room", "TOOL"),
    "ndimage-skimage": ("fieldmaps_b", "NDIMAGE"),
    "niworkflows-helpers": ("fieldmaps_b", "NIWORKFLOWS"),
    "sdcflows-estimation": ("fieldmaps_b", "ESTIMATION"),
    "confounds-linalg": ("confounds", "LINALG"),
    "confounds-nipype": ("confounds", "NIPYPE"),
    "confounds-fmriprep": ("confounds", "FMRIPREP"),
    "dcm2niix": ("dcm2niix", "TOOL"),
    "freesurfer-talairach": ("freesurfer_talairach", "TOOL"),
    "freesurfer-mri-ca-normalize": ("freesurfer_canorm_clean_room", "TOOL"),
    "freesurfer-mri-ca-register": ("freesurfer_careg_clean_room", "TOOL"),
    "freesurfer-anatomical-stats": ("freesurfer_anatomical_stats", "TOOL"),
    "freesurfer-mri-nu-correct": ("freesurfer_nu_correct_clean_room", "TOOL"),
    "freesurfer-remesh": ("freesurfer_remesh", "TOOL"),
    "freesurfer-gwstats": ("freesurfer_gwstats", "TOOL"),
    "freesurfer-curvature": ("freesurfer_curvature", "TOOL"),
    "freesurfer-smooth": ("freesurfer_smooth", "TOOL"),
    "freesurfer-expand": ("freesurfer_expand", "TOOL"),
    "freesurfer-first-surface": ("freesurfer_first_surface", "TOOL"),
    "freesurfer-fix-topology": ("freesurfer_fix_topology", "TOOL"),
    "freesurfer-remove-intersection": ("freesurfer_remove_intersection", "TOOL"),
    "freesurfer-topo-fixer": ("freesurfer_topo_fixer", "TOOL"),
    "freesurfer-place": ("freesurfer_place", "TOOL"),
    "freesurfer-mris-ca-label-clean-room": ("freesurfer_cortex_clean_room", "TOOL"),
    # FreeSurfer's programs by their black-box probes (difftest/probes.py): a line here, a line there
    "freesurfer-mri-watershed": ("freesurfer_probes", "MRI_WATERSHED"),
    "freesurfer-mris-ca-label": ("freesurfer_probes", "MRIS_CA_LABEL"),
    "freesurfer-mri-convert-dicom": ("freesurfer_probes", "MRI_CONVERT_DICOM"),
    "freesurfer-mri-fwhm": ("freesurfer_probes", "MRI_FWHM"),
    "freesurfer-mri-info-dicom": ("freesurfer_probes", "MRI_INFO_DICOM"),
    "freesurfer-mris-expand": ("freesurfer_probes", "MRIS_EXPAND"),
    "freesurfer-mri-surf2surf": ("freesurfer_probes", "MRI_SURF2SURF"),
    "freesurfer-mri-segreg": ("freesurfer_probes", "MRI_SEGREG"),
    "freesurfer-bbregister": ("freesurfer_probes", "BBREGISTER"),
    "freesurfer-fslregister": ("freesurfer_probes", "FSLREGISTER"),
    "freesurfer-mris-volmask": ("freesurfer_probes", "MRIS_VOLMASK"),
    "freesurfer-mris-volmask-clean-room": ("freesurfer_measures", "MRIS_VOLMASK"),
    "freesurfer-mri-label2label-clean-room": ("freesurfer_measures", "MRI_LABEL2LABEL"),
    "freesurfer-mri-surf2volseg-clean-room": ("freesurfer_measures", "MRI_SURF2VOLSEG"),
    "freesurfer-mris-label2annot-clean-room": ("freesurfer_measures", "MRIS_LABEL2ANNOT"),
    "freesurfer-mris-jacobian-clean-room": ("freesurfer_measures", "MRIS_JACOBIAN"),
    "freesurfer-mris-convert-clean-room": ("freesurfer_measures", "MRIS_CONVERT"),
    "freesurfer-mrisp-paint-clean-room": ("freesurfer_measures", "MRISP_PAINT"),
    "freesurfer-mris-curvature-stats-clean-room": ("freesurfer_measures", "MRIS_CURVATURE_STATS"),
    "freesurfer-mri-brainvol-stats-clean-room": ("freesurfer_measures", "MRI_BRAINVOL_STATS"),
    "freesurfer-mri-diff-clean-room": ("freesurfer_measures", "MRI_DIFF"),
    "freesurfer-mri-seg-diff-clean-room": ("freesurfer_measures", "MRI_SEG_DIFF"),
    "freesurfer-mri-compile-edits-clean-room": ("freesurfer_measures", "MRI_COMPILE_EDITS"),
    "freesurfer-mri-fuse-segmentations-clean-room": (
        "freesurfer_measures",
        "MRI_FUSE_SEGMENTATIONS",
    ),
    "freesurfer-mri-add-new-tp-clean-room": ("freesurfer_measures", "MRI_ADD_NEW_TP"),
    "freesurfer-mri-concatenate-lta-clean-room": ("freesurfer_measures", "MRI_CONCATENATE_LTA"),
    "freesurfer-mri-map-cpdat-clean-room": ("freesurfer_measures", "MRI_MAP_CPDAT"),
    "freesurfer-mri-matrix-multiply-clean-room": ("freesurfer_measures", "MRI_MATRIX_MULTIPLY"),
    "freesurfer-avi2talxfm-clean-room": ("freesurfer_measures", "AVI2TALXFM"),
    "freesurfer-talairach-afd-clean-room": ("freesurfer_measures", "TALAIRACH_AFD"),
    "freesurfer-talairach-afd": ("freesurfer_probes", "TALAIRACH_AFD"),
    "freesurfer-mri-matrix-multiply": ("freesurfer_probes", "MRI_MATRIX_MULTIPLY"),
    "freesurfer-avi-qa": ("freesurfer_probes", "AVI_QA"),
    # the clean rooms of the programs between images and the cortex
    "freesurfer-mri-segreg-clean-room": ("freesurfer_cortex", "SEGREG"),
    "freesurfer-bbregister-clean-room": ("freesurfer_cortex", "BBREGISTER"),
    "freesurfer-tkregister2-clean-room": ("freesurfer_cortex", "TKREGISTER2"),
    "freesurfer-mri-vol2surf-clean-room": ("freesurfer_cortex", "VOL2SURF"),
    "freesurfer-mri-surf2surf-clean-room": ("freesurfer_cortex", "SURF2SURF"),
    "freesurfer-mri-label2vol-clean-room": ("freesurfer_cortex", "LABEL2VOL"),
    "freesurfer-rca-surfreg-clean-room": ("freesurfer_scripts", "RCA_SURFREG"),
    "freesurfer-label-cortex-clean-room": ("freesurfer_scripts", "LABEL_CORTEX"),
    "freesurfer-mri-mergelabels-clean-room": ("freesurfer_scripts", "MERGELABELS"),
    "freesurfer-mris-preproc-clean-room": ("freesurfer_cortex", "PREPROC"),
    "freesurfer-mri-surfcluster-clean-room": ("freesurfer_cortex", "SURFCLUSTER"),
    "freesurfer-fscalc-clean-room": ("freesurfer_scripts", "FSCALC"),
    "freesurfer-mergeseg-clean-room": ("freesurfer_scripts", "MERGESEG"),
    "freesurfer-seg2cc-clean-room": ("freesurfer_scripts", "SEG2CC"),
    "freesurfer-vertexvol-clean-room": ("freesurfer_scripts", "VERTEXVOL"),
    "freesurfer-pctsurfcon-clean-room": ("freesurfer_scripts", "PCTSURFCON"),
    "freesurfer-defect2seg-clean-room": ("freesurfer_scripts", "DEFECT2SEG"),
    "freesurfer-fslregister-clean-room": ("freesurfer_scripts", "FSLREGISTER"),
    "freesurfer-mri-cor2label-clean-room": ("freesurfer_scripts", "COR2LABEL"),
    "freesurfer-mri-relabel-hypointensities-clean-room": ("freesurfer_scripts", "RELABEL_HYPOS"),
    "freesurfer-mri-volsynth-clean-room": ("freesurfer_scripts", "VOLSYNTH"),
    "freesurfer-small-scripts-clean-room": ("freesurfer_scripts", "SMALL_SCRIPTS"),
    "freesurfer-longitudinal-clean-room": ("freesurfer_scripts", "LONGITUDINAL"),
    "freesurfer-mri-fwhm-clean-room": ("freesurfer_cortex", "FWHM"),
    # Connectome Workbench's wb_command, by the lines its suites draw (tools/workbench.py)
    "workbench-metric-mask": ("workbench", "METRIC_MASK"),
    "workbench-metric-fill-holes": ("workbench", "METRIC_FILL_HOLES"),
    "workbench-metric-remove-islands": ("workbench", "METRIC_REMOVE_ISLANDS"),
    "workbench-metric-resample": ("workbench", "METRIC_RESAMPLE"),
    "workbench-metric-dilate": ("workbench", "METRIC_DILATE"),
    "workbench-volume-to-surface-mapping": ("workbench", "VOLUME_TO_SURFACE_MAPPING"),
    "workbench-create-signed-distance-volume": ("workbench", "CREATE_SIGNED_DISTANCE_VOLUME"),
    "workbench-surface-affine-regression": ("workbench", "SURFACE_AFFINE_REGRESSION"),
    "workbench-surface-apply-affine": ("workbench", "SURFACE_APPLY_AFFINE"),
    "workbench-surface-apply-warpfield": ("workbench", "SURFACE_APPLY_WARPFIELD"),
    "workbench-surface-modify-sphere": ("workbench", "SURFACE_MODIFY_SPHERE"),
    "workbench-surface-resample": ("workbench", "SURFACE_RESAMPLE"),
    "workbench-surface-sphere-project-unproject": ("workbench", "SURFACE_SPHERE_PROJECT_UNPROJECT"),
    "workbench-metric-mask-clean-room": ("workbench_clean_room", "METRIC_MASK"),
    "workbench-metric-fill-holes-clean-room": ("workbench_clean_room", "METRIC_FILL_HOLES"),
    "workbench-metric-remove-islands-clean-room": ("workbench_clean_room", "METRIC_REMOVE_ISLANDS"),
    "workbench-metric-resample-clean-room": ("workbench_clean_room", "METRIC_RESAMPLE"),
    "workbench-metric-dilate-clean-room": ("workbench_clean_room", "METRIC_DILATE"),
    "workbench-volume-to-surface-mapping-clean-room": (
        "workbench_clean_room",
        "VOLUME_TO_SURFACE_MAPPING",
    ),
    "workbench-create-signed-distance-volume-clean-room": (
        "workbench_clean_room",
        "CREATE_SIGNED_DISTANCE_VOLUME",
    ),
    "workbench-surface-affine-regression-clean-room": (
        "workbench_clean_room",
        "SURFACE_AFFINE_REGRESSION",
    ),
    "workbench-surface-apply-affine-clean-room": ("workbench_clean_room", "SURFACE_APPLY_AFFINE"),
    "workbench-surface-apply-warpfield-clean-room": (
        "workbench_clean_room",
        "SURFACE_APPLY_WARPFIELD",
    ),
    "workbench-surface-modify-sphere-clean-room": ("workbench_clean_room", "SURFACE_MODIFY_SPHERE"),
    "workbench-surface-resample-clean-room": ("workbench_clean_room", "SURFACE_RESAMPLE"),
    "workbench-surface-sphere-project-unproject-clean-room": (
        "workbench_clean_room",
        "SURFACE_SPHERE_PROJECT_UNPROJECT",
    ),
}

#: Tools that test the harness itself: run only when named, never part of ``all``.
SELFTESTS: dict[str, tuple[str, str]] = {
    "selftest-memory": ("selftest", "MEMORY_HOG"),
}


def get(name: str) -> Tool:
    if name not in TOOLS and name not in SELFTESTS:
        raise KeyError(f"unknown tool {name!r}; choose from {', '.join(TOOLS)}")
    module, attr = TOOLS.get(name) or SELFTESTS[name]
    return getattr(importlib.import_module(f"{__name__}.{module}"), attr)


def names() -> list[str]:
    return list(TOOLS)


#: Modules renamed by the documentation revision (2026-11-12): ``<name>_original`` named a clean
#: room, ``<name>_clean_room`` now. The old names still import (``from larmorx_validation.difftest.tools import
#: <name>_original``), for the investigations that use them; history stays as written.
_RENAMED = {
    f"{m}_original": f"{m}_clean_room"
    for m in (
        "afni_volreg",
        "fsl_avwutils",
        "fsl_fast",
        "fsl_prelude",
        "fsl_topup",
        "tedana_t2smap",
    )
}
renamed.alias(__name__, _RENAMED)


def __getattr__(name: str):
    if name in _RENAMED:
        import importlib

        return importlib.import_module(f"{__name__}.{_RENAMED[name]}")
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


__all__ = ["SELFTESTS", "TOOLS", "get", "names"]
