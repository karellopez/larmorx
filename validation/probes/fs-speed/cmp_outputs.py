# SPDX-License-Identifier: Apache-2.0
"""The port's outputs (<call>-rep.*, <call>-fix.*) against FreeSurfer's (<call>-off.*) in a work folder
(time_calls.sh): an MGH volume's header and voxels byte for byte (the tags after them hold the command line
and its time), a NIfTI-1 volume's header but `vox_offset` (its extension holds the command line) and voxels.

    python3 cmp_outputs.py <work folder>
"""

import glob
import gzip
import os
import struct
import sys


def raw(p):
    with open(p, "rb") as fh:
        b = fh.read()
    return gzip.decompress(b) if p.endswith(("gz", ".mgz")) else b


for off in sorted(glob.glob(os.path.join(sys.argv[1], "*-off.*"))):
    base, ext = off.rsplit("-off", 1)
    a = raw(off)
    res = []
    for side in ("rep", "fix"):
        p = f"{base}-{side}{ext}"
        if not os.path.exists(p):
            res.append(f"{side}: missing")
            continue
        b = raw(p)
        if ext.startswith((".mgz", ".mgh")):
            w, h, d, nf, ty = struct.unpack(">5i", a[4:24])
            n = 284 + w * h * d * nf * {0: 1, 1: 4, 3: 4, 4: 2}[ty]
            same = a[:n] == b[:n]
        else:
            oa, ob = (int(struct.unpack("<f", x[108:112])[0]) for x in (a, b))
            same = a[:108] == b[:108] and a[112:348] == b[112:348] and a[oa:] == b[ob:]
        res.append(f"{side}: {'same' if same else 'DIFFERENT'}")
    print(os.path.basename(base), *res)
