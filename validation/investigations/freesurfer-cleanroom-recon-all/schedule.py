# SPDX-License-Identifier: Apache-2.0
"""The plan of a run (``LARMORX_RECON_ALL_PLAN=<file>``) read: how long, how many threads were at work, what the longest way was, and what ran when.

python -P schedule.py <plan.tsv> [--threads <n>] [--all]"""

from __future__ import annotations

import argparse
import itertools
from pathlib import Path


def main() -> int:
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument("plan", type=Path)
    a.add_argument("--threads", type=int, default=4)
    a.add_argument("--all", action="store_true")
    o = a.parse_args()
    rows = []
    for line in o.plan.read_text().splitlines():
        words, alone, _, _, begun, over, threads = line.split("\t")
        rows.append((float(begun), float(over), int(threads), words, alone))
    end = max(r[1] for r in rows)
    busy = sum((b - a) * t for a, b, t, *_ in rows)
    print(
        f"{len(rows)} commands, {end:.1f} s, {busy / end:.2f} of {o.threads} threads given out on average"
    )
    times = sorted({t for r in rows for t in r[:2]})
    idle: dict[int, float] = {}
    for a_, b_ in itertools.pairwise(times):
        used = sum(r[2] for r in rows if r[0] <= a_ and r[1] >= b_)
        idle[used] = idle.get(used, 0) + b_ - a_
    print(
        "seconds with so many threads given out:", {k: round(v, 1) for k, v in sorted(idle.items())}
    )
    for a_, b_, t, words, alone in sorted(rows):
        if o.all or b_ - a_ > end / 100:
            short = " ".join(w.split("/")[-1] for w in words.split())[:110]
            print(f"{a_:7.1f} {b_:7.1f} {b_ - a_:6.1f} s x{t} {'alone ' if alone else ''}{short}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
