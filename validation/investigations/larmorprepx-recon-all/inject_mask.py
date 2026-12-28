# SPDX-License-Identifier: Apache-2.0
"""The pipeline's brain mask in the place of FreeSurfer's own, by the function fMRIPrep runs for it (niworkflows'
``inject_skullstripped``, node ``skull_strip_extern``): ``inject_mask.py SUBJECTS_DIR SUBJECT BRAIN``."""

import sys

import nilearn
import niworkflows
from niworkflows.interfaces.freesurfer import inject_skullstripped

inject_skullstripped(*sys.argv[1:4])
print(f"mask injected by niworkflows {niworkflows.__version__} with nilearn {nilearn.__version__}")
