# SPDX-License-Identifier: Apache-2.0
"""Surfaces in the text formats, STL and movie.byu as other programs may write them (``specs/freesurfer-surfio.md`` §54, §62,
§63, §66, §67, §70, §71, §89): the open plan reads back what FreeSurfer wrote; these files have comments, other layouts, vertices
taken out, numbers missing or too many. The loop, the probe and the encodings are ``../freesurfer-surfio-probe/compare.py``'s:

    python -P forms.py compare --probe P --candidate C --scratch DIR [--mode reproduce|fix] [--seed N]
"""

from __future__ import annotations

import importlib.util
import random
import struct
import sys
from pathlib import Path

_spec = importlib.util.spec_from_file_location(
    "fs_surfio_loop", Path(__file__).resolve().parents[1] / "freesurfer-surfio-probe" / "compare.py"
)
assert _spec is not None and _spec.loader is not None
loop = importlib.util.module_from_spec(_spec)
sys.modules["fs_surfio_loop"] = loop
_spec.loader.exec_module(loop)
Batch, SIDE, WHEN, files, xs, tri, tail = (
    loop.Batch, loop.SIDE, loop.WHEN, loop.files, loop.xs, loop.tri, loop.tail)  # fmt: skip


def spoil(r: random.Random, t: str) -> str:
    """A text with a word gone, changed, doubled, or cut."""
    w = t.split(" ")
    k = r.randrange(len(w))
    q = r.randrange(5)
    if q == 0:
        del w[k]
    elif q == 1:
        w[k] = r.choice(["x", "-1", "1e3", "nan", "", "999999", "0x10"])
    elif q == 2:
        w.insert(k, w[k])
    else:
        return t[: r.randrange(len(t))]
    return " ".join(w)


