# SPDX-License-Identifier: Apache-2.0
"""Work done side by side within one budget of processors and memory (docs/larmorprepx/design.md, "Threads and
memory").

Most steps of a functional run keep one processor busy, so several runs at once finish much sooner than one after the
other with every processor. :func:`side_by_side` gives each :class:`Task` a process of its own (started anew, "spawn", the
same way on every system) and its share of the processors; a task starts when a place is free and its memory
fits. No result depends on what runs beside it: a stage's result never depends on its threads. A process that fails, or that the
system stops, is reported; the others go on.
"""

from __future__ import annotations

import logging
import logging.handlers
import multiprocessing
import os
import signal
import sys
import traceback
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass, field
from multiprocessing.connection import wait
from typing import Any

__all__ = ["Result", "Task", "available_memory", "side_by_side"]

_LOGGER = logging.getLogger("larmorx.larmorprepx")


@dataclass(frozen=True)
class Task:
    """``function(*args, n_threads=<its share>, **kwargs)``, and about how much memory it takes (GB). Everything here
    goes to another process: ``function`` is one of a module, the arguments are plain data."""

    name: str
    function: Callable[..., Any]
    args: tuple = ()
    kwargs: Mapping[str, Any] = field(default_factory=dict)
    memory: float = 0.0


@dataclass(frozen=True)
class Result:
    """What a task returned, or its error in words and its traceback."""

    name: str
    value: Any = None
    error: str | None = None
    trace: str = ""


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
    tasks: Sequence[Task], *, n_threads: int, memory: float | None = None
) -> list[Result]:
    """The results of ``tasks``, in their order. ``memory``: the budget (GB; ``None``: what the computer has
    free). One task, one processor, or no memory for two: here, one after the other."""
    if memory is None:
        memory = available_memory()
    places = min(len(tasks), n_threads)
    if memory is not None:  # the largest that could meet
        needs = sorted((t.memory for t in tasks), reverse=True)
        while places > 1 and sum(needs[:places]) > memory:
            places -= 1
    if places <= 1:
        return [_here(t, n_threads) for t in tasks]
    _LOGGER.info("%d runs, %d at a time", len(tasks), places)
    shares = [n_threads // places + (i < n_threads % places) for i in range(places)]
    context = multiprocessing.get_context("spawn")
    messages = context.Queue()
    listener = logging.handlers.QueueListener(messages, _Forward())
    waiting, running = list(enumerate(tasks)), {}
    results: dict[int, Result] = {}
    listener.start()
    try:
        while waiting or running:
            while waiting and shares:
                number, task = waiting.pop(0)
                share = shares.pop(0)
                ours, theirs = context.Pipe(duplex=False)
                process = context.Process(
                    target=_apart, args=(task, share, theirs, messages), name=task.name, daemon=True
                )
                process.start()
                theirs.close()
                running[ours] = (number, task, share, process)
            for connection in wait(list(running)):
                number, task, share, process = running.pop(connection)  # type: ignore[index]
                try:
                    results[number] = connection.recv()  # type: ignore[union-attr]
                except EOFError:  # it ended without a word
                    process.join()
                    results[number] = Result(task.name, error=_stopped(process.exitcode))
                process.join()
                shares.append(share)
    finally:
        for _, _, _, process in running.values():  # interrupted: nothing goes on unseen
            process.terminate()
        listener.stop()
    return [results[i] for i in range(len(tasks))]


def _stopped(code: int | None) -> str:
    if code is not None and code < 0:
        name = signal.Signals(-code).name
        more = ": the system stops a program that way when the memory is used up" * (-code == 9)
        return f"the process was stopped by {name}{more}"
    return f"the process ended without a result (exit status {code})"


def _here(task: Task, n_threads: int) -> Result:
    try:
        return Result(task.name, task.function(*task.args, n_threads=n_threads, **task.kwargs))
    except Exception as exc:
        return Result(task.name, None, f"{type(exc).__name__}: {exc}", traceback.format_exc())


class _Forward(logging.Handler):
    """A process's messages given to the pipeline's own handlers."""

    def emit(self, record: logging.LogRecord) -> None:
        _LOGGER.handle(record)


class _Named(logging.Filter):
    """The task's name before each of its messages."""

    def __init__(self, name: str) -> None:
        super().__init__()
        self.task = name

    def filter(self, record: logging.LogRecord) -> bool:
        record.msg, record.args = f"{self.task}: {record.getMessage()}", None
        return True


def _apart(task: Task, n_threads: int, connection: Any, messages: Any) -> None:
    """A task in its process. An interruption is the first process's to handle."""
    signal.signal(signal.SIGINT, signal.SIG_IGN)
    handler = logging.handlers.QueueHandler(messages)
    handler.addFilter(_Named(task.name))
    logging.getLogger("larmorx").addHandler(logging.NullHandler())
    _LOGGER.addHandler(handler)
    _LOGGER.setLevel(logging.DEBUG)
    _LOGGER.propagate = False
    result = _here(task, n_threads)
    connection.send(result)
    connection.close()
