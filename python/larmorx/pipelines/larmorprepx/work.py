# SPDX-License-Identifier: Apache-2.0
"""The working folder: each stage's result kept under a key of what it was made from.

A stage is a function ``f(*inputs, out_dir=..., settings=...)`` that writes into ``out_dir`` and
returns a frozen dataclass; :func:`stage` gives it a name and a version. Called directly it
simply runs. :meth:`Work.run` runs it in ``<work>/<name>-<key>/``, or reads that folder when it
is complete. The key is a hash of the name, the version, the contents of every input file, the
other arguments and :meth:`.settings.Settings.key`: never a path, never the thread count.

A result is ``result.json`` beside the stage's files (no pickles): paths below the folder are
stored relative to it. The notices of the stage's defects (``docs/api/upstream-defects.md``) are kept with it
and given again whenever it is read, so every run knows what its results went through. A stage works in a folder with a temporary name, renamed when it is
complete.

A stage of hours (``goes_on=True``: FreeSurfer's reconstruction) goes on where it stopped. It works in its folder itself, which
nothing takes for finished before ``result.json`` is there, and cuts its work into the steps of a :class:`Steps`, whose
record says after each one what the folder holds; :func:`alone` keeps a second process out of it.
"""

from __future__ import annotations

import contextlib
import dataclasses
import hashlib
import inspect
import json
import logging
import os
import re
import shutil
import sys
import time
import types
import typing
import uuid
import warnings
from collections.abc import Callable, Iterator, Mapping, Sequence
from contextlib import contextmanager
from pathlib import Path
from typing import Any, TypeVar

from larmorx import _defects
from larmorx.pipelines.larmorprepx.settings import Settings

__all__ = ["Busy", "Done", "Steps", "Work", "alone", "file_digest", "stage", "stage_of"]

T = TypeVar("T")
RESULT = "result.json"
_LOGGER = logging.getLogger("larmorx.larmorprepx")


def stage(
    name: str, *, version: int, goes_on: bool = False
) -> Callable[[Callable[..., T]], Callable[..., T]]:
    """Name a stage. ``name`` is short (it starts a folder's name); ``version`` is raised when
    the stage's result changes for the same inputs. ``goes_on``: a stage that is stopped, or fails, leaves its folder, and
    goes on in it when it is run again (:class:`Steps`)."""

    def mark(function: Callable[..., T]) -> Callable[..., T]:
        function.stage_name = name  # type: ignore[attr-defined]
        function.stage_version = version  # type: ignore[attr-defined]
        function.stage_goes_on = goes_on  # type: ignore[attr-defined]
        return function

    return mark


_digests: dict[tuple[str, int, int], str] = {}


def file_digest(path: str | os.PathLike[str]) -> str:
    """The SHA-256 of a file's bytes (remembered while its size and time stay the same)."""
    p = os.path.abspath(os.fspath(path))
    info = os.stat(p)
    key = (p, info.st_size, info.st_mtime_ns)
    if key not in _digests:
        with open(p, "rb") as f:
            _digests[key] = hashlib.file_digest(f, "sha256").hexdigest()
    return _digests[key]


def _describe(value: Any) -> Any:
    """``value`` for the key: a file as its contents, a dataclass field by field."""
    if value is None or isinstance(value, bool | int | float | str):
        return value
    if isinstance(value, Path):
        return {"sha256": file_digest(value)}
    if dataclasses.is_dataclass(value) and not isinstance(value, type):
        return {
            f.name: _describe(getattr(value, f.name))
            for f in dataclasses.fields(value)
            if not f.metadata.get("not_in_key")
        }
    if isinstance(value, Mapping):
        return {str(k): _describe(v) for k, v in sorted(value.items())}
    if isinstance(value, Sequence):
        return [_describe(v) for v in value]
    raise TypeError(f"a stage's argument cannot be of type {type(value).__name__}")


