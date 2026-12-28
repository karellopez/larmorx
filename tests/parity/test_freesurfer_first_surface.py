# SPDX-License-Identifier: Apache-2.0
"""The small programs around the cortex's first surface (clean rooms of crate larmorx-fs-topology) against
FreeSurfer 8.2.0's: the suite ``freesurfer-first-surface``
(``validation/src/larmorx_validation/parity/freesurfer_first_surface.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_first_surface  # noqa: E402

if why := freesurfer_first_surface.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_first_surface.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_first_surface_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
