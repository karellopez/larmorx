# SPDX-License-Identifier: Apache-2.0
"""The comparison loop of ``specs/freesurfer-surfio.md``'s open plans for surface files (§170) and for what every program
computes on a surface (§171, §173): seeded and fixed cases of a surface read, written, read and written again, its positions
alone and the type a name gives; its neighbours, distances, normals and areas after a read and after steps, run on the probe
``fs_surfio_probe`` (a black box) and on a candidate program that takes the same commands (README.md beside this file).

    python -P compare.py list    --scratch DIR                      the cases, one line each
    python -P compare.py refs    --probe P --scratch DIR            the reference hashes per group
    python -P compare.py compare --probe P --candidate C --scratch DIR [--mode reproduce|fix]

The loop itself (the four runs of each batch, the oracle-output cache, the memory lines, what may differ, ``--groups``,
``--seed``, ``--dump``) is the fs.volume probe's (``../freesurfer-volume-probe/compare.py``, imported from its folder),
with two changes the fs.io probe's loop made: every probe run starts without address-space randomization, and the batch
file is named relative to the working folder, so that the hashes depend on neither.
"""

from __future__ import annotations

import base64
import gzip
import importlib.util
import math
import os
import random
import struct
import subprocess
import sys
import zlib
from collections.abc import Sequence
from pathlib import Path

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location(
    "fs_volume_loop", HERE.parent / "freesurfer-volume-probe" / "compare.py"
)
assert _spec is not None and _spec.loader is not None
vol = importlib.util.module_from_spec(_spec)
sys.modules["fs_volume_loop"] = vol
_spec.loader.exec_module(vol)

Batch, f32, f64, xs = vol.Batch, vol.f32, vol.f64, vol.xs

#: The commands here that can reach FreeSurfer's licence check (a surface read or written passes it): never with a
#: diagnostic level above 0. The check itself is passed by its own switch, which every line sets.
LICENCE = {
    "ard",
    "awr",
    "crd",
    "cvv",
    "cvw",
    "cwr",
    "smp",
    "spo",
    "srd",
    "srf",
    "srr",
    "srw",
    "swr",
    "vrd",
}
SIDE = "+env=SURFER_SIDEDOOR=1 "
DATE = "Wed Dec 23 06:00:00 2026"
WHEN = f"+env=FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING={DATE.replace(' ', '_')} "

#: The defects whose correction may show in both modes (FreeSurfer's value there is memory it never wrote or does not own)
MEMORY = "FS-49,FS-126,FS-167,FS-346,FS-347,FS-352,FS-354,FS-356,FS-359,FS-360"

#: The same for the measures (§171)
MEASURES = MEMORY + ",FS-121,FS-357"

#: The same for the files of one number per vertex and GIFTI surfaces (§172)
VALUES = MEMORY + ",FS-53,FS-138,FS-148,FS-149,FS-381,FS-391,FS-392,FS-393,FS-625"

#: The same for the sampled neighbours, the curvatures and the table of faces or vertices (§173)
SAMPLES = MEASURES + ",FS-971,FS-974,FS-976,FS-977"
CURVED = MEASURES + ",FS-372,FS-373,FS-376,FS-378,FS-48"
TABLED = MEASURES + ",FS-576,FS-913,FS-1012,FS-1013"

#: The steps of ``smp`` (README.md, "OPS")
STEPS = {"avgpos", "avgrad", "back", "centre", "centres", "dscale", "faces", "kind", "meanr", "metric", "near", "negf", "normals", "nsize", "odist",
         "origin", "patch", "perr", "pos", "radius", "rescale", "reset", "restore", "rip", "ripf", "rotate", "save", "scale", "setorig", "show", "sphere",
         "store", "zeroneg",
         "curvs", "lists", "seed", "sampled", "samplec", "planes", "fund", "fundt", "fundv", "discrete", "hmean", "snorm", "use", "indices", "variation", "cstat", "maxr",
         "curv", "curvavg", "curvmed", "curvlow", "curvhigh", "curvnorm", "curvzero", "curvhist", "curvscale", "marks", "markneg", "ripneg",
         "table", "bucket", "unlist", "list", "nearv", "nearf", "near1", "nearset", "nearany", "brute", "hits", "hitall", "step", "selfhit", "markhits", "over",
         "tri"}  # fmt: skip

V3 = tuple[float, float, float]
Mesh = tuple[list[V3], list[tuple[int, int, int]]]

TAG_REALRAS, TAG_CMD, TAG_GEOM, TAG_SPACE, TAG_MATRIX, TAG_SPACE2, TAG_AREA = (
    2,
    3,
    20,
    22,
    23,
    24,
    32,
)


def i4(*v: int) -> bytes:
    return b"".join(struct.pack(">I", x & 0xFFFFFFFF) for x in v)


def i3(*v: int) -> bytes:
    return b"".join(struct.pack(">I", x & 0xFFFFFF)[1:] for x in v)


def i8(v: int) -> bytes:
    return struct.pack(">Q", v & (2**64 - 1))


def f4(*v: float) -> bytes:
    return b"".join(struct.pack(">f", x) for x in v)


def geom(r: random.Random | None, valid: int = 1, name: str = "orig.mgz", drop: int = -1) -> bytes:
    """A volume geometry's text block: a conformed head's, or a random one; a line left out."""
    dims, size = (256, 256, 256), (1.0, 1.0, 1.0)
    cos = [(-1.0, 0.0, 0.0), (0.0, 0.0, -1.0), (0.0, 1.0, 0.0)]
    ras = (0.5, -17.25, 12.125)
    if r is not None:
        dims = tuple(r.choice([64, 176, 256, 320]) for _ in range(3))  # type: ignore[assignment]
        size = tuple(r.choice([1.0, 0.8, 0.5, 1.2, 2.0]) for _ in range(3))  # type: ignore[assignment]
        a, b = r.uniform(-0.5, 0.5), r.uniform(-0.5, 0.5)
        ca, sa, cb, sb = math.cos(a), math.sin(a), math.cos(b), math.sin(b)
        cos = (
            [(-ca, sa * sb, -sa * cb), (0.0, -cb, -sb), (sa, ca * sb, -ca * cb)]
            if r.random() < 0.5
            else cos
        )
        ras = tuple(round(r.uniform(-40, 40), 4) for _ in range(3))  # type: ignore[assignment]
    lines = [f"valid = {valid}  # volume info {'valid' if valid else 'invalid'}", f"filename = {name}",
             "volume = " + " ".join(map(str, dims)), "voxelsize = " + " ".join(vol.e15(v) for v in size),
             "xras   = " + " ".join(vol.e15(v) for v in cos[0]), "yras   = " + " ".join(vol.e15(v) for v in cos[1]),
             "zras   = " + " ".join(vol.e15(v) for v in cos[2]), "cras   = " + " ".join(vol.e15(v) for v in ras)]  # fmt: skip
    return "".join(ln + "\n" for i, ln in enumerate(lines) if i != drop).encode()


def cmd(text: str, length: int | None = None) -> bytes:
    b = text.encode("latin-1") + b"\0"
    return i4(TAG_CMD) + i8(len(b) if length is None else length) + b


def tail(r: random.Random | None = None, real: int = 0, valid: int = 1, cmds: tuple[str, ...] = ()) -> bytes:  # fmt: skip
    """The tags as FreeSurfer writes them: the real-RAS flag, the geometry, the command lines."""
    return i4(TAG_REALRAS, real) + i4(TAG_GEOM) + geom(r, valid) + b"".join(cmd(c) for c in cmds)


def tri(mesh: Mesh, tags: bytes = b"", line: bytes = b"created by nobody on a day\n\n", counts: tuple[int, int] | None = None) -> bytes:  # fmt: skip
    """A binary triangle file."""
    v, f = mesh
    n = counts or (len(v), len(f))
    return b"\xff\xff\xfe" + line + i4(*n) + b"".join(f4(*p) for p in v) + b"".join(i4(*q) for q in f) + tags  # fmt: skip


def quad(
    mesh: Mesh, kind: str, tags: bytes = b"", pairs: bool = False, middle: bool = False
) -> bytes:
    """A quadrangle file: ``short`` (hundredths), ``float``, or ``old`` (no magic number, face lists). A quadrangle per
    triangle, ``a b c c`` or now and then (``middle``) ``a b b c``, or per two triangles that share an edge (``pairs``)."""
    v, f = mesh
    q, k = [], 0
    while k < len(f):
        a, b, c = f[k]
        if pairs and k + 1 < len(f) and {a, c} <= set(f[k + 1]):
            d = next(x for x in f[k + 1] if x not in (a, c))
            q.append((a, b, c, d))
            k += 2
            continue
        q.append((a, b, b, c) if middle and (a + b) % 2 else (a, b, c, c))
        k += 1
    out = {"short": b"\xff\xff\xff", "float": b"\xff\xff\xfd", "old": b""}[kind] + i3(
        len(v), len(q)
    )
    for i, p in enumerate(v):
        out += struct.pack(">3h", *(max(-32768, min(32767, round(100 * x))) for x in p)) if kind == "short" else f4(*p)  # fmt: skip
        if kind == "old":
            mine = [j for j, x in enumerate(q) if i in x]
            out += bytes([len(mine)]) + i3(*mine)
    return out + b"".join(i3(*x) for x in q) + tags


OCTA: Mesh = ([(1, 0, 0), (0, 1, 0), (-1, 0, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)],
              [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4), (1, 0, 5), (2, 1, 5), (3, 2, 5), (0, 3, 5)])  # fmt: skip
TETRA: Mesh = (
    [(1, 1, 1), (-1, -1, 1), (-1, 1, -1), (1, -1, -1)],
    [(0, 1, 2), (0, 3, 1), (0, 2, 3), (1, 3, 2)],
)


def split(m: Mesh) -> Mesh:
    """Every triangle cut into four, the new vertices on the unit sphere."""
    v = [tuple(x / math.sqrt(sum(y * y for y in p)) for x in p) for p in m[0]]
    at: dict[tuple[int, int], int] = {}

    def mid(a: int, b: int) -> int:
        k = (min(a, b), max(a, b))
        if k not in at:
            p = [(x + y) / 2 for x, y in zip(v[a], v[b], strict=True)]
            n = math.sqrt(sum(x * x for x in p))
            at[k] = len(v)
            v.append(tuple(x / n for x in p))
        return at[k]

    f = []
    for a, b, c in m[1]:
        ab, bc, ca = mid(a, b), mid(b, c), mid(c, a)
        f += [(a, ab, ca), (b, bc, ab), (c, ca, bc), (ab, bc, ca)]
    return v, f  # type: ignore[return-value]


def mgh(v: list[float], kind: int = 3, dims: tuple[int, int, int, int] | None = None, version: int = 1, tail: bytes = b"") -> bytes:  # fmt: skip
    """An MGH volume of one voxel per vertex (types 0 bytes, 1 integers, 3 floats, 4 short integers)."""
    w, h, d, n = dims or (len(v), 1, 1, 1)
    head = i4(version, w, h, d, n, kind, 0) + struct.pack(">h", 1) + f4(1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)  # fmt: skip
    form = {0: ">B", 1: ">i", 3: ">f", 4: ">h"}[kind]
    body = b"".join(struct.pack(form, x if kind == 3 else int(x)) for x in v)
    return head + bytes(284 - len(head)) + body + tail


def tag(name: str, value: str) -> str:
    return f"<MD><Name><![CDATA[{name}]]></Name><Value><![CDATA[{value}]]></Value></MD>"


def darray(intent: str, values: list[float], dims: tuple[int, ...], kind: str = "FLOAT32", code: str = "GZipBase64Binary", meta: str = "", xform: str = "",
           order: str = "RowMajorOrder", endian: str = "LittleEndian") -> str:  # fmt: skip
    """A GIFTI data array (the GIFTI format, version 1.0)."""
    form = {"FLOAT32": "f", "FLOAT64": "d", "INT32": "i", "UINT8": "B", "INT16": "h", "UINT32": "I"}[kind]  # fmt: skip
    b = struct.pack(("<" if endian == "LittleEndian" else ">") + f"{len(values)}{form}", *(v if form in "fd" else int(v) for v in values))  # fmt: skip
    text = {
        "ASCII": lambda: " ".join(f"{v:.9g}" if form in "fd" else str(int(v)) for v in values),
        "Base64Binary": lambda: base64.b64encode(b).decode(),
        "GZipBase64Binary": lambda: base64.b64encode(zlib.compress(b)).decode(),
    }[code]()
    size = " ".join(f'Dim{k}="{n}"' for k, n in enumerate(dims))
    return (f'<DataArray Intent="NIFTI_INTENT_{intent}" DataType="NIFTI_TYPE_{kind}" ArrayIndexingOrder="{order}" Dimensionality="{len(dims)}" {size} '
            f'Encoding="{code}" Endian="{endian}" ExternalFileName="" ExternalFileOffset=""><MetaData>{meta}</MetaData>{xform}<Data>{text}</Data></DataArray>\n')  # fmt: skip


