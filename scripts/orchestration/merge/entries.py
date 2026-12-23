# SPDX-License-Identifier: Apache-2.0
# ruff: noqa: B023, E731 (the small functions are used only inside the turn of the loop that makes them)
"""entries.py <file> ...: conflicts in a list of single entries, joined without writing one twice: larmorx_core's defects.rs (an entry is
`FS_n = ...,` with its sentence) and lists of quoted words (policy.py). Ours in order, then the other side's new ones. An ID with two sentences stops."""

import re
import subprocess
import sys
from pathlib import Path

C = re.compile(r"<<<<<<< [^\n]*\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n", re.S)
for f in sys.argv[1:]:
    t = Path(f).read_text(encoding="utf-8")
    rs = f.endswith(".rs")
    n = [0, 0]
    ent = (
        (
            lambda s: re.findall(
                r'^    [A-Z][A-Z0-9]*_\d+ = "[^"]+", "[^"]+", \w+,\n        ".*?";\n',
                s,
                re.M | re.S,
            )
        )
        if rs
        else (lambda s: s.splitlines(True))
    )
    key = lambda e: re.match(r"\s*(\w+) = ", e)[1] if rs else e.strip()
    outside = {key(e): e for e in ent(C.sub("", t))}
    git = lambda *a: subprocess.run(["git", *a], capture_output=True, text=True).stdout
    old = {
        e
        for b in git("merge-base", "--all", "HEAD", "MERGE_HEAD").split()
        for e in ent(git("show", f"{b}:{f}"))
    }
    late = {}

    def join(m):
        a, b = ent(m[1]), ent(m[2])
        assert "".join(a) == m[1] and "".join(b) == m[2], f"{f}: something else than entries"
        have = dict(outside)
        out = []
        for e in a + b:
            k = key(e)
            if k in have:
                if have[k] != e and e in old:
                    print("ours is newer", k)
                elif have[k] != e and have[k] in old:
                    print("theirs is newer", k)
                    late[have[k]] = e
                elif have[k] != e:
                    sys.exit(f"{f}: two texts for {k}")
                n[1] += 1
                continue
            have[k] = e
            outside[k] = e
            out.append(e)
        n[0] += 1
        return "".join(out)

    t = C.sub(join, t)
    for a, b in late.items():
        assert t.count(a) == 1
        t = t.replace(a, b)
    Path(f).write_text(encoding="utf-8", data=t)
    print(f"{f}: {n[0]} blocks, {n[1]} entries were there already")
