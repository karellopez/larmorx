# SPDX-License-Identifier: Apache-2.0
"""Every recorded call of mris_place_surface (recon-all's: six heads in two streams, one with a T2) replayed with the port.

    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-place-surface/heads.py \
        <larmorx-freesurfer> --mode reproduce|fix --threads 1 --jobs 4 --work <folder> \
        [--which placements|maps|all] [--runs <run> ...]

One line per call: the replay tool's verdict on the files the step wrote, the seconds (recorded, now) and, for a
placement, whether the standard output is recon-all's own record of it (times, memory, thread counts, the folder, the
host's name and one line FreeSurfer's threads add up in any order aside). The recorded subjects are read only: each step
runs in a copy (`freesurfer-replay`), removed after it. Ends with `HEADS-PASS` or `HEADS-FAIL <n>`.
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import os
import re
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import prog  # noqa: E402
from larmorx_validation.freesurfer.recording import Recording  # noqa: E402

MASKS = [
    (r"VMPeak = \d+", "VMPeak = #"),
    (r"VmPeak +\d+", "VmPeak #"),
    (r" *[0-9.]+ +minutes", " # minutes"),
    (r"finished in +[0-9.]+ min", "finished in # min"),
    (r"host= *\S+,", "host=#,"),
    (r"--threads \d+", "--threads #"),
    # the clock of the placement on a second image
    (r"^(Creating \w+ distance volumes t=|t = | +vno = \d+, t = |CPTL: t = )\S+$", r"\1#"),
]
DROP = re.compile(
    r"vertices more than 2 sigmas|^@#@FSTIME|^@#@FSLOADPOST|^setenv SUBJECTS_DIR|^cd "
)


def mask(line: str) -> str:
    for a, b in MASKS:
        line = re.sub(a, b, line)
    return line.rstrip()


def stream(runs: Path, run: str, out: Path) -> str:
    """The port's standard output against the same call's part of recon-all's terminal output."""
    mine = out.read_text(errors="replace").split("\n")
    first = next(i for i, x in enumerate(mine) if x.startswith("mris_place_surface "))
    recorded = (runs / run / "recon-all.out").read_text(errors="replace").split("\n")
    ours = [mask(x) for x in mine[first:] if not DROP.search(x)]
    while ours and not ours[-1]:
        ours.pop()
    best = None
    for i, x in enumerate(recorded):
        if mask(x) != ours[0]:
            continue
        theirs = [mask(y) for y in recorded[i : i + 2 * len(ours)] if not DROP.search(y)]
        n = sum(a != b for a, b in zip(ours, theirs[: len(ours)], strict=False))
        best = n if best is None else min(best, n)
    if best is None:
        return "stream not found"
    return f"stream SAME ({len(ours)} lines)" if best == 0 else f"stream DIFFERS ({best} lines)"


def port(argv: list[str]) -> int:
    """``--port <kept output> <larmorx-freesurfer> <threads> <mode> <program> <arguments...>``."""
    out, exe, threads, mode, *call = argv
    with open(out, "wb") as f:
        words = [exe, "--n-threads", threads, "--upstream-defects", mode, "freesurfer", *call]
        return subprocess.run(words, stdout=f, check=False).returncode


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("port", type=Path)
    ap.add_argument("--mode", choices=("reproduce", "fix"), default="reproduce")
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--which", choices=("placements", "maps", "all"), default="all")
    ap.add_argument("--runs", nargs="*")
    ap.add_argument("--work", type=Path, required=True)
    a = ap.parse_args(argv)
    ws = prog.workspace()
    runs = ws / "oracles" / "freesurfer-8.2.0" / "runs"
    replay = [sys.executable, "-m", "larmorx_validation", "freesurfer-replay"]
    work = a.work.resolve()
    work.mkdir(parents=True, exist_ok=True)
    calls = []
    for run in a.runs or sorted(
        p.name
        for p in runs.iterdir()
        if not p.name.endswith("-1thread") and (p / "record").is_dir()
    ):
        for s in Recording(runs / run).steps:
            if s.program != "mris_place_surface":
                continue
            step = str(s.index)
            placed = not {"--curv-map", "--area-map", "--thickness"} & set(s.argv)
            if a.which == "all" or placed == (a.which == "placements"):
                on = s.argv[s.argv.index("--mmvol") + 2] if "--mmvol" in s.argv else ""
                calls.append((run, step, placed, on))

    def one(call: tuple[str, str, bool, str]) -> tuple[bool, str]:
        run, step, placed, on = call
        name = work / f"{run}-{step}"
        me = shlex.join([sys.executable, "-P", str(Path(__file__).resolve()), "--port", f"{name}.out",
                         str(a.port.resolve()), str(a.threads), a.mode])  # fmt: skip
        done = subprocess.run([*replay, "run", run, step, "--threads", str(a.threads), "--command", me,
                               "--work", str(name)], capture_output=True, text=True, check=False)  # fmt: skip
        shutil.rmtree(name, ignore_errors=True)
        m = re.search(r"\): ([A-Z]+;.*)", done.stdout)
        said = m.group(1) if m else f"no verdict (status {done.returncode})"
        text = stream(runs, run, Path(f"{name}.out")) if placed else ""
        ok = said.startswith("REPRODUCED;") and (not placed or "SAME" in text)
        kind = "placement" if placed else "map"
        text += f" (on the {on} image)" if on else ""
        return ok, f"{run} {step} {kind}: {said} {text}".rstrip()

    bad = 0
    with cf.ThreadPoolExecutor(max_workers=a.jobs) as pool:
        for ok, line in pool.map(one, calls):
            bad += not ok
            print(line, flush=True)
    placed = sum(c[2] for c in calls)
    print(f"{a.mode}, {a.threads} thread(s): {len(calls) - bad} of {len(calls)} calls FreeSurfer's "
          f"({placed} placements, {len(calls) - placed} maps), load {os.getloadavg()[0]:.0f}")  # fmt: skip
    print("HEADS-PASS" if bad == 0 else f"HEADS-FAIL {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    if sys.argv[1:2] == ["--port"]:
        raise SystemExit(port(sys.argv[2:]))
    raise SystemExit(main())
