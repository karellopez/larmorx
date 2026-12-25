# SPDX-License-Identifier: Apache-2.0
"""``mri_label2label``'s clean room (crate larmorx-fs-measures) against
FreeSurfer 8.2.0's program: the suite ``freesurfer-label2label``
(``validation/src/larmorx_validation/parity/freesurfer_label2label.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_label2label  # noqa: E402

from larmorx import _replica  # noqa: E402

if why := freesurfer_label2label.available():
    pytest.skip(why, allow_module_level=True)
if not _replica.registry()[("freesurfer", "mri_label2label")].original:
    pytest.skip(
        "mri_label2label's clean room is not in the command line yet", allow_module_level=True
    )

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_label2label.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_label2label_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
