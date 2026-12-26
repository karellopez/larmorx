# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's work side by side: shares of the processors, a budget of memory, what fails."""

from __future__ import annotations

import logging
import os
import sys
import time

import pytest

from larmorx.pipelines.larmorprepx import parallel
from larmorx.pipelines.larmorprepx.parallel import Task, side_by_side


# (functions of the module: another process imports them)
def measured(seconds: float, *, n_threads: int, word: str = "x") -> tuple[int, int, str]:
    logging.getLogger("larmorx.larmorprepx").info("%s with %d", word, n_threads)
    time.sleep(seconds)
    return os.getpid(), n_threads, word


def fails(*, n_threads: int) -> None:
    raise ValueError("no such image")


def dies(*, n_threads: int) -> None:
    os._exit(3)


@pytest.fixture
def messages(caplog):
    log = logging.getLogger("larmorx.larmorprepx")
    log.addHandler(caplog.handler)
    log.setLevel(logging.DEBUG)
    yield caplog
    log.removeHandler(caplog.handler)
    log.setLevel(logging.NOTSET)


def test_side_by_side(messages):
    tasks = [Task(f"run {i}", measured, (0.1,), {"word": f"w{i}"}, 1.0) for i in range(3)]
    done = side_by_side(tasks, n_threads=5, memory=10)
    assert [d.name for d in done] == ["run 0", "run 1", "run 2"]
    assert [d.value[2] for d in done] == ["w0", "w1", "w2"]
    assert sum(d.value[1] for d in done) == 5  # every processor, none twice
    assert len({d.value[0] for d in done} | {os.getpid()}) == 4
    said = [r.getMessage() for r in messages.records]
    assert "3 runs, 3 at a time" in said and any(s.startswith("run 1: w1 with ") for s in said)


@pytest.mark.parametrize(("threads", "memory"), ((1, 100), (8, 1.5)))
def test_one_after_the_other(threads, memory):
    """One processor, or no memory for two: in this process, with every processor."""
    tasks = [Task(f"run {i}", measured, (0,), memory=1.0) for i in range(3)]
    done = side_by_side(tasks, n_threads=threads, memory=memory)
    assert {d.value[:2] for d in done} == {(os.getpid(), threads)}


def test_what_fails_does_not_stop_the_others():
    tasks = [Task("a", fails), Task("b", dies), Task("c", measured, (0,))]
    a, b, c = side_by_side(tasks, n_threads=3, memory=10)
    assert a.error == "ValueError: no such image" and "in fails" in a.trace
    assert b.error == "the process ended without a result (exit status 3)"
    assert c.error is None and c.value[1] == 1
    (alone,) = side_by_side([Task("a", fails)], n_threads=3)
    assert alone.error == a.error


def test_a_stopped_process_says_so():
    assert "memory is used up" in parallel._stopped(-9) if sys.platform != "win32" else True
    assert "exit status 1" in parallel._stopped(1)


def test_available_memory():
    found = parallel.available_memory()
    assert found is None or 0.1 < found < 1e5
