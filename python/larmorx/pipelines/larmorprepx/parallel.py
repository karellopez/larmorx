# SPDX-License-Identifier: Apache-2.0
"""Work done side by side within one budget of processors and memory (docs/larmorprepx/design.md, "Threads and
memory").

Most steps of a functional run keep one processor busy, and the anatomy's registrations gain little beyond a few, so several
tasks at once finish much sooner than one after the other with every processor. :func:`side_by_side` gives each :class:`Task` a
process of its own (started anew, "spawn", the same way on every system) and its share of the processors; a task starts when
processors are free and its memory fits. What a task leaves may bring further tasks: a participant's functional runs begin when its
anatomy is done, whatever the other participants are at. No result depends on what runs beside it: a stage's result never depends on
its threads. A process that fails, or that the system stops, is reported; the others go on.
"""

from __future__ import annotations

import logging
import logging.handlers
import multiprocessing
import os
import signal
import sys
import threading
import traceback
from collections import defaultdict
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass, field
from multiprocessing.connection import wait
from typing import Any

__all__ = ["STOP", "Result", "Task", "available_memory", "group_of", "side_by_side"]

_LOGGER = logging.getLogger("larmorx.larmorprepx")


@dataclass(frozen=True)
class Task:
    """``function(*args, n_threads=<its share>, **kwargs)``, and about how much memory it takes (GB). Everything here
    goes to another process: ``function`` is one of a module, the arguments are plain data. ``threads``: the
    processors it gets at least when there are so many; ``group``: whose task it is (a participant), which its messages
    carry."""

    name: str
    function: Callable[..., Any]
    args: tuple = ()
    kwargs: Mapping[str, Any] = field(default_factory=dict)
    memory: float = 0.0
    threads: int = 1
    group: str | None = None


@dataclass(frozen=True)
class Result:
    """What a task returned, or its error in words and its traceback."""

    name: str
    value: Any = None
    error: str | None = None
    trace: str = ""


#: What :func:`side_by_side`'s ``then`` returns to begin nothing more (this very list).
STOP: list[Task] = []


def available_memory() -> float | None:
    """The memory this computer has free for programs now (GB), or ``None`` where the system does not say."""
    try:
        if sys.platform == "win32":
            import ctypes

            class Status(ctypes.Structure):
                _fields_ = (
                    ("length", ctypes.c_ulong), ("load", ctypes.c_ulong),
                    *((name, ctypes.c_ulonglong) for name in ("total", "free", "a", "b", "c", "d", "e")),
                )  # fmt: skip

            status = Status(length=ctypes.sizeof(Status))
            ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status))
            return status.free / 1e9
        if sys.platform.startswith("linux"):
            with open("/proc/meminfo", encoding="ascii") as f:
                for line in f:
                    if line.startswith("MemAvailable:"):
                        return int(line.split()[1]) * 1024 / 1e9
        # macOS says what there is, not what is free: half of it
        return os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES") / 2e9
    except (OSError, ValueError, AttributeError):
        return None


