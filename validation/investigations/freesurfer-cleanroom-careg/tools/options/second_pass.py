# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-align -secondpassrenorm`: the scales and transforms of both passes."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os

sys.path.insert(0, HERE)
from trials import *

F = "-levels 1 -N 2 -FIXED -VF v.txt "
E1 = "-T h.lta h.mgh a.gca o.m3z"
one = run(F + "-align -no-re-init " + E1)
two = run(F + "-align -no-re-init -secondpassrenorm " + E1)
A = one["o.label_intensities.txt"].decode().splitlines()
B = two["o.label_intensities.txt"].decode().splitlines()
o = two["output"]
parts = o.split("renormalizing by structure alignment....")


def fin(t):
    d = {}
    for m in re.finditer(r"^(\S+) \((\d+)\): (?:linear fit = |scaling)(.*)$", t, re.M):
        d[int(m[2])] = m[3]
    return d


f1, f2 = fin(parts[1]), fin(parts[2])
print(len(A), len(B))
print(A[0], "|", B[0])
for a, b in zip(A, B):
    l = int(b.split()[0])
    print(a, "||", b, "||", f1.get(l, "")[:34], "||", f2.get(l, "")[:34])


def dets(t):
    return re.findall(r"aligning (\S+)\ndet = ([-0-9.]+), M=\n((?: *[-0-9. ]+;\n){4})", t)


d0, d1, d2 = dets(one["output"]), dets(parts[1]), dets(parts[2])
print([a[0] + " " + a[1] + "/" + b[1] + "/" + c[1] for a, b, c in zip(d0, d1, d2)])
lt = two["o_array.lta"].decode().splitlines()
print(
    [
        round(
            float(
                np.linalg.det(
                    np.array([[float(x) for x in lt[i + 1 + k].split()] for k in range(4)])
                )
            ),
            3,
        )
        for i, l in enumerate(lt)
        if l.startswith("1 4 4")
    ]
)
print(
    "same array as one pass:", [l for l in lt[2:]] == one["o_array.lta"].decode().splitlines()[2:]
)
