# SPDX-License-Identifier: Apache-2.0
"""Writes ``crates/larmorx-workbench/src/cli/composed.txt`` and ``classes.txt`` from Python's copy of Unicode's
character data: every canonical decomposition (a composed character and what it is made of; one that is never put
together again stands apart in the list, behind a blank), and the characters of each combining class."""

import sys
import unicodedata
from pathlib import Path

HERE = Path(__file__).resolve().parents[3] / "crates/larmorx-workbench/src/cli"


def main() -> None:
    pairs, classes = [], {}
    for n in range(sys.maxunicode + 1):
        c = chr(n)
        if k := unicodedata.combining(c):
            classes.setdefault(k, []).append(c)
        parts = unicodedata.decomposition(c).split()
        if parts and not parts[0].startswith("<"):
            chars = "".join(chr(int(p, 16)) for p in parts)
            again = len(parts) == 2 and unicodedata.normalize("NFC", chars) == c
            pairs.append(f"{c}{chars}" + ("" if again else " "))
    (HERE / "composed.txt").write_text("\n".join(pairs) + "\n", encoding="utf-8", newline="\n")
    lines = [f"{k} {''.join(v)}" for k, v in sorted(classes.items())]
    (HERE / "classes.txt").write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
