# SPDX-License-Identifier: Apache-2.0
"""``wb_command``'s replica (``larmorx-gpl``) against Connectome Workbench 2.2.1's program: the suites
``workbench-*`` (``validation/src/larmorx_validation/parity/workbench.py``)."""

import os

import pytest

parity = pytest.importorskip("larmorx_validation.parity")
from larmorx_validation.parity import workbench  # noqa: E402

if why := workbench.available():
    pytest.skip(why, allow_module_level=True)

TIER = os.environ.get("LARMORX_PARITY_TIER", "smoke")
CASES = [(suite, c) for suite in map(workbench.suite_of, workbench.commands()) for c in suite.cases(TIER)]  # fmt: skip


@pytest.mark.parametrize("suite, case", CASES, ids=[f"{s.name}-{c.id}" for s, c in CASES])
def test_workbench_parity(suite, case):
    result = parity.run_one(suite, case)
    problems = [f"{c.name}: {c.detail}" for c in result.failed_checks]
    assert result.status in parity.OK_STATUSES, "\n".join([result.reason, *problems])
