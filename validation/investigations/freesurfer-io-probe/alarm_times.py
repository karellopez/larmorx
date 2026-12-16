# SPDX-License-Identifier: Apache-2.0
"""How long each call of a group takes in the official probe: the calls near a group's alarm.

Part 5's groups give every call an alarm of 1 second (``compare.py``'s ``alarm1``): a reader that
goes through a matrix of a size it could not allocate does not end in time, every other call takes
milliseconds. A call that takes about the alarm's second ends before it or not with the machine's
load, and so the group's hash changes from pass to pass (the spec's §39.2, relay 33). This tool
runs a group's calls with a longer alarm (``--alarm``, default 6 seconds), one batch per
environment of ``compare.py``'s four runs (or the first ``--envs`` of them), reads the probe's lines
as they come, and takes each call's time as the time between its line and the line before (the
probe prints and flushes one line per call; a first call of ``mip`` absorbs the fixture's set-up).
It prints the calls whose time in any run lies between ``--low`` and ``--high`` seconds (default
0.1 and 4: within reach of the 1-second alarm under load), with their times and results, and a
count of the calls that ended under ``--low`` and of those that reached the alarm.

    scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-io-probe/alarm_times.py \\
        --probe <workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_io_probe --scratch <folder> \\
        --groups imat4,imatz [--seed 7] [--alarm 6] [--envs 2]
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import compare


def envs(b: compare.Batch, guard: Path, count: int) -> list[tuple[str, dict[str, str]]]:
    """The environments of ``compare.Runner.probe_runs``, in its order."""
    base = dict(compare.BASE_ENV, **b.env)
    out = [("plain", base), ("perturb", dict(base, MALLOC_PERTURB_="0"))]
    for mode, fill in compare.GUARDS if b.guards else ():
        out.append(
            (mode, dict(base, LD_PRELOAD=str(guard), MALLOC_GUARD_=mode, MALLOC_PERTURB_=fill))
        )
    return out[:count]


def timed_run(argv: list[str], env: dict[str, str], cwd: Path, n: int) -> list[tuple[float, bytes]]:
    """The probe's lines with the time each took (the gap since the line before)."""
    p = subprocess.Popen(argv, env=env, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    assert p.stdout is not None
    out = []
    last = None
    for raw in p.stdout:
        now = time.monotonic()
        out.append((0.0 if last is None else now - last, raw.rstrip(b"\n")))
        last = now
    p.wait()
    if len(out) != n:
        raise SystemExit(f"{argv}: {len(out)} lines for {n} calls (status {p.returncode})")
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--probe", type=Path, required=True)
    ap.add_argument("--scratch", type=Path, required=True)
    ap.add_argument("--groups", default="imat4,imatz")
    ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("--alarm", type=int, default=6)
    ap.add_argument("--envs", type=int, default=4)
    ap.add_argument("--low", type=float, default=0.1)
    ap.add_argument("--high", type=float, default=4.0)
    a = ap.parse_args()
    probe = a.probe.resolve()
    scratch = a.scratch.resolve()
    work = scratch / "work"
    work.mkdir(parents=True, exist_ok=True)
    batches = compare.all_batches(compare.Gen(a.seed), [g for g in a.groups.split(",") if g])
    for b in batches:
        compare.licence_guard(b)
        calls = [ln.split(" ", 1)[1] if ln.startswith("@") else ln for ln in b.lines]
        lines = ["@1 mip", *(f"@{a.alarm} {c}" for c in calls)]
        path = scratch / "batch" / f"{b.name}-times.txt"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("".join(ln + "\n" for ln in lines), encoding="latin-1")
        argv = [str(probe), "batch", os.path.relpath(path, work)]
        if b.fixed_layout:
            argv = ["setarch", "-R", *argv]
        runs = []
        for name, env in envs(b, probe.parent / "guard_malloc.so", a.envs):
            t0 = time.monotonic()
            runs.append((name, timed_run(argv, env, work, len(lines))[1:]))
            print(f"{b.name}: {name} run {time.monotonic() - t0:.1f} s", flush=True)
        near = fast = alarm = 0
        for i, call in enumerate(calls):
            times = [r[i][0] for _, r in runs]
            heads = [r[i][1].split(b" ", 1)[0].decode(errors="replace") for _, r in runs]
            if all(t < a.low for t in times):
                fast += 1
                continue
            if all(h == "TIMEOUT" for h in heads):
                alarm += 1
                continue
            near += 1
            cells = ", ".join(
                f"{n} {t:.3f} s {h}" for (n, _), t, h in zip(runs, times, heads, strict=True)
            )
            print(f"NEAR {b.name} {i}: {cells}: {call[:160]}", flush=True)
        print(f"{b.name}: {len(calls)} calls, {fast} under {a.low} s in every run, {alarm} reached the "
              f"{a.alarm}-second alarm in every run, {near} between", flush=True)  # fmt: skip
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
