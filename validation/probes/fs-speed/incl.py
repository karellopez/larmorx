# SPDX-License-Identifier: Apache-2.0
"""Inclusive sample counts of a gdb sampling log (sample.sh): each function's share of the samples
whose stack holds it.

    python3 incl.py <work>/gdb.out [how many]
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
inc = collections.Counter(n for s in samples for n in set(s))
print("samples", len(samples))
for n, c in inc.most_common(int(sys.argv[2]) if len(sys.argv) > 2 else 30):
    print(f"{c:6d} {100 * c / max(len(samples), 1):5.1f}% {n[:150]}")
