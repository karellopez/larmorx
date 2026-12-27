# SPDX-License-Identifier: Apache-2.0
"""``mri_surf2volseg``'s clean room (crate larmorx-fs-measures) against
FreeSurfer 8.2.0's program: the suite ``freesurfer-surf2volseg``
(``validation/src/larmorx_validation/parity/freesurfer_surf2volseg.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_surf2volseg  # noqa: E402

if why := freesurfer_surf2volseg.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_surf2volseg.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_surf2volseg_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
