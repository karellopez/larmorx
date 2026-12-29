# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/: a description there makes a line here.
"""FreeSurfer's programs whose functions are written from their descriptions."""

from larmorx.freesurfer._programs.avi2talxfm import Avi2talxfmResult, avi2talxfm
from larmorx.freesurfer._programs.bbregister import BbregisterResult, bbregister
from larmorx.freesurfer._programs.defect2seg import Defect2segResult, defect2seg
from larmorx.freesurfer._programs.label_cortex import LabelCortexResult, label_cortex
from larmorx.freesurfer._programs.mri_add_new_tp import MriAddNewTpResult, mri_add_new_tp
from larmorx.freesurfer._programs.mri_brainvol_stats import (
    MriBrainvolStatsResult,
    mri_brainvol_stats,
)
from larmorx.freesurfer._programs.mri_ca_normalize import MriCaNormalizeResult, mri_ca_normalize
from larmorx.freesurfer._programs.mri_compile_edits import MriCompileEditsResult, mri_compile_edits
from larmorx.freesurfer._programs.mri_concatenate_lta import (
    MriConcatenateLtaResult,
    mri_concatenate_lta,
)
from larmorx.freesurfer._programs.mri_convert import MriConvertResult, mri_convert
from larmorx.freesurfer._programs.mri_cor2label import MriCor2labelResult, mri_cor2label
from larmorx.freesurfer._programs.mri_coreg import MriCoregResult, mri_coreg
from larmorx.freesurfer._programs.mri_diff import MriDiffResult, mri_diff
from larmorx.freesurfer._programs.mri_fuse_segmentations import (
    MriFuseSegmentationsResult,
    mri_fuse_segmentations,
)
from larmorx.freesurfer._programs.mri_fwhm import MriFwhmResult, mri_fwhm
from larmorx.freesurfer._programs.mri_label2label import MriLabel2labelResult, mri_label2label
from larmorx.freesurfer._programs.mri_label2vol import MriLabel2volResult, mri_label2vol
from larmorx.freesurfer._programs.mri_map_cpdat import MriMapCpdatResult, mri_map_cpdat
from larmorx.freesurfer._programs.mri_matrix_multiply import (
    MriMatrixMultiplyResult,
    mri_matrix_multiply,
)
from larmorx.freesurfer._programs.mri_mergelabels import MriMergelabelsResult, mri_mergelabels
from larmorx.freesurfer._programs.mri_nu_correct_mni import (
    MriNuCorrectMniResult,
    mri_nu_correct_mni,
)
from larmorx.freesurfer._programs.mri_relabel_hypointensities import (
    MriRelabelHypointensitiesResult,
    mri_relabel_hypointensities,
)
from larmorx.freesurfer._programs.mri_robust_register import (
    MriRobustRegisterResult,
    mri_robust_register,
)
from larmorx.freesurfer._programs.mri_robust_template import (
    MriRobustTemplateResult,
    mri_robust_template,
)
from larmorx.freesurfer._programs.mri_seg_diff import MriSegDiffResult, mri_seg_diff
from larmorx.freesurfer._programs.mri_segreg import MriSegregResult, mri_segreg
from larmorx.freesurfer._programs.mri_surf2surf import MriSurf2surfResult, mri_surf2surf
from larmorx.freesurfer._programs.mri_surf2volseg import MriSurf2volsegResult, mri_surf2volseg
from larmorx.freesurfer._programs.mri_surfcluster import MriSurfclusterResult, mri_surfcluster
from larmorx.freesurfer._programs.mri_tessellate import MriTessellateResult, mri_tessellate
from larmorx.freesurfer._programs.mri_vol2surf import MriVol2surfResult, mri_vol2surf
from larmorx.freesurfer._programs.mri_vol2vol import MriVol2volResult, mri_vol2vol
from larmorx.freesurfer._programs.mri_volsynth import MriVolsynthResult, mri_volsynth
from larmorx.freesurfer._programs.mri_watershed import MriWatershedResult, mri_watershed
from larmorx.freesurfer._programs.mris_anatomical_stats import (
    MrisAnatomicalStatsResult,
    mris_anatomical_stats,
)
from larmorx.freesurfer._programs.mris_autodet_gwstats import (
    MrisAutodetGwstatsResult,
    mris_autodet_gwstats,
)
from larmorx.freesurfer._programs.mris_ca_label import MrisCaLabelResult, mris_ca_label
from larmorx.freesurfer._programs.mris_convert import MrisConvertResult, mris_convert
from larmorx.freesurfer._programs.mris_curvature import MrisCurvatureResult, mris_curvature
from larmorx.freesurfer._programs.mris_curvature_stats import (
    MrisCurvatureStatsResult,
    mris_curvature_stats,
)
from larmorx.freesurfer._programs.mris_defects_pointset import (
    MrisDefectsPointsetResult,
    mris_defects_pointset,
)
from larmorx.freesurfer._programs.mris_euler_number import MrisEulerNumberResult, mris_euler_number
from larmorx.freesurfer._programs.mris_expand import MrisExpandResult, mris_expand
from larmorx.freesurfer._programs.mris_extract_main_component import (
    MrisExtractMainComponentResult,
    mris_extract_main_component,
)
from larmorx.freesurfer._programs.mris_fix_topology import MrisFixTopologyResult, mris_fix_topology
from larmorx.freesurfer._programs.mris_inflate import MrisInflateResult, mris_inflate
from larmorx.freesurfer._programs.mris_jacobian import MrisJacobianResult, mris_jacobian
from larmorx.freesurfer._programs.mris_label2annot import MrisLabel2annotResult, mris_label2annot
from larmorx.freesurfer._programs.mris_place_surface import (
    MrisPlaceSurfaceResult,
    mris_place_surface,
)
from larmorx.freesurfer._programs.mris_preproc import MrisPreprocResult, mris_preproc
from larmorx.freesurfer._programs.mris_register import MrisRegisterResult, mris_register
from larmorx.freesurfer._programs.mris_remesh import MrisRemeshResult, mris_remesh
from larmorx.freesurfer._programs.mris_remove_intersection import (
    MrisRemoveIntersectionResult,
    mris_remove_intersection,
)
from larmorx.freesurfer._programs.mris_smooth import MrisSmoothResult, mris_smooth
from larmorx.freesurfer._programs.mris_sphere import MrisSphereResult, mris_sphere
from larmorx.freesurfer._programs.mris_topo_fixer import MrisTopoFixerResult, mris_topo_fixer
from larmorx.freesurfer._programs.mris_volmask import MrisVolmaskResult, mris_volmask
from larmorx.freesurfer._programs.mrisp_paint import MrispPaintResult, mrisp_paint
from larmorx.freesurfer._programs.pctsurfcon import PctsurfconResult, pctsurfcon
from larmorx.freesurfer._programs.rca_surfreg import RcaSurfregResult, rca_surfreg
from larmorx.freesurfer._programs.recon_all import ReconAllResult, recon_all
from larmorx.freesurfer._programs.talairach_afd import TalairachAfdResult, talairach_afd
from larmorx.freesurfer._programs.tkregister2_cmdl import Tkregister2CmdlResult, tkregister2_cmdl
from larmorx.freesurfer._programs.vertexvol import VertexvolResult, vertexvol

