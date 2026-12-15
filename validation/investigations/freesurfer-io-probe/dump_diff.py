# SPDX-License-Identifier: Apache-2.0
"""Two dumps of the same group (``compare.py refs --dump``), for instance from the probe before and after a
rebuild, line by line: the lines that differ, counted by kind (marked memory in both dumps, in one only, in
neither), and for every line marked memory in neither (or in one only, with different results) the case and
the two results around their first difference. A rebuild that changes a group's hash only on memory lines
leaves the comparison of a candidate unchanged.

    python -P dump_diff.py <old dump>/<group>.txt <new dump>/<group>.txt

Run the old build from a path of the same length as the new one's (the probe's own name lies on the stack
below its arguments, README.md's results).
"""

from __future__ import annotations

import sys
from pathlib import Path


def main() -> int:
    a = Path(sys.argv[1]).read_text(encoding="latin-1").split("\n")
    b = Path(sys.argv[2]).read_text(encoding="latin-1").split("\n")
    kinds = {"both memory": 0, "memory in one": 0, "memory in neither": 0}
    for i in range(0, min(len(a), len(b)) - 1, 2):
        if a[i] == b[i] and a[i + 1] == b[i + 1]:
            continue
        ma, mb = a[i].endswith("[memory]"), b[i].endswith("[memory]")
        k = "both memory" if ma and mb else ("memory in one" if ma or mb else "memory in neither")
        kinds[k] += 1
        if k == "memory in neither" or (k == "memory in one" and a[i + 1] != b[i + 1]):
            x, y = a[i + 1], b[i + 1]
            p = next((j for j in range(min(len(x), len(y))) if x[j] != y[j]), min(len(x), len(y)))
            print(k, "|", a[i][:120])
            print("   old ...", x[max(0, p - 60) : p + 60])
            print("   new ...", y[max(0, p - 60) : p + 60])
    if len(a) != len(b):
        print(f"the dumps have {len(a)} and {len(b)} lines")
    print(kinds)
    return 1 if kinds["memory in neither"] or len(a) != len(b) else 0


if __name__ == "__main__":
    sys.exit(main())