def _to_json(value: Any, folder: Path) -> Any:
    if isinstance(value, Path):
        if value.is_relative_to(folder):
            return {"path": value.relative_to(folder).as_posix()}
        return {"outside": str(value)}
    if dataclasses.is_dataclass(value) and not isinstance(value, type):
        return {f.name: _to_json(getattr(value, f.name), folder) for f in dataclasses.fields(value)}
    if isinstance(value, Mapping):
        return {str(k): _to_json(v, folder) for k, v in value.items()}
    if isinstance(value, tuple | list):
        return [_to_json(v, folder) for v in value]
    if value is None or isinstance(value, bool | int | float | str):
        return value
    raise TypeError(f"a stage's result cannot hold a {type(value).__name__}")


def _from_json(value: Any, kind: Any, folder: Path) -> Any:
    """``value`` as its field's type ``kind`` says."""
    origin = typing.get_origin(kind)
    if origin in (typing.Union, types.UnionType):
        if value is None:
            return None
        kind = next(a for a in typing.get_args(kind) if a is not type(None))
        return _from_json(value, kind, folder)
    if dataclasses.is_dataclass(kind) and isinstance(kind, type):
        hints = typing.get_type_hints(kind)
        return kind(**{k: _from_json(v, hints[k], folder) for k, v in value.items()})
    if kind is Path:
        return folder / value["path"] if "path" in value else Path(value["outside"])
    if origin is tuple:
        args = typing.get_args(kind)
        kinds = [args[0]] * len(value) if args[-1] is Ellipsis else args
        return tuple(_from_json(v, k, folder) for v, k in zip(value, kinds, strict=True))
    if origin in (dict, Mapping):
        inner = typing.get_args(kind)[1]
        return {k: _from_json(v, inner, folder) for k, v in value.items()}
    return value


@dataclasses.dataclass(frozen=True)
class Done:
    """A stage of a run: its ``name``, the ``folder`` of its result, whether that was ``read`` (a
    run before this one made it), the ``seconds`` it took to make, and the ``memory`` it held at the most (GB, Python and what the
    task still held included; ``None``: not measured, :class:`_Peak`), and the ``options`` it was called with: those of its arguments that are plain
    values, by their names (its files are named by their results' own ``Sources``)."""

    name: str
    folder: Path
    read: bool
    seconds: float
    memory: float | None = None
    options: Mapping[str, Any] = dataclasses.field(default_factory=dict)


def _options(function: Callable[..., Any], args: tuple, kwargs: Mapping[str, Any]) -> dict[str, Any]:  # fmt: skip
    """The plain values among a call's arguments. A template's space by its name; what is not given is left out, as are the settings, which are the
    whole run's."""
    given = inspect.signature(function).bind_partial(*args, **kwargs).arguments
    out: dict[str, Any] = {}
    for name, value in given.items():
        if name == "settings":
            continue
        if dataclasses.is_dataclass(value) and type(value).__name__ in ("Space", "SurfaceSpace"):
            value = str(getattr(value, "name", value))
        if isinstance(value, bool | int | float | str):
            out[name] = value
        elif isinstance(value, tuple | list) and value and all(isinstance(v, bool | int | float | str) for v in value):  # fmt: skip
            out[name] = list(value)
    return out


class _Peak:
    """The most memory this process, or a program it started, held between the start and :meth:`gigabytes`. Linux forgets the
    highest value when it is asked to; macOS does not, so there a stage has a number only when it held more than all before it; on
    Windows nothing is measured."""

    def __init__(self) -> None:
        try:
            Path("/proc/self/clear_refs").write_text("5", encoding="ascii")
            self.again = True
        except OSError:
            self.again = False
        self.before = self._highest()

    @staticmethod
    def _highest() -> tuple[float, float]:
        """Of this process and of the largest program it waited for."""
        try:
            import resource
        except ImportError:  # Windows
            return 0.0, 0.0
        unit = 1.0 if sys.platform == "darwin" else 1024.0
        own, started = (resource.getrusage(w).ru_maxrss * unit / 1e9 for w in (resource.RUSAGE_SELF, resource.RUSAGE_CHILDREN))  # fmt: skip
        with contextlib.suppress(OSError):  # (the system's own count never goes down)
            for line in Path("/proc/self/status").read_text(encoding="utf-8").splitlines():
                if line.startswith("VmHWM:"):
                    own = float(line.split()[1]) * 1024 / 1e9
        return own, started

    def gigabytes(self) -> float | None:
        own, started = self._highest()
        found = [own] if self.again or own > self.before[0] else []
        found += [started] if started > self.before[1] else []
        return round(max(found), 2) if found and max(found) > 0 else None


