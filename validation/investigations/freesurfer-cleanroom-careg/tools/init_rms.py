# SPDX-License-Identifier: Apache-2.0
"""The `init RMS` of every descent (48 in recon-all's call) in FreeSurfer's runs of one head (the recorded run and the
band's work folders: t8, p1, p2, p3) beside candidate logs: where a candidate's registrations part from FreeSurfer's
spread (relay 29).

    python -P init_rms.py --head ds000228-sub-pixar008 --logs <log>[,<log>...]

It reads only the open tool's files (compare.py's readers) and the recorded outputs.
"""

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare


def values(lines: list[str]) -> list[str]:
    return [s.split("init RMS")[1].strip() for s in lines if "init RMS" in s]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--head", required=True)
    ap.add_argument("--logs", default="")
    a = ap.parse_args()
    cols = {"recorded": values(compare.recorded_log(a.head))}
    for v in ("t8", "p1", "p2", "p3"):
        f = compare.work(a.head, v) / "register.log"
        if f.is_file():
            cols[v] = values(f.read_text(errors="replace").splitlines())
    for f in [x for x in a.logs.split(",") if x]:
        cols[Path(f).stem[-12:]] = values(Path(f).read_text(errors="replace").splitlines())
    print("descent " + " ".join(f"{k:>12}" for k in cols))
    for i in range(len(cols["recorded"])):
        row = [c[i] if i < len(c) else "-" for c in cols.values()]
        print(f"{i:3d} reg {i // 12 + 1} " + " ".join(f"{x:>12}" for x in row))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
