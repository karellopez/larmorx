# SPDX-License-Identifier: Apache-2.0
"""Asks every address of the files that larmorx fetches (``larmorx_core::assets``) whether it still gives
a file of the expected size: before a release, by hand (never in CI: it asks other people's servers).

    python -P scripts/release/check_assets.py [--family NAME] [--pause SECONDS]

Only the headers are asked for (``HEAD``), one address after the other, FreeSurfer's server with 3 seconds
between two requests (it refuses clients that ask quickly) and once more after 20 seconds when it refuses.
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
        "--pause", type=float, default=3.0, help=f"seconds between two requests to {SLOW}"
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
    for url, size in wanted.items():
        slow = url.split("/")[2] == SLOW
        got = ask(url)
        if got != size and slow and got != "HTTP 404":
            time.sleep(20)
            got = ask(url)
        if got != size:
            wrong += 1
            print(f"{url}: {got}" + ("" if isinstance(got, str) else f" bytes, not {size}"))
        if slow:
            time.sleep(args.pause)
    print(f"{len(wanted)} addresses, {wrong} wrong")
    return int(wrong > 0)


if __name__ == "__main__":
    sys.exit(main())
