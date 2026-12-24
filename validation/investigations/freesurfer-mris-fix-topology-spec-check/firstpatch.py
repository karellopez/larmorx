# SPDX-License-Identifier: Apache-2.0
"""Each defect's first patch by ``patch.cpp`` (README.md) beside the first ``X=`` and ``fll=`` lines of the same defect in a run with
``-verbose_low`` (../freesurfer-mris-fix-topology-compare/topology.py's runs). CLOSED to the clean room."""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-fix-topology-compare"))

import topology as tp  # noqa: E402  (its folder)

sp, HEADS = tp.sp, tp.HEADS


def said(log: Path) -> list[list[float]]:
    """Per defect the first patch's inner vertices, edges, faces, dropped vertices and five terms."""
    out: list[list[float]] = []
    for line in log.read_text(errors="replace").split("\n"):
        if line.startswith("CORRECTING DEFECT"):
            out.append([])
        elif out and not out[-1] and (m := re.match(r"X=-?\d+ \(v=(\d+),e=(\d+),f=(\d+)\): (\d+) vertices", line)):  # fmt: skip
            out[-1] = [int(x) for x in m.groups()]
        elif out and len(out[-1]) == 4 and line.startswith("fll="):
            out[-1] += [float(v) for v in re.findall(r"ll=(-?[\d.]+|-?nan)", line)]
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("--program", required=True)
    ap.add_argument("--heads", default=",".join(HEADS))
    ap.add_argument("--variant", default="r")
    ap.add_argument("--who", default="replica")
    ap.add_argument("--most", default="2500", help="defects of more vertices are left out")
    ap.add_argument("--show", action="store_true")
    a = ap.parse_args()
    total = {"defects": 0, "left out": 0, "counts": 0, "terms": 0}
    worst = [0.0] * 5
    for head in a.heads.split(","):
        for h in sp.HEMIS:
            home = tp.folder(head, h, a.variant, a.who)
            if not (home / "DONE").is_file():
                continue
            given = sp.recorded(head)
            raw = home.parent / "brain.raw"
            got = subprocess.run([a.program, given / "surf" / f"{h}.qsphere.nofix", given / "surf" / f"{h}.orig.nofix", raw, home / HEADS[head] / "surf" / f"{h}.orig.premesh", a.most], check=True, capture_output=True, text=True).stdout  # fmt: skip
            want = said(home / "run.log")
            n = dict.fromkeys(total, 0)
            for line in got.splitlines():
                w = line.split()
                n["defects"] += 1
                if len(w) == 2:
                    n["left out"] += 1
                    continue
                ours, theirs = [int(x) for x in w[1:5]] + [float(x) for x in w[5:]], want[int(w[0])]
                far = [abs(x - y) for x, y in zip(ours[4:], theirs[4:], strict=True)]
                same = ours[:4] == theirs[:4]
                n["counts"] += same
                good = same and max(far) < 1.5e-4
                n["terms"] += good
                if same:
                    worst = [max(x, y) for x, y in zip(worst, far, strict=True)]
                if a.show and not good:
                    print(f"  defect {w[0]}: {ours}\n      said: {theirs}")
            print(f"{head} {h}: " + ", ".join(f"{v} {k}" for k, v in n.items()), flush=True)
            total = {k: total[k] + n[k] for k in total}
    print("all: " + ", ".join(f"{v} {k}" for k, v in total.items()) + "; the largest differences of the terms where the counts agree: " + ", ".join(f"{x:.4f}" for x in worst))  # fmt: skip
    return 0


if __name__ == "__main__":
    sys.exit(main())
