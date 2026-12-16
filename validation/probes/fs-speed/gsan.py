# SPDX-License-Identifier: Apache-2.0
"""gsan.py <gsample folder> [depth] [min samples]: per main-thread stack key (its innermost `depth` larmorx
frames) the samples of `gsample.sh` (about one a second), the mean live threads and the mean CPU use of the
interval before each (track A's relay 70)."""

import collections
import itertools
import re
import sys

D = sys.argv[1]
depth = int(sys.argv[2]) if len(sys.argv) > 2 else 2
mn = int(sys.argv[3]) if len(sys.argv) > 3 else 5
with open(f"{D}/cpu.tsv") as fh:
    cpu = [row.split() for row in fh]
use = [0.0] + [
    (int(b[1]) - int(a[1])) / int(b[2]) / (float(b[0]) - float(a[0]))
    for a, b in itertools.pairwise(cpu)
]
samples = []
cur = None
fr = re.compile(r"^#\d+\s+(?:0x[0-9a-f]+ in )?(\S+)")
with open(f"{D}/gdb.out", errors="replace") as fh:
    for line in fh:
        if line.startswith("NTHREADS"):
            cur = [int(line.split()[1]), []]
            samples.append(cur)
        elif cur is not None and line.startswith("#"):
            m = fr.match(line)
            if m:
                f = m.group(1)
                if "larmorx_freesurfer" in f or "larmorx_core" in f:
                    f = re.sub(r"::h[0-9a-f]{16}$", "", f)
                    f = re.sub(r"^.*?larmorx_(freesurfer_)?", "", f)
                    f = re.sub(r"\{\{closure\}\}", "{c}", f)
                    cur[1].append(f[:70])
agg = collections.defaultdict(lambda: [0, 0, 0.0])
for i, (n, fs) in enumerate(samples):
    k = " < ".join(fs[:depth]) or "(none)"
    a = agg[k]
    a[0] += 1
    a[1] += n
    a[2] += use[i] if i < len(use) else 0
tot = len(samples)
print(f"samples {tot}, mean use {sum(use[:tot]) / max(1, tot):.2f}")
for k, (c, n, u) in sorted(agg.items(), key=lambda kv: -kv[1][0]):
    if c >= mn:
        print(f"{c:5d} {100 * c / tot:5.1f}% thr {n / c:4.1f} use {u / c:4.2f}  {k}")
