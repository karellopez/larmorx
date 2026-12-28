# SPDX-License-Identifier: Apache-2.0
"""A FreeSurfer run over its time limit is asked once more with time enough, unless a defect says that it never ends."""

from __future__ import annotations

import struct

import pytest
from larmorx_validation.parity import freesurfer_lines as lines
from larmorx_validation.parity.harness import CheckList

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


# ---------------------------------------------------------------- the recordings are read only

CALL = "-g 1 -mprage -W ctrl_vol.mgz bias_vol.mgz nu.mgz T1.mgz"
VOLUME = struct.pack(">7i", 1, 2, 2, 2, 1, 0, 0).ljust(284, b"\0") + bytes(range(8)) + bytes(20)


@pytest.fixture
def head(monkeypatch, tmp_path):
    """A made recording: recon-all's log with one call, the files that it read and wrote."""
    head = tmp_path / "subjects" / "s"
    for name in ("scripts", "mri"):
        (head / name).mkdir(parents=True)
    (head / "scripts" / "recon-all.log").write_text(f"\n mri_normalize {CALL} \n\n@#@FSTIME\n")
    for name in ("ctrl_vol.mgz", "bias_vol.mgz", "nu.mgz", "T1.mgz"):
        (head / "mri" / name).write_bytes(VOLUME)
    monkeypatch.setattr(lines, "folder_then", str)
    return head


def answering(monkeypatch, *writes):
    """larmorx's place taken by one that writes the volume to these names (in the case's folder, or whole)."""
    ran = []

    def larmorx(_program, words, where, _env, _mode):
        ran.append(words)
        for name in ("out.mgz", *writes):
            (where / name).write_bytes(VOLUME)
        return (0, "", ""), []

    monkeypatch.setattr(lines, "larmorx", larmorx)
    return ran


def test_an_output_of_a_recorded_call_is_named_in_the_cases_folder(head):
    (words,) = lines.logged_calls(head, "mri_normalize")
    inputs = [str(head / "mri" / n) for n in ("nu.mgz", "T1.mgz")]
    assert words == ["-g", "1", "-mprage", "-W", "ctrl_vol.mgz", "bias_vol.mgz", *inputs]
    assert not any(lines.is_recorded(w) for w in words[:-2])
    assert all(lines.is_recorded(w) for w in inputs)


def test_the_other_outputs_are_compared_with_the_recorded_ones(head, monkeypatch):
    (words,) = lines.logged_calls(head, "mri_normalize")
    beside = {n: head / "mri" / n for n in ("ctrl_vol.mgz", "bias_vol.mgz")}
    for writes, same in ((tuple(beside), True), (("ctrl_vol.mgz",), False)):
        ran = answering(monkeypatch, *writes)
        checks = CheckList()
        lines.compare_recorded("mri_normalize", words, head, checks, beside=beside)
        assert len(ran) == 2
        assert all(c.passed for c in checks.checks) == same


def test_a_call_that_would_write_into_a_recording_does_not_run(head, monkeypatch):
    ran = answering(monkeypatch)
    mri = head / "mri"
    for option in ("-W", "-w", "-r"):
        words = [option, f"{mri}/ctrl_vol.mgz", "bias.mgz", f"{mri}/nu.mgz", f"{mri}/T1.mgz"]
        with pytest.raises(ValueError, match=r"would write into the recording: .*ctrl_vol"):
            lines.compare_recorded("mri_normalize", words, head, CheckList())
    assert not ran


def test_a_call_that_wrote_into_a_recording_is_an_error(head, monkeypatch):
    mri = head / "mri"
    words = [f"{mri}/nu.mgz", f"{mri}/T1.mgz"]
    answering(monkeypatch, mri / "nu.mgz")
    with pytest.raises(RuntimeError, match=r"wrote into a recording: .*nu\.mgz"):
        lines.compare_recorded("mri_normalize", words, head, CheckList())
    # the same for a line that both programs run, FreeSurfer's first
    monkeypatch.setattr(lines, "larmorx", lambda *_: ((0, "", ""), []))
    monkeypatch.setattr(
        lines, "official", lambda *_: ((mri / "nu.mgz").write_bytes(VOLUME + b"1"), "", "")
    )
    at = lines.Folder(head.parents[1] / "case")
    at.where.mkdir()
    with pytest.raises(RuntimeError, match=r"wrote into a recording: .*nu\.mgz"):
        lines.run("mri_pretess", f"{mri}/nu.mgz out.mgz", at)