def stage_of(file: Path) -> str | None:
    """The stage's folder a file lies in (``brain-eede69f2ecf7``), ``None`` for a file of no stage."""
    names = (p.name for p in Path(file).parents)
    return next((n for n in names if re.fullmatch(r"[a-z0-9]+-[0-9a-f]{12}", n)), None)


def _notices(caught: Sequence[warnings.WarningMessage]) -> list[list[str]]:
    """The warnings of a stage given on to its caller; of the defects' notices each one's words."""
    out: list[list[str]] = []
    for w in caught:
        warnings.warn_explicit(w.message, w.category, w.filename, w.lineno)
        if isinstance(m := w.message, _defects.UpstreamDefectWarning):
            words = [m.entry, m.tool, m.mode, m.detail]
            if words not in out:
                out.append(words)
    return out


def _key_of(folder: Path) -> str | None:
    """The key a complete result was made for."""
    try:
        return json.loads((folder / RESULT).read_text(encoding="utf-8"))["key"]
    except (OSError, ValueError, KeyError):
        return None


# ------------------------------------------------------------------------------------------------
# A stage that goes on where it stopped


class Busy(RuntimeError):
    """Another process works in this folder."""


@contextmanager
def alone(folder: Path) -> Iterator[None]:
    """Work in ``folder`` alone: :class:`Busy` when another process does. The mark, the file ``running``, is held by the system
    for the process that has it, so one that was killed leaves none behind."""
    with open(folder / "running", "a+b") as mark:
        try:
            if os.name == "nt":
                import msvcrt

                mark.seek(0)
                msvcrt.locking(mark.fileno(), msvcrt.LK_NBLCK, 1)
            else:
                import fcntl

                fcntl.flock(mark, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except (BlockingIOError, PermissionError):
            raise Busy(f"another run of larmorprepx works in {folder}: wait for it, or give another working folder (-w)") from None  # fmt: skip
        except OSError as exc:  # a disk of a network that has no such marks
            _LOGGER.debug("%s cannot be kept for this process alone (%s)", folder, exc)
        yield


class Steps:
    """The steps of a stage that goes on where it stopped, in order, and what each left in ``files``.

    ``record`` (``steps.json``) names, for every finished step, the files it wrote, with size, time and SHA-256, and those it
    took away. A new process reads it first. What the step it was stopped in had begun to write is removed; when a file of a
    finished step is not what the record says, the whole work begins again, as nothing tells which steps read it. ``of``: what
    the work is made of (inputs, options, versions); another ``of`` begins again too. ``apart``: folders below ``files`` whose
    files no step reads (logs): they are left as they are. A folder ``files`` without a record is somebody else's:
    :class:`FileExistsError`."""

    def __init__(self, record: Path, files: Path, of: Any, *, apart: Sequence[str] = ()) -> None:
        self.record, self.files, self.apart = record, files, tuple(apart)
        text = json.dumps(_describe(of), sort_keys=True, ensure_ascii=True)
        self.of = hashlib.sha256(text.encode()).hexdigest()
        self.done: list[dict[str, Any]] = []
        self.next = 0
        #: What the folder holds after the last finished step: a file's size, time and SHA-256.
        self.state: dict[str, list[Any]] = {}
        self._take_up()

    def _take_up(self) -> None:
        try:
            stored = json.loads(self.record.read_text(encoding="utf-8"))
            same, done = stored["of"] == self.of, stored["steps"]
        except FileNotFoundError:
            if self.files.is_dir() and any(self.files.iterdir()):
                raise FileExistsError(f"{self.files} is there already, and was not begun here") from None  # fmt: skip
            same, done = False, []
        except (ValueError, KeyError):
            same, done = False, []
        state: dict[str, list[Any]] = {}
        for step in done:
            state |= step["wrote"]
            for name in step["removed"]:
                state.pop(name, None)
        there = self._look()
        wrong = [k for k, v in state.items() if k not in there or not self._same(k, there[k], v)]
        if not same or wrong or not done:  # (with no finished step: from an empty folder)
            if done:
                why = (
                    f"{wrong[0]} is not as it was left"
                    if same
                    else "it was begun with other inputs"
                )
                _LOGGER.warning(
                    "%s cannot be continued (%s): it begins again", self.files.name, why
                )
            if self.files.is_dir():
                shutil.rmtree(self.files)
            self._write()
            return
        for name in there.keys() - state.keys():  # what the unfinished step had begun
            (self.files / name).unlink()
        self.done, self.state = done, state

    def _look(self) -> dict[str, list[Any]]:
        """Every file's size and time; a link's target."""
        found: dict[str, list[Any]] = {}
        for folder, _, names in os.walk(self.files):
            below = Path(folder).relative_to(self.files)
            if below.parts[:1] and below.parts[0] in self.apart:
                continue
            for name in names:
                path = Path(folder) / name
                if path.is_symlink():
                    found[(below / name).as_posix()] = ["link", os.readlink(path), ""]
                    continue
                info = path.stat()
                found[(below / name).as_posix()] = [info.st_size, info.st_mtime_ns, ""]
        return found

    def _same(self, name: str, now: list[Any], then: list[Any]) -> bool:
        if now[:2] == then[:2]:
            return True
        return now[0] == then[0] != "link" and file_digest(self.files / name) == then[2]

    def run(self, name: str, step: Callable[[], Any]) -> None:
        """``step()``, unless this step is finished already."""
        if self.next < len(self.done):
            before = self.done[self.next]
            if before["name"] != name:
                raise RuntimeError(f"{self.record}: the step {before['name']!r} stands where {name!r} is asked for")  # fmt: skip
            self.next += 1
            _defects.warn([tuple(n) for n in before["notices"]])
            _LOGGER.info("%s: there already", name)
            return
        _LOGGER.info("%s ...", name)
        start = time.perf_counter()
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            step()
        there, wrote = self._look(), {}
        for file, now in there.items():
            then = self.state.get(file)
            if then is None or now[:2] != then[:2]:
                digest = "" if now[0] == "link" else file_digest(self.files / file)
                wrote[file] = [*now[:2], digest]
        removed = sorted(self.state.keys() - there.keys())
        seconds = round(time.perf_counter() - start, 1)
        self.state = {k: wrote.get(k) or self.state[k] for k in there}
        self.done.append(
            {"name": name, "seconds": seconds, "notices": _notices(caught), "wrote": wrote, "removed": removed}
        )  # fmt: skip
        self.next += 1
        self._write()
        _LOGGER.info("%s: %.0f s", name, seconds)

    def _write(self) -> None:
        text = json.dumps({"of": self.of, "steps": self.done}, indent=1)
        self.record.parent.mkdir(parents=True, exist_ok=True)
        partial = self.record.with_name(f"{self.record.name}.part")
        partial.write_text(text + "\n", encoding="utf-8", newline="\n")
        partial.replace(self.record)


# ------------------------------------------------------------------------------------------------


class Work:
    """A working folder. ``reuse=False`` runs every stage again."""

    def __init__(self, folder: str | os.PathLike[str], *, reuse: bool = True) -> None:
        self.folder = Path(folder).absolute()
        self.reuse = reuse
        #: The stages of this run, in order.
        self.history: list[Done] = []
        self._asked: dict[str, Any] = {}

    def key(self, function: Callable[..., Any], args: tuple, kwargs: Mapping[str, Any]) -> str:
        """The key of a call (64 hexadecimal digits; a folder's name has the first 12)."""
        settings = kwargs.get("settings", Settings())
        what = {
            "stage": function.stage_name,  # type: ignore[attr-defined]
            "version": function.stage_version,  # type: ignore[attr-defined]
            "args": _describe(args),
            "kwargs": _describe({k: v for k, v in kwargs.items() if k != "settings"}),
            "settings": settings.key(),
        }
        text = json.dumps(what, sort_keys=True, separators=(",", ":"), ensure_ascii=True)
        return hashlib.sha256(text.encode()).hexdigest()

    def run(self, function: Callable[..., T], *args: Any, **kwargs: Any) -> T:
        """``function(*args, out_dir=<its folder>, **kwargs)``, or its result read back."""
        name = function.stage_name  # type: ignore[attr-defined]
        key = self.key(function, args, kwargs)
        folder = self.folder / f"{name}-{key[:12]}"
        kind = typing.get_type_hints(function)["return"]
        self._asked = _options(function, args, kwargs)
        if self.reuse and _key_of(folder) == key:
            return self._read(name, folder, kind)
        self.folder.mkdir(parents=True, exist_ok=True)
        if function.stage_goes_on:  # type: ignore[attr-defined]
            return self._go_on(function, name, key, folder, kind, args, kwargs)
        partial = self.folder / f"{name}-{key[:12]}.{uuid.uuid4().hex[:6]}"
        partial.mkdir()
        try:
            stored = _made(function, name, key, partial, args, kwargs)
            if _key_of(folder) == key and self.reuse:  # another process made the same meanwhile
                shutil.rmtree(partial)
            else:
                if folder.exists():
                    shutil.rmtree(folder)
                partial.rename(folder)
        except BaseException:
            shutil.rmtree(partial, ignore_errors=True)
            raise
        self._finished(name, folder, stored)
        return _from_json(stored["result"], kind, folder)

    def _go_on(
        self, function: Callable[..., T], name: str, key: str, folder: Path, kind: Any, args: tuple, kwargs: Mapping[str, Any]
    ) -> T:  # fmt: skip
        """:meth:`run` for a stage that goes on where it stopped."""
        folder.mkdir(exist_ok=True)
        with alone(folder):
            if self.reuse and _key_of(folder) == key:  # made by the process that held it until now
                return self._read(name, folder, kind)
            if not self.reuse or (folder / RESULT).exists():  # (not wanted, or another key's)
                for path in folder.iterdir():
                    if path.name != "running":
                        shutil.rmtree(
                            path
                        ) if path.is_dir() and not path.is_symlink() else path.unlink()
            try:
                stored = _made(function, name, key, folder, args, kwargs)
            except BaseException:
                _LOGGER.info(
                    "%s: what is finished stays; the same command goes on from there", name
                )
                raise
        self._finished(name, folder, stored)
        return _from_json(stored["result"], kind, folder)

    def _read(self, name: str, folder: Path, kind: Any) -> Any:
        """A result that is there."""
        stored = json.loads((folder / RESULT).read_text(encoding="utf-8"))
        _defects.warn([tuple(n) for n in stored.get("notices", [])])
        _LOGGER.info("%s: there already (%s)", name, folder.name)
        self.history.append(
            Done(name, folder, True, stored.get("seconds", 0.0), stored.get("memory"), self._asked)
        )
        return _from_json(stored["result"], kind, folder)

    def _finished(self, name: str, folder: Path, stored: Mapping[str, Any]) -> None:
        _LOGGER.info("%s: %.0f s", name, stored["seconds"])
        self.history.append(
            Done(name, folder, False, stored["seconds"], stored["memory"], self._asked)
        )


def _made(
    function: Callable[..., Any], name: str, key: str, folder: Path, args: tuple, kwargs: Mapping[str, Any]
) -> dict[str, Any]:  # fmt: skip
    """The stage run in ``folder``, and its record, which is written there last."""
    _LOGGER.info("%s ...", name)
    start, peak = time.perf_counter(), _Peak()
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        result = function(*args, out_dir=folder, **kwargs)
    stored = {
        "key": key,
        "seconds": round(time.perf_counter() - start, 1),
        "memory": peak.gigabytes(),
        "notices": _notices(caught),
        "result": _to_json(result, folder),
    }
    text = json.dumps(stored, indent=1) + "\n"
    partial = folder / f"{RESULT}.part"
    partial.write_text(text, encoding="utf-8", newline="\n")
    partial.replace(folder / RESULT)
    return stored
