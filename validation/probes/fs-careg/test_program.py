# SPDX-License-Identifier: Apache-2.0
"""program.py's verdicts and counts (track A's relay 79): an official hang on a case whose
official outcome depends on memory counts as "memory" like an abort or a crash.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it names the replica's probe cases).

    python -P -m pytest -q -p no:cacheprovider validation/probes/fs-careg/test_program.py
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

_SPEC = importlib.util.spec_from_file_location(
    "fs_careg_program", Path(__file__).with_name("program.py")
)
program = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(program)

HANG = "mapren-align-bigvent-grad"


def _port(notes: list[str], stderr: str = "") -> dict:
    return {"status": 0, "stdout": "", "stderr": stderr, "files": {}, "notes": notes}


def test_an_official_hang_counts_as_memory_when_the_port_notes_the_defect() -> None:
    off = {"status": "TIMEOUT"}
    assert program.classify(HANG, off, _port(["FS-1420"]), "reproduce", "status") == (
        "memory (FS-1420: FreeSurfer TIMEOUT)",
        "memory",
    )
    # the fix row says so too, but only the reproduce row is counted
    assert program.classify(HANG, off, _port(["FS-1420"]), "fix", "status")[1] is None


def test_aborts_and_crashes_count_as_before() -> None:
    for status in ("CRASH 6", "CRASH 11"):
        verdict, count = program.classify(
            HANG, {"status": status}, _port(["FS-1420"]), "reproduce", "x"
        )
        assert verdict == f"memory (FS-1420: FreeSurfer {status})" and count == "memory"


def test_a_hang_without_the_note_or_outside_the_cases_is_a_difference() -> None:
    off = {"status": "TIMEOUT"}
    assert program.classify(HANG, off, _port([]), "reproduce", "status") == ("status", None)
    assert program.classify("small-default", off, _port(["FS-1420"]), "reproduce", "status") == (
        "status",
        None,
    )
    # an official run that ended is compared: a difference stays one
    assert program.classify(HANG, {"status": 0}, _port(["FS-1420"]), "reproduce", "stdout") == (
        "stdout",
        None,
    )


def test_the_other_verdicts() -> None:
    off = {"status": 0}
    assert program.classify("x", off, _port([], "a is not ported yet"), "reproduce", "d") == (
        "not ported",
        "not_ported",
    )
    assert program.classify("x", off, _port([], "a is not ported yet"), "fix", "d") == (
        "not ported",
        None,
    )
    assert program.classify("grad-x", off, _port(["FS-1419"]), "reproduce", "d") == (
        "memory (FS-1419)",
        "memory",
    )
    assert program.classify("x", off, _port(["FS-9"]), "fix", None) == (
        "identical (notes FS-9)",
        "fix_identical",
    )
    assert program.classify("x", off, _port(["FS-9"]), "fix", "d") == ("noted: d", "fix_noted")
    assert program.classify("x", off, _port([]), "reproduce", None) == (
        "identical",
        "reproduce_identical",
    )


def test_the_hang_cases_have_a_short_limit() -> None:
    assert program.HANG_LIMIT <= 900
    assert set(program.MEMORY_IF_CRASH.values()) == {"FS-1420"}
    assert "TIMEOUT" in program.MEMORY_OUTCOMES