__all__ = [
    "Avi2talxfmResult",
    "BbregisterResult",
    "Defect2segResult",
    "LabelCortexResult",
    "MriAddNewTpResult",
    "MriBrainvolStatsResult",
    "MriCaNormalizeResult",
    "MriCompileEditsResult",
    "MriConcatenateLtaResult",
    "MriConvertResult",
    "MriCor2labelResult",
    "MriCoregResult",
    "MriDiffResult",
    "MriFuseSegmentationsResult",
    "MriFwhmResult",
    "MriLabel2labelResult",
    "MriLabel2volResult",
    "MriMapCpdatResult",
    "MriMatrixMultiplyResult",
    "MriMergelabelsResult",
    "MriNuCorrectMniResult",
    "MriRelabelHypointensitiesResult",
    "MriRobustRegisterResult",
    "MriRobustTemplateResult",
    "MriSegDiffResult",
    "MriSegregResult",
    "MriSurf2surfResult",
    "MriSurf2volsegResult",
    "MriSurfclusterResult",
    "MriTessellateResult",
    "MriVol2surfResult",
    "MriVol2volResult",
    "MriVolsynthResult",
    "MriWatershedResult",
    "MrisAnatomicalStatsResult",
    "MrisAutodetGwstatsResult",
    "MrisCaLabelResult",
    "MrisConvertResult",
    "MrisCurvatureResult",
    "MrisCurvatureStatsResult",
    "MrisDefectsPointsetResult",
    "MrisEulerNumberResult",
    "MrisExpandResult",
    "MrisExtractMainComponentResult",
    "MrisFixTopologyResult",
    "MrisInflateResult",
    "MrisJacobianResult",
    "MrisLabel2annotResult",
    "MrisPlaceSurfaceResult",
    "MrisPreprocResult",
    "MrisRegisterResult",
    "MrisRemeshResult",
    "MrisRemoveIntersectionResult",
    "MrisSmoothResult",
    "MrisSphereResult",
    "MrisTopoFixerResult",
    "MrisVolmaskResult",
    "MrispPaintResult",
    "PctsurfconResult",
    "RcaSurfregResult",
    "ReconAllResult",
    "TalairachAfdResult",
    "Tkregister2CmdlResult",
    "VertexvolResult",
    "avi2talxfm",
    "bbregister",
    "defect2seg",
    "label_cortex",
    "mri_add_new_tp",
    "mri_brainvol_stats",
    "mri_ca_normalize",
    "mri_compile_edits",
    "mri_concatenate_lta",
    "mri_convert",
    "mri_cor2label",
    "mri_coreg",
    "mri_diff",
    "mri_fuse_segmentations",
    "mri_fwhm",
    "mri_label2label",
    "mri_label2vol",
    "mri_map_cpdat",
    "mri_matrix_multiply",
    "mri_mergelabels",
    "mri_nu_correct_mni",
    "mri_relabel_hypointensities",
    "mri_robust_register",
    "mri_robust_template",
    "mri_seg_diff",
    "mri_segreg",
    "mri_surf2surf",
    "mri_surf2volseg",
    "mri_surfcluster",
    "mri_tessellate",
    "mri_vol2surf",
    "mri_vol2vol",
    "mri_volsynth",
    "mri_watershed",
    "mris_anatomical_stats",
    "mris_autodet_gwstats",
    "mris_ca_label",
    "mris_convert",
    "mris_curvature",
    "mris_curvature_stats",
    "mris_defects_pointset",
    "mris_euler_number",
    "mris_expand",
    "mris_extract_main_component",
    "mris_fix_topology",
    "mris_inflate",
    "mris_jacobian",
    "mris_label2annot",
    "mris_place_surface",
    "mris_preproc",
    "mris_register",
    "mris_remesh",
    "mris_remove_intersection",
    "mris_smooth",
    "mris_sphere",
    "mris_topo_fixer",
    "mris_volmask",
    "mrisp_paint",
    "pctsurfcon",
    "rca_surfreg",
    "recon_all",
    "talairach_afd",
    "tkregister2_cmdl",
    "vertexvol",
]
