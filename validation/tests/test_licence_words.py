# SPDX-License-Identifier: Apache-2.0
"""``larmorx_validation.licence_words``: what never reaches an official program of FreeSurfer."""

from __future__ import annotations

import pytest
from larmorx_validation.licence_words import refused


@pytest.mark.parametrize(
    "word",
    ["-debug", "--debug", "--debug-vertex", "-debug_voxel", "--tps-debug", "-diag", "--diag-show",
     "--Gdiag_no", "--gdiagno", "-DEBUG", "-diagonly"],
)  # fmt: skip
def test_a_debug_word_is_refused(word: str) -> None:
    assert refused(["--i", "a.mgz", word, "3"]) == word


def test_what_may_run_and_what_a_program_watches() -> None:
    line = ["--mov", "debug.mgz", "-v", "12", "-w", "1", "--verbose", "diag/o.lta"]
    assert refused(line) is None
    assert refused(line, watch=("-V", "-w")) == "-v"
    assert refused([], env=["PATH", "DIAG_NO"]) == "DIAG_NO"
    assert refused([], env=["PATH", "OMP_NUM_THREADS"]) is None