def gii(arrays: list[str], labels: str = "<LabelTable/>", version: str = ' Version="1.0"', count: int | None = None) -> bytes:  # fmt: skip
    """A GIFTI file."""
    n = len(arrays) if count is None else count
    return ('<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE GIFTI SYSTEM "http://www.nitrc.org/frs/download.php/1594/gifti.dtd">\n'
            f'<GIFTI{version} NumberOfDataArrays="{n}">\n<MetaData/>\n{labels}\n{"".join(arrays)}</GIFTI>\n').encode()  # fmt: skip


def ctable(entries: Sequence[tuple[int, str, tuple[int, ...]]], version: int = -2, count: int | None = None, name: str = "colours.txt") -> bytes:  # fmt: skip
    """A colour table in its binary form: version 2 (the entries' numbers named), or the old form (``version`` 1: in order)."""
    b = b""
    for k, n, c in entries:
        t = n.encode("latin-1") + b"\0"
        b += (i4(k) if version == -2 else b"") + i4(len(t)) + t + i4(*c)
    top = max((k for k, _, _ in entries), default=-1) + 1
    f = name.encode() + b"\0"
    if version == -2:
        return i4(-2, top, len(f)) + f + i4(len(entries) if count is None else count) + b
    return i4(len(entries) if count is None else count, len(f)) + f + b


def annot(v: list[tuple[int, int]], table: bytes | None, count: int | None = None, mark: int = 1) -> bytes:  # fmt: skip
    """An annotation file: pairs of a vertex and its colour, then a colour table."""
    return i4(len(v) if count is None else count) + b"".join(i4(*p) for p in v) + (b"" if table is None else i4(mark) + table)  # fmt: skip


def le(mesh: Mesh) -> tuple[str, str]:
    """A mesh's coordinates and faces as SURF's two strings (little-endian)."""
    v, f = mesh
    return xs(b"".join(struct.pack("<3f", *p) for p in v)), xs(b"".join(struct.pack("<3i", *q) for q in f))  # fmt: skip


def files(*fs: tuple[str, bytes | str]) -> str:
    """FILES (README.md)."""
    return " ".join(
        [str(len(fs)), *(f"{xs(n)} {b if isinstance(b, str) else xs(b)}" for n, b in fs)]
    )


GEOM = " ".join(["1", "256 256 256", *[f32(1.0)] * 3, "1", *(f32(v) for v in (-1, 0, 0, 0, 0, -1, 0, 1, 0, 0.5, -17.25, 12.125, 0, 0, 0)), xs("orig.mgz")])  # fmt: skip


def surf(mesh: Mesh, kind: int = 3, real: int = 0, geo: str = GEOM, area: float = 0.0, cmds: tuple[str, ...] = (), tal: str = "null", hemi: int = 0, name: str = "lh.x") -> str:  # fmt: skip
    """SURF (README.md)."""
    x, f = le(mesh)
    lines = " ".join([str(len(cmds)), *(xs(c) for c in cmds)])
    return f"{kind} {len(mesh[0])} {len(mesh[1])} {x} {f} {real} {geo} {f32(area)} {lines} {tal} {hemi} {xs(name)}"


