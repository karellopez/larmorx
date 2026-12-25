# SPDX-License-Identifier: Apache-2.0
"""The average of several T1w images alone: larmorprepx's call of FreeSurfer's ``mri_robust_template`` on
the images fMRIPrep gave it (its N4's outputs), against fMRIPrep's average and matrices.

    python average_check.py ds005454-sub-16 ds004173-sub-603309   # LARMORX_FREESURFER_BIN: the replica
"""

import sys
import tempfile
import warnings
from pathlib import Path

import numpy as np
from larmorx_validation.prep.record import Recorded
from larmorx_validation.prep.steps import TEMPLATE_WF
from larmorx_validation.stages.compare import compare_files

from larmorx.pipelines.larmorprepx.robust import read_lta, robust_template
from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings

warnings.simplefilter("ignore")
settings = Settings("replica", "reproduce", n_threads=4, versions=FMRIPREP_25_2_6)
for name in sys.argv[1:]:
    run = Recorded(name)
    theirs = run.file(f"{TEMPLATE_WF}/anat_merge")
    with tempfile.TemporaryDirectory() as folder:
        average, matrices, _ = robust_template(
            run.outputs(f"{TEMPLATE_WF}/n4_correct", "output_image"),
            Path(folder),
            unbiased=False,
            settings=settings,
        )
        image = compare_files(next(theirs.glob("*_template.nii.gz")), average).summary()
    gaps = [np.abs(read_lta(theirs / f"tp{i}.lta") - m).max() for i, m in enumerate(matrices, 1)]
    print(f"{name}: average {image}; matrices differ by {max(gaps):.3g}")
