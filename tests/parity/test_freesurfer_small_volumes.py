# SPDX-License-Identifier: Apache-2.0
"""The clean rooms of FreeSurfer's small programs of volumes (``mri_diff``, ``mri_seg_diff``, ``mri_compile_edits``,
``mri_fuse_segmentations``, ``mri_add_new_tp``; crate larmorx-fs-volumes) against
FreeSurfer 8.2.0's programs: the suite ``freesurfer-small-volumes``
(``validation/src/larmorx_validation/parity/freesurfer_small_volumes.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_small_volumes  # noqa: E402

if why := freesurfer_small_volumes.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_small_volumes.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_small_volumes_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
