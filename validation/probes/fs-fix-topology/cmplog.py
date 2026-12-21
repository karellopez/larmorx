# SPDX-License-Identifier: Apache-2.0
"""Compare the port's mris_fix_topology messages with a recorded recon-all.log.

``cmplog.py <recon-all.log> <hemi> <port output>``: the recorded step's lines (from ``#@# Fix
Topology <hemi>`` to the next ``#@#``, its command line left out) against the port's merged
standard output and error, as multisets (recon-all's log interleaves the two streams by their
buffering): ``LOG SAME <n> lines`` or the lines only one side has. Lines that name the subjects
directory or measure the run (its minutes, hours, memory), recon-all's own lines (``@#@FS``), the
port's notices (``larmorx: ``) and blank lines are left out on both sides.
"""

import collections
import sys

SKIP = (
    "reading input surface /",
    "writing corrected surface to /",
    "topology fixing took",
    "FSRUNTIME@",
    "#VMPC#",
    "@#@FS",
    "larmorx: ",
)


def keep(line: str) -> bool:
    return bool(line.strip()) and not any(line.startswith(s) for s in SKIP)


def recorded(log: str, hemi: str) -> list:
    out, on = [], False
    for line in open(log, encoding="utf-8", errors="replace").read().splitlines():
        if line.startswith(f"#@# Fix Topology {hemi} "):
            on = True
            continue
        if on and line.startswith("#@# "):
            break
        if on:
            out.append(line)
    # the command line recon-all echoes (with a blank line before it)
    while out and not out[0].strip():
        out.pop(0)
    if out and out[0].lstrip().startswith("mris_fix_topology "):
        out.pop(0)
    return [x for x in out if keep(x)]


def main() -> None:
    a = recorded(sys.argv[1], sys.argv[2])
    b = [x for x in open(sys.argv[3], encoding="utf-8", errors="replace").read().splitlines() if keep(x)]
    ca, cb = collections.Counter(a), collections.Counter(b)
    if ca == cb:
        print(f"LOG SAME {len(a)} lines")
        return
    only_a = list((ca - cb).elements())
    only_b = list((cb - ca).elements())
    print(f"LOG DIFF {len(only_a)} recorded only, {len(only_b)} port only")
    for x in only_a[:5]:
        print(f"  recorded: {x[:160]}")
    for x in only_b[:5]:
        print(f"  port:     {x[:160]}")


if __name__ == "__main__":
    main()
