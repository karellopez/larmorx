# SPDX-License-Identifier: Apache-2.0
"""mri_info's suite tells FreeSurfer's own variation from a difference: on a file that ends inside a number FreeSurfer
prints what its memory held (half of its runs the same words, half of them others), larmorx one answer."""

from __future__ import annotations

from contextlib import nullcontext
from pathlib import Path

import pytest
from larmorx_validation.parity import freesurfer_mri_info as suite

USUAL, ODD, OURS = (
    (0, "", words) for words in ("", "length was -447348736", "read entry index 120")
)


@pytest.fixture
def answers(monkeypatch):
    """FreeSurfer's first answer, then those of its later runs; larmorx's own is always the same."""

    def give(first, later):
        after = iter(later)
        monkeypatch.setattr(suite, "runs", lambda *_: ((first, {}), (OURS, {}), (OURS, {}), [], []))
        monkeypatch.setattr(suite, "official", lambda *_: next(after))
        monkeypatch.setattr(suite, "capped", nullcontext)
        return suite.compare("v.mgz --dim", Path("no-such-folder"))

    return give


def test_the_first_run_counts_among_freesurfers_own(answers):
    """Eight later runs that agree with each other and not with the first (2026-12-24)."""
    assert answers(ODD, [USUAL] * 8) == ("", "FreeSurfer's own runs differ")


def test_a_later_run_that_differs(answers):
    assert answers(USUAL, [USUAL] * 5 + [ODD] + [USUAL] * 2) == ("", "FreeSurfer's own runs differ")


def test_a_difference_from_one_steady_answer_stays_one(answers):
    problem, _ = answers(USUAL, [USUAL] * 8)
    assert problem.startswith("reproduce: ")
