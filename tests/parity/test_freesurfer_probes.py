# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's programs on the calls their probes draw: larmorx-freesurfer's replicas against
FreeSurfer 8.2.0's: the suite ``freesurfer-probes``
(``validation/src/larmorx_validation/parity/freesurfer_probes.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_probes  # noqa: E402

if why := freesurfer_probes.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_probes.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_probes_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
