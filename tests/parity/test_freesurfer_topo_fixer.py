# SPDX-License-Identifier: Apache-2.0
"""``mris_topo_fixer`` (the clean room of crate larmorx-fs-topology) against
FreeSurfer 8.2.0's: the suite ``freesurfer-topo-fixer``
(``validation/src/larmorx_validation/parity/freesurfer_topo_fixer.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_topo_fixer  # noqa: E402

if why := freesurfer_topo_fixer.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_topo_fixer.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_topo_fixer_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
