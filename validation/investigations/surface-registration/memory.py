# SPDX-License-Identifier: Apache-2.0
"""``python -P memory.py [--msm]``: the most memory a registration needs (the peak resident set).

Without an option: larmorx's command line on the six recorded heads' hemispheres at 1, 4 and 8 threads and with
``--finest 7`` (``/usr/bin/time``). ``--msm``: of every ``msm`` process on this machine, read from ``/proc`` every five
seconds until the last one has ended (``originals.py msm`` running beside). Both go to ``results/memory.json`` (MiB)."""

from __future__ import annotations

import json
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from common import HEADS, HEMIS, WORK, folder, ref_sphere, ref_sulc, save_json

OUT = WORK / "results" / "memory.json"


def keep(**new) -> None:
    old = json.loads(OUT.read_text(encoding="utf-8")) if OUT.is_file() else {}
    save_json(OUT, {**old, **new})


def larmorx() -> dict:
    out: dict = {}
    with tempfile.TemporaryDirectory(dir=WORK) as tmp:
        for head in HEADS:
            for hemi in HEMIS:
                d = folder(head, hemi)
                files = ["--sphere", d / "sphere.surf.gii", "--map", d / "sulc.shape.gii"]
                files += ["--reference-sphere", ref_sphere(hemi), "--reference-map", ref_sulc(hemi)]
                for threads, more in ((1, []), (4, []), (8, []), (4, ["--finest", "7"])):
                    command = [sys.executable, "-m", "larmorx", "--n-threads", threads, "surface"]
                    command += ["register", *files, *more, "--out", Path(tmp) / "o.surf.gii"]
                    done = subprocess.run(
                        ["/usr/bin/time", "-v", *(str(c) for c in command)],
                        capture_output=True,
                        text=True,
                        check=True,
                    )
                    peak = re.search(r"Maximum resident set size \(kbytes\): (\d+)", done.stderr)
                    key = "finest 7" if more else str(threads)
                    out.setdefault(key, {})[f"{head} {hemi}"] = round(int(peak[1]) / 1024, 1)
    return out


def msm() -> dict:
    peaks: dict = {}
    while True:
        alive = subprocess.run(["pgrep", "-x", "msm"], capture_output=True, text=True).stdout
        for pid in alive.split():
            try:
                words = Path(f"/proc/{pid}/cmdline").read_bytes().decode().split("\0")
                status = Path(f"/proc/{pid}/status").read_text()
            except OSError:
                continue
            peak = re.search(r"VmHWM:\s+(\d+) kB", status)
            data = next((w for w in words if w.startswith("--indata=")), "")
            if peak and str(WORK) in data:
                name = " ".join(data.split("/heads/")[1].split("/")[:2])
                name += " with --inweight" if any(w.startswith("--inweight") for w in words) else ""
                peaks[name] = round(int(peak[1]) / 1024, 1)
        if not alive.split():
            return peaks
        time.sleep(5)


if __name__ == "__main__":
    if "--msm" in sys.argv:
        keep(msm=msm())
    else:
        keep(larmorx=larmorx())
    print(OUT.read_text(encoding="utf-8"))
