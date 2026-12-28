# SPDX-License-Identifier: Apache-2.0
"""Recorded recon-all steps timed at equal thread counts: FreeSurfer 8.2.0's own program and the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

For each thread count, each recording and each step: the subject directory rebuilt once as it was
before the step (the replay tool, ``larmorx_validation.freesurfer.replay.rebuild`` at that thread
count: ``OMP_NUM_THREADS`` and the step's thread options), then ``--rounds`` rounds of FreeSurfer's
program (its launcher, uncached: the oracle-output cache would serve a stored run) and the port
(``<larmorx-freesurfer> --n-threads N --upstream-defects <mode> freesurfer <step's command>``)
alternately (with ``--base <larmorx-freesurfer>``, a second port binary, the build before a change,
in the same rounds: relay 61 of track D), each timed on the wall clock; the exit statuses must be
the recorded one. The rebuilt
folder is removed after its step. The outputs' identity is the replays' (the program's validation
record); this measures time only. With ``--recorded`` FreeSurfer's program is not run again: its
seconds are those of its own recon-all run at that thread count (``<run>`` at 4 threads, ``<run>-1thread``
at 1), for a program of 20 minutes and more a call; the row then says ``recorded``. The ports' times taken beside
other work are longer than on that run's quieter machine, so such a comparison is on FreeSurfer's side. Keep ``--work`` short: several of FreeSurfer's programs end with
"buffer overflow detected" (status -6) when a file's whole name passes 255 bytes. Run it inside a memory box on a quiet machine (the user's rule
of 2026-11-30: the same thread count on both sides):

    scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-speed/time_steps.py \\
        --bin crates-freesurfer/target/release/larmorx-freesurfer --steps mri_convert mri_convert:2 \\
        --threads 1 4 8 --rounds 2 --work <work> --json <work>/times.json

``time_steps.py --table <times.json>...`` prints such files as a table.

(``PYTHONPATH`` the worktree's ``python`` and ``validation/src``; ``LD_LIBRARY_PATH`` as the
cache's key wants it does not matter here: nothing is cached.)
"""

from __future__ import annotations

import argparse
import json
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

from larmorx_validation.freesurfer import package, replay
from larmorx_validation.freesurfer.recording import Recording
from larmorx_validation.oracle_cache.store import workspace


def runs_default() -> list[str]:
    ws = workspace()
    assert ws is not None, "set LARMORX_WORKSPACE"
    root = ws / "oracles" / "freesurfer-8.2.0" / "runs"
    return sorted(p.name for p in root.iterdir() if p.name.endswith(("-classic", "-v8")))


def timed(argv: list[str], rb: replay.Rebuilt) -> tuple[int, float]:
    start = time.perf_counter()
    p = subprocess.run(argv, cwd=rb.cwd, env=rb.env, capture_output=True, check=False)
    return p.returncode, time.perf_counter() - start


def table(files: list[str]) -> int:
    """``--table <json>...``: the best rounds of these files as Markdown, a line per step, a column per thread count."""
    rows = [r for f in files for r in json.loads(Path(f).read_text(encoding="utf-8"))]
    counts = sorted({r["threads"] for r in rows})
    print(
        "| step | "
        + " | ".join(f"{n} thread{'s' if n > 1 else ''}: FreeSurfer, port (s)" for n in counts)
        + " |"
    )
    print("|---|" + "---|" * len(counts))
    for run, step in dict.fromkeys((r["run"], r["step"]) for r in rows):
        cells = []
        for n in counts:
            of = [
                r
                for r in rows
                if (r["run"], r["step"], r["threads"]) == (run, step, n) and r["exit_ok"]
            ]
            fs, port = ([x for r in of for x in r[k]] for k in ("freesurfer", "port"))
            cells.append(f"{min(fs):.1f}, {min(port):.1f}" if of else "")
        print(f"| {run} {step} | " + " | ".join(cells) + " |")
    return 0


