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
"""

from __future__ import annotations

import dataclasses
import hashlib
import json
import logging
import os
import shutil
import time
import types
import typing
import uuid
import warnings
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path
from typing import Any, TypeVar

from larmorx import _defects
from larmorx.pipelines.larmorprepx.settings import Settings

__all__ = ["Done", "Work", "file_digest", "stage"]

T = TypeVar("T")
RESULT = "result.json"
_LOGGER = logging.getLogger("larmorx.larmorprepx")


def stage(name: str, *, version: int) -> Callable[[Callable[..., T]], Callable[..., T]]:
    """Name a stage. ``name`` is short (it starts a folder's name); ``version`` is raised when
    the stage's result changes for the same inputs."""

    def mark(function: Callable[..., T]) -> Callable[..., T]:
        function.stage_name = name  # type: ignore[attr-defined]
        function.stage_version = version  # type: ignore[attr-defined]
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
    run before this one made it), and the ``seconds`` it took to make."""

    name: str
    folder: Path
    read: bool
    seconds: float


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


class Work:
    """A working folder. ``reuse=False`` runs every stage again."""

    def __init__(self, folder: str | os.PathLike[str], *, reuse: bool = True) -> None:
        self.folder = Path(folder).absolute()
        self.reuse = reuse
        #: The stages of this run, in order.
        self.history: list[Done] = []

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
        record = folder / RESULT
        if self.reuse and record.is_file():
            stored = json.loads(record.read_text(encoding="utf-8"))
            if stored["key"] == key:
                _defects.warn([tuple(n) for n in stored.get("notices", [])])
                _LOGGER.info("%s: there already (%s)", name, folder.name)
                self.history.append(Done(name, folder, True, stored.get("seconds", 0.0)))
                return _from_json(stored["result"], kind, folder)
        self.folder.mkdir(parents=True, exist_ok=True)
        partial = self.folder / f"{name}-{key[:12]}.{uuid.uuid4().hex[:6]}"
        partial.mkdir()
        try:
            _LOGGER.info("%s ...", name)
            start = time.perf_counter()
            with warnings.catch_warnings(record=True) as caught:
                warnings.simplefilter("always")
                result = function(*args, out_dir=partial, **kwargs)
            seconds = round(time.perf_counter() - start, 1)
            stored = {
                "key": key,
                "seconds": seconds,
                "notices": _notices(caught),
                "result": _to_json(result, partial),
            }
            (partial / RESULT).write_text(
                json.dumps(stored, indent=1) + "\n", encoding="utf-8", newline="\n"
            )
            if _key_of(folder) == key and self.reuse:  # another process made the same meanwhile
                shutil.rmtree(partial)
            else:
                if folder.exists():
                    shutil.rmtree(folder)
                partial.rename(folder)
        except BaseException:
            shutil.rmtree(partial, ignore_errors=True)
            raise
        _LOGGER.info("%s: %.0f s", name, seconds)
        self.history.append(Done(name, folder, False, seconds))
        return _from_json(stored["result"], kind, folder)
