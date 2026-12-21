# SPDX-License-Identifier: Apache-2.0
"""Compare two FIXTOPO7 dumps (fsfixtopo search, fs_fixtopo_state with FIXTOPO_SEARCH=1).

Prints ``SAME <n> words`` or the first differences: the defect (or the final surface), the
field and both values. Closed to FreeSurfer clean-room implementers (it names the probe's
records of FreeSurfer's functions).
"""

import struct
import sys
from pathlib import Path


class Reader:
    def __init__(self, data: bytes) -> None:
        self.d = data
        self.p = 8

    def i(self) -> int:
        v = struct.unpack_from("<i", self.d, self.p)[0]
        self.p += 4
        return v

    def f(self) -> float:
        v = struct.unpack_from("<f", self.d, self.p)[0]
        self.p += 4
        return v

    def fbits(self) -> int:
        v = struct.unpack_from("<I", self.d, self.p)[0]
        self.p += 4
        return v


def parse(data: bytes) -> list:
    """The dump as a list of (place, field, value) records."""
    if data[:8] != b"FIXTOPO7":
        raise SystemExit("not a FIXTOPO7 dump")
    r = Reader(data)
    out = []
    nd = r.i()
    out.append(("head", "ndefects", nd))
    for _ in range(nd):
        tag = r.i()
        i = tag & 0xFFFF
        place = f"defect {i}"
        out.append((place, "tag", tag))
        out.append((place, "defect_number", r.i()))
        out.append((place, "fitness", r.fbits()))
        out.append((place, "intersect", r.i()))
        nv = r.i()
        out.append((place, "nvertices", nv))
        out.append((place, "status", tuple(r.i() for _ in range(nv))))
        out.append((place, "euler (x, v, e, f)", tuple(r.i() for _ in range(4))))
        nf = out[-1][2][3]
        out.append((place, "corrected nvertices", r.i()))
        nf0 = r.i()
        out.append((place, "faces before", nf0))
        for f in range(nf0, nf):
            out.append((place, f"new face {f}", (r.i(), r.i(), r.i())))
        for k in range(nv):
            vno = r.i()
            out.append((place, f"defect vertex {k}", vno))
            if vno < 0:
                continue
            rec = (r.i(), r.i(), r.i(), tuple(r.fbits() for _ in range(6)))
            out.append((place, f"vertex {vno} (rip, marked, vnum, orig xyz, xyz)", rec))
        out.append((place, "ncross nmut nkilled", (r.i(), r.i(), r.i())))
    out.append(("final", "tag", r.i()))
    nv = r.i()
    nf = r.i()
    out.append(("final", "nvertices nfaces", (nv, nf)))
    for vno in range(nv):
        rip, marked, vnum = r.i(), r.i(), r.i()
        v = tuple(r.i() for _ in range(vnum))
        num = r.i()
        f = tuple(r.i() for _ in range(num))
        xyz = tuple(r.fbits() for _ in range(6))
        out.append(("final", f"vertex {vno}", (rip, marked, vnum, v, num, f, xyz)))
    for fno in range(nf):
        out.append(("final", f"face {fno}", (r.i(), r.i(), r.i())))
    return out


def main() -> None:
    a = Path(sys.argv[1]).read_bytes()
    b = Path(sys.argv[2]).read_bytes()
    if a == b:
        print(f"SAME {(len(a) - 8) // 4} words")
        return
    ra, rb = parse(a), parse(b)
    shown = 0
    for x, y in zip(ra, rb, strict=False):
        if x != y:
            print(f"DIFF {x[0]}: {x[1]}: {str(x[2])[:200]} | {str(y[2])[:200]}")
            shown += 1
            if shown >= 6:
                break
            if x[1] in ("nvertices", "euler (x, v, e, f)", "faces before", "nvertices nfaces"):
                break
    if not shown:
        print(f"DIFF lengths {len(ra)} | {len(rb)} records")


if __name__ == "__main__":
    main()
