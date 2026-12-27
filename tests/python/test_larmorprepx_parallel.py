# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's work side by side: shares of the processors, a budget of memory, what fails."""

from __future__ import annotations

import logging
import os
import sys
import threading
import time

import pytest

from larmorx.pipelines.larmorprepx import parallel
from larmorx.pipelines.larmorprepx.parallel import Task, side_by_side
from larmorx.pipelines.larmorprepx.templates import Templates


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
    assert any(s.startswith("run 1: w1 with ") for s in said)


@pytest.mark.parametrize(("threads", "memory"), ((1, 100), (8, 1.5)))
def test_one_after_the_other(threads, memory):
    """One processor, or no memory for two: in this process, with every processor."""
    tasks = [Task(f"run {i}", measured, (0,), memory=1.0) for i in range(3)]
    done = side_by_side(tasks, n_threads=threads, memory=memory)
    assert {d.value[:2] for d in done} == {(os.getpid(), threads)}


def received(templates: Templates, *, n_threads: int) -> tuple[int, dict]:
    return os.getpid(), dict(templates.__dict__)


def test_templates_go_to_another_process(tmp_path):
    """TemplateFlow's client cannot be sent once it has fetched a file (a data base's connection, as a lock here): what every
    first run on a computer does before its functional images begin side by side."""
    templates = Templates(tmp_path)
    templates.__dict__["_client"] = threading.Lock()
    tasks = [Task(f"run {i}", received, (templates,)) for i in range(2)]
    for done in side_by_side(tasks, n_threads=2, memory=10):
        assert done.error is None and done.value[0] != os.getpid()
        assert done.value[1]["folder"] == tmp_path and "_client" not in done.value[1]
    assert "_client" in templates.__dict__  # here it stays


def test_what_follows_from_a_task(messages):
    """Each group's second task begins when its first is done, before the tasks that wait; its messages say whose they are."""
    begun, seen = [], []
    logging.getLogger("larmorx.larmorprepx").addFilter(
        lambda r: seen.append((parallel.group_of(r), r.getMessage())) or True
    )

    def then(task, result):
        begun.append(task.name)
        if task.name.startswith("second"):
            return []
        return [Task(f"second {task.group}", measured, (0,), {"word": "2"}, group=task.group)]

    first = [Task(f"first {g}", measured, (0.05,), {"word": g}, threads=2, group=g) for g in "abc"]
    try:
        done = side_by_side(first, n_threads=4, memory=10, then=then)
    finally:
        logging.getLogger("larmorx.larmorprepx").filters.clear()
    assert [d.name for d in done][:3] == ["first a", "first b", "first c"] and len(done) == 6
    assert begun.index("second a") > begun.index("first a") and len(begun) == 6
    assert all(d.value[1] >= 2 for d in done[:3])  # none with less than it needs
    said = {(group, text.split(" with")[0]) for group, text in seen}
    assert {("a", "first a: a"), ("c", "second c: 2")} <= said or done[-1].value[0] == os.getpid()


def test_nothing_more_begins_after_stop():
    tasks = [Task("a", fails), Task("b", measured, (0,)), Task("c", measured, (0,))]
    done = side_by_side(tasks, n_threads=1, then=lambda t, r: parallel.STOP if r.error else [])
    assert [d.name for d in done] == ["a"]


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
