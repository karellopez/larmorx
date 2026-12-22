# SPDX-License-Identifier: Apache-2.0
"""``talairach_avi``'s clean room (crate larmorx-fs-classic) against FreeSurfer 8.2.0's program, by
the rule of ``specs/freesurfer-talairach.md`` §6.3: the suite ``freesurfer-talairach``
(``validation/src/larmorx_validation/parity/freesurfer_talairach.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_talairach  # noqa: E402

if why := freesurfer_talairach.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_talairach.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_talairach_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
