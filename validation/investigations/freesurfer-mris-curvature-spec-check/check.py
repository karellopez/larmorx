# SPDX-License-Identifier: Apache-2.0
"""``model.cpp`` against the recorded heads' smoothed surfaces and curvatures, bit for bit (README.md)."""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "freesurfer-mris-sphere-compare"))

import sphere as sp
from compare import HEADS


def curvatures(path: Path) -> np.ndarray:
    return np.frombuffer(path.read_bytes()[15:], ">f4").astype(np.float32)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--model", required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--heads", default=",".join(HEADS))
    ap.add_argument("--calls", default="nofix,smoothwm,white,inflated")
    a = ap.parse_args()
    a.work.mkdir(parents=True, exist_ok=True)
    bad = 0

    def tell(name: str, x: np.ndarray, y: np.ndarray, unit: str) -> None:
        nonlocal bad
        other = (x != y) & ~(np.isnan(x) & np.isnan(y))
        d = np.abs(x.astype(float) - y)
        bad += bool(other.any())
        print(f"{name}: {int(other.sum())} of {x.size} values differ" + (f", mean {d.mean():.2g}, largest {d.max():.2g} {unit}" if other.any() else ""), flush=True)  # fmt: skip

    for head in a.heads.split(","):
        surf = sp.recorded(head) / "surf"
        for h in sp.HEMIS:
            for call, n, given, made in (("nofix", "10", "orig.nofix", "smoothwm.nofix"), ("smoothwm", "3", "white.preaparc", "smoothwm")):  # fmt: skip
                if call in a.calls.split(","):
                    subprocess.run([a.model, "smooth", n, surf / f"{h}.{given}", a.work / "positions"], check=True)  # fmt: skip
                    x = np.fromfile(a.work / "positions", "<f4").reshape(-1, 3)
                    y = sp.read_surface(surf / f"{h}.{made}")[0].astype(np.float32)
                    tell(f"{head} {h}.{made}", x, y, "mm")
            for call, given in (("white", "white.preaparc"), ("inflated", "inflated")):
                if call in a.calls.split(","):
                    r = subprocess.run([a.model, "curvature", call, surf / f"{h}.{given}", a.work / "K", a.work / "H"], check=True, capture_output=True, text=True)  # fmt: skip
                    # every line but the count of draws stands in recon-all's log of the run
                    log = (sp.recorded(head) / "scripts" / "recon-all.log").read_text(errors="replace")  # fmt: skip
                    lines = [x for x in r.stderr.split("\n") if x and "draws" not in x]
                    missing = [x for x in lines if x + "\n" not in log]
                    bad += len(missing)
                    print(f"{head} {h} {call}: {len(lines) - len(missing)} of {len(lines)} lines as in the log{''.join(' | ' + x for x in missing)}")  # fmt: skip
                    for k in "KH":
                        tell(f"{head} {h}.{given}.{k}", np.fromfile(a.work / k, "<f4"), curvatures(surf / f"{h}.{given}.{k}"), "")  # fmt: skip
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
