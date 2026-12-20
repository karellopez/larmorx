# SPDX-License-Identifier: Apache-2.0
"""Samples of a gdb sampling log (gsample.sh, sample.sh) per marker function: each sample goes to
the innermost frame whose function name is one of the markers (else `(other)`), with that frame's
caller line inside it when the build has line tables (relay 70 of track D: the metric properties'
parts in mris_inflate's stage bench).

    python3 marks.py <work>/gdb.out <marker> [<marker> ...]
"""

import collections
import re
import sys

marks = sys.argv[2:]
frame = re.compile(r"^#(\d+) +(?:0x[0-9a-f]+ in )?([^ <(]+)")
place = re.compile(r" at (\S+):(\d+)")
samples, cur = [], None
with open(sys.argv[1], errors="replace") as fh:
    for line in fh:
        if line.startswith("NTHREADS"):
            cur = []
            samples.append(cur)
            continue
        m = frame.match(line)
        if m and cur is not None:
            p = place.search(line)
            cur.append((m.group(2), f"{p.group(1).split('/src/')[-1]}:{p.group(2)}" if p else "?"))
hits, lines = collections.Counter(), collections.Counter()
for s in samples:
    if not s:
        continue
    found = "(other)"
    inner = "?"
    for k, (name, _) in enumerate(s):
        if name in marks:
            found = name
            # the line inside the marker: the frame just below it (its callee's call site) holds
            # the marker's own file and line
            inner = s[k - 1][1] if k > 0 else s[k][1]
            break
    hits[found] += 1
    lines[(found, inner)] += 1
n = sum(hits.values())
print(f"samples {n}")
for name, c in hits.most_common():
    print(f"{c:6d} {100 * c / max(n, 1):5.1f}% {name}")
print("--- lines inside the markers (the call or statement sampled)")
for (name, ln), c in lines.most_common(40):
    if name != "(other)":
        print(f"{c:6d} {name} {ln}")
