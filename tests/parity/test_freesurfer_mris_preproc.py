# SPDX-License-Identifier: Apache-2.0
"""``mris_preproc``'s clean room (crate larmorx-fs-cortex) against
FreeSurfer 8.2.0's script: the suite ``freesurfer-preproc``
(``validation/src/larmorx_validation/parity/freesurfer_mris_preproc.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_mris_preproc  # noqa: E402

if why := freesurfer_mris_preproc.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_mris_preproc.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_mris_preproc_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
