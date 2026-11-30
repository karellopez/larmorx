# SPDX-License-Identifier: Apache-2.0
"""Per-line sample counts of a gdb sampling log (sample.sh) of a build with line tables
(`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`): the innermost frame's line, and the first frame
in files whose path holds <in>; only the samples whose stack holds <need>, when given.

    python3 lines.py <work>/gdb.out [<in> [<need>]]
"""

import collections
import re
import sys

want = sys.argv[2] if len(sys.argv) > 2 else None
need = sys.argv[3] if len(sys.argv) > 3 else None
c0, cw, n, cur = collections.Counter(), collections.Counter(), 0, []


def place(frame):
    m = re.search(r" at (\S+):(\d+)", frame)
    return f"{m.group(1).split('/src/')[-1]}:{m.group(2)}" if m else None


def flush():
    global n
    if not cur or (need and not any(need in f for f in cur)):
        return
    n += 1
    if place(cur[0]):
        c0[place(cur[0])] += 1
    for f in cur if want else []:
        if place(f) and want in f:
            cw[place(f)] += 1
            break


with open(sys.argv[1], errors="replace") as fh:
    text = fh.read().splitlines()
for ln in text:
    if re.match(r"^#0 ", ln):
        flush()
        cur = [ln]
    elif re.match(r"^#\d+ ", ln):
        cur.append(ln)
flush()
print("samples", n)
for k, v in c0.most_common(25):
    print(f"{v:5d} {k}")
if want:
    print("--- first frame in", want)
    for k, v in cw.most_common(40):
        print(f"{v:5d} {k}")
