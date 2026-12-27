# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""An MGH volume read and written with numpy alone."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, gzip, struct, numpy as np


def rd(p):
    b = open(p, "rb").read()
    b = gzip.decompress(b) if b[:2] == b"\x1f\x8b" else b
    w, h, d, f, t = struct.unpack(">5i", b[4:24])
    n = w * h * d * f
    k = {0: ">u1", 1: ">i4", 3: ">f4", 4: ">i2"}[t]
    return (
        np.frombuffer(b, k, n, 284).reshape(f, d, h, w).transpose(3, 2, 1, 0)[..., 0]
        if f == 1
        else np.frombuffer(b, k, n, 284).reshape(f, d, h, w).transpose(3, 2, 1, 0)
    )


if __name__ == "__main__":
    for p in sys.argv[1:]:
        v = rd(p)
        u, c = np.unique(v, return_counts=True)
        print(
            p.split("/")[-1], v.dtype, v.shape, dict(zip(u[:12].tolist(), c[:12].tolist())), len(u)
        )
