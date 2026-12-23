# SPDX-License-Identifier: Apache-2.0
"""How FreeSurfer's `mri_em_register` rounds: its transforms' fifteen digits (runs whose last
alignment took no step) against the winners of the search multiplied together again in each of several
ways (README.md, "Single precision").

    python -P single_precision.py <winners.txt> ...

Each file: a run's `<head> <variant> <call>` on its first line, then `ORIGIN [x, y, z]`, `MOVED [t]` for
each round of the translation search that moved and `WINNER [[scales], [angles], [translation]]` for each
scan that found better (the candidate program of commit 8feec8f08 prints them with
LARMORX_EMREG_WINNERS=1).
"""

from __future__ import annotations

import ast
import itertools
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "freesurfer-mri-em-register-compare"))
import emreg  # noqa: E402

F = np.float32


def mul_float(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    """Each element a sum in single precision, from 0, in the order of the inner index."""
    c = np.zeros((4, 4), F)
    for i in range(4):
        c = (c + (a[:, i : i + 1] * b[i : i + 1, :]).astype(F)).astype(F)
    return c


def mul_double(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    return (a.astype(float) @ b.astype(float)).astype(F)


def move(t: list[float]) -> np.ndarray:
    m = np.eye(4, dtype=F)
    m[:3, 3] = np.array(t, float).astype(F)
    return m


def turns(angles: list[float]) -> list[np.ndarray]:
    out = []
    for k, a in enumerate(angles):
        c, s = F(np.cos(float(F(a)))), F(np.sin(float(F(a))))
        m = np.eye(4, dtype=F)
        i, j, up = [(1, 2, s), (0, 2, -s), (0, 1, s)][k]
        m[i, i], m[j, j], m[i, j], m[j, i] = c, c, up, -up
        out.append(m)
    return out


def translation(t: list[float], half: float, step: str) -> tuple[list[float], float]:
    """A round's translation from its grid made again, and that round's half range."""
    while True:
        d = 2 * half / 19
        i = [(v + half) / d for v in t]
        if all(abs(j - round(j)) < 1e-6 and -1e-6 <= j <= 19 + 1e-6 for j in i):
            break
        half /= 2
    d = float(F(d)) if step == "float step" else d
    return [-half + round(j) * d for j in i], half


def again(ops: list, mul, order: str, step: str) -> np.ndarray:
    m, half = np.eye(4, dtype=F), 200.0
    for name, x in ops:
        if name == "ORIGIN":
            o, back = move(x), move([-float(F(v)) for v in x])
        elif name == "MOVED":
            t, half = translation(x, half, step)
            m, half = mul(move(t), m), half / 2
        else:
            s, a, t = x
            scale = mul(o, mul(np.diag(np.array([*s, 1.0]).astype(F)), back))
            rx, ry, rz = turns(a)
            turn = mul(o, mul(mul(rz, mul(ry, rx)), back))
            inner = mul(mul(scale, turn), m) if order == "(S R) L" else mul(scale, mul(turn, m))
            m = mul(move(t), inner)
    return m


def main() -> int:
    runs = []
    for name in sys.argv[1:]:
        lines = Path(name).read_text().splitlines()
        head, variant, call = lines[0].split()
        ops = [(s.split(" ", 1)[0], ast.literal_eval(s.split(" ", 1)[1])) for s in lines[1:]]
        ref, _ = emreg.reference(head, call, variant)
        runs.append((ops, emreg.read_lta(ref).astype(F)))
    for mul, order, step in itertools.product(
        (mul_float, mul_double), ("(S R) L", "S (R L)"), ("float step", "double step")
    ):
        same = sum(np.array_equal(again(ops, mul, order, step), fs) for ops, fs in runs)
        print(f"{mul.__name__}, {order}, {step}: {same} of {len(runs)} to the bit")
    return 0


if __name__ == "__main__":
    sys.exit(main())
