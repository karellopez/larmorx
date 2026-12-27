# SPDX-License-Identifier: Apache-2.0
"""Which port of a program runs, and the record of it.

larmorprepx runs the clean rooms by default, whatever is installed, so that one command gives one
result on every computer (the user, 2026-12-24). :func:`port` applies that rule to one program; a
program without a clean room runs its replica, said once, and :func:`check` says before a run
starts which package is missing. :class:`Tool` is what a result's JSON names.
"""

from __future__ import annotations

import logging
import os
import tempfile
from collections.abc import Iterable, Iterator
from contextlib import contextmanager
from dataclasses import dataclass, replace
from typing import Literal

from larmorx import _nipype, _replica
from larmorx.pipelines.larmorprepx.settings import Settings

__all__ = ["MissingToolError", "Tool", "check", "freesurfer_home", "own", "port", "whole_names"]

_LOGGER = logging.getLogger("larmorx.larmorprepx")
_said: set[tuple[str, str]] = set()


class MissingToolError(RuntimeError):
    """A program this run needs whose package is not installed."""


@dataclass(frozen=True)
class Tool:
    """A program that made a result: the original it stands for, which port ran
    (``"clean-room"``, ``"replica"``, or ``"port"`` where there is only one), and the package and
    version that holds it."""

    name: str
    port: Literal["clean-room", "replica", "port"]
    package: str
    version: str


def own(*names: str) -> tuple[Tool, ...]:
    """Programs with one port, in larmorx itself (ANTs', fMRIPrep's own steps)."""
    here = _replica.CLEAN_ROOM
    return tuple(Tool(name, "port", here.package, here.version) for name in names)


def port(
    family: str, name: str, settings: Settings
) -> tuple[Literal["clean-room", "replica"], Tool]:
    """The ``implementation=`` for ``name`` and its record."""
    known = _replica.registry()[(family, name)]
    if settings.implementation == "clean-room" and known.original:
        made = _replica.CLEAN_ROOM
        return "clean-room", Tool(name, "clean-room", made.package, made.version)
    selected = _replica.select(family, name, "replica")
    assert selected is not None
    made = selected.implementation()
    if settings.implementation == "clean-room" and (family, name) not in _said:
        _said.add((family, name))
        _LOGGER.warning(
            "%s has no clean room yet: its exact replica runs (%s %s, %s)",
            name, made.package, made.version, made.licence,
        )  # fmt: skip
    return "replica", Tool(name, "replica", made.package, made.version)


def check(needed: Iterable[tuple[str, str, str]], settings: Settings) -> None:
    """Whether every program of ``needed`` (family, name, what asks for it) can run;
    :class:`MissingToolError` names all that cannot and what to install."""
    missing = []
    for family, name, why in needed:
        try:
            port(family, name, settings)
        except _replica.ReplicaNotFoundError:
            known = _replica.registry()[(family, name)]
            missing.append(f"- {name} ({why}): {known.install}")
    if missing:
        raise MissingToolError(
            "this run needs programs that are not installed:\n" + "\n".join(missing)
        )


def whole_names(command: _nipype.Command) -> _nipype.Command:
    """``command`` with its file names quoted in both modes: nipype leaves some unquoted (PIPE-80), and with
    ``"reproduce"`` a folder of larmorprepx's own whose name has a blank would stop the run. The names are
    not fMRIPrep's in either mode."""
    return replace(
        command,
        args=command.quoted_args or command.args,
        run_args=command.quoted_run_args or command.run_args,
    )


@contextmanager
def freesurfer_home(settings: Settings) -> Iterator[None]:
    """With ``"reproduce"`` some of FreeSurfer's programs stop when ``FREESURFER_HOME`` is not set, though they read nothing
    there for what the pipeline asks: an empty folder stands for it, so that no FreeSurfer has to be installed."""
    if not settings.reproduce or "FREESURFER_HOME" in os.environ:
        yield
        return
    with tempfile.TemporaryDirectory(prefix="fs") as folder:
        os.environ["FREESURFER_HOME"] = folder
        try:
            yield
        finally:
            del os.environ["FREESURFER_HOME"]
