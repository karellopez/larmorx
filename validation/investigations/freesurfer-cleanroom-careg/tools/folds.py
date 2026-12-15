# SPDX-License-Identifier: Apache-2.0
"""How much FreeSurfer's runs of one head (the recorded run and the band's perturbed runs p1, p2, p3) and candidate
logs and morphs fold and flatten the node lattice (relay 30): per log, the unfoldings (`iter 0, gcam->neg = <n>`
lines), the negative nodes they start from (their sum, and how many start with 1, 2, ... 10 or more), the rounds
printed; per morph, the first parallelepipeds' volumes against their median, counted below 0.02 to 0.3 and above 3
and 5 (nearly flat and strongly grown cells).

    python -P folds.py --head ds000228-sub-pixar008 [--logs <log>[,<log>...]] [--morphs <m3z>[,<m3z>...]]

It reads only the open tool's files (compare.py's readers) and the recorded outputs.
"""

import argparse
import collections
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare


def unfoldings(lines: list[str]) -> str:
    starts = [int(s.split("=")[1]) for s in lines if s.startswith("iter 0, gcam->neg =")]
    rounds = [int(s.split()[1]) for s in lines if s.startswith("after ") and "nbhd size" in s]
    hist = collections.Counter(min(n, 10) for n in starts)
    return (f"unfoldings {len(starts)} negatives {sum(starts)} rounds {sum(rounds)} starting with "
            + " ".join(f"{k}{'+' if k == 10 else ''}:{v}" for k, v in sorted(hist.items())))  # fmt: skip


def flat_cells(path: Path) -> str:
    p = compare.read_m3z(path)["pos"]
    c = p[:-1, :-1, :-1]
    a1 = np.einsum(
        "...i,...i", np.cross(p[:-1, 1:, :-1] - c, p[:-1, :-1, 1:] - c), p[1:, :-1, :-1] - c
    )
    med = float(np.median(a1))
    r = a1 / med
    low = " ".join(f"<{t}:{int((r < t).sum())}" for t in (0.02, 0.05, 0.1, 0.2, 0.3))
    return f"median volume {med:.3f} {low} >3:{int((r > 3).sum())} >5:{int((r > 5).sum())}"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--head", required=True)
    ap.add_argument("--logs", default="")
    ap.add_argument("--morphs", default="")
    a = ap.parse_args()
    logs = {"recorded": compare.recorded_log(a.head)}
    morphs = {}
    rec = sorted((compare.ws() / "oracles/freesurfer-8.2.0/runs").glob(
        f"{a.head}-classic-1thread/subjects/*/mri/transforms/talairach.m3z"))  # fmt: skip
    if rec:
        morphs["recorded"] = rec[0]
    for v in ("p1", "p2", "p3"):
        f = compare.work(a.head, v) / "register.log"
        if f.is_file():
            logs[v] = f.read_text(errors="replace").splitlines()
        m = sorted(compare.work(a.head, v).rglob("talairach.m3z"))
        if m:
            morphs[v] = m[0]
    for p in filter(None, a.logs.split(",")):
        logs[Path(p).stem] = Path(p).read_text(errors="replace").splitlines()
    for p in filter(None, a.morphs.split(",")):
        morphs[Path(p).stem] = Path(p)
    for k, v in logs.items():
        print(f"{k:24s} {unfoldings(v)}")
    for k, f in morphs.items():
        print(f"{k:24s} {flat_cells(f)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
