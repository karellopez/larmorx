# SPDX-License-Identifier: Apache-2.0
"""The parity suites under pytest: the smoke tier's marker, and the oracle cache's findings.

When the whole directory passes at the smoke tier from a clean commit, a marker is written
(``<oracle cache>/markers/parity-smoke-<commit>.json``: the commit, the time, the result, the
counts, the larmorx extension's SHA-256), which ``scripts/record_golden.py`` reuses instead of
running the smoke tier again (decision log 2026-10-23, "no duplicate runs"). A run of part of
the directory (a file, ``-k``, ``-m``, ``--lf``, a deselection) writes none.

At the end, the runs of an original program that differed from their oracle-cache entries during
the session (findings, ``findings.jsonl``) are listed.

**In parallel** (pytest-xdist, 2026-10-30): ``scripts/orchestration/parity_smoke.py`` runs the
directory in two parts, every file but :data:`SERIAL` on pytest-xdist's workers and then the files
of :data:`SERIAL` alone, one test after the other; when both pass from a clean commit it writes the
same marker (:func:`write_smoke_marker`). A pytest-xdist worker never writes one (it sees only its
own tests' results), nor does a direct ``pytest -n`` run of the directory: its controller holds no
items, so the run is not :func:`_whole`.

**A run that compares nothing fails** (2026-12-27): a suite whose list of cases is empty is a failed
test (pytest alone would skip it), a case the suite skips is a skipped test (its reason kept), and a
file whose cases were all skipped that way ends the run with status 1, and no marker. A file that
skips itself (its original is not on this machine) is allowed as before.
"""

from __future__ import annotations

import datetime as dt
import functools
import hashlib
import json
import os
import subprocess
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
#: The files that run alone, after the others, when the directory runs in parallel
#: (``scripts/orchestration/parity_smoke.py``): they measure each process's peak memory and the
#: threads each call starts, which other work on the machine must not disturb.
SERIAL = ("test_memory_peak.py", "test_thread_pools.py")
_state: dict = {"deselected": 0, "findings": 0, "skipped_modules": set(), "files": {}}
#: What a skipped case's reason begins with (:func:`pytest_configure`).
NOT_COMPARED = "not compared: "


def _cache():
    """The oracle cache's ``store`` module, or ``None`` (the validation package is not here,
    as in CI)."""
    try:
        from larmorx_validation.oracle_cache import store
    except ImportError:
        return None
    return store


def _findings() -> list[str]:
    store = _cache()
    path = None if store is None else store.location() / "findings.jsonl"
    try:
        return path.read_text(encoding="utf-8").splitlines() if path else []
    except OSError:
        return []


def pytest_configure(config) -> None:
    """A case the suite could not compare (``SKIPPED``) is a skipped test, not a passed one."""
    try:
        from larmorx_validation import parity
    except ImportError:
        return
    if hasattr(parity.run_one, "__wrapped__"):
        return
    run_one = parity.run_one

    @functools.wraps(run_one)
    def seen(suite, case):
        result = run_one(suite, case)
        if result.status == parity.SKIPPED:
            pytest.skip(NOT_COMPARED + (result.reason.strip() or "the suite gives no reason"))
        return result

    parity.run_one = seen


@pytest.hookimpl(tryfirst=True)
def pytest_runtest_setup(item) -> None:
    """A suite without a case: pytest makes one skipped test of an empty list; here it fails."""
    if any("empty parameter set" in str(m.kwargs.get("reason")) for m in item.iter_markers("skip")):
        pytest.fail("the suite has no case on this tier: nothing is compared", pytrace=False)


def pytest_runtest_logreport(report) -> None:
    """Per file: the cases compared, and those the suite skipped (pytest-xdist's controller sees every worker's reports)."""
    if report.when != "call" and not (report.when == "setup" and report.skipped):
        return
    count = _state["files"].setdefault(report.nodeid.split("::")[0], [0, 0])
    if not report.skipped:
        count[0] += 1
    elif NOT_COMPARED in str(report.longrepr):
        count[1] += 1


def nothing_compared() -> list[str]:
    """The files whose cases were all skipped by their suites."""
    return sorted(f for f, (did, not_compared) in _state["files"].items() if not_compared and not did)  # fmt: skip


def pytest_sessionstart(session) -> None:
    _state["findings"] = len(_findings())
    _state["started"] = head_and_build()


