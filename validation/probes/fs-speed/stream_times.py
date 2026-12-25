# SPDX-License-Identifier: Apache-2.0
"""Every step of a recorded recon-all, FreeSurfer 8.2.0's program beside the port at one thread count: which of larmorx's
programs is slower than FreeSurfer's? None may be (the user's goal).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-speed/stream_times.py \\
        --bin crates-freesurfer/target/release/larmorx-freesurfer --run ds000005-sub-01-classic --threads 4 \\
        --work <a short folder> --json <file> [--long 120] [--rounds 1] [--only mri_fill,...]
    python -P validation/probes/fs-speed/stream_times.py --table <file> [<file> ...]

Each step's subject is rebuilt as it was before it (the replay tool), then both programs run in it in turns, ``--rounds`` times,
on the wall clock, nothing cached. A step whose recorded run took FreeSurfer more than ``--long`` seconds is not run by FreeSurfer
again unless the port needs more than half the recorded time: its recorded seconds stand (the recording's own thread count and
machine load: marked). Steps of the same program and seconds on the other hemisphere are steps of their own. The file is written after every step: a
run that was stopped goes on where it was. What it gives on a busy machine is a first estimate; the outputs' identity is the replays'.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import time
from collections import defaultdict
from pathlib import Path


def seconds(argv: list[str], rb, limit: float) -> tuple[int | None, float]:
    start = time.perf_counter()
    try:
        p = subprocess.run(
            argv, cwd=rb.cwd, env=rb.env, capture_output=True, check=False, timeout=limit
        )
    except subprocess.TimeoutExpired:
        return None, time.perf_counter() - start
    return p.returncode, time.perf_counter() - start


def again(replay, rec, step, dest: Path, threads: int):
    shutil.rmtree(dest, ignore_errors=True)
    return replay.rebuild(rec, step, dest, threads=threads)


def ported(binary: Path) -> set[str]:
    """The programs the binary holds."""
    p = subprocess.run([binary, "freesurfer"], capture_output=True, text=True, check=False)
    text = (p.stdout + p.stderr).split("available: ")[-1].split(")")[0]
    return {w.strip() for w in text.split(",")}


def measure(a: argparse.Namespace) -> None:
    from larmorx_validation.freesurfer import package, replay
    from larmorx_validation.freesurfer.diagnostic import found
    from larmorx_validation.freesurfer.recording import Recording
    from larmorx_validation.oracle_cache.store import workspace

    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    rec = Recording(ws / "oracles/freesurfer-8.2.0/runs" / a.run)
    have = ported(a.bin)
    rows = json.loads(a.json.read_text(encoding="utf-8")) if a.json.is_file() else []
    done = {(r["run"], r["step"], r["threads"]) for r in rows}
    only = set(a.only.split(",")) if a.only else None
    for step in rec.steps:
        name = Path(step.argv[0]).name if step.argv else step.program
        if step.final or (a.run, step.label, a.threads) in done or (only and name not in only):
            continue
        row = {"run": a.run, "step": step.label, "program": name, "threads": a.threads, "recorded": step.seconds,
               "load": round(os.getloadavg()[0], 1)}  # fmt: skip
        if name not in have:
            row["port"] = None
        else:
            dest = a.work / f"s{step.label}"[:40]
            shutil.rmtree(dest, ignore_errors=True)
            try:
                rb = replay.rebuild(rec, step, dest, threads=a.threads)
                port = [
                    str(a.bin.resolve()),
                    "--n-threads",
                    str(a.threads),
                    "--upstream-defects",
                    a.mode,
                    "freesurfer",
                    *rb.argv,
                ]
                official = [
                    str(package.launcher(rb.argv[0], rb.env["FREESURFER_HOME"])),
                    *rb.argv[1:],
                ]
                # (a script leaves alone what is newer than its inputs: a fresh folder for each of its runs)
                script = Path(official[0]).read_bytes()[:2] == b"#!"
                # (no official program gets a diagnostic setting: its recorded seconds stand)
                never = found(rb.argv[0], rb.argv[1:], rb.env)
                fs, ours, codes = [], [], set()
                for k in range(a.rounds):
                    if script and k:
                        rb = again(replay, rec, step, dest, a.threads)
                    code, s = seconds(port, rb, 3600)
                    ours.append(round(s, 2))
                    codes.add(code)
                    if not never and (step.seconds <= a.long or s > 0.5 * step.seconds):
                        if script:
                            rb = again(replay, rec, step, dest, a.threads)
                        code, s = seconds(official, rb, 7200)
                        fs.append(round(s, 2))
                        codes.add(code)
                row |= {"port": ours, "freesurfer": fs, "exit_ok": codes == {step.exit}}
            except Exception as e:  # a step the replay tool cannot rebuild: said, not hidden
                row["error"] = f"{type(e).__name__}: {str(e)[:160]}"
            shutil.rmtree(dest, ignore_errors=True)
        rows.append(row)
        a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
        print(
            row["step"],
            row.get("port"),
            row.get("freesurfer"),
            row["recorded"],
            row.get("error", ""),
            flush=True,
        )
    print("TIMES-END", flush=True)


def table(files: list[Path]) -> str:
    """The programs, the slowest beside FreeSurfer first."""
    rows = [r for f in files for r in json.loads(f.read_text(encoding="utf-8"))]
    by: dict[str, list[dict]] = defaultdict(list)
    for r in rows:
        if r.get("port"):
            by[r["program"]].append(r)
    lines = [
        "| Program | Steps | FreeSurfer, s | larmorx, s | FreeSurfer / larmorx | The slowest step beside FreeSurfer's |",
        "|---|---|---|---|---|---|",
    ]
    out = []
    for p, mine in by.items():
        fs = [min(r["freesurfer"]) if r["freesurfer"] else r["recorded"] for r in mine]
        us = [min(r["port"]) for r in mine]
        old = "" if all(r["freesurfer"] for r in mine) else " (recorded)"
        worst = min(zip(fs, us, mine, strict=True), key=lambda x: x[0] / max(x[1], 1e-3))
        out.append((sum(fs) / max(sum(us), 1e-3),
                    f"| {p} | {len(mine)} | {sum(fs):.1f}{old} | {sum(us):.1f} | {sum(fs) / max(sum(us), 1e-3):.1f} | "
                    f"{worst[2]['step']}: {worst[0]:.2f} and {worst[1]:.2f} |"))  # fmt: skip
    lines += [ln for _, ln in sorted(out)]
    none = sorted({r["program"] for r in rows if r.get("port") is None and "error" not in r})
    bad = [r for r in rows if r.get("error") or r.get("exit_ok") is False]
    lines += [
        "",
        f"Not larmorx-freesurfer's programs: {', '.join(none) or 'none'}. Steps that could not be timed: "
        + (
            "; ".join(f"{r['step']}: {r.get('error', 'another exit status')}" for r in bad)
            or "none"
        )
        + ".",
    ]
    return "\n".join(lines)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--bin", type=Path)
    ap.add_argument("--run", default="ds000005-sub-01-classic")
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--rounds", type=int, default=1)
    ap.add_argument("--long", type=float, default=120)
    ap.add_argument("--mode", default="fix")
    ap.add_argument("--only", default="")
    ap.add_argument("--work", type=Path)
    ap.add_argument("--json", type=Path)
    ap.add_argument("--table", type=Path, nargs="+")
    a = ap.parse_args()
    if a.table:
        print(table(a.table))
        return 0
    if not (a.bin and a.work and a.json):
        ap.error("--bin, --work and --json")
    measure(a)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
