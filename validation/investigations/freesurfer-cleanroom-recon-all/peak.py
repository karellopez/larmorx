# SPDX-License-Identifier: Apache-2.0
"""The most memory a whole run holds, seen from outside: every process of it added up, twice a second and more (its own pages and, once, those it shares).

    python -P peak.py <table.json> <command> ...

The table holds the largest sum, when it was, and which processes were there then. Linux only (/proc)."""

import json
import subprocess
import sys
import time
from pathlib import Path


def children() -> dict[int, list[int]]:
    found: dict[int, list[int]] = {}
    for p in Path("/proc").iterdir():
        if p.name.isdigit():
            try:
                parent = int((p / "stat").read_text().rpartition(")")[2].split()[1])
            except (OSError, IndexError):
                continue
            found.setdefault(parent, []).append(int(p.name))
    return found


def held(pid: int) -> int:
    """KiB of a process, a page that several share counted in parts (``Pss``)."""
    try:
        for line in Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines():
            if line.startswith("Pss:"):
                return int(line.split()[1])
    except OSError:
        pass
    return 0


def main() -> int:
    table, command = Path(sys.argv[1]), sys.argv[2:]
    begun = time.monotonic()
    run = subprocess.Popen(command)
    most: dict = {"kib": 0}
    while run.poll() is None:
        tree, waiting = children(), [run.pid]
        there: dict[int, int] = {}
        while waiting:
            pid = waiting.pop()
            there[pid] = held(pid)
            waiting += tree.get(pid, [])
        total = sum(there.values())
        if total > most["kib"]:
            most = {
                "kib": total,
                "seconds": round(time.monotonic() - begun, 1),
                "processes": {str(k): v for k, v in there.items()},
            }
        time.sleep(0.4)
    most |= {
        "status": run.returncode,
        "wall": round(time.monotonic() - begun, 1),
        "command": command,
    }
    table.write_text(json.dumps(most, indent=1) + "\n")
    print(
        f"{most['kib'] / 1024:.0f} MiB after {most.get('seconds')} s of {most['wall']} s, status {run.returncode}"
    )
    return run.returncode


if __name__ == "__main__":
    sys.exit(main())
