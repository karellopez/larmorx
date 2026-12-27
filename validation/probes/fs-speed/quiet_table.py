# SPDX-License-Identifier: Apache-2.0
"""The clean rooms' times over recon-all's steps on a quiet machine (``stream_times.py --long 0``, the port alone), beside the
seconds of FreeSurfer's own recorded run at the same thread count.

    python -P validation/probes/fs-speed/quiet_table.py validation/probes/fs-speed/quiet-clean-rooms-2026-12-26-4-threads.json
"""

import json
import sys
from collections import defaultdict
from pathlib import Path

for name in sys.argv[1:]:
    by: dict[str, list[float]] = defaultdict(lambda: [0, 0.0, 0.0])
    without: dict[str, float] = defaultdict(float)
    for row in json.loads(Path(name).read_text(encoding="utf-8")):
        seconds = row["recorded"] or 0.0
        if row.get("port") and row.get("exit_ok"):
            b = by[row["program"]]
            b[0], b[1], b[2] = b[0] + 1, b[1] + min(row["port"]), b[2] + seconds
        else:
            without[row["program"]] += seconds
    print(
        f"{name}\n| program | calls | FreeSurfer, s | clean room, s | times |\n|---|---|---|---|---|"
    )
    for k, (n, ours, theirs) in sorted(by.items(), key=lambda kv: -kv[1][2]):
        print(f"| {k} | {n} | {theirs:.1f} | {ours:.2f} | {theirs / ours if ours else 0:.0f} |")
    ours, theirs = (sum(v[i] for v in by.values()) for i in (1, 2))
    print(f"| together | | {theirs:.0f} | {ours:.1f} | {theirs / ours:.0f} |")
    print(f"no clean room yet: {sum(without.values()):.0f} s: " + ", ".join(f"{k} {v:.0f}" for k, v in sorted(without.items(), key=lambda kv: -kv[1])))  # fmt: skip
