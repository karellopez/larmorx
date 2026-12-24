# SPDX-License-Identifier: Apache-2.0
"""Parity of ``wb_command -surface-sphere-project-unproject`` with Connectome Workbench 2.2.1 (``workbench.py``)."""

from larmorx_validation.parity.harness import Suite
from larmorx_validation.parity.workbench import suite_of


def suite() -> Suite:
    """The suite ``workbench-surface-sphere-project-unproject``."""
    return suite_of("workbench-surface-sphere-project-unproject")
