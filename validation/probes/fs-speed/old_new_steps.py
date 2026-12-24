# SPDX-License-Identifier: Apache-2.0
"""Two builds of the port on the recorded steps of some programs: the bytes of what they write and the
seconds they take (track F relay 6: a library function made faster must not change a program's output).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

For each step of ``--programs`` in ``--runs``: the old and the new build replayed one after the other
at ``--threads`` in both modes (``larmorx_validation freesurfer-replay``), the new one also at the other
``--counts`` with ``reproduce``; an MGZ file is compared by its header, voxels and scan parameters, an
LTA file without its comment lines (both hold the command line and the time), any other whole.

    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-speed/old_new_steps.py \\
        <old larmorx-freesurfer> <new larmorx-freesurfer> <a scratch folder> \\
        --programs mri_convert,mri_normalize,mri_segment --runs ds000005-sub-01-classic
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import shutil
import struct
import subprocess
import sys
from pathlib import Path

VOXEL_BYTES = {0: 1, 1: 4, 3: 4, 4: 2, 10: 2}


def digest(p: Path) -> str:
    b = p.read_bytes()
    b = gzip.decompress(b) if b[:2] == b"\x1f\x8b" else b
    if p.suffix in (".mgz", ".mgh"):
        w, h, d, n, t = struct.unpack(">5i", b[4:24])
        b = b[: 284 + w * h * d * n * VOXEL_BYTES[t] + 20]
    elif p.suffix == ".lta":
        b = b"\n".join(x for x in b.splitlines() if not x.startswith(b"#"))
    return hashlib.sha256(b).hexdigest()


def replay(work: Path, run: str, step: str, exe: Path, mode: str, threads: int):
    """The verdict against the recording, the seconds, the digest of each output."""
    shutil.rmtree(work, ignore_errors=True)
    report = work.with_suffix(".json")
    command = f"{exe} --n-threads {threads} --upstream-defects {mode} freesurfer"
    subprocess.run(
        [sys.executable, "-m", "larmorx_validation", "freesurfer-replay", "run", run, step,
         "--threads", str(threads), "--command", command, "--work", str(work),
         "--json", str(report)],
        capture_output=True, check=False,
    )  # fmt: skip
    d = json.loads(report.read_text(encoding="utf-8"))[0]
    root = next(work.rglob("subjects"))
    names = [f["replay_path"] for f in d["files"]]
    found = {n: [digest(p) for p in sorted(root.rglob(Path(n).name))] for n in names}
    return d["verdict"], d["seconds"]["replayed"], found


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("old", type=Path)
    ap.add_argument("new", type=Path)
    ap.add_argument("work", type=Path)
    ap.add_argument("--programs", required=True)
    ap.add_argument("--runs", required=True)
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--counts", type=int, nargs="*", default=[1, 8])
    a = ap.parse_args()
    old, new, work, t = a.old.resolve(), a.new.resolve(), a.work.resolve() / "steps", a.threads
    work.parent.mkdir(parents=True, exist_ok=True)
    different = 0
    for run in a.runs.split(","):
        steps = subprocess.run(
            [sys.executable, "-m", "larmorx_validation", "freesurfer-replay", "steps", run],
            capture_output=True, text=True, check=True,
        ).stdout  # fmt: skip
        for line in steps.splitlines():
            step, program, *_ = [*line.split(), "", ""]
            if program not in a.programs.split(","):
                continue
            for mode in ("reproduce", "fix"):
                v0, s0, d0 = replay(work, run, step, old, mode, t)
                v1, s1, d1 = replay(work, run, step, new, mode, t)
                different += d0 != d1
                says = "the same bytes" if d0 == d1 else "DIFFERENT"
                text = f"{run} {step} {program} {mode}: {v0} / {v1}; {says}; t{t} {s0:.1f} -> {s1:.1f} s"
                for n in a.counts if mode == "reproduce" else []:
                    _, s, d = replay(work, run, step, new, mode, n)
                    different += d != d1
                    text += f"; t{n} {s:.1f} s {'the same' if d == d1 else 'DIFFERENT'}"
                print(text, flush=True)
    shutil.rmtree(work, ignore_errors=True)
    print(f"END: {different} different")
    return 1 if different else 0


if __name__ == "__main__":
    raise SystemExit(main())
