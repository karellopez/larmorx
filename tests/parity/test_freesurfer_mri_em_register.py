# SPDX-License-Identifier: Apache-2.0
"""``mri_em_register``'s clean room (crate larmorx-fs-atlas) against FreeSurfer 8.2.0's program: the
suite ``freesurfer-mri-em-register-clean-room``
(``validation/src/larmorx_validation/parity/freesurfer_mri_em_register.py``). The smoke tier holds the
command lines, recon-all's two calls on a head, ten option sets on the small atlas and the thread
counts; the standard tier every head's seven inputs and every option set."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import freesurfer_mri_em_register  # noqa: E402

if why := freesurfer_mri_em_register.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
SUITE = freesurfer_mri_em_register.suite()
CASES = SUITE.cases(TIER)


@pytest.mark.parametrize("case", CASES, ids=[c.id for c in CASES])
def test_freesurfer_mri_em_register_parity(case):
    result = parity.run_one(SUITE, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
