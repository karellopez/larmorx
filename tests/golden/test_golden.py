# SPDX-License-Identifier: Apache-2.0
"""Golden tests: every platform reproduces larmorx's own Linux x86_64 output, bit for bit
(CLAUDE.md rule 10, PLAN.md §11.4).

The cases are in ``registry.py``, their checksums in ``golden.json`` (written on Linux x86_64
by ``scripts/record_golden.py``). On a mismatch the test names the outputs that differ, by
how much at the recorded sample positions, and saves the outputs in
``$LARMORX_GOLDEN_MISMATCHES`` (CI uploads that directory). See ``docs/validation/golden.md``.
"""

from __future__ import annotations

import datetime
import importlib.util
import json
import os
import re
import sys
from pathlib import Path

import numpy as np
import pytest


def _load_registry():  # type: ignore[no-untyped-def]
    """``registry.py`` next to this file (the tests are not a package)."""
    name = "larmorx_golden_registry"
    if name in sys.modules:
        return sys.modules[name]
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name("registry.py"))
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


registry = _load_registry()

HOW_TO = (
    "Add a case to tests/golden/registry.py naming them in `covers`, record the checksums on "
    "Linux x86_64 (python scripts/record_golden.py) and commit tests/golden/golden.json; see "
    "docs/validation/golden.md, 'Adding a golden case'."
)
#: The mismatching outputs saved at most (bytes), so the CI artifact stays small.
MAX_DUMP_BYTES = 50 << 20


@pytest.fixture(scope="session")
def golden() -> dict:
    with open(registry.GOLDEN_JSON, encoding="utf-8") as f:
        return json.load(f)


@pytest.fixture(scope="session")
def inputs(tmp_path_factory: pytest.TempPathFactory):  # type: ignore[no-untyped-def]
    return registry.Inputs(tmp_path_factory.mktemp("golden-inputs"))


def _dump_root(tmp_path: Path) -> Path:
    env = os.environ.get("LARMORX_GOLDEN_MISMATCHES")
    return Path(env) if env else tmp_path / "mismatches"


def _size(root: Path) -> int:
    return sum(p.stat().st_size for p in root.rglob("*") if p.is_file()) if root.exists() else 0


@pytest.mark.parametrize("case_id", sorted(registry.CASES))
def test_golden(case_id: str, golden: dict, inputs, tmp_path: Path) -> None:  # type: ignore[no-untyped-def]
    recorded = golden["cases"].get(case_id)
    if recorded is None:
        pytest.fail(f"{case_id} has no recorded checksums. {HOW_TO}")
    work = tmp_path / "work"
    work.mkdir()
    outputs = registry.CASES[case_id].run(registry.Context(work, inputs))
    # (looked at where the sums are recorded: elsewhere such an output differs from its sum anyway)
    if sys.platform == "linux" and (named := registry.names_the_system(outputs)):
        pytest.fail(
            f"{case_id} names the system it runs on, so no other gives it: hide it. {named}"
        )
    if os.environ.get("GITHUB_ACTIONS") != "true" and (named := registry.names_the_day(outputs)):
        pytest.fail(f"{case_id} names the day it runs on: hide it. {named}")
    actual = registry.fingerprints(outputs)
    problems = registry.compare(recorded, actual)
    if problems:
        root = _dump_root(tmp_path)
        saved = "not saved (the artifact is full)"
        if _size(root) < MAX_DUMP_BYTES:
            names = registry.mismatched(recorded, actual)
            saved = f"saved in {registry.dump(case_id, outputs, names, root)}"
        source = golden["recorded"]
        if os.environ.get("GITHUB_ACTIONS") == "true":
            # A workflow annotation: unlike the job log, GitHub's API serves annotations of a
            # public repository without a login, so the mismatches can be read from anywhere.
            detail = "; ".join(problems).replace("%", "%25").replace("\n", " ")
            sys.__stdout__.write(f"::error title=golden {case_id}::{detail[:900]}\n")
            sys.__stdout__.flush()
        pytest.fail(
            f"{case_id} differs from larmorx on Linux x86_64 (recorded from "
            f"{source['commit'][:12]} on {source['date']}):\n  "
            + "\n  ".join(problems)
            + f"\nOutputs {saved}; `python scripts/record_golden.py --compare <dir>` on Linux "
            "x86_64 measures the full difference."
        )


