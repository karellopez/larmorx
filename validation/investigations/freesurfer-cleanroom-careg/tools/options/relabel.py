# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-RELABEL`, `-RELABEL_AVGS`: when and how the labels are taken anew."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os

sys.path.insert(0, HERE)
from trials import *

nodes, pri = gca()
P = placed()
I = tri(vol("h.mgh"), P)
base = run(F + E1)
lab = base["morph"]["lab"]


def relab(I, floor=None):
    out = np.zeros((32,) * 3, int)
    for i in np.ndindex(32, 32, 32):
        d = dict((l, mm[0]) for l, mm in nodes[i[0] // 2, i[1] // 2, i[2] // 2][0])
        best = -1e99
        b = 0
        for l, q in pri[i][0]:
            if l not in d:
                continue
            s = -((I[i] - d[l]) ** 2) / 50 + np.log(max(q, 1e-30))
            if s > best:
                best, b = s, l
        out[i] = b
    return out


if __name__ == "__main__":
    r = run("-levels 1 -N 0 -LABEL 0 -VF v.txt -RELABEL 1 -RELABEL_AVGS 256" + E1)
    L = relab(I)
    fl = r["morph"]["lab"]
    print("FS changed", (fl != lab).sum(), "MAP rule differs from FS at", (L != fl).sum(), init(r))
    flow(r)
    for av, l in ((256, 2), (64, 3), (16, 3), (0, 1)):
        r = run(f"-levels {l} -N 0 -LABEL 0 -RELABEL 1 -RELABEL_AVGS {av}" + E1)
        print(
            "avgs",
            av,
            "levels",
            l,
            init(r),
            re.findall(r"avgs=\d+.*relabel=\d", r["output"])[0:0],
            [
                re.sub(r".*avgs=(\d+).*relabel=(\d).*", r"\1:\2", x)
                for x in r["output"].splitlines()
                if x.startswith("tol")
            ],
            errs(r, 300).replace("\n", "|"),
        )
    r = run("-levels 2 -N 2 -FIXED -LABEL 1 -align-after -RELABEL 1 -RELABEL_AVGS 64" + E1)
    print(
        [
            re.sub(r".*avgs=(\d+).*relabel=(\d).*", r"\1:\2", x)
            for x in r["output"].splitlines()
            if x.startswith("tol")
        ],
        errs(r, 900).replace("\n", "|"),
    )
    print(init(r))
