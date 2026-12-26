# SPDX-License-Identifier: Apache-2.0
"""The clean rooms of ``crates/larmorx-fs-measures`` under random testing, by the programs' open black-box probes
(:mod:`larmorx_validation.difftest.probes`): the ``larmorx`` program of this checkout's release build
(``cargo build --release -p larmorx-cli``), or ``LARMORX_BIN``.
"""

from __future__ import annotations

import os
from collections.abc import Callable

from larmorx_validation.difftest.probes import REPO, probe_tool


def clean_room(program: str) -> Callable[[str], list[str]]:
    """The command of the clean room of ``program`` in a mode, two threads."""
    binary = os.environ.get("LARMORX_BIN") or str(REPO / "target/release/larmorx")

    def command(mode: str) -> list[str]:
        return [binary, "--n-threads", "2", "--implementation", "clean-room", "--upstream-defects", mode, "freesurfer", program]  # fmt: skip

    return command


MRIS_VOLMASK = probe_tool(
    "mris_volmask",
    "freesurfer-mris-volmask-probe",
    name="freesurfer-mris-volmask-clean-room",
    implementation="clean-room",
    command=clean_room("mris_volmask"),
    timeout=300,
)
