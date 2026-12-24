# SPDX-License-Identifier: Apache-2.0
"""``model.cpp`` against the recorded heads' inflated surfaces and sulcal depths, bit for bit (README.md)."""

from __future__ import annotations

import argparse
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
    ap.add_argument("--double", action="store_true", help="the time step 0.9 in double")
    a = ap.parse_args()
    bad = 0
    for head in a.heads.split(","):
        surf = sp.recorded(head) / "surf"
        for h in sp.HEMIS:
            for given, made in (("smoothwm.nofix", "inflated.nofix"), ("smoothwm", "inflated")):
                depth = a.work / "sulc" if made == "inflated" else None
                subprocess.run([a.model, surf / f"{h}.{given}", a.work / "positions", depth or "-", *(["double"] if a.double else [])],
                               check=True, stdout=subprocess.DEVNULL)  # fmt: skip
                x = np.fromfile(a.work / "positions", "<f4").reshape(-1, 3)
                y = sp.read_surface(surf / f"{h}.{made}")[0].astype(np.float32)
                d = np.sqrt(((x.astype(float) - y) ** 2).sum(1))
                text = f"{head} {h}.{made}: {int((x != y).any(1).sum())} of {len(x)} vertices differ, mean {d.mean():.2g}, largest {d.max():.2g} mm"
                bad += bool((x != y).any())
                if depth:
                    u = np.fromfile(depth, "<f4")
                    v = np.frombuffer((surf / f"{h}.sulc").read_bytes(), ">f4", len(u), 15)
                    e = np.abs(u.astype(float) - v)
                    text += f"; depth: {int((u != v).sum())} differ, mean {e.mean():.2g}, largest {e.max():.2g} mm"
                    bad += bool((u != v).any())
                print(text, flush=True)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
