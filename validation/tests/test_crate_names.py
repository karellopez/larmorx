# SPDX-License-Identifier: Apache-2.0
"""No two crates of one workspace may have a program or an example of the same name: cargo writes both into one file of the target folder
(`target/debug/examples/<name>`), and when both are linked at once the second fails on Windows (``LNK1104: cannot open file``), by chance.
Batch 179 (2026-12-27) was red on Windows for ARM for it: two crates had an example ``program``."""

from __future__ import annotations

import collections
import tomllib
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[2]
WORKSPACES = [".", "crates-freesurfer", "crates-gpl", "crates-nc"]


def outputs(crate: Path) -> list[tuple[str, str]]:
    """(kind, name) of every program and example that cargo builds of a crate, the ones it finds by itself included."""
    told = tomllib.loads((crate / "Cargo.toml").read_text(encoding="utf-8"))
    names = {(kind, x["name"]) for kind in ("bin", "example") for x in told.get(kind, [])}
    paths = {x.get("path") for kind in ("bin", "example") for x in told.get(kind, [])}
    for kind, folder in (("bin", "src/bin"), ("example", "examples")):
        for f in sorted((crate / folder).glob("*")):
            whole = f.suffix == ".rs" or (f / "main.rs").is_file()
            if whole and f.relative_to(crate).as_posix() not in paths:
                names.add((kind, f.stem))
    if (crate / "src" / "main.rs").is_file() and "src/main.rs" not in paths:
        names.add(("bin", told["package"]["name"]))
    return sorted(names)


@pytest.mark.parametrize("workspace", WORKSPACES)
def test_no_program_or_example_twice(workspace):
    root = REPO / workspace
    where = collections.defaultdict(set)
    crates = [p.parent for p in root.glob("crates/*/Cargo.toml" if workspace == "." else "*/Cargo.toml")]  # fmt: skip
    assert crates
    for crate in crates:
        for kind, name in outputs(crate):
            where[kind, name].add(crate.name)
    assert {k: sorted(v) for k, v in where.items() if len(v) > 1} == {}
