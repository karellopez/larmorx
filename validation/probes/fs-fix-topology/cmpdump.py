# SPDX-License-Identifier: Apache-2.0
"""Compares two state dumps of fsfixtopo / fs_fixtopo_state (the format in fsfixtopo.cpp): SAME,
or the first difference by section, record and field. CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS.

    python -P cmpdump.py <fs dump> <port dump>
"""

import struct
import sys

VFIELDS = [
    "x",
    "y",
    "z",
    "origx",
    "origy",
    "origz",
    "cx",
    "cy",
    "cz",
    "tx",
    "ty",
    "tz",
    "nx",
    "ny",
    "nz",
    "val",
    "val2",
    "val2bak",
    "curv",
    "area",
    "origarea",
    "marked",
    "ripflag",
]


CFIELDS = [
    "x",
    "y",
    "z",
    "origx",
    "origy",
    "origz",
    "cx",
    "cy",
    "cz",
    "tx",
    "ty",
    "tz",
    "nx",
    "ny",
    "nz",
    "val",
    "val2",
    "val2bak",
    "curv",
    "k1",
    "k2",
]


def parse(path):
    with open(path, "rb") as fh:
        b = fh.read()
    assert b[:8] == b"FIXTOPO3", path
    p = 8
    out = []

    def i32():
        nonlocal p
        v = struct.unpack_from("<i", b, p)[0]
        p += 4
        return v

    def w():
        nonlocal p
        v = b[p : p + 4]
        p += 4
        return v.hex()

    nv, nf, nd = i32(), i32(), i32()
    out.append(("head", (nv, nf, nd)))
    for v in range(nv):
        for f in VFIELDS:
            out.append((f"vertex {v} {f}", w()))
    for d in range(nd):
        out.append((f"defect {d} number", i32()))
        n = i32()
        out.append((f"defect {d} nvertices", n))
        out.append((f"defect {d} vertices", tuple(i32() for _ in range(n))))
        out.append((f"defect {d} status", tuple(i32() for _ in range(n))))
        n = i32()
        out.append((f"defect {d} border", tuple(i32() for _ in range(n))))
        n = i32()
        out.append((f"defect {d} chull", tuple(i32() for _ in range(n))))
        for f in ["area", "cx", "cy", "cz", "nx", "ny", "nz"]:
            out.append((f"defect {d} {f}", w()))
    nfl = i32()
    for fno in range(nfl):
        n = i32()
        out.append((f"fdl {fno}", tuple(i32() for _ in range(n))))
    for h in ("h_k1", "h_k2", "h_dot"):
        n = i32()
        out.append((f"{h} head", (n, w(), w(), w())))
        out.append((f"{h} bins", tuple(w() for _ in range(n))))
        out.append((f"{h} counts", tuple(w() for _ in range(n))))
    out.append(("k1k2", tuple(w() for _ in range(10000))))
    # part 2: the corrected surface's first form, the maps, the joint histogram, the initial
    # statistics, the per-defect distributions, the uncorrected surface after them
    cnv, cnf = i32(), i32()
    out.append(("corrected head", (cnv, cnf)))
    for v in range(cnv):
        for f in CFIELDS:
            out.append((f"corrected vertex {v} {f}", w()))
        ripflag, num, vnum, vtotal, nsmax, nscur = (i32() for _ in range(6))
        out.append((f"corrected vertex {v} counts", (ripflag, num, vnum, vtotal, nsmax, nscur)))
        out.append((f"corrected vertex {v} f", tuple(i32() for _ in range(num))))
        out.append((f"corrected vertex {v} n", tuple(i32() for _ in range(num))))
        out.append((f"corrected vertex {v} v", tuple(i32() for _ in range(vnum))))
    for fno in range(cnf):
        out.append((f"corrected face {fno}", (i32(), i32(), i32())))
    out.append(("vertex_trans", tuple(i32() for _ in range(nv))))
    out.append(("face_trans", tuple(i32() for _ in range(nf))))
    out.append(("gray_white", tuple(w() for _ in range(65536))))
    out.append(("tp0 counts", (i32(), i32())))
    for f in ["face_ll", "vertex_ll", "curv_ll", "qcurv_ll", "fll", "vll", "cll", "qcll"]:
        out.append((f"tp0 {f}", w()))
    for d in range(nd):
        for h in ("white", "gray", "border", "grad"):
            n = i32()
            out.append((f"defect {d} h_{h} head", (n, w(), w(), w())))
            out.append((f"defect {d} h_{h} bins", tuple(w() for _ in range(n))))
            out.append((f"defect {d} h_{h} counts", tuple(w() for _ in range(n))))
    # part 3a: per defect its statistics and edge table
    for d in range(nd):
        for f in ["white_mean", "gray_mean", "white_mean_ll", "gray_mean_ll", "k1_mean", "k2_mean"]:
            out.append((f"defect {d} {f}", w()))
        ne, npairs, ndisc = i32(), i32(), i32()
        out.append((f"defect {d} edge counts", (ne, npairs, ndisc)))
        out.append((f"defect {d} edges", tuple((i32(), i32(), w(), i32()) for _ in range(ne))))
        nes = i32()
        out.append((f"defect {d} es", tuple((i32(), i32(), i32(), i32()) for _ in range(nes))))
    for v in range(nv):
        for f in ["x", "y", "z", "nx", "ny", "nz", "k1", "k2", "area", "val", "val2", "val2bak"]:
            out.append((f"after vertex {v} {f}", w()))
        out.append((f"after vertex {v} marked", i32()))
    assert p == len(b), (path, p, len(b))
    return out


a, b = parse(sys.argv[1]), parse(sys.argv[2])
if len(a) != len(b):
    print(f"DIFF record counts {len(a)} {len(b)}; heads {a[0]} {b[0]}")
    sys.exit(1)
ndiff = 0
for (ka, va), (kb, vb) in zip(a, b, strict=True):
    if ka != kb or va != vb:
        if ndiff < 5:
            print(f"DIFF {ka}: {str(va)[:200]} | {str(vb)[:200]}")
        ndiff += 1
if ndiff:
    print(f"DIFF {ndiff} records")
    sys.exit(1)
print(f"SAME {len(a)} records")
