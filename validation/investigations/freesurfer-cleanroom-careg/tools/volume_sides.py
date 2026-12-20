# SPDX-License-Identifier: Apache-2.0
"""The trial's volume check (the spec's §6.3 item 10) per structure across the heads, left against right (relay 34):
for each judged structure and head, the mean absolute volume difference over the candidate's seven runs (each against
FreeSurfer's run on the same inputs) as a share of rule B's limit, the signed mean (candidate minus FreeSurfer), and
FreeSurfer's own average difference (its six perturbed runs against its recorded run, `band.json`); then the misses and
the mean share per side. A side whose misses gather where FreeSurfer's own differences are small shows a band that is
tighter there, not a difference of the candidate's own.

    python -P volume_sides.py <trial json of compare.py trial --json> [--all]

It reads only the trial's json and the open tool's `band.json`.
"""

import json
import sys
from pathlib import Path

BAND = Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare" / "band.json"
# FreeSurfer's left labels and their right counterparts (its colour table's numbers)
PAIRS = {2: 41, 3: 42, 4: 43, 5: 44, 7: 46, 8: 47, 10: 49, 11: 50, 12: 51, 13: 52, 17: 53, 18: 54}
PAIRS |= {26: 58, 28: 60, 30: 62, 31: 63}
RIGHT = {v: k for k, v in PAIRS.items()}


def side(label: int) -> str:
    return "left" if label in PAIRS else ("right" if label in RIGHT else "midline")


def main() -> int:
    trial = json.loads(Path(sys.argv[1]).read_text())
    band = json.loads(BAND.read_text())["heads"]
    show_all = "--all" in sys.argv
    rows: dict[int, dict[str, tuple[float, float, float, float]]] = {}
    for head, t in trial.items():
        b = band[head]
        limits = b["band"]["volume"]
        for label in (int(k) for k in b["judged"]):
            k = str(label)
            d = [
                r["labels"]["volume_mm3"].get(k, 0.0) - r["labels"]["volume_ref_mm3"].get(k, 0.0)
                for r in t["runs"].values()
            ]
            mean_abs = sum(abs(x) for x in d) / len(d)
            rows.setdefault(label, {})[head] = (
                mean_abs,
                limits[k]["limit"],
                sum(d) / len(d),
                limits[k]["avg"],
            )
    totals: dict[str, list[float]] = {}
    print("label side misses: per head |d|/limit (signed mean d, FreeSurfer's own average), mm3")
    for label in sorted(rows):
        cells = rows[label]
        misses = [h for h, (m, lim, _, _) in cells.items() if m > lim]
        t = totals.setdefault(side(label), [0, 0.0, 0])
        t[0] += len(misses)
        t[1] += sum(m / lim for m, lim, _, _ in cells.values())
        t[2] += len(cells)
        if misses or show_all:
            text = " ".join(
                f"{h.split('-')[0]} {m / lim:.2f} ({s:+.0f}, {avg:.0f})"
                for h, (m, lim, s, avg) in cells.items()
            )
            print(f"{label:>4} {side(label)} {len(misses)}: {text}")
    for s, (n, share, count) in totals.items():
        print(
            f"{s}: {int(n)} of {int(count)} checks outside; mean |d|/limit {share / max(count, 1):.3f}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
