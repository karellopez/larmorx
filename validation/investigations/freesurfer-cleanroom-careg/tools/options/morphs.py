# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""A morph's file made and changed: the starts of the trials beside it."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os, pathlib, numpy as np, gzip, struct

sys.path[:0] = [HERE, HERE + "/../.."]
S = pathlib.Path(os.environ.get("WORK", "/tmp"))
import volumes, small

rd = volumes.rd


def mo(p):
    b = open(p, "rb").read()
    b = gzip.decompress(b) if b[:2] == b"\x1f\x8b" else b
    m = small.morph(b)
    n = m["n"]
    m["pos"] = m["pos"].reshape(*n, 3)
    m["orig"] = m["orig"].reshape(*n, 3)
    r = m["rest"]
    i = 0
    m["tags"] = {}
    while i + 4 <= len(r):
        (t,) = struct.unpack(">i", r[i : i + 4])
        i += 4
        if t == 10:
            s = 2 * 588
        elif t == 11:
            s = 4
        elif t == 12:
            s = 4 * n[0] * n[1] * n[2]
        elif t == 31:
            s = 12 + struct.unpack(">q", r[i + 4 : i + 12])[0]
        else:
            break
        m["tags"][t] = r[i : i + s]
        i += s
    if 12 in m["tags"]:
        m["lab"] = np.frombuffer(m["tags"][12], ">i4").reshape(n)
    return m


def border(n=32):
    b = np.zeros((n, n, n), bool)
    b[0] = b[-1] = b[:, 0] = b[:, -1] = b[:, :, 0] = b[:, :, -1] = True
    return b


def areas(p, f=np.float32):
    p = p.astype(f)
    n = p.shape[:3]
    a1 = np.full(n, np.nan)
    a2 = np.full(n, np.nan)
    vx = p[1:, :-1, :-1] - p[:-1, :-1, :-1]
    vy = p[:-1, 1:, :-1] - p[:-1, :-1, :-1]
    vz = p[:-1, :-1, 1:] - p[:-1, :-1, :-1]
    a1[:-1, :-1, :-1] = (vx * np.cross(vy, vz)).sum(-1)
    vx = p[1:, 1:, 1:] - p[:-1, 1:, 1:]
    vy = p[1:, 1:, 1:] - p[1:, :-1, 1:]
    vz = p[1:, 1:, 1:] - p[1:, 1:, :-1]
    a2[1:, 1:, 1:] = (vx * np.cross(vy, vz)).sum(-1)
    return a1, a2
