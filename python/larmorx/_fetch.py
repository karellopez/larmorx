# SPDX-License-Identifier: Apache-2.0
"""Data files that larmorx downloads at their first use, into its data cache.

A file gets its name only when it is whole and its SHA-256 is the expected one: it is written
under a temporary name beside it, checked, then renamed, so a download that is interrupted or
wrong is never taken for the file. Several processes may fetch the same file at once; each writes
its own temporary file. Only the standard library is used (proxies as ``urllib`` reads them).
"""

from __future__ import annotations

import hashlib
import os
import time
from collections.abc import Callable, Sequence

__all__ = ["FetchError", "fetch"]

#: Seconds without an answer or a byte before a download is given up.
TIMEOUT = 60.0

#: A temporary file this old (seconds) belongs to a run that was killed: it is removed.
STALE = 86400.0

#: A file to fetch: its name in the folder, its URL, its size in bytes and its SHA-256.
File = tuple[str, str, int, str]


class FetchError(RuntimeError):
    """A data file could not be downloaded, or is not the expected one. The message names every
    file still missing, its URL and the folder it belongs in, so it can be fetched by hand."""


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
    for i, (name, url, size, sha256) in enumerate(files):
        if say is not None:
            say(f"fetching {what} ({name}, {size / 1e6:.0f} MB) from {url} into {folder}")
        try:
            os.makedirs(folder, exist_ok=True)
            _remove_stale(folder)
            _fetch_one(os.path.join(folder, name), url, size, sha256)
        except (OSError, ValueError, _http_error()) as e:
            missing = "".join(f"\n  {u}\n    as {n}" for n, u, _, _ in files[i:])
            raise FetchError(
                f"could not fetch {what}: {type(e).__name__}: {e}\n"
                f"larmorx downloads it once, at the first use. Without a network, save{missing}\n"
                f"in {folder} (LARMORX_DATA_DIR names another data folder)"
            ) from e


def _http_error() -> type[Exception]:
    import http.client

    return http.client.HTTPException


def _fetch_one(path: str, url: str, size: int, sha256: str) -> None:
    import urllib.request

    part = f"{path}.{os.getpid()}-{os.urandom(4).hex()}.part"
    digest, got = hashlib.sha256(), 0
    try:
        with open(part, "xb") as out, urllib.request.urlopen(url, timeout=TIMEOUT) as answer:
            while chunk := answer.read(1 << 20):
                got += len(chunk)
                if got > size:
                    break
                digest.update(chunk)
                out.write(chunk)
        if got != size:
            raise ValueError(f"{url} gave {'more' if got > size else got} bytes, not {size}")
        if digest.hexdigest() != sha256:
            raise ValueError(f"the SHA-256 of {url} is {digest.hexdigest()}, not {sha256}")
        os.replace(part, path)
    finally:
        if os.path.exists(part):
            os.remove(part)


def _remove_stale(folder: str) -> None:
    for entry in os.scandir(folder):
        if entry.name.endswith(".part") and time.time() - entry.stat().st_mtime > STALE:
            os.remove(entry.path)
