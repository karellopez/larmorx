# SPDX-License-Identifier: Apache-2.0
"""register_missing.py: the defects of larmorx_core's table that docs/findings/upstream-defects.md does not hold, as ranges (one line). Run in the repository."""

import re
from pathlib import Path

code = set(
    re.findall(
        r'^    [A-Z][A-Z0-9]*_\d+ = "([A-Z0-9]+-\d+)"',
        Path("crates/larmorx-core/src/defects.rs").read_text(),
        re.M,
    )
)
reg = Path("docs/findings/upstream-defects.md").read_text()
said = set(re.findall(r"[A-Z0-9]+-\d+", reg))
for a, b in re.findall(
    r"([A-Z]+[A-Z0-9]*-\d+)`? (?:to|and|\.\.) `?((?:[A-Z]+[A-Z0-9]*-)?\d+)", reg
):
    p, i = a.split("-")
    j = b.split("-")[-1]
    if i.isdigit() and j.isdigit() and 0 < int(j) - int(i) < 400:
        said |= {f"{p}-{n:0{len(i)}d}" for n in range(int(i), int(j) + 1)}
m = sorted((x.split("-")[0], int(x.split("-")[1])) for x in code - said)
out = []
for p, n in m:
    if out and out[-1][0] == p and out[-1][2] == n - 1:
        out[-1][2] = n
    else:
        out.append([p, n, n])
print(
    len(m),
    "without a row:",
    ", ".join(f"{p}-{a}" + (f"..{b}" if b > a else "") for p, a, b in out)[:900],
)
