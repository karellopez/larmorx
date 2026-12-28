# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-align`: the new linear start of the nodes: FreeSurfer's numbers (the method: the specification's §4.13)."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os

sys.path.insert(0, HERE)
from trials import *

np.set_printoptions(suppress=True, precision=5, linewidth=170)
P = placed()
r = run("-levels 1 -N 0 -LABEL 0 -VF v.txt -align" + E1)
n = run("-levels 1 -N 0 -LABEL 0 -VF v.txt -align -no-re-init" + E1)
print("no-re-init moved", np.abs(n["morph"]["pos"] - P).max())
q = r["morph"]["pos"]
print(
    "re-init moved",
    np.abs(q - P).max(),
    "orig = pos",
    np.abs(r["morph"]["orig"] - q).max(),
    "orig - affine",
    np.abs(r["morph"]["orig"] - P).max(),
    "tag",
    r["morph"]["tags"][31][12:120],
)
X = np.c_[P.reshape(-1, 3), np.ones(N)]
s, _, _, _ = np.linalg.lstsq(X, q.reshape(-1, 3), rcond=None)
M = np.r_[s.T, [[0, 0, 0, 1]]]
e = np.abs(X @ s - q.reshape(-1, 3)).max(1)
print("affine fit\n", M, "residual", np.percentile(e, [50, 90, 99, 100]), "det", np.linalg.det(M))
X = np.c_[small.label_small.grid(32, 2.0).reshape(-1, 3), np.ones(N)]
s, _, _, _ = np.linalg.lstsq(X, q.reshape(-1, 3), rcond=None)
print("from atlas voxels\n", s.T, "\ninverse\n", np.linalg.inv(np.r_[s.T, [[0, 0, 0, 1]]]))
print(
    "\n".join(
        l for l in r["output"].splitlines() if re.search("^0|det of|undoing|LIN|transforms", l)
    )
)
print(init(r), init(n))
lt = [l for l in r["o_array.lta"].decode().splitlines()]
m = []
i = 0
while i < len(lt):
    if lt[i].startswith("1 4 4"):
        m.append(np.array([[float(x) for x in lt[i + 1 + k].split()] for k in range(4)]))
        i += 5
    else:
        i += 1
print(len(m), [round(float(np.linalg.det(a)), 3) for a in m])
dets = re.findall(r"aligning (\S+)\n(?:final.*\n)?det = ([0-9.]+)", r["output"])
print(dets)
print("mean of the array\n", np.mean(m, 0))
E3 = e.reshape(32, 32, 32)
print("invalid volume?", [k for k in r])
print("nodes off the affine", (E3 > 1e-3).sum())
