# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's programs under random testing, one line each, by their black-box probes
(:mod:`larmorx_validation.difftest.probes` says what the probe gives and what the bridge adds). The replicas of
``larmorx-freesurfer``; a clean room's descriptor is its implementers' own.

To add a program: give its probe's :class:`~larmorx_validation.freesurfer.blackbox.Probe` a ``drawn`` function, then
a line here and a line in :data:`larmorx_validation.difftest.tools.TOOLS`
(``docs/validation/difftest.md``, "FreeSurfer's programs").
"""

from __future__ import annotations

from larmorx_validation.difftest.probes import probe_tool

HEAD = "oracles/freesurfer-8.2.0/runs/ds000005-sub-01-classic"
SMALL = "freesurfer-classic-small-probe"

MRI_WATERSHED = probe_tool(
    "mri_watershed",
    "freesurfer-mri-watershed-probe",
    needs=(HEAD,),
    timeout=1200,
)
MRIS_CA_LABEL = probe_tool("mris_ca_label", "freesurfer-mris-ca-label-probe", timeout=300)
MRI_FWHM = probe_tool("mri_fwhm", "freesurfer-mri-fwhm-probe", timeout=300)
MRIS_EXPAND = probe_tool("mris_expand", "freesurfer-mris-expand-probe", timeout=1200)
MRI_SURF2SURF = probe_tool("mri_surf2surf", "freesurfer-mri-surf2surf-probe", timeout=300)
MRI_SEGREG = probe_tool("mri_segreg", "freesurfer-mri-segreg-probe", timeout=600)
BBREGISTER = probe_tool("bbregister", "freesurfer-bbregister-probe", timeout=900)
FSLREGISTER = probe_tool("fslregister", "freesurfer-fslregister-probe", timeout=900)
MRIS_VOLMASK = probe_tool("mris_volmask", "freesurfer-mris-volmask-probe", timeout=300)
DICOM = "freesurfer-dicom-series-probe"
MRI_CONVERT_DICOM = probe_tool(
    "mri_convert",
    DICOM,
    attribute="MRI_CONVERT",
    name="freesurfer-mri-convert-dicom",
    timeout=120,
)
MRI_INFO_DICOM = probe_tool(
    "mri_info",
    DICOM,
    attribute="MRI_INFO",
    name="freesurfer-mri-info-dicom",
    timeout=60,
    weight=0.3,
)
TALAIRACH_AFD = probe_tool(
    "talairach_afd", SMALL, attribute="TALAIRACH_AFD", timeout=60, weight=0.2
)
MRI_MATRIX_MULTIPLY = probe_tool(
    "mri_matrix_multiply", SMALL, attribute="MATRIX_MULTIPLY", timeout=60, weight=0.2
)
AVI_QA = probe_tool(
    "extract_talairach_avi_QA.awk",
    SMALL,
    attribute="AVI_QA",
    name="freesurfer-avi-qa",
    timeout=60,
    weight=0.1,
)
