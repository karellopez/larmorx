# SPDX-License-Identifier: Apache-2.0
"""The clean rooms of FreeSurfer's small programs of linear transforms (``mri_concatenate_lta``, ``mri_map_cpdat``,
``mri_matrix_multiply``, ``avi2talxfm``, ``talairach_afd``; crate larmorx-fs-volumes) against
FreeSurfer 8.2.0's programs: the suite ``freesurfer-small-transforms``
(``validation/src/larmorx_validation/parity/freesurfer_small_transforms.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_small_transforms  # noqa: E402

if why := freesurfer_small_transforms.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_small_transforms.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_small_transforms_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
