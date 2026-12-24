# SPDX-License-Identifier: Apache-2.0
"""Parity of ``wb_command -create-signed-distance-volume`` with Connectome Workbench 2.2.1 (``workbench.py``)."""

from larmorx_validation.parity.harness import Suite
from larmorx_validation.parity.workbench import suite_of


def suite() -> Suite:
    """The suite ``workbench-create-signed-distance-volume``."""
    return suite_of("workbench-create-signed-distance-volume")
