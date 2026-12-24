# SPDX-License-Identifier: Apache-2.0
"""What the allowances of an open comparison hide: the lines that differ, whose four runs on the probe agree, where FreeSurfer finished, and
that pass only because the candidate noted a defect allowed in both modes. ``compare.py`` counts them as ``defect corrected``; here the first
of each kind is printed, for a reader to say whether the defect explains it (relay 9 found an interpolation that no text named so: FS-931's
allowance had covered it).

    PYTHONPATH=validation/src python -P hidden.py <io|maths|mri|volume|filter> <probe> <candidate> <folder> [<groups, or all> [<seed>]]
"""

from __future__ import annotations

import re
import sys
from collections import defaultdict
from pathlib import Path
from typing import Any

from again import load


def main() -> int:
    name, probe, candidate, folder = sys.argv[1], *(Path(a).resolve() for a in sys.argv[2:5])
    asked = sys.argv[5] if len(sys.argv) > 5 else "all"
    seed = int(sys.argv[6]) if len(sys.argv) > 6 else 7
    loop = load(name)
    # (the filters' loop stands on the volumes')
    base = loop if hasattr(loop, "write_batch") else loop.vol
    if base is not loop:
        base.LICENCE_COMMANDS = base.LICENCE_COMMANDS | loop.LICENCE
    folder.mkdir(parents=True, exist_ok=True)
    runner = loop.Runner(probe, folder, True)
    groups = list(loop.GROUPS) if asked == "all" else asked.split(",")
    if hasattr(loop, "all_batches"):
        batches = list(loop.all_batches(loop.Gen(seed), groups))
    else:
        batches = [b for g in groups for b in getattr(loop.Gen(seed), g)()]
    seen: dict[tuple[str, bytes], list[tuple[str, Any, Any]]] = defaultdict(list)
    for b in batches:
        path = base.write_batch(folder, b)
        theirs, memory = runner.probe_runs(b, path)
        ours = runner.candidate_run(candidate, b, path, "reproduce")
        for line, x, y, varies in zip(b.lines, theirs, ours, memory, strict=True):
            p, q = base.decode(x), base.decode(y)
            ids = set(re.findall(rb"^upstream defect (\S+) ", q[2], re.M))
            q = (q[0], q[1], base.NOTICE.sub(b"", q[2]))
            if p == q or varies or p[0][:5] in (b"CRASH", b"TIMEO"):
                continue
            both = {i.encode() for i in getattr(b, "both", "").split(",")}
            if ids & both:
                seen[b.group, b" ".join(sorted(ids & both))].append((line, p, q))
    for (group, ids_), found in seen.items():
        line, p, q = found[0]
        print(f"{len(found)} of {group}, {ids_.decode()}: {line[-160:]}")
        print("   FreeSurfer:", *(t[-120:] for t in p))
        print("   clean room:", *(t[-120:] for t in q))
    print(f"{sum(map(len, seen.values()))} lines in {len(seen)} kinds")
    return 0


if __name__ == "__main__":
    sys.exit(main())
