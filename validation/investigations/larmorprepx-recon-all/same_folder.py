# SPDX-License-Identifier: Apache-2.0
"""Two FreeSurfer folders of one head, file by file: the same result or not (what FreeSurfer writes about the time, the computer and the
folders is left out, ``larmorx_validation.freesurfer.files``).

    same_folder.py REFERENCE OTHER [--all]
"""

from __future__ import annotations

import argparse
import sys
from collections import Counter
from pathlib import Path

from larmorx_validation.freesurfer.files import Context, compare

#: Files that say what was run, when and where, not what came out.
APART = ("scripts/", "touch/", "tmp/", "trash/")


def names(folder: Path) -> dict[str, Path]:
    found = {p.relative_to(folder).as_posix(): p for p in folder.rglob("*") if p.is_file()}
    return {k: p for k, p in found.items() if not k.startswith(APART)}


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("reference", type=Path)
    p.add_argument("other", type=Path)
    p.add_argument(
        "--all", action="store_true", help="every file that differs, not the first forty"
    )
    a = p.parse_args()
    x, y = names(a.reference), names(a.other)
    verdicts: Counter[str] = Counter()
    rows = []
    for name in sorted(x.keys() | y.keys()):
        c = compare(x.get(name), y.get(name), Context(any_directory=True), name=name)
        verdicts[c.verdict] += 1
        if not c.same:
            rows.append(f"{name}: {c.verdict}: {c.detail[:150]}")
    print(f"{len(x)} and {len(y)} files:", ", ".join(f"{k} {v}" for k, v in verdicts.most_common()))
    print("\n".join(rows if a.all else rows[:40]))
    return 1 if rows else 0


if __name__ == "__main__":
    sys.exit(main())
