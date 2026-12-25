# SPDX-License-Identifier: Apache-2.0
"""The formats that no other suite reads, read and written by the volume programs' clean rooms (crate larmorx-fs-volumes) against
FreeSurfer 8.2.0's programs: the suite ``freesurfer-rare-formats``
(``validation/src/larmorx_validation/parity/freesurfer_rare.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_rare  # noqa: E402

if why := freesurfer_rare.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_rare.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_rare_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
