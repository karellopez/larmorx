# SPDX-License-Identifier: Apache-2.0
"""``tkregister2_cmdl``'s clean room (crate larmorx-fs-cortex) against
FreeSurfer 8.2.0's program: the suite ``freesurfer-tkreg``
(``validation/src/larmorx_validation/parity/freesurfer_tkregister2.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_tkregister2  # noqa: E402

if why := freesurfer_tkregister2.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_tkregister2.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_tkregister2_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
