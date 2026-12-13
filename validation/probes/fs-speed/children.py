# SPDX-License-Identifier: Apache-2.0
"""The direct callees of one function in a gdb sampling log (sample.sh): for the samples whose stack holds a
frame whose name contains <name>, the frame just below its innermost such frame (or "(self)"), counted.

    python3 children.py <work>/gdb.out <name> [how many]
"""

import collections
import re
import sys

samples, cur = [], None
with open(sys.argv[1], errors="replace") as fh:
    text = fh.read().splitlines()
for ln in text:
    m = re.match(r"^#(\d+) +(?:0x[0-9a-f]+ in )?(\S+)", ln)
    if not m:
        continue
    if m.group(1) == "0":
        cur = []
        samples.append(cur)
    if cur is not None:
        cur.append(re.sub(r"\.llvm\.\d+", "", m.group(2)))
want = sys.argv[2]
kids = collections.Counter()
total = 0
for s in samples:
    idx = [i for i, f in enumerate(s) if want in f]
    if not idx:
        continue
    total += 1
    i = min(idx)  # the innermost frame holding the name (frame 0 is the innermost)
    kids[s[i - 1] if i > 0 else "(self)"] += 1
print("samples", len(samples), "holding", want, total)
for n, c in kids.most_common(int(sys.argv[3]) if len(sys.argv) > 3 else 25):
    print(f"{c:6d} {100 * c / max(total, 1):5.1f}% {n[:150]}")
