# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's scripts, the clean rooms of crate larmorx-fs-scripts, against FreeSurfer 8.2.0's own:
one suite a script (``validation/src/larmorx_validation/parity/freesurfer_rca_surfreg.py``, ...)."""

import importlib
import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity.freesurfer_file_names import available  # noqa: E402

if why := available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITES = [
    importlib.import_module(f"larmorx_validation.parity.{name}").suite()
    for name in (
        "freesurfer_rca_surfreg",
        "freesurfer_label_cortex",
        "freesurfer_mergelabels",
        "freesurfer_fscalc",
        "freesurfer_mergeseg",
        "freesurfer_seg2cc",
        "freesurfer_vertexvol",
        "freesurfer_pctsurfcon",
        "freesurfer_defect2seg",
        "freesurfer_fslregister",
        "freesurfer_classic_scripts",
        "freesurfer_cor2label",
        "freesurfer_relabel_hypos",
        "freesurfer_volsynth",
        "freesurfer_checks",
        "freesurfer_small_scripts",
        "freesurfer_longitudinal",
    )
]
CASES = [(suite, case) for suite in SUITES for case in suite.cases(TIER)]


@pytest.mark.parametrize(
    ("suite", "case"), CASES, ids=[f"{s.name.removesuffix('-clean-room')}-{c.id}" for s, c in CASES]
)
def test_freesurfer_script_parity(suite, case):
    result = parity.run_one(suite, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
