# SPDX-License-Identifier: Apache-2.0
"""Iterations, seconds and values per stage and level from verbose logs: ``python -P levels.py LOG...``."""

import re
import sys
from pathlib import Path

for name in sys.argv[1:]:
    stage, level, total, rows = 0, 0, None, []
    for line in Path(name).read_text("utf-8", errors="replace").splitlines():
        if m := re.match(r"Stage (\d+)\s*$", line):
            stage, level = int(m[1]), 0
        elif m := re.match(r"\s*\dDIAGNOSTIC,\s*(\d+),\s*(\S+),\s*(\S+),\s*\S+,\s*(\S+?),", line):
            if int(m[1]) == 1:
                level += 1
                rows.append([stage, level, 0, 0.0, m[2], "", ""])
            rows[-1][2:4] = int(m[1]), rows[-1][3] + float(m[4])
            rows[-1][5:] = m[2], m[3]
        elif m := re.match(r"Total elapsed time: (\S+)", line):
            total = float(m[1])
    print(name, "total", total)
    for s, k, n, seconds, first, last, stop in rows:
        print(
            f"  stage {s} level {k}: {n:4d} it {seconds:8.1f} s  value {first} -> {last}  convergence {stop}"
        )
