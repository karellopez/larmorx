# SPDX-License-Identifier: Apache-2.0
# ruff: noqa: B023 (the small functions are used only inside the turn of the loop that makes them)
"""keep_both.py <file> ...: resolve append conflicts by keeping both sides in order (HEAD's lines, then the other's), without
printing any of them. For shared lists that only gain lines (defects.rs, test_memory_peak.py, lib.rs, PROVENANCE.md). Refuses a
file whose conflict has a common-ancestor part or whose result (Python) does not compile or defines a name twice."""

import ast
import re
import sys
from pathlib import Path

for name in sys.argv[1:]:
    t = Path(name).read_text(encoding="utf-8")
    if "\n||||||| " in t:
        sys.exit(f"{name}: a three-part conflict: resolve by hand")
    new, n = re.subn(
        r"<<<<<<< [^\n]*\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n",
        lambda m: (
            m.group(1)
            + (
                ""
                if not m.group(1)
                or not m.group(2)
                or not name.endswith(".py")
                or m.group(1).endswith("\n\n\n")
                or m.group(2)[:1] in " #"
                else "\n\n"
            )
            + m.group(2)
        ),
        t,
        flags=re.S,
    )
    if name.endswith(".py"):
        names = [
            x.name for x in ast.parse(new).body if isinstance(x, (ast.FunctionDef, ast.ClassDef))
        ]
        twice = {x for x in names if names.count(x) > 1}
        if twice:
            sys.exit(f"{name}: defined twice: {sorted(twice)}")
    if name.endswith(".rs"):
        ids = re.findall(r"^pub (?:const|static|mod) (\w+)", new, re.M) + re.findall(
            r'^\s+([A-Z][A-Z0-9]*_\d+) = "', new, re.M
        )
        twice = {x for x in ids if ids.count(x) > 1}
        if twice:
            sys.exit(f"{name}: defined twice: {sorted(twice)}")
    Path(name).write_text(encoding="utf-8", data=new)
    print(f"{name}: {n} conflict(s), both sides kept")
