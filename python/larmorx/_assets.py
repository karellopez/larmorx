# SPDX-License-Identifier: Apache-2.0
"""The files from outside that larmorx's programs need (atlases, standard images), listed and fetched
ahead: :func:`assets` and :func:`fetch`, what ``larmorx fetch`` does on the command line."""

from __future__ import annotations

import os
import sys
from dataclasses import dataclass
from pathlib import Path

from larmorx import _core
from larmorx._fetch import FetchError, fetch_sets

__all__ = ["Asset", "assets", "fetch"]


@dataclass(frozen=True)
class Asset:
    """A set of files that belong together, as :func:`assets` lists them.

    Attributes
    ----------
    name, family
        Its name and its software family's: what :func:`fetch` takes.
    description, owner, licence
        What the files are, whose, and under which licence (or licences).
    files, size, download
        How many files, the bytes they take, and the bytes that travel for them (more where they come
        in an archive of which larmorx keeps a part).
    present
        How many of the files are in larmorx's data cache.
    folder
        Their folder there, laid out as the original's own (``None``: there is no cache, for want of a
        home folder).
    installed
        The folder of an installed original (``FREESURFER_HOME``, ``FSLDIR``) that has every file: the
        programs then use those.
    """

    name: str
    family: str
    description: str
    owner: str
    licence: str
    files: int
    size: int
    download: int
    present: int
    folder: Path | None
    installed: Path | None

    @property
    def complete(self) -> bool:
        """Whether every file is in larmorx's data cache."""
        return self.present == self.files


def assets() -> list[Asset]:
    """The files from outside that larmorx's programs need, in sets, and what of them is there.

    Each program fetches its own at the first use; :func:`fetch` brings them ahead. Nothing is
    downloaded here, and files are recognised by their sizes (``fetch(check=True)`` computes every
    checksum).

    Returns
    -------
    list of Asset
        One for each set.
    """
    out = []
    for row, status in zip(_core.assets_table(), _core.assets_status(), strict=True):
        name, family, what, owner, licences, *_ = row
        _, size, download, files, present, folder, installed = status
        out.append(
            Asset(
                name=name,
                family=family,
                description=what,
                owner=owner,
                licence="; ".join(licences),
                files=files,
                size=size,
                download=download,
                present=present,
                folder=None if folder is None else Path(folder),
                installed=None if installed is None else Path(installed),
            )
        )
    return out


def _say(line: str) -> None:
    print(f"larmorx: {line}", file=sys.stderr, flush=True)


def fetch(
    *names: str,
    check: bool = False,
    fsl_package: str | os.PathLike[str] | None = None,
    quiet: bool = False,
) -> dict[str, Path]:
    """Fetches files from outside into larmorx's data cache, before a program needs them.

    Parameters
    ----------
    names
        ``"all"``, a software family (``"freesurfer"``, ``"fsl"``, ...) or a set
        (``"freesurfer-atlases"``), one or more; :func:`assets` lists them. What is there and right is
        not fetched again.
    check
        Fetch nothing: compute the checksum of every file again. A damaged file is an error, and a
        missing one where ``names`` asks for it; without ``names`` every set is checked.
    fsl_package
        A copy of FSL's ``fsl-data_standard`` package, a file or another address, for ``"fsl"`` on a
        computer without a network.
    quiet
        Write nothing on standard error (default: a line for each file).

    Returns
    -------
    dict
        The folder of each set, by the set's name.

    Raises
    ------
    FetchError
        A file could not be had, or is damaged. What came before it stays, and a download that was
        stopped goes on where it ended when the call is made again.
    """
    table = _core.assets_table()
    known = ["all", *dict.fromkeys(word for row in table for word in (row[1], row[0]))]
    if not names and not check:
        raise ValueError(f"name what to fetch: {', '.join(known)}")
    for name in names:
        if name not in known:
            raise ValueError(f"nothing to fetch is named {name!r}: {', '.join(known)}")
    if check:
        return _check([row[0] for row in table if not names or {"all", *row[:2]} & {*names}], names)
    copy = None if fsl_package is None else os.fspath(fsl_package)
    return fetch_sets(names, copy=copy, say=None if quiet else _say)


def _check(sets: list[str], names: tuple[str, ...]) -> dict[str, Path]:
    folders = {a.name: a.folder for a in assets()}
    wrong = []
    for name in sets:
        try:
            files = _core.assets_check(name)
        except RuntimeError as e:
            raise FetchError(str(e)) from None
        for path, why in files:
            if why or (why == "" and names):
                wrong.append(f"{name}: {path} {'is damaged: ' + why if why else 'is not there'}")
    if wrong:
        raise FetchError("\n".join(wrong))
    return {name: folder for name in sets if (folder := folders[name]) is not None}