def side_by_side(
    tasks: Sequence[Task],
    *,
    n_threads: int,
    memory: float | None = None,
    then: Callable[[Task, Result], Sequence[Task]] | None = None,
) -> list[Result]:
    """The results of ``tasks``, in their order, those that ``then`` added after them. ``memory``: the budget (GB; ``None``:
    what the computer has free). ``then``: called here whenever a task has ended, gives the tasks that follow from it: they come
    before those that wait (:data:`STOP`: nothing more begins). A task that has everything for itself runs in this process."""
    if memory is None:
        memory = available_memory()
    context = multiprocessing.get_context("spawn")
    waiting, running = list(enumerate(tasks)), {}
    results: dict[int, Result] = {}
    count, free = len(waiting), n_threads
    messages = listener = None
    forward = _Forward()

    def ended(number: int, task: Task, result: Result) -> None:
        nonlocal count
        results[number] = result
        if then is None:
            return
        more = then(task, result)
        if more is STOP:
            waiting.clear()
            return
        waiting[:0] = list(enumerate(more, count))
        count += len(more)

    try:
        while waiting or running:
            while waiting and free > 0:
                used = sum(task.memory for _, task, _, _ in running.values())
                least = [min(t.threads, n_threads) for _, t in waiting]
                fit = _fitting(waiting, least, free, None if memory is None else memory - used)
                if not fit and running:
                    break
                number, task = waiting.pop(0)
                share = free
                if fit > 1:  # an even part, but what the others need at least stays
                    share = max(min(-(-free // fit), free - sum(least[1:fit])), least[0])
                if not running and fit <= 1:  # nothing beside it: here
                    ended(number, task, _here(task, share))
                    continue
                if listener is None:
                    messages = context.Queue()
                    listener = logging.handlers.QueueListener(messages, forward)
                    listener.start()
                ours, theirs = context.Pipe(duplex=False)
                process = context.Process(
                    target=_apart,
                    args=(number, task, share, theirs, messages),
                    name=task.name,
                    daemon=True,
                )
                process.start()
                theirs.close()
                running[ours] = (number, task, share, process)
                free -= share
            for connection in wait(list(running)) if running else ():
                number, task, share, process = running.pop(connection)  # type: ignore[call-overload]
                try:
                    result = connection.recv()  # type: ignore[union-attr]
                    forward.said[number].wait(10)  # its messages come another way
                except EOFError:  # it ended without a word
                    process.join()
                    result = Result(task.name, error=_stopped(process.exitcode))
                process.join()
                free += share
                ended(number, task, result)
    finally:
        for _, _, _, process in running.values():  # interrupted: nothing goes on unseen
            process.terminate()
        if listener is not None:
            listener.stop()
    return [results[i] for i in sorted(results)]


def _fitting(
    waiting: Sequence[tuple[int, Task]], least: Sequence[int], free: int, memory: float | None
) -> int:
    """How many of the ``waiting`` tasks, from the first on, could begin now, with ``free`` processors (``least``: what each needs)
    and ``memory``."""
    count, needed, processors = 0, 0.0, 0
    for (_, task), at_least in zip(waiting, least, strict=True):
        needed += task.memory
        processors += at_least
        if processors > free or (memory is not None and needed > memory):
            break
        count += 1
    return count


def _stopped(code: int | None) -> str:
    if code is not None and code < 0:
        name = signal.Signals(-code).name
        more = ": the system stops a program that way when the memory is used up" * (-code == 9)
        return f"the process was stopped by {name}{more}"
    return f"the process ended without a result (exit status {code})"


#: Whose task runs in this process now.
_group: list[str | None] = [None]


def group_of(record: logging.LogRecord) -> str | None:
    """Whose task said a message."""
    return getattr(record, "group", _group[0])


def _here(task: Task, n_threads: int) -> Result:
    _group[0] = task.group
    try:
        return Result(task.name, task.function(*task.args, n_threads=n_threads, **task.kwargs))
    except Exception as exc:
        return Result(task.name, None, f"{type(exc).__name__}: {exc}", traceback.format_exc())
    finally:
        _group[0] = None


@dataclass(frozen=True)
class _Last:
    """What a task's process sends after its last message."""

    number: int


class _Forward(logging.Handler):
    """The processes' messages given to the pipeline's own handlers. ``said``: the tasks whose last one has come."""

    def __init__(self) -> None:
        super().__init__()
        self.said: dict[int, threading.Event] = defaultdict(threading.Event)

    def handle(self, record: Any) -> bool:
        if isinstance(record, _Last):
            self.said[record.number].set()
            return True
        return bool(super().handle(record))

    def emit(self, record: logging.LogRecord) -> None:
        _LOGGER.handle(record)


class _Named(logging.Filter):
    """The task's name before each of its messages, and whose it is."""

    def __init__(self, task: Task) -> None:
        super().__init__()
        self.task = task

    def filter(self, record: logging.LogRecord) -> bool:
        text = record.getMessage()
        if not text.startswith(self.task.name):
            text = f"{self.task.name}: {text}"
        record.msg, record.args = text, None
        record.group = self.task.group
        return True


def _apart(number: int, task: Task, n_threads: int, connection: Any, messages: Any) -> None:
    """A task in its process. An interruption is the first process's to handle."""
    signal.signal(signal.SIGINT, signal.SIG_IGN)
    handler = logging.handlers.QueueHandler(messages)
    handler.addFilter(_Named(task))
    logging.getLogger("larmorx").addHandler(logging.NullHandler())
    _LOGGER.addHandler(handler)
    _LOGGER.setLevel(logging.DEBUG)
    _LOGGER.propagate = False
    result = _here(task, n_threads)
    messages.put(_Last(number))
    connection.send(result)
    connection.close()