def main() -> int:
    if sys.argv[1:2] == ["--table"]:
        return table(sys.argv[2:])
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--bin", type=Path, required=True)
    ap.add_argument("--base", type=Path, help="a second port binary timed in the same rounds")
    ap.add_argument("--steps", nargs="+", required=True)
    ap.add_argument("--runs", nargs="*", default=None)
    ap.add_argument("--threads", nargs="+", type=int, default=[1, 4, 8])
    ap.add_argument("--rounds", type=int, default=2)
    ap.add_argument("--mode", default="reproduce")
    ap.add_argument("--drop-at-1", nargs="*", default=[], help="words left out of both command lines at one thread "
                    "(a program's own --parallel, which starts threads whatever OMP_NUM_THREADS says)")  # fmt: skip
    ap.add_argument(
        "--recorded",
        action="store_true",
        help="FreeSurfer's seconds from its own run of recon-all, not timed again",
    )
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--json", type=Path, required=True)
    a = ap.parse_args()
    ws = workspace()
    rows = []
    for n in a.threads:
        for run in a.runs or runs_default():
            rec = Recording(ws / "oracles" / "freesurfer-8.2.0" / "runs" / run)
            for text in a.steps:
                try:
                    step = rec.select(text)
                except KeyError:
                    # a step this recording does not hold (mri_nu_correct.mni:2 in a v8 run)
                    continue
                dest = a.work / f"{run}-{step.label}-t{n}"
                if dest.exists():
                    shutil.rmtree(dest)
                rb = replay.rebuild(rec, step, dest, threads=n)
                fs = package.launcher(rb.argv[0], rb.env["FREESURFER_HOME"])
                argv = [w for w in rb.argv if n > 1 or w not in a.drop_at_1]
                official = [str(fs), *argv[1:]]
                port = [str(a.bin.resolve()), "--n-threads", str(n), "--upstream-defects",
                        a.mode, "freesurfer", *argv]  # fmt: skip
                base = [str(a.base.resolve()), *port[1:]] if a.base else None
                t_fs, t_port, t_base, codes = [], [], [], set()
                if a.recorded:
                    own = run + ("-1thread" if n == 1 else "")
                    if n not in (1, 4) or not (rec.root.parent / own).is_dir():
                        shutil.rmtree(dest)
                        continue
                    own = Recording(rec.root.parent / own).select(text)
                    t_fs.append(own.seconds)
                    codes.add(own.exit)
                for _ in range(a.rounds):
                    if not a.recorded:
                        c1, s1 = timed(official, rb)
                        t_fs.append(s1)
                        codes.add(c1)
                    c2, s2 = timed(port, rb)
                    t_port.append(s2)
                    codes.add(c2)
                    if base:
                        c3, s3 = timed(base, rb)
                        t_base.append(s3)
                        codes.add(c3)
                ok = codes == {step.exit}
                row = {"run": run, "step": step.label, "threads": n, "freesurfer": t_fs,
                       "port": t_port, "exit_ok": ok, **({"recorded": True} if a.recorded else {})}  # fmt: skip
                if base:
                    row["base"] = t_base
                rows.append(row)
                print(f"{run} {step.label} t{n}: FreeSurfer {min(t_fs):.2f} s, port {min(t_port):.2f} s"
                      f"{f', base {min(t_base):.2f} s' if base else ''}"
                      f"{'' if ok else f' EXIT {sorted(codes)}, recorded {step.exit}'}", flush=True)  # fmt: skip
                shutil.rmtree(dest)
    a.json.parent.mkdir(parents=True, exist_ok=True)
    a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    for n in a.threads:
        sel = [r for r in rows if r["threads"] == n]
        fs = sum(min(r["freesurfer"]) for r in sel)
        po = sum(min(r["port"]) for r in sel)
        med_fs = sum(statistics.median(r["freesurfer"]) for r in sel)
        med_po = sum(statistics.median(r["port"]) for r in sel)
        print(f"TOTAL t{n}: {len(sel)} steps; FreeSurfer {fs:.1f} s (median rounds {med_fs:.1f}), "
              f"port {po:.1f} s (median {med_po:.1f}); exits ok {all(r['exit_ok'] for r in sel)}")  # fmt: skip
    print("TIMES-END")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