class Gen(loop.Gen):
    def ascii(self, r: random.Random, m: loop.Mesh, rip: bool) -> str:
        flag = lambda: r.choice([0, 0, 0, 1, 256, 255]) if rip else 0  # noqa: E731
        head = r.choice(["#!ascii version of lh.x\n", "", "\n# a comment\n"])
        return (head + f"{len(m[0])} {len(m[1])}\n" + "".join(f"{x:.6f}  {y:.6f}  {z:.6f}  {flag()}\n" for x, y, z in m[0])
                + "".join(f"{a} {b} {c} {flag()}\n" for a, b, c in m[1]))  # fmt: skip

    def vtk(self, r: random.Random, m: loop.Mesh) -> str:
        n, f = len(m[0]), len(m[1])
        up = r.random() < 0.7
        t = r.choice(["# vtk DataFile Version 1.0\n", "# vtk DataFile Version 3.0\n\n"]) + ("vtk output\nASCII\nDATASET POLYDATA\n" if up else "VTK OUTPUT\nascii\ndataset polydata\n")  # fmt: skip
        t += f"{'POINTS' if up else 'points'} {n} float\n" + "".join(f"{x:.5f} {y:.5f} {z:.5f}{r.choice([' ', chr(10)])}" for x, y, z in m[0])  # fmt: skip
        t += f"\n{'POLYGONS' if up else 'polygons'} {f} {4 * f}\n" + "".join(f"3 {a} {b} {c}\n" for a, b, c in m[1])  # fmt: skip
        if r.random() < 0.6:
            names = r.sample(["curv", "CURVx", "thickness", "area"], r.choice([1, 1, 2]))
            t += f"POINT_DATA {n if r.random() < 0.9 else n + 1}\nFIELD FieldData {len(names)}\n"
            for name in names:
                t += f"{name} 1 {n} double\n" + "".join(f"{r.uniform(-3, 3):.4f}\n" for _ in range(n))  # fmt: skip
        return t

    def geo(self, r: random.Random, m: loop.Mesh) -> str:
        n, f = len(m[0]), len(m[1])
        e = r.choice([3 * f] * 6 + [4 * f, 3 * f + 1, 0])
        t = f"    1 {n} {f} {e}\n    1 {f}\n"
        for i, p in enumerate(m[0]):
            t += " ".join(f"{x:12.5e}" for x in p) + ("\n" if i % 2 or i == n - 1 else " ")
        return t + "".join(f"{a + 1} {b + 1} -{c + 1}\n" for a, b, c in m[1])

    def ico(self, r: random.Random, m: loop.Mesh) -> str:
        n, f = len(m[0]), len(m[1])
        numbered, own = r.random() < 0.7, r.random() < 0.7
        t = f"{n:8d}\n"
        for i, (x, y, z) in enumerate(m[0]):
            t += (f"{i + 1:8d} {x:8.4f} {y:8.4f} {z:8.4f}\n" if numbered else f"{x:.4f} {y:.4f} {z:.4f} 0 0 1\n")  # fmt: skip
        t += f"{f:8d}\n"
        for i, (a, b, c) in enumerate(m[1]):
            t += (f"{i + 1} " if own else "") + f"{a + 1} {b + 1} {c + 1}\n"
        return t

    def stl(self, r: random.Random, m: loop.Mesh) -> str:
        t = "solid x\n"
        for q in m[1]:
            t += "  facet normal 0 0 1\n    outer loop\n"
            t += "".join("      vertex " + " ".join(f"{x:.4f}" for x in m[0][v]) + "\n" for v in q)
            t += "    endloop\n  endfacet\n"
        return t + "endsolid x\n"

    def stlb(self, r: random.Random, m: loop.Mesh) -> bytes:
        b = b"a binary file".ljust(80, b"\0") + struct.pack("<I", len(m[1]))
        for q in m[1]:
            b += struct.pack("<12f", 0, 0, 1, *(x for v in q for x in m[0][v])) + b"\0\0"
        return b

    def sforms(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-sforms")
        L = []
        for k in range(420):
            m = self.mesh(r)
            if len(m[0]) > 40 and r.random() < 0.7:
                m = self.mesh(r)
            e = ["asc", "asc", "vtk", "geo", "ico", "tri", "stl", "stl"][k % 8]
            data: str | bytes
            if e == "asc":
                data = self.ascii(r, m, r.random() < 0.4)
            elif e in ("ico", "tri"):
                data = self.ico(r, m)
            elif e == "stl" and r.random() < 0.5:
                data = self.stlb(r, m)
                if r.random() < 0.1:
                    data = data[:-7]
            else:
                data = getattr(self, e)(r, m)
            if isinstance(data, str) and r.random() < 0.3:
                data = spoil(r, data)
            n = f"{r.choice(['surf/lh.x', 'rh.y', 'z', 'surf/both.w'])}.{e}"
            b = data if isinstance(data, bytes) else data.encode()
            out = f"surf/lh.o{r.choice(['', '.gii', '.asc', '.vtk', '.stl', '.geo', '.tri'])}"
            given = files(("surf/", b""), (n, b))
            q = r.random()
            if q < 0.45:
                L.append(f"{SIDE}srd {given} {xs(n)} 1")
            elif q < 0.65:
                L.append(f"{SIDE}{WHEN}srr {given} {xs(n)} 1 {xs(out)}")
            else:
                L.append(f"{SIDE}{WHEN}+env=USER=me srw {given} {xs(n)} 1 {xs(out)}")
        for k in range(80):
            # a triangle file written in every other format: the numbers' digits, the faces' normals, the metadata
            m = self.mesh(r)
            n = r.choice(["surf/lh.white", "surf/rh.pial", "x"])
            e = ["gii", "stl", "asc", "vtk", "geo", "tri", "ico", "gii"][k % 8]
            b = tri(m, tail(r, r.choice([0, 1]), 1, ("a b",)))
            L.append(
                f"{SIDE}{WHEN}srw {files((n, b))} {xs(n)} {r.choice([0, 1])} {xs('lh.o.' + e)}"
            )
        return [Batch("sforms", "sforms", L, both=loop.VALUES + ",FS-117,FS-141,FS-142,FS-143,FS-144,FS-145,FS-146,FS-150,FS-151,FS-152,FS-153,FS-154,"
                      "FS-157,FS-158,FS-159,FS-160,FS-361,FS-362", guards=False)]  # fmt: skip


if __name__ == "__main__":
    loop.GROUPS, loop.Gen = ["sforms"], Gen
    sys.exit(loop.main())
