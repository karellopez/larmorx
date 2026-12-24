# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/: a description there makes a line here.
"""FreeSurfer's programs whose functions are written from their descriptions."""

from larmorx.freesurfer._programs.bbregister import BbregisterResult, bbregister
from larmorx.freesurfer._programs.mri_convert import MriConvertResult, mri_convert
from larmorx.freesurfer._programs.mri_coreg import MriCoregResult, mri_coreg
from larmorx.freesurfer._programs.mri_label2label import MriLabel2labelResult, mri_label2label
from larmorx.freesurfer._programs.mri_label2vol import MriLabel2volResult, mri_label2vol
from larmorx.freesurfer._programs.mri_nu_correct_mni import (
    MriNuCorrectMniResult,
    mri_nu_correct_mni,
)
from larmorx.freesurfer._programs.mri_robust_register import (
    MriRobustRegisterResult,
    mri_robust_register,
)
from larmorx.freesurfer._programs.mri_robust_template import (
    MriRobustTemplateResult,
    mri_robust_template,
)
from larmorx.freesurfer._programs.mri_surf2surf import MriSurf2surfResult, mri_surf2surf
from larmorx.freesurfer._programs.mri_vol2surf import MriVol2surfResult, mri_vol2surf
from larmorx.freesurfer._programs.mri_vol2vol import MriVol2volResult, mri_vol2vol
from larmorx.freesurfer._programs.mri_volsynth import MriVolsynthResult, mri_volsynth
from larmorx.freesurfer._programs.mri_watershed import MriWatershedResult, mri_watershed
from larmorx.freesurfer._programs.mris_anatomical_stats import (
    MrisAnatomicalStatsResult,
    mris_anatomical_stats,
)
from larmorx.freesurfer._programs.mris_convert import MrisConvertResult, mris_convert
from larmorx.freesurfer._programs.mris_fix_topology import MrisFixTopologyResult, mris_fix_topology
from larmorx.freesurfer._programs.mris_inflate import MrisInflateResult, mris_inflate
from larmorx.freesurfer._programs.mris_place_surface import (
    MrisPlaceSurfaceResult,
    mris_place_surface,
)
from larmorx.freesurfer._programs.mris_register import MrisRegisterResult, mris_register
from larmorx.freesurfer._programs.mris_smooth import MrisSmoothResult, mris_smooth
from larmorx.freesurfer._programs.mris_sphere import MrisSphereResult, mris_sphere
from larmorx.freesurfer._programs.recon_all import ReconAllResult, recon_all

__all__ = [
    "BbregisterResult",
    "MriConvertResult",
    "MriCoregResult",
    "MriLabel2labelResult",
    "MriLabel2volResult",
    "MriNuCorrectMniResult",
    "MriRobustRegisterResult",
    "MriRobustTemplateResult",
    "MriSurf2surfResult",
    "MriVol2surfResult",
    "MriVol2volResult",
    "MriVolsynthResult",
    "MriWatershedResult",
    "MrisAnatomicalStatsResult",
    "MrisConvertResult",
    "MrisFixTopologyResult",
    "MrisInflateResult",
    "MrisPlaceSurfaceResult",
    "MrisRegisterResult",
    "MrisSmoothResult",
    "MrisSphereResult",
    "ReconAllResult",
    "bbregister",
    "mri_convert",
    "mri_coreg",
    "mri_label2label",
    "mri_label2vol",
    "mri_nu_correct_mni",
    "mri_robust_register",
    "mri_robust_template",
    "mri_surf2surf",
    "mri_vol2surf",
    "mri_vol2vol",
    "mri_volsynth",
    "mri_watershed",
    "mris_anatomical_stats",
    "mris_convert",
    "mris_fix_topology",
    "mris_inflate",
    "mris_place_surface",
    "mris_register",
    "mris_smooth",
    "mris_sphere",
    "recon_all",
]
