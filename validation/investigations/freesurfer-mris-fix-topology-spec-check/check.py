# SPDX-License-Identifier: Apache-2.0
"""``model.cpp`` against the recorded heads' defect files and recon-all's logs (README.md)."""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "freesurfer-mris-sphere-compare"))

import sphere as sp
from compare import HEADS


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--model", required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--heads", default=",".join(HEADS))
    a = ap.parse_args()
    a.work.mkdir(parents=True, exist_ok=True)
    bad = 0
    for head in a.heads.split(","):
        surf = sp.recorded(head) / "surf"
        log = (sp.recorded(head) / "scripts" / "recon-all.log").read_text(errors="replace")
        for h in sp.HEMIS:
            r = subprocess.run([a.model, surf / f"{h}.qsphere.nofix", *(a.work / x for x in "lbc")], check=True, capture_output=True, text=True)  # fmt: skip
            # the call's own part of the log
            part = log[log.index(f"-seed 1234 {HEADS[head]} {h}") :]
            part = part[: part.index("Computing Initial Surface Statistics")]
            want = re.findall(r"Surface centered.*|\d+ ambiguous faces.*|\d+ defects .*| +-merging segment.*", part)  # fmt: skip
            text = []
            if [x.rstrip() for x in r.stderr.splitlines()] != [x.rstrip() for x in want]:
                text.append(f"lines differ: {r.stderr.splitlines()} against {want}")
            for x, name in zip("lbc", ("defect_labels", "defect_borders", "defect_chull"), strict=True):  # fmt: skip
                u = np.fromfile(a.work / x, "<f4")
                v = np.frombuffer((surf / f"{h}.{name}").read_bytes(), ">f4", len(u), 15)
                if (u != v).any():
                    text.append(f"{name}: {int((u != v).sum())} vertices differ")
            bad += bool(text)
            print(f"{head} {h}: {'; '.join(text) or 'equal, ' + r.stderr.splitlines()[-1].strip() + f', {len(want)} lines'}", flush=True)  # fmt: skip
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
