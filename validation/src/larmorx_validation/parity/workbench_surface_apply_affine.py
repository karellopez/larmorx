# SPDX-License-Identifier: Apache-2.0
"""Parity of ``wb_command -surface-apply-affine`` with Connectome Workbench 2.2.1 (``workbench.py``)."""

from larmorx_validation.parity.harness import Suite
from larmorx_validation.parity.workbench import suite_of


def suite() -> Suite:
    """The suite ``workbench-surface-apply-affine``."""
    return suite_of("workbench-surface-apply-affine")
