# SPDX-License-Identifier: Apache-2.0
"""cpumon.py <out.tsv> <stdout file> -- <command...>: runs a command and every 0.5 s records the wall time, the
process's CPU seconds (user and system, every thread), its thread count and the last complete line of its output
file (track A's relay 70; the port keeps its standard output until the end, so the last line is the error stream's).
Run it inside a memory box."""

import os
import subprocess
import sys
import time

tsv, so = sys.argv[1], sys.argv[2]
cmd = sys.argv[sys.argv.index("--") + 1 :]
tick = os.sysconf("SC_CLK_TCK")
with open(so, "wb") as f:
    p = subprocess.Popen(cmd, stdout=f, stderr=subprocess.STDOUT)
t0 = time.monotonic()
with open(tsv, "w") as out:
    while p.poll() is None:
        try:
            with open(f"/proc/{p.pid}/stat") as fs:
                st = fs.read().rsplit(")", 1)[1].split()
            cpu = (int(st[11]) + int(st[12])) / tick
            nth = int(st[17])
        except OSError:
            break
        last = ""
        try:
            with open(so, "rb") as g:
                g.seek(0, 2)
                n = g.tell()
                g.seek(max(0, n - 2000))
                lines = g.read().split(b"\n")
                last = lines[-2].decode("utf-8", "replace") if len(lines) > 1 else ""
        except OSError:
            pass
        out.write(f"{time.monotonic() - t0:.2f}\t{cpu:.2f}\t{nth}\t{last[:120]}\n")
        out.flush()
        time.sleep(0.5)
print("rc", p.wait(), "wall", round(time.monotonic() - t0, 1))