class Gen(vol.Gen23):
    # -- meshes and files ----------------------------------------------------------------------------

    def mesh(self, r: random.Random) -> Mesh:
        """A closed surface of 4 to 66 vertices, or an open strip or fan; scaled, moved, renumbered."""
        k = r.randrange(6)
        m: Mesh = [TETRA, OCTA, split(OCTA), split(TETRA), split(split(OCTA)), OCTA][k]
        v, f = [tuple(p) for p in m[0]], [tuple(q) for q in m[1]]
        if k == 5:  # a strip: the octahedron without two faces
            f = f[:-2]
        s, c = r.choice([1.0, 10.0, 37.5]), [r.choice([0.0, r.uniform(-60, 60)]) for _ in range(3)]
        v = [
            tuple(round(s * x + c[i] + r.uniform(-0.05, 0.05) * s, 5) for i, x in enumerate(p))
            for p in v
        ]
        order = list(range(len(v)))
        r.shuffle(order)
        back = {o: i for i, o in enumerate(order)}
        v = [v[o] for o in order]
        f = [tuple(back[i] for i in q) for q in f]
        r.shuffle(f)
        return v, f  # type: ignore[return-value]

    def tags(self, r: random.Random) -> bytes:
        """The tags after the faces: mostly as FreeSurfer writes them, or in another order, with others among them."""
        if r.random() < 0.15:
            return b""
        cmds = tuple(r.choice(["mris_sphere a b", "", "x" * r.choice([1, 100, 700]), "a\tb \xe9"]) for _ in range(r.choice([0, 0, 1, 2, 5])))  # fmt: skip
        valid = int(r.random() < 0.8)
        real = r.choice([0, 0, 0, 1, 1, 2, -1]) if valid else 0
        if r.random() < 0.6:
            return tail(r if r.random() < 0.6 else None, real, valid, cmds)
        parts = [i4(TAG_REALRAS, real), i4(TAG_GEOM) + geom(r, valid, drop=r.choice([-1] * 5 + [1, 2, 5, 7])), *(cmd(c) for c in cmds)]  # fmt: skip
        parts += r.sample([i4(TAG_AREA) + i8(4) + f4(r.choice([0.0, 80000.0, 91234.5, math.nan])),
                           i4(TAG_SPACE) + i8(7) + b"UNKNOWN", i4(TAG_SPACE2) + i8(20) + b"NIFTI_XFORM_TALAIRAC",
                           i4(77) + i8(3) + b"abc", i4(TAG_MATRIX) + i8(200) + b"1.0 " * 50, i4(1)], r.randrange(4))  # fmt: skip
        r.shuffle(parts)
        out = b"".join(parts)
        if r.random() < 0.15:
            out = out[: r.randrange(len(out))]
        return out

    PLACES = ("s/lh.white", "rh.pial", "surf/lh.sphere", "surf/rh.inflated", "surf/Lh.x", "both.y", "surf/x", "surf/lh.a.b.white", "lh.white.preaparc")  # fmt: skip

    def readline(
        self, r: random.Random, data: bytes, more: tuple[tuple[str, bytes], ...] = ()
    ) -> str:
        """One read of one file."""
        n = r.choice(self.PLACES)
        env = SIDE + ("+env=FS_SKIP_TAGS=1 " if r.random() < 0.05 else "")
        what = f"srf {files((n, data), *more)} {xs(n)}" if r.random() < 0.3 else f"srd {files((n, data), *more)} {xs(n)} {r.choice([0, 1, 1])}"  # fmt: skip
        return env + what

    # -- §73, §74: the triangle file read --------------------------------------------------------------

    def stri(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-stri")
        L = []
        for _ in range(260):
            m = self.mesh(r)
            line = r.choice([b"created by nobody on a day\n\n"] * 6 + [b"\n\n", b"x\n", b"created by a\n\n\n \n", b"z" * 198 + b"\n\n"])  # fmt: skip
            d = tri(m, self.tags(r), line)
            q = r.random()
            if q < 0.04:
                d = d[: r.randrange(len(d))]
            elif q < 0.08:
                v = [list(p) for p in m[0]]
                v[r.randrange(len(v))][r.randrange(3)] = r.choice([10000.0, 10000.5, -10001.0, math.nan, math.inf, 9999.99])  # fmt: skip
                d = tri((v, m[1]), self.tags(r), line)  # type: ignore[arg-type]
            elif q < 0.12:
                f = [list(p) for p in m[1]]
                f[r.randrange(len(f))][r.randrange(3)] = r.choice([-1, len(m[0]), len(m[0]) + 7, 2**31 - 1])  # fmt: skip
                d = tri((m[0], f), b"", line)  # type: ignore[arg-type]
            elif q < 0.14:
                d = tri(m, b"", line, r.choice([(-1, len(m[1])), (len(m[0]), -3), (-2, -2)]))
            L.append(self.readline(r, d))
        return [Batch("stri", "stri", L, both=MEMORY)]

    # -- §75: the quadrangle file read -----------------------------------------------------------------

    def squa(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-squa")
        L = []
        for _ in range(200):
            m = self.mesh(r)
            kind = r.choice(["short", "short", "short", "float", "float", "float", "float", "old"])
            d = quad(m, kind, self.tags(r), r.random() < 0.6, r.random() < 0.12)
            q = r.random()
            if q < 0.03:
                d = d[: r.randrange(3, len(d))]
            elif q < 0.06:
                d = (b"" if kind == "old" else d[:3]) + i3(0, r.choice([0, 5])) + d[-20:]
            elif q < 0.09:
                d = d[:3] + i3(len(m[0]), 4 * len(m[0]) + 1) + d[9:] if kind != "old" else d
            L.append(self.readline(r, d))
        return [Batch("squa", "squa", L, both=MEMORY)]

    # -- §79, §60, §85, §86: names ---------------------------------------------------------------------

    ENDS = ("", ".asc", ".ASC", ".geo", ".tri", ".ico", ".vtk", ".stl", ".gii", ".mgh", ".MGH", ".mgz", ".annot", ".label", ".nii", ".nii.gz", ".img",
            ".bhdr", "_000.bfloat", "_000.bshort", "@tri", "@x@vtk", "#3", ".asc#1", ".white", ".", ".gz", ".pial.T1")  # fmt: skip

    def snam(self) -> list[Batch]:
        L = []
        for base in ("lh.x", "surf/rh.pial", "a.b/lh", "x@y/lh.white", "", "/"):
            L += [f"snt {xs(base + e)}" for e in self.ENDS]
        L += [f"snt {xs(n)}" for n in ("mgz", "x.annot.label", "x.label.annot", "lh.white.gii.gz", "a/b.c/d", ".tri", "tri", "a.tri/", "x@asc.tri", "x.tri@", "x.tri#", "#.tri", "x.TrI", "x.Annot")]  # fmt: skip
        m = self.mesh(random.Random(1))
        good = tri(m, tail())
        # names without a file, a folder, an empty file, a file of two bytes; the GIFTI rule for readers
        for n in (
            "lh.white",
            "surf/lh.white",
            "missing/lh.white",
            "x.mgz",
            "x.nii",
            "x.MGH",
            "lh.white.gii",
            "x.annot",
            "x.label",
        ):
            for k in (0, 1):
                L.append(f"{SIDE}srd 0 {xs(n)} {k}")
            L.append(f"{SIDE}+env=FS_GII=.gii srd 0 {xs(n)} 1")
        for n, b in (("lh.white", b""), ("lh.white", b"\xff\xff"), ("lh.white", b"\xff\xff\xfe"), ("lh.white/", b""), ("lh.white", b"solid x\n"), ("lh.white", b"\x00\x00\x00")):  # fmt: skip
            L.append(f"{SIDE}srd {files((n, b))} {xs(n.rstrip('/'))} 1")
        L.append(f"{SIDE}srd {files(('lh.white', good), ('lh.white.gii', b''))} {xs('lh.white')} 1")
        for g in (".gii", "gii", "", ".GII"):
            L.append(f"{SIDE}+env=FS_GII={g} srd {files(('lh.white', good))} {xs('lh.white')} 1")
            L.append(f"{SIDE}+env=FS_GII={g} srd {files(('lh.white', good), ('lh.white.gii', b'x'))} {xs('lh.white')} 1")  # fmt: skip
        # the hemisphere from the name; `@` and `#` in a name; a blank; a long name
        for n in ("lh.x", "rh.x", "both.x", "Rh.x", "Bx", "xlh.x", ".lh", "a/rh/x", "a/x", "r", "surf/l", "lh.x@tri", "lh.x#1", "lh.a b", "lh.annot", "x.label", "x.annot", "lh." + "n" * 240):  # fmt: skip
            L.append(f"{SIDE}srd {files((n, good))} {xs(n)} 1")
        for k in (290, 300, 310, 1000, 1018, 1020, 1022, 1024):  # the name's length
            L.append(f"{SIDE}srd {files(('lh.x', good))} {xs('./' * ((k - 4) // 2) + 'lh.x')} 1")
        L.append(f"{SIDE}srd {files(('lh.x', good), ('sub/', b''))} {xs('sub/../lh.x')} 1")
        return [Batch("snam", "snam", L, both=MEMORY)]

    # -- §76, §77, §82: written ------------------------------------------------------------------------

    def geo(self, r: random.Random, valid: int, zero: bool = False) -> str:
        size = [r.choice([1.0, 0.8, 1.2, 2.0]) for _ in range(3)]
        if zero:
            size[r.randrange(3)] = 0.0
        a = r.uniform(-0.6, 0.6) if r.random() < 0.5 else 0.0
        c, s = math.cos(a), math.sin(a)
        cos = (-c, 0, s, 0, -1, 0, s, 0, c) if r.random() < 0.5 else (-1, 0, 0, 0, 0, -1, 0, 1, 0)
        ras = [round(r.uniform(-50, 50), 3) for _ in range(3)]
        dims = " ".join(str(r.choice([1, 64, 255, 256])) for _ in range(3))
        name = r.choice(["orig.mgz", "", "/a/b c.mgz", "x" * 300])
        return " ".join([str(valid), dims, *(f32(v) for v in size), str(int(r.random() < 0.9)), *(f32(v) for v in (*cos, *ras, 0, 0, 0)), xs(name)])  # fmt: skip

    def swri(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-swri")
        L = []
        for _ in range(220):
            m = self.mesh(r)
            kind, valid = r.choice([3, 3, 3, 0]), int(r.random() < 0.8)
            tal = "null"
            if not valid and r.random() < 0.6:
                n = r.choice([(4, 4), (4, 4), (4, 4), (3, 4), (1, 1)])
                tal = " ".join(
                    [
                        str(n[0]),
                        str(n[1]),
                        *(f32(round(r.uniform(-2, 2), 3)) for _ in range(n[0] * n[1])),
                    ]
                )
            area = r.choice([0.0, 0.0, 80000.0, 91234.5, 1e-8, 1.1920929e-07, -5.0, math.nan])
            cmds = tuple(
                r.choice(["mris_sphere a b", "", "y" * 900, "a\tb"])
                for _ in range(r.choice([0, 0, 1, 3]))
            )
            s = surf(m, kind, r.choice([0, 0, 1, 2]), self.geo(r, valid, r.random() < 0.05), area, cmds, tal, r.choice([0, 1, 2, 3]), r.choice(["lh.x", "surf/rh.y", ""]))  # fmt: skip
            env = (
                SIDE
                + WHEN
                + r.choice(
                    [
                        "+env=USER=me ",
                        "+env=LOGNAME=you ",
                        "+env=USER=a_b +env=LOGNAME=c ",
                        "",
                        "+env=USER= ",
                    ]
                )
            )
            env += "+env=TRIANGULARSURFACE_NOEXTRA_WRITE=1 " if r.random() < 0.15 else ""
            name = r.choice(
                ["lh.out", "surf/rh.out", "out", "lh.out.white", "lh.x@tri", "x.annot", "x.label"]
            )
            had: list[tuple[str, bytes]] = [("surf/", b"")]
            if r.random() < 0.06:
                had.append((name + ".gii", b"g"))
            elif r.random() < 0.06:
                had.append((name, b"older"))
            gii = "+env=FS_GII=.gii " if had[-1][0] == name and r.random() < 0.3 else ""
            L.append(f"{env}{gii}swr {files(*had)} {s} {xs(name)}")
        for n in ("missing/lh.x", "surf", "x.mgz", "x.nii.gz", "x.MGH"):
            L.append(f"{SIDE}{WHEN}+env=USER=me swr {files(('surf/', b''))} {surf(OCTA)} {xs(n)}")
        return [Batch("swri", "swri", L, both=MEMORY)]

    # -- read and written again ------------------------------------------------------------------------

    def srwt(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-srwt")
        L = []
        for _ in range(140):
            m = self.mesh(r)
            q = r.random()
            d = tri(m, self.tags(r)) if q < 0.6 else quad(m, r.choice(["short", "float"]), self.tags(r), r.random() < 0.6)  # fmt: skip
            n = r.choice(self.PLACES)
            L.append(f"{SIDE}{WHEN}+env=USER=me srw {files((n, d))} {xs(n)} {r.choice([0, 1, 1])} {xs(r.choice(['lh.out', 'out', n]))}")  # fmt: skip
        return [Batch("srwt", "srwt", L, both=MEMORY)]

    # -- §83, §124.6: positions alone --------------------------------------------------------------------

    def spos(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-spos")
        L = []
        for _ in range(120):
            m = self.mesh(r)
            moved = [tuple(round(x * 1.5 + 1, 5) for x in p) for p in m[0]]
            other: Mesh = (moved, m[1])  # type: ignore[assignment]
            if r.random() < 0.15:
                other = self.mesh(r)
            d = tri(other, self.tags(r)) if r.random() < 0.6 else quad(other, r.choice(["short", "float", "old"]), b"", False)  # fmt: skip
            if r.random() < 0.06:
                d = d[: r.randrange(3, len(d))]
            if r.random() < 0.4:
                L.append(
                    f"{SIDE}svo {files(('surf/lh.b', d))} {xs(r.choice(['surf/lh.b'] * 9 + ['surf/lh.c']))}"
                )
                continue
            name = r.choice(["surf/lh.b", "lh.b", "b", "smoothwm", "surf/lh.c"])
            where = {"smoothwm": "surf/lh.smoothwm"}.get(name, "surf/lh.b")
            L.append(
                f"{SIDE}spo {files(('surf/lh.a', tri(m, tail())), (where, d))} {xs('surf/lh.a')} {xs(name)}"
            )
        for n in ("x.asc", "x.tri", "x.geo", "x.mgz", "lh.none"):
            L.append(f"{SIDE}svo 0 {xs(n)}")
        return [Batch("spos", "spos", L, both=MEMORY)]

    # -- §92: a Talairach transform beside the surface; fixed cases ----------------------------------------

    XFM = (b"MNI Transform File\n% tkregister2\n\nTransform_Type = Linear;\nLinear_Transform =\n"
           b"1.1 0.02 -0.03 -1.5\n-0.01 1.05 0.2 -20.25\n0.04 -0.2 1.2 3.5;\n")  # fmt: skip

    def srules(self) -> list[Batch]:
        L = []
        m = split(OCTA)
        good = tri(m, tail(cmds=("a b",)))
        n = "sub/surf/lh.white"
        for x in (self.XFM, b"", b"MNI Transform File\n", b"nonsense\n", self.XFM[:-30]):
            for tags in (tail(), tail(valid=0), b""):
                L.append(
                    f"{SIDE}srd {files((n, tri(m, tags)), ('sub/mri/transforms/talairach.xfm', x))} {xs(n)} 1"
                )
        L.append(
            f"{SIDE}srd {files((n, good), ('sub/mri/transforms/talairach.xfm/', b''))} {xs(n)} 1"
        )
        L.append(f"{SIDE}{WHEN}+env=USER=me srw {files((n, tri(m, tail(valid=0))), ('sub/mri/transforms/talairach.xfm', self.XFM))} {xs(n)} 1 {xs('lh.out')}")  # fmt: skip
        # the real-RAS flag, the geometry and the conversion
        for real in (0, 1, 2, -1):
            for valid in (0, 1):
                for k in (0, 1):
                    L.append(f"{SIDE}srd {files((n, tri(m, tail(None, real, valid))))} {xs(n)} {k}")
        # every tag's edge: the flag cut, a command line's lengths, 1,000 and 1,001 of them, unknown tags' lengths
        v = tail()
        for t in (i4(TAG_REALRAS), i4(TAG_REALRAS) + b"\0\0", b"\0\0\0", i4(TAG_GEOM), i4(TAG_AREA) + i8(4), i4(TAG_AREA) + i8(9) + f4(5.0), i4(0) + v,
                  cmd("abc", 2), cmd("abc", 0), cmd("abc", 40), cmd("a\0b\0c"), i4(77) + i8(0) + v, i4(77) + i8(-5) + v, i4(77) + i8(2**40), v + v, v + cmd("a") * 1000,
                  v + cmd("a") * 1001, cmd("abc", -2)):  # fmt: skip
            L.append(f"{SIDE}srd {files((n, tri(m, t)))} {xs(n)} 1")
            L.append(f"{SIDE}srd {files((n, quad(m, 'float', t)))} {xs(n)} 1")
        L.append(f"{SIDE}srd {files((n, tri(m, cmd('abc', -1) + v)))} {xs(n)} 1")
        # the creator line: none, long, blank lines after it, a carriage return
        for line in (b"", b"\n", b"q" * 199 + b"\n\n", b"q" * 200 + b"\n\n", b"q" * 260 + b"\n\n", b"a\r\n\r\n", b"a\n" + b"\n" * 5):  # fmt: skip
            L.append(f"{SIDE}srd {files((n, tri(m, v, line)))} {xs(n)} 1")
        # a vertex count whose bytes are white space (the blank after the creator line takes them)
        for k in (9, 10, 13, 32):
            p = [(math.cos(i), math.sin(i), i / 7) for i in range(k)]
            f = [(0, i, i + 1) for i in range(1, k - 1)]
            L.append(f"{SIDE}srd {files((n, tri((p, f), v)))} {xs(n)} 1")
        L.append(
            f"{SIDE}+env=TRIANGULARSURFACE_NOEXTRA_READ=1 srd {files((n, tri(m, v, b'')))} {xs(n)} 1"
        )
        L.append(f"{SIDE}+env=TRIANGULARSURFACE_NOEXTRA_READ=1 srd {files((n, good))} {xs(n)} 1")
        # no vertex, no face, a vertex without a face, two faces that are the same, a face with a vertex twice
        for q in (([], []), (m[0], []), ([*m[0], (0.0, 0.0, 0.0)], m[1]), (m[0], [*m[1], m[1][0]]), (m[0], [*m[1], (0, 0, 1)])):  # fmt: skip
            L.append(f"{SIDE}srd {files((n, tri(q, v)))} {xs(n)} 1")  # type: ignore[arg-type]
            L.append(f"{SIDE}srd {files((n, quad(q, 'float', v)))} {xs(n)} 1")  # type: ignore[arg-type]
        # a surface before and after: its own output read again
        L.append(f"{SIDE}{WHEN}+env=USER=me srw {files((n, good))} {xs(n)} 0 {xs('lh.out')}")
        # verbose diagnostics (the licence rule: no level above 0)
        for k, d in enumerate((good, quad(m, "float", v), quad(m, "short", v), quad(m, "old", v))):
            L.append(f"+gdiag=10000040 {SIDE}srd {files((n, d))} {xs(n)} {k % 2}")
        return [Batch("srules", "srules", L, both=MEMORY)]

    # -- §171: what a read computes, and the steps the surface programs repeat ------------------------------

    @staticmethod
    def pts(v: list[V3]) -> str:
        """Positions as one string."""
        return xs(b"".join(struct.pack("<3f", *p) for p in v))

    @staticmethod
    def smp(m: Mesh, ops: list[str], kind: str = "", env: str = "", convert: int = 1) -> str:
        """One surface read (a triangle file, or a quadrangle file of ``kind``), then steps."""
        d = quad(m, kind, tail()) if kind else tri(m, tail())
        n = "surf/lh.x"
        steps = sum(len([w for w in o.split() if w in STEPS]) for o in ops)
        return f"{SIDE}{env}smp {files((n, d))} {xs(n)} {convert} {steps} {' '.join(ops)}".rstrip()

    def odd(self, r: random.Random, m: Mesh) -> Mesh:
        """Now and then a surface with two faces back to back, a face twice, or some faces turned round."""
        v, f = m
        q = r.random()
        if q < 0.06:
            a, b, c = r.choice(f)
            f = [*f, (a, c, b)]
        elif q < 0.09:
            f = [*f, r.choice(f)]
        elif q < 0.2:
            f = [(a, c, b) if r.random() < 0.2 else (a, b, c) for a, b, c in f]
        elif q < 0.24:  # a flap: a vertex whose only two faces are back to back
            a, b, _ = r.choice(f)
            f = [*f, (a, b, len(v)), (b, a, len(v))]
            v = [*v, tuple(1.5 * x + 0.25 for x in v[a])]  # type: ignore[list-item]
        return v, f

    @staticmethod
    def sheet(r: random.Random) -> Mesh:
        """An open sheet of 2 x 2 to 6 x 6 vertices, each square cut one way or the other."""
        a, b = r.choice([2, 3, 4, 6]), r.choice([2, 3, 5, 6])
        v = [(i + r.uniform(-0.2, 0.2), j + r.uniform(-0.2, 0.2), r.uniform(-0.3, 0.3)) for i in range(a) for j in range(b)]  # fmt: skip
        f = []
        for i in range(a - 1):
            for j in range(b - 1):
                p, q, s, t = i * b + j, (i + 1) * b + j, (i + 1) * b + j + 1, i * b + j + 1
                f += [(p, q, s), (p, s, t)] if r.random() < 0.5 else [(p, q, t), (q, s, t)]
        return v, f

    def of_kind(self, r: random.Random, k: int) -> Mesh:
        """A surface for a kind: a sheet for the patches and the plane, else ``mesh``."""
        return self.sheet(r) if k in (1, 2, 7) else self.odd(r, self.mesh(r))

    def smread(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-smread")
        L = []
        for _ in range(200):
            m = self.odd(r, self.mesh(r))
            L.append(
                self.smp(m, [], r.choice(["", "", "", "short", "float"]), convert=r.choice([0, 1]))
            )
        return [Batch("smread", "smread", L, both=MEASURES)]

    def smnbr(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-smnbr")
        L = []
        for _ in range(200):
            m = self.odd(r, self.mesh(r))
            nv, ops = len(m[0]), []
            for _ in range(r.choice([1, 2, 3, 4])):
                q = r.random()
                if q < 0.3:
                    ops.append(f"nsize {r.choice([1, 2, 2, 3, 3])}")
                elif q < 0.5:
                    ops.append(f"reset {r.choice([1, 2, 3, 3, -1, 0])}")
                elif q < 0.93:
                    ops.append(f"near {r.randrange(nv)} {r.choice([1, 2, 3, 4, 5, 7, 12])} 1024")
                else:
                    ops.append(f"rip {r.randrange(nv)}")
            L.append(self.smp(m, ops))
        return [Batch("smnbr", "smnbr", L, both=MEASURES)]

    #: The kinds of §4 with the weights of their use here
    KINDS = (0, 0, 0, 1, 2, 2, 2, 3, 4, 4, 4, 4, 4, 5, 6, 7, 8, 9)

    def placed(self, r: random.Random, m: Mesh, kind: int) -> list[V3]:
        """New positions for a surface of a kind: on a sphere (now and then beside it), in a plane, or anywhere, with some
        vertices put past their neighbours (folds)."""
        v = m[0]
        if k_plane := kind in (1, 2):
            v = [(p[0], p[1], 0.0 if kind == 2 else p[2]) for p in v]
        c = [sum(p[i] for p in v) / len(v) for i in range(3)]
        rad = r.choice([1.0, 100.0, 100.0, 37.5])
        out: list[V3] = []
        for p in v:
            q = [p[i] - c[i] for i in range(3)]
            if kind == 7:
                q[2] = 3.0
            n = 1.0 if k_plane else math.sqrt(sum(x * x for x in q)) or 1.0
            q = [rad * x / n for x in q]
            if r.random() < 0.05:
                q = [x * r.choice([0.5, 1.01, 1.5]) for x in q]
            out.append((q[0], q[1], q[2]))
        for _ in range(r.choice([0, 0, 1, 2, 5])):
            f = r.choice(m[1])
            a, b = r.sample(range(3), 2)
            t = r.uniform(0.2, 1.8)
            x = [out[f[a]][i] + t * (out[f[b]][i] - out[f[a]][i]) for i in range(3)]
            if kind in (3, 4, 5, 6, 7):
                n = math.sqrt(sum(y * y for y in x)) or 1.0
                x = [rad * y / n for y in x]
            out[f[a]] = (x[0], x[1], x[2])
        return out

    def smkind(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-smkind")
        L = []
        for _ in range(240):
            k = r.choice(self.KINDS)
            m = self.of_kind(r, k)
            ops = [f"kind {k}", f"pos {self.pts(self.placed(r, m, k))}"]
            if k in (1, 7) and r.random() < 0.6:
                ops.append("patch 1")
            if r.random() < 0.5:
                ops.append(f"radius {f64(r.choice([1.0, 100.0, 100.0, 37.5]))}")
            if r.random() < 0.15:
                ops += [f"rip {r.randrange(len(m[0]))}" for _ in range(r.choice([1, 1, 3]))]
            if r.random() < 0.1:
                ops += [f"ripf {r.randrange(len(m[1]))}" for _ in range(r.choice([1, 2]))]
            if r.random() < 0.3:
                ops.append(f"nsize {r.choice([2, 3])}")
            ops.append("metric")
            q = r.random()
            if q < 0.3:
                ops += [
                    "store",
                    f"pos {self.pts(self.placed(r, m, k))}",
                    "metric",
                    r.choice(["perr", "restore", "perr"]),
                ]
            elif q < 0.5:
                ops.append(r.choice(["negf", "zeroneg", "faces", "normals"]))
            L.append(self.smp(m, ops))
        return [Batch("smkind", "smkind", L, both=MEASURES)]

    def smstep(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-smstep")
        L = []
        for _ in range(240):
            k = r.choice(self.KINDS) if r.random() < 0.35 else -1
            m = self.of_kind(r, k)
            nv, ops = len(m[0]), []
            if k >= 0:
                ops += [f"kind {k}", f"pos {self.pts(self.placed(r, m, k))}"]
            if r.random() < 0.12:
                ops += [f"rip {r.randrange(nv)}" for _ in range(r.choice([1, 2]))]
            for _ in range(r.choice([1, 2, 2, 3, 4])):
                g = self.pts(
                    [tuple(round(r.gauss(0, 0.4), 4) for _ in range(3)) for _ in range(nv)]
                )  # type: ignore[misc]
                t = [f32(round(r.uniform(-3, 3), 3)) for _ in range(3)]
                ops.append(r.choice([
                    f"avgpos {r.choice([1, 2, 5, 10, 0])}", f"avgpos {r.choice([1, 3])}", f"avgrad {g} {r.choice([0, 1, 2, 4, 16, 64, 160])}",
                    f"avgrad {g} {r.choice([1, 4, 16])}", f"origin {' '.join(t)}", "centre", "centres", f"scale {f32(r.choice([0.5, 1.1, 2.0, 1.0]))}", "rescale", "rescale",
                    f"rotate {' '.join(t)}", f"sphere {f64(r.choice([100.0, 100.0, 1.0, 0.0]))}", f"sphere {f64(100.0)}", "meanr", f"save {r.choice([0, 2, 3, 5, 7, 8, 9])}",
                    f"back {r.choice([0, 2, 2, 3, 9])}", "setorig", "odist", "store", "metric", "metric", f"metric dscale {f32(r.choice([0.5, 1.25]))}", "metric store meanr perr",
                    "normals", "negf"]))  # fmt: skip
            if r.random() < 0.8:
                ops.append("metric")
            L.append(self.smp(m, ops))
        return [Batch("smstep", "smstep", L, both=MEASURES)]

    def smrules(self) -> list[Batch]:
        """Fixed cases."""
        L = []
        o18 = split(OCTA)
        big = [tuple(100.0 * x for x in p) for p in o18[0]]
        m: Mesh = (big, o18[1])  # type: ignore[assignment]
        flat: list[V3] = [(p[0], p[1], 0.0) for p in m[0]]
        # every kind there is, and three there are not
        for k in range(-1, 11):
            L.append(self.smp(m, [f"kind {k}", "metric"]))
        # every face turned round, on a sphere, a plane and a surface
        back: Mesh = (m[0], [(a, c, b) for a, b, c in m[1]])
        for k in (0, 2, 4, 7, 8):
            L.append(
                self.smp(
                    back,
                    [f"kind {k}", *([f"pos {self.pts(flat)}"] if k == 2 else []), "metric", "negf"],
                )
            )
        # all vertices, one vertex, all faces, one face ripped
        for k in (0, 2, 4):
            for rip in ([f"rip {i}" for i in range(18)], ["rip 3"], [f"ripf {i}" for i in range(32)], ["ripf 5"], ["rip 3", "ripf 5"]):  # fmt: skip
                L.append(self.smp(m, [f"kind {k}", *rip, "metric"]))
        # positions: all at one point, on a line, a vertex at the centre, two at one place, special values
        spots: list[list[V3]] = [
            [(1.0, 2.0, 3.0)] * 18,
            [(float(i), 0.0, 0.0) for i in range(18)],
            [(0.0, 0.0, 0.0), *m[0][1:]],
            [m[0][1], *m[0][1:]],
            [(0.0, 0.0, 0.0)] * 18,
            [(0.0, p[1], p[2]) for p in m[0]],
            [tuple(1e-4 * x for x in p) for p in m[0]],  # type: ignore[misc]
            [tuple(1e-24 * x for x in p) for p in m[0]],  # type: ignore[misc]
            [tuple(1e18 * x for x in p) for p in m[0]],  # type: ignore[misc]
            [(math.nan, 1.0, 2.0), *m[0][1:]],
            [(math.inf, 1.0, 2.0), *m[0][1:]],
            [(-0.0, -0.0, -100.0), *m[0][1:]],
        ]
        for v in spots:
            for k in (0, 1, 2, 4):
                L.append(self.smp(m, [f"kind {k}", f"pos {self.pts(v)}", "metric"]))
        # moved vertices: once more, and after the positions are put back
        for k in (0, 4):
            L.append(self.smp(m, [f"kind {k}", f"pos {self.pts(spots[1])}", "metric", "show", "metric", "show", "back 2", "metric"]))  # fmt: skip
        # neighbours: the sizes and the search's limits
        for op in ("nsize 0", "nsize 4", "nsize -1", "reset 4", "reset 0", "reset -1", "near 0 0 100", "near 0 -1 100", "near 0 50 1024", "near 0 51 1024", "near 0 2 4", "near 0 3 1"):  # fmt: skip
            L.append(self.smp(m, [op]))
        L.append(self.smp(m, ["rip 4", "near 4 2 100"]))
        L.append(self.smp(m, ["rip 4", "near 0 2 100", "near 0 4 100"]))
        L.append(
            self.smp(
                m, ["nsize 2", "metric", "show", "reset 1", "metric", "show", "nsize 3", "metric"]
            )
        )
        # stored and put back
        L.append(
            self.smp(
                m, ["store", "show", f"pos {self.pts(flat)}", "metric", "show", "perr", "restore"]
            )
        )
        L.append(
            self.smp(
                m, ["nsize 2", "store", "scale " + f32(2.0), "metric", "perr", "rescale", "perr"]
            )
        )
        L.append(self.smp(m, ["odist", "show", "setorig", "show", "odist"]))
        L.append(self.smp(m, ["perr"]))
        L.append(self.smp(m, ["patch 1", "metric", "perr", "store", "perr", "kind 1", "perr"]))
        L.append(self.smp(m, ["restore"]))
        # each saved set, and the kinds that are none
        for k in (-1, *range(14)):
            L.append(self.smp(m, [f"save {k}", "origin " + " ".join([f32(5.0)] * 3), f"back {k}", "show", "metric"]))  # fmt: skip
        # an open surface, one face, two faces back to back
        for q in (([m[0][0], m[0][1], m[0][2]], [(0, 1, 2)]), ([m[0][0], m[0][1], m[0][2]], [(0, 1, 2), (0, 2, 1)])):  # fmt: skip
            for k in (0, 2, 4):
                L.append(self.smp(q, [f"kind {k}", "metric"]))
        L.append(self.smp(m, ["scale " + f32(0.0), "metric"]))
        L.append(self.smp(m, ["scale " + f32(-1.0), "metric"]))
        L.append(self.smp(m, ["avgpos -3", "avgpos 200"]))
        return [Batch("smrules", "smrules", L, both=MEASURES)]

    def smreal(self) -> list[Batch]:
        """The recorded heads: what the read of a surface computes, and the first steps of the surface programs."""
        L = []
        for sub in self.subjects():
            for hemi in ("lh", "rh"):
                for n, ops in (
                    ("orig", []),
                    ("smoothwm", ["nsize 2", "normals", "store", "avgpos 5", "rescale"]),
                    ("inflated", ["nsize 3", "metric", "store", "sphere " + f64(100.0), "metric", "perr", "negf"]),
                    ("sphere", ["kind 4", "radius " + f64(100.0), "metric", "store", "rotate " + " ".join([f32(0.1), f32(-0.2), f32(0.05)]), "metric", "perr"]),
                    ("white", ["metric", "meanr", "centre", "metric"]),
                ):  # fmt: skip
                    f = f"{hemi}.{n}"
                    L.append(f"@120 {SIDE}smp hash 1 {xs(f)} @{sub / 'surf' / f} {xs(f)} 1 {len(ops)} {' '.join(ops)}".rstrip())  # fmt: skip
        return [Batch("smreal", "smreal", L, guards=False)]

    # -- §173: sampled neighbours, curvatures, the table of faces or vertices -------------------------------------

    def ball(self, r: random.Random, m: Mesh, rad: float = 100.0) -> list[V3]:
        """Every vertex on a sphere, two or three of them now and then past a neighbour (folds)."""
        v = self.placed(r, m, 4)
        n = [math.sqrt(sum(x * x for x in p)) or 1.0 for p in v]
        return [(rad * p[0] / k, rad * p[1] / k, rad * p[2] / k) for p, k in zip(v, n, strict=True)]

    def larger(self, r: random.Random) -> Mesh:
        """A surface with rings of more vertices than are drawn: 34 to 130 vertices, or one of ``mesh``."""
        q = r.random()
        if q < 0.35:
            return self.mesh(r)
        m = split(split(TETRA)) if q < 0.6 else split(split(OCTA)) if q < 0.85 else split(split(split(TETRA)))  # fmt: skip
        s = r.choice([1.0, 20.0, 50.0])
        return [(s * p[0] + r.uniform(-0.05, 0.05) * s, s * p[1] + r.uniform(-0.05, 0.05) * s, 0.8 * s * p[2] + r.uniform(-0.05, 0.05) * s) for p in m[0]], m[1]  # fmt: skip

    def scsamp(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-scsamp")
        L = []
        for _ in range(200):
            m = self.larger(r)
            ops = [f"seed {r.choice([1234, 1, -5, 77, r.randrange(1, 1 << 30)])}"]
            if (n := r.choice([1, 2, 2, 3, 3, 3])) > 1:
                ops.append(f"nsize {n}")
            if r.random() < 0.8:
                ops.append("store")
            if r.random() < 0.08:
                ops += [f"rip {r.randrange(len(m[0]))}" for _ in range(r.choice([1, 2]))]
            if r.random() < 0.7:
                ops.append(f"sampled {r.choice([n, n + 1, n + 2, 7, 7, 10])} {r.choice([1, 2, 4, 8, 8, 10])}")  # fmt: skip
            else:
                k = r.choice([1, 3, 4, 6, 8])
                c = [r.choice([0, 0, 1, 2, 4, 8, 30]) for _ in range(k + 1)]
                ops.append(f"samplec {k} {' '.join(map(str, c))}")
            ops.append("lists")
            q = r.random() if "store" in ops else 1.0
            if q < 0.6:
                ops += [f"kind {r.choice([4, 4, 5])}", f"radius {f64(100.0)}", f"pos {self.pts(self.ball(r, m))}", "metric", "perr"]  # fmt: skip
            elif q < 0.7:
                ops += ["metric", "store", "perr"]
            L.append(self.smp(m, ops))
        return [Batch("scsamp", "scsamp", L, both=SAMPLES)]

    USES = ("gauss", "mean", "principal", "k1", "k2", "difference", "max", "min", "stretch", "negative", "ratio", "contrast", "areas")  # fmt: skip

    def scfund(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-scfund")
        L = []
        for _ in range(240):
            m = self.sheet(r) if r.random() < 0.15 else self.odd(r, self.larger(r))
            ops = []
            if (n := r.choice([1, 2, 2, 2, 3])) > 1:
                ops.append(f"nsize {n}")
            if r.random() < 0.08:
                ops += [f"rip {r.randrange(len(m[0]))}" for _ in range(r.choice([1, 2]))]
            if r.random() < 0.08:
                ops.append(f"snorm {r.choice([1, 3, 0])}")
            if r.random() < 0.8:
                ops.append("store")
            q = r.random()
            if q < 0.45:
                ops.append("fund")
            elif q < 0.75:
                ops.append(f"fundt {f64(r.choice([0.0, 0.5, 0.95, 0.99, 0.999, 1.0]))}")
            elif q < 0.85:
                ops += [r.choice(["planes", "fund"]), *(f"fundv {r.randrange(len(m[0]))} {r.choice([1, 2, 3, 5, 100, 100])}" for _ in range(r.choice([1, 2, 4])))]  # fmt: skip
            else:
                ops += ["hmean", "curvs", "fund"]
            ops.append("curvs")
            for _ in range(r.choice([0, 1, 1, 2])):
                ops.append(r.choice([f"use {r.choice(self.USES)}", f"use {r.choice(self.USES)}", "indices", "variation"]) + " curvs")  # fmt: skip
            L.append(self.smp(m, ops))
        return [Batch("scfund", "scfund", L, both=CURVED)]

    def scdisc(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-scdisc")
        L = []
        for _ in range(140):
            while (
                len((m := self.larger(r))[0]) < 20 and r.random() < 0.95
            ):  # fewer: FS-118's progress bar
                pass
            m = m if r.random() < 0.9 else self.odd(r, m)
            ops = [f"discrete {r.choice([0, 1])}", "marks", "curvs"]
            if r.random() < 0.3:
                ops.append(f"use {r.choice(['k1', 'k2', 'gauss', 'mean'])} curvs")
            L.append(self.smp(m, ops))
        return [Batch("scdisc", "scdisc", L, both=CURVED)]

    @staticmethod
    def one(v: list[float]) -> str:
        """One float per vertex as one string."""
        return xs(struct.pack(f"<{len(v)}f", *v))

    def sccurv(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-sccurv")
        L = []
        for _ in range(240):
            m = self.larger(r)
            nv = len(m[0])
            v = self.values(r, nv, 0.04)
            if r.random() < 0.2:
                v = [float(round(x)) if math.isfinite(x) else x for x in v]
            ops = [f"curv {self.one(v)}"]
            if r.random() < 0.12:
                ops += [f"rip {r.randrange(nv)}" for _ in range(r.choice([1, 2]))]
            for _ in range(r.choice([1, 1, 2, 3])):
                ops.append(r.choice([f"curvavg {r.choice([0, 1, 3, 5, 10])}", f"curvavg {r.choice([1, 5])}", f"curvmed {r.choice([1, 1, 2, 0])}", f"curvlow {r.choice([1, 2])}",
                                     f"curvhigh {r.choice([1, 2])}", f"curvnorm {r.choice([0, 0, 1, 1, 2])}", "curvzero", f"curvhist {f32(r.choice([0.5, 0.9, 0.99, 0.999, 1.0, 0.0]))}",
                                     f"curvhist {f32(0.999)}", f"curvscale {f32(r.choice([0.5, 2.0, -1.0]))}", "cstat"]))  # fmt: skip
            ops.append("curvs cstat")
            L.append(self.smp(m, ops))
        return [Batch("sccurv", "sccurv", L, both=CURVED)]

    def scrules(self) -> list[Batch]:
        """Fixed cases of the sampled neighbours and the curvatures."""
        L = []
        o18 = split(OCTA)
        m: Mesh = ([(20.0 * p[0], 20.0 * p[1], 16.0 * p[2]) for p in o18[0]], o18[1])
        o66 = split(o18)
        w: Mesh = ([(20.0 * p[0], 20.0 * p[1], 16.0 * p[2]) for p in o66[0]], o66[1])
        # rings: none, every size to start from, more than there are, the limits, no count, a negative one
        for n in (1, 2, 3):
            for op in ("sampled 0 8", "sampled 1 8", "sampled 2 8", "sampled 3 8", "sampled 4 1", "sampled 40 8", "sampled 7 0", "samplec 5 0 0 0 0 0 3", "samplec 5 9 9 9 9 9 9"):  # fmt: skip
                L.append(self.smp(w, [f"nsize {n}", "seed 1234", op, "lists"]))
        for op in ("sampled 99 1", "sampled 100 1", "sampled 200 1", "samplec 4 0 0 0 0 -5", "samplec 4 0 0 0 0 -500", "samplec 4 0 0 0 0 40000", "sampled -1 8"):  # fmt: skip
            L.append(self.smp(w, ["seed 1234", op, "lists"]))
        # twice, after a size was forgotten, with everything ripped, a vertex alone among ripped ones
        L.append(self.smp(w, ["nsize 3", "seed 1234", "sampled 5 4", "lists", "sampled 5 4", "lists"]))  # fmt: skip
        L.append(self.smp(w, ["nsize 3", "reset 1", "seed 1234", "sampled 5 4", "lists"]))
        L.append(self.smp(w, [*(f"rip {i}" for i in range(66)), "sampled 5 4", "lists"]))
        L.append(self.smp(w, [*(f"rip {i}" for i in range(1, 66)), "sampled 5 4", "lists"]))
        L.append(self.smp(w, [f"pos {self.pts([(0.0, 0.0, 0.0)] * 66)}", "seed 1", "sampled 5 4", "lists"]))  # fmt: skip
        L.append(self.smp(w, [f"pos {self.pts([(math.nan, 0.0, 0.0), *w[0][1:]])}", "seed 1", "sampled 5 4", "lists"]))  # fmt: skip
        # the progress lines (fewer than ten vertices: FS-974)
        for q in (w, OCTA):
            L.append(f"+gdiag=4000 {self.smp(q, ['seed 1234', 'sampled 5 4', 'lists'])}")
        # curvatures of simple shapes: a sphere, an ellipsoid, a plane, a cylinder's half, points on a line, one point, not finite
        ball: list[V3] = [(20.0 * p[0], 20.0 * p[1], 20.0 * p[2]) for p in o66[0]]
        shapes: list[list[V3]] = [ball, w[0], [(p[0], p[1], 0.0) for p in w[0]], [(p[0], p[1], math.sqrt(max(0.0, 400.0 - p[0] ** 2))) for p in w[0]],
                                  [(float(i), 0.0, 0.0) for i in range(66)], [(1.0, 1.0, 1.0)] * 66, [(math.nan, 1.0, 1.0), *w[0][1:]], [(math.inf, 1.0, 1.0), *w[0][1:]],
                                  [(1e-4 * p[0], 1e-4 * p[1], 1e-4 * p[2]) for p in w[0]], [(1e4 * p[0], 1e4 * p[1], 1e4 * p[2]) for p in w[0]]]  # fmt: skip
        for v in shapes:
            for n in (1, 2, 3):
                L.append(self.smp(w, [f"pos {self.pts(v)}", f"nsize {n}", "metric", "fund", "curvs", f"fundt {f64(0.99)}", "curvs"]))  # fmt: skip
            L.append(self.smp(w, [f"pos {self.pts(v)}", "metric", "planes", "curvs", "hmean", "curvs", "discrete 1", "curvs"]))  # fmt: skip
        # each choice after the fit, the kinds, the diagnostic lines, vertices with too few neighbours
        for u in self.USES:
            L.append(self.smp(w, ["nsize 2", "store", "fund", f"use {u}", "curvs"]))
            L.append(self.smp(m, [f"use {u}", "curvs"]))
        for k in range(10):
            L.append(self.smp(w, [f"kind {k}", "nsize 2", "fund", "curvs", "maxr"]))
        for q in (OCTA, TETRA, ([m[0][0], m[0][1], m[0][2]], [(0, 1, 2)])):  # fmt: skip
            for n in (1, 2, 3):
                L.append(self.smp(q, [f"nsize {n}", "fund", "curvs", "indices", "variation"]))
        L.append(f"+gdiag=10000040 {self.smp(w, ['nsize 2', 'fund', 'hmean', 'curvs'])}")
        L.append(self.smp(w, [*(f"rip {i}" for i in range(66)), "fund", f"fundt {f64(0.99)}", "curvs", "use k1", "curvs", "cstat"]))  # fmt: skip
        L.append(self.smp(w, ["fund", "fundv 3 0", "fundv 3 -2", "rip 3", "fundv 3 5", "curvs"]))
        # curvature values: all equal, two values, none above 0, special ones
        for v1 in ([1.5] * 66, [0.0, 1.0] * 33, [-1.0 - i for i in range(66)], [math.nan, *[1.0, 2.0] * 32, 3.0], [math.inf, *[1.0, 2.0] * 32, 3.0], [1e30, *[1.0, 2.0] * 32, 3.0]):  # fmt: skip
            for op in ("curvhist " + f32(0.999), "curvhist " + f32(0.5), "curvnorm 0", "curvnorm 1", "curvnorm 2", "curvzero", "curvavg 2", "curvmed 1", "curvlow 1", "curvhigh 1", "curvscale " + f32(2.0)):  # fmt: skip
                L.append(self.smp(w, [f"curv {self.one(v1)}", op, "curvs", "cstat"]))
        # faces turned round
        k4: Mesh = (w[0], [(a, c, b) if i % 7 == 0 else (a, b, c) for i, (a, b, c) in enumerate(w[1])])  # fmt: skip
        L.append(self.smp(k4, ["kind 4", "metric", "markneg 3", "marks", "use negative", "curvs", "ripneg", "fund", "curvs"]))  # fmt: skip
        return [Batch("scrules", "scrules", L, both=CURVED)]

    def screal(self) -> list[Batch]:
        """The recorded heads: the curvature programs' and the sphere program's own steps."""
        L = []
        for sub in self.subjects():
            for hemi in ("lh", "rh"):
                for n, ops in (
                    ("white", ["nsize 2", "seed 1234", "fund", "curvs"]),
                    ("inflated", ["nsize 2", "seed 1234", "sampled 10 10", "lists", f"fundt {f64(0.999)}", "curvs", "use gauss", "curvhist " + f32(0.999), "curvavg 5", "curvnorm 0", "curvs"]),
                    ("smoothwm", ["nsize 3", "seed 1234", "sampled 7 8", "lists", "discrete 0", "curvs"]),
                ):  # fmt: skip
                    if hemi == "rh" and n != "white":  # a minute each
                        continue
                    f = f"{hemi}.{n}"
                    steps = sum(len([w for w in o.split() if w in STEPS]) for o in ops)
                    L.append(f"@600 {SIDE}smp hash 1 {xs(f)} @{sub / 'surf' / f} {xs(f)} 1 {steps} {' '.join(ops)}".rstrip())  # fmt: skip
        return [Batch("screal", "screal", L, guards=False)]

    @staticmethod
    def p3(p: Sequence[float], wide: bool = False) -> str:
        return " ".join((f64 if wide else f32)(x) for x in p)

    def about(self, r: random.Random, v: list[V3], span: float) -> list[float]:
        """A point near the surface: a vertex moved, the middle of two, or anywhere about."""
        a, b = r.choice(v), r.choice(v)
        q = r.random()
        if q < 0.2:
            return list(a)
        if q < 0.6:
            return [x + r.gauss(0, span / 10) for x in a]
        if q < 0.8:
            return [(x + y) / 2 for x, y in zip(a, b, strict=True)]
        return [x + r.uniform(-2 * span, 2 * span) for x in a]

    def stnear(self) -> list[Batch]:
        """The closest vertices and faces of a point."""
        r = random.Random(f"{self.seed}-stnear")
        L = []
        for _ in range(240):
            m = self.larger(r)
            span = max(max(p[i] for p in m[0]) - min(p[i] for p in m[0]) for i in range(3))
            verts = r.random() < 0.5
            ops = []
            if r.random() < 0.08:
                ops += [f"rip {r.randrange(len(m[0]))}" for _ in range(2)]
            res = r.choice([1.0, span / 20, span / 8, span / 3, 2.0])
            if r.random() < 0.2:
                ops.append(f"save {r.choice([0, 3])}")
                ops.append(f"table {int(verts)} {r.choice([0, 3])} {f32(res)}")
            else:
                ops.append(f"table {int(verts)} 4 {f32(res)}")
            for _ in range(r.choice([4, 8, 12])):
                p = self.about(r, m[0], span)
                most = r.choice([1000.0, 1000.0, span / 10, res / 2, 2 * res, 4.0, 8.0])
                shells = r.choice([-1, -1, 0, 1, 2, 3, 4, 8])
                if verts:
                    ops.append(r.choice([f"nearv {self.p3(p, True)} {f64(most)} {shells}", f"nearv {self.p3(p, True)} {f64(most)} {shells}",
                                         f"near1 {self.p3(p)}", f"nearset {self.p3(p)}", f"nearany {self.p3(p)} {r.choice([0, 1])}"]))  # fmt: skip
                else:
                    if most == 1000.0 and shells == -1:  # it would look at 8e9 voxels
                        shells = 8
                    ops.append(r.choice([f"nearf {self.p3(p, True)} {f64(most)} {shells} {r.choice([0, 1, 1, -1])}", f"nearf {self.p3(p, True)} {f64(most)} {shells} 1",
                                         f"brute {self.p3(p)} 4", f"bucket {self.p3(p)}"]))  # fmt: skip
            L.append(self.smp(m, ops))
        # without the guard allocator: a table of many lists runs into its limit of memory maps
        return [Batch("stnear", "stnear", L, guards=False, both=TABLED)]

    def sthits(self) -> list[Batch]:
        """Faces that meet, on surfaces with folds: tested, marked, after a move, on the sphere."""
        r = random.Random(f"{self.seed}-sthits")
        L = []
        for _ in range(240):
            m = self.larger(r)
            v = [list(p) for p in m[0]]
            span = max(max(p[i] for p in v) - min(p[i] for p in v) for i in range(3))
            for _ in range(r.choice([0, 1, 1, 2, 4])):
                i, f = r.randrange(len(v)), r.choice(m[1])
                a, b = m[0][f[0]], m[0][f[1]]
                v[i] = [(x + y) / 2 + r.gauss(0, span / 30) for x, y in zip(a, b, strict=True)]
            ops = [f"pos {self.pts([(p[0], p[1], p[2]) for p in v])}"]
            res = r.choice([1.0, 1.0, span / 10, span / 3])
            q = r.random()
            if q < 0.35:
                ops += [f"table 0 4 {f32(res)}", "hitall"]
                for _ in range(r.choice([1, 3, 5])):
                    d = [r.gauss(0, span / r.choice([5, 20, 100])) for _ in range(3)]
                    ops.append(f"step {r.randrange(len(v))} {self.p3(d)}")
            elif q < 0.6:
                ops += [f"table 0 4 {f32(res)}"]
                i = r.randrange(len(v))
                ops.append(f"unlist {i}")
                v[i] = [x + r.gauss(0, span / 10) for x in v[i]]
                ops += [f"pos {self.pts([(p[0], p[1], p[2]) for p in v])}", f"list {i}", "hitall", *(f"bucket {self.p3(self.about(r, m[0], span))}" for _ in range(4))]  # fmt: skip
            elif q < 0.75:
                ops += [f"markhits {r.choice([0, 1])}", "marks", f"selfhit {f32(res)}"]
            else:
                b = self.ball(r, m, r.choice([1.0, 10.0, 100.0]))
                n = len(m[1])
                ops = ["kind 4", f"pos {self.pts(b)}", "save 3", "metric", f"table 0 4 {f32(r.choice([1.0, 1.0, 2.0]))}", *(f"over {r.randrange(n)}" for _ in range(r.choice([2, 6])))]  # fmt: skip
            L.append(self.smp(m, ops))
        return [Batch("sthits", "sthits", L, guards=False, both=TABLED)]

    def strules(self) -> list[Batch]:
        """Fixed cases of the table and its searches, and pairs of triangles."""
        L = []
        o66 = split(split(OCTA))
        w: Mesh = ([(20.0 * p[0], 20.0 * p[1], 16.0 * p[2]) for p in o66[0]], o66[1])
        at, near = self.p3((19.0, 0.5, 0.25)), self.p3((19.0, 0.5, 0.25), True)
        k = f64(1000.0)
        # the resolution and the set of positions
        for res in (0.0, -1.0, math.nan, math.inf, 0.25, 1.0, 5.0, 100.0, 5000.0):
            for kind in (0, 1):
                L.append(self.smp(w, [f"table {kind} 4 {f32(res)}", f"bucket {at}", f"near{'v' if kind else 'f'} {near} {k} 3{'' if kind else ' 1'}"]))  # fmt: skip
        for which in range(-1, 12):
            L.append(self.smp(w, [f"table 0 {which} {f32(5.0)}", f"bucket {at}"]))
            L.append(self.smp(w, [f"table 1 {which} {f32(5.0)}", f"bucket {at}"]))
        # the limits of the search, with both kinds
        for most in (-1.0, 0.0, 0.5, 1.0, 2.5, 7.0, 30.0, 1000.0, 1e9, math.nan, math.inf):
            for shells in (-1, 0, 1, 3, 9):
                L.append(self.smp(w, [f"table 1 4 {f32(1.0)}", f"nearv {near} {f64(most)} {shells}", f"nearv {self.p3((0.0, 0.0, 3.0), True)} {f64(most)} {shells}"]))  # fmt: skip
                if most != math.inf and not (most > 30 and shells == -1):
                    L.append(self.smp(w, [f"table 0 4 {f32(1.0)}", f"nearf {near} {f64(most)} {shells} 1", f"nearf {near} {f64(most)} {shells} 0"]))  # fmt: skip
        # points on a voxel's middle, far away, not finite; a table of the other kind
        for p in ((19.5, 0.5, 0.5), (20.0, 0.0, 0.0), (-20.0, 0.0, 0.0), (999.5, 0.0, 0.0), (1000.0, 0.0, 0.0), (-1000.5, 5.0, 0.0), (5000.0, 0.0, 0.0), (1e12, 0.0, 0.0), (math.nan, 0.0, 0.0), (math.inf, 0.0, 0.0)):  # fmt: skip
            L.append(self.smp(w, [f"table 1 4 {f32(1.0)}", f"nearv {self.p3(p, True)} {k} 5", f"near1 {self.p3(p)}"]))  # fmt: skip
            L.append(self.smp(w, [f"table 1 4 {f32(1.0)}", f"nearset {self.p3(p)}", f"nearany {self.p3(p)} 0", f"nearany {self.p3(p)} 1"]))  # fmt: skip
            L.append(self.smp(w, [f"table 0 4 {f32(1.0)}", f"nearf {self.p3(p, True)} {k} 5 1", f"bucket {self.p3(p)}", f"brute {self.p3(p)} 4"]))  # fmt: skip
        for op in (f"near1 {at}", f"nearset {at}", f"nearany {at} 1", f"nearv {near} {k} 3"):
            L.append(self.smp(w, [f"table 0 4 {f32(1.0)}", op]))
        for op in (f"nearf {near} {k} 3 1", "hits 3", "unlist 3", "list 3", f"step 3 {at}"):
            L.append(self.smp(w, [f"table 1 4 {f32(1.0)}", op]))
        L.append(self.smp(w, [f"table 0 0 {f32(1.0)}", f"step 3 {at}"]))
        # everything ripped; no overlap, a point for a surface; the holes
        L.append(self.smp(w, [*(f"rip {i}" for i in range(66)), f"table 1 4 {f32(1.0)}", f"nearv {near} {k} 3", f"near1 {at}", f"nearany {at} 1"]))  # fmt: skip
        L.append(self.smp(w, ["ripf 3", f"table 0 4 {f32(1.0)}", "hits 3", "hits 4", "markhits 1", "marks"]))  # fmt: skip
        L.append(self.smp(w, ["markhits 0", "marks", "markhits 1", "marks", "hitall"][:4]))
        L.append(self.smp(w, [f"pos {self.pts([(1.0, 1.0, 1.0)] * 66)}", f"table 0 4 {f32(1.0)}", f"bucket {self.p3((1.0, 1.0, 1.0))}", "hitall", "markhits 1", "marks"]))  # fmt: skip
        flat: list[V3] = [(p[0], p[1], 0.0) for p in w[0]]
        L.append(self.smp(w, [f"pos {self.pts(flat)}", f"table 0 4 {f32(1.0)}", "hitall", "markhits 1", "marks", f"selfhit {f32(1.0)}"]))  # fmt: skip
        L.append(self.smp(w, ["kind 4", "save 3", f"table 0 4 {f32(1.0)}", *(f"over {i}" for i in range(0, 128, 16)), f"table 1 4 {f32(1.0)}", "over 1"]))  # fmt: skip
        # pairs of triangles: anywhere, in one plane, touching, one inside the other, a corner on the other's plane
        r = random.Random("strules-tri")
        for j in range(12):
            tris = []
            for _ in range(25):
                p = [[r.randint(-2, 2) * 0.5 for _ in range(3)] for _ in range(6)]
                if j % 4 == 1:
                    p = [[x[0], x[1], 0.25] for x in p]
                elif j % 4 == 2:
                    p = [[y + r.gauss(0, 1e-3) for y in x] for x in p]
                elif j % 4 == 3:
                    p[3 + r.randrange(3)] = list(p[r.randrange(3)])
                tris.append("tri " + " ".join(f64(y) for x in p for y in x))
            L.append(self.smp(TETRA, tris))
        return [Batch("strules", "strules", L, both=TABLED)]

    def streal(self) -> list[Batch]:
        """The recorded heads: closest vertices and faces of a surface's own points on another, and the faces that meet."""
        L = []
        r = random.Random("streal")
        for sub in self.subjects():
            for hemi in ("lh", "rh"):
                f = f"{hemi}.white"
                pts = [[r.uniform(-60, 60), r.uniform(-90, 60), r.uniform(-40, 70)] for _ in range(40)]  # fmt: skip
                for ops in (
                    [f"table 1 4 {f32(3.0)}", *(f"nearany {self.p3(p)} 1" for p in pts), *(f"nearv {self.p3(p, True)} {f64(1000.0)} 5" for p in pts)],
                    [f"table 0 4 {f32(2.0)}", *(f"nearf {self.p3(p, True)} {f64(8.0)} 8 1" for p in pts), *(f"bucket {self.p3(p)}" for p in pts)],
                    ["markhits 1", "marks"],
                ):  # fmt: skip
                    L.append(f"@600 {SIDE}smp hash 1 {xs(f)} @{sub / 'surf' / f} {xs(f)} 1 {len(ops)} {' '.join(ops)}")  # fmt: skip
                f = f"{hemi}.sphere"
                ops = ["kind 4", "save 3", f"table 0 4 {f32(1.0)}", *(f"over {r.randrange(150000)}" for _ in range(40))]  # fmt: skip
                L.append(f"@600 {SIDE}smp hash 1 {xs(f)} @{sub / 'surf' / f} {xs(f)} 1 {len(ops)} {' '.join(ops)}")  # fmt: skip
        return [Batch("streal", "streal", L, guards=False)]

    # -- §172: one number per vertex, annotations, GIFTI surfaces ------------------------------------------

    @staticmethod
    def values(r: random.Random, n: int, odd: float = 0.0) -> list[float]:
        v = [round(r.gauss(0, 2), r.choice([2, 4])) for _ in range(n)]
        if r.random() < odd:
            v[r.randrange(n)] = r.choice([math.nan, math.inf, -math.inf, -0.0, 1e30, 1e-40])
        return v

    @staticmethod
    def new(v: list[float], nf: int, n: int | None = None, per: int = 1) -> bytes:
        return b"\xff\xff\xff" + i4(len(v) if n is None else n, nf, per) + f4(*v)

    @staticmethod
    def old(v: list[float], nf: int, n: int | None = None) -> bytes:
        return i3(len(v) if n is None else n, nf) + b"".join(struct.pack(">h", max(-32768, min(32767, round(100 * x) if math.isfinite(x) else 7))) for x in v)  # fmt: skip

    def asc(self, m: Mesh, v: list[float]) -> bytes:
        return "".join(f"{i:03d} {p[0]:.5f} {p[1]:.5f} {p[2]:.5f} {x:.5f}\n" for i, (p, x) in enumerate(zip(m[0], v, strict=True))).encode()  # fmt: skip

    def vtk(self, m: Mesh, v: list[float], n: int | None = None) -> bytes:
        k = len(m[0])
        return ("# vtk DataFile Version 1.0\nvtk output\nASCII\nDATASET POLYDATA\n" f"POINTS {k} float\n" + "".join(f"{p[0]:.9f}  {p[1]:.9f}  {p[2]:.9f}\n" for p in m[0])
                + f"POLYGONS {len(m[1])} {4 * len(m[1])}\n" + "".join(f"3 {a} {b} {c} \n" for a, b, c in m[1])
                + f"POINT_DATA {k if n is None else n}\nFIELD FieldData 1\ncurv 1 {k} double\n" + "".join(f"{x:.9f}\n" for x in v)).encode()  # fmt: skip

    def shape(self, r: random.Random, v: list[float], intent: str = "SHAPE") -> bytes:
        k = r.choice(["FLOAT32", "FLOAT32", "FLOAT64", "INT32", "INT16", "UINT8"])
        w = v if k.startswith("FLOAT") else [abs(int(x)) if math.isfinite(x) else 3 for x in v]
        code = r.choice(["GZipBase64Binary", "GZipBase64Binary", "Base64Binary", "ASCII"])
        if code == "ASCII":
            w = [x if math.isfinite(x) else 1.5 for x in w]
        d = (len(v),) if r.random() < 0.7 else (len(v), 1)
        return gii([darray(intent, w, d, k, code, r.choice(["", tag("Name", "lh.curv"), tag("ShapeDataType", "Area")]), endian=r.choice(["LittleEndian"] * 4 + ["BigEndian"]))])  # fmt: skip

    CURVS = ("curv", "lh.curv", "sulc", "surf/lh.thickness", "surf/rh.area", "curv.pial", "x", "lh.a.b", "lh", "rh.x")  # fmt: skip

    def curvfile(self, r: random.Random, m: Mesh, odd: float = 0.06) -> tuple[str, bytes]:
        """A file's name ending and bytes: one of the forms, now and then with a fault."""
        n, nf = len(m[0]), len(m[1])
        v = self.values(r, n, odd)
        q = r.random()
        wrong = n + r.choice([-1, 1, 5]) if r.random() < odd else None
        if q < 0.45:
            e, b = "", self.new(v, nf, wrong, r.choice([1] * 20 + [0, 3]))
        elif q < 0.55:
            e, b = "", self.old(v, nf, wrong)
        elif q < 0.75:
            k = r.choice([3, 3, 3, 0, 1, 4])
            w = v if k == 3 else [abs(int(x)) if math.isfinite(x) else 2 for x in v]
            f = r.choice([1, 1, 1, 2])
            dims = (1, n, 1, f) if r.random() < 0.2 else (n if wrong is None else wrong, 1, 1, f)
            w = (w * (f + 2))[: dims[0] * dims[1] * f]
            e, b = r.choice([(".mgh", mgh(w, k, dims)), (".mgz", gzip.compress(mgh(w, k, dims), mtime=0))])  # fmt: skip
        elif q < 0.84:
            e, b = ".asc", self.asc(m, [x if math.isfinite(x) else 1.0 for x in v])
        elif q < 0.93:
            e, b = ".gii", self.shape(r, v)
        else:
            e, b = ".vtk", self.vtk(m, [x if math.isfinite(x) else 1.0 for x in v], wrong)
        if r.random() < odd and e != ".mgz":
            b = b[: r.randrange(len(b))]
        return e, b

    def scrd(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-scrd")
        L = []
        for _ in range(260):
            m = self.mesh(r)
            h = r.choice(["lh", "lh", "rh"])
            e, b = self.curvfile(r, m)
            n = r.choice(self.CURVS) + e
            at = n if "/" in n else f"surf/{n}" if n[:3] in ("lh.", "rh.") else f"surf/{h}.{n}"
            if r.random() < 0.05:
                at = "surf/other"
            env = SIDE + r.choice([""] * 12 + ["+env=FS_POSIX=1 ", "+env=MRIS_READVAL_FRAME=1 ", "+env=FS_LEAVE_NANS=1 "])  # fmt: skip
            f = r.choice([-1] * 8 + [0, 1, 2])
            L.append(f"{env}crd {files((f'surf/{h}.white', tri(m, tail())), (at, b))} {xs(f'surf/{h}.white')} {xs(n)} {f}")  # fmt: skip
        return [Batch("scrd", "scrd", L, both=VALUES)]

    def scwr(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-scwr")
        L = []
        for _ in range(160):
            m = self.mesh(r)
            h = r.choice(["lh", "rh", "both", "x"])
            v = self.values(r, len(m[0]), 0.1)
            n = r.choice(self.CURVS) + r.choice(["", "", "", "", ".mgh", ".mgz", ".asc", ".gii", ".vtk", ".nii"])  # fmt: skip
            had: list[tuple[str, bytes]] = []
            env = SIDE + WHEN
            if r.random() < 0.1:
                had = [(f"surf/{n}.gii" if "/" not in n else f"{n}.gii", b"g")]
            elif r.random() < 0.12:
                env += "+env=FS_GII=.gii "
            elif r.random() < 0.08:
                env += "+env=FS_POSIX=1 "
            c = r.choice(["null", "null", xs("lh.thickness"), xs("a.curv.area")])
            L.append(f"{env}cwr {files((f'surf/{h}.white', tri(m, tail())), *had)} {xs(f'surf/{h}.white')} {xs(struct.pack(f'<{len(v)}f', *v))} {xs(n)} {c}")  # fmt: skip
        return [Batch("scwr", "scwr", L, both=VALUES)]

    def svec(self) -> list[Batch]:
        """The curvatures as an array, and a surface's values (§58, §124.4, §124.5)."""
        r = random.Random(f"{self.seed}-svec")
        L = []
        for _ in range(200):
            m = self.mesh(r)
            nv, nf = len(m[0]), len(m[1])
            n = r.choice(["curv", "lh.curv", "surf/lh.v", "x"])
            c = r.choice(["cvv", "cvw", "vrd", "vrd", "vrd"])
            q = r.random()
            v = self.values(r, nv, 0.05)
            if q < 0.35 or c != "vrd":
                wrong = nv + 1 if r.random() < 0.08 else None
                b = self.new(v, nf, wrong, r.choice([1] * 12 + [2])) if r.random() < 0.6 else self.old(v, nf, wrong)  # fmt: skip
            elif q < 0.55:
                n += ".mgh"
                f = r.choice([1, 2])
                b = mgh((v * f)[: nv * f], 3, (nv if r.random() < 0.9 else nv + 1, 1, 1, f))
            else:  # a w file: vertices named one by one
                n += r.choice([".w", ".w", ""])
                some = [(i if r.random() < 0.97 else nv + 3, x) for i, x in enumerate(v) if r.random() < 0.8]  # fmt: skip
                b = b"\0\0" + i3(len(some)) + b"".join(i3(i) + f4(x) for i, x in some)
            if r.random() < 0.05:
                b = b[: r.randrange(len(b))]
            at = n if "/" in n else n if c == "vrd" else f"surf/{n}" if "." in n else f"surf/lh.{n}"
            tail_ = f" {r.choice([-1, -1, 0, 1])}" if c == "vrd" else ""
            L.append(f"{SIDE}{c} {files(('surf/lh.white', tri(m, tail())), (at, b))} {xs('surf/lh.white')} {xs(n)}{tail_}")  # fmt: skip
        return [Batch("svec", "svec", L, both=VALUES)]

    # GIFTI surfaces

    def gsurf(self, r: random.Random, m: Mesh, odd: float = 0.0) -> list[str]:
        """The two arrays of a surface."""
        nv, nf = len(m[0]), len(m[1])
        meta = r.choice(["", tag("AnatomicalStructurePrimary", r.choice(["CortexLeft", "CortexRight", "Cortex"]))])  # fmt: skip
        if r.random() < 0.6:
            drop = r.randrange(19) if r.random() < 0.15 else -1
            names = ["VolGeomFname", "VolGeomWidth", "VolGeomHeight", "VolGeomDepth", *(f"VolGeom{x}" for x in ("Xsize", "Ysize", "Zsize", "X_R", "X_A", "X_S", "Y_R", "Y_A", "Y_S", "Z_R", "Z_A", "Z_S", "C_R", "C_A", "C_S"))]  # fmt: skip
            size = r.choice(["1.000000", "0.800000"])
            vals = ["orig.mgz", "256", "256", "256", size, size, size, "-1.000000", "0.000000", "0.000000", "0.000000", "0.000000", "-1.000000", "0.000000", "1.000000", "0.000000",
                    *(f"{r.uniform(-40, 40):.6f}" for _ in range(3))]  # fmt: skip
            meta += "".join(tag(a, b) for i, (a, b) in enumerate(zip(names, vals, strict=True)) if i != drop)  # fmt: skip
        if r.random() < 0.3:
            meta += tag("SurfaceCenterX", "1.500000") + tag("TAG_GROUP_AVG_SURFACE_AREA", "91234.5")
        if r.random() < 0.3:
            k = r.choice([1, 2, 3])
            meta += tag("NUM_TAG_CMDLINE", str(k)) + "".join(tag(f"TAG_CMDLINE#{i}", f"mris_x {i}") for i in range(k - (r.random() < 0.2)))  # fmt: skip
        spaces = r.choice([("UNKNOWN", "SCANNER_ANAT"), ("SCANNER_ANAT", "UNKNOWN"), ("UNKNOWN", "TALAIRACH"), ("UNKNOWN", "UNKNOWN"), None])  # fmt: skip
        x = "" if spaces is None else (f"<CoordinateSystemTransformMatrix><DataSpace><![CDATA[NIFTI_XFORM_{spaces[0]}]]></DataSpace><TransformedSpace><![CDATA[NIFTI_XFORM_{spaces[1]}]]></TransformedSpace>"
                                       f"<MatrixData>{' '.join(f'{v:.6f}' for v in (1, 0, 0, 5.25, 0, 0.9, 0.1, -3, 0, -0.1, 1.1, 2, 0, 0, 0, 1))}</MatrixData></CoordinateSystemTransformMatrix>")  # fmt: skip
        xyz = [c for p in m[0] for c in p]
        idx = [i for q in m[1] for i in q]
        o = r.choice(["RowMajorOrder"] * 4 + ["ColumnMajorOrder"])
        if o == "ColumnMajorOrder":
            xyz = [p[k] for k in range(3) for p in m[0]]
        if r.random() < odd:
            idx[r.randrange(len(idx))] = r.choice([-1, nv, nv + 9])
        code = [r.choice(["GZipBase64Binary", "GZipBase64Binary", "Base64Binary", "ASCII"]) for _ in range(2)]  # fmt: skip
        a = darray("POINTSET", xyz, (nv, 3), r.choice(["FLOAT32"] * 4 + ["FLOAT64"]), code[0], meta, x, o, r.choice(["LittleEndian"] * 5 + ["BigEndian"]))  # fmt: skip
        b = darray("TRIANGLE", idx, (nf, 3), "INT32", code[1], r.choice(["", tag("TopologicalType", "Closed")]))  # fmt: skip
        return [a, b] if r.random() < 0.8 else [b, a]

    LABELS = ((0, "unknown", (25, 5, 25)), (1, "a b", (25, 100, 40)), (2, "c", (125, 100, 160)), (7, "d", (100, 25, 0)))  # fmt: skip

    def ltable(self, r: random.Random, colours: bool = True) -> str:
        out = "<LabelTable>"
        for k, n, c in self.LABELS:
            rgb = " ".join(f'{w}="{x / 255:.6g}"' for w, x in zip(("Red", "Green", "Blue"), c, strict=True)) + ' Alpha="1"' if colours else ""  # fmt: skip
            out += f'<Label Key="{k}" {rgb}><![CDATA[{n}]]></Label>'
        return out + "</LabelTable>"

    def sgii(self) -> list[Batch]:
        r = random.Random(f"{self.seed}-sgii")
        L = []
        for _ in range(240):
            m = self.mesh(r)
            nv = len(m[0])
            a = self.gsurf(r, m, 0.05)
            labels = "<LabelTable/>"
            q = r.random()
            if q < 0.2:
                a.append(darray("SHAPE", self.values(r, nv), (nv,), "FLOAT32"))
            elif q < 0.35:
                labels = self.ltable(r, r.random() < 0.8)
                a.append(darray("LABEL", [r.choice([0, 1, 2, 7, 3]) for _ in range(nv)], (nv,), "INT32", r.choice(["ASCII", "GZipBase64Binary"])))  # fmt: skip
            elif q < 0.45:
                a.append(darray("TTEST", self.values(r, nv), (nv,), "FLOAT32"))
            elif q < 0.5:
                a.append(darray("RGBA_VECTOR", [r.choice([0.0, 0.25, 0.5, 1.0]) for _ in range(4 * nv)], (nv, 4), "FLOAT32"))  # fmt: skip
            elif q < 0.55:
                a = a[: r.choice([0, 1])]
            elif q < 0.6:
                a.append(darray("SHAPE", self.values(r, nv + 1), (nv + 1,), "FLOAT32"))
            g = gii(
                a, labels, r.choice([' Version="1.0"'] * 9 + [' Version="1"', ' Version="2.0"'])
            )
            if r.random() < 0.04:
                g = g[: r.randrange(min(200, len(g) - 1), len(g))]
            n = r.choice(["surf/lh.x.gii", "lh.white.surf.gii", "surf/rh.pial.gii", "X.GII"])
            if r.random() < 0.7:
                L.append(f"{SIDE}srd {files((n, g))} {xs(n)} {r.choice([0, 1])}")
            else:
                L.append(f"{SIDE}{WHEN}srr {files((n, g))} {xs(n)} 1 {xs(r.choice(['lh.out', 'rh.out.gii', 'out.asc']))}")  # fmt: skip
        return [Batch("sgii", "sgii", L, both=VALUES, guards=False)]

    def sgwr(self) -> list[Batch]:
        """Surfaces written as GIFTI, and read back; other formats read back."""
        r = random.Random(f"{self.seed}-sgwr")
        L = []
        for _ in range(160):
            m = self.mesh(r)
            valid = int(r.random() < 0.75)
            env = f"{SIDE}{WHEN}"
            if r.random() < 0.5:
                tal = "null"
                if not valid and r.random() < 0.5:
                    tal = " ".join(
                        ["4", "4", *(f32(round(r.uniform(-2, 2), 3)) for _ in range(16))]
                    )
                s = surf(m, r.choice([3, 3, 0]), r.choice([0, 0, 1]), self.geo(r, valid), r.choice([0.0, 0.0, 91234.5]), tuple(["mris_x a", ""][: r.randrange(3)]), tal, r.choice([0, 1, 2]),
                         r.choice(["lh.white", "surf/rh.pial", "lh.inflated", "x.sphere", "lh.graymid", "", "lh.pial-outer-smoothed"]))  # fmt: skip
                L.append(f"{env}swr {files(('surf/', b''))} {s} {xs(r.choice(['lh.out.gii', 'surf/rh.o.gii', 'x.gii']))}")  # fmt: skip
            else:
                n = r.choice(["surf/lh.white", "surf/rh.pial", "x"])
                L.append(f"{env}srr {files((n, tri(m, tail(r, r.choice([0, 1]) if valid else 0, valid, ('a b',)))))} {xs(n)} {r.choice([0, 1])} {xs(r.choice(['lh.o.gii', 'surf/rh.o.gii', 'lh.o.gii', 'o.asc', 'o.vtk', 'o.stl', 'o.geo', 'o.tri']))}")  # fmt: skip
        return [Batch("sgwr", "sgwr", L, both=VALUES, guards=False)]

    # annotations

    TABLE = tuple((k, n, (*c, 0)) for k, n, c in LABELS)

    def ct(self, r: random.Random) -> str:
        """A colour table given (the fs.volume probe's encoding), or none."""
        if r.random() < 0.75:
            return "null"
        e = " ".join(f"1 {xs(n)} {c[0]} {c[1]} {c[2]} 255 {f32(c[0] / 255)} {f32(c[1] / 255)} {f32(c[2] / 255)} {f32(1.0)} -1 0" for _, n, c in self.LABELS[:3])  # fmt: skip
        return f"3 {xs('given.txt')} 2 0 {xs('')} {e} null"

    def colours(self, r: random.Random, n: int) -> list[int]:
        c = [a + 256 * b + 65536 * d for _, _, (a, b, d) in self.LABELS] + [0, 77]
        return [r.choice(c) for _ in range(n)]

    def sand(self) -> list[Batch]:
        """Annotations read (§124.8 to §124.10, §107)."""
        r = random.Random(f"{self.seed}-sand")
        L = []
        for _ in range(200):
            m = self.mesh(r)
            nv = len(m[0])
            h = r.choice(["lh", "rh"])
            q = r.random()
            c = self.colours(r, nv)
            if q < 0.6:
                e = r.choice([".annot", ".annot", ""])
                v = [(i, x) for i, x in enumerate(c)]
                if r.random() < 0.1:
                    v[r.randrange(nv)] = (r.choice([nv, nv + 5, -1]), 5)
                if r.random() < 0.15:
                    r.shuffle(v)
                t = None if r.random() < 0.15 else ctable(self.TABLE, r.choice([-2, -2, -2, 1]))
                b = annot(v, t, r.choice([None] * 15 + [nv - 1, nv + 1]), r.choice([1] * 12 + [2]))
                if r.random() < 0.05:
                    b = b[: r.randrange(len(b))]
            elif q < 0.8:
                e = ".gii"
                b = gii([darray("LABEL", [r.choice([0, 1, 2, 7, 3]) for _ in range(nv)], (nv,), "INT32")], self.ltable(r))  # fmt: skip
            else:
                e = r.choice([".mgh", ".mgz"])
                t = i4(1) + ctable(self.TABLE) if r.random() < 0.8 else b""  # fmt: skip
                w = nv if r.random() < 0.9 else nv + 2
                b = mgh([float(r.choice([0, 1, 2, 7, 3])) for _ in range(w)], 1, None, 257, f4(0, 0, 0, 0, 0) + t)  # fmt: skip
                b = gzip.compress(b, mtime=0) if e == ".mgz" else b
            n = r.choice(["aparc", "x", "aparc.a2009s"]) + e
            at = f"label/{h}.{n}" + ("" if e else ".annot")
            if r.random() < 0.15:
                n = at
            elif r.random() < 0.1:
                n = f"{h}.{n}"
            L.append(f"{SIDE}ard {files((f'surf/{h}.white', tri(m, tail())), (at, b))} {xs(f'surf/{h}.white')} {xs(n)} {r.choice([-1, -1, -1, 0])} {self.ct(r)}")  # fmt: skip
        return [Batch("sand", "sand", L, both=VALUES)]

    def sanw(self) -> list[Batch]:
        """Annotations written (§124.11, §109.4)."""
        r = random.Random(f"{self.seed}-sanw")
        L = []
        for _ in range(120):
            m = self.mesh(r)
            nv = len(m[0])
            h = r.choice(["lh", "rh", "x"])
            n = r.choice(["aparc", "aparc.annot", f"{h}.aparc.annot", "label/lh.b.annot", "a.gii", "a.mgz", "a.mgh"])  # fmt: skip
            t = self.ct(r)
            t = self.ct(r) if t == "null" else t
            t = self.ct(r) if t == "null" else t
            c = self.colours(r, nv)
            env = SIDE + WHEN + r.choice([""] * 9 + ["+env=FS_GII=.gii ", "+env=FS_POSIX=1 "])
            L.append(f"{env}awr {files((f'surf/{h}.white', tri(m, tail())), ('label/', b''))} {xs(f'surf/{h}.white')} {xs(struct.pack(f'<{nv}i', *c))} {t} {xs(n)} {r.choice([1, 1, 1, 0])}")  # fmt: skip
        return [Batch("sanw", "sanw", L, both=VALUES)]

    def svreal(self) -> list[Batch]:
        """The recorded heads' own files, as hashes: read, and written again."""
        L = []
        for sub in self.subjects():
            for hemi in ("lh", "rh"):
                s = f"{xs(f'surf/{hemi}.white')} @{sub / 'surf' / f'{hemi}.white'}"
                for n in ("curv", "sulc", "thickness", "area", "jacobian_white", "avg_curv"):
                    f = f"surf/{hemi}.{n}"
                    L.append(f"@60 {SIDE}crd hash 2 {s} {xs(f)} @{sub / f} {xs(f'surf/{hemi}.white')} {xs(n)} -1")  # fmt: skip
                for n in ("aparc", "aparc.a2009s"):
                    f = f"label/{hemi}.{n}.annot"
                    L.append(f"@60 {SIDE}ard hash 2 {s} {xs(f)} @{sub / f} {xs(f'surf/{hemi}.white')} {xs(f'{n}.annot')} -1 null")  # fmt: skip
                L.append(f"@60 {SIDE}{WHEN}srr hash 1 {s} {xs(f'surf/{hemi}.white')} 1 {xs('lh.o.surf.gii')}")  # fmt: skip
        return [Batch("svreal", "svreal", L, guards=False)]

    # -- the recorded heads' own surfaces ----------------------------------------------------------------

    HEADS = ("ds000005-sub-01", "ds005454-sub-16")
    NAMES = (
        "orig.nofix",
        "orig",
        "smoothwm",
        "inflated",
        "sphere",
        "sphere.reg",
        "white",
        "pial.T1",
    )

    def subjects(self) -> list[Path]:
        """The recorded heads' folders (read only)."""
        here = HERE.parents[2]
        ws = next(p for p in (here, *here.parents) if (p / "oracles" / "freesurfer-8.2.0").is_dir())
        runs = ws / "oracles" / "freesurfer-8.2.0" / "runs"
        return [
            next(
                p
                for p in sorted((runs / f"{h}-classic-1thread" / "subjects").iterdir())
                if (p / "surf").is_dir() and p.name != "fsaverage"
            )
            for h in self.HEADS
        ]

    def sreal(self) -> list[Batch]:
        L = []
        for sub in self.subjects():
            for hemi in ("lh", "rh"):
                for n in self.NAMES:
                    f = f"{hemi}.{n}"
                    L.append(f"@60 {SIDE}srd hash 1 {xs(f)} @{sub / 'surf' / f} {xs(f)} 1")
                f = f"{hemi}.white"
                L.append(
                    f"@60 {SIDE}{WHEN}+env=USER=me srw hash 1 {xs(f)} @{sub / 'surf' / f} {xs(f)} 1 {xs('lh.out')}"
                )
        return [Batch("sreal", "sreal", L, guards=False)]


#: The groups, in the order of the spec's plan
GROUPS = ["stri", "squa", "snam", "swri", "srwt", "spos", "srules", "sreal",
          "smread", "smnbr", "smkind", "smstep", "smrules", "smreal",
          "scrd", "scwr", "svec", "sgii", "sgwr", "sand", "sanw", "svreal",
          "scsamp", "scfund", "scdisc", "sccurv", "scrules", "screal", "stnear", "sthits", "strules", "streal"]  # fmt: skip


class Runner(vol.Runner):
    """The fs.volume loop's runner without address-space randomization, the batch named relatively."""

    def argv(self, prog: Path, path: Path) -> list[str]:
        return ["setarch", "-R", str(prog), "batch", os.path.relpath(path, self.work)]

    def probe_runs(self, b: vol.Batch, path: Path) -> tuple[list[bytes], list[bool]]:
        vol.licence_guard(b)
        env, name = dict(vol.BASE_ENV, **b.env), "freesurfer-surfio-probe"
        argv = self.argv(self.probe, path)
        plain = vol.parse(self._run(argv, env, b.never, name))
        others = [vol.parse(self._run(argv, dict(env, MALLOC_PERTURB_="0"), b.never, name))]
        for mode, fill in vol.GUARDS if b.guards else ():
            genv = dict(env, LD_PRELOAD=str(self.guard), MALLOC_GUARD_=mode, MALLOC_PERTURB_=fill)
            others.append(vol.parse(self._run(argv, genv, b.never, name)))
        if self.save is not None:
            self.save.mkdir(parents=True, exist_ok=True)
            for k, lines in enumerate([plain, *others]):
                (self.save / f"{b.name}.{k}.txt").write_bytes(b"".join(ln + b"\n" for ln in lines))
        return plain, [any(o[i] != plain[i] for o in others) for i in range(len(plain))]

    def candidate_run(self, cand: Path, b: vol.Batch, path: Path, mode: str) -> list[bytes]:
        vol.licence_guard(b)
        env = dict(vol.BASE_ENV, **b.env, LARMORX_UPSTREAM_DEFECTS=mode)
        p = subprocess.run(
            self.argv(cand, path), env=env, cwd=self.work, capture_output=True, timeout=7200, check=False
        )  # fmt: skip
        return vol.parse(p.stdout)


def main() -> int:
    vol.GROUPS, vol.Gen, vol.Runner = GROUPS, Gen, Runner
    vol.LICENCE_COMMANDS = vol.LICENCE_COMMANDS | LICENCE
    vol.__doc__ = __doc__
    return vol.main()


if __name__ == "__main__":
    sys.exit(main())
