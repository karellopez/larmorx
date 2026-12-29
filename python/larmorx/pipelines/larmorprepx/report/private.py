# SPDX-License-Identifier: Apache-2.0
"""Nothing about the computer or the person who ran it goes into a report: it is sent to colleagues and published with the data.

Texts that come from a run (its command, its messages) go through :func:`clean` one by one; :func:`check` looks at the finished page as
a whole, and a page that still says something is not written.
"""

from __future__ import annotations

import getpass
import os
import re
import socket
from pathlib import Path

__all__ = ["PrivateError", "check", "clean"]

#: A folder of a computer, by its first name: a path that begins with one of these, or with a drive's letter or a server.
_ROOTS = "home|Users|root|tmp|var|private|mnt|media|data|scratch|opt|usr|srv|run|Volumes|gpfs|lustre|work|project|projects|cluster|nfs|storage|etc"
_POSIX = re.compile(rf"(?<![\w.:/<>])/(?:{_ROOTS})(?:/[^\s'\",;:<>()\[\]|]+)+/?")
_WINDOWS = re.compile(r"(?<![\w])(?:[A-Za-z]:[\\/]|\\\\)[^\s'\",;<>()\[\]|]+")
_ADDRESS = re.compile(r"\b(?:https?|ftp|file|wss?)://", re.IGNORECASE)
_MAIL = re.compile(r"\b[\w.+-]+@[\w-]+(?:\.[\w-]+)+\b")
#: Names that say nothing of anybody.
_COMMON = {"root", "user", "users", "admin", "ubuntu", "runner", "data", "test", "work", "home", "local", "localhost", "node", "docker", "guest"}  # fmt: skip


class PrivateError(RuntimeError):
    """A page that says something of the computer or the person."""


def _names() -> list[str]:
    """This computer's name and this account's, those that are nobody else's word."""
    found = {os.environ.get(k, "") for k in ("USER", "USERNAME", "LOGNAME")}
    for ask in (socket.gethostname, getpass.getuser, lambda: Path.home().name):
        try:
            found.add(ask())
        except (OSError, RuntimeError, KeyError):  # an account without a name
            continue
    found |= {n.split(".")[0] for n in found}
    return sorted((n for n in found if len(n) > 3 and n.lower() not in _COMMON), key=len, reverse=True)  # fmt: skip


def _last(path: str) -> str:
    return "…/" + re.split(r"[\\/]", path.rstrip("\\/"))[-1]


def clean(text: str) -> str:
    """``text`` with the last name in the place of each path of a computer, and without its name, the account's and mail addresses."""
    text = _WINDOWS.sub(lambda m: _last(m[0]), _POSIX.sub(lambda m: _last(m[0]), text))
    text = _MAIL.sub("…", text)
    for name in _names():
        text = re.sub(rf"(?<![A-Za-z0-9]){re.escape(name)}(?![A-Za-z0-9])", "…", text)
    return text


def check(text: str) -> None:
    """:class:`PrivateError` when the page (its data left out) names a folder, this computer or this account, or holds an address of a
    server (it opens without a network)."""
    for what, pattern in (("a folder", _POSIX), ("a folder", _WINDOWS), ("an address", _ADDRESS), ("a mail address", _MAIL)):  # fmt: skip
        if found := pattern.search(text):
            raise PrivateError(f"the report would hold {what} ({found[0][:60]}): it was not written")  # fmt: skip
    for name in _names():
        if re.search(rf"(?<![A-Za-z0-9]){re.escape(name)}(?![A-Za-z0-9])", text):
            raise PrivateError("the report would hold the name of this computer or this account: it was not written")  # fmt: skip
