# SPDX-License-Identifier: Apache-2.0
"""Do the memory tests give the same peaks beside each other as one after the other?

Usage: python -P compare.py <out folder> <pytest -k expression> [--rounds N] [--workers M] [--logs-only]

Runs the chosen cases of ``tests/parity/test_memory_peak.py`` one after the other (twice a round, for the
peaks' own spread from run to run) and on ``M`` pytest-xdist workers (once a round), reads the lines every
test prints ("larmorx 12.3 MiB, FSL 14.5") from the logs, and writes ``peaks.json`` and ``peaks.md``: for
each figure the serial range and the parallel range. It fails when an outcome changes, when a figure is
missing on one side, or when a parallel peak lies outside the serial range by more than 1 MiB and 1 %.
``--logs-only`` compares the folder's logs again and runs nothing.

The originals' peaks come from the oracle cache where a test allows it: larmorx's own peaks are the ones
measured afresh in every run.
"""

import argparse
import json
import re
import subprocess
import sys
import time
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
# pytest's heading above what a passed test printed (-rP); beside a long name one underscore only
TEST = re.compile(r"^_+ (?:\[gw\d+\] )?(test_.+?) _+$")
FIGURE = re.compile(r"([A-Za-z][\w.\-]*) (\d+(?:\.\d+)?)(?= MiB|,|$)")


def figures_of(output: str) -> tuple[str, dict[str, float]]:
    """The outcome (pytest's last line, without the time and the count of tests left out) and the
    figures of each test, by its name: two tests may print the same words."""
    last = [s for s in output.splitlines() if re.search(r"\d+ (passed|failed)|no tests", s)]
    outcome = re.sub(r"( in .*|, \d+ deselected)", "", last[-1]).strip("= ") if last else "nothing"
    figures = {}
    test = "?"
    for line in output.splitlines():
        if m := TEST.match(line):
            test = m.group(1)
        if " MiB" in line and ": " in line:
            name, values = line.split(": ", 1)
            for what, mib in FIGURE.findall(values):
                figures[f"{test}: {name.strip()} | {what}"] = float(mib)
    return outcome, figures


def run(expression: str, workers: int, log: Path) -> None:
    spread = ["-n", str(workers), "--dist", "worksteal"] if workers > 1 else ["-p", "no:xdist"]
    tests = ["tests/parity/test_memory_peak.py", "-k", expression]
    t = time.time()
    p = subprocess.run(
        [sys.executable, "-m", "pytest", "-q", "-rP", *spread, *tests],
        cwd=REPO,
        capture_output=True,
        text=True,
        check=False,
    )
    log.write_text(p.stdout + p.stderr, encoding="utf-8")
    print(f"{workers} worker(s): exit {p.returncode}, {time.time() - t:.0f} s", flush=True)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("out", type=Path)
    ap.add_argument("expression", nargs="?", default="")
    ap.add_argument("--rounds", type=int, default=2)
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--logs-only", action="store_true")
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    for r in range(0 if a.logs_only else a.rounds):
        for n, workers in enumerate((1, a.workers, 1)):
            kind = "serial" if workers == 1 else "parallel"
            run(a.expression, workers, a.out / f"round{r}-{kind}-{n}.log")
    peaks = defaultdict(lambda: {"serial": [], "parallel": []})
    outcomes = {"serial": set(), "parallel": set()}
    for log in sorted(a.out.glob("round*.log")):
        kind = log.stem.split("-")[1]
        outcome, figures = figures_of(log.read_text(encoding="utf-8"))
        outcomes[kind].add(outcome)
        for k, v in figures.items():
            peaks[k][kind].append(v)
    outside = []
    rows = [
        f"| Test: figure | One by one (MiB) | On {a.workers} workers (MiB) |",
        "|---|---|---|",
    ]
    for k, v in sorted(peaks.items()):
        s, p = v["serial"], v["parallel"]
        if not s or not p:
            outside.append(k)
            continue
        slack = max(1.0, 0.01 * max(s))
        if min(p) < min(s) - slack or max(p) > max(s) + slack:
            outside.append(k)
        cell = k.replace("|", "/")
        rows.append(f"| {cell} | {min(s):.1f} to {max(s):.1f} | {min(p):.1f} to {max(p):.1f} |")
    (a.out / "peaks.json").write_text(json.dumps(peaks, indent=1), encoding="utf-8")
    (a.out / "peaks.md").write_text("\n".join(rows) + "\n", encoding="utf-8")
    same = outcomes["serial"] == outcomes["parallel"] and len(outcomes["serial"]) == 1
    tests = {k.split(": ")[0] for k in peaks}
    own = max(
        (max(v["serial"]) - min(v["serial"]) for v in peaks.values() if v["serial"]), default=0
    )
    print(f"outcomes: {next(iter(outcomes['serial'])) if same else outcomes}")
    print(f"{len(tests)} tests, {len(peaks)} figures, {len(outside)} outside the serial range")
    print(f"the serial runs' own largest spread: {own:.1f} MiB")
    for k in outside:
        print("  ", k, dict(peaks[k]))
    return 0 if same and peaks and not outside else 1


if __name__ == "__main__":
    raise SystemExit(main())
