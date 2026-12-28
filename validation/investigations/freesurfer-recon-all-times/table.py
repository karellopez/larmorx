# SPDX-License-Identifier: Apache-2.0
"""The table of a whole recon-all's times from the results files of `times.py`, and its sums.

    python -P table.py <out.csv> --freesurfer f1.jsonl f4.jsonl f8.jsonl --clean-room c1.jsonl c4.jsonl c8.jsonl

The three files of a side are its runs on 1, 4 and 8 threads."""

from __future__ import annotations

import argparse
import csv
import json
from pathlib import Path

THREADS = (1, 4, 8)
SAME = ("REPRODUCED", "REPRODUCED; A LOG DIFFERS")


def read(path: Path) -> dict[int, dict]:
    rows = [json.loads(x) for x in path.read_text(encoding="utf-8").splitlines()]
    assert all(r["done"] for r in rows), path
    return {int(r["step"]): r for r in rows}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("out", type=Path)
    ap.add_argument("--freesurfer", nargs=3, type=Path, required=True)
    ap.add_argument("--clean-room", nargs=3, type=Path, required=True)
    args = ap.parse_args()
    theirs = dict(zip(THREADS, map(read, args.freesurfer), strict=True))
    ours = dict(zip(THREADS, map(read, args.clean_room), strict=True))
    steps = sorted(theirs[1])
    assert all(sorted(side[t]) == steps for side in (theirs, ours) for t in THREADS)
    words = {
        s: {ours[t][s]["result"] for t in THREADS} for s in steps
    }  # (one verdict a step, whatever the thread count)
    assert all(len(w) == 1 for w in words.values()), words
    with args.out.open("w", encoding="utf-8", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(
            ["step", "program"]
            + [f"freesurfer_{t}_s" for t in THREADS]
            + [f"clean_room_{t}_s" for t in THREADS]
            + ["files"]
        )
        for s in steps:
            word = next(iter(words[s]))
            files = "the same" if word in SAME else "other values"
            if "DETERMINISTIC" in word:
                files = "the same where FreeSurfer is deterministic"
            w.writerow(
                [s, theirs[1][s]["program"]]
                + [theirs[t][s]["now_s"] for t in THREADS]
                + [ours[t][s]["now_s"] for t in THREADS]
                + [files]
            )
    for t in THREADS:
        a, b = (sum(r["now_s"] for r in side[t].values()) for side in (theirs, ours))
        recorded = sum(r["recorded_s"] for r in theirs[t].values())
        print(
            f"{t} threads, {len(steps)} steps: FreeSurfer {a:.0f} s (recorded {recorded:.0f} s), clean rooms {b:.0f} s, {a / b:.1f} times"
        )


if __name__ == "__main__":
    main()