def pytest_deselected(items) -> None:
    _state["deselected"] += len(items)


def pytest_collectreport(report) -> None:
    """A test module that skips itself (its oracle missing) still belongs to the directory."""
    path = str(getattr(report, "fspath", ""))
    if report.skipped and path.endswith(".py"):
        _state["skipped_modules"].add(Path(path).resolve())


def _git(*args: str) -> str:
    return subprocess.run(
        ["git", "-C", str(ROOT), *args], capture_output=True, text=True, check=True
    ).stdout.strip()


def extension_sha256() -> str | None:
    """The SHA-256 of the larmorx extension this run imported (the build that was tested)."""
    try:
        import larmorx._core as core
    except ImportError:
        return None
    return hashlib.sha256(Path(core.__file__).read_bytes()).hexdigest()


def head_and_build() -> tuple[str, str | None] | None:
    """The commit and the extension's SHA-256 at the start of a run: a marker is written only if
    neither moved by its end (a commit made during the run must not inherit its result)."""
    try:
        return _git("rev-parse", "HEAD"), extension_sha256()
    except (OSError, subprocess.CalledProcessError):
        return None


def _whole(session) -> bool:
    config = session.config
    collected = {Path(str(i.path)).resolve() for i in session.items}
    every = {p.resolve() for p in HERE.glob("test_*.py")}
    return (
        every <= collected | _state["skipped_modules"]
        and not _state["deselected"]
        and not config.getoption("keyword", "")
        and not config.getoption("markexpr", "")
        and not config.getoption("lf", False)
        and not config.getoption("failedfirst", False)
    )


def write_smoke_marker(
    tests: dict[str, int],
    collected: int,
    command: str,
    started: tuple[str, str | None] | None = None,
) -> Path | None:
    """The marker of a passing smoke tier of the whole directory at this clean commit and this
    build of the extension (``<oracle cache>/markers/parity-smoke-<commit>.json``), or ``None``
    when there is no cache, the tree is not clean, or the commit or the build is not the one the
    run started from (``started``, from ``head_and_build``)."""
    store = _cache()
    if store is None:
        return None
    try:
        commit = _git("rev-parse", "HEAD")
        dirty = _git("status", "--porcelain", "--untracked-files=no")
    except (OSError, subprocess.CalledProcessError):
        return None
    if dirty:
        return None  # a marker names the commit that passed: only from a clean tree
    if started is not None and started != (commit, extension_sha256()):
        return None  # HEAD or the build moved during the run: the run tested another state
    marker = {
        "commit": commit,
        "time": dt.datetime.now(dt.UTC).isoformat(timespec="seconds"),
        "result": "passed",
        "tier": "smoke",
        "tests": tests,
        "collected": collected,
        "extension_sha256": extension_sha256(),
        "command": command,
    }
    path = store.location() / "markers" / f"parity-smoke-{commit}.json"
    store.write_atomic(path, store.dumps(marker))
    return path


def pytest_sessionfinish(session, exitstatus) -> None:
    tier = os.environ.get("LARMORX_PARITY_TIER", "smoke")
    if hasattr(session.config, "workerinput"):
        return  # a pytest-xdist worker: its results are only its share of the run
    if nothing_compared() and exitstatus == 0:
        session.exitstatus = 1
        return
    if _cache() is None or exitstatus != 0 or tier != "smoke" or not _whole(session):
        return
    reporter = session.config.pluginmanager.get_plugin("terminalreporter")
    stats = getattr(reporter, "stats", {}) if reporter else {}
    path = write_smoke_marker(
        {k: len(v) for k, v in stats.items() if k in ("passed", "skipped", "failed")},
        session.testscollected,
        "pytest tests/parity",
        started=_state.get("started"),
    )
    if reporter and path is not None:
        reporter.write_line(f"parity smoke tier passed at {path.stem[13:25]}: marker {path}")


def pytest_terminal_summary(terminalreporter) -> None:
    for name in nothing_compared():
        terminalreporter.write_line(f"NOTHING COMPARED: every case of {name} was skipped", red=True)
    new = _findings()[_state["findings"] :]
    if not new:
        return
    terminalreporter.section("ORACLE CACHE: runs that differ from their stored entries")
    for line in new:
        d = json.loads(line)
        terminalreporter.write_line(
            f"{d.get('case', '?')}: {'; '.join(d.get('differences', []))[:300]} "
            f"(dispute {d.get('dispute')})"
        )
