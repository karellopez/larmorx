# SPDX-License-Identifier: Apache-2.0
"""The step search's parabola (spec §4.7: `r = alpha dt^2 + 2 beta dt + gamma` by least squares through five pairs,
its vertex `-beta / alpha`) under several single-precision formulations (relay 36): when the vertex lies outside the
five pairs' range the normal equations are ill-conditioned in single precision, and the rounding decides where the
vertex falls. The default pairs are a step of ds004173-sub-603309's registration 4 (the candidate's step-search
trace, `LARMORX_CAREG_TRACE_SEARCH=1`, nine printed digits); give others as `dt:rms,...`.

    python -P parabola.py [--pairs 1.28:0.828147312,1.024:0.829162851,...]

The closed-form 3 x 3 inverse here is the adjugate over the determinant in single precision (VNL's order of
operations is the crate's, `larmorx_core::vnl_fixed`): the values show the spread of the vertex, not the crate's bits.
FreeSurfer's formulation (the spec's §4.7 since its relay 38) is the one with the rows from the double products and
`inv (X'y)`; the open tool `freesurfer-mri-ca-register-compare/parabola.py` gives its exact bits.
"""

import argparse

import numpy as np

f = np.float32
PAIRS = "1.28:0.828147312,1.024:0.829162851,0.768:0.830350051,1.536:0.827309756,1.792:0.826649012"


def inv3(m: np.ndarray) -> np.ndarray:
    m = np.asarray(m, dtype=f)
    a, b, c = m[0]
    d, e, g = m[1]
    h, i, k = m[2]
    det = f(a * f(e * k - g * i) - b * f(d * k - g * h) + c * f(d * i - e * h))
    adj = np.array([[e * k - g * i, c * i - b * k, b * g - c * e], [g * h - d * k, a * k - c * h, c * d - a * g],
                    [d * i - e * h, b * h - a * i, a * e - b * d]], dtype=f)  # fmt: skip
    return adj / det


def normal(rows: np.ndarray, y: np.ndarray, acc=f) -> tuple[np.ndarray, np.ndarray]:
    m = np.zeros((3, 3), dtype=acc)
    v = np.zeros(3, dtype=acc)
    for row, yk in zip(rows, y, strict=True):
        for i in range(3):
            for j in range(3):
                m[i, j] = acc(m[i, j] + acc(row[i]) * acc(row[j]))
            v[i] = acc(v[i] + acc(row[i]) * acc(yk))
    return m, v


def vertex_normal(rows: np.ndarray, y: np.ndarray, acc=f) -> float:
    m, v = normal(rows, y, acc)
    s = inv3(m.astype(f)) @ v.astype(f)
    return float(-s[1] / s[0])


def vertex_pinv(rows: np.ndarray, y: np.ndarray) -> float:
    m, _ = normal(rows, y)
    iv = inv3(m)
    sol = np.zeros(3, dtype=f)
    for i in range(3):
        s = f(0)
        for row, yk in zip(rows, y, strict=True):
            pik = f(f(f(iv[i, 0] * row[0]) + f(iv[i, 1] * row[1])) + f(iv[i, 2] * row[2]))
            s = f(s + f(pik * yk))
        sol[i] = s
    return float(-sol[1] / sol[0])


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--pairs", default=PAIRS)
    a = ap.parse_args()
    pairs = [(float(t), float(r)) for t, r in (x.split(":") for x in a.pairs.split(","))]
    y = np.array([r for _, r in pairs], dtype=f)
    rows_f = np.array(
        [[f(t) * f(t), f(2) * f(t), 1] for t, _ in pairs], dtype=f
    )  # dt rounded first
    rows_d = np.array([[t * t, 2 * t, 1] for t, _ in pairs], dtype=f)  # the double products rounded
    exact = np.linalg.lstsq(np.array([[t * t, 2 * t, 1] for t, _ in pairs]), np.array([r for _, r in pairs]),
                            rcond=None)[0]  # fmt: skip
    print(f"exact (double least squares): {-exact[1] / exact[0]:.6f}")
    print(
        f"normal equations, rows from f32 dt, inv (X'y):           {vertex_normal(rows_f, y):.6f}"
    )
    print(
        f"normal equations, rows from the double products, inv (X'y): {vertex_normal(rows_d, y):.6f}"
    )
    print(f"pseudo-inverse (inv X') y, rows from f32 dt:             {vertex_pinv(rows_f, y):.6f}")
    print(
        f"pseudo-inverse (inv X') y, rows from the double products:   {vertex_pinv(rows_d, y):.6f}"
    )
    rows_64 = np.array([[t * t, 2 * t, 1] for t, _ in pairs])
    print(
        f"sums in double, the inverse in f32:                      {vertex_normal(rows_64, y, np.float64):.6f}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
