# SPDX-License-Identifier: Apache-2.0
"""The table of a whole recon-all's times from the results files of `times.py`, and its sums.

    python -P table.py <out.csv> --freesurfer f1.jsonl f4.jsonl f8.jsonl --clean-room c1.jsonl c4.jsonl c8.jsonl

The files of a side are its runs on 1, 4 and 8 threads, or on those of `--freesurfer-threads` and
`--clean-room-threads`. A speed is given only where both sides ran on the same number of threads."""

from __future__ import annotations

import argparse
import csv
import json
from pathlib import Path

SAME = ("REPRODUCED", "REPRODUCED; A LOG DIFFERS")


def read(path: Path) -> dict[int, dict]:
    rows = [json.loads(x) for x in path.read_text(encoding="utf-8").splitlines()]
    assert all(r["done"] for r in rows), path
    return {int(r["step"]): r for r in rows}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("out", type=Path)
    ap.add_argument("--freesurfer", nargs="+", type=Path, required=True)
    ap.add_argument("--clean-room", nargs="+", type=Path, required=True)
    ap.add_argument("--freesurfer-threads", nargs="+", type=int, default=[1, 4, 8])
    ap.add_argument("--clean-room-threads", nargs="+", type=int, default=[1, 4, 8])
    args = ap.parse_args()
    theirs = dict(zip(args.freesurfer_threads, map(read, args.freesurfer), strict=True))
    ours = dict(zip(args.clean_room_threads, map(read, args.clean_room), strict=True))
    first = next(iter(theirs.values()))
    steps = sorted(first)
    assert all(sorted(run) == steps for side in (theirs, ours) for run in side.values())
    words = {
        s: {run[s]["result"] for run in ours.values()} for s in steps
    }  # (one verdict a step, whatever the thread count)
    assert all(len(w) == 1 for w in words.values()), words
    with args.out.open("w", encoding="utf-8", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(
            ["step", "program"]
            + [f"freesurfer_{t}_s" for t in theirs]
            + [f"clean_room_{t}_s" for t in ours]
            + ["files"]
        )
        for s in steps:
            word = next(iter(words[s]))
            files = "the same" if word in SAME else "other values"
            if "DETERMINISTIC" in word:
                files = "the same where FreeSurfer is deterministic"
            w.writerow(
                [s, first[s]["program"]]
                + [run[s]["now_s"] for run in theirs.values()]
                + [run[s]["now_s"] for run in ours.values()]
                + [files]
            )
    for t in sorted({*theirs, *ours}):
        a, b = (
            sum(r["now_s"] for r in side[t].values()) if t in side else None
            for side in (theirs, ours)
        )
        line = [f"{t} threads, {len(steps)} steps:"]
        if a is not None:
            recorded = sum(r["recorded_s"] for r in theirs[t].values())
            line.append(f"FreeSurfer {a:.0f} s (recorded {recorded:.0f} s)")
        if b is not None:
            line.append(f"clean rooms {b:.0f} s")
        if a is not None and b is not None:
            line.append(f"{a / b:.1f} times")
        print(line[0], ", ".join(line[1:]))


if __name__ == "__main__":
    main()
