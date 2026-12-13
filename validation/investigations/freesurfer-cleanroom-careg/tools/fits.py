# SPDX-License-Identifier: Apache-2.0
"""The renormalisation's fitted peaks (`gca=`, the atlas peak times the scale) of candidate logs against FreeSurfer's
recorded run on the same head: per label FreeSurfer's value, each log's, and the count of labels that differ.

    python -P fits.py --head ds000005-sub-01 --logs <log>[,<log>...]
"""

import argparse
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare

FIT = re.compile(
    r".*\((\d+)\): linear fit = ([0-9.]+) x \+ 0\.0 \(\d+ voxels, peak = \d+\), gca=([0-9.]+)"
)


def peaks(lines: list[str]) -> dict[int, str]:
    out = {}
    for s in lines:
        m = FIT.match(s)
        if m:
            out[int(m.group(1))] = m.group(3)
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--head", required=True)
    ap.add_argument("--logs", required=True)
    a = ap.parse_args()
    ref = peaks(compare.recorded_log(a.head))
    logs = a.logs.split(",")
    mine = [peaks(Path(f).read_text(errors="replace").splitlines()) for f in logs]
    labels = sorted(set(ref) | {k for m in mine for k in m})
    print("label FreeSurfer " + " ".join(Path(f).stem[-12:] for f in logs))
    for lb in labels:
        row = [ref.get(lb, "-")] + [m.get(lb, "-") for m in mine]
        mark = "" if all(x == row[0] for x in row[1:]) else "  *"
        print(f"{lb:5d} " + " ".join(f"{x:>10}" for x in row) + mark)
    print(
        "differ: "
        + " ".join(str(sum(1 for lb in labels if m.get(lb) != ref.get(lb))) for m in mine)
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
