# SPDX-License-Identifier: Apache-2.0
"""The soap bubble and the Voronoi diagram on volumes of long rows, FreeSurfer's compiled function (the open probe, a black box) beside the
clean room's candidate, in both of its ways of measuring a pass's change and on 1 and 3 threads: the seeded groups of the open comparison
have rows too short for the blocks of 64 and 16 voxels that the clean room works on.

    PYTHONPATH=validation/src python -P wide_rows.py <fs_filter_probe> <the candidate> <folder> [<lines> [<seed>]]
"""

from __future__ import annotations

import importlib.util
import os
import random
import re
import subprocess
import sys
from pathlib import Path


def load(name: str):  # type: ignore[no-untyped-def]
    path = Path(__file__).resolve().parents[1] / name / "compare.py"
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def lines(f, n: int, seed: int) -> list[str]:  # type: ignore[no-untyped-def]
    r, out = random.Random(seed), []
    for _ in range(n):
        e = (
            r.choice([r.randrange(60, 200), r.randrange(1, 40)]),
            r.randrange(1, 9),
            r.randrange(1, 9),
        )
        size, many = e[0] * e[1] * e[2], r.choice([0.001, 0.02, 0.3, 0.95])
        odd = [float("nan"), float("inf"), -0.0, 1e-41]
        rare = r.choice([0, 0, 0.01])
        v = [r.choice(odd) if r.random() < rare else r.uniform(-50, 200) for _ in range(size)]
        c = [float(r.random() < many) for _ in range(size)]
        if not any(c):
            c[r.randrange(size)] = 1.0
        volume, marks = f.bvol(e, v, 3), f.bvol(e, c, 0)
        if r.random() < 0.2:
            out.append(f"vor {volume} {marks} new")
        else:
            limit = r.choice([-1.0, 1.0, 5.0, 20.0, 0.1])
            out.append(f"sbb {volume} {marks} new {r.randrange(1, 14)} {f.f32(limit)}")
    return out


def main() -> int:
    f = load("freesurfer-filter-probe")
    probe, candidate, folder = (os.path.abspath(a) for a in sys.argv[1:4])
    n = int(sys.argv[4]) if len(sys.argv) > 4 else 200
    seed = int(sys.argv[5]) if len(sys.argv) > 5 else 1
    asked = lines(f, n, seed)
    os.makedirs(folder, exist_ok=True)
    (Path(folder) / "wide.txt").write_text("\n".join(asked) + "\n", encoding="latin-1")

    def answers(program: str, threads: int) -> list[bytes]:
        env = {
            "PATH": "/usr/bin:/bin",
            "LC_ALL": "C",
            "LARMORX_UPSTREAM_DEFECTS": "reproduce",
            "OMP_NUM_THREADS": str(threads),
            "LARMORX_FILTER_THREADS": str(threads),
        }
        out = subprocess.run(
            [program, "batch", "wide.txt"], cwd=folder, env=env, capture_output=True, check=True
        ).stdout
        return [re.sub(rb" x\\S*$", b"", s) for s in out.splitlines()]

    theirs, bad = answers(probe, 1), 0
    for threads in (1, 3):
        mine = answers(candidate, threads)
        wrong = [i for i, (a, b) in enumerate(zip(theirs, mine, strict=True)) if a != b]
        bad += len(wrong)
        print(
            f"{threads} threads: {len(asked) - len(wrong)} of {len(asked)} lines the same",
            *(asked[i][:40] for i in wrong[:3]),
        )
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
