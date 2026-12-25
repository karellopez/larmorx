# SPDX-License-Identifier: Apache-2.0
"""``wb_command -surface-sphere-project-unproject``'s clean room (``crates/larmorx-workbench``) judged by value against
Connectome Workbench 2.2.1 (``workbench.py``, ``specs/wb-command.md`` §10)."""

from larmorx_validation.parity.harness import Suite
from larmorx_validation.parity.workbench import suite_of


def suite() -> Suite:
    """The suite ``workbench-surface-sphere-project-unproject-clean-room``."""
    return suite_of("workbench-surface-sphere-project-unproject", clean_room=True)
