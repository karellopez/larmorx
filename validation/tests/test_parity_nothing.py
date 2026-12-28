# SPDX-License-Identifier: Apache-2.0
"""A parity run that compares nothing agrees with nothing: it says so and fails, on the command
line (status 4), in the report, and under pytest (``tests/parity/conftest.py``)."""

import shutil
import subprocess
import sys
from pathlib import Path

import pytest
from larmorx_validation import __main__ as cli
from larmorx_validation import parity

ROOT = Path(__file__).resolve().parents[2]


def suite(*what: str) -> parity.Suite:
    """A suite with a case for each word: ``same`` (one check that holds), ``silent`` (none), ``absent`` (skipped)."""

    def run_case(case, checks):
        if case.id.startswith("absent"):
            raise parity.Outcome(parity.SKIPPED, "the recording was not found")
        if case.id.startswith("same"):
            checks("equal", True)

    cases = [parity.Case(f"{w}-{k}", "made", f"a {w} case") for k, w in enumerate(what)]
    return parity.Suite(
        "nothing-test", "a made suite", "nothing", "nothing", [], lambda tier: cases, run_case
    )


def test_what_counts_as_nothing():
    def why(*what):
        return parity.nothing_compared(parity.run(suite(*what), "smoke"))

    assert why() == "no case was found"
    assert why("absent") == "the one case was skipped (the recording was not found)"
    assert why("absent", "absent").startswith("every one of the 2 cases was skipped (")
    assert why("absent", "same") is None
    # a case without a check is a failure, no agreement
    (silent,) = parity.run(suite("silent"), "smoke")
    assert silent.status == parity.FAIL and "no check" in silent.reason


@pytest.mark.parametrize(
    ("what", "more", "code", "says"),
    [
        ((), [], 4, "NOTHING COMPARED: no case was found on the smoke tier."),
        (("same",), ["--case", "zzz"], 4, "no case was found that --case 'zzz' matches"),
        (("absent",), [], 4, "NOTHING COMPARED: the one case was skipped"),
        (("absent",), ["--allow-none"], 0, "NOTHING COMPARED: the one case was skipped"),
        (("absent", "same"), [], 0, ""),
    ],
)
def test_the_command_line(monkeypatch, tmp_path, capsys, what, more, code, says):
    monkeypatch.setattr(cli, "_parity_suite", lambda name, implementation: suite(*what))
    name = "freesurfer-volmask"  # (a suite no other Python environment runs)
    assert cli.main(["parity", name, "--out", str(tmp_path / "out"), *more]) == code
    err = capsys.readouterr().err
    assert says in err and ("NOTHING COMPARED" in err) == bool(says)
    # no record of nothing, unless it was asked for; then it says what it is
    record = tmp_path / "out" / "nothing-test.md"
    assert record.is_file() == (code == 0)
    if code == 0:
        text = record.read_text(encoding="utf-8")
        assert ("**Nothing was compared: the one case was skipped" in text) == bool(says)
        assert ("**All cases agree.**" in text) != bool(says)


TEST = """
import pytest
from larmorx_validation import parity

def run_case(case, checks):
    if case.id == "absent":
        raise parity.Outcome(parity.SKIPPED, "no recording")
    checks("equal", True)

SUITE = parity.Suite("s", "s", "s", "s", [], None, run_case)
CASES = [parity.Case(w, "made", w) for w in {words!r}]

@pytest.mark.parametrize("case", CASES)
def test_parity(case):
    assert parity.run_one(SUITE, case).status in parity.OK_STATUSES
"""


@pytest.mark.parametrize(
    ("words", "code", "says"),
    [
        ([], 1, "nothing is compared"),
        (["absent", "absent"], 1, "NOTHING COMPARED: every case of "),
        (["absent", "same"], 0, "1 passed, 1 skipped"),
        (["same"], 0, "1 passed"),
    ],
)
def test_under_pytest(tmp_path, words, code, says):
    folder = tmp_path / "tests" / "parity"
    folder.mkdir(parents=True)
    shutil.copy(ROOT / "tests" / "parity" / "conftest.py", folder)
    (folder / "test_made.py").write_text(TEST.format(words=words), encoding="utf-8")
    (tmp_path / "pytest.ini").write_text("[pytest]\n", encoding="utf-8")
    p = subprocess.run(
        [sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", str(folder)],
        cwd=tmp_path, capture_output=True, text=True, check=False,
    )  # fmt: skip
    assert p.returncode == code, p.stdout + p.stderr
    assert says in p.stdout, p.stdout
