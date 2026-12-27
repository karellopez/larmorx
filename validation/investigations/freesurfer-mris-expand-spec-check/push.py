# SPDX-License-Identifier: Apache-2.0
"""`mris_expand -norm`'s push off the surface itself (specs/mris_expand.md §4, specs/freesurfer-surfio.md §136.6a and §158.9), worked out
from the text and compared with every push a copy of FreeSurfer's program prints: ``push.py <table>``.

A line of the table: the step, the vertex, h/2, a, d, the face and its corners (4), p (3), n (3), U0 U1 U2 (9), the matrix by rows (9), its
inverse by rows (9), p - U0 (3), t, the hit (3), f, g before (3), g after (3); numbers in C's hexadecimal form. The inverse itself is taken
from the table (specs/freesurfer-maths.md §17.5's function has its own checks)."""

import math
import sys
from collections import Counter
from pathlib import Path

import numpy as np

F = np.float32
WEIGHT = float(F(0.2))


def length(w: np.ndarray) -> float:
    return math.sqrt((w[0] * w[0] + w[1] * w[1]) + w[2] * w[2])


def norm32(o: np.ndarray) -> float:
    return float(np.sqrt(F(F(o[0] * o[0] + o[1] * o[1]) + o[2] * o[2])))


def force(d: float) -> float:
    return min(3.0, WEIGHT * math.exp(1.0 / (20 * (1 - (0.1 - d) / 0.1))))


def main() -> None:
    same: Counter[str] = Counter()
    rows = [
        line.split()
        for line in Path(sys.argv[1]).read_text(encoding="utf-8").splitlines()
        if line[0] != "#"
    ]
    for r in rows:
        x = np.array([float.fromhex(v) for v in r[9:]])
        d, p, n, u, m, inv, way, t, hit, f, before, after = (
            float.fromhex(r[4]), x[:3], x[3:6], x[6:15].reshape(3, 3), x[15:24].reshape(3, 3), x[24:33].reshape(3, 3).astype(F),
            x[33:36], x[36], x[37:40], x[40], x[41:44], x[44:47].astype(F),
        )  # fmt: skip
        b1 = u[1] - u[0]
        b2 = np.cross(b1, np.cross(b1, u[2] - u[0]))
        b1, b2 = b1 / length(b1), b2 / length(b2)
        q = (p - u[0]).astype(F)
        t1 = F(F(inv[2, 0] * q[0] + inv[2, 1] * q[1]) + inv[2, 2] * q[2])
        d1 = norm32((p + float(t1) * n - p).astype(F))
        same["matrix"] += np.array_equal(np.c_[b1, b2, -n].astype(F), m.astype(F))
        same["p - U0"] += np.array_equal(q, way.astype(F))
        same["t"] += t1 == F(t)
        same["hit"] += np.array_equal(p + float(t1) * n, hit)
        same["d"] += d1 == d
        same["f"] += force(d1) == f
        same["g"] += np.array_equal((before - force(d1) * n).astype(F), after)
        other = norm32((np.linalg.solve(np.c_[b1, b2, -n], p - u[0])[2] * n).astype(F))
        same["(d with the plane in double)"] += other == d
    print(
        f"{len(rows)} pushes; the same to the last bit:",
        ", ".join(f"{k} {v}" for k, v in same.items()),
    )


if __name__ == "__main__":
    main()
