# SPDX-License-Identifier: Apache-2.0
"""Data files that larmorx downloads at their first use, into its data cache.

The library's one service does it (Rust, ``larmorx_core::assets``; ``docs/api/fetch.md``): a file gets
its name only when it is whole and its SHA-256 is the expected one, a download that was stopped goes on
where it ended, several processes may fetch the same file at once. :mod:`larmorx._assets` lists and
fetches the files ahead.
"""

from __future__ import annotations

import os
from collections.abc import Callable, Mapping, Sequence
from functools import cache
from pathlib import Path

from larmorx import _core

__all__ = ["FetchError", "fetch", "fetch_sets", "known", "need", "offline"]

#: A file to fetch: its name in the folder, its URL, its size in bytes and its SHA-256.
File = tuple[str, str, int, str]


class FetchError(RuntimeError):
    """A data file could not be downloaded, or is not the expected one. The message says which, from
    where, and the folder it belongs in, so it can be fetched by hand."""


def fetch(
    what: str,
    folder: str | os.PathLike[str],
    files: Sequence[File],
    *,
    say: Callable[[str], object] | None = None,
) -> None:
    """Downloads ``files`` into ``folder``, each checked by its size and SHA-256.

    ``say`` receives one line per file before it is downloaded. :class:`FetchError` when one
    cannot be fetched; the files fetched before it stay.
    """
    folder = os.path.abspath(os.fspath(folder))
    failed = _core.assets_files(what, folder, list(files), say)
    if failed is not None:
        first, why = failed
        missing = "".join(f"\n  {u}\n    as {n}" for n, u, _, _ in files[first:])
        raise FetchError(
            f"could not fetch {what}: {why}\n"
            f"larmorx downloads it once, at the first use. Without a network, save{missing}\n"
            f"in {folder} (LARMORX_DATA_DIR names another data folder)"
        )


def fetch_sets(
    names: Sequence[str], *, copy: str | None = None, say: Callable[[str], object] | None = None
) -> dict[str, Path]:
    """Fetches whole sets (``"all"``, a family's or one: :func:`larmorx.assets`) into larmorx's data
    cache; every file that is there already is checked by its SHA-256 and fetched again if it is
    damaged. ``copy``: a copy of FSL's package. The folder of each set."""
    try:
        folders = _core.assets_fetch(list(names), copy, say)
    except RuntimeError as e:
        raise FetchError(str(e)) from None
    return {name: Path(folder) for name, folder in folders}


@cache
def known(family: str) -> Mapping[str, File]:
    """The files of the software ``family`` that larmorx fetches, by their places in the original's folder.
    (Without the few that it writes from its own table, or takes out of an archive.)"""
    rows = (row for _, of, *_, files in _core.assets_table() if of == family for row in files)
    return {
        path: (path, url, size, sha256)
        for path, size, sha256, url, archive in rows
        if url is not None and archive is None
    }


def offline() -> bool:
    """Whether ``LARMORX_OFFLINE`` forbids every download."""
    return os.environ.get("LARMORX_OFFLINE", "") not in ("", "0")


def need(
    family: str,
    path: str,
    *,
    say: Callable[[str], object] | None = None,
    home: str | os.PathLike[str] | None = None,
) -> str:
    """The path of the file ``path`` of the software ``family`` (:func:`larmorx.assets` lists them):
    an installed original's, else larmorx's data cache's, fetched into it if it is not there.
    ``home``: the installed original's folder, where its variable does not name it. :class:`FetchError`
    when it cannot be had, naming every place looked."""
    try:
        return os.fspath(_core.assets_need(family, path, say, home))
    except RuntimeError as e:
        raise FetchError(str(e)) from None
