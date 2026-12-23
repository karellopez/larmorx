# SPDX-License-Identifier: Apache-2.0
# ruff: noqa: E731, E741 (the small functions are used only inside the turn of the loop that makes them)
"""rows.py <file.md> <other sha>: resolve conflicts in a PROVENANCE table or list by its key (a row's first cell, a list item's first
code word): ours in order, a row only the other side changed since the merge bases replaced, its new rows added at the end of the block."""

import re
import subprocess
import sys
from pathlib import Path

f, sha = sys.argv[1:]
C = re.compile(r"<<<<<<< [^\n]*\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n", re.S)


def items(s):
    out = []
    for l in s.splitlines(True):
        if out and l.startswith("  "):
            out[-1] += l
        else:
            out.append(l)
    return out


key = lambda s: (re.match(r"(?:\| *|- )(`[^`]+`)", s) or [None, s])[1]
bases = subprocess.run(
    ["git", "merge-base", "--all", "HEAD", sha], capture_output=True, text=True, check=True
).stdout.split()
B = [
    subprocess.run(["git", "show", f"{b}:{f}"], capture_output=True, text=True).stdout
    for b in bases
]
O = subprocess.run(["git", "show", f"HEAD:{f}"], capture_output=True, text=True, check=True).stdout
whole = {key(x): x for x in items(O) if key(x) != x}
late = {}


def join(m):
    o, t = items(m[1]), items(m[2])
    ko = [key(x) for x in o]
    assert len(set(ko)) == len(ko), "a key twice in ours"
    for x in t:
        k = key(x)
        if k not in ko and k in whole:  # ours has it elsewhere in the file
            if whole[k] == x or any(x in b for b in B):
                print("ours has it elsewhere", k)
            elif any(whole[k] in b for b in B):
                late[whole[k]] = x
                print("theirs is newer (ours elsewhere)", k)
            else:
                sys.exit(f"both sides changed {k} (in two places)")
        elif k not in ko:
            o.append(x)
            ko.append(k)
            print("added", k)
        elif o[ko.index(k)] == x:
            pass
        elif any(o[ko.index(k)] in b for b in B):
            o[ko.index(k)] = x
            print("replaced", k)
        elif any(x in b for b in B):
            print("ours is newer", k)
        else:
            sys.exit(f"both sides changed {k}")
    return "".join(o)


t = Path(f).read_text(encoding="utf-8")
t, n = C.subn(join, t)
for a, b in late.items():
    assert t.count(a) == 1, a[:80]
    t = t.replace(a, b)
Path(f).write_text(encoding="utf-8", data=t)
print(f, n, "blocks")
