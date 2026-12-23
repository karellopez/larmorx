# SPDX-License-Identifier: Apache-2.0
"""No program holds the lock of standard error while it runs: a panic in one of a tool's threads prints its message
there, waits for the lock for ever, and the program hangs instead of failing (found in ``larmorx-gpl``, 2026-12-23)."""

from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HELD = re.compile(r"stderr\(\)\s*\.lock\(\)")


def sources() -> list[Path]:
    """The programs' own files: every ``*-cli`` crate and every crate with a ``main.rs``."""
    found = set()
    for space in ("crates", "crates-nc", "crates-gpl", "crates-freesurfer"):
        for crate in (ROOT / space).iterdir():
            if crate.name.endswith("-cli") or (crate / "src/main.rs").is_file():
                found.update((crate / "src").rglob("*.rs"))
    return sorted(found)


def test_no_program_holds_standard_error() -> None:
    files = sources()
    assert len({p.relative_to(ROOT).parts[0] for p in files}) == 4
    held = [
        f"{p.relative_to(ROOT)}:{t[: m.start()].count(chr(10)) + 1}"
        for p in files
        for t in [p.read_text(encoding="utf-8")]
        for m in HELD.finditer(t)
    ]
    assert not held, f"standard error held for a whole run (write to io::stderr() itself): {held}"
