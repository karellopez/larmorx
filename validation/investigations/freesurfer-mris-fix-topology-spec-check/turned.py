# SPDX-License-Identifier: Apache-2.0
"""Which corner of a new face stands first (``specs/mris_fix_topology.md`` §4b.10), from the text alone, beside the faces a printing copy of
FreeSurfer's program told (``README.md``): ``turned.py <its standard error>``.
"""

import re
import sys

import numpy as np

f = np.float32


def unit(v, dbl=False):
    s = f(f(v[0] * v[0]) + f(v[1] * v[1])) + f(v[2] * v[2])
    d = f(np.sqrt(f(s)))
    return [f(x / d) for x in v] if d > 0 else v


def norm(p, q, r):  # before, after, corner
    a = unit([f(r[k] - p[k]) for k in range(3)])
    b = unit([f(q[k] - r[k]) for k in range(3)])
    return [
        f(f(-f(b[1] * a[2])) + f(a[1] * b[2])),
        f(f(b[0] * a[2]) - f(a[0] * b[2])),
        f(f(-f(b[0] * a[1])) + f(a[0] * b[1])),
    ]


L = open(sys.argv[1], errors="replace").read().split("TURNED ")[1:]  # noqa: SIM115
ok = 0
for t in L:
    m = re.match(r"(\d+) (\d+) (\d+) -> (\d+) (\d+) (\d+)", t)
    w = list(map(int, m.groups()))
    P = [re.findall(r"-?0x[0-9a-f.]+p[+-]\d+", x) for x in t.split("\n")[1:4]]
    X = {w[i]: [f(float.fromhex(z)) for z in P[i][:3]] for i in range(3)}
    C = {w[i]: [f(float.fromhex(z)) for z in P[i][3:]] for i in range(3)}
    v = w[:3]
    c = [f(f(C[v[0]][k] + f(f(C[v[1]][k] + C[v[2]][k]) / f(2))) / f(2)) for k in range(3)]
    for n in range(3):
        b, a = (n - 1) % 3, (n + 1) % 3
        N = norm(X[v[b]], X[v[a]], X[v[n]])
        dot = f(f(f(N[0] * c[0]) + f(N[1] * c[1])) + f(N[2] * c[2]))
        if dot < 0:
            v[b], v[a] = v[a], v[b]
    ok += v == w[3:]
    if v != w[3:]:
        print("other", w, v)
print("as FreeSurfer", ok, "of", len(L))
