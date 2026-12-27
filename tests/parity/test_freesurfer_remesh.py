# SPDX-License-Identifier: Apache-2.0
"""``mris_remesh``'s clean room (crate larmorx-fs-surfaces) against
FreeSurfer 8.2.0's program: the suite ``freesurfer-remesh``
(``validation/src/larmorx_validation/parity/freesurfer_remesh.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_remesh  # noqa: E402

if why := freesurfer_remesh.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_remesh.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_remesh_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
