# SPDX-License-Identifier: Apache-2.0
"""Asks every address of the files that larmorx fetches (``larmorx_core::assets``) whether it still gives
a file of the expected size: before a release, by hand (never in CI: it asks other people's servers).

    python -P scripts/release/check_assets.py [--family NAME] [--pause SECONDS]

Only the headers are asked for (``HEAD``), one address after the other, FreeSurfer's server with 10 seconds
between two requests (about five minutes in all): asked every 3.6 seconds it shut this computer out after ten
(2026-12-28), for more than a quarter of an hour. When it refuses, its other addresses are not asked.
Prints a line for each address that is wrong and a count; exit status 1 when there is one. larmorx must be
importable (its table is read from ``larmorx._core``).
"""

from __future__ import annotations

import argparse
import sys
import time
import urllib.error
import urllib.request

from larmorx import _core

SLOW = "surfer.nmr.mgh.harvard.edu"


def ask(url: str) -> str | int:
    """The size of the file at ``url``, or what is wrong."""
    request = urllib.request.Request(
        url, method="HEAD", headers={"User-Agent": f"larmorx/{_core.__version__}"}
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as answer:
            length = answer.headers.get("Content-Length")
            return "no Content-Length" if length is None else int(length)
    except urllib.error.HTTPError as e:
        return f"HTTP {e.code}"
    except OSError as e:
        return f"{type(e).__name__}: {e}"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--family", help="one software family's addresses only")
    parser.add_argument(
        "--pause", type=float, default=10.0, help=f"seconds between two requests to {SLOW}"
    )
    args = parser.parse_args()
    wanted: dict[str, int] = {}
    for _, family, *_, files in _core.assets_table():
        if args.family not in (None, family):
            continue
        for _, size, _, url, archive in files:
            if url is not None:
                wanted[url] = size if archive is None else archive[1]
    wrong = 0
    shut = False
    for url, size in wanted.items():
        slow = url.split("/")[2] == SLOW
        if slow and shut:
            wrong += 1
            continue
        got = ask(url)
        if slow and "refused" in str(got):
            shut = True
            print(
                f"{SLOW} refuses this computer: its other addresses are not asked; try again in an hour"
            )
        if got != size:
            wrong += 1
            print(f"{url}: {got}" + ("" if isinstance(got, str) else f" bytes, not {size}"))
        if slow:
            time.sleep(args.pause)
    print(f"{len(wanted)} addresses, {wrong} wrong or not asked")
    return int(wrong > 0)


if __name__ == "__main__":
    sys.exit(main())
