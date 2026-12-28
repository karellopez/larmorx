# SPDX-License-Identifier: Apache-2.0
"""``mris_anatomical_stats``'s clean room (crate larmorx-fs-surfaces) against
FreeSurfer 8.2.0's program: the suite ``freesurfer-anatomical-stats``
(``validation/src/larmorx_validation/parity/freesurfer_anatomical_stats.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_anatomical_stats  # noqa: E402

if why := freesurfer_anatomical_stats.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_anatomical_stats.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_anatomical_stats_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