def test_an_output_that_names_the_system_is_found() -> None:
    text = np.frombuffer(b"one\nLinux  5.1 x\n", np.uint8)
    assert registry.names_the_system({"a": "on Darwin", "b": text, "c": np.zeros(4)}) == [
        "a: on Darwin",
        "b: Linux  5.1 x",
    ]
    others = {"a": "a Linuxoid", "b": b"/usr/Linux/x", "c": "<system> *", "d": "LinuxMint"}
    assert registry.names_the_system(others) == []
    windows, linux = registry._system_words("11"), registry._system_words("6.8.0-138-generic")
    assert not windows.search(b"1.412115 0028|0011:=24") and windows.search(b"on Windows_NT 11")
    assert linux.search(b"kernel 6.8.0-138-generic x") and not linux.search(b"6.8.0")


def test_an_output_that_names_the_day_is_found() -> None:
    words = registry._day_words(datetime.date(2026, 12, 26))
    for text in (b"made 2026-12-26", b"2026/12/26", b"x\nSat  *\n", b"Dec 26 2026", b"Sat"):
        assert words.search(text), text
    for text in (b"Fri  *", b"2026-12-25", b"a Sat ", b"Saturn", b"26 12"):
        assert not words.search(text), text


def test_every_tool_operation_and_function_has_a_case(golden: dict) -> None:
    """The CLI tools of every family, every ImageMath operation and every public function
    (``registry.NAMESPACES``) need a golden case, and ``golden.json`` must match the
    registry."""
    covered: set[str] = set()
    unknown = []
    for case in registry.CASES.values():
        for name in case.covers:
            try:
                covered.add(registry.covered_key(name))
            except (AttributeError, KeyError):
                unknown.append(f"{case.id}: {name}")
    missing = sorted(name for key, name in registry.required().items() if key not in covered)
    stale = sorted(set(golden["cases"]) - set(registry.CASES))
    messages = []
    if missing:
        messages.append(f"No golden case covers: {', '.join(missing)}. {HOW_TO}")
    if unknown:
        messages.append(f"`covers` names that do not exist: {', '.join(unknown)}")
    if stale:
        messages.append(
            f"golden.json has cases the registry no longer has: {', '.join(stale)}; re-record "
            "(python scripts/record_golden.py)."
        )
    assert not messages, "\n".join(messages)


def test_tools_with_only_a_replica_have_golden_cases_of_their_own() -> None:
    """The tools and functions that only the replica runs (:func:`registry.replica_only`) are
    covered by the replicas' golden cases (the AFNI replicas' in ``crates/larmorx-cli``,
    ``crates-nc``'s), which ``cargo test`` runs on every platform."""
    cases = "".join(p.read_text(encoding="utf-8") for p in registry.REPLICA_GOLDEN)
    root = Path(__file__).resolve().parents[2]
    freesurfer = "".join(
        p.read_text(encoding="utf-8")
        for d in registry.FREESURFER_TESTS
        for p in sorted((root / d).rglob("tests/**/*.rs"))
        if "target" not in p.relative_to(root).parts
    )

    def covered(tool: str) -> bool:
        family, name = tool.split(maxsplit=1)
        if family == "freesurfer":
            return re.search(rf"(?<![\w.-]){re.escape(name)}(?![\w-])", freesurfer) is not None
        return f'tool: "{tool}"' in cases

    missing = sorted({tool for tool in registry.replica_only().values() if not covered(tool)})
    where = " or ".join(str(p) for p in (*registry.REPLICA_GOLDEN, *registry.FREESURFER_TESTS))
    assert not missing, f"no golden case in {where} for {', '.join(missing)}"
