# SPDX-License-Identifier: Apache-2.0

"""golden_union.py <sha> [--theirs <case> ...] [--ours <case> ...]: tests/golden/golden.json of HEAD and of the merged commit, joined as data and written.

Reads the commits themselves (a merge with several common ancestors has no readable ancestor in the index). A case that one
side alone changed is that side's; the tool stops when both changed one case differently, or when each side holds another
ancestor's version of it, unless the case is named: `--theirs` or `--ours` says whose sums are right. The stamp (`recorded`: the commit and the day) stays HEAD's: the batch records its own."""

import importlib.util
import json
import subprocess
import sys
from pathlib import Path

P = "tests/golden/golden.json"
SHA = sys.argv[1]
SIDE = {}
for word in sys.argv[2:]:
    if word in ("--theirs", "--ours"):
        side = word[2:]
    else:
        SIDE[word] = side


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def read(commit):
    return json.loads(git("show", f"{commit}:{P}"))


def join(bases, o, t, path=""):
    out = {}
    for k in list(o) + [k for k in t if k not in o]:
        y, z = o.get(k), t.get(k)
        olds = [b.get(k) for b in bases]
        if y == z or (path == "/recorded" and y is not None):
            out[k] = y
        elif isinstance(y, dict) and isinstance(z, dict) and path.count("/") < 1:
            out[k] = join([x or {} for x in olds], y, z, f"{path}/{k}")
        elif y in olds and z not in olds:
            if z is not None:
                out[k] = z
        elif z in olds and y not in olds:
            if y is not None:
                out[k] = y
        elif path == "/cases" and k in SIDE:
            out[k] = z if SIDE[k] == "theirs" else y
            print(f"{k}: {SIDE[k]}, as told")
        elif not isinstance(y, dict) and not path:
            out[k] = y
            print("top-level value kept from ours:", k, str(y)[:60], "| theirs", str(z)[:60])
        else:
            sys.exit(f"both sides changed {path}/{k}")
    return out


ours, theirs = read("HEAD"), read(SHA)
joined = join([read(b) for b in git("merge-base", "--all", "HEAD", SHA).split()], ours, theirs)
spec = importlib.util.spec_from_file_location("record_golden", "scripts/record_golden.py")
record = importlib.util.module_from_spec(spec)
spec.loader.exec_module(record)
Path(P).write_text(record.dumps(joined))


def count(d):
    return sum(len(v) for v in d.values() if isinstance(v, dict))


print("cases:", count(ours), "ours,", count(theirs), "theirs,", count(joined), "joined")
