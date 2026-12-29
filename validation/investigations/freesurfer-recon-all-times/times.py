# SPDX-License-Identifier: Apache-2.0
"""The time of a whole recon-all, step after step: larmorx's programs beside the recorded FreeSurfer run, or FreeSurfer's own again.

    python -P times.py <recorded run> <results.jsonl> --threads N [--program <larmorx> | --freesurfer] [--steps 16 61 ...] [--defects fix|reproduce]

Each recorded step starts from the subject as it was before it (`freesurfer-replay`), one step at a time; a line of the
results file a step, written at once, so a run that is stopped goes on where it was. Give the machine to it alone: a
time beside other work is a first estimate."""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

LINE = re.compile(
    r"^\S+ (\d+)-(\S+) .*?: (.*?); exit (\S+) recorded, (\S+) replayed; ([\d.]+) s recorded, ([\d.]+) s now",
    re.M,
)
REPLAY = [sys.executable, "-P", "-m", "larmorx_validation", "freesurfer-replay"]


def one(run: str, step: str, words: list[str], threads: int, env: dict[str, str]) -> dict:
    with tempfile.TemporaryDirectory(prefix="recon-all-times-") as work:
        # (FreeSurfer's own programs get the thread count from the replay; a larmorx program from its command)
        call = [*REPLAY, "run", run, step, "--work", work, "--threads", str(threads), *words]
        p = subprocess.run(call, capture_output=True, text=True, env=env, check=False)
    m = LINE.search(p.stdout)
    if m is None:
        return {"step": step, "problem": (p.stdout + p.stderr)[-300:]}
    return {
        "step": step,
        "program": m[2],
        "result": m[3],
        "done": m[4] == m[5],
        "recorded_s": float(m[6]),
        "now_s": float(m[7]),
    }


def summary(rows: list[dict]) -> str:
    good = [r for r in rows if r.get("done")]
    theirs, ours = (sum(r[k] for r in good) for k in ("recorded_s", "now_s"))
    left = [r for r in rows if not r.get("done")]
    return (
        f"{len(good)} steps done: recorded {theirs:.0f} s, now {ours:.0f} s ({theirs / max(ours, 1e-9):.1f} times); "
        f"{len(left)} not done, recorded {sum(r.get('recorded_s', 0) for r in left):.0f} s: "
        + ", ".join(sorted({str(r.get("program", r["step"])) for r in left}))
    )


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("run")
    ap.add_argument("results", type=Path)
    ap.add_argument("--threads", type=int, required=True)
    ap.add_argument("--program", type=Path)
    ap.add_argument("--freesurfer", action="store_true")
    ap.add_argument("--steps", nargs="*")
    ap.add_argument("--defects", default="fix", choices=["fix", "reproduce"])
    args = ap.parse_args()
    if args.freesurfer == bool(args.program):
        ap.error("either --program or --freesurfer")
    env = dict(os.environ)
    env.pop("LARMORX_FREESURFER_BIN", None)
    if args.freesurfer:
        env["LARMORX_ORACLE_CACHE_MODE"] = "off"
        words = []
    else:
        options = f"--n-threads {args.threads} --upstream-defects {args.defects} --implementation clean-room"
        words = ["--command", f"{args.program.resolve()} {options} freesurfer"]
    listed = subprocess.run(
        [*REPLAY, "steps", args.run], capture_output=True, text=True, check=True
    )
    steps = [
        x.split()[0]
        for x in listed.stdout.splitlines()
        if x.split()[:1] and x.split()[0].isdigit() and x.split()[1] != "final"
    ]
    rows = []
    if args.results.exists():
        rows = [json.loads(x) for x in args.results.read_text(encoding="utf-8").splitlines()]
    there = {r["step"] for r in rows}
    for step in args.steps or steps:
        if step in there:
            continue
        row = one(args.run, step, words, args.threads, env) | {"load": round(os.getloadavg()[0], 1)}
        rows.append(row)
        with args.results.open("a", encoding="utf-8") as f:
            f.write(json.dumps(row) + "\n")
    print(args.run, f"{args.threads} threads:", summary(rows), flush=True)


if __name__ == "__main__":
    main()
