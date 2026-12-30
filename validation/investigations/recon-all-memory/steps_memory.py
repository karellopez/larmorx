#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""The memory of a `recon-all` that runs its programs in its own process, step by step (Linux).

    steps_memory.py <recon-all.log> <out.csv> -- <command...>

Runs the command and looks at the process every 50 ms: for each program the log names at its end (`@#@FSTIME`), its
seconds, the highest resident memory while it ran (the kernel's own mark, set back at each step's start) and what the
process still holds at its end."""

import csv
import re
import subprocess
import sys
import time
from pathlib import Path


def status(pid):
    held = {}
    with open(f"/proc/{pid}/status", encoding="ascii", errors="replace") as f:
        for line in f:
            if line.startswith(("VmRSS:", "VmHWM:")):
                name, value = line.split(":")
                held[name] = int(value.split()[0]) / 1024
    return held.get("VmRSS", 0.0), held.get("VmHWM", 0.0)


def main():
    log, out, dashes, *command = sys.argv[1:]
    assert dashes == "--"
    start = time.time()
    p = subprocess.Popen(command, stdout=subprocess.DEVNULL)
    rows, at, rest, peak = [], 0, "", 0.0
    if Path(log).exists():
        at = Path(log).stat().st_size
    end = re.compile(r"@#@FSTIME +\S+ (\S+) N \d+ e (\S+)")
    while p.poll() is None:
        time.sleep(0.05)
        try:
            rss, high = status(p.pid)
        except OSError:
            break
        peak = max(peak, high)
        try:
            with open(log, "rb") as f:
                f.seek(at)
                new = f.read()
        except OSError:
            continue
        at += len(new)
        rest += new.decode("utf-8", "replace")
        lines = rest.split("\n")
        rest = lines.pop()
        ended = [m for m in map(end.search, lines) if m]
        for k, m in enumerate(ended):
            last = k == len(ended) - 1
            rows.append((len(rows) + 1, m[1], float(m[2]), round(peak), round(rss) if last else ""))
        if ended:
            peak = 0.0
            try:
                with open(f"/proc/{p.pid}/clear_refs", "w", encoding="ascii") as f:
                    f.write("5")
            except OSError:
                break
    p.wait()
    with open(out, "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["step", "program", "seconds", "peak_mib", "held_after_mib"])
        w.writerows(rows)
    top = max(rows, key=lambda r: r[3], default=None)
    print(
        f"status {p.returncode}, {time.time() - start:.0f} s, {len(rows)} programs; the highest: {top}; held at the end: {rows[-1][4] if rows else '-'} MiB"
    )
    return p.returncode


if __name__ == "__main__":
    sys.exit(main())
