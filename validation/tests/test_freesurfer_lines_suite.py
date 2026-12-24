# SPDX-License-Identifier: Apache-2.0
"""A FreeSurfer run over its time limit is asked once more with time enough, unless a defect says that it never ends."""

from __future__ import annotations

import pytest
from larmorx_validation.parity import freesurfer_lines as lines

ANSWER = ((0, "done\n", ""), {"o.mgz": b"voxels"})
OVER = ((None, "", ""), {})


@pytest.fixture
def asked(monkeypatch, tmp_path):
    """``compare`` with FreeSurfer's answers given one after the other: what it says, and the time limits it asked for."""

    def give(theirs, named=()):
        after, limits = iter(theirs), []

        def run(_program, _line, _at, _mask=str, seconds=60):
            limits.append(seconds)
            return lines.Runs(next(after), ANSWER, ANSWER, [], list(named))

        monkeypatch.setattr(lines, "run", run)
        return lines.compare("mri_normalize", "u8.mgz out.mgz", lines.Folder(tmp_path)), limits

    return give


def test_a_slow_run_is_asked_once_more(asked):
    assert asked([OVER, ANSWER]) == (("", "the same"), [60, lines.PATIENCE])


def test_a_run_that_never_ends_stays_a_problem(asked):
    (problem, _), limits = asked([OVER, OVER])
    assert problem.startswith("FreeSurfer did not end in its time") and limits == [
        60,
        lines.PATIENCE,
    ]


def test_a_defect_that_never_ends_is_not_waited_for(asked):
    named = [f"larmorx: upstream defect {lines.ENDLESS[0]} (FreeSurfer) corrected: it never ends"]
    assert asked([OVER], named) == (("", "FreeSurfer never ends"), [60])


def test_an_answer_in_time_is_asked_once(asked):
    assert asked([ANSWER]) == (("", "the same"), [60])
