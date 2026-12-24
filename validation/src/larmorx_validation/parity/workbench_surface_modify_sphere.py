# SPDX-License-Identifier: Apache-2.0
"""Parity of ``wb_command -surface-modify-sphere`` with Connectome Workbench 2.2.1 (``workbench.py``)."""

from larmorx_validation.parity.harness import Suite
from larmorx_validation.parity.workbench import suite_of


def suite() -> Suite:
    """The suite ``workbench-surface-modify-sphere``."""
    return suite_of("workbench-surface-modify-sphere")
