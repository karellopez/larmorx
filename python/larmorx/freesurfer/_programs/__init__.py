# SPDX-License-Identifier: Apache-2.0
# Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/: a description there makes a line here.
"""FreeSurfer's programs whose functions are written from their descriptions."""

from larmorx.freesurfer._programs.mri_coreg import MriCoregResult, mri_coreg
from larmorx.freesurfer._programs.mri_normalize import MriNormalizeResult, mri_normalize
from larmorx.freesurfer._programs.mri_nu_correct_mni import (
    MriNuCorrectMniResult,
    mri_nu_correct_mni,
)
from larmorx.freesurfer._programs.mris_anatomical_stats import (
    MrisAnatomicalStatsResult,
    mris_anatomical_stats,
)
from larmorx.freesurfer._programs.mris_inflate import MrisInflateResult, mris_inflate

__all__ = [
    "MriCoregResult",
    "MriNormalizeResult",
    "MriNuCorrectMniResult",
    "MrisAnatomicalStatsResult",
    "MrisInflateResult",
    "mri_coreg",
    "mri_normalize",
    "mri_nu_correct_mni",
    "mris_anatomical_stats",
    "mris_inflate",
]
