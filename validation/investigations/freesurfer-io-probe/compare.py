# SPDX-License-Identifier: Apache-2.0
"""The comparison loop of ``specs/freesurfer-io.md``'s validation plans (part 1, §9; part 2, §18; part 3, §24; part 4, §33; part 5, §39; part 6, §47; part 7, §55; part 8, §64; part 9, §74; part 10, §82; part 11, §86; part 12, §89; part 13, §92; part 14, §94; part 15, §99): seeded cases of
every group, run on the probe ``fs_io_probe`` (FreeSurfer 8.2.0's file helpers, a black box) and on a
candidate program that takes the same commands (README.md beside this file), compared line by line.

    python -P compare.py list    --scratch DIR                      the cases, one line each
    python -P compare.py refs    --probe P --scratch DIR            the reference hashes per group
    python -P compare.py compare --probe P --candidate C --scratch DIR [--mode reproduce|fix]

``--groups a,b`` limits the groups (each group's cases come from its own random sequence, so a part
of the list makes the same cases); ``--seed`` (default 7) chooses the generated cases. Each group's
batch runs four times on the probe: plainly, plainly again in another process with the stack below
each call zeroed, and twice under the guard allocator (``guard_malloc.so`` beside the probe,
``LD_PRELOAD``; the fs.maths probe's): a line whose four results are not the same depends on memory
FreeSurfer did not write or does not own (**memory**, README.md). The probe's runs go through the
oracle-output cache (``oracle_cache.run``, one thread, the family ``freesurfer``) when the validation
package is importable (``PYTHONPATH=validation/src``), else directly (``--no-cache``). The candidate
runs with ``LARMORX_UPSTREAM_DEFECTS`` set to the mode. Exit status 1 when a difference is not
explained (README.md, "The comparison loop").
"""

from __future__ import annotations

import argparse
import hashlib
import itertools
import os
import random
import re
import struct
import subprocess
import sys
import zlib
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path
from typing import ClassVar

# ---- encodings (README.md, "Encodings") ------------------------------------------------------


def xs(s: str | bytes) -> str:
    b = s.encode("utf-8") if isinstance(s, str) else s
    return "x" + b.hex()


def f64(v: float) -> str:
    return struct.pack(">d", v).hex()


#: Float bit patterns: zeros, the smallest and largest numbers, infinities, quiet NaNs of both signs
#: with and without payloads, a signalling NaN, ordinary numbers.
FBITS = [
    0x00000000,
    0x80000000,
    0x00000001,
    0x7F7FFFFF,
    0x7F800000,
    0xFF800000,
    0x7FC00000,
    0xFFC00000,
    0x7FC12345,
    0x7F800001,
    0x3F800000,
    0xC0490FDB,
    0x3DCCCCCD,
]
DBITS = [
    0x0000000000000000,
    0x8000000000000000,
    0x0000000000000001,
    0x7FEFFFFFFFFFFFFF,
    0x7FF0000000000000,
    0xFFF0000000000000,
    0x7FF8000000000000,
    0xFFF8000000000000,
    0x7FF8000000012345,
    0x7FF0000000000001,
    0x3FF0000000000000,
    0xC00921FB54442D18,
    0x3FB999999999999A,
]
#: 64-bit integers around the 53-bit and 63-bit limits (FS-176) and small ones
LONGS = [
    0,
    1,
    -1,
    -3,
    255,
    2**31,
    -(2**31) - 1,
    2**53,
    2**53 + 1,
    2**53 + 3,
    -(2**53) - 1,
    2**62 + 1,
    2**63 - 1,
    -(2**63),
    -(2**63) + 1,
    0x0102030405060708,
    -0x0102030405060708,
    0x00000000000000FF,
    0x7F00000000000001,
]
#: 32-bit integers around the writers' limits
INTS = [
    0,
    1,
    -1,
    7,
    127,
    128,
    255,
    256,
    -128,
    -129,
    0x7FFF,
    0x8000,
    -0x7FFF,
    -0x8000,
    -0x8001,
    0xFFFF,
    0x10000,
    0x7FFFFF,
    0x800000,
    0xFFFFFF,
    0x1000000,
    -0x800000,
    -0x800001,
    2**31 - 1,
    -(2**31),
    123456789,
]
#: The fixture's names (README.md, "The fixture") and others
FIXTURE = ["f", "d", "d/i", "nr", "ro", "ro/x", "ln", "dln", "bad", "missing", "", ".", ".."]
NAMES_MORE = ["d/", "f/", "f/x", "missing/x", "d/i/", "ro/", "./f", "d/../f", "dln/i", "bad/x"]

C_READS = ["r1", "r2", "r3", "r4", "ri", "rl", "rd", "rf", "rs", "gf", "xi", "xf", "xd", "xs"]
Z_READS = ["z1", "z2", "z3", "z4", "zs", "zi", "zl", "zd", "zf", "zxi", "zxf", "zxd", "zxs"]
C_WRITES = ["w1", "w2", "w3", "w4", "wi", "wl", "ws", "wf", "pf", "wd"]
Z_WRITES = ["zw1", "zw2", "zw3", "zw4", "zwi", "zwl", "zws", "zwu", "zwf", "zwd"]
#: Part 2 (§18.3): the defects whose correction holds in both modes (FreeSurfer's result there is memory
#: contents, a crash or the machine's memory), and those of a number cut by the end of the file (§17.1)
BOTH2 = "FS-178,FS-180,FS-181,FS-183,FS-185,FS-187,FS-189,FS-191"
SLOT2 = "FS-49,FS-167,FS-192"
#: Part 3 (§24): the defects whose correction holds in both modes (FreeSurfer's result there is memory
#: contents, an address, a crash or a size beyond the probe's memory)
BOTH3 = "FS-200,FS-201,FS-202,FS-203,FS-204,FS-205,FS-207,FS-209,FS-211,FS-214,FS-216,FS-217,FS-219"
#: Part 4 (§33): the defects whose correction holds in both modes (FreeSurfer's result there is undefined:
#: a name past its buffers, a value written past its room, a crash)
BOTH4 = "FS-221,FS-227,FS-228"
#: part 5: lines where FreeSurfer crashes, its outcome depends on the machine's memory, or it reads memory
#: it never wrote (the candidate notes FS-245 there): allowed in both modes
BOTH5 = "FS-13,FS-229,FS-243,FS-245,FS-248"
#: part 6 (§47): lines where FreeSurfer crashes, writes past its buffers or reads memory it never wrote
#: (allowed in both modes), and those of a number cut by the end of the file (§17.1)
BOTH6 = "FS-76,FS-178,FS-249,FS-253,FS-254,FS-255,FS-256,FS-257,FS-258"
SLOT6 = "FS-49,FS-167"
#: part 7 (§55): lines where FreeSurfer reads memory it never wrote (FS-401: a value the study's files do
#: not give) or crashes (FS-403: a 2dseq shorter than the volume): allowed in both modes
BOTH7 = "FS-401,FS-403"
#: part 8 (§64): lines where FreeSurfer reads or writes outside an image's pixels (FS-405: memory
#: contents, a crash) or returns an image it freed (FS-409): allowed in both modes
BOTH8 = "FS-405,FS-409"
#: part 8's pixel formats (§56): bytes, shorts, integers, floats, doubles, RGB, RGB with a zero byte,
#: a pyramid, a complex one, and one FreeSurfer does not know
IMG_FORMATS = (0, 1, 2, 3, 6, 35, 36, 50, 4, 99)
#: part 9 (§74): lines where FreeSurfer stores a table entry outside the table (FS-413, FS-418), crashes
#: or stores outside on a broken tissue-type line (FS-414), crashes without the default table (FS-416)
#: or on an empty place (FS-417), whose outcome depends on the machine's memory (FS-420), or overflows
#: a name buffer (FS-11): allowed in both modes
BOTH9 = "FS-11,FS-413,FS-414,FS-416,FS-417,FS-418,FS-420"
#: part 10 (§82): lines where FreeSurfer writes past a label's space (FS-423) or its places (FS-424, FS-429),
#: allocates a size that depends on the machine's memory (FS-426), overflows a name buffer (FS-11, FS-427,
#: FS-430), closes a stream twice (FS-428) or removes a point outside a set (FS-431): allowed in both modes
BOTH10 = "FS-11,FS-423,FS-424,FS-426,FS-427,FS-428,FS-429,FS-430,FS-431"
#: part 11 (§86): FS-432, a name of 1,024 bytes or more for one of several volumes (FreeSurfer overflows its
#: buffer): allowed in both modes
BOTH11 = "FS-432"
#: Part 12: a given label of fewer places than the points is made larger in both modes, noted (§87)
BOTH12 = "FS-429"
#: Part 13: a volume without frames (FS-441), a chosen frame it does not have (FS-444), without slices (FS-445) or
#: without voxels while the voxel block is asked for (FS-446), a matrix tag of fewer than four rows (FS-181):
#: FreeSurfer's result is memory or a crash (§90, §91)
BOTH13 = "FS-181,FS-441,FS-444,FS-445,FS-446"
#: Part 14: the same volumes through the NIfTI writers, and a pair's name of 1,024 bytes or more (FS-451; §93, §95)
BOTH14 = "FS-181,FS-441"
#: Part 15: extender bytes the file does not have (FS-641), an ico7 pair of no frames (FS-644, a crash), and the tag
#: readers' defects of parts 2 and 6 in FreeSurfer's NIfTI extension (§97, §98)
BOTH15 = BOTH2 + "," + BOTH6 + ",FS-641,FS-644"
#: Part 19: a COR header line without its number (FS-657), a short flip line (FS-658, memory contents), a bvolume's header cut
#: (FS-662), a folder as its geometry file (FS-661, no end), a converted volume of several frames (FS-671), a Talairach transform
#: that failed to load (FS-672); a written volume without frames (FS-441; §104, §105)
BOTH19 = BOTH15 + ",FS-657,FS-658,FS-661,FS-662,FS-666,FS-669,FS-671,FS-672,FS-441"
#: Part 30: MRIreadEx of a frame below -1 (FS-1489: read outside the volume, a crash; §134)
BOTH30 = BOTH15 + ",FS-1489"
#: Part 16: a start frame that is no number (FS-645, memory contents), the ``.mat`` reader's and the pair reader's of
#: parts 5 and 15, a volume without frames written (FS-441; §101, §102)
BOTH16 = BOTH15 + "," + BOTH5 + ",FS-645,FS-441"
#: Part 33: a warp volume without its geometries (FS-855, memory contents), a grid no memory holds (FS-851), compressed data
#: damaged after the nodes (FS-854), and the MGH reader's of part 6 (§142)
BOTH33 = BOTH15 + ",FS-851,FS-854,FS-855"
#: Part 24's curvature and annotation files as volumes (§119): numbers a cut file ends, vertex numbers outside the volume
BOTH24 = BOTH15 + ",FS-49,FS-167,FS-53"
#: Part 35: TIFF pages beyond the pages read, separate planes, fields a page lacks (memory contents), a looping chain (§148)
BOTH35 = BOTH15 + ",FS-814,FS-863,FS-867,FS-871,FS-873"
#: Parts 32 and 40: numbers past the volume's axes (FS-843, FS-937), a given volume of another type or fewer frames
#: (FS-845, FS-844), a tensor volume's rows (FS-166), points without a vertex (FS-850), volumes without voxels (FS-58).
#: Parts 34, 36, 38 and 39: a morph of spacing 0 or without nodes (FS-857, FS-861, FS-933), a linear file of the morph's type
#: (FS-858), an array without transforms (FS-859), a conversion or scaling without its volume (FS-928), a first sample
#: that gives no value (FS-931), transforms that do not chain, no morph after an inversion (FS-934 to FS-936)
BOTH32 = "FS-58,FS-166,FS-843,FS-844,FS-845,FS-850,FS-937"
BOTH34 = BOTH33 + ",FS-857,FS-858,FS-859,FS-860,FS-861,FS-928,FS-931,FS-933,FS-934,FS-935,FS-936"
IMG_SIZEPIX = {0: 1, 1: 2, 2: 4, 3: 4, 6: 8, 35: 3, 41: 3, 36: 4, 37: 4, 42: 4, 43: 4, 50: 4, 51: 4}


@dataclass
class Batch:
    group: str
    name: str
    lines: list[str]
    env: dict[str, str] = field(default_factory=dict)
    never: str = ""  # why the probe's runs are never cached
    guards: bool = True  # False: the plain runs only
    # the defects (comma-separated) whose correction holds in both modes because FreeSurfer's value
    # there is memory it never wrote: a line noting one of them may differ in both modes
    both: str = ""
    # part 2: the defects of a number cut by the end of the file (FS-49, FS-167, FS-192): a line
    # noting one of them may differ in both modes, unless every notice of them says the candidate
    # gave FreeSurfer's bytes by §17.1's rule (the words "as in FreeSurfer"): such a line is
    # compared with --mode reproduce
    slot: str = ""
    # the probe's runs without address-space randomization (setarch -R; every group since relay 25)
    fixed_layout: bool = True
    # relay 34 (imat4, imatz): a line where FreeSurfer timed out is hashed as one where it crashed (no
    # result either way): their readings that end by filling the address space take 0.3 to 6 seconds,
    # so whether one crashes before the alarm or reaches it depends on the machine's load
    timeout_unstable: bool = False


class Gen:
    def __init__(self, seed: int) -> None:
        self.seed = seed

    def rng(self, group: str) -> random.Random:
        return random.Random(f"{self.seed}:{group}")

    # -- values
    @staticmethod
    def data(r: random.Random, n: int) -> str:
        """n bytes: mostly small numbers, some 0xff and random bytes."""
        k = r.random()
        if k < 0.3:
            b = bytes(r.randint(0, 9) for _ in range(n))
        elif k < 0.5:
            b = bytes(r.choice([0, 0xFF, 0x7F, 0x80, 1]) for _ in range(n))
        else:
            b = bytes(r.randint(0, 255) for _ in range(n))
        return xs(b)

    @staticmethod
    def init(r: random.Random, op: str) -> str:
        """An Ex reader's operation with the caller's variable's starting bits."""
        width = {"xi": 8, "xf": 8, "xd": 16, "xs": 4, "zxi": 8, "zxf": 8, "zxd": 16, "zxs": 4}[op]
        if op in ("xf", "zxf") and r.random() < 0.4:
            return f"{op}:{r.choice(FBITS):08x}"
        if op in ("xd", "zxd") and r.random() < 0.4:
            return f"{op}:{r.choice(DBITS):016x}"
        return f"{op}:{r.getrandbits(4 * width):0{width}x}"

    def reads(self, r: random.Random, ops: list[str], n: int) -> list[str]:
        out = []
        for _ in range(n):
            op = r.choice(ops)
            out.append(self.init(r, op) if op.startswith(("x", "zx")) else op)
        return out

    def wvalue(self, r: random.Random, op: str) -> str:
        if op in ("wf", "pf", "zwf"):
            v = r.choice(FBITS) if r.random() < 0.6 else r.getrandbits(32)
            return f"{op}:{v:08x}"
        if op in ("wd", "zwd"):
            v = r.choice(DBITS) if r.random() < 0.6 else r.getrandbits(64)
            return f"{op}:{v:016x}"
        if op in ("wl", "zwl"):
            v = r.choice(LONGS) if r.random() < 0.6 else r.getrandbits(64) - 2**63
            return f"{op}:{v}"
        v = r.choice(INTS) if r.random() < 0.7 else r.getrandbits(32) - 2**31
        if op in ("ws", "zws"):
            v = ((v + 2**15) % 2**16) - 2**15
        if op == "zwu":
            v %= 2**16
        return f"{op}:{v}"

    # -- §2: the readers on C streams
    def iread(self) -> list[Batch]:
        """Random files of 0 to 20 bytes read by 1 to 6 readers in a row (the Ex readers with
        chosen starting bits); some reads of the fixture's names (a folder, an unreadable file, a
        missing one, links)."""
        r = self.rng("iread")
        L = []
        for _ in range(400):
            if r.random() < 0.06:
                src = "@" + r.choice(["d", "nr", "missing", "f", "ln", "dln", "bad", "ro"])
            else:
                src = self.data(r, r.randint(0, 20))
            L.append(f"cread {src} {' '.join(self.reads(r, C_READS, r.randint(1, 6)))}")
        # FS-49, FS-167: the bytes a cut number takes from memory (in the probe, what its own
        # earlier calls left at the same place: an artefact of the probe's code, compared in neither
        # mode)
        return [Batch("iread", "iread", L, both="FS-49,FS-167")]

    # -- §3: the readers on znz files
    def izread(self) -> list[Batch]:
        """Random files of 0 to 20 bytes, plain, compressed (whole, cut by 1 to 12 bytes at the end,
        or with a byte of the compressed file inverted) and plain read as compressed, read by 1 to 6
        znz readers in a row; with the diagnostic index -1 (unset) and 0 (the messages)."""
        r = self.rng("izread")
        L = []
        for _ in range(400):
            k = r.random()
            if k < 0.25:
                mode = "0"
            elif k < 0.55:
                mode = "1"
            elif k < 0.7:
                mode = f"1c{r.randint(1, 12)}"
            elif k < 0.85:
                mode = f"1x{r.randint(1, 30)}"
            else:
                mode = "2"
            if r.random() < 0.04:
                src = "@" + r.choice(["d", "missing", "f", "nr"])
            else:
                src = self.data(r, r.randint(0, 20))
            pre = "+gdiagno=0 " if r.random() < 0.4 else ""
            L.append(f"{pre}zread {mode} {src} {' '.join(self.reads(r, Z_READS, r.randint(1, 6)))}")
        return [Batch("izread", "izread", L, both="FS-49,FS-167")]

    # -- §4: the writers
    def iwrite(self) -> list[Batch]:
        """1 to 8 writers in a row on a C stream (and on one opened for reading, where every write
        fails) and on plain and compressed znz files; integers around every writer's limits,
        64-bit integers around 2^53 and 2^63 (FS-176), floats and doubles of special bits."""
        r = self.rng("iwrite")
        L = []
        for i in range(300):
            if i % 2 == 0:
                mode = 1 if r.random() < 0.08 else 0
                ops = [self.wvalue(r, r.choice(C_WRITES)) for _ in range(r.randint(1, 8))]
                L.append(f"cwrite {mode} {' '.join(ops)}")
            else:
                ops = [self.wvalue(r, r.choice(Z_WRITES)) for _ in range(r.randint(1, 8))]
                L.append(f"zwrite {r.choice([0, 1])} {' '.join(ops)}")
        return [Batch("iwrite", "iwrite", L)]

    # -- §5: names
    def inames(self) -> list[Batch]:
        """Names made of a, b, /, ., x, é (two bytes), mgz and .mgz pieces (empty too), with and
        without an extension to remove (null too)."""
        r = self.rng("inames")
        pieces = ["a", "b", "/", "/", ".", "x", "é", "mgz", ".mgz", "..", "//"]

        def name() -> str:
            return "".join(r.choice(pieces) for _ in range(r.randint(0, 6)))

        L = []
        for _ in range(300):
            k = r.random()
            s = "null" if r.random() < 0.03 else xs(name())
            if k < 0.35:
                L.append(f"dirname {s}")
            elif k < 0.7:
                e = r.choice(["null", xs(".mgz"), xs("mgz"), xs("z"), xs(""), xs(name())])
                L.append(f"basename {s} {e}")
            else:
                L.append(f"extension {s}")
        return [Batch("inames", "inames", L)]

    # -- §6: file tests
    def ifiles(self) -> list[Batch]:
        """The three tests on every fixture name and others (a file used as a folder, a missing
        folder, links), and on long names of folders (1,950 to 4,100 bytes, `d` followed by `/.`
        pieces: valid up to the system's limit) around FS-169's 2,000 bytes."""
        L = []
        names = FIXTURE + NAMES_MORE
        for s in names:
            L.append(f"exists {xs(s)}")
            L.append(f"isdir {xs(s)}")
            L.append(f"dirwritable {xs(s)} 0")
            L.append(f"dirwritable {xs(s)} 1")
        for n in (
            1950,
            1979,
            1980,
            1981,
            1982,
            1983,
            1984,
            2000,
            2047,
            2048,
            4093,
            4095,
            4096,
            4100,
        ):
            long = "d" + "/." * ((n - 1) // 2) + ("/" if (n - 1) % 2 else "")
            assert len(long) == n
            L.append(f"exists {xs(long)}")
            L.append(f"isdir {xs(long)}")
            L.append(f"dirwritable {xs(long)} 0")
            L.append(f"dirwritable {xs(long)} 1")
        # a name with a component past the system's 255 bytes
        L.append(f"exists {xs('d/' + 'a' * 256)}")
        L.append(f"dirwritable {xs('a' * 255)} 1")
        return [Batch("ifiles", "ifiles", L)]

    # -- §7: tables
    @staticmethod
    def number(r: random.Random) -> str:
        """A number in one of glibc's spellings, or rarely a word that is no number."""
        k = r.random()
        if k < 0.35:
            return str(r.randint(-1000, 1000))
        if k < 0.6:
            return repr(r.uniform(-1e3, 1e3))
        if k < 0.7:
            return f"{r.uniform(-1, 1):.{r.randint(0, 20)}e}"
        return r.choice(
            [
                "0x1p3",
                "0X1.8P-1",
                "inf",
                "-INF",
                "nan",
                "NaN(123)",
                "infinity",
                "1e999",
                "-1e999",
                "1e-400",
                "4.9e-324",
                "2.2250738585072011e-308",
                "-0",
                "+5",
                ".5",
                "5.",
                "1e+2",
                "0x.8",
                "00012",
                "1.0000000000000001",
                "123456789012345678901234567890",
            ]
        )

    def table_text(self, r: random.Random) -> str:
        nc = r.randint(1, 4)
        seps = ["\t"] * 6 + ["\t\t", " \t", "\t "]
        names = []
        for _ in range(nc):
            names.append(r.choice(["a", "bc", "x y", "", "é", "c\r", "d e", "n1"]))
        head = ""
        for i, nm in enumerate(names):
            head += nm + (r.choice(seps) if i < nc - 1 else "")
        head += r.choice(["\n", "\n", "\r\n", "\t\n"])
        body = ""
        nr = r.randint(0, 4)
        for _ in range(nr):
            row = [self.number(r) for _ in range(nc)]
            sep = r.choice(["\t", " ", "  ", "\n"])
            body += sep.join(row) + r.choice(["\n", "\n", "\r\n", " \n", ""])
        if r.random() < 0.15:
            # a row cut short
            body += self.number(r)
        if r.random() < 0.1:
            body = body.rstrip("\n")
        return head + body

    def fmt(self, r: random.Random) -> str:
        if r.random() < 0.15:
            return r.choice(["", "x", "%%", "[%g]", "%g%%", "a\tb %f"])
        flags = "".join(r.sample("-+ #0", r.randint(0, 2)))
        width = str(r.randint(1, 15)) if r.random() < 0.4 else ""
        prec = "." + str(r.randint(0, 17)) if r.random() < 0.5 else ""
        length = "l" if r.random() < 0.2 else ""
        return f"%{flags}{width}{prec}{length}{r.choice('fFeEgG')}"

    def itsv(self) -> list[Batch]:
        """Tables read (names with odd bytes, empty fields, CR and CRLF line ends; numbers in
        glibc's spellings, rows cut short, entries that are no number; with and without debug),
        printed and written with formats of every flag, width, precision and conversion."""
        r = self.rng("itsv")
        L = []
        for _ in range(220):
            text = self.table_text(r)
            if r.random() < 0.05:
                # FS-172: a word that is no number (FreeSurfer may read for ever: a crash line)
                text += r.choice(["\nx", "\n1 y", "\n-", "\n1e"])
            L.append(f"tsvread {xs('t.tsv')} {xs(text)} {r.choice([0, 0, 1])}")
        for i in range(120):
            nc = r.randint(0, 3)
            nr = r.randint(0, 3)
            names = " ".join(xs(r.choice(["a", "b c", "", "é", "x\ty"])) for _ in range(nc))
            rows = " ".join(
                (f"{r.choice(DBITS):016x}" if r.random() < 0.3 else f64(r.uniform(-1e4, 1e4)))
                for _ in range(nc * nr)
            )
            t = f"{nc} {names} {nr} {rows}".replace("  ", " ")
            f = xs(self.fmt(r))
            if i % 3 == 2:
                L.append(f"tsvwrite {xs('o.tsv')} {t} {f}")
            else:
                L.append(f"tsvprint {t} {f}")
        return [Batch("itsv", "itsv", L)]

    # -- §8: byte swaps
    def iswap(self) -> list[Batch]:
        """The three swaps on buffers of 0 to 17 bytes with counts from -2 to the length + 9
        (groups past the buffer: FS-175)."""
        r = self.rng("iswap")
        L = []
        for _ in range(150):
            k = r.choice([2, 4, 8])
            n = r.randint(0, 17)
            c = r.randint(-2, n + 9) if r.random() < 0.3 else r.randint(0, n)
            L.append(f"bswap {k} {c} {self.data(r, n)}")
        return [Batch("iswap", "iswap", L)]

    # -- the fixed cases
    def irules1(self) -> list[Batch]:
        """FS-168 (one-character names), FS-170 (an empty table), FS-171 (a bare newline as the first
        line), FS-172 (entries that are no number), FS-173 (formats that do not print one number),
        FS-174 (allocations that cannot be had), FS-176 (the 64-bit numbers), every reader at the end
        of a file and on a folder, the compressed readers' counts on a damaged file, the Ex readers'
        starting bits."""
        L = []
        # every C reader at the very end of a file, after a cut, and on a folder
        for op in C_READS:
            o = op + (
                ":11223344" if op in ("xi", "xf") else ":1122334455667788" if op == "xd" else ""
            )
            o = o + (":1122" if op == "xs" else "")
            L.append(f"cread {xs(b'')} {o} {o}")
            L.append(f"cread {xs(bytes([0xAB]))} {o}")
            L.append(f"cread {xs(bytes([1, 2, 3]))} {o}")
            L.append(f"cread @d {o}")
            L.append(f"+gdiagno=0 cread {xs(b'')} {o}")
        # every znz reader at the end, after a cut, on a damaged compressed file, read as compressed
        for op in Z_READS:
            o = op + (
                ":11223344" if op in ("zxi", "zxf") else ":1122334455667788" if op == "zxd" else ""
            )
            o = o + (":1122" if op == "zxs" else "")
            for mode in ("0", "1", "2", "1x1", "1x5", "1x12", "1c3", "1c10"):
                for pre in ("", "+gdiagno=0 "):
                    L.append(f"{pre}zread {mode} {xs(bytes([1, 2, 3, 4, 5, 6, 7]))} {o} {o}")
            L.append(f"+gdiagno=0 zread 0 @d {o}")
            L.append(f"zread 1 @d {o}")
        # FS-176: every LONGS value both ways, plain, compressed and on C streams
        for v in LONGS:
            L.append(f"cwrite 0 wl:{v}")
            L.append(f"zwrite 1 zwl:{v}")
            be = (v % 2**64).to_bytes(8, "big")
            L.append(f"cread {xs(be)} rl")
            L.append(f"zread 1 {xs(be)} zl")
        # FS-168: one character and names that reduce to one
        for s in ("a", "a/", "a//", ".", "/", "//", "", "é", "ab", "/a", "a/b", "./"):
            L.append(f"dirname {xs(s)}")
            L.append(f"basename {xs(s)} null")
        L.append("dirname null")
        L.append("basename null null")
        L.append("extension null")
        # FS-170, FS-171: empty files and lines; tables of names only; the debug lines
        for text in ("", "\n", "\n1\n", "\t\n", "a", "a\n", "a\t\tb\n1 2\n", "\r\n", "a\r\n1\r\n"):
            for d in (0, 1):
                L.append(f"tsvread {xs('t.tsv')} {xs(text)} {d}")
        L.append(f"tsvread {xs('missing.tsv')} null 0")
        L.append(f"tsvread {xs('d')} null 0")
        L.append(f"tsvread {xs('nr')} null 1")
        # a first line of 4,999 bytes and more (its rest read as numbers)
        for n in (4997, 4998, 4999, 5000, 5004):
            text = "a" * (n - 1) + "\n1\n"
            L.append(f"tsvread {xs('t.tsv')} {xs(text)} 0")
        L.append(f"tsvread {xs('t.tsv')} {xs('a' * 4999 + '7' + chr(10))} 0")
        # truncated rows, at each column
        for text in ("a\tb\n1\n", "a\tb\tc\n1 2 3\n4 5\n", "a\tb\n1 2\n3"):
            L.append(f"tsvread {xs('t.tsv')} {xs(text)} 1")
        # FS-172: words that are no number; one the conversion moves past
        for text in ("a\n1\nx\n", "a\tb\n1 x\n", "a\n-\n", "a\n1e\n2\n", "a\n0x\n", "a\nnan(\n"):
            L.append(f"@3 tsvread {xs('t.tsv')} {xs(text)} 0")
        # FS-172 where the conversion moves past the word after a number: that number stored again
        for text in ("a\n5\n-\n", "a\tb\n1 2\n3 -\n4 5\n"):
            for d in (0, 1):
                L.append(f"@3 tsvread {xs('t.tsv')} {xs(text)} {d}")
        # the writers and printers into names that cannot be made
        one = f"1 {xs('a')} 1 {f64(1.5)}"
        for nm in ("ro/t.tsv", "d", "missing/t.tsv", ""):
            L.append(f"tsvwrite {xs(nm)} {one} {xs('%g')}")
        # FS-174: allocations
        for a, b in (
            (0, 0),
            (0, 5),
            (1, 1),
            (4, 4),
            (1 << 20, 64),
            (2**63, 2),
            (2**64 - 1, 1),
            (2**32, 2**32),
            (1 << 62, 1),
            (3, 2**63),
        ):
            L.append(f"lcalloc {a} {b}")
        # the byte swaps' counts around the buffer
        for k in (2, 4, 8):
            for n in (-1, 0, 1, k - 1, k, k + 1, 2 * k):
                L.append(f"bswap {k} {n} {xs(bytes(range(1, 2 * k + 1)))}")
        batch = Batch("irules1", "irules1", L, both="FS-49,FS-167")
        # FS-173: formats that do not print one number (FreeSurfer prints register or memory
        # contents, crashes or aborts; the clean room refuses them in both modes)
        bad = [
            "%d",
            "%s",
            "%g %g",
            "%Lf",
            "%*g",
            "%a",
            "%n",
            "%c",
            "%x",
            "%" + "g" * 999,
            "x" * 999,
        ]
        L2 = [f"tsvprint {one} {xs(f)}" for f in bad]
        L2 += [f"tsvwrite {xs('o.tsv')} {one} {xs(f)}" for f in bad[:3]]
        return [batch, Batch("irules1", "irules1-fs173", L2, both="FS-173")]

    # -- fixed cases added to part 1 by the spec finisher's relay 25 (the clean room's items 166-168)
    def irules1b(self) -> list[Batch]:
        """§1's gzip wrapper on hand-made files opened compressed (members with every optional
        header field, a second member, bytes after a member, reserved flags, another method, wrong
        header CRC, CRC-32 or length, a stored block whose length and complement disagree, files cut
        inside a header); §7's ERANGE for doubles near 2^-1022 (a table of one number that ends the
        file, and the same with a newline after it); §7's print of tables without names."""
        L = []
        p1, p2 = b"\x01\x02\x03\x04", b"\x05\x06\x07"
        m1, m2 = gz_member(p1), gz_member(p2)
        files = [
            m1,
            m1 + m2,
            m1 + b"\x00\x01\x02",
            m1 + b"\x1f",
            m1 + b"\x1f\x8b",
            m1 + b"\x1f\x8b\x08",
            gz_member(b"") + m1,
            gz_member(p1, flg=4 | 8 | 16 | 2, extra=b"ab\x02\x00xy", name=b"nm", comment=b"cm"),
            gz_member(p1, flg=2, hcrc=0x1234),
            gz_member(p1, flg=1),
            gz_member(p1, flg=0x20),
            gz_member(p1, flg=0x80),
            gz_member(p1, method=7),
            gz_member(p1, isize=5),
            gz_member(p1, crc=0),
            gz_member(p1, body=b"\x01\x04\x00\x00\x00" + p1),
            m1 + gz_member(p2, crc=0),
            b"\x1f",
            b"\x1f\x8b",
            m1[:6],
            bytes([0x1F, 0x8B, 8, 4]) + bytes(6) + b"\x09\x00ab",
            gz_member(p1, body=gz_stored(b"\x01\x02", 0) + gz_stored(b"\x03\x04")),
        ]
        for f in files:
            L.append(f"zread 2 {xs(f)} " + " ".join(["z1"] * 9))
            L.append(f"+gdiagno=0 zread 2 {xs(f)} zi zs z1 z1")
        for v in (
            "4.9e-324",
            "2.2250738585072011e-308",
            "0x1p-1074",
            "2.2250738585072014e-308",
            "0x1.fffffffffffffcp-1023",
            "0x1.fffffffffffff4p-1023",
            "0x1.fffffffffffff8p-1023",
            "1e-400",
        ):
            for end in ("", "\n"):
                L.append(f"tsvread {xs('t.tsv')} {xs('a' + chr(10) + v + end)} 0")
        for r in range(4):
            L.append(f"tsvprint 0 {r} {xs('%g')}")
        L.append(f"tsvwrite {xs('o.tsv')} 0 2 {xs('%g')}")
        return [Batch("irules1b", "irules1b", L, both="FS-49,FS-167")]

    # ---- part 2 (§10 to §17) ---------------------------------------------------------------------

    @staticmethod
    def fbit(r: random.Random) -> int:
        """A float's bits: a special value, a small whole number or an ordinary number."""
        k = r.random()
        if k < 0.25:
            return r.choice(FBITS)
        if k < 0.55:
            return f32bits(float(r.randint(-10, 10)))
        return f32bits(r.uniform(-300.0, 300.0))

    def mat(self, r: random.Random, small: float = 0.08) -> tuple[str, list[int]]:
        """A matrix token and its 16 bits (4 x 4); rarely another size (FS-181)."""
        if r.random() < small:
            rows, cols = r.choice([(3, 4), (4, 3), (2, 2), (5, 5), (1, 4), (4, 1)])
        else:
            rows, cols = 4, 4
        bits = [self.fbit(r) for _ in range(rows * cols)]
        return mtok(rows, cols, bits), bits

    def name_field(self, r: random.Random) -> bytes:
        """A 1,024-byte name field as C's strcpy leaves it: a name over an earlier, longer one."""
        names = [b"", b"orig.mgz", b"/a/b/T1.mgz", b"x", "é.mgz".encode(), b"a b"]
        longs = [b"q" * k for k in (100, 511, 512, 513, 600, 1000, 1023)]
        nm = r.choice(names + longs) if r.random() < 0.3 else r.choice(names)
        f = bytearray(1024)
        if r.random() < 0.4:
            e = r.choice([*longs, b"/subjects/bert/mri/orig.mgz"])
            f[: len(e)] = e
            if len(e) < 1024:
                f[len(e)] = 0
        f[: len(nm)] = nm
        if len(nm) < 1024:
            f[len(nm)] = 0
        return bytes(f)

    def geom(self, r: random.Random) -> tuple[str, list[int], list[int], bytes]:
        """A geometry token and its fields: the four integers, the 18 float bits, the name field."""
        ints = [
            r.choice([1, 1, 1, 0, 2, -1]),
            r.choice([256, 1, 32, 0, -3, 70000]),
            r.choice([256, 2, 17, 0]),
            r.choice([256, 3, 1, 9]),
        ]
        fl = [self.fbit(r) for _ in range(15)]
        if r.random() < 0.5:
            # a plausible geometry: voxel sizes, unit cosines
            fl[0:3] = [f32bits(v) for v in (1.0, r.choice([1.0, 0.5, 2.5]), 1.0)]
            fl[3:12] = [f32bits(v) for v in (-1, 0, 0, 0, 0, -1, 0, 1, 0)]
        sh = r.random()
        if sh < 0.5:
            shears = [0, 0, 0]
        elif sh < 0.7:
            shears = [f32bits(r.choice([1e-6, 1e-5, 2e-5, 0.01, 0.3])), 0, 0]
        else:
            shears = [self.fbit(r) for _ in range(3)]
        field = self.name_field(r)
        return gtok(ints, fl + shears, field), ints, fl + shears, field

    def ctab(
        self, r: random.Random
    ) -> tuple[str, int, int, bytes, list[tuple[int, bytes, int, int, int, int]]]:
        """A colour table token and its parts (version, count, file name, entries)."""
        v = r.choice([2, 2, 2, 1, 1, 0, 3, -2])
        n = r.choice([0, 1, 2, 3, 5, 8])
        fn = r.choice([b"", b"lut.txt", b"FreeSurferColorLUT.txt", b"z" * 300])
        ents = []
        for i in range(n):
            if v != 1 and r.random() < 0.35:
                continue
            nm = r.choice([b"", b"Left-Cerebral-White-Matter", b"x", b"y" * 200, "é".encode()])
            ents.append(
                (
                    i,
                    nm,
                    r.randint(0, 255),
                    r.randint(0, 255),
                    r.randint(0, 255),
                    r.choice([0, 255, 1]),
                )
            )
        return ctok(v, n, fn, ents), v, n, fn, ents

    def frame(self, r: random.Random) -> tuple[str, list]:
        """A frame token (44 fields) and its values."""
        ty = r.choice([0, 0, 1, 1, 2, -1])
        fl = [self.fbit(r) for _ in range(5)]
        tm = r.choice(DBITS) if r.random() < 0.3 else f64bits(r.uniform(-50, 50))
        seq = r.choice([0, 1, 3])
        f2 = [self.fbit(r) for _ in range(2 + 9)]
        label = r.choice([0, 5, -1])
        name = self.name_field(r)
        dof = r.choice([0, 7, -2])
        k = r.random()
        if k < 0.2:
            m = "null"
        elif k < 0.3:
            m = "m0/4"
        else:
            m = self.mat(r, 0.0)[0]
        thresh = self.fbit(r)
        units = r.choice([0, 3])
        dd = [r.choice(DBITS) if r.random() < 0.3 else f64bits(r.uniform(-9, 9)) for _ in range(7)]
        grads = []
        for _ in range(4):
            grads += [r.choice(LONGS), r.choice([0, 5, -7]), f64bits(r.uniform(-1, 1))]
        vals = [ty, *fl, tm, seq, *f2, label, name, dof, m, thresh, units, *dd, *grads]
        return ftok(vals), vals

    # -- the stored forms, as a reader expects them (§13, §15, §16)
    @staticmethod
    def ct_bytes(v: int, n: int, fn: bytes, ents: list) -> bytes:
        if v == 1:
            b = be32(n) + be32(len(fn) + 1) + fn + b"\x00"
            for _, nm, ri, gi, bi, ai in ents:
                b += (
                    be32(len(nm) + 1)
                    + nm
                    + b"\x00"
                    + be32(ri)
                    + be32(gi)
                    + be32(bi)
                    + be32(255 - ai)
                )
            return b
        b = be32(-2) + be32(n) + be32(len(fn) + 1) + fn + b"\x00" + be32(len(ents))
        for i, nm, ri, gi, bi, ai in ents:
            b += be32(i) + be32(len(nm) + 1) + nm + b"\x00" + be32(ri) + be32(gi) + be32(bi)
            b += be32(255 - ai)
        return b

    @staticmethod
    def geom_bytes(
        ints: list[int], fl: list[int], field: bytes, nifti: bool, shearless: bool
    ) -> bytes:
        b = b"".join(be32(i) for i in ints) + b"".join(fb(x) for x in fl[:15])
        if not shearless:
            b += b"".join(fb(x) for x in fl[15:18])
        if not nifti:
            return b + field[:512]
        nm = field.split(b"\x00", 1)[0][:512]
        return b + be32(len(nm)) + nm

    def frame_bytes(self, vals: list, nifti: bool) -> bytes:
        ty, te, tr, flip, ti, td, tm, seq, es, etl = vals[:10]
        dirs = vals[10:19]
        label, name, dof, m, thresh, units = vals[19:25]
        if nifti:
            return be32(label) + name + fb(thresh)
        tmf = to_f32bits(struct.unpack(">d", tm.to_bytes(8, "big"))[0])
        b = be32(ty) + b"".join(fb(x) for x in (te, tr, flip, ti, td)) + fb(tmf) + be32(seq)
        b += fb(es) + fb(etl) + b"".join(fb(x) for x in dirs) + be32(label) + name + be32(dof)
        bits = [int(x, 16) for x in m.split("/")[2:]] if m.startswith("m4/4/") else [0] * 16
        b += be32(0) + be64(1600) + matrix_text(bits).ljust(1600, b"\x00")[:1600]
        b += fb(thresh) + be32(units)
        if ty == 1:
            dd = vals[25:32]
            b += b"".join(x.to_bytes(8, "big") for x in dd[:6]) + dd[6].to_bytes(8, "big")
            b += tm.to_bytes(8, "big")
            g = vals[32:44]
            for i in range(4):
                b += be64(g[3 * i]) + be64(g[3 * i + 1]) + g[3 * i + 2].to_bytes(8, "big")
        return b

    @staticmethod
    def cut(r: random.Random, b: bytes, p: float = 0.3) -> bytes:
        """The bytes, sometimes cut short or with one byte changed."""
        k = r.random()
        if k < p and b:
            return b[: r.randint(0, len(b) - 1)]
        if k < p + 0.08 and b:
            i = r.randrange(len(b))
            return b[:i] + bytes([r.randrange(256)]) + b[i + 1 :]
        return b

    @staticmethod
    def zmode(r: random.Random) -> str:
        k = r.random()
        if k < 0.45:
            return "0"
        if k < 0.85:
            return "1"
        if k < 0.92:
            return f"1c{r.randint(1, 12)}"
        return "2"

    @staticmethod
    def diag(r: random.Random) -> str:
        k = r.random()
        pre = ""
        if k < 0.15:
            pre += "+gdiag=10000 "
        elif k < 0.25:
            pre += "+gdiag=40 "
        elif k < 0.3:
            pre += "+gdiag=10040 "
        if r.random() < 0.3:
            pre += "+gdiagno=0 "
        return pre

    # -- §11, §12: tags and matrix tags
    def matrix_texts(self, r: random.Random) -> bytes:
        """A matrix tag's text: the writer's own, other spellings of the numbers, other first
        words, missing numbers."""
        bits = [self.fbit(r) for _ in range(16)]
        k = r.random()
        if k < 0.5:
            return matrix_text(bits, r.choice([b"Matrix", b"AutoAlign"]))
        nums = [
            r.choice(
                [
                    "1",
                    "-0",
                    "1e3",
                    "0x1p2",
                    "inf",
                    "nan",
                    "1e40",
                    ".5",
                    "5.",
                    "+2",
                    "x",
                    "1,5",
                    "--1",
                ]
            )
            for _ in range(r.randint(10, 17))
        ]
        sep = r.choice([" ", "\n", "\t", "  "])
        word = r.choice([b"Matrix", b"", b"M", b"q" * 99, b"q" * 98])
        return word + b" " + sep.join(nums).encode()

    def itags(self) -> list[Batch]:
        """The tag readers and writers on C streams and znz files (§11), the matrix tags (§12) and
        the command line (§11)."""
        r = self.rng("itags")
        L = []
        tags = [1, 2, 3, 4, 7, 8, 9, 10, 11, 12, 13, 14, 15, 20, 22, 30, 31, 33, 42, 45, -1, 0, 99]
        lens = [0, 1, 5, 12, -1, -5, 1600, 2**31, 2**32 + 7, -(2**40), 2**53 + 1]
        for i in range(500):
            k = i % 10
            if k == 0:
                ops = []
                for _ in range(r.randint(1, 4)):
                    w = r.choice(["s", "e", "w", "m"])
                    if w == "s":
                        ops.append(f"s {r.choice(tags)} {r.choice(lens)}")
                    elif w == "e":
                        ops.append(f"e {r.choice([0, 4, -1])}")
                    elif w == "w":
                        n = r.randint(0, 12)
                        ops.append(f"w {r.choice(tags)} {n} {self.data(r, r.randint(0, n))}")
                    else:
                        ops.append(f"m {r.choice(tags)} {self.mat(r)[0]}")
                L.append(f"tagwc {' '.join(ops)}")
            elif k == 1:
                ops = []
                for _ in range(r.randint(1, 3)):
                    w = r.choice(["s", "e", "m", "m"])
                    if w == "s":
                        ops.append(f"s {r.choice(tags)} {r.choice(lens)}")
                    elif w == "e":
                        ops.append(f"e {r.choice([0, 4])}")
                    else:
                        ops.append(f"m {r.choice(tags)} {self.mat(r)[0]}")
                L.append(f"tagwz {r.choice([0, 1])} {' '.join(ops)}")
            elif k in (2, 3, 4):
                # a stream of tags read by the C stream's readers
                b, ops = b"", []
                for _ in range(r.randint(1, 3)):
                    t = r.choice(tags)
                    b += be32(t)
                    if t == 30:
                        ln = r.choice([0, 1, 4, 9])
                        b += be32(ln)
                        body = bytes(r.randrange(256) for _ in range(max(ln - 1, 0)))
                    elif t in (1, 2, 20):
                        body = bytes(r.randrange(256) for _ in range(r.randint(0, 6)))
                        ln = len(body)
                    elif r.random() < 0.3:
                        body = self.matrix_texts(r)
                        b += be64(len(body))
                        ops += ["t", "m"]
                        b += body
                        continue
                    else:
                        body = bytes(r.randrange(256) for _ in range(r.randint(0, 8)))
                        b += be64(len(body))
                        ln = len(body)
                    b += body
                    w = r.random()
                    if w < 0.4:
                        ops += ["t", f"k {t} {r.choice([len(body), len(body), -1, 0, 3])}"]
                    else:
                        ops += ["t", f"d {r.choice([len(body), len(body), -1, 0, len(body) + 3])}"]
                ops.append("t")
                L.append(f"{self.diag(r)}tagrc {xs(self.cut(r, b))} {' '.join(ops)}")
            elif k in (5, 6, 7):
                # the same on znz files, with tags of no length, and the 1,600-byte matrix tags
                b, ops = b"", []
                for _ in range(r.randint(1, 3)):
                    t = r.choice(tags)
                    zl = r.choice([0, 0, 0, t, 31])
                    if r.random() < 0.35:
                        txt = self.matrix_texts(r)
                        body = txt[:1600].ljust(1600, b"\x00")
                        if r.random() < 0.2:
                            body = (txt * 200)[:1600]
                        b += be32(31) + be64(1600) + body
                        ops.append("m")
                        continue
                    b += be32(t)
                    if zl and zl == t:
                        body = bytes(r.randrange(256) for _ in range(r.randint(0, 6)))
                    elif t == 30:
                        ln = r.choice([0, 1, 4])
                        b += be32(ln)
                        body = bytes(max(ln - 1, 0))
                    elif t in (1, 2, 10, 11, 12, 20):
                        body = bytes(r.randrange(256) for _ in range(r.randint(0, 6)))
                    else:
                        body = bytes(r.randrange(256) for _ in range(r.randint(0, 8)))
                        b += be64(len(body))
                    b += body
                    ops += [f"t {zl}", f"k {t} {r.choice([len(body), -1, 0, len(body) + 2])}"]
                ops.append("t 0")
                L.append(
                    f"{self.diag(r)}tagrz {self.zmode(r)} {xs(self.cut(r, b))} {' '.join(ops)}"
                )
            elif k == 8:
                # TAGreadMatrix on a C stream: the text alone
                L.append(f"{self.diag(r)}tagrc {xs(self.cut(r, self.matrix_texts(r), 0.15))} m m")
            else:
                args = [
                    xs(
                        r.choice(
                            ["mri_segment", "-a", "", "x y", "é", "--wm", "q" * r.randint(1, 300)]
                        )
                    )
                    for _ in range(r.randint(0, 6))
                ]
                L.append(f"cmdl {' '.join(args)}")
        return [Batch("itags", "itags", L, both=BOTH2, slot=SLOT2)]

    # -- §13: the binary colour tables
    def ictab(self) -> list[Batch]:
        """Binary colour tables written (both versions, others, none; C streams and znz files) and
        read back, as written or changed: counts, lengths, structure numbers, versions, cuts."""
        r = self.rng("ictab")
        L = []
        for i in range(400):
            tok, v, n, fn, ents = self.ctab(r)
            if i % 4 == 0:
                s = r.choice(["0", "0", "1", "2", "0n", "1n"])
                L.append(f"{self.diag(r)}ctw {s} {tok if r.random() > 0.03 else 'null'}")
                continue
            vv = v if v in (1, 2) else r.choice([1, 2])
            if vv == 1 and n == 0:
                n = 1
                ents = [(0, b"a", 1, 2, 3, 4)]
            if vv == 1:
                ents = [
                    (j, *ents[j][1:]) if j < len(ents) else (j, b"e", 0, 0, 0, 0) for j in range(n)
                ]
            b = self.ct_bytes(vv, n, fn, ents)
            k = r.random()
            if k < 0.15:
                # a count, a length or a structure number changed
                pos = r.choice(range(0, max(len(b) - 3, 1), 4))
                val = r.choice(
                    [-1, -2, 0, 1023, 1024, 1030, 2000, 7, n, n + 1, 2**20 + 1, 2**24 + 1, 70000]
                )
                b = b[:pos] + be32(val) + b[pos + 4 :]
            elif k < 0.2:
                b = be32(r.choice([-1, -3, 0, -2])) + b[4:]
            b = self.cut(r, b, 0.25)
            if r.random() < 0.5:
                L.append(f"{self.diag(r)}ctr 0 {xs(b)}")
            else:
                L.append(f"{self.diag(r)}ctr 1 {self.zmode(r)} {xs(b)}")
        L += ["ctr 0n", "ctr 1n", "ctr 0 @d", "ctr 1 1 @d", "ctr 0 @missing"]
        return [Batch("ictab", "ictab", L, both=BOTH2, slot=SLOT2)]

    # -- §15: a volume geometry's stored form
    def ivgs(self) -> list[Batch]:
        """Geometries written in both forms (shears or not) and read back over other geometries,
        as written or changed: name lengths, cuts."""
        r = self.rng("ivgs")
        L = []
        for i in range(300):
            tok, ints, fl, field = self.geom(r)
            nifti, sl = r.choice([0, 1]), r.choice([0, 1])
            if i % 3 == 0:
                L.append(f"vgw {r.choice([0, 1])} {nifti} {sl} {tok}")
                continue
            b = self.geom_bytes(ints, fl, field, bool(nifti), bool(sl))
            if nifti and r.random() < 0.3:
                at = 64 - 12 * sl
                ln = r.choice([0, -1, 3, 512, 513, 700, 1 << 20, 2**31 - 1])
                b = b[:at] + be32(ln) + b[at + 4 :]
                if 0 < ln < 4096:
                    b += bytes(r.randrange(256) for _ in range(ln))
            b = self.cut(r, b, 0.3)
            before = self.geom(r)[0]
            L.append(f"vgr {self.zmode(r)} {xs(b)} {nifti} {sl} {before}")
        return [Batch("ivgs", "ivgs", L, both=BOTH2, slot=SLOT2)]

    # -- §14, §16, §17: FStagsIO
    def fst_write(self, r: random.Random) -> str:
        w = r.choice(
            [
                "tag",
                "mat",
                "ctab",
                "frames",
                "geom",
                "meta",
                "labels",
                "dof",
                "scan",
                "ras",
                "rasx",
                "end",
            ]
        )
        if w == "tag":
            n = r.randint(0, 10)
            return (
                f"tag {r.choice([1, 3, 10, 11, 12, 31, 40, 0])} {n} {self.data(r, r.randint(0, n))}"
            )
        if w == "mat":
            return f"mat {r.choice([31, 44, 0, -1, 1])} {self.mat(r)[0]}"
        if w == "ctab":
            return f"ctab {self.ctab(r)[0]}"
        if w == "frames":
            n = r.choice([1, 1, 2, 0])
            return f"frames {n} " + " ".join(self.frame(r)[0] for _ in range(n))
        if w == "geom":
            return f"geom {r.choice([0, 1])} {self.geom(r)[0]} {self.geom(r)[0]}"
        if w == "meta":
            return f"meta {r.choice([0, 1, -1])} {r.choice([1, 2, 0])} {r.choice(DBITS) if r.random() < 0.3 else f64bits(r.uniform(-5, 5)):016x}"
        if w == "labels":
            x, y, z = r.randint(0, 2), r.randint(0, 2), r.randint(0, 3)
            return f"labels {x} {y} {z} " + " ".join(
                str(r.choice([0, 1, -1, 2**31 - 1, 41])) for _ in range(x * y * z)
            )
        if w == "dof":
            return f"dof {r.choice([0, 9, -1, 2**31 - 1])}"
        if w == "scan":
            pe = r.choice(["null", xs("ROW"), xs("COL"), xs(""), xs("j-"), xs("q" * 40)])
            return f"scan {self.fbit(r):08x} {self.fbit(r):08x} {r.choice(DBITS):016x} {self.fbit(r):08x} {pe}"
        if w in ("ras", "rasx"):
            return f"{w} {self.geom(r)[0]}"
        return "end"

    def fst_read(self, r: random.Random, nifti: bool) -> tuple[bytes, list[str]]:
        """One tag's stored form and the reader operations that take it."""
        w = r.choice(
            [
                "mat",
                "ctab",
                "frames",
                "geom",
                "meta",
                "labels",
                "dof",
                "scan",
                "ras",
                "rasx",
                "skip",
                "data",
            ]
        )

        def hdr(t: int, n: int) -> bytes:
            return be32(t) + be64(n)

        if w == "mat":
            bits = [self.fbit(r) for _ in range(16)]
            if nifti:
                body = b"".join(fb(x) for x in bits)
            else:
                body = self.matrix_texts(r)[:1600].ljust(1600, b"\x00")
            return hdr(31, len(body)) + body, ["t 0", "m"]
        if w == "ctab":
            _, v, n, fn, ents = self.ctab(r)
            vv = 1 if v == 1 else 2
            if vv == 1:
                ents = [(j, b"e", 1, 2, 3, 4) for j in range(n)]
            body = self.ct_bytes(vv, n, fn, ents)
            return (hdr(1, len(body)) if nifti else be32(1)) + body, ["t 0", "c"]
        if w == "frames":
            n = r.choice([1, 2])
            vals = [self.frame(r)[1] for _ in range(n)]
            body = b"".join(self.frame_bytes(v, nifti) for v in vals)
            ln = len(body) if nifti else 10 * n * 1288
            ln = r.choice([ln, ln, len(body), ln + 9, ln - 5])
            body = body.ljust(max(ln, 0), b"\x00")
            return hdr(42, ln) + body, ["t 0", f"f {n} {ln}"]
        if w == "geom":
            sl = r.choice([0, 1])
            parts = []
            for _ in range(2):
                _, ints, fl, field = self.geom(r)
                parts.append(self.geom_bytes(ints, fl, field, nifti, bool(sl)))
            body = b"".join(parts)
            tag = 10 if sl else 15
            head = hdr(tag, len(body)) if (nifti or not sl) else be32(tag)
            return head + body, ["t 0", f"g {sl} {self.geom(r)[0]} {self.geom(r)[0]}"]
        if w == "meta":
            body = be32(r.choice([0, 1])) + be32(r.choice([1, 2])) + fb(self.fbit(r))
            return hdr(13, 12) + body, ["t 0", "e"]
        if w == "labels":
            x, y, z = r.randint(1, 2), r.randint(1, 2), r.randint(1, 3)
            body = b"".join(be32(r.choice([0, 1, -1, 41])) for _ in range(x * y * z))
            return (hdr(12, len(body)) if nifti else be32(12)) + body, ["t 0", f"l {x} {y} {z}"]
        if w == "dof":
            return hdr(7, 4) + be32(r.choice([0, 9, -1])), ["t 0", "o"]
        if w == "scan":
            pe = r.choice([b"ROW\x00", b"COL\x00", b"UNKNOWN", b"j-\x00", b"", b"\x00\x00"])
            body = (
                fb(self.fbit(r))
                + fb(self.fbit(r))
                + r.choice(DBITS).to_bytes(8, "big")
                + fb(self.fbit(r))
                + pe
            )
            dl = r.choice([len(body), len(body), 20, len(body) + 4, 21])
            return hdr(45, dl) + body, ["t 0", f"s {dl}"]
        if w in ("ras", "rasx"):
            _, ints, fl, _ = self.geom(r)
            if w == "ras":
                body = b"".join(fb(x) for x in fl[3:15])
            else:
                body = b"".join(fb(x) for x in fl[15:18]) + b"".join(be32(x) for x in ints[1:4])
                body += b"".join(fb(x) for x in fl[0:3])
            return hdr(8 if w == "ras" else 9, len(body)) + body, [
                "t 0",
                f"{'r' if w == 'ras' else 'x'} {self.geom(r)[0]}",
            ]
        if w == "skip":
            body = bytes(r.randrange(256) for _ in range(r.randint(0, 9)))
            return hdr(40, len(body)) + body, [
                "t 0",
                f"k 40 {r.choice([len(body), -1, len(body) + 4, 0])}",
            ]
        body = bytes(r.randrange(256) for _ in range(r.randint(0, 9)))
        return hdr(41, len(body)) + body, ["t 0", f"d {r.choice([len(body), 0, len(body) + 3])}"]

    def ifst(self) -> list[Batch]:
        """FStagsIO: writers in a row in both forms with and without the diagnostic bits; readers
        on tag streams in both forms, as written or cut; every tag length."""
        r = self.rng("ifst")
        L = []
        for i in range(450):
            k = i % 3
            if k == 0:
                ws = " ".join(self.fst_write(r) for _ in range(r.randint(1, 3)))
                L.append(f"{self.diag(r)}fsw {r.choice([0, 1])} {r.choice([0, 1])} {ws}")
            elif k == 1:
                nifti = r.random() < 0.4
                b, ops = b"", []
                for _ in range(r.randint(1, 3)):
                    bb, oo = self.fst_read(r, nifti)
                    b += bb
                    ops += oo
                ops.append("t 0")
                L.append(
                    f"{self.diag(r)}fsr {self.zmode(r)} {xs(self.cut(r, b, 0.25))} {int(nifti)} {' '.join(ops)}"
                )
            else:
                w = r.choice(
                    [
                        "tag",
                        "mat",
                        "ctab",
                        "frames",
                        "geom",
                        "meta",
                        "labels",
                        "dof",
                        "scan",
                        "ras",
                        "rasx",
                        "end",
                    ]
                )
                n, a = r.choice([0, 1]), r.choice([0, 1])
                if w == "tag":
                    L.append(
                        f"fsl tag {r.choice([1, 10, 11, 12, 3, 31, -1])} {r.choice([0, 7, -3, 2**40])} {n} {a}"
                    )
                elif w == "mat":
                    L.append(f"fsl mat {n} {a}")
                elif w == "ctab":
                    L.append(f"fsl ctab {self.ctab(r)[0]} {n} {a}")
                elif w == "frames":
                    L.append(f"fsl frames {r.choice([0, 1, 3])} {n} {a}")
                elif w == "geom":
                    nm = [
                        xs(r.choice([b"", b"a", b"q" * 511, b"q" * 512, b"q" * 600]))
                        for _ in range(2)
                    ]
                    L.append(f"fsl geom {nm[0]} {nm[1]} {n} {a} {r.choice([0, 1])}")
                elif w == "labels":
                    L.append(
                        f"fsl labels {r.choice([1, 256, 0])} {r.choice([2, 256])} {r.choice([3, 256])} {r.choice([4, 1])} {n} {a}"
                    )
                elif w == "dof":
                    L.append(f"fsl dof {r.choice([0, 5])} {a}")
                elif w == "scan":
                    L.append(f"fsl scan {r.choice(['null', xs('ROW'), xs('')])} {a}")
                else:
                    L.append(f"fsl {w} {a}")
        return [
            Batch(
                "ifst",
                "ifst",
                L,
                both=BOTH2,
                slot=SLOT2,
                fixed_layout=True,
            )
        ]

    # -- part 2's fixed cases
    def irules2(self) -> list[Batch]:
        """§17.1's numbers cut by the end of the file at every place of the tag starts, the binary
        colour tables and FStagsIO's readers; the defects' edges (FS-177 to FS-194); every writer
        and reader with the diagnostic bits; every tag number through the tag starts."""
        g0 = gtok(
            [1, 3, 4, 5],
            [f32bits(v) for v in (1, 2, 3, -1, 0, 0, 0, 0, -1, 0, 1, 0, 10, 20, 30, 0, 0, 0)],
            b"orig.mgz",
        )
        gs = gtok(
            [1, 3, 4, 5],
            [f32bits(v) for v in (1, 2, 3, -1, 0, 0, 0, 0, -1, 0, 1, 0, 10, 20, 30, 0.25, 0, 0)],
            b"sheared.mgz",
        )
        gl = gtok([0, 7, 7, 7], [f32bits(v) for v in (4,) * 18], b"q" * 900)
        m44 = mtok(4, 4, [f32bits(v) for v in (1, 0, 0, 5, 0, 1, 0, -6, 0, 0, 1, 7.5, 0, 0, 0, 1)])
        L = []
        # --- the tag starts: every tag number, both readers, the length-less tags, tagwithzerolen
        for t in (
            1,
            2,
            3,
            4,
            7,
            8,
            9,
            10,
            11,
            12,
            13,
            14,
            15,
            20,
            22,
            23,
            24,
            30,
            31,
            32,
            33,
            40,
            41,
            42,
            43,
            44,
            45,
            -1,
            0,
            5,
        ):
            b = be32(t) + (be32(9) if t == 30 else be64(9)) + bytes(range(1, 10))
            L.append(f"tagrc {xs(b)} t d 4")
            for zl in (0, t, 31):
                L.append(f"tagrz 0 {xs(b)} t {zl}")
            for nifti in (0, 1):
                for zl in (0, t):
                    L.append(f"fsr 1 {xs(b)} {nifti} t {zl} t 0")
        # --- §17.1: a number cut by the end of the file
        for b in (
            b"\x00\x00\x00\x1e",
            b"\x00\x00\x00\x1e\xab\xcd",
            b"\x00\x00\x00\x1e\x01",
            b"\x00\x00\x00\x1f",
            b"\x00\x00\x00\x1f\x00\x00\x00\x00",
            b"\x00\x00\x00\x1f\x00\x00\x00\x00\x01\x02",
            b"\x00\x00\x00\x1f\x00\x00",
            b"\x00\x00\x00",
            b"",
            b"\xff\xff\xff\xff\x00\x00\x00",
        ):
            for pre in ("", "+gdiagno=0 "):
                L.append(f"{pre}tagrc {xs(b)} t t")
                for mode in ("0", "1", "2"):
                    L.append(f"{pre}tagrz {mode} {xs(b)} t 0 t 0")
                    for nifti in (0, 1):
                        L.append(f"{pre}fsr {mode} {xs(b)} {nifti} t 0 t 0")
        # the binary colour tables cut at every byte (version 2, version 1), with and without DIAG_SHOW
        v2 = self.ct_bytes(2, 3, b"lut", [(0, b"a", 10, 20, 30, 0), (2, b"b", 1, 2, 3, 255)])
        v1 = self.ct_bytes(1, 2, b"lut", [(0, b"a", 10, 20, 30, 0), (1, b"b", 1, 2, 3, 255)])
        for b in (v2, v1):
            for n in range(len(b) + 1):
                L.append(f"ctr 0 {xs(b[:n])}")
                L.append(f"ctr 1 0 {xs(b[:n])}")
            for n in (12, 16, 20, 24, 28, 34):
                L.append(f"+gdiag=40 ctr 0 {xs(b[:n])}")
                L.append(f"+gdiag=10000 ctr 1 0 {xs(b[:n])}")
        # FStagsIO's readers cut at every number of a whole tag, both forms
        fr0 = [
            1,
            *[f32bits(v) for v in (2, 3, 4, 5, 6)],
            f64bits(7.5),
            2,
            f32bits(8),
            f32bits(9),
            *[f32bits(v) for v in (1, 0, 0, 0, 1, 0, 0, 0, 1)],
            4,
            b"frame".ljust(1024, b"\x00"),
            3,
            m44,
            f32bits(0.5),
            1,
            *[f64bits(v) for v in (0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 1000)],
            10,
            11,
            f64bits(1.5),
            12,
            13,
            f64bits(2.5),
            14,
            15,
            f64bits(3.5),
            16,
            17,
            f64bits(4.5),
        ]
        fra = [0, *fr0[1:]]
        for nifti in (0, 1):
            body = self.frame_bytes(fr0, bool(nifti))
            ln = len(body) if nifti else 12880
            whole = body.ljust(ln, b"\x00")
            hd = be32(42) + be64(ln)
            if not nifti:
                # the runs of a frame (F prints one run's fields): the type to the label of a frame
                # of type 0, the threshold and units, the diffusion numbers of a frame of type 1
                bodya = self.frame_bytes(fra, False)
                for n in (*range(0, 33), *range(36, 81, 4)):
                    L.append(f"fsr 0 {xs(hd + bodya[:n])} 0 t 0 F 1 {ln} 0 19")
                for n in range(2720, 2729):
                    L.append(f"fsr 0 {xs(hd + bodya[:n])} 0 t 0 F 1 {ln} 23 24")
                for n in range(2728, len(body) + 1, 2):
                    L.append(f"fsr 0 {xs(hd + body[:n])} 0 t 0 F 1 {ln} 25 43")
                # the next frame's type after a frame of type 0 and after one of type 1
                for first in (bodya, body):
                    for k in range(0, 5):
                        L.append(
                            f"fsr 0 {xs(be32(42) + be64(2 * ln) + first + bodya[:k])} 0 t 0 F 2 {2 * ln} 0 0"
                        )
            else:
                # the extension: the next frame's label after a threshold
                for k in range(0, 5):
                    two = be32(42) + be64(2 * ln) + body + body[:k]
                    L.append(f"fsr 0 {xs(two)} 1 t 0 F 2 {2 * ln} 19 19")
            for n in (
                (0, 2, 4, 1104, 1106, 2722, 2730, len(body))
                if not nifti
                else (0, 2, 4, 1028, 1030, len(body))
            ):
                if n <= len(whole):
                    L.append(f"fsr 0 {xs(hd + whole[:n])} {nifti} t 0 f 1 {ln}")
            L.append(f"+gdiag=10000 fsr 1 {xs(be32(42) + be64(ln) + whole)} {nifti} t 0 f 1 {ln}")
            L.append(
                f"+gdiag=10000 fsr 1 {xs(be32(42) + be64(ln + 7) + whole + bytes(7))} {nifti} t 0 f 1 {ln + 7}"
            )
            # two frames in a row
            two = (body + self.frame_bytes([0, *fr0[1:]], bool(nifti))).ljust(2 * ln, b"\x00")
            L.append(f"fsr 1 {xs(be32(42) + be64(2 * ln) + two)} {nifti} t 0 f 2 {2 * ln}")
            # the geometries of tags 10 and 15, cut at every number
            for sl in (1, 0):
                gb = b""
                src_fl = (1, 2, 3, -1, 0, 0, 0, 0, -1, 0, 1, 0, 10, 20, 30, 0.25, 0.5, 0.75)
                for ints, fl, nm in (
                    ([1, 3, 4, 5], [f32bits(v) for v in src_fl], b"src.mgz"),
                    (
                        [1, 6, 7, 8],
                        [
                            f32bits(v)
                            for v in (2, 2, 2, 1, 0, 0, 0, 1, 0, 0, 0, 1, -1, -2, -3, 0, 0, 0)
                        ],
                        b"trg.mgz",
                    ),
                ):
                    gb += self.geom_bytes(ints, fl, nm.ljust(1024, b"\x00"), bool(nifti), bool(sl))
                tag = 10 if sl else 15
                head = be32(tag) + be64(len(gb)) if (nifti or not sl) else be32(tag)
                for n in sorted(
                    {
                        *range(0, 80, 4),
                        *range(1, 12),
                        len(gb) // 2 - 3,
                        len(gb) // 2 + 2,
                        len(gb) // 2 + 30,
                        len(gb),
                    }
                ):
                    L.append(f"fsr 0 {xs(head + gb[:n])} {nifti} t 0 G {sl} {gl} {gl}")
            # tag 13, 12, 45, 8, 9 and 7 cut at every byte
            for tag, data, op in (
                (13, be32(1) + be32(2) + fb(f32bits(0.5)), "e"),
                (12, b"".join(be32(v) for v in (1, -1, 41, 7)), "l 1 2 2"),
                (
                    45,
                    fb(f32bits(2.5))
                    + fb(f32bits(900))
                    + f64bits(0.25).to_bytes(8, "big")
                    + fb(f32bits(3))
                    + b"ROW\x00",
                    "s 24",
                ),
                (
                    8,
                    b"".join(fb(f32bits(v)) for v in (1, 0, 0, 0, 1, 0, 0, 0, 1, 5, 6, 7)),
                    f"r {g0}",
                ),
                (
                    9,
                    b"".join(fb(f32bits(v)) for v in (0, 0.5, 0))
                    + be32(9)
                    + be32(8)
                    + be32(7)
                    + b"".join(fb(f32bits(v)) for v in (1, 2, 3)),
                    f"x {g0}",
                ),
                (7, be32(77), "o"),
            ):
                head = be32(tag) + (be64(len(data)) if (nifti or tag != 12) else b"")
                for n in range(len(data) + 1):
                    L.append(f"fsr 0 {xs(head + data[:n])} {nifti} t 0 {op}")
                    if n % 4 == 0:
                        L.append(f"fsr 1 {xs(head + data[:n])} {nifti} t 0 {op}")
        # --- FS-177, FS-178: skips of lengths that cannot be had, longer than the file
        for ln in (-1, -3, 2**32 + 5, 2**40, -(2**33), 600 << 20, 7, 0):
            L.append(f"tagrc {xs(be32(40) + be64(ln) + b'abc')} t k 40 {ln} t")
            L.append(f"tagrz 1 {xs(be32(40) + be64(ln) + b'abc')} t 0 k 40 {ln} t 0")
            L.append(f"fsr 1 {xs(be32(40) + be64(ln) + b'abc')} 0 t 0 k 40 {ln} t 0")
        for ln in (2**40, 600 << 20, -5):
            body = self.frame_bytes(fr0, False)
            L.append(f"fsr 0 {xs(be32(42) + be64(ln) + body)} 0 t 0 f 1 {ln}")
        # --- FS-179, FS-180: matrix texts
        for w in (1598, 1599, 1600, 1700):
            L.append(f"tagrc {xs(b'q' * w + b' 1 2 3')} m")
        for w in (98, 99, 100, 150):
            t = (b"q" * w + b" " + b" 2" * 16).ljust(1600, b"\x00")[:1600]
            L.append(f"tagrz 0 {xs(be32(31) + be64(1600) + t)} m")
            L.append(f"fsr 0 {xs(be32(31) + be64(1600) + t)} 0 t 0 m")
        nonul = (matrix_text([f32bits(1.0)] * 16) + b" ").ljust(1600, b"7")[:1600]
        # FS-180: the sixteenth number runs to the end of the 1,600 bytes (digits, a sign, an
        # exponent's marker), or the white space before it does
        fifteen = matrix_text([f32bits(2.0)] * 15)
        ends = [
            (fifteen + b" ").ljust(1600, b"9"),
            (fifteen + b" ").ljust(1599, b"0") + b"e",
            (fifteen + b" ").ljust(1599, b" ") + b"-",
            (fifteen + b" 1.").ljust(1600, b"5"),
            fifteen.ljust(1600, b" "),
            fifteen.ljust(1600, b"\n"),
        ]
        for t in (
            nonul,
            b" ".join([b"Matrix"] + [b"1.5"] * 16).ljust(1600, b" "),
            nonul[:900],
            b"Matrix 1 2 3",
            *ends,
            ends[0][:1300],
        ):
            L.append(f"tagrz 0 {xs(be32(31) + be64(1600) + t)} m")
            L.append(f"fsr 0 {xs(be32(31) + be64(1600) + t)} 0 t 0 m")
        L.append(f"tagrc {xs(b'Matrix')} m")
        L.append(f"tagrc {xs(b'')} m")
        # --- FS-181: matrices of other sizes in every writer
        for rows, cols in ((3, 4), (4, 3), (2, 2), (5, 5), (4, 1), (1, 4)):
            mt = mtok(rows, cols, [f32bits(float(i + 1)) for i in range(rows * cols)])
            L.append(f"tagwc m 31 {mt}")
            L.append(f"tagwz 1 m 31 {mt}")
            L.append(f"fsw 1 0 mat 31 {mt}")
            L.append(f"fsw 1 1 mat 31 {mt}")
            L.append(f"fsw 1 1 mat 0 {mt}")
        # --- FS-182: a command line longer than mri_segment's 4,096 bytes
        L.append("cmdl " + " ".join(xs("a" * 1000) for _ in range(5)))
        L.append("cmdl")
        # --- FS-183: the scan parameters' lengths
        sp = fb(f32bits(2.5)) + fb(f32bits(900)) + f64bits(0.25).to_bytes(8, "big") + fb(f32bits(3))
        for dl in (0, 4, 19, 20, 21, 24, 27, 2**40, -1):
            L.append(f"fsr 0 {xs(be32(45) + be64(dl) + sp + b'COL' + b'xyz')} 1 t 0 s {dl}")
        # --- FS-184: the labels' length past 2^31
        for x, y, z, n in (
            (1024, 1024, 512, 4),
            (2048, 1024, 1024, 1),
            (65536, 32768, 1, 1),
            (1024, 1024, 511, 4),
        ):
            for nifti, add in ((0, 1), (1, 0), (1, 1)):
                L.append(f"fsl labels {x} {y} {z} {n} {nifti} {add}")
        # --- FS-185, FS-186: names in the extension and in an .mgz over longer names
        base = self.geom_bytes(
            [1, 3, 4, 5],
            [f32bits(v) for v in (1, 2, 3, -1, 0, 0, 0, 0, -1, 0, 1, 0, 10, 20, 30, 0, 0, 0)],
            b"".ljust(1024, b"\x00"),
            True,
            True,
        )[:-4]
        for ln, tail in (
            (0, b""),
            (-1, b""),
            (3, b"abc"),
            (512, b"n" * 512),
            (513, b"n" * 513),
            (600, b"n" * 600),
            (3, b""),
            (9_000_000, b"ab"),
            (8_000_000, b""),
            (2**31 - 1, b"x"),
        ):
            L.append(f"vgr 0 {xs(base + be32(ln) + tail)} 1 1 {gl}")
        mg = self.geom_bytes(
            [1, 3, 4, 5], [f32bits(1.0)] * 15, b"".ljust(1024, b"\x00"), False, True
        )[:-512]
        for nm in (b"short\x00", b"m" * 512, b"m" * 511 + b"\x00", b""):
            L.append(f"vgr 0 {xs(mg + nm)} 0 1 {gl}")
            L.append(f"vgr 1 {xs(mg + nm)} 0 1 {g0}")

        # --- FS-187 to FS-192, FS-194: the colour tables' edges
        def v2(n: int, fnl: int, fn: bytes, k: int, ents: bytes) -> bytes:
            return be32(-2) + be32(n) + be32(fnl) + fn + be32(k) + ents

        def ent(s: int, nl: int, nm: bytes) -> bytes:
            return be32(s) + be32(nl) + nm + be32(1) + be32(2) + be32(3) + be32(4)

        cases = [
            v2(3, 0, b"", 1, ent(0, 2, b"a\x00")),
            v2(3, 4, b"lut\x00", 1, ent(0, 0, b"")),
            v2(3, 4, b"lut\x00", 1, ent(0, 3, b"abc")),
            v2(3, 4, b"lut\x00", 1, ent(0, 1023, b"n" * 1023)),
            v2(3, 4, b"lut\x00", 1, ent(0, 1024, b"n" * 1024)),
            v2(3, 4, b"lut\x00", 1, ent(0, 1100, b"n" * 1100)),
            v2(3, 1100, b"f" * 1100, 1, ent(1, 2, b"a\x00")),
            v2(3, 4, b"lut\x00", 2, ent(0, 2, b"a\x00") + ent(0, 2, b"b\x00")),
            v2(3, 4, b"lut\x00", 1, ent(3, 2, b"a\x00")),
            v2(3, 4, b"lut\x00", 1, ent(8, 2, b"a\x00")),
            v2(3, 4, b"lut\x00", 1, ent(-1, 2, b"a\x00")),
            v2(3, -1, b"", 0, b""),
            v2(3, 4, b"lut\x00", 1, ent(0, -1, b"")),
            v2(-1, 4, b"lut\x00", 0, b""),
            v2(0, 4, b"lut\x00", -3, b""),
            v2(2**24 + 1, 4, b"lut\x00", 0, b""),
            v2(70000, 4, b"lut\x00", 0, b""),
            v2(3, 2**25, b"lut", 0, b""),
            be32(-3) + be32(1),
            be32(0),
            be32(-1),
        ]
        for n, nl in (
            (1, 1024),
            (1, 1030),
            (1, 1063),
            (1, 1064),
            (1, 1100),
            (1, 0),
            (70000, 2),
            (2**20 + 1, 2),
            (2, 2),
        ):
            cases.append(
                be32(n)
                + be32(4)
                + b"lut\x00"
                + be32(nl)
                + b"n" * min(nl, 1100)
                + be32(1)
                + be32(2)
                + be32(3)
                + be32(4)
            )
        cases.append(be32(1) + be32(-5))
        cases.append(be32(2) + be32(0) + be32(-7))
        for b in cases:
            L.append(f"ctr 0 {xs(b)}")
            L.append(f"ctr 1 0 {xs(b)}")
            L.append(f"ctr 1 1 {xs(b)}")
        # FS-194: a first-version table with empty places, written and read back
        L.append("ctw 0 " + ctok(1, 4, b"lut", [(0, b"a", 1, 2, 3, 0), (2, b"c", 4, 5, 6, 7)]))
        L.append(
            f"ctr 0 {xs(be32(4) + be32(4) + b'lut' + bytes(1) + be32(2) + b'a' + bytes(1) + be32(1) + be32(2) + be32(3) + be32(255) + be32(2) + b'c' + bytes(1) + be32(4) + be32(5) + be32(6) + be32(248))}"
        )
        for v in (0, 3, -2, 1, 2):
            tok = ctok(v, 2, b"lut", [(1, b"b", 1, 2, 3, 4)])
            for s in ("0", "1", "2", "0n", "1n"):
                L.append(f"+gdiag=40 ctw {s} {tok}")
        L.append("ctw 0 null")
        L.append("ctw 1 null")
        # --- FS-193: the extension's geometry lengths and names past 512 bytes
        for a, b in ((b"q" * 600, b"r" * 513), (b"q" * 512, b""), (b"", b"")):
            for sl in (0, 1):
                L.append(f"fsl geom {xs(a)} {xs(b)} 1 1 {sl}")
                L.append(f"fsl geom {xs(a)} {xs(b)} 1 0 {sl}")
                L.append(f"fsl geom {xs(a)} {xs(b)} 0 1 {sl}")
        L.append(f"fsw 0 1 geom 0 {gtok([1, 1, 1, 1], [f32bits(1.0)] * 18, b'q' * 600)} {g0}")
        L.append(f"fsw 0 1 geom 1 {gs} {gl}")
        L.append(f"fsw 0 0 geom 1 {gs} {gl}")
        L.append(f"fsw 0 0 geom 0 {gs} {gl}")
        # --- every writer and reader with the diagnostic bits; the colour table writer without a table
        frt = ftok(fr0)
        for gd in ("+gdiag=10000 ", "+gdiag=40 ", ""):
            for nifti in (0, 1):
                L.append(
                    f"{gd}fsw 1 {nifti} tag 3 4 {xs(b'abcd')} tag 1 2 {xs(b'xy')} mat 31 {m44} ctab "
                    f"{ctok(2, 3, b'lut', [(1, b'b', 1, 2, 3, 4)])} frames 1 {frt} geom 1 {gs} {g0} meta 1 2 "
                    f"{f64bits(0.5):016x} labels 1 2 2 1 2 3 4 dof 9 scan 40000000 41000000 "
                    f"{f64bits(0.25):016x} 40400000 {xs('ROW')} scan 0 0 0 0 null ras {gs} rasx {gs} end"
                )
        # a double stored as a float (the frames' TM, the morph's exp_k): rounding, overflow, NaNs
        for tm in (
            0x7FF8000000012345,
            0x7FF0000000000001,
            0xFFF8000000000000,
            0x7FF4000020000001,
            0x47EFFFFFEFFFFFFF,
            0x47EFFFFFF0000000,
            0x3FF0000010000000,
            0x3FF0000030000000,
            0xC7F0000000000000,
            0x36A0000000000000,
            0x8000000000000000,
        ):
            L.append(f"fsw 0 0 frames 1 {ftok([*fr0[:6], tm, *fr0[7:]])} meta 0 0 {tm:016x}")
        L.append("fsw 1 1 ctab null")
        L.append("fsw 1 0 ctab null")
        L.append(f"fsw 1 0 frames 1 {ftok([*fr0[:22], 'm0/4', *fr0[23:]])}")
        L.append(f"fsw 1 0 frames 1 {ftok([*fr0[:22], 'null', *fr0[23:]])}")
        for vv in (0, 1):
            L.append(f"vgw 1 {vv} 0 {gl}")
            L.append(f"vgw 1 {vv} 1 {gs}")
        return [
            Batch(
                "irules2",
                "irules2",
                L,
                both=BOTH2,
                slot=SLOT2,
                fixed_layout=True,
            )
        ]

    # ---- part 3 (§19 to §23) ---------------------------------------------------------------------

    #: NumPy type strings and their item sizes: every one the reader takes, in both byte orders, and
    #: others (float64, bool, int8, complex, float16, Unicode, native and no order marks)
    NPY_DTYPES: ClassVar[list[tuple[str, int]]] = [
        ("<f4", 4),
        ("<f4", 4),
        ("<f4", 4),
        ("|u1", 1),
        ("<u1", 1),
        ("<i2", 2),
        ("<i4", 4),
        ("<i8", 8),
        ("<u2", 2),
        (">f4", 4),
        (">i2", 2),
        (">i4", 4),
        (">i8", 8),
        (">u2", 2),
        ("|u2", 2),
        ("=f4", 4),
        ("<f8", 8),
        ("|b1", 1),
        ("|i1", 1),
        ("<c8", 8),
        ("<u4", 4),
        ("<f2", 2),
        ("<U3", 12),
        (">f8", 8),
        ("<i4294967300", 4),
    ]

    @staticmethod
    def npy_shape(r: random.Random, shape: list[int]) -> str:
        parts = [f"{v}L" if r.random() < 0.04 else str(v) for v in shape]
        if not shape:
            return "()"
        if len(shape) == 1:
            return f"({parts[0]},)"
        return "(" + ", ".join(parts) + ")"

    def npy_file(self, r: random.Random, small: bool) -> bytes:
        """A .npy file as NumPy writes it (its dictionary, padding, newline and data), sometimes
        changed: other versions and alignments, keys missing, swapped, repeated or unknown, odd
        values, a changed header length, a cut, a changed byte or bytes added."""
        ndim = r.choice([0] + [1] + [2] * 2 + [3] * 12 + [4] * 12 + [5])
        limit = 24 if small else 300
        shape: list[int] = []
        total = 1
        for _ in range(ndim):
            v = 1 if r.random() < 0.15 else min(r.randint(1, 5), max(1, limit // total))
            total *= v
            shape.append(v)
        if shape and r.random() < 0.03:
            shape[r.randrange(len(shape))] = r.choice([0, -1, 4294967297])
        n_items = max(0, min(4096, total if all(v > 0 for v in shape) else 0))
        # the first 16 types are read (=f4 swapped), the others refused
        dtype, size = r.choice(self.NPY_DTYPES[:16] if r.random() < 0.85 else self.NPY_DTYPES[16:])
        fo = "True" if r.random() < 0.3 else "False"
        if r.random() < 0.03:
            fo = r.choice(["0", "false", "1", "Tru", "None"])
        items = [
            f"'descr': '{dtype}'",
            f"'fortran_order': {fo}",
            f"'shape': {self.npy_shape(r, shape)}",
        ]
        k = r.random()
        if k < 0.03:
            items.pop(r.randrange(3))
        elif k < 0.06:
            items[0], items[2] = items[2], items[0]
        elif k < 0.09:
            items.insert(r.randrange(3), "'foo': 7")
        elif k < 0.11:
            items.append(f"'shape': {self.npy_shape(r, shape)}")
        sep = "," if r.random() < 0.05 else ", "
        d = "{" + sep.join(items) + sep + "}" if r.random() < 0.8 else "{" + ", ".join(items) + "}"
        k = r.random()
        major, minor = (
            (3, 0)
            if k < 0.02
            else (3, 1)
            if k < 0.03
            else (0, 0)
            if k < 0.04
            else (4, 0)
            if k < 0.05
            else (2, 0)
            if k < 0.2
            else (1, r.choice([0, 0, 0, 1]))
        )
        lb = 2 if major == 1 else 4
        align = r.choice([64, 64, 64, 64, 64, 16, 16, 1, 7])
        body = d.encode()
        base = 6 + 2 + lb + len(body) + 1
        body += b" " * ((align - base % align) % align)
        if r.random() > 0.015:
            body += b"\n"
        elif r.random() < 0.5:
            body += b" "
        hl = len(body)
        if r.random() < 0.04:
            hl = r.choice([hl + r.randint(1, 20), max(0, hl - r.randint(1, 20)), 0])
        f = b"\x93NUMPY" + bytes([major, minor]) + hl.to_bytes(8, "little")[:lb] + body
        f += bytes(
            r.randrange(256) if r.random() < 0.3 else (i * 7 + 1) & 0xFF
            for i in range(n_items * size)
        )
        k = r.random()
        if k < 0.05:
            f = f[: r.randint(0, len(f))]
        elif k < 0.08 and f:
            i = r.randrange(len(f))
            f = f[:i] + bytes([r.randrange(256)]) + f[i + 1 :]
        elif k < 0.11:
            f = f[: max(0, len(f) - r.randint(1, 9))]
        elif k < 0.13:
            f += b"\xab" * 5
        return f

    def inpy(self) -> list[Batch]:
        """.npy files read (§20): NumPy's headers and data of every type, order and shape, changed
        as npy_file says; verbose on small arrays; the fixture's names."""
        r = self.rng("inpy")
        L = []
        for _ in range(400):
            if r.random() < 0.04:
                L.append(f"npy @{r.choice(['missing', 'd', 'f', 'nr'])} {r.choice([0, 1])}")
                continue
            v = 1 if r.random() < 0.15 else 0
            L.append(f"npy {xs(self.npy_file(r, v == 1))} {v}")
        return [Batch("inpy", "inpy", L, both=BOTH3)]

    #: gifticlib's data-type codes (the NIfTI codes) and others; each with its item size
    GII_TYPES: ClassVar[dict[int, int]] = {
        2: 1,
        4: 2,
        8: 4,
        16: 4,
        32: 8,
        64: 8,
        128: 3,
        256: 1,
        512: 2,
        768: 4,
        1024: 8,
        1280: 8,
        1536: 16,
        1792: 16,
        2048: 32,
        2304: 4,
        0: 4,
        7: 4,
        -1: 4,
    }

    def gdv_line(self, r: random.Random) -> str:
        a = 0 if r.random() < 0.04 else 1 if r.random() < 0.06 else 2
        ord_ = r.choice([1] * 9 + [2] * 9 + [0, 3])
        ndim = r.choice([1] * 6 + [2] * 12 + [0, 3])
        d0, d1 = (
            (r.randint(1, 5), r.randint(1, 5))
            if r.random() < 0.9
            else (r.randint(0, 5), r.randint(0, 5))
        )
        t = r.choice(
            [
                2,
                4,
                8,
                16,
                16,
                16,
                64,
                64,
                256,
                512,
                768,
                2,
                4,
                8,
                256,
                512,
                768,
                32,
                128,
                1024,
                1536,
                0,
                7,
                -1,
            ]
        )
        row = r.randint(-1, d0) if r.random() < 0.25 else r.randint(0, max(0, d0 - 1))
        col = (
            r.randint(-1, d1)
            if r.random() < 0.25
            else r.randint(0, max(0, (d1 if ndim == 2 else 1) - 1))
        )
        n = d0 * (d1 if ndim == 2 else 1) * self.GII_TYPES[t]
        data = bytes(r.randrange(256) for _ in range(n))
        return f"gdv {a} {ord_} {ndim} {d0} {d1} {t} {row} {col} {xs(data)}"

    def igii(self) -> list[Batch]:
        """The two GIFTI helpers (§22): arrays added at every verbosity, to no image or an image;
        values of every type, order and dimension count, inside and outside the extents."""
        r = self.rng("igii")
        L = []
        for _ in range(100):
            L.append(
                f"gda {r.choice([0, 1, 1, 2, 4, 5, 6, 7])} {0 if r.random() < 0.1 else 1} {r.randint(1, 4)}"
            )
        for _ in range(300):
            L.append(self.gdv_line(r))
        return [Batch("igii", "igii", L, both=BOTH3)]

    @staticmethod
    def dti_fbit(r: random.Random, finite: bool) -> int:
        k = r.random()
        if k < 0.1 and not finite:
            return r.choice(
                [0x7F800000, 0xFF800000, 0x7FC00000, 0xFFC00000, 0x7F800001, 0x7FA0BEEF]
            )
        if k < 0.25:
            return r.choice(
                [
                    0,
                    0x80000000,
                    0x3F800000,
                    0xBF800000,
                    0x7F7FFFFF,
                    0x00000001,
                    0x3DCCCCCD,
                    0x3F3504F3,
                    0x4E6E6B28,
                ]
            )
        if k < 0.3 and not finite:
            return r.getrandbits(32)
        return f32bits(r.randint(-16, 16) / 8.0)

    def dti_mat(self, r: random.Random, rows: int, cols: int, finite: bool) -> str:
        if rows < 0:
            return "null"
        return mtok(rows, cols, [self.dti_fbit(r, finite) for _ in range(rows * cols)])

    def psn_name(self, r: random.Random) -> bytes:
        def num() -> str:
            k = r.random()
            if k < 0.15:
                return r.choice(
                    [
                        "",
                        "x",
                        "1e",
                        "inf",
                        "-nan",
                        "nan(12)",
                        "0x1p3",
                        "1e400",
                        " 5",
                        "+.5",
                        "1e-400",
                        "-0",
                        "INF",
                    ]
                )
            if k < 0.3:
                return f"{r.randint(0, 3000)}.{r.randint(0, 99)}"
            return str(r.randint(0, 3000))

        s = r.choice([b"ep_b", b"ep_b", b"ep_b", b"xx_y", b"ep_", b"", b"ep_b#"]) + num().encode()
        if r.random() > 0.12:
            s += b"#"
        s += (
            r.choice(["", "x", "-3", "99999999999", "2147483648", " 7", "12abc", "+5", "0x10"])
            if r.random() < 0.15
            else str(r.randint(0, 60))
        ).encode()
        if r.random() < 0.04:
            k = r.choice([98, 99, 100])
            at = min(4, len(s)) if r.random() < 0.5 else len(s)
            s = s[:at] + b"5" * k + s[at:]
        if r.random() < 0.06:
            s = bytes(r.randint(1, 255) for _ in range(r.randint(0, 12)))
        return s

    def bcs_line(self, r: random.Random) -> str:
        pre = r.choice(["", "", "", "+gdiagno=0 ", "+gdiagno=1 "])
        cur = r.choice([0, 1, 2, 2, 1, 3, -1])
        des = r.choice([1, 2, 1, 2, 0, 3, -1])
        if r.random() < 0.08:
            cos = [0] * 9 if r.random() < 0.5 else [f32bits(1.0), 0, 0, 0, 0, 0, 0, 0, f32bits(1.0)]
        elif r.random() < 0.05:
            cos = [self.dti_fbit(r, False) for _ in range(9)]
        else:
            cos = [f32bits(r.randint(-16, 16) / 8.0) for _ in range(9)]
        rows = -1 if r.random() < 0.08 else r.randint(0, 4)
        cols = r.choice([3, 3, 3, 3, 3, 1, 2, 4, 0])
        m = self.dti_mat(r, rows, cols, r.random() < 0.7)
        return f"{pre}bcs {cur} {des} " + " ".join(f"{c:08x}" for c in cos) + f" {m}"

    def idti(self) -> list[Batch]:
        """The diffusion files and names (§23): b-value and gradient files of 0 to 4 rows and 0 to 4
        columns of every float class, into names that cannot be written; pulse-sequence names; the
        gradients' space changes."""
        r = self.rng("idti")
        L = []
        for _ in range(150):
            w = r.choice(["v", "g"])
            rows = -1 if r.random() < 0.04 else r.randint(0, 4)
            cols = (
                r.choice([1, 1, 1, 1, 0, 2, 3]) if w == "v" else r.choice([3, 3, 3, 3, 1, 2, 4, 0])
            )
            name = r.choice(["o.txt"] * 8 + ["d", "ro/y", "nowhere/x", ""])
            L.append(f"bvw {w} {self.dti_mat(r, rows, cols, False)} {xs(name)}")
        for _ in range(150):
            L.append(f"psn {xs(self.psn_name(r))}")
        for _ in range(200):
            L.append(self.bcs_line(r))
        return [Batch("idti", "idti", L, both=BOTH3)]

    @staticmethod
    def npy_bytes(
        dict_text: bytes,
        major: int = 1,
        minor: int = 0,
        align: int = 64,
        newline: bool = True,
        hl: int | None = None,
        data: bytes = b"",
    ) -> bytes:
        """A .npy file from its dictionary's text: NumPy's padding to `align` bytes, the newline, the
        header length (or `hl`), then the data."""
        lb = 2 if major == 1 else 4
        body = dict_text
        base = 6 + 2 + lb + len(body) + (1 if newline else 0)
        body += b" " * ((align - base % align) % align)
        if newline:
            body += b"\n"
        n = len(body) if hl is None else hl
        return b"\x93NUMPY" + bytes([major, minor]) + n.to_bytes(8, "little")[:lb] + body + data

    def irules3(self) -> list[Batch]:
        """Part 3's fixed cases: the .npy reader's versions, lengths, alignments, keys, values,
        shapes, types, byte orders, data lengths and orders (FS-199 to FS-213); the GIFTI helpers'
        failures and every type (FS-214 to FS-216); the diffusion writers, names and space changes
        (FS-217 to FS-220)."""
        L: list[str] = []
        nb = self.npy_bytes

        def dct(descr: str = "<f4", fo: str = "False", shape: str = "(2, 3, 4)") -> bytes:
            return f"{{'descr': '{descr}', 'fortran_order': {fo}, 'shape': {shape}, }}".encode()

        d24 = bytes((i * 7 + 1) & 0xFF for i in range(24 * 4))
        std = nb(dct(), data=d24)
        # versions and the length field (FS-199, FS-200)
        for major, minor in (
            (1, 0),
            (1, 1),
            (2, 0),
            (2, 7),
            (3, 0),
            (3, 1),
            (0, 0),
            (4, 0),
            (7, 0),
            (255, 255),
        ):
            for v in (0, 1):
                L.append(f"npy {xs(nb(dct(), major, minor, data=d24))} {v}")
        for cut in (0, 3, 6, 7, 8, 9, 10, 11, 12, 20):
            L.append(f"npy {xs(std[:cut])} 1")
        for magic in (b"\x93NUMPZ", b"xNUMPY", b"\x93numpy"):
            L.append(f"npy {xs(magic + std[6:])} 0")
        # the header text cut by the end of the file, or longer than its length says (FS-202, FS-203)
        for k in (1, 10, 40, 60):
            L.append(f"npy {xs(std[: 10 + k])} 1")
        h = nb(dct(), hl=200, data=d24)
        L.append(f"npy {xs(h)} 0")
        L.append(f"npy {xs(nb(dct(), newline=False, align=1, data=d24))} 0")
        L.append(f"npy {xs(nb(dct()[:-2], newline=False, align=1))} 0")
        L.append(f"npy {xs(nb(dct(), hl=10, data=d24))} 0")
        # alignments (FS-213) and long headers
        for al in (1, 2, 7, 16, 64, 128):
            for v in (0, 1):
                L.append(f"npy {xs(nb(dct(), align=al, data=d24))} {v}")
        for major, size in ((1, 65535), (2, 70000)):
            text = dct() + b" " * (size - 1 - len(dct()))
            L.append(f"npy {xs(nb(text, major, align=1, data=d24))} 0")
        # keys: missing (FS-207), reordered, repeated, unknown, with odd text
        for t in (
            b"{'fortran_order': False, 'shape': (2, 3, 4), }",
            b"{'descr': '<f4', 'shape': (2, 3, 4), }",
            b"{'descr': '<f4', 'fortran_order': False, }",
            b"{}",
            b"{'shape': (2, 3, 4), 'descr': '<f4', 'fortran_order': False, }",
            b"{'descr': '<f4', 'fortran_order': False, 'shape': (2, 3), 'shape': (4,1), }",
            b"{'descr': '<i2', 'descr': '<f4', 'fortran_order': False, 'shape': (2, 3, 4), }",
            b"{'foo': 'bar', 'descr': '<f4', 'fortran_order': False, 'shape': (2, 3, 4), }",
            b"{'foo': 'x:y', 'descr': '<f4', 'fortran_order': False, 'shape': (2, 3, 4), }",
            b"{'descr' : '<f4', 'fortran_order': False, 'shape': (2, 3, 4), }",
            b"{'descr':'<f4','fortran_order':False,'shape':(2,3,4),}",
            b"{'descr'\n: '<f4', 'fortran_order': False, 'shape': (2, 3, 4), }",
            b"{'desc\x00r': '<f4', 'fortran_order': False, 'shape': (2, 3, 4), }",
            b"{'descr': '<f', 'fortran_order': False, 'shape': (2, 3, 4), }",
            b"{'descr': '<f4x', 'fortran_order': False, 'shape': (2, 3, 4), }",
            b"{'descr': '<f4294967300', 'fortran_order': False, 'shape': (2, 3, 4), }",
            b"{'descr': '<f99999999999999999999', 'fortran_order': False, 'shape': (2, 3, 4), }",
            b"{'descr': '<f\n4', 'fortran_order': False, 'shape': (2, 3, 4), }",
            b"{'descr': <f4, 'fortran_order': False, 'shape': (2, 3, 4), }",
        ):
            for v in (0, 1):
                L.append(f"npy {xs(nb(t, data=d24))} {v}")
        # fortran_order's values (FS-210)
        for fo in ("True", "False", "False ", "0", "1", "None", "false", "Tru"):
            L.append(f"npy {xs(nb(dct(fo=fo), data=d24))} 1")
        last = b"{'descr': '<f4', 'shape': (2, 3, 4), 'fortran_order': False}"
        L.append(f"npy {xs(nb(last, data=d24))} 0")
        # shapes (FS-204, FS-205, FS-206, the squeeze, the sign, the suffix, the wrap)
        for sh, n in (
            ("(3,)", 3),
            ("(3, )", 3),
            ("(3,,4)", 12),
            ("()", 1),
            ("(1, 1)", 1),
            ("(1,)", 1),
            ("(1, 3, 1)", 3),
            ("(1, 1, 2)", 2),
            ("(1, 3, 4, 1)", 12),
            ("(2, 1, 3)", 6),
            ("(1, 2, 3, 4)", 24),
            ("(2, 3, 4, 1, 1)", 24),
            ("(1, 1, 2, 3, 4)", 24),
            ("(-1, 2, 2)", 4),
            ("(2L, 3L, 4L)", 24),
            ("(4294967298, 2, 2)", 8),
            ("(2 3, 2, 2)", 8),
            ("(2, 2, 2, 2, 2)", 32),
            ("(2, 2, 2, 2, 2, 1)", 32),
            ("(0, 2, 2)", 0),
            ("(2, 0, 2)", 0),
            ("(x, 2, 3, 4)", 24),
            ("[2, 3, 4]", 24),
            ("(2, 3)", 6),
            ("(3, 4)", 12),
            ("(5,1,1)", 5),
            ("(1, 1, 1, 3)", 3),
            ("(1, 4, 1, 1)", 4),
        ):
            data = bytes((i * 7 + 1) & 0xFF for i in range(n * 4))
            for v in (0, 1):
                L.append(f"npy {xs(nb(dct(shape=sh), data=data))} {v}")
            L.append(f"npy {xs(nb(dct(fo='True', shape=sh), data=data))} 0")
        # types and byte orders (FS-208), each in both orders of the array
        for descr, size in (
            ("<f4", 4),
            (">f4", 4),
            ("=f4", 4),
            ("|f4", 4),
            ("<i2", 2),
            (">i2", 2),
            ("<i4", 4),
            (">i4", 4),
            ("<i8", 8),
            (">i8", 8),
            ("|u1", 1),
            ("<u1", 1),
            (">u1", 1),
            ("<u2", 2),
            (">u2", 2),
            ("|u2", 2),
            ("<f8", 8),
            ("<f2", 2),
            ("|b1", 1),
            ("|i1", 1),
            ("<c8", 8),
            ("<u4", 4),
            ("<U1", 4),
            ("|O", 8),
            ("<V4", 4),
            ("<i16", 16),
        ):
            data = bytes((i * 37 + 11) & 0xFF for i in range(12 * size))
            for fo in ("False", "True"):
                L.append(f"npy {xs(nb(dct(descr=descr, fo=fo, shape='(2, 3, 2)'), data=data))} 1")
        # data shorter or longer than the array (FS-212)
        for k in (-1, -4, -24, -95, -96, 5):
            L.append(f"npy {xs(nb(dct(), data=d24[:k] if k < 0 else d24 + bytes(k)))} 1")
            L.append(f"npy {xs(nb(dct(fo='True'), data=d24[:k] if k < 0 else d24 + bytes(k)))} 0")
        # four-dimensional arrays in both orders (C order verbose: FS-209's lines)
        d4 = bytes((i * 5 + 3) & 0xFF for i in range(24 * 2))
        for fo in ("False", "True"):
            for v in (0, 1):
                L.append(
                    f"npy {xs(nb(dct(descr='<i2', fo=fo, shape='(2, 3, 2, 2)'), data=d4))} {v}"
                )
        L.append(f"npy {xs(nb(dct(descr='<i2', shape='(2, 2, 3, 2)'), major=2, data=d4))} 0")
        # the GIFTI helpers (FS-214, FS-215, FS-216)
        for v in (0, 3, 4, 5, 6):
            for n in (0, 1):
                for k in (1, 3):
                    L.append(f"gda {v} {n} {k}")
        dbl = struct.pack("<d", 1.5) + struct.pack("<d", -2.25)
        L.append(f"gdv 0 1 2 2 1 16 0 0 {xs(bytes(8))}")
        L.append(f"gdv 1 1 2 2 1 16 0 0 {xs(b'')}")
        for t, size in sorted(self.GII_TYPES.items()):
            data = bytes((i * 29 + 200) & 0xFF for i in range(2 * 3 * size))
            for ord_ in (1, 2):
                for row, col in ((0, 0), (1, 2), (1, 0), (0, 2)):
                    L.append(f"gdv 2 {ord_} 2 2 3 {t} {row} {col} {xs(data)}")
        L.append(f"gdv 2 1 2 1 2 32 0 1 {xs(dbl)}")
        L.append(f"gdv 2 2 1 2 0 32 1 0 {xs(dbl)}")
        for ndim, d0, d1, row, col in (
            (1, 3, 0, 2, 0),
            (1, 3, 9, 2, 0),
            (1, 3, 0, 1, 1),
            (1, 3, 0, 1, -1),
            (1, 3, 0, 3, 0),
            (0, 3, 3, 0, 0),
            (3, 3, 3, 0, 0),
            (-1, 3, 3, 0, 0),
            (2, 3, 2, 3, 0),
            (2, 3, 2, 0, 2),
            (2, 3, 2, -1, 0),
            (2, 3, 2, 0, -1),
            (2, 0, 2, 0, 0),
            (2, 3, 0, 0, 0),
        ):
            for ord_ in (1, 2, 0, 3):
                L.append(f"gdv 2 {ord_} {ndim} {d0} {d1} 16 {row} {col} {xs(bytes(range(24)))}")
        for bits in (0x7F800001, 0xFFC00000, 0x00000001, 0x80000000, 0x7F7FFFFF):
            L.append(f"gdv 2 1 1 1 0 16 0 0 {xs(struct.pack('<I', bits))}")
        for t, b in (
            (256, b"\x80"),
            (768, b"\xff\xff\xff\xff"),
            (8, b"\x00\x00\x00\x80"),
            (4, b"\x00\x80"),
        ):
            L.append(f"gdv 2 1 1 1 0 {t} 0 0 {xs(b)}")
        # the diffusion writers (FS-217, FS-218)
        sp = [
            0x7FC00000,
            0xFFC00000,
            0x7F800000,
            0xFF800000,
            0x80000000,
            0x00000001,
            0x7F7FFFFF,
            0x501502F9,
            0x3DCCCCCD,
            0xBF800000,
        ]
        for w in ("v", "g"):
            L.append(f"bvw {w} null {xs('o.txt')}")
            for rows, cols in (
                (0, 0),
                (1, 0),
                (2, 0),
                (3, 1),
                (3, 2),
                (3, 3),
                (2, 4),
                (0, 3),
                (4, 1),
                (1, 2),
            ):
                bits = [sp[(i * 3 + rows) % len(sp)] for i in range(rows * cols)]
                L.append(f"bvw {w} {mtok(rows, cols, bits)} {xs('o.txt')}")
            for name in ("d", "ro/y", "nowhere/x", "", "o.txt/x"):
                L.append(f"bvw {w} {mtok(1, 3, [f32bits(1.0)] * 3)} {xs(name)}")
            L.append(f"bvw {w} {mtok(len(sp), 3, [b for b in sp for _ in range(3)])} {xs('o.txt')}")
        # pulse-sequence names (FS-219)
        for s in (
            b"",
            b"ep_b",
            b"ep_b1#",
            b"ep_b10#",
            b"ep_b1#2",
            b"ep_b1000#3",
            b"ep_b#12",
            b"ep_b##12",
            b"xxxx500#7",
            b"ep_b500#",
            b"ep_b500",
            b"ep_b5.5#-3",
            b"ep_b1e3#3",
            b"ep_binf#1",
            b"ep_bnan#1",
            b"ep_b-nan#1",
            b"ep_bnan(1)#1",
            b"ep_b0x1p3#1",
            b"ep_b1e400#1",
            b"ep_b1e-400#1",
            b"ep_b 7#  8",
            b"ep_b+.5#+5",
            b"ep_bx#y",
            b"ep_b5#99999999999",
            b"ep_b5#2147483648",
            b"ep_b5#-2147483649",
            b"ep_b5#12abc",
            b"ep_b5#0x10",
            b"ep_b\x005#1",
            b"ep_b5#\x001",
            b"ep#b5#1",
            b"abc#def",
            b"ep_b5x#1",
            b"ep_b5e#1",
            b"ep_b" + b"5" * 98 + b"#1",
            b"ep_b" + b"5" * 99 + b"#1",
            b"ep_b1#" + b"7" * 99,
            b"ep_b" + b"5" * 100 + b"#1",
            b"ep_b1#" + b"7" * 100,
            b"ep_b" + b"5" * 150 + b"#1",
            b"ep_b" + b"5" * 150,
        ):
            L.append(f"psn {xs(s)}")
        # the gradients' space changes (FS-220)
        idc = [f32bits(1.0), 0, 0, 0, f32bits(1.0), 0, 0, 0, f32bits(1.0)]
        rot = [0, f32bits(1.0), 0, f32bits(-1.0), 0, 0, 0, 0, f32bits(0.5)]
        odd = [
            f32bits(0.375),
            f32bits(-1.25),
            f32bits(2.0),
            f32bits(0.5),
            f32bits(0.125),
            f32bits(-0.75),
            f32bits(1.0),
            f32bits(1.0),
            f32bits(-1.5),
        ]
        sing = [f32bits(1.0), f32bits(2.0), 0, f32bits(2.0), f32bits(4.0), 0, 0, 0, f32bits(1.0)]
        grads = mtok(3, 3, [f32bits(x) for x in (1.0, 0.0, 0.0, 0.5, -0.25, 2.0, 0.1, 0.2, 0.3)])

        def cs(c: list[int]) -> str:
            return " ".join(f"{b:08x}" for b in c)

        for pre in ("", "+gdiagno=1 "):
            for cur in (0, 1, 2, 3):
                for des in (0, 1, 2, 3, -1):
                    L.append(f"{pre}bcs {cur} {des} {cs(odd)} {grads}")
            L.append(f"{pre}bcs 1 2 {cs(odd)} null")
            L.append(f"{pre}bcs 1 2 {cs(sing)} {grads}")
            L.append(f"{pre}bcs 2 1 {cs(sing)} {grads}")
            L.append(f"{pre}bcs 1 2 {cs([0] * 9)} {grads}")
        for c in (idc, rot, odd):
            for cur, des in ((1, 2), (2, 1)):
                for rows, cols in (
                    (0, 3),
                    (1, 1),
                    (2, 1),
                    (3, 1),
                    (1, 2),
                    (3, 2),
                    (2, 4),
                    (1, 0),
                    (3, 0),
                ):
                    bits = [f32bits(0.5 * ((i % 5) - 2)) for i in range(rows * cols)]
                    L.append(f"bcs {cur} {des} {cs(c)} {mtok(rows, cols, bits)}")
                for bad in (0x7F800000, 0xFF800000, 0x7FC00000, 0x7F800001):
                    bits = [bad, 0, 0, f32bits(1.0), f32bits(0.5), 0, 0, 0, f32bits(1.0)]
                    L.append(f"bcs {cur} {des} {cs(c)} {mtok(3, 3, bits)}")
        for bad in (0x7F800000, 0x7FC00000):
            L.append(f"bcs 1 2 {cs([bad, *odd[1:]])} {grads}")
            L.append(f"bcs 2 1 {cs([bad, *odd[1:]])} {grads}")
        return [Batch("irules3", "irules3", L, both=BOTH3)]

    # -- part 4 (§25-33): the volume format probe

    #: §26's extension words and a few others
    FMT_EXTS: ClassVar[list[str]] = [
        *[
            "gz",
            "ae",
            "sae",
            "csae",
            "m3z",
            "m3d",
            "cor",
            "minc",
            "mnc",
            "spm",
            "analyze",
            "analyze3d",
            "analyze4d",
            "img",
            "mgh",
            "mgz",
            "gca",
        ],
        *[
            "signa",
            "ge",
            "genesis",
            "gelx",
            "lx",
            "bshort",
            "bfloat",
            "bhdr",
            "siemens",
            "ima",
            "dicom",
            "siemens_dicom",
            "brik",
            "afni",
        ],
        *[
            "sdt",
            "varian",
            "otl",
            "outline",
            "gdf",
            "bruker",
            "ximg",
            "nifti1",
            "nii",
            "nrrd",
            "mat",
            "svs",
            "tif",
            "tiff",
            "jpg",
            "jpeg",
            "pgm",
        ],
        *[
            "ppm",
            "pbm",
            "rgb",
            "curv",
            "gii",
            "vtk",
            "label",
            "annot",
            "npy",
            "hdr",
            "txt",
            "w",
            "spr",
            "MR",
            "BRIK",
            "x",
        ],
    ]
    #: the format tests of §28-31 by the probe's names
    FMT_TESTS: ClassVar[list[str]] = [
        *[
            "cor",
            "brik",
            "siemens",
            "genesis",
            "gelx",
            "analyze",
            "mnc",
            "mgh",
            "bshort",
            "bfloat",
            "bhdr",
            "sdt",
            "gdf",
            "otl",
        ],
        *["ximg", "nifti1", "nii", "nrrd", "curv", "signa", "bruker"],
    ]
    #: the contents a case file may hold (fmt_content)
    FMT_KINDS: ClassVar[list[str]] = [
        *[
            "zero",
            "nii",
            "nii_bad",
            "nifti1",
            "nifti1_bad",
            "analyze",
            "analyze_bad",
            "genesis",
            "genesis_bad",
            "gelx",
        ],
        *[
            "minc",
            "minc_bad",
            "nrrd",
            "nrrd_bad",
            "curv",
            "curv_bad",
            "siemens",
            "siemens_bad",
            "signa",
            "signa_bad",
        ],
        *["dicom", "dicom_bad", "text"],
    ]

    @staticmethod
    def cases_of(r: random.Random, s: str) -> list[str]:
        """A word as written, upper-case and in a random mix of cases."""
        return [s, s.upper(), "".join(c.upper() if r.random() < 0.5 else c for c in s)]

    def fmt_content(self, r: random.Random, kind: str) -> tuple[int, dict[int, bytes]]:
        """A case file's size and its non-zero bytes for a content kind (§28's tests: right or
        broken by one check, or cut)."""
        cut = r.random() < 0.15
        if kind == "zero":
            return r.choice([0, 1, 3, 348, 400]), {}
        if kind == "text":
            return 40, {0: bytes(r.choice(b"abcNRDFIMG \n") for _ in range(40))}
        if kind in ("nii", "nii_bad", "nifti1", "nifti1_bad"):
            magic = b"n+1\0" if kind.startswith("nii") else b"ni1\0"
            if kind.endswith("bad"):
                magic = r.choice([b"n+2\0", b"ni1\0" if magic[1] == 0x2B else b"n+1\0", b"n+1 "])
            return (r.randint(344, 347) if cut else r.choice([348, 352, 400])), {344: magic}
        if kind in ("analyze", "analyze_bad"):
            size = 348
            w = {0: be32(348), 32: be32(16384), 38: b"r"}
            if kind == "analyze_bad":
                k = r.randint(0, 3)
                if k == 0:
                    w[0] = be32(r.choice([347, 349, 0, 1 << 24]))
                elif k == 1:
                    w[32] = be32(r.choice([16383, 0, 0x4000 << 16]))
                elif k == 2:
                    w[38] = r.choice([b"R", b"\0", b"s"])
                else:
                    size = r.choice([352, 400])
            return (r.randint(1, 347) if cut else size), w
        if kind in ("genesis", "genesis_bad"):
            m = b"IMGF" if kind == "genesis" else r.choice([b"IMGG", b"FGMI", b"imgf"])
            return (r.randint(0, 3) if cut else r.choice([4, 64])), {0: m}
        if kind == "gelx":
            m = r.choice([b"IMGF", b"IMGF", b"IMGE"])
            return (r.randint(3200, 3231) if cut else r.choice([3232, 4000])), {3228: m}
        if kind in ("minc", "minc_bad"):
            m = b"CDF" if kind == "minc" else r.choice([b"CDG", b"cdf", b"HDF"])
            return (r.randint(0, 2) if cut else r.choice([3, 64])), {0: m + b"\x01"}
        if kind in ("nrrd", "nrrd_bad"):
            m = b"NRRD" if kind == "nrrd" else r.choice([b"NRRE", b"nrrd", b"NRR\0"])
            return (r.randint(0, 3) if cut else r.choice([4, 64])), {0: m + b"0004"}
        if kind in ("curv", "curv_bad"):
            m = b"\xff\xff\xff" if kind == "curv" else r.choice([b"\xff\xff\xfe", b"\xfe\xff\xff"])
            return (r.randint(0, 2) if cut else r.choice([3, 4, 64])), {0: m}
        if kind in ("siemens", "siemens_bad"):
            w = {5790: b"SL", 5802: b"SP", 5838: b"FoV"}
            if kind == "siemens_bad":
                off = r.choice([5790, 5802, 5838])
                w[off] = r.choice([b"S\0", b"Sl", b"FOV", b"\0P", b"Fo\0"])[: len(w[off])]
            return (r.randint(5780, 5840) if cut else r.choice([5841, 6000])), w
        if kind in ("signa", "signa_bad"):
            w = self.signa_fields(r, kind == "signa_bad")
            return (r.randint(14000, 14335) if cut else r.choice([14336, 14400])), w
        if kind in ("dicom", "dicom_bad"):
            b = self.dicom_file(r, kind == "dicom_bad")
            return len(b), {0: b}
        raise ValueError(kind)

    @staticmethod
    def dg_float(v: float) -> bytes:
        """A Data General float (§31: sign, exponent excess 64 in powers of 16, 24-bit fraction)
        holding v, big-endian."""
        if v == 0:
            return b"\0\0\0\0"
        s = 0x80000000 if v < 0 else 0
        a = abs(v)
        e = 64
        while a >= 1:
            a /= 16
            e += 1
        while a < 1 / 16:
            a *= 16
            e -= 1
        f = min(int(a * (1 << 24) + 0.5), (1 << 24) - 1)
        return be32(s | ((e & 0x7F) << 24) | f)

    def signa_fields(self, r: random.Random, broken: bool) -> dict[int, bytes]:
        """A GE Signa header's fields (§31; byte offset twice the word offset): plausible values,
        or one of them out of range, odd bytes or raw bits."""
        ints = {"x": 2697, "y": 2698, "ialloc": 2250}
        floats = {"tr": 2642, "te": 2646, "ti": 2648, "sx": 2612, "ex": 2614, "sy": 2616}
        floats |= {"ey": 2618, "sz": 2620, "ez": 2622, "psiz": 2699, "fov": 2199}
        iv = {"x": 256, "y": 256, "ialloc": r.randint(0, 200)}
        fv = {"tr": 2000e3, "te": 30e3, "ti": 900e3, "psiz": 0.9375e3, "fov": 240e3}
        for k in ("sx", "ex", "sy", "ey", "sz", "ez"):
            fv[k] = r.choice([-120.0, 0.0, 95.5, 1e-3]) * 1e3
        raw: dict[str, bytes] = {}
        if broken:
            for _ in range(r.randint(1, 2)):
                k = r.choice([*ints, *floats])
                if k in ints:
                    raw[k] = r.choice(
                        [
                            b"\x00\x02",
                            b"(\x00",
                            b"\x00\x80",
                            b"\x01\xff",
                            b"\xff\x7f",
                            bytes([r.randrange(256), r.randrange(256)]),
                        ]
                    )
                else:
                    raw[k] = r.choice(
                        [
                            self.dg_float(r.choice([0, -1, 1e-4, 2e9, 3e5, 1.5e8, 1e7, -5e3])),
                            be32(r.getrandbits(32)),
                            be32(0x7F000000 | r.getrandbits(24)),
                            be32(0x40000000),
                        ]
                    )
        w: dict[int, bytes] = {}
        for k, off in ints.items():
            w[2 * off] = raw.get(k, struct.pack(">h", iv[k]))
        for k, off in floats.items():
            w[2 * off] = raw.get(k, self.dg_float(fv[k]))
        return w

    DCM_UIDS: ClassVar[dict[str, bytes]] = {
        "il": b"1.2.840.10008.1.2\0",
        "el": b"1.2.840.10008.1.2.1\0",
        "eb": b"1.2.840.10008.1.2.2\0",
    }
    DCM_LONG: ClassVar[frozenset[str]] = frozenset({"OB", "OW", "OF", "SQ", "UT", "UN"})

    @classmethod
    def dcm_elem(
        cls, g: int, e: int, vr: str, val: bytes, ts: str, length: int | None = None
    ) -> bytes:
        """One data element in the transfer syntax ts (il, ib implicit; el, eb explicit; b: big
        endian); length overrides the value's own length (0xFFFFFFFF: undefined)."""
        o = ">" if ts[1] == "b" else "<"
        n = len(val) if length is None else length
        tag = struct.pack(o + "HH", g, e)
        if ts[0] == "e":
            if vr in cls.DCM_LONG:
                return tag + vr.encode() + b"\0\0" + struct.pack(o + "I", n) + val
            return tag + vr.encode() + struct.pack(o + "H", n & 0xFFFF) + val
        return tag + struct.pack(o + "I", n) + val

    def dicom_file(self, r: random.Random, broken: bool) -> bytes:
        """A DICOM file: part 10 (preamble, DICM, the meta group) in one of the three transfer
        syntaxes, or a bare data set (implicit little or big endian, or explicit); its Manufacturer
        (0008,0070) of many values and representations, or none; broken: cut or one byte changed."""
        part10 = r.random() < 0.6
        ts = r.choice(["il", "el", "eb"]) if part10 else r.choice(["il", "ib", "el"])
        val = r.choice(
            [
                b"SIEMENS",
                b"SIEMENS ",
                b"Siemens",
                b"SIEMENS\x00",
                b"SIEMENS  ",
                b"GE MEDICAL SYSTEMS ",
                b"",
                b"SIEMENS\x00X",
                b"SIEMENSX",
                b"Philips Medical Systems ",
                b"SIEMEN",
            ]
        )
        vr = "LO"
        length = None
        if ts[0] == "e" and r.random() < 0.45:
            vr = r.choice(
                [
                    "SH",
                    "CS",
                    "PN",
                    "UN",
                    "OB",
                    "ST",
                    "UT",
                    "US",
                    "SS",
                    "UL",
                    "SL",
                    "FL",
                    "FD",
                    "AT",
                    "SQ",
                    "OW",
                    "DS",
                    "IS",
                    "AE",
                    "UI",
                    "LT",
                    "DA",
                    "TM",
                    "OT",
                    "XX",
                    "AS",
                    "DT",
                ]
            )
            if vr in ("US", "SS"):
                val = r.choice([b"SI", b"SIEMENS ", b"\x01\x02"])
            elif vr in ("UL", "SL", "FL", "AT"):
                val = r.choice([b"SIEM", b"SIEMENS ", b"\x01\x02\x03\x04"])
            elif vr == "FD":
                val = r.choice([b"SIEMENS\0", b"SIEMENS \0\0"])
            elif vr == "SQ":
                item = self.dcm_elem(0xFFFE, 0xE000, "", b"", "il", 0) if r.random() < 0.5 else b""
                val = item
                if r.random() < 0.4:
                    length = 0xFFFFFFFF
                    val = item + self.dcm_elem(0xFFFE, 0xE0DD, "", b"", "il", 0)
        if len(val) % 2 and r.random() < 0.8:
            val += b" "
        if vr in ("OB", "UN") and r.random() < 0.2:
            length = 0xFFFFFFFF
        ds = self.dcm_elem(0x0008, 0x0016, "UI", b"1.2.840.10008.5.1.4.1.1.4\0", ts)
        ds += self.dcm_elem(0x0008, 0x0060, "CS", b"MR", ts)
        manuf = self.dcm_elem(0x0008, 0x0070, vr, val, ts, length)
        if r.random() < 0.85:
            ds += manuf
        ds += self.dcm_elem(0x0010, 0x0010, "PN", b"A^B ", ts)
        if r.random() < 0.1:  # an element out of order
            ds += self.dcm_elem(0x0008, 0x0080, "LO", b"X ", ts)
        ds += self.dcm_elem(
            0x0028, 0x0010, "US", struct.pack(">H" if ts[1] == "b" else "<H", 4), ts
        )
        if part10:
            meta = self.dcm_elem(0x0002, 0x0001, "OB", b"\0\1", "el")
            meta += self.dcm_elem(0x0002, 0x0002, "UI", b"1.2.840.10008.5.1.4.1.1.4\0", "el")
            meta += self.dcm_elem(0x0002, 0x0003, "UI", b"1.2.3.4\0", "el")
            meta += self.dcm_elem(0x0002, 0x0010, "UI", self.DCM_UIDS[ts], "el")
            meta += self.dcm_elem(0x0002, 0x0012, "UI", b"1.2.3\0", "el")
            glen = self.dcm_elem(0x0002, 0x0000, "UL", struct.pack("<I", len(meta)), "el")
            b = bytes(128) + b"DICM" + glen + meta + ds
        else:
            b = ds
        if broken:
            if r.random() < 0.5:
                b = b[: r.randint(0, len(b) - 1)]
            else:
                i = r.randrange(len(b))
                b = b[:i] + bytes([b[i] ^ (1 << r.randrange(8))]) + b[i + 1 :]
        return b

    @staticmethod
    def fent(kind: str, name: str, size: int = 0, w: dict[int, bytes] | None = None) -> str:
        """A case entry of the probe (README.md, part 4's files)."""
        s = kind + name.encode("latin-1").hex()
        if kind == "D":
            return s
        s += f":{size}"
        for off, b in sorted((w or {}).items()):
            s += f"+{off}:{b.hex()}"
        return s

    def fmt_name(self, r: random.Random) -> str:
        """A name in the case folder: a stem (some in a folder with a dot, some starting COR- or
        I.) with an extension of §26 in some case, a gzip ending, or none."""
        stem = r.choice(
            ["w/a", "w/a", "w/b.c", "w/s.d/a", "w/COR-1", "w/I.5", "w/brainnii", "w/x_000"]
        )
        k = r.random()
        if k < 0.1:
            return stem
        if k < 0.2:
            return stem + r.choice([".mgh.gz", ".nii.gz", ".mnc.gz", ".MNC.GZ", ".gz", ".img.gz"])
        return stem + "." + r.choice(self.cases_of(r, r.choice(self.FMT_EXTS)))

    def fmt_case(self, r: random.Random, name: str, kind: str | None = None) -> str:
        """The case's files for a name: nothing, a folder, a link, an unreadable file, or a file of
        some content (with the folders its name needs and sometimes companions)."""
        ents = []
        parts = name.split("/")
        for i in range(2, len(parts)):
            ents.append(self.fent("D", "/".join(parts[:i])))
        k = r.random() if kind is None else 1.0
        if k < 0.1:
            return ",".join(ents) if ents else "-"
        if k < 0.17:
            ents.append(self.fent("D", name))
            return ",".join(ents)
        if k < 0.2:
            up = "../" * (len(parts) - 1)
            target = up + r.choice(["d", "nowhere", "f"])
            ents.append("L" + name.encode().hex() + ":" + target.encode().hex())
            return ",".join(ents)
        kind = kind or r.choice(self.FMT_KINDS)
        size, w = self.fmt_content(r, kind)
        ents.append(self.fent("U" if r.random() < 0.04 else "F", name, size, w))
        stem = name.rsplit(".", 1)[0] if "." in name.split("/")[-1] else name
        if r.random() < 0.3:  # companions: .hdr of a pair or of ANALYZE, .spr of Varian
            ck = r.choice(["nifti1", "nifti1_bad", "analyze", "analyze_bad", "zero"])
            cs, cw = self.fmt_content(r, ck)
            for comp in r.sample([stem + ".hdr", name + ".hdr", stem + ".spr", name + ".spr"], 2):
                if comp != name:
                    ents.append(self.fent("F", comp, cs, cw))
        return ",".join(ents)

    def ifmt(self) -> list[Batch]:
        """§26: the format numbers of every extension word in three cases and of odd strings
        (non-ASCII letters, 1,023 to 1,030 bytes), their words for -3 to 37, and the volume name
        of names with several @ and #, with the switch on and off."""
        r = self.rng("ifmt")
        L = []
        for e in [*self.FMT_EXTS, "", "nii.gz", "mgh.gz", "NIFTI1", "Nii", " nii", "nii "]:
            for v in self.cases_of(r, e):
                L.append(f"sty {xs(v)}")
        for _ in range(60):
            n = r.randint(0, 12)
            s = bytes(r.choice(b"aeimngz.dcoAEIMNGZ_\xc9\xe9\xff 3") for _ in range(n))
            L.append(f"sty {xs(s)}")
        for n in (1023, 1024, 1030):
            L.append(f"sty {xs(b'n' * n)}")
        for t in range(-3, 38):
            L.append(f"tts {t}")
        for t in (99, -100, 2147483647, -2147483648):
            L.append(f"tts {t}")
        for _ in range(120):
            n = r.randint(0, 14)
            s = "".join(r.choice("a.b@#/xmgz1") for _ in range(n))
            L.append(f"mgvn {r.choice([0, 1])} {xs(s)}")
        L.append(f"mgvn 1 {xs('a' * 1030 + '@1#2')}")
        L.append(f"mgvn 0 {xs('')}")
        return [Batch("ifmt", "ifmt", L, both=BOTH4)]

    def iident(self) -> list[Batch]:
        """§27-30: mri_identify of names in the case folder (every extension in several cases, gzip
        endings, none, folders with a dot) whose file is absent, a folder, a link, unreadable or of a
        format's content right or broken, with companions; each format test on cases made for it;
        the stem and .bhdr helpers; Bruker's study folders complete or cut, with messages."""
        r = self.rng("iident")
        L = []
        for _ in range(450):
            name = self.fmt_name(r)
            L.append(f"mid {xs(name)} {self.fmt_case(r, name)}")
        own = {"cor": None, "brik": None, "siemens": "siemens", "genesis": "genesis"}
        own |= {"gelx": "gelx", "analyze": "analyze", "mnc": "minc", "nifti1": "nifti1"}
        own |= {"nii": "nii", "nrrd": "nrrd", "curv": "curv", "signa": "signa"}
        for _ in range(350):
            t = r.choice(self.FMT_TESTS)
            name = self.fmt_name(r)
            kind = own.get(t)
            if kind and r.random() < 0.5:
                kind = r.choice(
                    [kind, kind + "_bad"] if kind + "_bad" in self.FMT_KINDS else [kind]
                )
            else:
                kind = None
            if t == "bruker":
                L.append(f"isx bruker {xs(name)} {self.bruker_case(r, name)}")
                continue
            L.append(f"isx {t} {xs(name)} {self.fmt_case(r, name, kind)}")
        for _ in range(250):
            h = r.choice(["stem", "ext", "name", "type", "bstem", "bfirst", "bprecs", "bprec"])
            if h in ("stem", "ext"):
                s = r.choice(["w/a", "a", "ab", "abc", "brainnii", "x.w", ".w", "a.bhdr"])
                s += r.choice(["", ".nii", ".nii.gz", ".mgz", ".mgh", ".img", ".bhdr", ".w"])
                s += r.choice(["", "", "_000.bfloat", "_000.bshort", "nii", ".NII"])
                L.append(f"idf {h} {xs(s)} -")
                continue
            stem = r.choice(["w/a", "w/s.d/a", "w/a_000", "w/"])
            if h in ("bstem", "bfirst", "bprecs", "bprec"):
                arg = stem + r.choice([".bhdr", ".bhdr", ".BHDR", ".bhd", ""])
            else:
                arg = stem
            ents = ["D" + b"w/s.d".hex()] if "s.d" in stem else []
            for suf in r.sample(
                [
                    ".nii",
                    ".nii.gz",
                    ".mgh",
                    ".mgz",
                    ".img",
                    ".bhdr",
                    "_000.bfloat",
                    "_000.bshort",
                    ".w",
                ],
                r.randint(0, 3),
            ):
                kind = "U" if r.random() < 0.15 else "F"
                if r.random() < 0.1:
                    ents.append("D" + (stem + suf).encode().hex())
                else:
                    ents.append(self.fent(kind, stem + suf, 4, {0: b"data"}))
            L.append(f"idf {h} {xs(arg)} {','.join(ents) if ents else '-'}")
        for _ in range(120):
            name = r.choice(["w/b", "w/b/", "w/s.d/b", "w/f", "w/nob", "w/b.bruker"])
            h = r.choice(["bruk0", "bruk1"])
            L.append(f"idf {h} {xs(name)} {self.bruker_case(r, name)}")
        for _ in range(40):
            name = r.choice(["w/b", "w/s.d/b", "w/b.bruker", "w/b.BRUKER", "w/b.cor"])
            L.append(f"mid {xs(name)} {self.bruker_case(r, name)}")
        # the tests that read a companion: ANALYZE's and the NIfTI-1 pair's .hdr, Varian's .spr
        for _ in range(160):
            t = r.choice(["analyze", "nifti1", "sdt", "analyze", "nifti1"])
            stem = r.choice(["w/a", "w/s.d/a", "w/a.b"])
            name = stem + r.choice(["", "", ".img", ".hdr", ".IMG", ".nii", ".sdt"])
            ents = ["D" + b"w/s.d".hex()] if "s.d" in stem else []
            mk = r.choice(["zero", "nifti1", "analyze", "nii", "absent"])
            if mk != "absent":
                size, w = self.fmt_content(r, mk)
                ents.append(self.fent("F", name, size, w))
            last = name.split("/")[-1]
            if t == "sdt":
                comp = name.rsplit(".", 1)[0] + ".spr" if "." in last else name + ".spr"
                if "." in name and "." not in last:
                    comp = name[: name.rfind(".")] + ".spr"
                ck = "zero"
            else:
                base = name[:-4] if name[-4:] in (".img", ".hdr") else name
                comp = r.choice([base + ".hdr", name + ".hdr"])
                ck = r.choice(["analyze", "analyze_bad", "nifti1", "nifti1_bad", "zero"])
            if comp != name and r.random() < 0.9:
                size, w = self.fmt_content(r, ck)
                ents.append(self.fent("U" if r.random() < 0.05 else "F", comp, size, w))
            cmd = "mid" if r.random() < 0.35 else f"isx {t}"
            L.append(f"{cmd} {xs(name)} {','.join(ents) if ents else '-'}")
        L.append(f"mid {xs('w/' + 'a' * 1030 + '.nii')} -")
        L.append(f"isx analyze {xs('w/' + 'a' * 1018)} -")
        return [Batch("iident", "iident", L, both=BOTH4)]

    def bruker_case(self, r: random.Random, name: str) -> str:
        """A Bruker study folder at name (trailing slashes dropped): complete, or cut before one of
        its five files, or the name a file or absent."""
        base = name.rstrip("/")
        ents = []
        parts = base.split("/")
        for i in range(2, len(parts)):
            ents.append(self.fent("D", "/".join(parts[:i])))
        k = r.random()
        if k < 0.1:
            return ",".join(ents) if ents else "-"
        if k < 0.18:
            ents.append(self.fent("F", base, 3, {0: b"abc"}))
            return ",".join(ents)
        ents += [
            self.fent("D", base),
            self.fent("D", base + "/pdata"),
            self.fent("D", base + "/pdata/1"),
        ]
        files = ["method", "acqp", "pdata/1/2dseq", "pdata/1/d3proc", "pdata/1/reco"]
        keep = len(files) if r.random() < 0.4 else r.randint(0, 4)
        for i, f in enumerate(files):
            if i < keep or r.random() < 0.15:
                if r.random() < 0.08:
                    ents.append(self.fent("D", base + "/" + f))
                else:
                    ents.append(self.fent("U" if r.random() < 0.05 else "F", base + "/" + f, 2))
        return ",".join(ents)

    def isig(self) -> list[Batch]:
        """§31: GE Signa's header test, and mri_identify, on plausible headers, fields out of range,
        integers whose second byte is 0x80 or more, raw float bits (infinite, NaN, zero fraction),
        cut files and folders."""
        r = self.rng("isig")
        L = []
        for _ in range(260):
            name = r.choice(["w/s", "w/s.signa", "w/s.SIGNA", "w/s.txt", "w/s.MR"])
            k = r.random()
            if k < 0.06:
                case = self.fent("D", name)
            else:
                kind = "signa" if k < 0.35 else "signa_bad"
                size, w = self.fmt_content(r, kind)
                case = self.fent("F", name, size, w)
            cmd = "mid" if r.random() < 0.3 else "isx signa"
            L.append(f"{cmd} {xs(name)} {case}")
        return [Batch("isig", "isig", L, both=BOTH4)]

    def idcm(self) -> list[Batch]:
        """§32: IsDICOM, IsSiemensDICOM and mri_identify in sequences (so the kept answer is used) on
        DICOM files of every kind of dicom_file, other files and folders, with and without
        FS_DICOM_DEBUG."""
        r = self.rng("idcm")
        L = []
        for _ in range(420):
            name = r.choice(["w/i", "w/i.dcm", "w/i.dicom", "w/i.siemens_dicom", "w/i.IMA"])
            k = r.random()
            if k < 0.05:
                case = self.fent("D", name)
            elif k < 0.1:
                case = "-"
            else:
                kind = r.choice(["dicom", "dicom", "dicom_bad", "zero", "text", "nii"])
                size, w = self.fmt_content(r, kind)
                case = self.fent("U" if r.random() < 0.03 else "F", name, size, w)
            q = "".join(r.choice("dsm") for _ in range(r.randint(1, 4)))
            env = "+env=FS_DICOM_DEBUG=1 " if r.random() < 0.3 else ""
            if r.random() < 0.15:
                L.append(f"{env}mid {xs(name)} {case}")
            else:
                L.append(f"{env}dcm {q} {xs(name)} {case}")
        return [Batch("idcm", "idcm", L, both=BOTH4)]

    def irules4(self) -> list[Batch]:
        """Fixed cases of §26-32's rules: each extension's test right and wrong, the order of the
        content tests where two formats overlap, gzip endings, folders with a format's extension,
        FS-221 to FS-228's cases."""
        r = random.Random(4)
        L = []
        rights = {
            "nii": "nii", "img": "nifti1", "hdr": "analyze", "mnc": "minc", "nrrd": "nrrd",
            "MR": "genesis", "ge": "genesis", "lx": "gelx", "ima": "siemens", "signa": "signa",
            "dicom": "dicom", "siemens_dicom": "dicom", "curv": "curv", "mgz": "zero",
        }  # fmt: skip
        for ext, kind in rights.items():
            for k in (kind, kind + "_bad" if kind + "_bad" in self.FMT_KINDS else "zero"):
                size, w = self.fmt_content(r, k)
                L.append(f"mid {xs('w/a.' + ext)} {self.fent('F', 'w/a.' + ext, size, w)}")
                L.append(f"mid {xs('w/a')} {self.fent('F', 'w/a', size, w)}")
        # two formats in one file: the first test of §27 step 3 wins
        g = {0: b"IMGF", 3228: b"IMGF"}
        L.append(f"mid {xs('w/a')} {self.fent('F', 'w/a', 3232, g)}")
        sig = self.signa_fields(r, False)
        for extra in ({0: b"\xff\xff\xff"}, {0: b"NRRD"}, {3228: b"IMGF"}, {}):
            L.append(f"mid {xs('w/a')} {self.fent('F', 'w/a', 14336, sig | extra)}")
        for nm in ("w/a.mgh.gz", "w/a.nii.gz", "w/a.mnc.gz", "w/a.gz", "w/a.img.gz", ".gz"):
            L.append(f"mid {xs(nm)} -")
            L.append(f"isx mnc {xs(nm)} -")
        for nm in ("w/x.mgz", "w/x.nii", "w/x.bruker", "w/x.cor", "w/x"):
            L.append(f"mid {xs(nm)} {self.fent('D', nm)}")
        for nm in (".mgh", ".mgz", ".mgh.gz", "a.mgh", "a.mgz", "mgh", "a.MGH"):
            L.append(f"isx mgh {xs(nm)} -")
        for nm in ("brainnii", "brain.nii", "xmgz", "x.bhdr", "ab", "abcd", "w_000.bfloat"):
            L.append(f"idf ext {xs(nm)} -")
            L.append(f"idf stem {xs(nm)} -")
        for nm in ("I.001", "I.", "w/I.5", "x.MR", "x.mr", "COR-", "w/COR-x"):
            L.append(f"isx genesis {xs(nm)} -")
            L.append(f"isx cor {xs(nm)} {self.fent('F', 'w/COR-x', 1) if 'COR' in nm else '-'}")
        for t in self.FMT_TESTS:
            L.append(f"isx {t} {xs('w/nowhere/x')} -")
            L.append(f"isx {t} {xs('w')} -")
            L.append(f"isx {t} {xs('w/u')} {self.fent('U', 'w/u', 400)}")
        b = "w/b"
        full = self.bruker_case(random.Random(1), b)
        L.append(f"idf bruk1 {xs(b)} {full}")
        for nm in ("w/nob", "w/f"):
            L.append(f"idf bruk1 {xs(nm)} {self.fent('F', 'w/f', 1)}")
        L.append(f"mid {xs('w/' + 'n' * 1030)} -")
        L.append(f"idf name {xs('w/' + 'n' * 2000)} -")
        return [Batch("irules4", "irules4", L, both=BOTH4)]

    # -- part 5 (§35 to §38): mosaics and MATLAB files

    MOS_SIZES: ClassVar[list[int]] = [
        1,
        2,
        3,
        4,
        5,
        7,
        8,
        16,
        32,
        64,
        256,
        0,
        -1,
        -8,
        -(2**31),
        2**31 - 1,
        2**20,
    ]

    def mos_line(self, r: random.Random) -> str:
        """One mosaic call: image and mosaic sizes (a whole number of tiles, or a few pixels off, or
        extreme), coordinates inside, at the edges or extreme, the flag's place given or not."""

        def size() -> int:
            return r.choice(self.MOS_SIZES) if r.random() < 0.25 else r.randint(1, 12)

        ncvol, nrvol = size(), size()
        k = r.random()
        if k < 0.6 and 0 < ncvol < 4096 and 0 < nrvol < 4096:
            ncmos, nrmos = ncvol * r.randint(1, 8), nrvol * r.randint(1, 8)
        elif k < 0.8 and 0 < ncvol < 4096 and 0 < nrvol < 4096:
            ncmos = ncvol * r.randint(1, 8) + r.choice([0, 1, -1, 2])
            nrmos = nrvol * r.randint(1, 8) + r.choice([0, 1, -1, 2])
        else:
            ncmos, nrmos = size(), size()

        def coord(n: int) -> int:
            if r.random() < 0.15:
                return r.choice([-1, 0, 2**31 - 1, -(2**31), 1000])
            hi = max(1, min(abs(n), 2**20))
            return r.choice([0, hi - 1, hi, r.randint(0, hi)])

        flag = 1 if r.random() < 0.8 else 0
        if r.random() < 0.5:
            nt = ncmos // ncvol if ncvol and 0 < ncmos < 2**30 else 4
            nsl = max(1, nt * (nrmos // nrvol if nrvol and 0 < nrmos < 2**30 else 4))
            return (f"mvm {coord(ncvol)} {coord(nrvol)} {coord(nsl)} {ncvol} {nrvol} {ncmos} "
                    f"{nrmos} {flag}")  # fmt: skip
        nsvol = r.choice([size(), r.randint(1, 64)])
        return (f"mmv {coord(ncmos)} {coord(nrmos)} {ncmos} {nrmos} {ncvol} {nrvol} {nsvol} "
                f"{flag}")  # fmt: skip

    def imos(self) -> list[Batch]:
        """§35: 500 calls of VolSS2MosSS and MosSS2VolSS; CheckMosaic and Matlab_Install_printf."""
        r = self.rng("imos")
        L = [self.mos_line(r) for _ in range(500)]
        L += ["mck", "mck", "mip"]
        return [Batch("imos", "imos", alarm1(L), both="FS-229")]

    @staticmethod
    def fbits_r(r: random.Random) -> str:
        return f"{r.choice(FBITS) if r.random() < 0.5 else r.getrandbits(32):08x}"

    WDEST: ClassVar[list[str]] = ["o.mat"] * 8 + ["d", "missing/o.mat", "ro/o.mat", "nr"]

    def imatw(self) -> list[Batch]:
        """§36: MatlabWrite of named and unnamed, real and complex matrices up to 4 x 4 of any float
        bits, MatFileWrite of -1 to 4 rows and columns, into a new file, a folder, a missing folder,
        a read-only folder and an unreadable file; the file's bytes."""
        r = self.rng("imatw")
        L = []
        for _ in range(300):
            dest = xs(r.choice(self.WDEST))
            name = "null" if r.random() < 0.2 else xs(self.mat_name(r))
            if r.random() < 0.7:
                rows, cols = r.randint(1, 4), r.randint(1, 4)
                if r.random() < 0.35:
                    el = "/".join(self.fbits_r(r) for _ in range(2 * rows * cols))
                    tok = f"c{rows}/{cols}/{el}"
                else:
                    el = "/".join(self.fbits_r(r) for _ in range(rows * cols))
                    tok = f"m{rows}/{cols}/{el}"
                L.append(f"mlw {name} {tok} {dest}")
            else:
                rows, cols = r.randint(-1, 4), r.randint(-1, 4)
                el = " ".join(self.fbits_r(r) for _ in range(max(0, rows * cols)))
                nm = xs(self.mat_name(r))
                L.append(f"mfw {nm} {rows} {cols} {el} {dest}".replace("  ", " "))
        return [Batch("imatw", "imatw", alarm1(L))]

    @staticmethod
    def mat_name(r: random.Random) -> bytes:
        k = r.random()
        if k < 0.1:
            return b""
        if k < 0.3:
            return bytes([r.choice(b"abcxyzM")])
        n = r.choice([2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 40])
        return bytes(r.choice(b"abcdefghijklmnopqrstuvwxyz_0123456789") for _ in range(n))

    @staticmethod
    def mat_vals(r: random.Random, kind: str, n: int) -> list:
        """n numbers for an element of kind d (double), f (single), i (int32), u (uint32), h (int16),
        H (uint16), b (int8), B (uint8)."""
        out: list = []
        for _ in range(n):
            if kind in "df":
                k = r.random()
                if k < 0.3:
                    out.append(float(r.randint(-300, 300)))
                elif k < 0.45:
                    out.append(r.choice([0.0, -0.0, 0.5, 1e30, -1e-30, 3.5, 255.5, 127.0, -129.0,
                                         float("inf"), float("-inf"), float("nan")]))  # fmt: skip
                else:
                    out.append(r.uniform(-1e4, 1e4) if kind == "d" else r.uniform(-1e3, 1e3))
            else:
                lo, hi = {"i": (-(2**31), 2**31 - 1), "u": (0, 2**32 - 1), "h": (-(2**15), 2**15 - 1),
                          "H": (0, 2**16 - 1), "b": (-128, 127), "B": (0, 255)}[kind]  # fmt: skip
                out.append(r.choice([lo, hi, 0, 1, -1 if lo < 0 else 2, r.randint(lo, hi)]))
        return out

    #: version 4's element digit -> struct letter (0 double, 1 single, 2 int32, 3 int16, 4 uint16, 5 uint8)
    V4_KIND: ClassVar[dict[int, str]] = {0: "d", 1: "f", 2: "i", 3: "h", 4: "H", 5: "B"}

    def mat4(self, r: random.Random, multi: bool = False) -> bytes:
        """A MATLAB version 4 file (one variable, or 1 to 5 with ``multi``): type (byte order in its
        thousands, element in its tens), rows, columns, imaginary flag, name length; the name; the
        numbers column by column, real then imaginary."""
        out = b""
        for _ in range(r.randint(1, 5) if multi else 1):
            big = r.random() < 0.4
            o = ">" if big else "<"
            prec = r.choice([0, 0, 0, 1, 2, 3, 4, 5])
            rows, cols = r.randint(1, 4), r.randint(1, 4)
            if r.random() < 0.05:
                rows, cols = r.choice(
                    [(0, 3), (3, 0), (-1, 2), (2, -3), (100000, 100000), (1, 300)]
                )
            cplx = r.random() < 0.2
            name = self.mat_name(r)
            zero = r.random() < 0.9
            namelen = len(name) + 1
            if r.random() < 0.05:
                namelen = r.choice([0, -1, len(name), len(name) + 5, 2**31 - 1])
            t = (1000 if big else 0) + 10 * prec
            if r.random() < 0.05:
                t = r.choice([1, 100, 2000, 999, 1001, 4000, -1, 0x01000000])
            n = max(0, rows * cols) if rows * cols < 4096 else 16
            if not big and t not in (0, 1) and r.random() < 0.7:
                # sizes and name length whose byte-swapped values are small (a reader that takes
                # this little-endian file for the other order then finds a small matrix, instead
                # of one of 2^24 rows or more it would take seconds to go through)
                rs, cs = r.randint(1, 4), r.randint(1, 4)
                rows, cols = rs << 24, cs << 24
                namelen = (len(name) + 1) << 24
                n = rs * cs
            head = struct.pack(o + "5i", t, rows, cols, 1 if cplx else 0, namelen)
            kind = self.V4_KIND[prec]
            vals = self.mat_vals(r, kind, n * (2 if cplx else 1))
            body = b"".join(struct.pack(o + kind, v) for v in vals)
            out += head + name + (b"\0" if zero else b"") + body
        return out

    #: version 5's numbers type -> (struct letter, size); 1 int8 2 uint8 3 int16 4 uint16 5 int32 6
    #: uint32 7 single 9 double
    V5_TYPES: ClassVar[dict[int, tuple[str, int]]] = {1: ("b", 1), 2: ("B", 1), 3: ("h", 2), 4: ("H", 2), 5: ("i", 4), 6: ("u", 4),
                7: ("f", 4), 9: ("d", 8)}  # fmt: skip
    #: the array class that goes with a numbers type (MATLAB's mxCLASS numbers)
    V5_CLASS: ClassVar[dict[int, int]] = {1: 8, 2: 9, 3: 10, 4: 11, 5: 12, 6: 13, 7: 7, 9: 6}

    @staticmethod
    def v5_el(o: str, typ: int, data: bytes, small: bool | None = None) -> bytes:
        """A data element: the small form (4 bytes or fewer, when ``small`` allows) or a tag and the
        data padded to 8 bytes."""
        if small is None:
            small = len(data) <= 4
        if small and len(data) <= 4:
            return struct.pack(o + "I", (len(data) << 16) | typ) + data + b"\0" * (4 - len(data))
        pad = (-len(data)) % 8
        return struct.pack(o + "II", typ, len(data)) + data + b"\0" * pad

    def mat5_matrix(self, r: random.Random, big: bool) -> bytes:
        """A version 5 matrix element (type 14): array flags, dimensions, name, real part, imaginary
        part; every numbers type, small and normal names and numbers, complex, 1 to 3 dimensions."""
        o = ">" if big else "<"
        typ = r.choice([9, 9, 9, 7, 5, 6, 3, 4, 1, 2])
        letter = self.V5_TYPES[typ][0]
        cls = self.V5_CLASS[typ] if r.random() < 0.9 else r.choice([6, 7, 9, 2, 1])
        cplx = r.random() < 0.2
        nd = r.choices([2, 1, 3], weights=[8, 1, 1])[0]
        dims = [r.randint(1, 4) for _ in range(nd)]
        if r.random() < 0.04:
            dims = r.choice([[0, 3], [100000, 100000], [1, 300], [-1, 2]])
        n = 1
        for d in dims:
            n *= d
        n = max(0, n) if n < 4096 else 16
        flags = cls | (0x0800 if cplx else 0)
        el = self.v5_el(o, 6, struct.pack(o + "II", flags, 0), small=False)
        el += self.v5_el(o, 5, b"".join(struct.pack(o + "i", d) for d in dims), small=False)
        name = self.mat_name(r)
        el += self.v5_el(o, 1, name, small=None if r.random() < 0.8 else False)
        fmt = o + ("I" if letter == "u" else letter)
        re_ = b"".join(struct.pack(fmt, v) for v in self.mat_vals(r, letter, n))
        el += self.v5_el(o, typ, re_, small=None if r.random() < 0.8 else False)
        if cplx:
            im = b"".join(struct.pack(fmt, v) for v in self.mat_vals(r, letter, n))
            el += self.v5_el(o, typ, im)
        return struct.pack(o + "II", 14, len(el)) + el

    @staticmethod
    def mat5_header(big: bool) -> bytes:
        text = b"MATLAB 5.0 MAT-file, Platform: probe, Created on: probe"
        return text.ljust(116, b" ") + b"\0" * 8 + (b"\x01\x00IM" if not big else b"\x01\x00MI")

    def mat5(self, r: random.Random, compressed: bool = False) -> bytes:
        big = r.random() < 0.4
        m = self.mat5_matrix(r, big)
        o = ">" if big else "<"
        if compressed:
            z = zlib.compress(m, r.randint(1, 9))
            m = struct.pack(o + "II", 15, len(z)) + z
        return self.mat5_header(big) + m

    @staticmethod
    def damage(r: random.Random, b: bytes) -> bytes:
        """The file as built (most often), cut at a random byte, with 1 to 3 bytes changed, or with a
        first byte 0xff."""
        k = r.random()
        if k < 0.55 or not b:
            return b
        if k < 0.75:
            return b[: r.randint(0, len(b) - 1)]
        if k < 0.93:
            a = bytearray(b)
            for _ in range(r.randint(1, 3)):
                a[r.randrange(len(a))] = r.randrange(256)
            return bytes(a)
        return b"\xff" + b[1:]

    @staticmethod
    def mat_pre(r: random.Random) -> str:
        """Gdiag 0, DIAG_VERBOSE, DIAG_SHOW or both; Gdiag_no unset (-1), 0 or 1."""
        g = r.choices(["", "+gdiag=10000000 ", "+gdiag=40 ", "+gdiag=10000040 "],
                      weights=[6, 2, 1, 1])[0]  # fmt: skip
        n = r.choices(["", "+gdiagno=0 ", "+gdiagno=1 "], weights=[6, 1, 1])[0]
        return n + g

    def mat_reads(self, r: random.Random, data: bytes, v5: bool = False) -> str:
        """A reader's call on the file: MatlabRead or MatlabRead2, MatFileRead (types 0, 4, 1, 3) or
        ReadMatlabFileContents (no name, `a` or another), the last two mostly on version 4 files
        (they read version 4 only), every reader on the data file at times replaced by a fixture name."""
        k = r.random()
        src = xs(data) if r.random() < 0.97 else "@" + r.choice(["d", "nr", "missing"])
        if k < (0.85 if v5 else 0.4):
            return f"{self.mat_pre(r)}mlr {r.choice([1, 2])} {src}"
        if k < (0.93 if v5 else 0.7):
            return f"{self.mat_pre(r)}mfr {r.choice([0, 4, 4, 1, 3])} {src}"
        var = r.choice(["null", xs(b"a"), xs(self.mat_name(r))])
        return f"{self.mat_pre(r)}mrc {var} {src}"

    def imat4(self) -> list[Batch]:
        """§37 and §38 on version 4 files: every type in both byte orders, complex, names with and
        without their zero byte, odd lengths and sizes, several variables; each damaged at times;
        read by MatlabRead, MatlabRead2, MatFileRead (types 0, 4, 1, 3) and ReadMatlabFileContents
        (with a variable's name or none)."""
        r = self.rng("imat4")
        L = []
        for _ in range(500):
            data = self.damage(r, self.mat4(r, multi=r.random() < 0.3))
            L.append(self.mat_reads(r, data))
        return [Batch("imat4", "imat4", alarm3(L), both=BOTH5, timeout_unstable=True)]

    def imat5(self) -> list[Batch]:
        """§37 on version 5 files of both orders: every numbers type, small and normal names and
        numbers, complex, 1 to 3 dimensions; damaged at times."""
        r = self.rng("imat5")
        L = []
        for _ in range(500):
            data = self.damage(r, self.mat5(r))
            L.append(self.mat_reads(r, data, v5=True))
        return [Batch("imat5", "imat5", alarm1(L), both=BOTH5)]

    def imatz(self) -> list[Batch]:
        """§37 on compressed version 5 files (levels 1 to 9), damaged at times."""
        r = self.rng("imatz")
        L = []
        for _ in range(300):
            data = self.damage(r, self.mat5(r, compressed=True))
            L.append(self.mat_reads(r, data, v5=True))
        return [Batch("imatz", "imatz", alarm3(L), both=BOTH5, timeout_unstable=True)]

    def irules5(self) -> list[Batch]:
        """Fixed cases of §35 to §38: the mosaics' divisions by zero and overflow (FS-229), each
        version 4 type in both orders (FS-230 to FS-234), the imaginary part of other types (FS-235),
        version 5's complex bit, small numbers, names of 1 and 8 characters (FS-236 to FS-239), the
        compressed reader (FS-240) and a stream that decodes to more than 100 times its size, files
        ending in each header field (FS-241, FS-250), huge sizes (FS-243), MAT_BYTE's conversion
        (FS-244), three dimensions (FS-246), a complex matrix written (FS-247), 1,001 variables
        (FS-248), a first byte 0xff (FS-251), and the diagnostic lines of every reader."""
        L = []
        r = random.Random(5)
        for a in [(0, 0, 0, 0, 3, 8, 9), (0, 0, 0, 3, 0, 9, 9), (0, 0, 0, 4, 4, 0, 8),
                  (0, 0, 0, -1, 1, -(2**31), 1), (0, 0, 0, 1, -1, 1, -(2**31)),
                  (5, 5, 5, -1, -1, 2**31 - 1, 2**31 - 1), (3, 2, 7, 8, 3, 32, 9),
                  (7, 2, 11, 8, 3, 32, 9)]:  # fmt: skip
            for f in (0, 1):
                L.append(f"mvm {' '.join(map(str, a))} {f}")
        for a in [(0, 0, 9, 9, 0, 3, 4), (0, 0, 9, 9, 3, 0, 4), (0, 0, -(2**31), 1, -1, 1, 4),
                  (31, 8, 32, 9, 8, 3, 12), (32, 9, 32, 9, 8, 3, 12), (-1, -1, 32, 9, 8, 3, 12)]:  # fmt: skip
            for f in (0, 1):
                L.append(f"mmv {' '.join(map(str, a))} {f}")
        # version 4: every type in both orders, 2 x 3, with and without an imaginary part
        for big in (False, True):
            o = ">" if big else "<"
            for prec, kind in self.V4_KIND.items():
                for cplx in (0, 1):
                    t = (1000 if big else 0) + 10 * prec
                    vals = self.mat_vals(r, kind, 6 * (2 if cplx else 1))
                    body = b"".join(struct.pack(o + kind, v) for v in vals)
                    data = struct.pack(o + "5i", t, 2, 3, cplx, 2) + b"v\0" + body
                    for c in ("mlr 2", "mfr 4", "mfr 0", "mrc " + xs(b"v")):
                        L.append(f"{c} {xs(data)}")
                    L.append(f"+gdiag=10000000 mlr 2 {xs(data)}")
        # version 4 cut in every field
        good = struct.pack("<5i", 0, 2, 2, 0, 4) + b"abc\0" + struct.pack("<4d", 1, 2, 3, 4)
        for cut in (0, 1, 3, 4, 10, 19, 20, 21, 23, 24, 30, 40, len(good) - 1):
            L.append(f"mlr 2 {xs(good[:cut])}")
            L.append(f"mfr 4 {xs(good[:cut])}")
            L.append(f"mrc null {xs(good[:cut])}")
        L.append(f"mlr 2 {xs(b'')}")
        ff = b"\xff"
        L.append(f"mlr 2 {xs(ff + good[1:])}")
        L.append(f"mrc null {xs(good + ff + good)}")
        L.append(f"mrc {xs(b'abc')} {xs(good + good)}")
        L.append(f"mrc {xs(b'zz')} {xs(good)}")
        # huge and negative sizes
        for rows, cols in ((100000, 100000), (65536, 65536), (-1, 4), (4, -1), (0, 0), (300, 300)):
            d = struct.pack("<5i", 0, rows, cols, 0, 2) + b"h\0" + b"\0" * 64
            L.append(f"mlr 2 {xs(d)}")
            L.append(f"mfr 0 {xs(d)}")
        # MAT_BYTE's conversion of numbers beyond a byte
        vals = [0.0, 127.0, 128.0, 255.0, 256.0, -1.0, -129.0, 3e9, -3e9, float("nan"), 1e300, 0.6]
        d = (
            struct.pack("<5i", 0, 1, len(vals), 0, 2)
            + b"b\0"
            + struct.pack(f"<{len(vals)}d", *vals)
        )
        L.append(f"mfr 0 {xs(d)}")
        L.append(f"mfr 4 {xs(d)}")
        L.append(f"mfr 2 {xs(d)}")
        # 1,001 variables
        one = struct.pack("<5i", 0, 1, 1, 0, 2) + b"x\0" + struct.pack("<d", 1.0)
        L.append(f"@10 mrc null {xs(one * 1001)}")
        L.append(f"mrc null {xs(one * 1000)}")
        # version 5: each numbers type in both orders, complex, names of 1, 4, 5, 8, 9 characters
        for big in (False, True):
            o = ">" if big else "<"
            for typ in self.V5_TYPES:
                for nm in (b"a", b"abcd", b"abcde", b"abcdefgh", b"abcdefghi"):
                    for cplx in (0, 1):
                        letter = self.V5_TYPES[typ][0]
                        fmt = o + ("I" if letter == "u" else letter)
                        vals = self.mat_vals(r, letter, 6)
                        el = self.v5_el(
                            o,
                            6,
                            struct.pack(o + "II", self.V5_CLASS[typ] | (0x800 * cplx), 0),
                            small=False,
                        )
                        el += self.v5_el(o, 5, struct.pack(o + "2i", 2, 3), small=False)
                        el += self.v5_el(o, 1, nm)
                        el += self.v5_el(o, typ, b"".join(struct.pack(fmt, v) for v in vals))
                        if cplx:
                            el += self.v5_el(
                                o, typ, b"".join(struct.pack(fmt, v) for v in vals[::-1])
                            )
                        m = struct.pack(o + "II", 14, len(el)) + el
                        f5 = self.mat5_header(big) + m
                        zz = zlib.compress(m, 6)
                        z = self.mat5_header(big) + struct.pack(o + "II", 15, len(zz)) + zz
                        # verbose for names of 1 and 8 characters (FS-238, FS-239); compressed for
                        # those two only (FS-240's readings mostly go through matrices too large to
                        # end within the alarm)
                        pre = "+gdiag=10000000 " if nm in (b"a", b"abcdefgh") else ""
                        L.append(f"{pre}mlr 2 {xs(f5)}")
                        if nm in (b"a", b"abcdefgh"):
                            L.append(f"{pre}mlr 2 {xs(z)}")
        # small numbers element, three dimensions, a matrix element of another type
        o = "<"
        el = self.v5_el(o, 6, struct.pack("<II", 6, 0), small=False)
        el3 = el + self.v5_el(o, 5, struct.pack("<3i", 1, 1, 1), small=False)
        el2 = el + self.v5_el(o, 5, struct.pack("<2i", 1, 1), small=False)
        tail = self.v5_el(o, 1, b"q") + self.v5_el(o, 7, struct.pack("<f", 2.5))
        for e in (el2 + tail, el3 + tail):
            m = struct.pack("<II", 14, len(e)) + e
            L.append(f"+gdiag=10000000 mlr 2 {xs(self.mat5_header(False) + m)}")
        m = struct.pack("<II", 5, 8) + b"\0" * 8
        L.append(f"mlr 2 {xs(self.mat5_header(False) + m)}")
        # a stream that decodes to more than 100 times its size, and one that does not decode
        e = (
            el
            + self.v5_el(o, 5, struct.pack("<2i", 100, 100), small=False)
            + self.v5_el(o, 1, b"big")
            + self.v5_el(o, 9, b"\0" * 80000)
        )
        zz = zlib.compress(struct.pack("<II", 14, len(e)) + e, 9)
        L.append(f"mlr 2 {xs(self.mat5_header(False) + struct.pack('<II', 15, len(zz)) + zz)}")
        L.append(
            f"mlr 2 {xs(self.mat5_header(False) + struct.pack('<II', 15, 12) + b'notzlibdata!')}"
        )
        # a complex matrix written; the diagnostic lines of every reader
        L.append(
            f"mlw {xs(b'z')} c2/2/3f800000/40000000/40400000/40800000/40a00000/40c00000/40e00000/41000000 {xs('o.mat')}"
        )
        for pre in (
            "+gdiagno=1 ",
            "+gdiagno=0 ",
            "+gdiag=10000040 ",
            "+gdiag=40 ",
            "+gdiag=10000000 +gdiagno=1 ",
        ):
            L.append(f"{pre}mlr 1 {xs(good)}")
            L.append(f"{pre}mfr 4 {xs(good)}")
            L.append(f"{pre}mrc {xs(b'abc')} {xs(good)}")
        L.append("mlr 1 @missing")
        L.append("mfr 4 @d")
        L.append("mrc null @nr")
        return [Batch("irules5", "irules5", alarm1(L), both=BOTH5)]

    # -- part 6 (§40-47): volumes read by name, MGH and MGZ, their tags, .xfm files, register.dat
    #: the bytes per voxel of each MGH type the reader stores (§43), and two it does not
    MGH_TYPES: ClassVar[dict[int, int]] = {
        0: 1, 1: 4, 3: 4, 4: 2, 10: 2, 6: 4, 7: 8, 2: 8, 5: 1, 9: 4, 8: 16, 99: 1
    }  # fmt: skip

    def mgh_voxels(self, r: random.Random, t: int, n: int) -> bytes:
        """n voxels of type t as an MGH file stores them (big-endian), floats with special values at
        times."""
        size = self.MGH_TYPES[t]
        if t in (3, 6, 7):
            vals = []
            for _ in range(n * (2 if t == 7 else 1)):
                k = r.random()
                if k < 0.05:
                    vals.append(r.choice([0x7FC00000, 0x7F800000, 0xFF800000, 0x80000000, 1]))
                else:
                    vals.append(f32bits(float(r.randint(-100, 100)) / r.choice([1, 2, 4])))
            return b"".join(fb(v) for v in vals)
        return bytes(
            r.randrange(256) if r.random() < 0.5 else r.choice([0, 1, 2, 255])
            for _ in range(n * size)
        )

    def xfm_text(self, r: random.Random) -> bytes:
        """An MNI .xfm file (§45): linear, concatenated, other types, inverted, singular, damaged."""

        def lin() -> bytes:
            k = r.random()
            if k < 0.1:
                rows = ["0 0 0 0"] * 3
            elif k < 0.2:
                rows = ["1 2 3 4", "2 4 6 8", "0 0 1 0"]
            else:
                rows = [
                    " ".join(
                        str(r.choice([0, 1, -1, 0.5, 1.25, 2, -3.5, 1e-7, 100])) for _ in range(4)
                    )
                    for _ in range(3)
                ]
                if r.random() < 0.5:
                    rows = [
                        f"1 0 0 {r.uniform(-9, 9):g}",
                        f"0 1 0 {r.uniform(-9, 9):g}",
                        f"0 0 1 {r.uniform(-9, 9):g}",
                    ]
            t = b"Transform_Type = Linear;\n"
            if r.random() < 0.15:
                t += b"Invert_Flag = True;\n"
            return t + b"Linear_Transform =\n " + "\n ".join(rows).encode() + b";\n"

        head = r.choice(
            [
                b"MNI Transform File\n",
                b"MNI Transform File\n% a comment\n\n",
                b"MNI Transform File",
                b"MNI Transform",
                b"Not a transform\n",
            ]
        )
        k = r.random()
        if k < 0.6:
            body = lin()
        elif k < 0.75:
            body = lin() + lin()
        elif k < 0.85:
            body = r.choice(
                [
                    b"Transform_Type = Thin_Plate_Spline_Transform;\nNumber_Dimensions = 3;\n",
                    b"Transform_Type = Grid_Transform;\nDisplacement_Volume = g.mnc;\n",
                    b"Transform_Type = Bogus;\n",
                ]
            )
        else:
            body = lin().replace(b"0", r.choice([b"x", b"0.0.1", b"nan", b"inf", b"\x00"]), 1)
        t = head + body
        if r.random() < 0.15 and t:
            t = t[: r.randrange(len(t))]
        return t

    def reg_text(self, r: random.Random) -> bytes:
        """A tkregister register.dat (§46): subject, resolutions, intensity, 16 numbers, a method
        word; values missing, special numbers."""

        def num() -> str:
            k = r.random()
            if k < 0.1:
                return r.choice(["nan", "inf", "-inf", "-0", "1e40", "0x10", "1e-50", "x", "1.5e"])
            return r.choice(["1", "0", "-1", "0.5", "1.000000", "2.5", "-0.25", "128", "3e1"])

        vals = [r.choice(["subj", "bert", "fsaverage", "s" * 50])]
        vals += [num() for _ in range(19)]
        n = r.choice([20, 20, 20, 20, r.randint(0, 21)])
        words = ["round", "rint", "floor", "tkregister", "tkreg", "TKREG", "Floor", "nearest", ""]
        t = "\n".join(vals[:n]) + "\n"
        if n == 20 and r.random() < 0.8:
            t += r.choice(words) + "\n"
        return t.encode()

    def mgh_tags(self, r: random.Random, files: list[str]) -> bytes:
        """0 to 4 tags after an MGH volume's data (§44)."""
        b = b""
        for _ in range(r.choice([0, 0, 1, 1, 2, 3, 4])):
            k = r.choice(
                [
                    "cmd",
                    "cmd",
                    "pedir",
                    "fs",
                    "aa",
                    "o2v",
                    "gaff",
                    "xfm",
                    "xfm",
                    "oxfm",
                    "frames",
                    "oct",
                    "warn",
                    "meta",
                    "geom",
                    "lab",
                    "other",
                    "zero",
                ]
            )
            if k == "cmd":
                c = r.choice([b"mri_convert a.mgz b.mgz", b"", b"x" * 300, b"a\x00b"])
                n = r.choice([len(c), len(c), len(c) + 5, max(0, len(c) - 1)])
                if r.random() < 0.03:
                    n = r.choice([-1, 2**31])  # FS-257's lengths
                b += be32(3) + be64(n) + c
            elif k == "pedir":
                c = r.choice([b"ROW", b"COL", b"UNKNOWN", b""])
                b += be32(41) + be64(len(c)) + c
            elif k == "fs":
                b += (
                    be32(43) + be64(r.choice([4, 4, 8, 2])) + fb(f32bits(r.choice([1.5, 3.0, 7.0])))
                )
            elif k in ("aa", "o2v", "gaff"):
                tag = {"aa": 33, "o2v": 44, "gaff": 14}[k]
                txt = matrix_text([self.fbit(r) for _ in range(16)]).ljust(1600, b"\x00")[:1600]
                b += be32(tag) + be64(1600) + txt
            elif k in ("xfm", "oxfm"):
                nm = r.choice(["w/t.xfm", "w/missing.xfm", "w/d/t.xfm", "w/bad.xfm", "w"])
                if r.random() < 0.05:
                    # names of 990 to 1,100 bytes (the tag over the 1,024-byte name field; FS-254)
                    nm = "w/" + "q" * r.randint(984, 1094) + ".xfm"
                raw = nm.encode() + b"\x00"
                if k == "xfm":
                    b += be32(31) + be64(len(raw)) + raw
                else:
                    b += be32(30) + be32(len(raw) + 1) + raw
                if nm == "w/d/t.xfm":
                    self._add(files, "D" + b"w/d".hex())
                if (
                    nm not in ("w/missing.xfm", "w") and len(nm) < 200
                ):  # a long name: no such file can exist
                    self._add(files, self._sized(self.fent("F", nm, 0, {0: self.xfm_text(r)})))
                if r.random() < 0.3:
                    self._add(files, "D" + b"w/transforms".hex())
                    self._add(
                        files,
                        self._sized(
                            self.fent("F", "w/transforms/talairach.xfm", 0, {0: self.xfm_text(r)})
                        ),
                    )
            elif k == "frames":
                nf = r.choice([1, 2])
                data = b"".join(self.frame_bytes(self.frame(r)[1], False) for _ in range(nf))
                b += be32(42) + be64(len(data) + r.choice([0, 0, 4])) + data
            elif k == "oct":
                _, v, n, fn, ents = self.ctab(r)
                b += be32(1) + self.ct_bytes(v, n, fn, ents)
            elif k == "warn":
                b += be32(r.choice([7, 45, 8])) + be64(8) + bytes(8)
            elif k == "meta":
                b += (
                    be32(13)
                    + be64(12)
                    + be32(r.choice([0, 1, 2]))
                    + be32(r.choice([1, 2]))
                    + fb(f32bits(20.0))
                )
            elif k == "geom":
                _, ints, fl, field = self.geom(r)
                sl = r.random() < 0.5
                g = self.geom_bytes(ints, fl, field, False, sl)
                b += (be32(10) + g + g) if sl else (be32(15) + be64(2 * len(g)) + g + g)
            elif k == "lab":
                b += be32(12)  # the labels: the volume's extent of ints (the file may lack them)
            elif k == "other":
                b += be32(r.choice([5, 77, 22, 40])) + be64(r.choice([0, 3, 16])) + bytes(16)
            else:
                b += be32(0)
        return b

    @staticmethod
    def _add(files: list[str], entry: str) -> None:
        """A case entry added once: a later entry for the same name is dropped."""
        key = entry.split(":", 1)[0][1:]
        if all(e.split(":", 1)[0][1:] != key for e in files):
            files.append(entry)

    @staticmethod
    def _sized(entry: str) -> str:
        """A case entry whose size is its written bytes' (fent with size 0 and one write)."""
        head, _, rest = entry.partition(":0+0:")
        if not rest:
            return entry
        return f"{head}:{len(bytes.fromhex(rest))}+0:{rest}"

    def mgh_file(self, r: random.Random, files: list[str]) -> bytes:
        """An MGH file (§43): header, voxels, scan parameters, tags; damaged at times."""
        dims = [r.choice([1, 2, 2, 3, 4]) for _ in range(3)]
        if r.random() < 0.06:
            dims[r.randrange(3)] = r.choice([0, -1, 300])
        nf = r.choice([1, 1, 1, 2, 3, 0])
        t = r.choice([0, 0, 3, 3, 1, 4, 10, 6, 7, 2, 5, 9, 99])
        version = r.choice([1, 1, 1, 1, 0, 2, 0x101, 0x201, -1])
        ras = r.choice([1, 1, 1, 0, -1, 2])
        b = b"".join(be32(v) for v in (version, *dims, nf, t, r.choice([1, 0, 5])))
        b += struct.pack(">h", ras)
        if ras > 0:
            fl = [self.fbit(r) for _ in range(15)]
            if r.random() < 0.6:
                fl = [f32bits(v) for v in (1, 1, r.choice([1, 2.5]), -1, 0, 0, 0, 0, -1, 0, 1, 0)]
                fl += [f32bits(r.uniform(-20, 20)) for _ in range(3)]
            b += b"".join(fb(x) for x in fl)
        b = b.ljust(284, b"\x00")
        n = max(0, dims[0]) * max(0, dims[1]) * max(0, dims[2]) * max(0, nf if t != 6 else 9)
        if n <= 4096:
            b += self.mgh_voxels(r, t, n)
        k = r.choice([0, 1, 2, 3, 4, 5, 5, 5])
        b += b"".join(fb(f32bits(v)) for v in (2000.0, 0.1745, 30.0, 900.0, 256.0)[:k])
        if k == 5:
            b += self.mgh_tags(r, files)
        if r.random() < 0.12 and len(b) > 1:
            b = b[: r.randrange(1, len(b))]
        return b

    def mgh_read(self, r: random.Random, name: str, files: list[str]) -> str:
        """A line reading `name` with one of part 6's commands."""
        pre = ""
        k = r.random()
        if k < 0.1:
            pre += "+env=FS_SKIP_TAGS=1 "
        elif k < 0.18:
            pre += "+env=FS_MGZIO_USEVOXELBUFREAD=1 "
        g = r.random()
        if g < 0.08:
            pre += "+gdiag=10000040 "
        elif g < 0.16:
            pre += "+gdiag=10000 "
        F = ",".join(files) if files else "-"
        c = r.random()
        if c < 0.45:
            v = r.choice([1, 1, 0])
            fr = r.choice([-1, -1, -1, 0, 1, 2, -2, -3])
            return f"{pre}mgr {v} {fr} {xs(name.encode())} {F}"
        if c < 0.65:
            return f"{pre}mrd {r.choice([-1, 3])} {r.choice([0, 1])} {xs(name.encode())} {F}"
        if c < 0.85:
            return f"{pre}mrh {r.choice([-1, 3])} {r.choice([0, 1])} {xs(name.encode())} {F}"
        return f"{pre}mri {r.choice([0, 1])} {xs(name.encode())} {F}"

    def imgh(self, r_name: str = "imgh", count: int = 500, tags: bool = False) -> list[Batch]:
        """§41 to §44 on MGH and MGZ files: every type, extents, frames, RAS flags, scan
        parameters, tags; plain, compressed, cut; read by mgr, mrd, mrh, mri."""
        r = self.rng(r_name)
        L = []
        for _ in range(count):
            files: list[str] = []
            data = self.mgh_file(r, files) if not tags else self.mgh_tagged(r, files)
            z = r.random()
            if z < 0.45:
                name = r.choice(["w/a.mgh", "w/a.MGH"])
                files.insert(0, self._sized(self.fent("F", name, 0, {0: data})))
            else:
                name = r.choice(["w/a.mgz", "w/a.mgh.gz", "w/a.MGZ"])
                cut = r.choice([0, 0, 0, 0, r.randint(1, 30)])
                files.insert(0, f"G{name.encode().hex()}:{cut}:{len(data)}+0:{data.hex()}")
            if r.random() < 0.08:
                name = name + r.choice(
                    ["#0", "#1:2", "#0:0", "#-1", "#2:1", "#x", "@mgh", "#0@mgh"]
                )
            L.append(self.mgh_read(r, name, files))
        return [Batch(r_name, r_name, alarm1(L), both=BOTH6, slot=SLOT6)]

    def mgh_tagged(self, r: random.Random, files: list[str]) -> bytes:
        """A small whole MGH file always followed by its five scan parameters and tags."""
        b = b"".join(be32(v) for v in (1, 2, 2, 1, 1, 0, 1)) + struct.pack(">h", 1)
        b += b"".join(fb(f32bits(v)) for v in (1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0))
        b = b.ljust(284, b"\x00") + bytes([1, 2, 3, 4])
        b += b"".join(fb(f32bits(v)) for v in (2000.0, 0.1745, 30.0, 900.0, 256.0))
        for _ in range(r.choice([1, 2, 3])):
            b += self.mgh_tags(r, files)
        if r.random() < 0.1:
            b = b[: r.randrange(300, len(b))] if len(b) > 300 else b
        return b

    def itag6(self) -> list[Batch]:
        """§44: the tags after an MGH volume's data, each kind, lengths the file lacks; talairach
        names with .xfm files beside them (right, cut, singular, other types)."""
        return self.imgh("itag6", 400, tags=True)

    def ixfm(self) -> list[Batch]:
        """§45: .xfm files read alone (linear, concatenated, inverted, singular, other types,
        damaged, cut, missing)."""
        r = self.rng("ixfm")
        L = []
        for _ in range(300):
            nm = r.choice(["w/t.xfm", "w/t.xfm", "w/t", "w/missing.xfm", "w"])
            F = (
                "-"
                if nm in ("w/missing.xfm", "w")
                else self._sized(self.fent("F", nm, 0, {0: self.xfm_text(r)}))
            )
            L.append(f"xfm {xs(nm.encode())} {F}")
        return [Batch("ixfm", "ixfm", alarm1(L), both=BOTH6)]

    def ireg(self) -> list[Batch]:
        """§46: register.dat files (0 to 21 values, special numbers, the method words), missing
        files."""
        r = self.rng("ireg")
        L = []
        for _ in range(300):
            nm = r.choice(["w/register.dat", "w/register.dat", "w/r.txt", "w/missing.dat"])
            F = (
                "-"
                if nm == "w/missing.dat"
                else self._sized(self.fent("F", nm, 0, {0: self.reg_text(r)}))
            )
            L.append(f"rrr {xs(nm.encode())} {F}")
        return [Batch("ireg", "ireg", alarm1(L), both=BOTH6)]

    def irules6(self) -> list[Batch]:
        """Fixed cases of §41 to §46: names (no folder, empty, frames and formats in both orders,
        bad frames, unknown formats), a volume's frames chosen by name, missing and unreadable files,
        folders, cut headers (FS-167), the header alone and with voxels, each type once."""
        L = []
        one = b"".join(be32(v) for v in (1, 2, 1, 1, 3, 0, 1)) + struct.pack(">h", 0)
        one = one.ljust(284, b"\x00") + bytes(range(6))
        whole = self._sized(self.fent("F", "w/a.mgh", 0, {0: one}))
        nx = xs
        for nm in [
            "w/a.mgh",
            "w/a.mgh#0",
            "w/a.mgh#1",
            "w/a.mgh#2",
            "w/a.mgh#3",
            "w/a.mgh#0:2",
            "w/a.mgh#2:0",
            "w/a.mgh#-1",
            "w/a.mgh#x",
            "w/a.mgh#1:",
            "w/a.mgh#:1",
            "w/a.mgh#1:x",
            "w/a.mgh@mgh",
            "w/a.mgh@mgh#1",
            "w/a.mgh#1@mgh",
            "w/a.mgh@bogus",
            "w/a.mgh@",
            "w/a.mgh#",
            "",
            "w/a.mgh#4294967297",
            "w/a.xyz",
            "w/missing.mgh",
            "nr",
            "w/a.mgh/",
            "a.mgh",
        ]:
            # an empty name and a folder go to the COR reader (another part's, §104): mri_read's
            # empty-name error only
            for k in (0, 1):
                L.append(f"mrd -1 {k} {nx(nm.encode())} {whole}")
                if nm:
                    L.append(f"mrh -1 {k} {nx(nm.encode())} {whole}")
        for t in sorted(self.MGH_TYPES):
            b = b"".join(be32(v) for v in (1, 2, 1, 1, 1, t, 1)) + struct.pack(">h", 1)
            b += b"".join(fb(f32bits(v)) for v in (1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0))
            b = b.ljust(284, b"\x00") + bytes(range(2 * self.MGH_TYPES[t] * (9 if t == 6 else 1)))
            e = self._sized(self.fent("F", "w/t.mgh", 0, {0: b}))
            for v, fr in ((1, -1), (0, -1), (1, 0)):
                L.append(f"mgr {v} {fr} {nx(b'w/t.mgh')} {e}")
        for cut in (0, 3, 4, 8, 12, 20, 24, 27, 28, 29, 30, 100, 283, 284, 285, 289):
            e = (
                self._sized(self.fent("F", "w/c.mgh", 0, {0: one[:cut]}))
                if cut
                else self.fent("F", "w/c.mgh", 0)
            )
            L.append(f"mgr 1 -1 {nx(b'w/c.mgh')} {e}")
            ez = (
                f"G{b'w/c.mgz'.hex()}:0:{cut}+0:{one[:cut].hex()}"
                if cut
                else f"G{b'w/c.mgz'.hex()}:0:0"
            )
            L.append(f"mgr 1 -1 {nx(b'w/c.mgz')} {ez}")
        for nm in ("w/a.txt", "w/a.mgh.gz", "w/a.gz", "w/A.MgZ"):
            L.append(f"mgr 1 -1 {nx(nm.encode())} {self._sized(self.fent('F', nm, 0, {0: one}))}")
        L.append(f"mgr 1 -1 {nx(b'w/d.mgh')} D{b'w/d.mgh'.hex()}")
        L.append(f"mrh 3 0 {nx(b'w/u.mgh')} U{b'w/u.mgh'.hex()}:{len(one)}+0:{one.hex()}")
        for txt in (
            b"",
            b"s\n",
            b"s\n1\n",
            b"s\n1\n2\n",
            b"s\n1\n2\n3\n1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0\n",
            b"s\n1 2 3\n" + b"1 0 0 0\n" * 4,
            b"s\n1 2 3\n" + b"1 0 0 0\n" * 4 + b"round\n",
            b"s\n1 2 3\n" + b"1 0 0 0\n" * 4 + b"tkregister\n",
            b"s\n1 2 3\n" + b"1 0 0 0\n" * 4 + b"q\n",
            b"s\n1 2 3\n" + b"1 0 0 0\n" * 4 + b"x" * 999 + b"\n",
        ):
            e = (
                self._sized(self.fent("F", "w/r.dat", 0, {0: txt}))
                if txt
                else self.fent("F", "w/r.dat", 0)
            )
            L.append(f"rrr {nx(b'w/r.dat')} {e}")
        L.append(f"rrr {nx(b'w/missing.dat')} -")
        L.append(f"rrr {nx(b'w')} -")
        for txt in (
            b"MNI Transform File\nTransform_Type = Linear;\nLinear_Transform =\n1 0 0 0\n0 1 0 0\n0 0 1 0;\n",
            b"MNI Transform File\nTransform_Type = Linear;\nLinear_Transform =\n0 0 0 0\n0 0 0 0\n0 0 0 0;\n",
            b"MNI Transform File\nTransform_Type = Linear;\nLinear_Transform =\n1 0 0 0\n0 1 0 0\n0 0 1 0;\n"
            b"Transform_Type = Linear;\nLinear_Transform =\n2 0 0 1\n0 2 0 1\n0 0 2 1;\n",
            b"MNI Transform File\n",
            b"",
        ):
            for nm in (b"w/t.xfm", b"w/t"):
                e = (
                    self._sized(self.fent("F", nm.decode(), 0, {0: txt}))
                    if txt
                    else self.fent("F", nm.decode(), 0)
                )
                L.append(f"xfm {nx(nm)} {e}")
        return [Batch("irules6", "irules6", alarm1(L), both=BOTH6, slot=SLOT6)]

    # -- part 7: Bruker ParaVision studies (§48-55)
    @staticmethod
    def jnum(r: random.Random, kind: str) -> str:
        """A number as a parameter file may spell it: an integer (kind "i") or a real ("f"), plain
        mostly, odd at times (blanks, signs, hex, overflow, words, nothing)."""
        if r.random() < 0.8:
            if kind == "i":
                return str(r.choice([1, 2, 3, 4, 2, 3, 0, 5, 64, 128]))
            return r.choice(["1", "2.5", "30", "0.125", "-1.5", "1e1", "256", "0.0", "-0"])
        odd = [
            "",
            " ",
            "abc",
            "+3",
            "-2",
            "0x10",
            "  7",
            "2147483648",
            "-2147483649",
            "99999999999",
        ]
        if kind == "f":
            odd += ["nan", "-inf", "INF", "1e400", "-1e-400", "0x1p3", "1.5e", ".5", "4.9e-324"]
        return r.choice(odd)

    def jfile(
        self, r: random.Random, entries: list[str], tail: bool = True, plain: bool = False
    ) -> bytes:
        """A parameter file of the given lines (each with its newline): a title first; lines after
        ##END= at times; unless ``plain`` (a complete study's files), CR LF line ends, a long line
        taken in pieces and a missing last newline at times."""
        lines = ["##TITLE=Parameter List\n", "##JCAMPDX=4.24\n", "$$ @vis= a comment\n"]
        lines += entries
        if tail:
            lines.append("##END=\n")
            if r.random() < 0.15:
                lines.append(r.choice(entries) if entries else "##$IM_SIX=99\n")
        if not plain and r.random() < 0.06:
            # a line of 600 bytes or more: its first 511 bytes are a line without ## (skipped); the
            # rest is another line, here a parameter
            lines.insert(
                r.randrange(1, len(lines)), "$$ " + "a" * r.randint(508, 700) + "##$IM_SIX=7\n"
            )
        text = "".join(lines)
        if not plain and r.random() < 0.1:
            text = text.replace("\n", "\r\n")
        if not plain and r.random() < 0.08 and text.endswith("\n"):
            text = text.rstrip("\r\n")
        return text.encode("latin-1")

    def d3proc_text(self, r: random.Random, dims: tuple[int, int, int] | None = None,
                    complete: bool = False) -> bytes:  # fmt: skip
        """A d3proc file (§50)."""
        w, h, d = dims or (r.randint(1, 4), r.randint(1, 4), r.randint(1, 4))
        ent = [f"##$IM_SIX={w}\n", f"##$IM_SIY={h}\n", f"##$IM_SIZ={d}\n"]
        if r.random() < 0.3:
            ent.insert(r.randint(0, 3), f"##$IM_SIT={r.choice([1, 1, 2, d])}\n")
        ent.append(f"##$DATTYPE={r.choice(['ip_short', 'ip_short', 'ip_int'])}\n")
        if not complete:
            for _ in range(r.choice([0, 0, 1, 2])):
                k = r.randrange(len(ent))
                name = ent[k].split("=", 1)[0]
                if r.random() < 0.4:
                    del ent[k]
                elif name == "##$DATTYPE":
                    ent[k] = "##$DATTYPE=" + r.choice(
                        ["ip_byte", "ip_float", "", "ip_shortx", "ip_shor", " ip_short", "( ip_int )"]
                    ) + "\n"  # fmt: skip
                else:
                    ent[k] = f"{name}={self.jnum(r, 'i')}\n"
        if r.random() < 0.2:
            r.shuffle(ent)
        return self.jfile(r, ent, tail=complete or r.random() < 0.85, plain=complete)

    def reco_text(self, r: random.Random, dims: tuple[int, int, int] | None = None,
                  typ: str = "_16BIT_SGN_INT", complete: bool = False,
                  big: bool = False) -> bytes:  # fmt: skip
        """A reco file (§51): the transposition, the field of view, the sizes, the word type, the
        mode, the origin; odd dimensions, numbers and word types, values missing at the end."""
        w, h, d = dims or (r.randint(1, 4), r.randint(1, 4), r.randint(1, 4))
        dim = 3 if complete or r.random() < 0.8 else r.choice([2, 2, 1, 4, 0])

        def nums(kind: str, base: list) -> str:
            n = dim if dim in (2, 3) else r.choice([0, 1, 3])
            if complete or r.random() < 0.85:
                v = [str(x) for x in base[:n]]
            else:
                v = [self.jnum(r, kind) for _ in range(n)]
            return " ".join(v)

        fov = [r.choice([1, 2, 2.5, 3.2, 0.8]) for _ in range(3)]
        ft = [x if r.random() < 0.8 else x * 2 for x in (w, h, d)]
        ent = [
            f"##$RECO_transposition=( 1 )\n{r.choice([0, 0, 0, 1, 2, -1]) if not complete else r.choice([0, 1])}\n",
            f"##$RECO_fov=( {dim} )\n{nums('f', fov)}\n",
            f"##$RECO_size=( {dim} )\n{nums('i', [w, h, d])}\n",
            f"##$RECO_ft_size=( {dim} )\n{nums('i', ft)}\n",
            f"##$RECO_wordtype={typ}\n",
            "##$RECO_mode=FT_MODE\n",
            "##ORIGIN=Bruker BioSpin MRI GmbH\n",
            f"##$RECO_byte_order={'bigEndian' if big else 'littleEndian'}\n",
        ]
        if not complete:
            for _ in range(r.choice([0, 0, 1, 2])):
                k = r.randrange(len(ent))
                if r.random() < 0.4:
                    del ent[k]
                elif ent[k].startswith("##$RECO_wordtype"):
                    ent[k] = "##$RECO_wordtype=" + r.choice(
                        ["_8BIT_UNSGN_INT", "_32BIT_FLOAT", "_16BIT_SGN_IN", "_16BIT_SGN_I", "_32BIT_SGN_INTEGER", ""]
                    ) + "\n"  # fmt: skip
                elif "\n" in ent[k][:-1]:
                    head = ent[k].split("\n", 1)[0]
                    ent[k] = head + "\n" + self.jnum(r, "f") + "\n"
            if r.random() < 0.08:
                # a parameter whose value line the file lacks
                ent.append(r.choice(["##$RECO_transposition=( 1 )\n", f"##$RECO_fov=( {dim} )\n",
                                     f"##$RECO_size=( {dim} )\n", f"##$RECO_ft_size=( {dim} )\n"]))  # fmt: skip
                return self.jfile(r, ent, tail=False)
        return self.jfile(r, ent, tail=complete or r.random() < 0.85, plain=complete)

    def acqp_text(self, r: random.Random, complete: bool = False) -> bytes:
        """An acqp file (§52): the owner and its two lines, the dimension, the flip angle, the times,
        the offsets, the gradient matrix; values missing, fewer numbers, the owner at the end."""
        gm = r.choice([[1, 0, 0, 0, 1, 0, 0, 0, 1], [0, 1, 0, -1, 0, 0, 0, 0, 1],
                       [0.866, 0.5, 0, -0.5, 0.866, 0, 0, 0, 1], [1, 0, 0, 0, 0, -1, 0, 1, 0]])  # fmt: skip
        ent = [
            "##OWNER=nmrsu\n$$ Mon Jan 1 00:00:00 2024 UTC\n$$ /opt/PV6.0.1/data/nmrsu/x/acqp\n",
            f"##$ACQ_dim={3 if complete or r.random() < 0.85 else r.choice([2, 1, 0])}\n",
            f"##$ACQ_flip_angle={self.jnum(r, 'f') if not complete else '30'}\n",
            f"##$ACQ_repetition_time=( 1 )\n{r.choice(['2000', '1500.5', '15'])}\n",
            f"##$ACQ_echo_time=( 1 )\n{r.choice(['10', '7.5', '3.25'])}\n",
            f"##$ACQ_inversion_time=( 1 )\n{r.choice(['0', '900'])}\n",
            f"##$ACQ_read_offset=( 1 )\n{r.choice(['0', '1.5', '-2.25'])}\n",
            f"##$ACQ_phase1_offset=( 1 )\n{r.choice(['0', '-1', '0.5'])}\n",
            f"##$ACQ_slice_offset=( 1 )\n{r.choice(['0', '3', '-0.75'])}\n",
            "##$ACQ_grad_matrix=( 1, 3, 3 )\n" + " ".join(str(x) for x in gm) + "\n",
        ]
        if not complete:
            for _ in range(r.choice([0, 0, 1, 2])):
                k = r.randrange(len(ent))
                if r.random() < 0.4:
                    del ent[k]
                elif ent[k].startswith("##$ACQ_grad_matrix"):
                    n = r.randint(0, 9)
                    ent[k] = "##$ACQ_grad_matrix=( 1, 3, 3 )\n" + " ".join(
                        self.jnum(r, "f") for _ in range(n)) + "\n"  # fmt: skip
                elif ent[k].startswith("##$ACQ_dim") or ent[k].startswith("##$ACQ_flip"):
                    ent[k] = ent[k].split("=", 1)[0] + "=" + self.jnum(r, "f") + "\n"
                elif ent[k].startswith("##OWNER"):
                    ent[k] = "##OWNER=nmrsu\n"
                else:
                    ent[k] = ent[k].split("\n", 1)[0] + "\n" + self.jnum(r, "f") + "\n"
            if r.random() < 0.1:
                # the owner or a time as the file's last line
                ent.append(r.choice(["##OWNER=nmrsu\n", "##OWNER=nmrsu\n$$ one line\n",
                                     "##$ACQ_echo_time=( 1 )\n", "##$ACQ_grad_matrix=( 1, 3, 3 )\n",
                                     "##$ACQ_slice_offset=( 1 )\n"]))  # fmt: skip
                return self.jfile(r, ent, tail=False)
        return self.jfile(r, ent, tail=complete or r.random() < 0.85, plain=complete)

    def bsp_line(self, r: random.Random) -> bytes:
        """A line for splitParameterValue (§49): text before ##, the name, =, a value with
        parentheses, blanks, CR, newlines; some without ## or =; long names and values (the probe's
        buffers hold them: FS-259 is the readers')."""
        pre = r.choice(["", "", "", "$$ ", "ab", "#", "# #", "=", "x="])
        mark = r.choice(["##", "##", "##", "##", "#", "", "###"])
        name = r.choice(
            ["$IM_SIX", "END", "OWNER", "$RECO_fov", "TITLE", "", "a b", "$X(1)", "##y"]
        )
        if r.random() < 0.08:
            name = "n" * r.randint(200, 300)
        eq = r.choice(["=", "=", "=", "", "==", "= "])
        val = r.choice(
            ["( 3 )", "3", "", "(1, 3, 3)", "ip_short", " a ( b ) c ", "((", ")", "x=y", "##z=1"]
        )
        if r.random() < 0.08:
            val = "v" * r.randint(100, 600)
        end = r.choice(["\n", "\n", "\r\n", "", "\n\n", "\nmore\n", "\r", "\x00tail\n"])
        return (pre + mark + name + eq + val + end).encode("latin-1")

    def ibsp(self) -> list[Batch]:
        """§49: single lines split into a name and a value."""
        r = self.rng("ibsp")
        return [Batch("ibsp", "ibsp", alarm1([f"bsp {xs(self.bsp_line(r))}" for _ in range(300)]),
                      both=BOTH7)]  # fmt: skip

    def ibrk(self) -> list[Batch]:
        """§50-52: each reader on generated files (complete, missing, odd, unsupported or cut lines,
        ##END= with lines after it, CR LF, a long line in pieces), a missing file and a folder."""
        r = self.rng("ibrk")
        L = []
        for i in range(600):
            c = ("bd3", "brc", "bacq")[i % 3]
            k = r.random()
            if k < 0.04:
                L.append(f"{c} {xs('w/missing')} -")
                continue
            if k < 0.07:
                L.append(f"{c} {xs('w/f')} {self.fent('D', 'w/f')}")
                continue
            data = (self.d3proc_text(r) if c == "bd3" else self.reco_text(r) if c == "brc"
                    else self.acqp_text(r))  # fmt: skip
            L.append(f"{c} {xs('w/f')} {self._sized(self.fent('F', 'w/f', 0, {0: data}))}")
        return [Batch("ibrk", "ibrk", alarm1(L), both=BOTH7)]

    def ibvx(self) -> list[Batch]:
        """§53: the geometry from given records: extents 0 to 6, transpositions 0, 1, 2, -1,
        dimensions 0 to 3, sizes, offsets and matrices with zeros of both signs, NaN, infinities."""
        r = self.rng("ibvx")
        nice = [0.5, 1.0, 0.25, 2.0, 0.1, 1.5, -1.0, 0.75]
        odd = [0.0, -0.0, float("nan"), float("inf"), -float("inf"), 1e-310, 3e38, -2.5]

        def v(pool_odd: float) -> str:
            return f64(r.choice(odd) if r.random() < pool_odd else r.choice(nice))

        L = []
        for _ in range(300):
            ext = [r.randint(0, 6) for _ in range(3)]
            tr = r.choice([0, 0, 1, 1, 2, -1])
            dim = r.choice([3, 3, 3, 2, 1, 0])
            gm = r.choice([[1, 0, 0, 0, 1, 0, 0, 0, 1], [0, 1, 0, -1, 0, 0, 0, 0, 1],
                           [0.866, 0.5, 0, -0.5, 0.866, 0, 0, 0, 1]])  # fmt: skip
            gmb = [f64(x) if r.random() > 0.1 else f64(r.choice(odd)) for x in gm]
            rec = (
                [str(tr), str(dim)] + [v(0.12) for _ in range(3)] + [v(0.1) for _ in range(6)] + gmb
            )
            L.append(f"bvx {ext[0]} {ext[1]} {ext[2]} {','.join(rec)}")
        return [Batch("ibvx", "ibvx", alarm1(L), both=BOTH7)]

    def study(
        self, r: random.Random, base: str, whole: bool = False
    ) -> tuple[list[str], tuple[int, int, int]]:
        """A study folder (§30, §54): its five files, three-quarters of them complete; the voxels
        short or int, little- or big-endian, 2dseq of FreeSurfer's length (2 bytes a voxel), the
        type's length, half, a byte less or more, longer."""
        dims = (r.randint(1, 4), r.randint(1, 3), r.randint(1, 3))
        complete = r.random() < 0.75
        typ = r.choice(["_16BIT_SGN_INT", "_16BIT_SGN_INT", "_32BIT_SGN_INT"])
        big = r.random() < 0.15
        n = dims[0] * dims[1] * dims[2]
        size = r.choice([2 * n, 2 * n, 2 * n, 2 * n, 2 * n, (4 if typ.startswith("_32") else 2) * n,
                         (4 if typ.startswith("_32") else 2) * n, n, 2 * n - 1, 2 * n + 1, 3 * n])  # fmt: skip
        vox = bytes(r.choice([0, 1, 2, 0x7F, 0x80, 0xFF, r.randint(0, 255)]) for _ in range(size))
        files = [
            self.fent("D", base),
            self._sized(self.fent("F", base + "/method", 0, {0: b"##$Method=FLASH\n##END=\n"})),
            self._sized(self.fent("F", base + "/acqp", 0, {0: self.acqp_text(r, complete)})),
            self.fent("D", base + "/pdata"),
            self.fent("D", base + "/pdata/1"),
            self._sized(self.fent("F", base + "/pdata/1/2dseq", 0, {0: vox})),
            self._sized(
                self.fent(
                    "F", base + "/pdata/1/d3proc", 0, {0: self.d3proc_text(r, dims, complete)}
                )
            ),
            self._sized(
                self.fent(
                    "F", base + "/pdata/1/reco", 0, {0: self.reco_text(r, dims, typ, complete, big)}
                )
            ),
        ]
        if not whole and r.random() < 0.05:
            files.pop(r.choice([1, 2, 5, 6, 7]))
        return files, dims

    def ibkr(self) -> list[Batch]:
        """§54: studies read whole or as a header (brukerRead), through mri_read (by type 18 and found
        by name), and readBrukerVolume on volumes of each type and odd lengths."""
        r = self.rng("ibkr")
        L = []
        for _ in range(400):
            k = r.random()
            if k < 0.2:
                t = r.choice([1, 1, 2, 3, 4, 4, 10])
                ext = (r.randint(1, 3), r.randint(1, 3), r.randint(1, 2))
                n = ext[0] * ext[1] * ext[2]
                size = r.choice([2 * n, 2 * n, 2 * n - 1, 4 * n, 0, 8 * n])
                data = bytes(r.randint(0, 255) for _ in range(size))
                F = self._sized(self.fent("F", "w/v", 0, {0: data}))
                L.append(f"brv {t} {ext[0]} {ext[1]} {ext[2]} {xs('w/v')} {F}")
                continue
            base = r.choice(["w/s", "w/s", "w/1"])
            files, _ = self.study(r, base)
            name = base + r.choice(["", "", "", "/"])
            F = ",".join(files)
            c = r.random()
            if c < 0.6:
                L.append(f"bkr {r.choice([1, 1, 0])} {xs(name)} {F}")
            else:
                L.append(f"mrd {r.choice([-1, 18])} 0 {xs(name)} {F}")
        return [Batch("ibkr", "ibkr", alarm1(L), both=BOTH7)]

    def irules7(self) -> list[Batch]:
        """Fixed cases of §49 to §54: each reader's missing file and folder, each message once,
        the 13-character word types, the dimensions 2, 1 and 4, the owner at the end, a study
        missing each file, a study with each type, the volume's missing file and unknown type."""
        L = []

        def f(name: str, data: bytes) -> str:
            return self._sized(self.fent("F", name, 0, {0: data}))

        for c in ("bd3", "brc", "bacq"):
            L.append(f"{c} {xs('w/missing')} -")
            L.append(f"{c} {xs('w/d')} {self.fent('D', 'w/d')}")
            L.append(f"{c} {xs('w/u')} {self.fent('U', 'w/u', 3, {0: b'abc'})}")
            L.append(f"{c} {xs('w/e')} {f('w/e', b'')}")
        for v in ["ip_short", "ip_int", "ip_byte", "ip_short\r", "", " ip_short", "IP_SHORT"]:
            L.append(
                f"bd3 {xs('w/f')} {f('w/f', ('##$DATTYPE=' + v + chr(10) + '##END=' + chr(10)).encode())}"
            )
        for d3 in [b"##$IM_SIZ=3\n##$IM_SIT=5\n", b"##$IM_SIT=5\n##$IM_SIZ=3\n", b"##$IM_SIX=( 4 )\n",
                   b"##$IM_SIX=4\n##END=\n##$IM_SIY=9\n", b"##$IM_SIX=4##$IM_SIY=5\n"]:  # fmt: skip
            L.append(f"bd3 {xs('w/f')} {f('w/f', d3)}")
        for v in ["_16BIT_SGN_INT", "_32BIT_SGN_INT", "_16BIT_SGN_IN", "_16BIT_SGN_I", "_16BIT_SGN_INTxyz",
                  "_8BIT_UNSGN_INT", "_32BIT_FLOAT", ""]:  # fmt: skip
            L.append(f"brc {xs('w/f')} {f('w/f', ('##$RECO_wordtype=' + v + chr(10)).encode())}")
        for rc in [b"##$RECO_fov=( 2 )\n2 3\n##$RECO_size=( 2 )\n4 5\n##$RECO_ft_size=( 2 )\n4 5\n",
                   b"##$RECO_fov=( 1 )\n2\n##$RECO_size=( 4 )\n4 5 6 7\n##$RECO_ft_size=( 0 )\n\n",
                   b"##$RECO_fov=( 3 )\n2 3 4\n##$RECO_size=( 3 )\n0 -1 2\n##$RECO_ft_size=( 3 )\n1 0 -3\n",
                   b"##$RECO_transposition=( 1 )\n", b"##$RECO_fov=( 3 )\n", b"##$RECO_size=( 3 )\n",
                   b"##$RECO_ft_size=( 3 )\n", b"##$RECO_mode=FT_MODE\n##ORIGIN=Bruker\n##$RECO_byte_order=bigEndian\n",
                   b"##$RECO_fov=( 3 )\n1e400 nan -inf\n##$RECO_size=( 3 )\n2 2 2\n"]:  # fmt: skip
            L.append(f"brc {xs('w/f')} {f('w/f', rc)}")
        for aq in [b"##OWNER=nmrsu\n", b"##OWNER=nmrsu\none\n", b"ab##OWNER=x\n", b"##$ACQ_dim=2\n",
                   b"##$ACQ_dim=( 3 )\n", b"##$ACQ_flip_angle=\n", b"##$ACQ_flip_angle=90\n##$ACQ_flip_angle=x\n",
                   b"##$ACQ_repetition_time=( 1 )\n", b"##$ACQ_echo_time=( 1 )\n", b"##$ACQ_inversion_time=( 1 )\n",
                   b"##$ACQ_read_offset=( 1 )\n", b"##$ACQ_phase1_offset=( 1 )\n", b"##$ACQ_slice_offset=( 1 )\n",
                   b"##$ACQ_grad_matrix=( 1, 3, 3 )\n", b"##$ACQ_grad_matrix=( 1, 3, 3 )\n1 2 3\n",
                   b"##$ACQ_grad_matrix=( 1, 3, 3 )\n1 2 3 4 5 6 7 8 9 10\n"]:  # fmt: skip
            L.append(f"bacq {xs('w/f')} {f('w/f', aq)}")
        # the whole studies from a sequence of their own, the same for every --seed (fixed cases)
        r = random.Random("irules7")
        for typ in ("_16BIT_SGN_INT", "_32BIT_SGN_INT"):
            for big in (False, True):
                files, dims = self.study(r, "w/s", whole=True)
                n = dims[0] * dims[1] * dims[2]
                rc = self.reco_text(random.Random(7), dims, typ, True, big)
                files[7] = f("w/s/pdata/1/reco", rc)
                files[5] = f("w/s/pdata/1/2dseq", bytes((i * 7) % 256 for i in range(2 * n)))
                files[6] = f("w/s/pdata/1/d3proc", self.d3proc_text(random.Random(7), dims, True))
                files[2] = f("w/s/acqp", self.acqp_text(random.Random(7), True))
                for line in (f"bkr 1 {xs('w/s')} {','.join(files)}", f"bkr 0 {xs('w/s')} {','.join(files)}",
                             f"mrd -1 0 {xs('w/s')} {','.join(files)}"):  # fmt: skip
                    L.append(line)
        files, _ = self.study(random.Random(11), "w/s", whole=True)
        for drop in (1, 2, 5, 6, 7):
            L.append(f"bkr 1 {xs('w/s')} {','.join(e for i, e in enumerate(files) if i != drop)}")
        L.append(f"bkr 1 {xs('w/missing')} -")
        L.append(f"bkr 1 {xs('w/f')} {f('w/f', b'x')}")
        for t in (0, 1, 2, 3, 4, 10):
            L.append(f"brv {t} 2 2 1 {xs('w/v')} {f('w/v', bytes(range(1, 17)))}")
        L.append(f"brv 4 2 2 1 {xs('w/missing')} -")
        L.append(f"brv null {xs('w/v')} {f('w/v', bytes(8))}")
        return [Batch("irules7", "irules7", alarm1(L), both=BOTH7)]

    # -- part 8: 2-D images (§56 to §64)
    @staticmethod
    def img_float(r: random.Random) -> int:
        """A float's bits: NaNs with payloads, infinities, -0, subnormal numbers, values beyond the byte
        and integer ranges, bytes, ordinary numbers."""
        k = r.randrange(24)
        if k == 0:
            return r.choice([0x7FC00000, 0xFFC00000, 0x7FC12345, 0xFF800001, 0x7F800001])
        if k == 1:
            return r.choice([0x7F800000, 0xFF800000, 0x80000000, 0x00000001, 0x00800000])
        if k == 2:
            return f32bits(r.choice([300.5, -1.5, -200.0, 3e9, -3e9, 255.9, 1e30, 256.0, -0.9]))
        if k < 7:
            return f32bits(float(r.randint(0, 255)))
        return f32bits(r.randint(-40000, 40000) / 64.0)

    @staticmethod
    def img_ext(r: random.Random) -> int:
        return r.choice([0, -1, 13]) if r.random() < 0.04 else r.randint(1, 12)

    def img_tok(
        self,
        r: random.Random,
        fmts: tuple[int, ...],
        rows: int | None = None,
        cols: int | None = None,
    ) -> str:
        """An image (README.md, "Commands of part 8"): a format (now and then any of §56's), extents,
        frames (now and then 0 or -1), a buffer given short or long now and then, the extents in use
        changed by one now and then, two pixel sizes, bytes of the format's kind."""
        fmt = r.choice(IMG_FORMATS) if r.random() < 0.08 else r.choice(fmts)
        rows = self.img_ext(r) if rows is None else rows
        cols = self.img_ext(r) if cols is None else cols
        nf = r.choice([0, -1]) if r.random() < 0.05 else r.randint(1, 3)
        size = (rows * cols % 2**64) * IMG_SIZEPIX.get(fmt, 1) % 2**64
        n = size * (nf % 2**64) % 2**64
        bs = 0
        if r.random() < 0.05 and size:
            bs = r.choice([1, 4, 8, max(n - 4, 1), n + 8])
            n = bs
        if n > 1 << 20 or not size:
            n = 0
        sr, sc = (
            (rows + r.randint(-1, 1), cols + r.randint(-1, 1)) if r.random() < 0.1 else (-7, -7)
        )
        b = bytearray()
        while len(b) < n:
            if fmt == 3 and n % 4 == 0:
                b += self.img_float(r).to_bytes(4, "little")
            elif fmt == 2 and n % 4 == 0:
                v = (
                    r.choice([0xFFFFFFFF, 0x80000000, 0x01000001, 0xFFFFFF01])
                    if r.random() < 0.17
                    else r.randrange(300)
                )
                b += v.to_bytes(4, "little")
            else:
                b.append(r.randrange(256))
        xs_, ys_ = self.img_float(r), self.img_float(r)
        return f"{rows},{cols},{fmt},{nf},{bs},{sr},{sc},{xs_:08x},{ys_:08x},x{bytes(b[:n]).hex()}"

    @staticmethod
    def img_scale(r: random.Random, up: bool | None) -> str:
        k = r.randrange(20)
        if k == 0:
            v = r.choice([0x7FC00000, 0x7F800000, 0xFF800000, 0x80000000, 0])
        elif k == 1:
            v = f32bits(r.choice([-0.5, -2.0, 1.0, 1e-30, 1e30]))
        elif up is True:
            v = f32bits(r.choice([1.5, 2.0, 2.5, 3.0, 4.0, 1.25]))
        elif up is False:
            v = f32bits(r.choice([0.5, 0.25, 0.75, 0.3, 0.125, 0.6, 0.4999999]))
        else:
            v = f32bits(r.choice([0.5, 0.25, 0.75, 1.5, 2.0, 3.0, 1.0, 0.3, 0.125]))
        return f"{v:08x}"

    @staticmethod
    def gerr(r: random.Random) -> int:
        """``Gerror``'s value before the call (now and then a previous error's code)."""
        return r.choice([-4, 5, -2]) if r.random() < 0.2 else 0

    def iial(self) -> list[Batch]:
        """§57: ImageAlloc of extents from -1 to 13, every format, frames 0 to 3 and -1, given buffers,
        sizes that wrap, sizes that cannot be allocated; ImageFree of an image and of none."""
        r = self.rng("iial")
        L: list[str] = []
        big: list[str] = []
        for _ in range(200):
            k = r.randrange(12)
            if k == 0:
                rows, cols, fmt, nf = 1 << 20, 1 << 20, 6, 1 << 10
            elif k == 1:
                rows, cols, fmt, nf = -2, 2, r.choice(IMG_FORMATS), 1
            elif k == 2:
                rows, cols, fmt, nf = -1, -1, r.choice(IMG_FORMATS), r.choice([1, -1, 0])
            else:
                rows, cols, fmt, nf = (
                    self.img_ext(r),
                    self.img_ext(r),
                    r.choice(IMG_FORMATS),
                    r.randint(-1, 3),
                )
            bs = r.randint(1, 64) if r.random() < 0.17 else 0
            n = bs or rows * cols * IMG_SIZEPIX.get(fmt, 1) * nf % 2**64
            # an allocation beyond the probe's 1 GiB fails in FreeSurfer's runs and crashes the guard
            # allocator (its own size arithmetic): such lines run plainly only, so they stay compared
            (big if n > 1 << 30 else L).append(f"ial {self.gerr(r)} {rows} {cols} {fmt} {nf} {bs}")
        for _ in range(20):
            L.append(f"ifr {self.gerr(r)} {self.img_tok(r, (0, 3))}")
        L.append("ifr 0 N")
        return [Batch("iial", "iial", alarm1(L), both=BOTH8),
                Batch("iial", "iial-big", alarm1(big), both=BOTH8, guards=False)]  # fmt: skip

    def iimg(self) -> list[Batch]:
        """§58 to §61: ImageCopy, ImageClearArea, ImageCheckSize, ImageSetSize and ImageCopyFrames on
        images of up to 13 by 13 pixels and 3 frames, of every pair of the formats they take."""
        r = self.rng("iimg")
        L = []
        bf = (0, 3)
        for i in range(600):
            c = ("icp", "ica", "ick", "iss", "icf")[i % 5]
            g = self.gerr(r)
            if c == "icp":
                f3 = (3, 0, 2)
                d = "N" if r.random() < 0.33 else self.img_tok(r, f3)
                L.append(f"icp {g} {self.img_tok(r, f3)} {d}")
            elif c == "ica":
                area = [
                    r.randint(-2, 14) if r.random() < 0.25 else r.randint(0, 6) for _ in range(4)
                ]
                frame = r.randint(0, 3) if r.random() < 0.2 else -1
                L.append(f"ica {g} {self.img_tok(r, bf)} {' '.join(map(str, area))} "
                         f"{self.img_float(r):08x} {frame}")  # fmt: skip
            elif c == "ick":
                d = "N" if r.random() < 0.17 else self.img_tok(r, bf)
                ext = [0 if r.random() < 0.33 else r.randint(-2, 14) for _ in range(3)]
                L.append(f"ick {g} {self.img_tok(r, bf)} {d} {' '.join(map(str, ext))}")
            elif c == "iss":
                L.append(f"iss {g} {self.img_tok(r, bf)} {r.randint(-1, 13)} {r.randint(-1, 13)}")
            else:
                fm = (3, 0, 2, 6, 35)
                rows, cols = self.img_ext(r), self.img_ext(r)
                if r.random() < 0.12:
                    d = "N"
                elif r.random() < 0.5:
                    d = self.img_tok(r, fm, rows, cols)
                else:
                    d = self.img_tok(r, fm)
                L.append(f"icf {g} {self.img_tok(r, fm, rows, cols)} {d} {r.randint(0, 2)} "
                         f"{r.randint(0, 3)} {r.randint(0, 2)}")  # fmt: skip
        return [Batch("iimg", "iimg", alarm1(L), both=BOTH8)]

    def iscl(self) -> list[Batch]:
        """§62: ImageRescale, ImageScaleDown and ImageScaleUp of byte, float and integer images by
        scales below, at and above 1, NaN, infinities, 0 and negative ones, into no output, outputs of
        the scaled extents and outputs of other extents."""
        r = self.rng("iscl")
        L = []
        bf = (0, 3)
        for i in range(600):
            c = ("irs", "isd", "isu")[i % 3]
            g = self.gerr(r)
            if c == "irs":
                d = self.img_tok(r, bf) if r.random() < 0.25 else "N"
                L.append(f"irs {g} {self.img_tok(r, bf)} {d} {self.img_scale(r, None)}")
                continue
            up = c == "isu"
            fm = (3, 0, 2)
            rows, cols = self.img_ext(r), self.img_ext(r)
            k = 3 if up else 1
            d = (
                self.img_tok(r, fm)
                if r.random() < 0.2
                else self.img_tok(r, fm, rows * k + 1, cols * k + 1)
            )
            L.append(f"{c} {g} {self.img_tok(r, fm, rows, cols)} {d} {self.img_scale(r, up)}")
        return [Batch("iscl", "iscl", alarm1(L), both=BOTH8)]

    def ired(self) -> list[Batch]:
        """§63: ImageReduce of float images into no output, outputs large enough and too small;
        ImageConvolve1d and ImageReduce1d along each axis with kernels of 1 to 7 taps."""
        r = self.rng("ired")
        L = []
        for i in range(400):
            c = ("ird", "ic1", "ir1")[i % 3]
            g = self.gerr(r)
            if c == "ird":
                d = "N" if r.random() < 0.33 else self.img_tok(r, (3,))
                L.append(f"ird {g} {self.img_tok(r, (3,))} {d}")
                continue
            rows, cols = self.img_ext(r), self.img_ext(r)
            if c == "ic1":
                d = self.img_tok(r, (3,), rows, cols)
            else:
                d = self.img_tok(r, (3,), rows // 2 + r.randint(0, 1), cols // 2 + r.randint(0, 1))
            taps = []
            for _ in range(r.randint(1, 7)):
                v = (
                    r.choice([0.25, -1.0, 1e30, 0.0])
                    if r.random() < 0.125
                    else r.randint(-64, 64) / 64.0
                )
                taps.append(f"{f32bits(v):08x}")
            L.append(
                f"{c} {g} {self.img_tok(r, (3,), rows, cols)} {d} {r.choice([0, 1])} {','.join(taps)}"
            )
        return [Batch("ired", "ired", alarm1(L), both=BOTH8)]

    def irules8(self) -> list[Batch]:
        """Fixed cases of §57 to §63, each defect and message once: an allocation that fails with and
        without a previous error (FS-410), ImageFree of none, a copy into a too small output and into
        each unsupported format, an area of each byte value beyond the range (FS-406), each frame
        conversion of ImageCopyFrames (FS-407), a scale by 1 into a too small output (FS-409), a scale
        down of three frames by 0.5 and 0.25 (FS-408), scales whose extents leave the int range
        (FS-412), a byte scale down that reads beyond the input, the reductions of 1 by 1 images."""

        def im(
            rows: int,
            cols: int,
            fmt: int,
            nf: int = 1,
            data: bytes = b"",
            sr: int = -7,
            sc: int = -7,
        ) -> str:
            return f"{rows},{cols},{fmt},{nf},0,{sr},{sc},3f800000,3f800000,x{data.hex()}"

        fl = b"".join(f32bits(v).to_bytes(4, "little") for v in (1.0, 2.5, -3.0, 300.0, 0.5, 7.0, 255.5, -0.5,
                                                                    9.0, 1e10, 12.0, 0.0, 3.0, 4.0, 5.0, 6.0))  # fmt: skip
        by = bytes(range(10, 26))
        big = [
            "ial 0 1048576 1048576 6 1024 0",
            "ial -4 1048576 1048576 6 1024 0",
            "ial 5 1048576 1048576 6 1024 0",
            "ial 0 4 6 3 -1 0",
        ]
        L = [
            "ial 0 -1 -1 3 1 0",
            "ial 0 0 5 3 1 0",
            "ial 0 3 3 99 2 0",
            "ifr 0 N",
            f"icp 0 {im(4, 4, 3, 1, fl)} {im(2, 2, 3)}",
            f"icp 0 {im(4, 4, 3, 2, fl * 2)} {im(4, 4, 3, 1)}",
        ]
        for dst in (6, 3, 4, 7, 2, 0, 1, 35, 36, 50, 99):
            L.append(f"icp 0 {im(2, 2, 0, 1, by[:4])} {im(2, 2, dst)}")
        for v in (300.0, -129.0, 127.9, -128.0, 3e9, -3e9, float("nan"), 1e30, -0.0):
            L.append(f"ica 0 {im(2, 2, 0, 1, by[:4])} 0 0 -1 -1 {to_f32bits(v):08x} -1")
        L.append(f"ica 0 {im(2, 2, 2, 1)} 0 0 -1 -1 3f800000 -1")
        L.append(f"ica 0 {im(2, 2, 3, 2, fl[:32])} 1 0 5 5 40000000 1")
        for src, dst in ((0, 0), (0, 3), (0, 2), (2, 3), (2, 2), (2, 0), (3, 3), (6, 6), (35, 35), (3, 0), (6, 3),
                         (0, 6), (2, 6), (35, 3), (1, 1)):  # fmt: skip
            data = bytes(range(1, 1 + 4 * IMG_SIZEPIX.get(src, 1) * 3))
            for start, n, d in ((0, 2, 1), (1, 2, 0), (0, 1, 2), (2, 1, 0)):
                L.append(f"icf 0 {im(2, 2, src, 3, data)} {im(2, 2, dst, 3)} {start} {n} {d}")
        L.append(f"icf 0 {im(2, 2, 3, 3, fl[:48])} {im(2, 2, 3, 1)} 0 3 0")
        for s in (1.0, 2.0, 0.5):
            L.append(f"irs 0 {im(4, 4, 3, 1, fl)} {im(2, 2, 3)} {f32bits(s):08x}")
            L.append(f"irs 0 {im(4, 4, 0, 1, by)} N {f32bits(s):08x}")
        for s in (0.5, 0.25, 0.125, 0.75):
            L.append(f"isd 0 {im(4, 4, 3, 3, fl * 3)} {im(4, 4, 3, 3)} {f32bits(s):08x}")
        for s in (3e9, -3e9, float("nan"), 1e30):
            for c in ("isu", "isd"):
                L.append(f"{c} 0 {im(4, 4, 3, 1, fl)} {im(4, 4, 3)} {to_f32bits(s):08x}")
            L.append(f"irs 0 {im(4, 4, 3, 1, fl)} N {to_f32bits(s):08x}")
        L.append(f"isd 0 {im(4, 4, 0, 1, by, 4, 4)} {im(9, 9, 0)} {f32bits(0.45):08x}")
        L.append(f"isd 0 {im(3, 3, 0, 1, by[:9])} {im(3, 3, 0)} {f32bits(0.6):08x}")
        L.append(f"isu 0 {im(2, 2, 3, 1, fl[:16])} {im(6, 6, 0)} {f32bits(3.0):08x}")
        L.append(f"isu 0 {im(2, 2, 2, 1, by[:16])} {im(6, 6, 3)} {f32bits(2.0):08x}")
        L.append(f"isu 0 {im(2, 2, 6, 1)} {im(6, 6, 6)} {f32bits(2.0):08x}")
        L.append(f"isd 0 {im(4, 4, 6, 1)} {im(2, 2, 6)} {f32bits(0.5):08x}")
        for rc in ((1, 1), (2, 1), (1, 2), (3, 3)):
            L.append(f"ird 0 {im(rc[0], rc[1], 3, 1, fl[: 4 * rc[0] * rc[1]])} N")
        L.append(f"ird 0 {im(4, 4, 3, 1, fl)} {im(1, 1, 3)}")
        L.append(f"ird 0 {im(4, 4, 3, 1, fl)} {im(3, 3, 3)}")
        L.append(f"ic1 0 {im(2, 2, 3, 1, fl[:16])} {im(2, 2, 3)} 0 3e800000,3f000000,3e800000")
        L.append(f"ir1 0 {im(4, 4, 3, 1, fl)} {im(2, 2, 3)} 1 3e800000,3f000000,3e800000")
        return [Batch("irules8", "irules8", alarm1(L), both=BOTH8),
                Batch("irules8", "irules8-big", alarm1(big), both=BOTH8, guards=False)]  # fmt: skip

    # -- part 9 (§65 to §73): text colour tables and lookups
    NAMES9: ClassVar[list[bytes]] = [
        b"Unknown", b"Left-Cerebral-White-Matter", b"Left-Cerebral-Cortex", b"Right-Hippocampus", b"wm",
        b"WM", b"cortex", b"CSF", b"ctx-lh-bankssts", b"a", b"A", b"x#y", b"\xc3\xa9t\xc3\xa9", b"\xff\xfe",
        b"name with spaces", b"tab\there", b"v\x0bt\x0cf\rr", b"Left_Accumbens_area", b"left_accumbens_AREA",
    ]  # fmt: skip

    @classmethod
    def name9(cls, r: random.Random, maxlen: int = 60) -> bytes:
        k = r.random()
        if k < 0.5:
            return r.choice(cls.NAMES9)
        if k < 0.6:
            return bytes(r.choice(b"abcXYZ-_09") for _ in range(r.randint(28, 34)))
        if k < 0.65:
            return b""
        return bytes(r.choice(b"abcdefABCDEF-_.0123456789") for _ in range(r.randint(1, maxlen)))

    @staticmethod
    def ent9(i: int, nm: bytes, ri: int, gi: int, bi: int, ai: int, tt: int = -1, cnt: int = 0,
             fl: tuple[int, int, int, int] | None = None) -> str:  # fmt: skip
        """An entry of a table given (README.md, "Commands of part 9"): the float colours, unless
        given, as a table read from a file has them (the component over 255, in double, as a float)."""
        if fl is None:
            fl = tuple(to_f32bits(v / 255.0) for v in (ri, gi, bi, ai))
        return (
            f"{i}/{xs(nm)}/{ri}/{gi}/{bi}/{ai}/" + "/".join(f"{b:08x}" for b in fl) + f"/{tt}/{cnt}"
        )

    @staticmethod
    def kt(
        n: int, ents: list[str], v: int = 2, idbase: int = 0, fn: bytes = b"t", sc: bytes = b""
    ) -> str:
        return f"k{v},{n},{idbase},{xs(fn)},{xs(sc)}" + "".join("," + e for e in ents)

    def table9(
        self, r: random.Random, full: float = 0.5, n: int | None = None
    ) -> tuple[str, int, list]:
        """A table given: 0 to 12 places (some empty unless ``full`` draws a full one), names of
        every kind (repeats and case variants), colours 0 to 255 (now and then beyond), repeated
        colours, tissue types and counts."""
        n = r.randint(0, 12) if n is None else n
        whole = r.random() < full
        cols = [(r.randint(0, 255), r.randint(0, 255), r.randint(0, 255)) for _ in range(3)]
        ents, kept = [], []
        for i in range(n):
            if not whole and r.random() < 0.3:
                continue
            c = r.choice(cols) if r.random() < 0.3 else tuple(
                r.choice([0, 255, r.randint(0, 255), r.randint(0, 255), -1, 256, 300]) if r.random() < 0.1
                else r.randint(0, 255) for _ in range(3))  # fmt: skip
            a = r.choice([255, 255, 0, 100, r.randint(0, 255), 256, -5])
            nm = self.name9(r)
            ents.append(
                self.ent9(i, nm, *c, a, r.choice([-1, 0, 1, 2, 3, 4, 7]), r.choice([0, 0, 5, -3]))
            )
            kept.append((i, nm, c))
        idbase = r.choice([0, 0, 0, 1000, -2, 2**31 - 5])
        fn = r.choice([b"t", b"", b"tables/lut.txt", b"x" * 40])
        return (
            self.kt(
                n, ents, r.choice([2, 2, 1, 0]), idbase, fn, r.choice([b"", b"default-jan-2014"])
            ),
            n,
            kept,
        )

    def text9(self, r: random.Random) -> bytes:
        """A text colour table: entry lines (every separator, signs, numbers beyond int, stray
        characters, a seventh column or not, duplicates, names with #, case variants, bytes beyond
        ASCII), comments, blank lines, CR LF, long lines, NUL bytes, #ctTType lines whole and broken,
        lines of vertical tabs and form feeds."""
        out = []
        top = r.choice([5, 12, 40, 300, 2000])
        for _ in range(r.randint(0, 14)):
            k = r.random()
            sep = r.choice([b" ", b"\t", b"  ", b" \t ", b"\t\t"])
            if k < 0.6:
                sv = (str(r.randint(0, top)) if r.random() < 0.95 else r.choice(
                    ["-1", "-3", "+4", "007", "2147483648", "3000000000", "12x", "1.5", "0"])).encode()  # fmt: skip
                nm = self.name9(r, 40).replace(b" ", b"_").replace(b"\t", b"_") or b"n"
                cs = [
                    str(r.choice([r.randint(0, 255)] * 5 + [-1, 256, 999, 2**31])).encode()
                    for _ in range(4)
                ]
                fields = [sv, nm, *cs]
                if r.random() < 0.3:
                    fields.append(str(r.choice([0, 1, 2, 3, 4, -1, 99])).encode())
                if r.random() < 0.08:
                    fields = fields[: r.randint(1, 5)]
                line = sep.join(fields)
                if r.random() < 0.08:
                    line += b" # a comment"
            elif k < 0.72:
                line = r.choice(
                    [b"# comment", b"   # indented", b"#", b"##", b"#ctTTypes 1 a 1 2 3 0"]
                )
            elif k < 0.8:
                line = b""
            elif k < 0.95:
                sv = str(r.choice([0, 1, 2, 3, r.randint(0, 9), -1])).encode()
                fields = [b"#ctTType", sv, self.name9(r, 12).replace(b" ", b"_") or b"t",
                          *[str(r.randint(0, 255)).encode() for _ in range(4)]]  # fmt: skip
                if r.random() < 0.05:
                    fields = fields[: r.randint(2, 6)]
                line = sep.join(fields)
            elif k < 0.96:
                line = r.choice([b" \x0b ", b"\x0c", b"\t\r", b"x\x00y", b"1 a 1 2 3 0\x00tail"])
            else:
                line = (
                    b"%d " % r.randint(0, top)
                    + b"n" * r.choice([1000, 1030, 1100, 2100])
                    + b" 1 2 3 0"
                )
            out.append(line)
        eol = b"\r\n" if r.random() < 0.15 else b"\n"
        text = eol.join(out)
        if out and r.random() < 0.85:
            text += eol
        return text

    def icra(self) -> list[Batch]:
        """§66 and §67: text tables read with and without the duplicate-name check (and by
        CTABreadASCII), their tissue-type lines read alone."""
        r = self.rng("icra")
        L = []
        for _ in range(450):
            t = xs(self.text9(r))
            k = r.random()
            if k < 0.75:
                L.append(f"cra {self.gerr(r)} {t} {r.choice(['0', '1', 'a'])}")
            else:
                L.append(f"crt {self.gerr(r)} {t}")
        for f in ("@missing", "@d", "@nr", "@ln", "@f", "@bad", "@ro/x"):
            L.append(f"cra 0 {f} 1")
            L.append(f"crt 0 {f}")
        return [Batch("icra", "icra", alarm3(L), both=BOTH9)]

    def ictq(self) -> list[Batch]:
        """§70: every lookup on tables with empty places, indices inside and outside, components
        inside and outside 0 to 255, names of every case and length, annotations of every kind."""
        r = self.rng("ictq")
        L = []
        for _ in range(300):
            t, n, kept = self.table9(r)
            ops = []
            for _ in range(r.randint(1, 10)):
                i = r.choice([r.randint(-2, n + 2), r.randint(0, max(n - 1, 0)), -1, n, 2**31 - 1])
                nm = r.choice([e[1] for e in kept] or [b"a"]) if r.random() < 0.6 else self.name9(r)
                if r.random() < 0.3:
                    nm = nm.swapcase()
                c = r.choice([e[2] for e in kept] or [(1, 2, 3)]) if r.random() < 0.6 else tuple(
                    r.choice([0, 255, -1, 256, r.randint(0, 255)]) for _ in range(3))  # fmt: skip
                a = (
                    c[0] + c[1] * 256 + c[2] * 65536
                    if r.random() < 0.7
                    else r.choice([-1, 0, 2**24, 2**31 - 1])
                )
                op = r.choice(["nv", "nt", "iv", "he", "rgb", "cn", "ra", "ni", "na", "ai", "fa", "fi", "fr",
                               "fn", "fd"])  # fmt: skip
                if op in ("iv", "he", "rgb", "ai"):
                    ops.append(f"{op}:{i}")
                elif op == "cn":
                    ops.append(f"cn:{i}:{r.choice([0, 1, 3, 10, 30, 64])}")
                elif op in ("ra", "fr"):
                    ops.append(f"{op}:{c[0]}:{c[1]}:{c[2]}")
                elif op in ("ni", "na", "fn"):
                    ops.append(f"{op}:{xs(nm)}")
                elif op in ("fa", "fi"):
                    ops.append(f"{op}:{a}")
                else:
                    ops.append(op)
            L.append(f"cq {self.gerr(r)} {t} " + " ".join(ops))
        return [Batch("ictq", "ictq", alarm3(L), both=BOTH9)]

    def ictw(self) -> list[Batch]:
        """§71: tables written to a file (and to places that do not open) and printed, with and
        without DIAG_INFO, names with white-space bytes and longer than 30 bytes, idbase."""
        r = self.rng("ictw")
        L = []
        for _ in range(300):
            t, _n, _kept = self.table9(r)
            pre = "+gdiag=10000 " if r.random() < 0.2 else ""
            if r.random() < 0.6:
                w = r.choice(["-"] * 6 + ["@d", "@nr", "@missing/x", "@ro/y", "@d/"])
                L.append(f"{pre}cpw {self.gerr(r)} {t} {w}")
            else:
                L.append(f"{pre}cps {self.gerr(r)} {t}")
        return [Batch("ictw", "ictw", alarm3(L), both=BOTH9)]

    def ictr(self) -> list[Batch]:
        """§69, §72 and §73: tables of random colours (allocated, made unique, redrawn), repeats
        counted, tissue-type schemas of given tables holding the schemas' structure numbers, merges."""
        r = self.rng("ictr")
        L = []
        lists = [0, 3, 42, 8, 47, 17, 53, 18, 54, 13, 52, 10, 49, 51, 12, 50, 11, 26, 58, 28, 60, 16, 126, 174,
                 29, 61, 80, 172, 179, 267, 819, 820, 843, 844, 865, 866, 869, 870, 2, 41, 7, 46, 690, 691, 77,
                 78, 79, 85, 930, 192, 251, 252, 253, 254, 255, 34, 66, 821, 822, 853, 14, 15, 24, 257, 4, 43,
                 5, 44, 31, 63, 72, 30, 62, 914, 75, 76, 258, 165, 259, 118, 124, 127, 129, 135, 143, 145, 167,
                 262, 263, 264, 902, 907, 908, 909, 911, 915, 916, 1000, 1035, 2000, 2035, 3000, 3035, 4000,
                 4035, 3201, 3207, 4201, 4207, 1100, 1181, 2100, 2181, 3100, 3181, 4100, 4181, 5001, 5002,
                 11100, 11300, 12100, 12300, 1, 6, 9, 999, 5000, 11099, 12301]  # fmt: skip
        for _ in range(300):
            k = r.random()
            # never 0: a seed of 0 leaves the generator unseeded, so its draws come from the clock
            seed = r.choice(["1", "7", "13", "20261220", "-5", "2"])
            if k < 0.2:
                L.append(
                    f"cal {self.gerr(r)} {seed} {r.choice([1, 2, 5, 6, 30, 255, r.randint(0, 300)])}"
                )
            elif k < 0.4:
                t, _n, _ = self.table9(r, full=0.9, n=r.randint(1, 12))
                L.append(f"cun {self.gerr(r)} {seed} {t} {r.choice([100, 1, 5, 0, -1, 3])}")
            elif k < 0.5:
                t, _n, _ = self.table9(r, full=0.9, n=r.randint(1, 12))
                L.append(f"crn {self.gerr(r)} {seed} {t}")
            elif k < 0.65:
                t, _n, _ = self.table9(r, full=0.9, n=r.randint(1, 12))
                L.append(f"ccr {self.gerr(r)} {t} {r.choice([0, 1])}")
            elif k < 0.85:
                ids = sorted(set(r.sample(lists, r.randint(1, 25))))
                n = ids[-1] + 1
                ents = [self.ent9(i, self.name9(r), r.randint(0, 255), r.randint(0, 255), r.randint(0, 255), 255,
                                  r.choice([-1, 9]), 0) for i in ids]  # fmt: skip
                sc = r.choice([b"default-jan-2014", b"default-jan-2014+head", b"default-apr-2019+head", b"bad",
                               b"default-jan-2014 "])  # fmt: skip
                L.append(f"cts {self.gerr(r)} {seed} {self.kt(n, ents)} {xs(sc)} null 0 null")
            else:
                t, n, _ = self.table9(r, full=0.7)
                m, _mn, _ = self.table9(r, full=0.7, n=r.randint(0, max(n, 1)))
                L.append(f"cme {self.gerr(r)} {t} {m}")
        return [Batch("ictr", "ictr", alarm3(L), both=BOTH9)]

    def irules9(self) -> list[Batch]:
        """Fixed cases of §65 to §73, each defect and message once: the default table's environment
        (FREESURFER_HOME unset, set without the file, with the file; SUBJECTS_DIR; the b-vector
        space), FS-413's structure numbers outside the table, FS-414's broken tissue-type lines,
        FS-416, FS-417's empty places, FS-418's larger merge, FS-419, FS-420's sizes, FS-11's long
        name, the schemas on the default table, CTABunique's tries, a seed not set and FREESURFER_SEED."""
        lut = (b"#$Id: a colour table\n0   Unknown  0 0 0 0\n2  Left-Cerebral-White-Matter 245 245 245 0\n"
               b"3  Left-Cerebral-Cortex 205 62 78 0\n4 Left-Lateral-Ventricle 120 18 134 0\n"
               b"41 Right-Cerebral-White-Matter 0 225 0 0\n42 Right-Cerebral-Cortex 205 62 78 0\n"
               b"1000 ctx-lh-unknown 25 5 25 0\n3201 wm-lh-frontal-lobe 235 35 95 0\n"
               b"258 Head-ExtraCerebral 150 150 200 0\n#ctTType 0 unknown 0 0 0 0\n"
               b"#ctTType 1 cortex 205 62 78 0\n#ctTType 3 wm 0 255 0 0\n")  # fmt: skip
        L = [
            f"ctd 0 {xs(lut)} 1 null",
            f"ctd 0 {xs(lut)} 0 null",
            "ctd 0 null 1 null",
            "ctd 0 - 1 null",
            f"ctd 0 {xs(lut)} 1 {xs('0')}",
            f"ctd 0 {xs(lut)} 1 {xs('1')}",
            f"ctd 0 {xs(lut)} 1 {xs('2')}",
            f"ctd 0 {xs(lut)} 1 {xs('x')}",
            f"ctd 0 {xs(b'0 Unknown 0 0 0 0')} 1 null",
            f"ctd -4 {xs(lut)} 1 null",
            # the schemas on the default table (no table given)
            f"cts 0 7 null {xs('default-jan-2014')} {xs(lut)} 1 null",
            f"cts 0 7 null {xs('default-jan-2014+head')} {xs(lut)} 1 null",
            f"cts 0 7 null {xs('default-apr-2019+head')} {xs(lut)} 1 null",
            f"cts 0 7 null {xs('default-jan-2014')} null 1 null",
            f"cts 0 7 null {xs('default-jan-2014')} - 1 null",
            f"cts 0 7 null {xs('other')} {xs(lut)} 1 null",
            # a seed not set, then FREESURFER_SEED
            "+env=FREESURFER_SEED=5 cal 0 n 4",
            "+env=FREESURFER_SEED=5 cal 0 7 4",
            # CTABunique's tries: one colour only, so never unique; 0 and 1 tries; a table of 1
            f"cun 0 7 {self.kt(3, [self.ent9(i, b'e', 1, 1, 1, 255) for i in range(3)])} 0",
            f"cun 0 7 {self.kt(3, [self.ent9(i, b'e', 1, 1, 1, 255) for i in range(3)])} 1",
            f"cun 0 7 {self.kt(1, [self.ent9(0, b'e', 1, 1, 1, 255)])} 100",
            f"ccr 0 {self.kt(4, [self.ent9(i, b'e', 9, 9, 9, 255) for i in range(4)])} 0",
            f"ccr 0 {self.kt(4, [self.ent9(i, b'e', 9, 9, 9, 255) for i in range(4)])} 1",
            # FS-417: empty places, a table without entry 0, CTABalloc(0)
            f"cun 0 7 {self.kt(3, [self.ent9(0, b'a', 1, 2, 3, 255), self.ent9(2, b'b', 4, 5, 6, 255)])} 100",
            f"cun 0 7 {self.kt(3, [self.ent9(1, b'a', 1, 2, 3, 255), self.ent9(2, b'b', 4, 5, 6, 255)])} 100",
            f"crn 0 7 {self.kt(3, [self.ent9(0, b'a', 1, 2, 3, 255)])}",
            f"ccr 0 {self.kt(3, [self.ent9(0, b'a', 1, 2, 3, 255)])} 0",
            "cal 0 7 0",
            "cal 0 7 -1",
            "cal 5 7 -1",
            # FS-418: a merge of more places; equal places replaced whole
            f"cme 0 {self.kt(2, [self.ent9(0, b'a', 1, 2, 3, 255)])} "
            f"{self.kt(4, [self.ent9(1, b'b', 4, 5, 6, 255, 3, 9), self.ent9(3, b'c', 7, 8, 9, 0)])}",
            f"cme 0 {self.kt(2, [self.ent9(0, b'a', 1, 2, 3, 255)])} {self.kt(2, [self.ent9(0, b'z', 9, 9, 9, 0, 2, 4)])}",
            # FS-11: a lookup name of 1,024 bytes and more
            f"cq 0 {self.kt(2, [self.ent9(0, b'a', 1, 2, 3, 255)])} ni:{xs(b'n' * 1100)}",
            f"cq 0 {self.kt(2, [self.ent9(0, b'a', 1, 2, 3, 255)])} ni:{xs(b'n' * 1023)} fn:{xs(b'a' * 1000)}",
            # a name kept whole when longer than 30 bytes, deblanked, idbase wrapping, alpha beyond 255
            f"cps 0 {self.kt(3, [self.ent9(0, b'a b' * 20, 1, 2, 3, 300), self.ent9(2, b' ' + bytes([9, 10]), 1, 2, 3, -5)], 2, 2**31 - 2)}",
            f"+gdiag=10000 cpw 0 {self.kt(1, [self.ent9(0, b'x', 1, 2, 3, 255)], 2, 0, b'w' * 1022)} -",
        ]
        texts = [
            # FS-413: a negative structure number; the largest number's line with # in its name
            b"0 a 1 2 3 0\n-2 b 1 2 3 0\n3 c 1 2 3 0\n",
            b"0 a 1 2 3 0\n5 b#c 1 2 3 0\n2 c 1 2 3 0\n",
            b"0 a 1 2 3 0\n70000 b 1 2 3 0\n",
            # FS-414: a line of vertical tabs and form feeds; #ctTType without a second item; broken lines
            # (each text with a structure above 0, so the table is read and its tissue-type lines reached)
            b"0 a 1 2 3 0\n1 b 4 5 6 0\n\x0b\x0c\r\n#ctTType 0 u 0 0 0 0\n",
            b"0 a 1 2 3 0\n1 b 4 5 6 0\n#ctTType\n",
            b"0 a 1 2 3 0\n1 b 4 5 6 0\n#ctTType 1 c 1 2 3 0\n#ctTType 2 x\n",
            b"0 a 1 2 3 0\n1 b 4 5 6 0\n#ctTType 0 c 1 2 3 0\n#ctTType -1 x 1 2 3 0\n",
            b"0 a 1 2 3 0\n1 b 4 5 6 0\n#ctTType 2 c 1 2 3 0\n#ctTType 5 x 1 2 3 0\n#ctTType 7 y 1\n",
            b"0 a 1 2 3 0\n1 b 4 5 6 0\n\t#ctTType 0 c 1 2 3 0\n #ctTType 1 d 4 5 6 7\n",
            # only structure 0; nothing; comments; a duplicate with the check on and off
            b"0 Unknown 0 0 0 0\n",
            b"",
            b"# only\n\n#\n",
            b"0 a 1 2 3 0\n1 b 1 2 3 0\n1 c 4 5 6 0\n2 a 1 2 3 0\n3 A 1 2 3 0\n",
            # a line of 1,023 bytes and more (each piece a line), a NUL byte
            b"0 a 1 2 3 0\n"
            + b"1 "
            + b"z" * 1021
            + b" 1 2 3 0\n2 c 1 2 3 0\n"
            + b"3 "
            + b"y" * 1015
            + b" 1 2 3 0\n",
            b"0 a 1 2 3 0\n1 b\x00c 1 2 3 0\n2 c 1 2 3 0\n",
        ]
        for t in texts:
            for k in ("0", "1", "a"):
                L.append(f"cra 0 {xs(t)} {k}")
            L.append(f"crt 0 {xs(t)}")
        big = [
            # FS-420: sizes above 2^24 and CTABalloc above 2^20 (2^20 itself is accepted, but FreeSurfer's own
            # answer there is the probe's address space: not a case, the clean room's item 335)
            f"@10 cra 0 {xs(b'0 a 1 2 3 0' + bytes([10]) + b'16777216 b 1 2 3 0' + bytes([10]))} 1",
            "@10 cal 0 7 1048577",
        ]
        return [Batch("irules9", "irules9", alarm3(L), both=BOTH9),
                Batch("irules9", "irules9-big", big, both=BOTH9, guards=False)]  # fmt: skip

    # -- part 10 (§75 to §81): the registration files' rest, labels, control points, annotation
    #    tables, point sets
    NUMS10: ClassVar[list[str]] = [
        "1",
        "0",
        "-1",
        "0.5",
        "2.5",
        "-0.25",
        "128",
        "3e1",
        "1e-3",
        "-7.125",
        "100.0001",
    ]
    ODD10: ClassVar[list[str]] = ["nan", "-nan", "inf", "-inf", "-0", "1e40", "1e-50", "0x1p3", "x", "1.5e", "+2", ".5",
                                  "1,5", "3000000000"]  # fmt: skip
    FB10: ClassVar[list[float]] = [0.0, -0.0, 1.0, -1.0, 0.5, 2.5, 1e-45, 3.4e38, 1e30, 123.456, -7.25, 1e-7,
                                   float("inf"), float("-inf"), float("nan")]  # fmt: skip

    def num10(self, r: random.Random, odd: float = 0.08) -> str:
        return r.choice(self.ODD10) if r.random() < odd else r.choice(self.NUMS10)

    def f10(self, r: random.Random) -> str:
        """A float's bits: a chosen value, now and then random bits."""
        if r.random() < 0.15:
            return f"{r.getrandbits(32):08x}"
        return f"{to_f32bits(r.choice(self.FB10)):08x}"

    def d10(self, r: random.Random) -> str:
        """A double's bits: a chosen value (some with digits beyond float), now and then random bits."""
        k = r.random()
        if k < 0.1:
            return f"{r.getrandbits(64):016x}"
        if k < 0.4:
            return f"{f64bits(round(r.uniform(-300, 300), r.choice([0, 1, 3, 6, 9]))):016x}"
        return f"{f64bits(r.choice([*self.FB10, 1 / 3, 1e300, -1e-300, 5e-324, 0.1])):016x}"

    def mat10(self, r: random.Random) -> str:
        """A 4 x 4 float matrix (now and then 3 x 4 or 5 x 4: the functions read the first three rows'
        four numbers, which a smaller matrix does not hold)."""
        k = r.random()
        rows, cols = (4, 4) if k > 0.1 else r.choice([(3, 4), (5, 4)])
        if r.random() < 0.5:
            vals = [to_f32bits(v) for v in (1, 0, 0, r.uniform(-9, 9), 0, 1, 0, r.uniform(-9, 9), 0, 0, 1,
                                            r.uniform(-9, 9), 0, 0, 0, 1)]  # fmt: skip
            vals = (vals + [0] * 20)[: rows * cols]
        else:
            vals = [int(self.f10(r), 16) for _ in range(rows * cols)]
        return mtok(rows, cols, vals)

    def subj10(self, r: random.Random) -> str:
        return r.choice(
            [
                "null",
                xs(b""),
                xs(b"bert"),
                xs(b"my subj"),
                xs(b"s" * 300),
                xs(b"a\tb"),
                xs(b"fsaverage"),
            ]
        )

    def wname10(self, r: random.Random, base: str, missing: bool = True) -> tuple[str, list[str]]:
        """A file name to write: in w (folders made or not), or a place that does not open."""
        k = r.random()
        if k < 0.75 or not missing:
            return xs(f"w/{base}".encode()), ["-"]
        return xs(r.choice(["w/missing/" + base, "ro/" + base, "w", "d", "nr", ""]).encode()), ["-"]

    def mni_text(self, r: random.Random) -> bytes:
        """An .xfm file as §75's reader takes it: the first line, file information, a linear transform's
        last three lines; comments, blank lines, indentation, CR LF, short or unreadable numbers."""
        first = r.choice([b"MNI Transform File", b"MNI Transform File", b"MNI Transform File ", b"  MNI Transform File",
                          b"MNI Transform Fil", b"mni transform file", b"MNI Transform File # x", b"",
                          b"MNI Transform FileXYZ"])  # fmt: skip
        lines = [first]
        if r.random() < 0.3:
            lines.append(r.choice([b"% a comment", b"# note", b"", b"   "]))
        if r.random() < 0.8:
            lines.append(
                r.choice(
                    [
                        b"%Thu Oct 10 info",
                        b"% fileinfo text",
                        b"info # cut",
                        b"x" * r.randint(1, 1200),
                    ]
                )
            )
        lines += [b"", b"Transform_Type = Linear;", b"Linear_Transform ="]
        nrows = r.choice([3, 3, 3, 3, 2, 4, 1])
        for i in range(nrows):
            vals = [self.num10(r, 0.06) for _ in range(4)]
            if r.random() < 0.1:
                vals = vals[: r.randint(1, 3)]
            row = " ".join(vals)
            if i == nrows - 1:
                row += r.choice([";", ";", " ;", ""])
            if r.random() < 0.1:
                row = "  " + row
            lines.append(row.encode())
        if r.random() < 0.1:
            lines += [b""] * r.randint(1, 3)
        if r.random() < 0.05:
            lines.append(b"1 2 3 4 5 6 7 8 9 10 11 12")
        sep = b"\r\n" if r.random() < 0.1 else b"\n"
        t = sep.join(lines)
        if r.random() < 0.85:
            t += sep
        if r.random() < 0.05:
            t = t[: r.randrange(len(t) + 1)]
        return t

    def ireg10(self) -> list[Batch]:
        """§75: register.dat files printed and written, .xfm files read and written (MINC's form), register.dat
        files read as matrices."""
        r = self.rng("ireg10")
        L = []
        for _ in range(300):
            k = r.random()
            ip, bp, it = (self.f10(r) for _ in range(3))
            meth = r.choice([0, 1, 2, 2, 3, -1, 7])
            if k < 0.25:
                L.append(f"rpr {self.subj10(r)} {ip} {bp} {it} {self.mat10(r)} {meth}")
            elif k < 0.4:
                nm, _ = self.wname10(r, r.choice(["register.dat", "r.txt"]))
                L.append(f"rwr {nm} {self.subj10(r)} {ip} {bp} {it} {self.mat10(r)} {meth} -")
            elif k < 0.75:
                nm = r.choice(["w/t.xfm", "w/t.xfm", "w/t.XFM", "w/t"])
                if r.random() < 0.08:
                    L.append(
                        f"rrx {xs(r.choice(['w/missing.xfm', 'w', 'nr', 'd']).encode())} {r.choice([0, 1])} -"
                    )
                    continue
                F = self._sized(self.fent("F", nm, 0, {0: self.mni_text(r)}))
                L.append(f"rrx {xs(nm.encode())} {r.choice([0, 1, 1])} {F}")
            elif k < 0.85:
                nm, _ = self.wname10(r, "o.xfm")
                info = r.choice(["null", xs(b"info"), xs(b""), xs(b"a b\tc"), xs(b"%" * 3)])
                L.append(f"rwx {nm} {self.mat10(r)} {info} -")
            else:
                nm = r.choice(["w/register.dat", "w/register.dat", "w/missing.dat"])
                F = (
                    "-"
                    if nm == "w/missing.dat"
                    else self._sized(self.fent("F", nm, 0, {0: self.reg_text(r)}))
                )
                L.append(f"rrm {xs(nm.encode())} {F}")
        return [Batch("ireg10", "ireg10", alarm3(L), both=BOTH10)]

    def label_text(self, r: random.Random) -> bytes:
        """A label file (§77): a first line of every form, a count right, too large, too small, 0,
        negative or not a number, point lines with tabs, comments, extra or missing fields, numbers of
        every kind, CR LF, a last line without its newline."""
        k = r.random()
        if k < 0.5:
            sp = r.choice(
                [
                    "TkReg",
                    "scanner",
                    "voxel",
                    "TkReg voxel",
                    "scanner_ras",
                    "",
                    "x" * r.randint(90, 99),
                ]
            )
            first = f"#!ascii label lab , from subject bert vox2ras={sp}"
        elif k < 0.7:
            first = "#!ascii label  , from subject  vox2ras=TkReg"
        elif k < 0.8:
            first = r.choice(["# label from scanner coordinates", "#!ascii label", "", "#"])
        else:
            first = r.choice(
                [
                    "#!ascii label vox2ras=",
                    "#!ascii vox2ras=scanner",
                    "#!ascii label x vox2ras=voxel  ",
                ]
            )
        npts = r.choice([0, 1, 2, 3, 5, 8, 12])
        pts = []
        for _ in range(npts):
            vals = [str(r.choice([0, 1, 5, 17, -1, 123456, 2**31 + 5]))] + [
                self.num10(r) for _ in range(4)
            ]
            if r.random() < 0.08:
                vals = vals[: r.randint(0, 4)]
            if r.random() < 0.05:
                vals.append("9")
            sep = r.choice(["  ", " ", "\t", "  "])
            line = sep.join(vals)
            if r.random() < 0.05:
                line = "  " + line
            if r.random() < 0.05:
                line += " # c"
            pts.append(line)
            if r.random() < 0.04:
                pts.append(r.choice(["# comment", "", "   "]))
        cnt = r.random()
        if cnt < 0.65:
            count = str(npts)
        elif cnt < 0.8:
            count = str(npts + r.choice([1, 2, 5]))
        elif cnt < 0.9:
            count = str(max(0, npts - r.choice([1, 2])))
        else:
            count = r.choice(["0", "-1", "x", "", "3 extra", "  4", "2147483647"])
        lines = [first, count, *pts]
        sep = b"\r\n" if r.random() < 0.06 else b"\n"
        t = sep.join(x.encode() for x in lines)
        if r.random() < 0.85:
            t += sep
        return t

    def ilab(self) -> list[Batch]:
        """§77: labels read by name (with and without a subject, SUBJECTS_DIR set, unset or wrong; names
        with and without .label in any case, folders, missing files), the subject's talairach.xfm whole,
        broken or absent."""
        r = self.rng("ilab")
        L = []
        for _ in range(400):
            text = self.label_text(r)
            subj = r.random() < 0.3
            files = []
            if subj:
                s = r.choice(["bert", "bert", "s1"])
                stem = r.choice(["lh.a", "lh.a", "x", "lh.a.label"])
                fname = f"w/subjects/{s}/label/{stem.split('.label')[0]}.label"
                files += [self.fent("D", "w/subjects"), self.fent("D", f"w/subjects/{s}"),
                          self.fent("D", f"w/subjects/{s}/label")]  # fmt: skip
                if r.random() < 0.9:
                    files.append(self._sized(self.fent("F", fname, 0, {0: text})))
                if r.random() < 0.5:
                    files += [
                        self.fent("D", f"w/subjects/{s}/mri"),
                        self.fent("D", f"w/subjects/{s}/mri/transforms"),
                    ]
                    x = self.mni_text(r) if r.random() < 0.3 else (
                        b"MNI Transform File\nTransform_Type = Linear;\nLinear_Transform =\n"
                        + r.choice([b"1 0 0 1\n0 1 0 2\n0 0 1 3;\n", b"2 0 0 0\n0 2 0 0\n0 0 2 0;\n",
                                    b"0 0 0 0\n0 0 0 0\n0 0 0 0;\n"]))  # fmt: skip
                    files.append(
                        self._sized(
                            self.fent(
                                "F", f"w/subjects/{s}/mri/transforms/talairach.xfm", 0, {0: x}
                            )
                        )
                    )
                sd = r.choice(["fx" + b"w/subjects".hex(), "fx" + b"w/subjects".hex(), "null", xs(b"w/subjects"),
                               xs(b"w/nowhere")])  # fmt: skip
                L.append(f"lrd {xs(s.encode())} {xs(stem.encode())} {sd} {','.join(files)}")
            else:
                nm = r.choice(
                    ["w/a.label", "w/a.label", "w/a", "w/a.LABEL", "w/b.label.txt", "w/d/a.label"]
                )
                on_disk = nm if nm.lower().endswith(".label") or ".label" in nm else nm + ".label"
                if nm == "w/d/a.label":
                    files.append(self.fent("D", "w/d"))
                if r.random() < 0.08:
                    files.append(self.fent("D", on_disk))
                elif r.random() < 0.95:
                    files.append(self._sized(self.fent("F", on_disk, 0, {0: text})))
                sd = r.choice(["null", "fx" + b"w".hex()])
                L.append(
                    f"lrd {r.choice(['null', 'null', xs(b'')])} {xs(nm.encode())} {sd} {','.join(files) or '-'}"
                )
        return [Batch("ilab", "ilab", alarm3(L), both=BOTH10)]

    def lab10(
        self,
        r: random.Random,
        maxp: int | None = None,
        npts: int | None = None,
        sj: bytes | None = None,
    ) -> str:
        """A label given (README.md, "Commands of part 10"): up to 90 places, deleted flags, vertices -1 to 6,
        coordinates that differ by FLT_EPSILON or half of it, NaN, infinities, -0."""
        maxp = r.choice([0, 1, 2, 3, 5, 8, 12, 30, 90]) if maxp is None else maxp
        npts = r.randint(0, maxp) if npts is None else npts
        base = [r.choice([0.0, 1.0, 2.5, -3.0]) for _ in range(3)]
        places = []
        for _ in range(maxp):
            vno = r.choice([-1, -1, 0, 1, 2, 3, 4, 5, 6])
            if r.random() < 0.4:
                xyz = [
                    to_f32bits(b + r.choice([0, 0, 2**-23, 2**-24, -(2**-23), 1e-9, 0.5]))
                    for b in base
                ]
            else:
                xyz = [int(self.f10(r), 16) for _ in range(3)]
            places.append(
                f"{vno}/{xyz[0]:08x}/{xyz[1]:08x}/{xyz[2]:08x}/{r.choice([0, 0, 3, -2])}/{r.choice([0, 1])}/"
                f"{r.choice([0, 7])}/{r.choice([0, 0, 0, 1, 2])}/{self.f10(r)}"
            )
        vli = (
            "-"
            if r.random() < 0.8 or maxp == 0
            else "i" + ":".join(str(r.choice([-1, 0, 1, 5])) for _ in range(maxp))
        )
        nm = r.choice([b"lab", b"", b"lh.cortex", b"n" * 200, b"a b"])
        sj = r.choice([b"", b"bert", b"s 1"]) if sj is None else sj
        sp = r.choice([b"TkReg", b"scanner", b"", b"voxel", b"v" * 99])
        avg = f"{f64bits(r.choice([0.0, 1.5, -2.0])):016x}"
        return (f"L{maxp},{npts},{r.choice([0, 1, 2, 3])},{xs(nm)},{xs(sj)},{xs(sp)},{avg},{vli}"
                + "".join("," + p for p in places))  # fmt: skip

    def ilabw(self) -> list[Batch]:
        """§78: labels written to every name form, allocated, reallocated, copied, their duplicates
        marked, their vertices looked up."""
        r = self.rng("ilabw")
        L = []
        for _ in range(300):
            k = r.random()
            if k < 0.3:
                nm = r.choice(["w/o", "w/o.label", "w/o.LABEL", "w/o.Label", "w/o.txt", "o", "lh.x", "w/missing/o",
                               "ro/o", "w/o.label.label"])  # fmt: skip
                lab = self.lab10(
                    r, sj=b"bert" if nm in ("o", "lh.x") and r.random() < 0.5 else None
                )
                files = "-"
                sd = r.choice(["null", "fx" + b"w/subjects".hex()])
                if r.random() < 0.5:
                    files = ",".join([self.fent("D", "w/subjects"), self.fent("D", "w/subjects/bert"),
                                      self.fent("D", "w/subjects/bert/label")])  # fmt: skip
                L.append(f"lwr {lab} {xs(nm.encode())} {sd} {files}")
            elif k < 0.45:
                n = r.choice([0, 1, 3, 10, 90, -1])
                subj = r.choice(["null", xs(b""), xs(b"bert")])
                L.append(f"lal {n} {subj} {r.choice(['null', xs(b'nm'), xs(b'n' * 1100)])} "
                         f"{r.choice(['null', 'fx' + b'w'.hex()])}")  # fmt: skip
            elif k < 0.55:
                lab = "null" if r.random() < 0.1 else self.lab10(r)
                L.append(f"lre {lab} {r.choice([0, 1, 2, 5, 12, 40, 95])}")
            elif k < 0.7:
                src = self.lab10(r)
                dst = (
                    "null"
                    if r.random() < 0.4
                    else self.lab10(r, maxp=r.choice([30, 90]), npts=r.randint(0, 5))
                )
                L.append(f"lcp {src} {dst} {r.choice(['null', 'fx' + b'w'.hex()])}")
            elif k < 0.85:
                pre = "+gdiag=40 " if r.random() < 0.2 else ""
                L.append(f"{pre}ldu {self.lab10(r)}")
            else:
                L.append(
                    f"lhv {self.lab10(r)} "
                    + " ".join(str(r.choice([-1, 0, 1, 3, 6, 7])) for _ in range(r.randint(1, 5)))
                )
        return [Batch("ilabw", "ilabw", alarm3(L), both=BOTH10)]

    def ctl_text(self, r: random.Random) -> bytes:
        """A control-point file (§79): points, info, numpoints, useRealRAS lines of every form, long lines."""
        lines = []
        for _ in range(r.randint(0, 8)):
            k = r.random()
            if k < 0.7:
                vals = [self.num10(r) for _ in range(r.choice([3, 3, 3, 2, 4]))]
                lines.append(r.choice([" ", "  ", "\t"]).join(vals))
            elif k < 0.8:
                lines.append(r.choice(["info", "numpoints 3", "# c", "", "  "]))
            else:
                lines.append(r.choice(["useRealRAS 1", "useRealRAS 0", "useRealRAS 2", "useRealRAS", "useRealRAS x",
                                       "useRealRAS -1", "  useRealRAS 1", "UseRealRAS 1", "useRealRAS 1 2"]))  # fmt: skip
        if r.random() < 0.05:
            lines.append("1 2 " + "3" * r.randint(190, 260))
        sep = b"\r\n" if r.random() < 0.06 else b"\n"
        t = sep.join(x.encode() for x in lines)
        if lines and r.random() < 0.85:
            t += sep
        return t

    def pts10(self, r: random.Random, n: int) -> str:
        if n == 0:
            return "-"
        return "p" + ";".join("/".join(self.d10(r) for _ in range(3)) for _ in range(n))

    def ictl(self) -> list[Batch]:
        """§79: control-point files read (and .label files of any case), written with every useRealRAS,
        points filled into small volumes of four types and several geometries."""
        r = self.rng("ictl")
        L = []
        for _ in range(300):
            k = r.random()
            if k < 0.45:
                pre = "+gdiag=40 " if r.random() < 0.2 else ""
                nm = r.choice(
                    [
                        "w/c.dat",
                        "w/c.dat",
                        "w/c.txt",
                        "w/c",
                        "w/c.label",
                        "w/c.LABEL",
                        "w/c.d.label",
                    ]
                )
                text = self.label_text(r) if nm.lower().endswith(".label") else self.ctl_text(r)
                if r.random() < 0.06:
                    L.append(
                        f"{pre}crd {xs(r.choice(['w/missing.dat', 'w', 'nr', 'd', 'w/m.label']).encode())} -"
                    )
                    continue
                F = self._sized(self.fent("F", nm, 0, {0: text}))
                L.append(f"{pre}crd {xs(nm.encode())} {F}")
            elif k < 0.7:
                pre = "+gdiag=40 " if r.random() < 0.2 else ""
                n = r.choice([0, 1, 2, 5])
                nm, _ = self.wname10(r, "o.dat")
                real = r.choice([0, 1, 1, 2, -1, 1000000])
                L.append(f"{pre}cwr {self.pts10(r, n)} {r.randint(0, n)} {real} {nm} -")
            else:
                w, h, d = (r.choice([1, 2, 3, 4, 6]) for _ in range(3))
                t = r.choice([0, 1, 3, 4])
                sizes = [f"{to_f32bits(r.choice([1, 1, 2, 0.5, 0, 1.5])):08x}" for _ in range(3)]
                if r.random() < 0.5:
                    dirs = [-1, 0, 0, 0, 0, -1, 0, 1, 0]
                elif r.random() < 0.5:
                    dirs = [1, 0, 0, 0, 1, 0, 0, 0, 1]
                else:
                    pr = r.sample(range(3), 3)
                    dirs = [0] * 9
                    for i in range(3):
                        dirs[3 * i + pr[i]] = r.choice([1, -1])
                dirs_t = " ".join(f"{to_f32bits(v):08x}" for v in dirs)
                c = " ".join(f"{to_f32bits(r.choice([0, 0, 1.5, -2, 10])):08x}" for _ in range(3))
                n = r.choice([0, 1, 2, 3, 5])
                pts = []
                for _ in range(n):
                    pts.append("/".join(f"{f64bits(v):016x}" for v in (
                        r.choice([r.uniform(-4, 4), float(r.randint(-3, 3)), float("nan")]) for _ in range(3))))  # fmt: skip
                pt = "-" if n == 0 else "p" + ";".join(pts)
                fill = r.choice([0, 0, 1, 7, 127, 255, 300, -5])
                L.append(f"cfp {w} {h} {d} {t} {r.randint(0, 255)} {' '.join(sizes)} {dirs_t} {c} {fill} {r.randint(0, n)} "
                         f"{r.choice([0, 1])} {pt}")  # fmt: skip
        return [Batch("ictl", "ictl", alarm3(L), both=BOTH10)]

    def atable_text(self, r: random.Random) -> bytes:
        """An annotation table file (§80): index, name, red, green, blue, a sixth column; short lines,
        comments, blank lines, long names."""
        lines = []
        for i in range(r.randint(0, 10)):
            k = r.random()
            if k < 0.75:
                nm = r.choice(["unknown", "ctx-lh-a", "Left-Cortex", "x", "n" * r.randint(1, 40)])
                vals = [str(r.choice([i, i, i + 1, 0, -1, 1000])), nm] + [str(r.choice([0, 20, 255, 256, -1, 2**24]))
                                                                         for _ in range(3)]  # fmt: skip
                if r.random() < 0.85:
                    vals.append(r.choice(["0", "255", "x"]))
                if r.random() < 0.08:
                    vals = vals[: r.randint(1, 4)]
                lines.append(r.choice([" ", "\t", "  "]).join(vals))
            else:
                lines.append(r.choice(["# comment", "", "   ", "#"]))
        sep = b"\r\n" if r.random() < 0.05 else b"\n"
        t = sep.join(x.encode() for x in lines)
        if lines and r.random() < 0.85:
            t += sep
        return t

    def iatb(self) -> list[Batch]:
        """§80 and §81: annotation tables read from FREESURFER_HOME (set, unset, without the file), from a
        table file name, set from colour tables; every lookup and both printers; point sets with every
        flag, name and number, each writer, get, set, add, clear."""
        r = self.rng("iatb")
        L = []
        for _ in range(300):
            if r.random() < 0.5:
                h = r.random()
                text = self.atable_text(r)
                home = ("hx" + text.hex() if h < 0.6 else "cx" + text.hex() if h < 0.75 else "-" if h < 0.9
                        else "null")  # fmt: skip
                tf = "null"
                if r.random() < 0.15:
                    tf = xs(
                        r.choice(
                            [
                                b"h/Simple_surface_labels2009.txt",
                                b"w/missing.txt",
                                b"Simple_surface_labels2009.txt",
                            ]
                        )
                    )
                ops = []
                for _ in range(r.randint(1, 8)):
                    k = r.random()
                    a = r.choice(
                        [
                            0,
                            1,
                            20,
                            255,
                            256,
                            65536 * 20 + 256 * 20 + 20,
                            0xFFFFFF,
                            -1,
                            r.randint(0, 2**24),
                        ]
                    )
                    i = r.choice([0, 1, 2, 3, 5, -1, 1000])
                    if k < 0.12:
                        ops.append("rd")
                    elif k < 0.18:
                        ops.append(
                            "rn:"
                            + xs(
                                r.choice(
                                    [b"Simple_surface_labels2009.txt", b"other.txt", b"h/x.txt"]
                                )
                            )
                        )
                    elif k < 0.33:
                        ops.append(f"ai:{a}")
                    elif k < 0.48:
                        ops.append(f"ia:{i}")
                    elif k < 0.6:
                        ops.append(f"in:{i}")
                    elif k < 0.72:
                        ops.append(f"an:{a}")
                    elif k < 0.8:
                        ops.append("pt")
                    elif k < 0.88:
                        ops.append("pc")
                    else:
                        t, _n, _kept = self.table9(r)
                        ops.append("sc:" + t)
                L.append(f"atr {home} {tf} {' '.join(ops)}")
            else:
                ops = []
                for _ in range(r.randint(1, 14)):
                    k = r.random()
                    n = r.choice([0, 1, 2, -1, 5])
                    nm = r.choice([b"", b"", b"Left-Hippocampus", b"a b", b'q"uote', b"x" * 30])
                    if k < 0.25:
                        ops.append("ad:" + ":".join(self.d10(r) for _ in range(4)))
                    elif k < 0.45:
                        ops.append(
                            "ap:"
                            + ":".join(self.d10(r) for _ in range(4))
                            + f":{r.choice([0, 1, 17, -3, 1000])}:{r.choice([0, 0, 3, -1])}:{xs(nm)}"
                        )
                    elif k < 0.5:
                        ops.append(f"st:{n}:" + ":".join(self.d10(r) for _ in range(4)))
                    elif k < 0.55:
                        ops.append(
                            f"sp:{n}:"
                            + ":".join(self.d10(r) for _ in range(4))
                            + f":{r.choice([0, 2])}:{r.choice([0, 4])}:{xs(nm)}"
                        )
                    elif k < 0.62:
                        ops.append(f"gt:{n}")
                    elif k < 0.65:
                        ops.append("np")
                    elif k < 0.67:
                        ops.append("cl")
                    elif k < 0.71:
                        ops.append(f"zc:{r.choice([0, 1])}")
                    elif k < 0.75:
                        ops.append(f"zi:{r.choice([0, 1])}")
                    elif k < 0.77:
                        ops.append("vs:" + xs(r.choice([b"tkreg", b"", b"scanner_ras"])))
                    elif k < 0.82:
                        ops.append(r.choice(["pr", "pc"]))
                    else:
                        w = r.choice(["sv", "sc", "wc", "wt"])
                        f = r.choice(["", "", "", xs(b"w/missing/o"), xs(b"d")])
                        ops.append(
                            f"{w}:{f}"
                            + (
                                f":{xs(r.choice([b'', b'reg.lta', b'a b.lta']))}"
                                if w == "wt"
                                else ""
                            )
                        )
                L.append("pss " + " ".join(ops))
        return [Batch("iatb", "iatb", alarm3(L), both=BOTH10)]

    def irules10(self) -> list[Batch]:
        """Fixed cases of §75 to §81, and the defects FS-422 to FS-431 (FreeSurfer's undefined cases
        allowed in both modes)."""
        L = []
        lab = self.fent
        good = b"#!ascii label lab , from subject bert vox2ras=TkReg\n2\n5  1.000  2.000  3.000 0.5\n7  0  0  0 0\n"
        # §75: methods, subjects, a file that does not open, the fileinfo at the end of a short file
        m4 = mtok(4, 4, [to_f32bits(v) for v in (1, 0, 0, 1, 0, 1, 0, 2, 0, 0, 1, 3, 0, 0, 0, 1)])
        for meth in (0, 1, 2, 3, -1):
            L.append(f"rpr {xs(b'bert')} 3f800000 3f800000 3f800000 {m4} {meth}")
        L.append(f"rpr null 7fc00000 ff800000 80000000 {m4} 2")
        L.append(f"rwr {xs(b'ro/r.dat')} {xs(b's')} 3f800000 3f800000 3f800000 {m4} 2 -")
        for t in (b"MNI Transform File\n", b"MNI Transform File\n%info\n", b"MNI Transform File\n%info\n1 0 0 1\n0 1 0 2\n0 0 1 3;\n",
                  b"MNI Transform File\nLinear_Transform =\n1 0 0 1\n0 1 0 2\n0 0 1 3;\n\n\n",
                  b"MNI Transform File\n" + b"x" * 950 + b"\n1 0 0 1\n0 1 0 2\n0 0 1 3;\n"):  # fmt: skip
            for want in (0, 1):
                L.append(
                    f"rrx {xs(b'w/t.xfm')} {want} {self._sized(lab('F', 'w/t.xfm', 0, {0: t}))}"
                )
        L.append(f"rwx {xs(b'w/missing/o.xfm')} {m4} null -")
        L.append(f"rwx {xs(b'w/o.xfm')} {m4} null -")
        # §77: SUBJECTS_DIR unset with a subject; a count of 0, negative, huge (FS-426), short (FS-425),
        # a space of 100 bytes or more (FS-423), names longer than 1,023 bytes (FS-427)
        sd = "fx" + b"w".hex()
        for text in (good, b"#!ascii label\n0\n5 1 2 3 0\n6 1 2 3 0\n", b"#!ascii label\n-1\n", b"#!ascii label\n5\n1 0 0 0 0\n",
                     b"#!ascii label\n2147483647\n1 0 0 0 0\n", b"#!ascii label\n100000000\n1 0 0 0 0\n",
                     b"#!ascii label vox2ras=" + b"v" * 120 + b"\n1\n1 0 0 0 0\n", b"", b"#!ascii label\n",
                     b"#!ascii label\n1\n1 2 3\n", b"#" + b"x" * 1100 + b"\n1\n1 0 0 0 0\n"):  # fmt: skip
            L.append(
                f"lrd null {xs(b'w/a.label')} null {self._sized(lab('F', 'w/a.label', 0, {0: text}))}"
            )
        L.append(f"lrd {xs(b'bert')} {xs(b'lh.a')} null -")
        # a subject's talairach.xfm whose first linear transform reads and whose second does not: no
        # forward transform, the first one's inverse (§77 step 5)
        xfm2 = (b"MNI Transform File\nTransform_Type = Linear;\nLinear_Transform =\n 2 0 0 1\n 0 2 0 2\n 0 0 2 3;\n"
                b"Transform_Type = Linear;\nLinear_Transform =\n 1 0 0 x")  # fmt: skip
        sub = [lab("D", "w/s"), lab("D", "w/s/b"), lab("D", "w/s/b/label"), lab("D", "w/s/b/mri"),
               lab("D", "w/s/b/mri/transforms")]  # fmt: skip
        sub.append(
            self._sized(lab("F", "w/s/b/label/a.label", 0, {0: b"#!ascii label\n1\n1 0 0 0 0\n"}))
        )
        sub.append(self._sized(lab("F", "w/s/b/mri/transforms/talairach.xfm", 0, {0: xfm2})))
        L.append(f"lrd {xs(b'b')} {xs(b'a')} fx{b'w/s'.hex()} {','.join(sub)}")
        L.append(f"lrd null {xs(b'w/' + b'n' * 1100 + b'.label')} null -")
        L.append(f"lrd null {xs(b'w/missing')} {sd} -")
        L.append(f"lrd null {xs(b'd')} null -")
        # §78: FS-428 (a write that fails: a link to /dev/full), FS-429 (a copy into fewer places)
        big = self.lab10(random.Random("irules10:big"), maxp=400, npts=400)
        L.append(
            f"lwr {big} {xs(b'w/full.label')} null L{b'w/full.label'.hex()}:{b'/dev/full'.hex()}"
        )
        L.append(f"lwr {self.lab10(random.Random('irules10:a'), 3, 2)} {xs(b'w/a')} null -")
        L.append(
            f"lcp {self.lab10(random.Random('irules10:s'), 30, 30)} {self.lab10(random.Random('irules10:d'), 3, 1)} null"
        )
        L.append(f"lcp {self.lab10(random.Random('irules10:s2'), 3, 2)} null null")
        L.append(f"lal -1 null {xs(b'n')} null")
        L.append(f"lal 2 {xs(b'bert')} null null")
        L.append("lre null 4")
        # §79: a useRealRAS that is not 0 or 1, a folder, a .label that does not read; MRIfillPoints with a
        # voxel size of 0 (no inverse)
        L.append(f"cwr p3ff0000000000000/4000000000000000/4008000000000000 1 2 {xs(b'w/o.dat')} -")
        L.append(f"cwr - 0 0 {xs(b'w/missing/o.dat')} -")
        L.append(f"crd {xs(b'w/m.label')} -")
        L.append(f"+gdiag=40 crd {xs(b'd')} -")
        zero = "00000000 00000000 00000000"
        one = " ".join(f"{to_f32bits(v):08x}" for v in (-1, 0, 0, 0, 0, -1, 0, 1, 0))
        L.append(
            f"cfp 2 2 2 0 9 {zero} {one} {zero} 0 1 0 p0000000000000000/0000000000000000/0000000000000000"
        )
        L.append(f"cfp 2 2 2 0 9 3f800000 3f800000 3f800000 {one} {zero} 0 0 0 -")
        # §80: FS-430 (a name of 100 bytes or more), the default table file, a table read again
        L.append(
            f"atr hx{(b'1 ' + b'n' * 120 + b' 1 2 3 0' + chr(10).encode()).hex()} null rd in:1 pt"
        )
        L.append("atr hx null rd rd ai:0 pt")
        L.append(f"atr null {xs(b'x' * 1100)} rd")
        L.append(f"atr - null sc:null sc:{self.kt(0, [])} pt")
        # §81: an index outside the set removed (FS-431), a set of no points written
        L.append("pss rm:0")
        L.append("pss ad:0:0:0:0 rm:1 np")
        L.append("pss sv: sc: wc: wt::x")
        return [Batch("irules10", "irules10", alarm3(L), both=BOTH10)]

    # -- part 11 (§84, §85): volumes written by name and by type, point sets read
    def vol11(self, r: random.Random, frames: int | None = None, depth: int | None = None,
              suffix: str | None = None, bv: bool = False) -> str:  # fmt: skip
        """A volume given (README.md, "Commands of part 11"): 1 to 4 x 1 to 3 x 1 or 2 voxels, 1 to 3
        frames, uchar, int, float or short."""
        w, h = r.randint(1, 4), r.randint(1, 3)
        d = depth if depth is not None else r.choice([1, 1, 2])
        nf = frames if frames is not None else r.choice([1, 1, 2, 3])
        t = r.choice([0, 1, 3, 4])
        if suffix is None:
            suffix = (
                "-"
                if r.random() < 0.6
                else xs(r.choice([b"_e1", b"", b"-echo2", b"_e" + b"9" * 3]))
            )
        b = "-"
        if bv:
            b = f"{r.choice([0, 1, 2, 3])}:{r.choice([nf, nf, 1, 3])}"
        return f"V{w}/{h}/{d}/{nf}/{t}/{r.randint(0, 255)}/{suffix}/{b}"

    @staticmethod
    def split11(name: str) -> tuple[str, str]:
        """§84: a name of several volumes cut into its stem and extension (the last dot before the
        first ``.gz``, which stays with the extension; no dot: the whole name and ``(null)``)."""
        gz = name.find(".gz")
        head = name if gz < 0 else name[:gz]
        dot = head.rfind(".")
        if dot < 0:
            return name, "(null)"
        return name[:dot], head[dot + 1 :] + ("" if gz < 0 else name[gz:])

    REFUSED11 = (4, 5, 6, 10, 11, 13, 14, 15, 17, 18, 19)
    ODD11 = (22, 25, 28, 30, 32, 33, 34, 35, 36, 37, 99, 1000, -1, -2, -5)
    # names MRIwrite identifies (part 4) without reaching a writer of a later part: refused formats,
    # formats MRIwriteType does not catch, the morphs (written with other than 3 frames only), image
    # files (written with a depth of 2 only), and names of no format
    NAMES11 = (
        "w/a.ima", "w/a.IMA", "w/s.d/a.ima", "w/a.MR", "w/a.otl", "w/a.OTL", "w/a.label", "w/a.annot",
        "w/a.npy", "w/a.vtk", "w/a.gca", "w/a.ae", "w/a.sae", "w/a.csae", "w/a.m3z", "w/a.m3d",
        "w/a.tif", "w/a.jpg", "w/a.mat", "w/a.rgb", "w/a.xyz", "w/a.txt", "w/a", "w/a.", "w/a.hdr",
        "w/a.curv", "w/a.gz", "w/a.tar.gz", "w/a.nii.GZ", "w/a.ximg", "w/a.ima#3", "w/a.xyz@mgz",
        "w/m/a.ima", "w/a.gz.x.ima", "w/q.gz/a.ima", "w/a.b.c.label", "w/.ima", "w/a.ima.gz",
    )  # fmt: skip

    def depth11(self, name: str) -> int | None:
        """An image name gets a depth of 2 (MRIwriteType refuses it before writing)."""
        return 2 if name.rsplit(".", 1)[-1] in ("tif", "jpg", "mat", "rgb") else None

    def frames11(self, r: random.Random, name: str) -> int | None:
        """A morph name gets 1, 2 or 4 frames (MRIwriteType refuses them before writing)."""
        return r.choice([1, 2, 4]) if name.endswith((".m3z", ".m3d")) else None

    def imwr(self) -> list[Batch]:
        """§84 without a writer: MRIwrite's names (identified as part 4 says), MRIwriteType's
        refusals, the formats it does not catch, the morphs' frames, the image files' depth, the
        names of several volumes (some of them existing folders, whose refusal prints them)."""
        r = self.rng("imwr")
        L = []
        for _ in range(400):
            k = r.random()
            if k < 0.35:
                nm = r.choice(self.NAMES11)
                files = []
                if nm.startswith("w/s.d/") or r.random() < 0.1:
                    files.append(self.fent("D", "w/s.d"))
                if nm.startswith("w/q.gz/"):
                    files.append(self.fent("D", "w/q.gz"))
                v = self.vol11(r, frames=self.frames11(r, nm), depth=self.depth11(nm))
                L.append(
                    f"mwr {r.choice([0, 0, 1])} -1 {xs(nm.encode())} {','.join(files) or '-'} {v}"
                )
            elif k < 0.6:
                nm = r.choice(self.NAMES11)
                n = r.randint(2, 4)
                fr, dp = self.frames11(r, nm), self.depth11(nm)
                vols = [self.vol11(r, frames=fr, depth=dp) for _ in range(n)]
                stem, ext = self.split11(nm)
                files = []
                if nm.startswith("w/s.d/"):
                    files.append(self.fent("D", "w/s.d"))
                if nm.startswith("w/q.gz/"):
                    files.append(self.fent("D", "w/q.gz"))
                made = set()
                for i, v in enumerate(vols):
                    suf = v.split("/")[6]
                    each = f"{stem}{'_' + str(i) if suf == '-' else bytes.fromhex(suf[1:]).decode()}.{ext}"
                    if (
                        r.random() < 0.5
                        and each.startswith("w/")
                        and "/m/" not in each
                        and each not in made
                        # the name given itself as a folder identifies as COR (§27), a later part's writer
                        and each != nm
                    ):
                        made.add(each)
                        files.append(self.fent("D", each))
                L.append(f"mwr 1 -1 {xs(nm.encode())} {','.join(files) or '-'} {' '.join(vols)}")
            else:
                t = r.choice(self.REFUSED11 + self.ODD11 + (21, 21, 29, 29, 31, 31))
                nm = r.choice(
                    ["w/a.x", "w/a", "f", "d", "w/s.d", "w/m/a", "", "nr", "w/" + "n" * 600]
                )
                files = self.fent("D", "w/s.d") if nm == "w/s.d" else "-"
                fr = r.choice([1, 2, 4]) if t in (29, 31) else None
                v = self.vol11(r, frames=fr, depth=2 if t == 21 else None)
                L.append(f"mwt {t} {r.choice([-1, 0, 5])} {xs(nm.encode())} {files} {v}")
        return [Batch("imwr", "imwr", alarm10(L), both=BOTH11)]

    def imwrw(self) -> list[Batch]:
        """§84 through §90's MGH writer (compared once part 13 is built): one to three volumes
        written by name, the names of several volumes, b-values beside them, errno after a write."""
        r = self.rng("imwrw")
        L = []
        names = ["w/a.mgz", "w/a.mgh", "w/a.mgh.gz", "w/a.MGZ", "w/b.c/a.mgz", "w/m/a.mgz", "w/a.mgh#2",
                 "w/a.gz.x.mgz", "w/a.mgz.mgh", "w/q.gz/a.mgh"]  # fmt: skip
        for _ in range(200):
            nm = r.choice(names)
            files = []
            if nm.startswith("w/b.c/"):
                files.append(self.fent("D", "w/b.c"))
            if nm.startswith("w/q.gz/"):
                files.append(self.fent("D", "w/q.gz"))
            if r.random() < 0.5:
                n = r.randint(2, 3)
                vols = [self.vol11(r, bv=r.random() < 0.4) for _ in range(n)]
                L.append(
                    f"mwr 1 {r.choice([-1, -1, 0, 1, 2, 5])} {xs(nm.encode())} {','.join(files) or '-'} {' '.join(vols)}"
                )
            elif r.random() < 0.7:
                v = self.vol11(r, bv=r.random() < 0.5)
                L.append(
                    f"mwr {r.choice([0, 1])} {r.choice([-1, -1, 0, 1, 2, 5])} {xs(nm.encode())} {','.join(files) or '-'} {v}"
                )
            else:
                v = self.vol11(r, bv=r.random() < 0.5)
                L.append(
                    f"mwt 3 {r.choice([-1, 0, 2])} {xs(nm.encode())} {','.join(files) or '-'} {v}"
                )
        return [Batch("imwrw", "imwrw", alarm10(L), both=BOTH11)]

    NUMS11 = ("0", "-0", "1", "-3", "2.5", "1e3", "1E-2", "-1.5e+2", "0.1", "1e-400", "2e-310",
              "18446744073709551615", "18446744073709551616", "-9223372036854775808", "-9223372036854775809",
              "123456789012345678901234567890", "4.9e-324", "1.7976931348623157e308", "300", "-0.0")  # fmt: skip
    ODDV11 = ("null", "true", "false", '"1"', "[]", "{}", "[1]", '{"x":1}', '""')

    def jval11(self, r: random.Random, odd: float = 0.025) -> str:
        if r.random() < odd:
            return r.choice(self.ODDV11)
        if r.random() < 0.6:
            return r.choice(self.NUMS11)
        return repr(
            r.choice([r.uniform(-300, 300), float(r.randint(-300, 300)), r.randint(-5, 5) / 8])
        )

    @staticmethod
    def jobj11(r: random.Random, items: list[tuple[str, str]], indent: bool) -> str:
        r.shuffle(items)
        if indent:
            return "{\n" + ",\n".join(f'    "{k}": {v}' for k, v in items) + "\n}"
        return "{" + ",".join(f'"{k}":{v}' for k, v in items) + "}"

    def json11(self, r: random.Random) -> bytes:
        """A point-set file: §81's ``save`` form or a compact one with its fields reordered (about
        half of them well formed throughout), the others with fields missing, doubled or of other
        types, points as an object or a single value, or not JSON."""
        ind = r.random() < 0.5
        b = 0.0 if r.random() < 0.5 else 1.0  # 0: every value well formed
        k = r.random()
        if k < 0.08 * b:
            return r.choice([b"", b" \n", b"{", b'{"vox2ras":"x",', b"nonsense", b"[1,2", b"{}x", b"\xef\xbb\xbf{}",
                             b'{"vox2ras":"a\xff"}', b'{"vox2ras":"\\u00e9","points":[]}', b"{'a':1}",
                             b'{"a":1,}', b"/* c */{}"])  # fmt: skip
        if k < 0.14 * b:
            return r.choice([b"null", b"[]", b"[{}]", b"3", b'"s"', b"true", b'{"points":[]} trailing',
                             b'\xef\xbb\xbf{"vox2ras":"v"}'])  # fmt: skip
        pts = []
        for _ in range(r.choice([0, 1, 1, 2, 3, 5])):
            if r.random() < 0.04 * b:
                pts.append(r.choice(["null", "1", "[]", '"p"', "[1,2,3]"]))
                continue
            co = [(c, self.jval11(r, 0.04 * b)) for c in "xyz" if r.random() > 0.03 * b]
            if r.random() < 0.05:
                co.append(("x", self.jval11(r, 0)))
            cv = r.random()
            coord = (
                self.jobj11(r, co, False)
                if cv > 0.06 * b
                else r.choice(["null", "[1,2,3]", "5", '"c"'])
            )
            it = [("labelname", '"n"'), ("index", str(r.randint(0, 9))), ("value", self.jval11(r, 0)),
                  ("count", str(r.randint(0, 3)))] if r.random() < 0.5 else []  # fmt: skip
            if cv > 0.03 * b:
                it.append(("coordinates", coord))
            if r.random() > 0.04 * b:
                it.append(("legacy_stat", self.jval11(r, 0.04 * b)))
            pts.append(self.jobj11(r, it, False))
        q = r.random()
        if q < 1 - 0.2 * b:
            points = "[" + ",".join(pts) + "]"
        elif q < 1 - 0.1 * b:
            points = "{" + ",".join(f'"k{r.randint(0, 9)}":{p}' for p in pts) + "}"
        else:
            points = r.choice(["null", "1", '"p"', "true"])
        items = []
        if r.random() > 0.05 * b:
            items.append(("points", points))
        q = r.random()
        if q < 1 - 0.15 * b:
            items.append(
                (
                    "vox2ras",
                    '"'
                    + r.choice(["scanner_ras", "tkreg", "", "voxel", "a b", "\\n\\t", "\\u0041"])
                    + '"',
                )
            )
        elif q < 1 - 0.07 * b:
            items.append(("vox2ras", r.choice(["null", "1", "[]", "{}", "true"])))
        if r.random() < 0.5:
            items.append(("data_type", '"fs_pointset"'))
        return self.jobj11(r, items, ind).encode()

    def ilps(self) -> list[Batch]:
        """§85: point-set files read (``loadfsPointSet``); a missing name, a folder, an unreadable file."""
        r = self.rng("ilps")
        L = []
        for _ in range(300):
            q = r.random()
            if q < 0.9:
                data = self.json11(r)
                if r.random() < 0.05:
                    data = data.replace(b"\n", b"\r\n")
                L.append(
                    f"lps {xs(b'w/p.json')} {self.fent('F', 'w/p.json', len(data), {0: data})}"
                )
            else:
                L.append(
                    f"lps {xs(r.choice([b'w/q.json', b'w', b'nr', b'd/i', b'', b'w/p.json/x']))} -"
                )
        return [Batch("ilps", "ilps", alarm10(L), both=BOTH11)]

    def irules11(self) -> list[Batch]:
        """Fixed cases of §84 and §85: every refused type and every type MRIwriteType does not catch,
        the morphs' frames, an image's depth, the names of several volumes (FS-432's of 1,024 bytes
        and more), the point-set reader's errors."""
        L = []
        v = "V2/1/1/1/0/7/-/-"
        for t in self.REFUSED11 + self.ODD11:
            L.append(f"mwt {t} -1 {xs(b'w/a.x')} - {v}")
        for t in (21, 29, 31):
            L.append(f"mwt {t} -1 {xs(b'w/a.x')} - V2/1/2/2/0/7/-/-")
        L.append(f"mwt 6 -1 {xs(b'd')} - {v}")
        L.append(f"mwt 18 -1 {xs(b'w/s.d')} {self.fent('D', 'w/s.d')} {v}")
        L.append(f"mwt 6 -1 {xs(b'')} - {v}")
        L.append(f"mwt 6 -1 {xs(b'f')} - {v}")
        for nm in (b"w/a.gz", b"w/a.nii.GZ", b"w/a", b"w/a.xyz", b"w/a.ima#3"):
            L.append(f"mwr 0 -1 {xs(nm)} - {v}")
        # the names of several volumes, shown by existing folders of those names
        L.append(
            f"mwr 1 -1 {xs(b'w/a.ima')} {self.fent('D', 'w/a_0.ima')},{self.fent('D', 'w/a_1.ima')} {v} {v}"
        )
        L.append(f"mwr 1 -1 {xs(b'w/a.ima.gz')} {self.fent('D', 'w/a_0.ima.gz')} {v} {v}")
        L.append(
            f"mwr 1 -1 {xs(b'w/a.gz.x.ima')} {self.fent('D', 'w/a.gz.x.ima_0.(null)')} {v} {v}"
        )
        L.append(
            f"mwr 1 -1 {xs(b'w/q.gz/a.ima')} {self.fent('D', 'w/q.gz')},{self.fent('D', 'w/q.gz/a.ima_1.(null)')} {v} {v}"
        )
        # an empty suffix: the name given (the file exists, so the refusal's message has no errno line)
        L.append(
            f"mwr 1 -1 {xs(b'w/a.m3z')} {self.fent('F', 'w/a.m3z', 1, {0: b'x'})} V2/1/1/1/0/7/x/- V2/1/1/1/0/7/{xs(b'_e2')}/-"
        )
        L.append(
            f"mwr 1 -1 {xs(b'w/a.ima')} {self.fent('D', 'w/a_9.ima')} {v} {v} {v} {v} {v} {v} {v} {v} {v} {v}"
        )
        L.append(f"mwr 1 -1 {xs(b'w/a.ima')} - {v}")
        L.append(f"mwr 1 -1 {xs(b'w/a.tif')} - V2/1/2/1/0/7/-/- V2/1/2/1/0/7/-/-")
        L.append(f"mwr 1 -1 {xs(b'w/a.m3z')} - V2/1/1/2/0/7/-/- V2/1/1/1/0/7/-/-")
        # FS-432: a name of 1,024 bytes or more for one of several volumes
        long = b"w/" + b"n" * 1000
        L.append(f"mwr 1 -1 {xs(long + b'.ima')} - {v} V2/1/1/1/0/7/{xs(b'_' + b'e' * 30)}/-")
        L.append(f"mwr 1 -1 {xs(b'w/a.ima')} - {v} V2/1/1/1/0/7/{xs(b'e' * 1020)}/-")
        # §85
        for data in (b"null", b"[]", b"3", b'"s"', b"true", b"", b"  ", b"{}", b'{"vox2ras":1}', b'{"vox2ras":null}',
                     b'{"vox2ras":"v"}', b'{"vox2ras":"v","points":null}', b'{"vox2ras":"v","points":3}',
                     b'{"vox2ras":"v","points":{"b":{"coordinates":{"x":1,"y":2,"z":3},"legacy_stat":4},"a":{"coordinates":{"x":5,"y":6,"z":7},"legacy_stat":8}}}',
                     b'{"vox2ras":"v","points":[null]}', b'{"vox2ras":"v","points":[[]]}', b'{"vox2ras":"v","points":[{}]}',
                     b'{"vox2ras":"v","points":[{"legacy_stat":1}]}', b'{"vox2ras":"v","points":[{"coordinates":[],"legacy_stat":1}]}',
                     b'{"vox2ras":"v","points":[{"coordinates":{"x":1,"y":2},"legacy_stat":1}]}',
                     b'{"vox2ras":"v","points":[{"coordinates":{"x":true,"y":2,"z":3},"legacy_stat":1}]}',
                     b'{"vox2ras":"v","points":[{"coordinates":{"x":"1","y":"2","z":"3"},"legacy_stat":"4"}]}',
                     b'{"vox2ras":"v","points":[{"coordinates":{"x":1,"y":2,"z":3},"legacy_stat":1}]}trailing',
                     b'\xef\xbb\xbf{"vox2ras":"v","points":[]}', b'{"vox2ras":"v","vox2ras":"w","points":[]}',
                     b'{"vox2ras":"v\xff","points":[]}', b'{"vox2ras":"v","points":[{"coordinates":{"x":1e400,"y":-0,"z":18446744073709551616},"legacy_stat":-9223372036854775809}]}',
                     b"[" * 60 + b"]" * 60):  # fmt: skip
            L.append(f"lps {xs(b'w/p.json')} {self.fent('F', 'w/p.json', len(data), {0: data})}")
        for nm in (b"w/q.json", b"d", b"nr", b""):
            L.append(f"lps {xs(nm)} -")
        return [Batch("irules11", "irules11", alarm10(L), both=BOTH11)]

    # -- part 12 (§87, §88): a label's coordinates converted, one frame of a volume written
    #: Direction cosines as columns x, y, z: axis permutations with signs, and rotations about an axis
    #: by angles of rational sine and cosine (3-4-5, 5-12-13, 8-15-17), so no transcendental function
    ROT12 = ((0.6, 0.8), (0.8, -0.6), (5 / 13, 12 / 13), (15 / 17, 8 / 17))

    def dirs12(self, r: random.Random) -> list[float]:
        k = r.random()
        if k < 0.04:
            return [0.0] * 9
        p = r.choice([(0, 1, 2), (0, 2, 1), (1, 0, 2), (1, 2, 0), (2, 0, 1), (2, 1, 0)])
        m = [[0.0] * 3 for _ in range(3)]
        for c in range(3):
            m[c][p[c]] = r.choice([1.0, -1.0])
        if k < 0.55:
            c, s = r.choice(self.ROT12)
            a, b = r.choice([(0, 1), (0, 2), (1, 2)])
            m = [[(c * v[a] - s * v[b]) if j == a else (s * v[a] + c * v[b]) if j == b else v[j]
                  for j in range(3)] for v in m]  # fmt: skip
        return [v for col in m for v in col]

    def geom12(self, r: random.Random) -> tuple[list[int], list[float]]:
        """An extent of 1 to 12 voxels a side (one side now and then 64, 128 or 256), voxel sizes of 0.5 to
        3 (now and then one of 0), direction cosines, a centre."""
        ext = [r.randint(1, 12) for _ in range(3)]
        if r.random() < 0.2:
            ext = [r.randint(1, 4) for _ in range(3)]
            ext[r.randrange(3)] = r.choice([64, 128, 256])
        sz = [r.choice([1.0, 1.0, 0.5, 2.0, 0.7, 1.25, 3.0]) for _ in range(3)]
        if r.random() < 0.05:
            sz[r.randrange(3)] = 0.0
        cen = [
            r.choice([0.0, -0.0, r.randint(-480, 480) / 8, round(r.uniform(-60, 60), 3)])
            for _ in range(3)
        ]
        return ext, sz + self.dirs12(r) + cen

    def vol12(self, r: random.Random) -> str:
        ext, fl = self.geom12(r)
        return " ".join(
            [*map(str, ext), str(r.choice([0, 3]))] + [f"{to_f32bits(v):08x}" for v in fl]
        )

    COORD12 = (float("nan"), float("inf"), float("-inf"), -0.0, 0.0, 1 + 2**-23, 0.5, -0.5, 1.5, -2.5,
               1e9, -3e9, 3.4e38, 1e-45)  # fmt: skip

    def lab12(self, r: random.Random, npts: int | None = None, maxp: int | None = None,
              coords: int | None = None) -> str:  # fmt: skip
        """A label given (README.md, "Commands of part 10") whose coordinates are eighths within 300
        (now and then a NaN, an infinity, a number beyond ``int``), of every kind of coordinates 0 to 4."""
        if npts is None:
            npts = r.choice([0, 1, 1, 2, 3, 4, 6]) if r.random() < 0.94 else r.randint(20, 40)
        if maxp is None:
            maxp = npts + r.choice([0, 0, 1, 3])
        if coords is None:
            coords = r.choice([1, 1, 2, 2, 3, 3, 0, 4])
        places = []
        for _ in range(maxp):
            xyz = [
                r.choice(self.COORD12) if r.random() < 0.06 else r.randint(-2400, 2400) / 8
                for _ in range(3)
            ]
            b = [f"{to_f32bits(v):08x}" for v in xyz]
            places.append(f"{r.choice([-1, 0, 1, 5])}/{b[0]}/{b[1]}/{b[2]}/{r.choice([0, 3, -2])}/{r.choice([0, 1])}/"
                          f"{r.choice([0, 7])}/{r.choice([0, 0, 0, 1])}/{self.f10(r)}")  # fmt: skip
        vli = "-"
        if maxp and r.random() < 0.15:
            vli = "i" + ":".join(str(r.choice([-1, 0, 1, 5])) for _ in range(maxp))
        nm, sj = r.choice([b"lab", b"", b"lh.cortex"]), r.choice([b"", b"", b"bert"])
        sp = r.choice([b"TkReg", b"scanner", b"", b"voxel", b"v" * 99])
        avg = f"{f64bits(r.choice([0.0, 1.5, -2.0])):016x}"
        return (f"L{maxp},{npts},{coords},{xs(nm)},{xs(sj)},{xs(sp)},{avg},{vli}"
                + "".join("," + p for p in places))  # fmt: skip

    def surf12(self, r: random.Random) -> str:
        """The label's surface: mostly none, else a surface with a volume geometry (valid or not, with shears)."""
        if r.random() < 0.65:
            return "null"
        ext, fl = self.geom12(r)
        if r.random() < 0.08:
            ext[r.randrange(3)] = r.choice([0, -1])
        sh = r.choice([[0.0] * 3, [0.0] * 3, [0.1, 0.0, -0.2]])
        return gtok([r.choice([1, 1, 1, 0]), *ext], [to_f32bits(v) for v in fl + sh], b"orig.mgz")

    def ilcv(self) -> list[Batch]:
        """§87: every conversion of labels of every kind of coordinates, into a new label, the label
        itself or a label given (now and then with fewer places than the points: FS-429)."""
        r = self.rng("ilcv")
        L = []
        for _ in range(500):
            lab = self.lab12(r)
            k = r.random()
            if k < 0.45:
                d = "new"
            elif k < 0.7:
                d = "same"
            else:
                n = int(lab.split(",")[1])
                mp = (
                    r.choice([n, n + 1, n + 5])
                    if r.random() < 0.9
                    else max(0, n - r.choice([1, 2]))
                )
                d = self.lab12(r, npts=r.randint(0, mp), maxp=mp)
            sd = r.choice(
                ["fx" + b"w".hex(), "fx" + b"w".hex(), "fx" + b"w".hex(), xs(b"nodir"), "null"]
            )
            pre = ""
            if r.random() < 0.05:
                pre = f"+gdiagno={r.choice([0, 1])} +gdiag=10000040 "
            L.append(f"{pre}lcv {r.choice('stvx')} {lab} {d} {sd} {self.vol12(r)} {self.surf12(r)}")
        return [Batch("ilcv", "ilcv", alarm10(L), both=BOTH12)]

    def mwf12(self, r: random.Random, nm: str, bv: bool = False) -> str:
        nf = r.choice([1, 2, 3])
        fr = r.choice([0, 0, nf - 1, nf - 1, nf, nf + r.randint(1, 9)])
        files = []
        for d in ("w/s.d", "w/q.gz"):
            if nm.startswith(d + "/") or nm == d:
                files.append(self.fent("D", d))
        return (
            f"mwf {fr} {xs(nm.encode())} {','.join(files) or '-'} {self.vol11(r, frames=nf, bv=bv)}"
        )

    def imwf(self) -> list[Batch]:
        """§88 without a writer: a frame of a volume written to the names ``imwr`` uses that no writer
        gets (a morph's, whose one frame is refused; no image file, whose depth may be 1; no existing folder,
        which identifies as COR)."""
        r = self.rng("imwf")
        names = [n for n in self.NAMES11 if self.depth11(n) is None] + [
            "f",
            "",
            "w/s.d/b.ima",
            "w/s.d/b.annot",
        ]
        return [
            Batch(
                "imwf",
                "imwf",
                alarm10([self.mwf12(r, r.choice(names)) for _ in range(200)]),
                both=BOTH12,
            )
        ]

    def imwfw(self) -> list[Batch]:
        """§88 through §90's MGH writer (compared once part 13 is built)."""
        r = self.rng("imwfw")
        names = [
            "w/a.mgz",
            "w/a.mgh",
            "w/a.mgh.gz",
            "w/a.MGZ",
            "w/m/a.mgz",
            "w/a.mgh#2",
            "ro/a.mgz",
        ]
        L = []
        for _ in range(150):
            ln = self.mwf12(r, r.choice(names), bv=r.random() < 0.3)
            L.append(ln)
        return [Batch("imwfw", "imwfw", alarm10(L), both=BOTH12)]

    def irules12(self) -> list[Batch]:
        """Fixed cases of §87 and §88: each conversion from each kind of coordinates into each kind of
        destination, with and without a surface; matrices that cannot be inverted; a label of no point;
        ``SUBJECTS_DIR`` missing; a given label of fewer places (FS-429); ``nint``'s edges (FS-12); a
        frame at and beyond the count, names refused."""
        L = []
        cor = " ".join(["8", "9", "10", "0"] + [f"{to_f32bits(v):08x}" for v in
                       (1, 1.5, 2, -1, 0, 0, 0, 0.6, -0.8, 0, 0.8, 0.6, 4.5, -6, 7.25)])  # fmt: skip
        flat = " ".join(["8", "9", "10", "0"] + [f"{to_f32bits(v):08x}" for v in
                        (1, 0, 2, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)])  # fmt: skip
        nodir = " ".join(
            ["8", "9", "10", "0"] + [f"{to_f32bits(v):08x}" for v in (1, 1, 1, *[0] * 9, 1, 2, 3)]
        )
        sd = "fx" + b"w".hex()
        g = [to_f32bits(v) for v in (1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 1, 2, 3, 0, 0, 0)]
        surf, noval = gtok([1, 16, 16, 16], g, b"o"), gtok([0, 16, 16, 16], g, b"o")
        flats = gtok([1, 16, 16, 16], [0, *g[1:]], b"o")

        def lab(
            c: int, pts: list[tuple[float, float, float]], extra: int = 0, sj: bytes = b""
        ) -> str:
            pl = "".join(
                "," + f"{i}/" + "/".join(f"{to_f32bits(v):08x}" for v in p) + "/9/8/7/0/3f800000"
                for i, p in enumerate(pts + [(0.0, 0.0, 0.0)] * extra)
            )
            return f"L{len(pts) + extra},{len(pts)},{c},{xs(b'n')},{xs(sj)},{xs(b'given')},{0:016x},-{pl}"

        pts = [(1.0, 2.0, 3.0), (-4.5, 0.125, 7.75)]
        for f in "stvx":
            for c in range(5):
                for d in ("new", "same", lab(1, [(5.0, 5.0, 5.0)], 2)):
                    L.append(f"lcv {f} {lab(c, pts)} {d} {sd} {cor} null")
        for f in "stvx":
            for c in (1, 2, 3):
                for s in (surf, noval, flats):
                    L.append(f"lcv {f} {lab(c, pts)} new {sd} {cor} {s}")
                L.append(f"lcv {f} {lab(c, pts)} new {sd} {flat} null")
                L.append(f"lcv {f} {lab(c, pts)} new {sd} {nodir} null")
                L.append(f"lcv {f} {lab(c, [])} new {sd} {flat} null")
                L.append(f"lcv {f} {lab(c, [])} new {sd} {cor} {surf}")
            L.append(f"lcv {f} {lab(1, pts)} new null {cor} null")
            L.append(f"lcv {f} {lab(1, pts, 0, b'bert')} new null {cor} null")
            L.append(f"lcv {f} {lab(1, pts)} same null {cor} null")
            L.append(f"lcv {f} {lab(1, pts)} {lab(1, pts)} null {cor} null")
            L.append(f"lcv {f} {lab(3, pts)} {lab(1, [])} {sd} {cor} null")
            L.append(f"lcv {f} {lab(2, pts)} {lab(1, pts[:1])} {sd} {cor} null")
            L.append(f"+gdiagno=1 +gdiag=10000040 lcv {f} {lab(3, pts)} new {sd} {cor} null")
        unit = " ".join(["2", "2", "2", "0"] + [f"{to_f32bits(v):08x}" for v in
                        (1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)])  # fmt: skip
        edge = [(0.5, -0.5, 1.5), (-1.5, 2.5, -2.5), (3e9, -3e9, float("nan")), (float("inf"), 0.49999997, -0.0),
                (2147483500.0, -2147483648.0, 1e-45)]  # fmt: skip
        L.append(f"lcv v {lab(1, edge)} new {sd} {unit} null")
        L.append(f"lcv v {lab(2, edge)} same {sd} {unit} null")
        v3 = "V2/2/1/3/3/7/-/-"
        for fr in (0, 2, 3, 4, 1000000):
            L.append(f"mwf {fr} {xs(b'w/a.ima')} - {v3}")
        for nm in (
            b"w/a.xyz",
            b"",
            b"w/a.gz",
            b"w/a.label",
            b"w/a.m3z",
            b"w/a.ima#1",
            b"w/m/a.ima",
        ):
            L.append(f"mwf 1 {xs(nm)} - {v3}")
        L.append(f"mwf 1 {xs(b'w/a.m3z')} {self.fent('F', 'w/a.m3z', 1, {0: b'x'})} {v3}")
        L.append(f"mwf 0 {xs(b'w/a.ima')} - V2/2/1/1/0/7/{xs(b'_e1')}/-")
        return [Batch("irules12", "irules12", alarm10(L), both=BOTH12)]

    # -- part 13 (§90, §91): volumes written with every field given, the MGH writer and its tags
    #: Types the volume's allocation makes (§90's written ones first), and types only a field can give
    TYPES13 = (0, 0, 10, 4, 4, 1, 3, 3, 3, 7, 2, 9, 6)
    ODDT13 = (5, 8, 99, -1)
    #: A frame's threshold around ``FLT_EPSILON`` (§91: written from it up in magnitude)
    EPS13 = (0x00000000, 0x80000000, 0x33FFFFFF, 0x34000000, 0xB4000000, 0xB3FFFFFF, 0x34000001, 0x3F800000,
             0x7FC00000, 0x7F800000)  # fmt: skip
    NAMES13 = ("w/a.mgz", "w/a.mgz", "w/a.mgz", "w/a.mgh", "w/a.mgh", "w/a.MGZ", "w/a.MGH", "w/a.mgh.gz",
               "w/a.b.mgh.gz.x", "w/.mgz", "w/a.mgz.mgh", "w/a.nii", "w/a", "w/m/a.mgz", "w/m/a.mgh", "w/s.mgz",
               "ro/a.mgh", "nr", "w/a.mgh.GZ", "w/a.gz", "w.mgh/a")  # fmt: skip

    def vbits13(self, r: random.Random, n: int, size: int) -> bytes:
        """The first voxels' bytes: special floats (4-byte types) or random bytes."""
        if size == 4 and r.random() < 0.7:
            return b"".join(self.fbit(r).to_bytes(4, "little") for _ in range(n))
        return bytes(r.randrange(256) for _ in range(n * size))

    def geo13(self, r: random.Random, plain: bool = False) -> str:
        """The geometry field: voxel sizes, an axis permutation or rotation, a centre; at times any bits."""
        if not plain and r.random() < 0.12:
            fl = [self.fbit(r) for _ in range(15)]
        else:
            _, v = self.geom12(r)
            if r.random() < 0.1:
                v[3 + r.randrange(9)] += r.choice([1e-3, -0.02, 0.3])
            fl = [to_f32bits(x) for x in v]
        return "geo:" + ",".join(f"{x:08x}" for x in fl)

    def tags13(self, r: random.Random, nf: int, morph: float = 0.12) -> list[str]:
        """The fields that make tags (§91), each now and then."""
        f = []
        if r.random() < 0.35:
            nm = r.choice(
                [
                    b"",
                    b"x",
                    b"talairach.xfm",
                    b"/s/mri/transforms/talairach.xfm",
                    b"t" * 1023,
                    b"a b",
                ]
            )
            f.append(f"xfm:{xs(nm)}")
        if r.random() < 0.4:
            f.append(f"ped:{xs(r.choice([b'', b'ROW', b'COL', b'UNKNOWN', b'p' * 40]))}")
        for _ in range(r.choice([0, 0, 0, 1, 2, 3])):
            f.append(f"cmd:{xs(r.choice([b'', b'mri_convert a.mgz b.mgz', b'x', b'q ' * 300]))}")
        if r.random() < 0.3 and nf:
            for i in sorted(r.sample(range(nf), r.randint(1, nf))):
                v = self.frame(r)[1]
                if r.random() < 0.6:
                    v[19], v[23] = r.choice([0, 0, 0, 1, -1]), r.choice(self.EPS13)
                f.append(f"frm:{i}:{ftok(v)}")
        for k in ("aal", "orv"):
            if r.random() < 0.15:
                n = 3 if r.random() < 0.1 else 4
                f.append(f"{k}:{mtok(n, n, [self.fbit(r) for _ in range(n * n)])}")
        if r.random() < 0.15:
            f.append(f"ctb:{self.ctab(r)[0]}")
        if r.random() < morph:
            fmt = r.choice([0, 1, 2, 3, 3, -1, 7])
            k = r.choice(DBITS) if r.random() < 0.3 else f64bits(r.uniform(-9, 9))
            f.append(f"wrp:{fmt},{r.choice([1, 2, 0, -4])},{k:016x}")
            f.append(f"ivg:{self.geom(r)[0]}")
            f.append(f"avg:{self.geom(r)[0]}")
            if r.random() < 0.5:
                f.append(f"aff:{self.mat(r, 0.0)[0]}")
            if r.random() < 0.5:
                f.append(f"lbl:{r.randint(0, 999)}")
        return f

    def vol13(self, r: random.Random, types: tuple[int, ...] | None = None, hdr: float = 0.04,
              zero: float = 0.06, plain: bool = False, odd: float = 0.03) -> tuple[str, int]:  # fmt: skip
        """A volume given with its fields (README.md, "Commands of part 13") and its frame count."""
        e = [r.randint(1, 6), r.randint(1, 3), r.choice([1, 1, 2]), r.choice([1, 1, 1, 2, 3])]
        if r.random() < zero:
            e[r.randrange(4)] = 0
        t = r.choice(types or self.TYPES13)
        head = "H" if r.random() < hdr else "V"
        f = []
        if head == "V" and all(e) and r.random() < 0.5:
            size = {0: 1, 10: 2, 4: 2, 2: 8, 7: 4, 1: 4, 3: 4, 9: 4, 6: 4}[t]
            f.append(f"vox:0:{xs(self.vbits13(r, r.randint(1, e[0] * e[1] * e[2] * e[3]), size))}")
        if t == 0 and r.random() < odd:
            f.append(f"typ:{r.choice(self.ODDT13)}")
        if r.random() < 0.7:
            f.append(self.geo13(r, plain))
        if r.random() < 0.3:
            f.append(f"ras:{r.choice([1, 0, -1, 2])}")
        if r.random() < 0.6:
            fl = (
                r.choice([*DBITS, f64bits(1e-50), f64bits(1e300)])
                if r.random() < 0.4
                else f64bits(r.uniform(0, 3))
            )
            b = [self.fbit(r) for _ in range(4)]
            f.append(f"scn:{b[0]:08x},{fl:016x},{b[1]:08x},{b[2]:08x},{b[3]:08x}")
        if r.random() < 0.4:
            f.append(f"dof:{r.choice([1, 0, -3, 2147483647, 40])}")
        if r.random() < 0.4:
            f.append(f"fld:{self.fbit(r):08x}")
        if r.random() < 0.15:
            f.append(f"ver:{r.choice([1, 257, 0, 1025, -1])}")
        if r.random() < 0.15:
            f.append(f"itn:{r.choice([0, 1, 2, 4, 70000, -2])}")
        f += self.tags13(r, e[3])
        bv = (
            f"{r.choice([0, 1, 2, 3])}:{r.choice([1, 2, 3])}"
            if plain and r.random() < 0.15
            else "-"
        )
        v = f"{head}{'/'.join(map(str, e))}/{t}/{r.randint(0, 255)}/-/{bv}"
        return " ".join([v, *f]), e[3]

    @staticmethod
    def pre13(r: random.Random) -> str:
        """The debugging bit ``DIAG_INFO`` (or ``DIAG_SHOW``), and ``FS_MGZIO_USEVOXELBUFWRITE``."""
        k = r.random()
        s = "+gdiag=10000 " if k < 0.22 else "+gdiag=40 " if k < 0.27 else ""
        return s + ("+env=FS_MGZIO_USEVOXELBUFWRITE=1 " if r.random() < 0.17 else "")

    def imgw(self) -> list[Batch]:
        """§90 and §91: mghWrite of volumes of every type, extent (0 too), frame and field, with and without
        voxels, into every kind of name."""
        r = self.rng("imgw")
        L = []
        for _ in range(500):
            v, nf = self.vol13(r)
            fr = r.choice([-1, -1, -1, -1, -3, 0, max(nf - 1, 0), max(nf - 1, 0)])
            if r.random() < 0.03:
                fr = nf + r.choice([0, 1, 5])
            nm = r.choice(self.NAMES13)
            files = [self.fent("D", "w/s.mgz")] if nm == "w/s.mgz" else []
            if nm == "w/a.mgh" and r.random() < 0.2:
                files.append(self.fent("F", nm, 900))
            it = r.choice([-1, -1, -1, -1, 0, 1, 2, 3, 4, 5, 65539, -7])
            L.append(f"{self.pre13(r)}mgw {fr} {it} {xs(nm.encode())} {','.join(files) or '-'} {v}")
        return [Batch("imgw", "imgw", alarm10(L), both=BOTH13)]

    def itgw(self) -> list[Batch]:
        """§91: MRITAGwrite alone, in an ``.mgz``'s form and in FreeSurfer's NIfTI extension's."""
        r = self.rng("itgw")
        L = []
        for _ in range(300):
            v, _ = self.vol13(r, types=(0, 3, 4), zero=0.03)
            p = "+gdiag=10000 " if r.random() < 0.25 else ""
            L.append(f"{p}mtw {r.choice([0, 0, 1])} {r.choice([0, 1])} {v}")
        return [Batch("itgw", "itgw", alarm10(L), both=BOTH13)]

    def irules13(self) -> list[Batch]:
        """Fixed cases of §90 and §91: each type plain, compressed and from the voxel block; one frame of several;
        frames the volume does not have; volumes without voxels and with an extent of 0; a full disk
        (a link to ``/dev/full``) below and above a stream's 4,096 bytes; intents; the RAS flag; each tag
        alone and all together in both forms; thresholds around ``FLT_EPSILON``; every debugging line."""
        L = []
        buf = "+env=FS_MGZIO_USEVOXELBUFWRITE=1 "
        for t in (0, 1, 2, 3, 4, 6, 7, 9, 10):
            for nm in (b"w/a.mgh", b"w/a.mgz"):
                for p in ("", buf):
                    L.append(f"{p}mgw -1 -1 {xs(nm)} - V3/2/2/2/{t}/9/-/-")
            L.append(f"{buf}mgw 1 -1 {xs(b'w/a.mgh')} - V3/2/2/2/{t}/9/-/-")
            L.append(f"mgw 1 -1 {xs(b'w/a.mgh')} - V3/2/2/2/{t}/9/-/-")
            L.append(f"mgw -1 -1 {xs(b'w/a.mgh')} - H3/2/2/2/{t}/9/-/-")
        for t in self.ODDT13:
            for nm in (b"w/a.mgh", b"w/a.mgz"):
                L.append(f"mgw -1 -1 {xs(nm)} - V3/2/2/1/0/9/-/- typ:{t}")
        for e in ("0/2/2/1", "3/0/2/1", "3/2/0/1", "3/2/2/0"):
            for t in (0, 3, 2):
                for p in ("", buf):
                    L.append(f"{p}mgw -1 -1 {xs(b'w/a.mgh')} - V{e}/{t}/9/-/-")
        for fr in (-2147483648, -5, -1, 0, 1, 2, 3, 100):
            L.append(f"mgw {fr} -1 {xs(b'w/a.mgh')} - V2/1/1/3/4/9/-/-")
        full = "L" + b"w/full.mgh".hex() + ":" + b"/dev/full".hex()
        fullz = "L" + b"w/full.mgz".hex() + ":" + b"/dev/full".hex()
        for v in ("2/1/1/1/0", "60/60/1/1/0", "60/70/1/1/0", "4000/2/1/1/0", "6000/1/1/1/0", "60/60/1/1/3", "300/300/1/1/3",
                  "300/300/2/1/0"):  # fmt: skip
            for p in ("", buf):
                L.append(f"{p}mgw -1 -1 {xs(b'w/full.mgh')} {full} V{v}/9/-/-")
                L.append(f"{p}mgw -1 -1 {xs(b'w/full.mgz')} {fullz} V{v}/9/-/-")
        L.append(f"mgw -1 -1 {xs(b'w/full.mgh')} {full} V2/1/1/1/2/9/-/-")
        # 40,000 bytes that do not compress: zlib hands its output on before the close
        noise = xs(random.Random("irules13").randbytes(40000))
        for p in ("", buf):
            L.append(f"{p}mgw -1 -1 {xs(b'w/full.mgz')} {fullz} V200/100/2/1/0/9/-/- vox:0:{noise}")
        for it in (
            -1,
            0,
            1,
            2,
            3,
            4,
            5,
            255,
            65535,
            65536,
            65539,
            -2,
            -7,
            8388607,
            2147483647,
            -2147483648,
        ):
            L.append(f"+gdiag=10000 mgw -1 {it} {xs(b'w/a.mgh')} - V1/1/1/1/0/9/-/- ver:257 itn:4")
        for g in (0, 1, -1, 2, 256, 65536):
            L.append(f"mgw -1 -1 {xs(b'w/a.mgh')} - V1/1/1/1/0/9/-/- ras:{g}")
        for d in (
            *DBITS,
            f64bits(1e-50),
            f64bits(1e300),
            f64bits(-1e-46),
            0x3810000000000000,
            0x36A0000000000000,
        ):
            L.append(
                f"+gdiag=10000 mgw -1 -1 {xs(b'w/a.mgh')} - V1/1/1/1/0/9/-/- scn:3f800000,{d:016x},7f800001,ffc00000,80000001"
            )
        L.append(f"+gdiag=10000 mgw -1 -1 {xs(b'w/a.mgz')} - V2/2/2/2/7/9/-/-")
        L.append(f"+gdiag=10000 {buf}mgw 1 -1 {xs(b'w/a.mgz')} - V2/2/2/2/7/9/-/-")
        for nm in (b"", b"mgz", b"w/x/.mgh", b"w/.mgh", b"w/a.mgh/b", b"w/a.mgz ", b"w/a.mgh.gzip", b"w/mgh.gz/a", b"w/mgh.gz.d/a.mgh", b"d",
                   b"w/a.mg\xc3\xa9.MgZ", b"w/" + b"n" * 300 + b".mgh", b"ro/x.mgz", b"nr"):  # fmt: skip
            L.append(f"mgw -1 -1 {xs(nm)} {self.fent('D', 'w/mgh.gz.d')} V2/1/1/1/0/9/-/-")
        g = [to_f32bits(v) for v in (1, 1.5, 2, -1, 0, 0, 0, 0, -1, 0, 1, 0, 4.5, -6, 7.25)]
        sheared, flat = [*g, to_f32bits(0.25), 0, to_f32bits(-0.125)], [*g, 0, 0, 0]
        m = mtok(
            4, 4, [to_f32bits(v) for v in (1, 0.5, 0, 3, 0, -1, 0, 4, 0, 0, 1, -5.25, 0, 0, 0, 1)]
        )
        fr = [0, *[0] * 5, 0, 0, *[0] * 11, 0, b"", 0, "null", 0, 0, *[0] * 7, *[0, 0, 0] * 4]
        lab, thr, diff = [*fr], [*fr], [*fr]
        lab[19], lab[20] = 3, b"label"
        thr[23] = to_f32bits(1.5)
        diff[0], diff[6], diff[22], diff[25:32] = (
            1,
            f64bits(2.5),
            m,
            [f64bits(k + 0.5) for k in range(7)],
        )
        geo = "geo:" + ",".join(f"{x:08x}" for x in g)
        fields = [[], ["xfm:" + xs(b"t.xfm")], ["xfm:" + xs(b"")], ["aal:" + m], ["ped:" + xs(b"ROW")], ["ped:" + xs(b"")],
                  ["orv:" + m], ["fld:" + f"{to_f32bits(3.0):08x}"], ["frm:0:" + ftok(lab)], ["frm:0:" + ftok(thr)],
                  ["frm:0:" + ftok(diff)], ["ctb:" + ctok(2, 3, b"l.txt", [(0, b"a", 1, 2, 3, 0), (2, b"b", 4, 5, 6, 255)])],
                  ["ctb:" + ctok(1, 1, b"", [(0, b"a", 1, 2, 3, 0)])], ["ctb:" + ctok(3, 0, b"", [])], ["cmd:" + xs(b"one"), "cmd:" + xs(b""), "cmd:" + xs(b"two")],
                  ["aal:" + mtok(3, 3, [0x3F800000] * 9)], [geo], [geo, "dof:7", f"scn:44fa0000,{f64bits(0.5):016x},41f00000,00000000,43800000"],
                  *[["frm:0:" + ftok([*fr[:23], e, *fr[24:]])] for e in self.EPS13],
                  ["wrp:3,2," + f"{f64bits(0.25):016x}", "ivg:" + gtok([1, 8, 9, 10], sheared, b"src.mgz"), "avg:" + gtok([1, 11, 12, 13], flat, b"dst.mgz")],
                  ["wrp:0,1," + f"{f64bits(0.1):016x}", "ivg:" + gtok([0, 8, 9, 10], flat, b""), "avg:" + gtok([1, 11, 12, 13], sheared, b"dst.mgz"),
                   "aff:" + m, "lbl:7", "xfm:" + xs(b"t.xfm"), "cmd:" + xs(b"never written")],
                  ["wrp:1,1," + f"{f64bits(0.1):016x}", "ivg:" + gtok([1, 8, 9, 10], flat, b"s"), "avg:" + gtok([1, 11, 12, 13], flat, b"d"), "lbl:0"]]  # fmt: skip
        fields.append([geo, "xfm:" + xs(b"t.xfm"), "aal:" + m, "ped:" + xs(b"COL"), "orv:" + m, "frm:0:" + ftok(lab),
                       "ctb:" + ctok(2, 1, b"l.txt", [(0, b"a", 1, 2, 3, 0)]), "cmd:" + xs(b"one")])  # fmt: skip
        for f in fields:
            for n in (0, 1):
                for p in ("", "+gdiag=10000 "):
                    L.append(" ".join([f"{p}mtw 0 {n} V2/2/2/1/3/9/-/-", *f]))
            L.append(" ".join([f"mgw -1 -1 {xs(b'w/a.mgz')} - V2/2/2/1/3/9/-/-", *f]))
        for n in (0, 1):
            L.append(f"mtw 1 {n} V2/1/1/2/0/9/-/-")
            L.append(f"mtw 0 {n} V2/1/1/0/0/9/-/-")
            L.append(f"mtw 0 {n} H2/1/1/3/0/9/-/-")
        return [Batch("irules13", "irules13", alarm10(L), both=BOTH13)]

    # -- §46's .lta files (part 6's group ireglta, relay 40)
    def vgtext13(self, r: random.Random, sane: bool) -> str:
        """A volume geometry as an ``.lta`` holds it."""
        ext, fl = self.geom12(r)
        if sane:
            fl = [v if v or i > 2 else 1.0 for i, v in enumerate(fl)]
        q = [f"{v:.15e}" for v in fl]
        rows = [f"valid = {1 if sane or r.random() < 0.8 else 0}  # volume info valid", "filename = " + r.choice(["o.mgz", "/a/b c.mgz", "x"]),
                "volume = " + " ".join(map(str, ext)), "voxelsize = " + " ".join(q[0:3]), "xras   = " + " ".join(q[3:6]),
                "yras   = " + " ".join(q[6:9]), "zras   = " + " ".join(q[9:12]), "cras   = " + " ".join(q[12:15])]  # fmt: skip
        return "\n".join(rows) + "\n"

    def lta13(self, r: random.Random, ty: int, sane: bool = True) -> bytes:
        n = 1 if sane or r.random() < 0.8 else r.choice([0, 2])
        s = (
            r.choice(["", "# transform file x.lta\n# created by y\n\n"])
            + f"type      = {ty}\nnxforms   = {n}\n"
        )
        k = r.random()
        for _ in range(n):
            s += "mean      = 0.0000 0.0000 0.0000\nsigma     = 10000.0000\n1 4 4\n"
            if k < 0.6:
                d = self.dirs12(r)
                m = [
                    [d[3 * c + i] * r.choice([1.0, 1.0, 1.02, 0.9]) for c in range(3)]
                    + [r.randint(-160, 160) / 8]
                    for i in range(3)
                ]
                m.append([0.0, 0.0, 0.0, 1.0])
            else:
                m = [
                    [r.choice([0.0, 1.0, round(r.uniform(-3, 3), 4)]) for _ in range(4)]
                    for _ in range(4)
                ]
                if r.random() < 0.15:
                    m[2] = m[1][:]
            s += "".join(" ".join(f"{v:.15e}" for v in row) + " \n" for row in m)
        for _ in range(n):
            if sane or r.random() < 0.9:
                s += (
                    "src volume info\n"
                    + self.vgtext13(r, sane)
                    + "dst volume info\n"
                    + self.vgtext13(r, sane)
                )
        s += r.choice(["", "", "subject bert\n", "subject a b\n", "subject\n"]) + r.choice(
            ["", "fscale 0.1500\n", "fscale 0.25\n", "fscale x\n"]
        )
        b = s.encode()
        if not sane and r.random() < 0.3:
            b = b[: r.randint(0, len(b))]
        return b

    def ireglta(self) -> list[Batch]:
        """§46's first case: ``.lta`` files of every type (RAS-to-RAS, voxel-to-voxel, register.dat, others), geometries
        valid or not, singular matrices, subjects and scales, several transforms or none, cut files, names in any case."""
        r = self.rng("ireglta")
        L = []
        for _ in range(200):
            sane = r.random() < 0.75
            ty = r.choice([0, 0, 0, 1, 1, 1, 14, 14, 2, 12, -1])
            nm = r.choice(
                [
                    "w/r.lta",
                    "w/r.lta",
                    "w/r.LTA",
                    "w/r.dat.Lta",
                    "w/r.lta/x.lta" if not sane else "w/r.lta",
                ]
            )
            e = (
                "-"
                if nm == "w/r.lta/x.lta"
                else self._sized(self.fent("F", nm, 0, {0: self.lta13(r, ty, sane)}))
            )
            L.append(f"rrr {xs(nm.encode())} {e}")
        L.append(f"rrr {xs(b'w/missing.lta')} -")
        L.append(f"rrr {xs(b'nr.lta')} -")
        return [Batch("ireglta", "ireglta", alarm10(L), both=BOTH6)]

    # -- part 14 (§93, §95): NIfTI files and pairs written
    def nvol14(self, r: random.Random, types: tuple[int, ...] | None = None) -> str:
        """A volume for the NIfTI writers: a warp map (the volume's intent 3) only with displacements in RAS (format 3;
        any other format is converted first, a later part's step)."""
        v, _ = self.vol13(r, types=types, zero=0.02, plain=True)
        f = v.split(" ")
        if any(x.startswith("wrp:3,") for x in f):
            f = [x for x in f if not x.startswith("itn:")] + ([f"itn:{r.choice([3, 3, 0])}"])
        return " ".join(f)

    def inii(self) -> list[Batch]:
        """§93: MRIwriteType as NII_FILE: every type, extent, orientation and field, the extension's tags, plain and
        compressed names, b-values beside the volume."""
        r = self.rng("inii")
        L = []
        names = (
            "w/a.nii",
            "w/a.nii",
            "w/a.nii.gz",
            "w/a.nii.gz",
            "w/a.NII",
            "w/a.nii.gz.nii",
            "w/az",
            "w/a",
            "w/s.nii",
            "w/m/a.nii",
            "ro/a.nii",
        )
        for _ in range(400):
            nm = r.choice(names)
            files = self.fent("D", "w/s.nii") if nm == "w/s.nii" else "-"
            p = "+gdiag=10000 " if r.random() < 0.2 else ""
            it = r.choice([-1, -1, -1, 0, 1, 2, 4, 5, 65539, -7])
            L.append(f"{p}mwx 24 {it} {xs(nm.encode())} {files} {self.nvol14(r)}")
        return [Batch("inii", "inii", alarm10(L), both=BOTH14)]

    def inif(self) -> list[Batch]:
        """§95: MRIwriteType as NIFTI1_FILE: the pair's names, every type, extent and orientation."""
        r = self.rng("inif")
        L = []
        names = (
            "w/a.img",
            "w/a.hdr",
            "w/a",
            "w/A.IMG",
            "w/a.b.img.gz",
            "w/.hdr",
            "w/m/a.img",
            "w/a.img.hdr",
            "w/s.img",
            "w/a.nii",
        )
        for _ in range(250):
            nm = r.choice(names)
            files = (
                r.choice([self.fent("D", "w/s.img"), self.fent("D", "w/s.hdr"), "-"])
                if nm == "w/s.img"
                else "-"
            )
            it = r.choice([-1, -1, 0, 3, 5])
            L.append(f"mwx 20 {it} {xs(nm.encode())} {files} {self.nvol14(r)}")
        return [Batch("inif", "inif", alarm10(L), both=BOTH14)]

    def irules14(self) -> list[Batch]:
        """Fixed cases of §93 and §95: each type in both forms, volumes without voxels and with an extent of 0, the ico7
        surface's shape, the limits of 32,768, the quaternion's four branches and its determinant's cases, the warp map,
        the extension's length in each tag, a full disk, the pair's long names."""
        L: list[str] = []
        many: list[str] = []
        both = ((24, b"w/a.nii"), (20, b"w/a.img"))
        for t in (0, 1, 2, 3, 4, 6, 7, 9, 10):
            for k, nm in both:
                L.append(f"mwx {k} -1 {xs(nm)} - V3/2/2/2/{t}/9/-/-")
                L.append(f"mwx {k} -1 {xs(nm)} - H3/2/2/2/{t}/9/-/-")
            L.append(f"mwx 24 -1 {xs(b'w/a.nii.gz')} - V3/2/2/2/{t}/9/-/-")
        for t in self.ODDT13:
            for k, nm in both:
                L.append(f"mwx {k} -1 {xs(nm)} - V3/2/2/1/0/9/-/- typ:{t}")
        for e in ("0/2/2/1", "3/0/2/1", "3/2/0/1", "3/2/2/0"):
            for k, nm in both:
                L.append(f"mwx {k} -1 {xs(nm)} - V{e}/3/9/-/-")
        for k, nm in both:
            for t in (0, 3, 4, 10, 1, 2, 7):
                L.append(f"mwx {k} 2 {xs(nm)} - V163842/1/1/1/{t}/9/-/-")
            L.append(
                f"mwx {k} -1 {xs(nm)} - V163842/1/1/2/0/9/-/- scn:44fa0000,{f64bits(0.5):016x},41f00000,3f800000,43800000 fld:40400000"
            )
            L.append(f"mwx {k} -1 {xs(nm)} - H163842/1/1/1/3/9/-/-")
            for e in ("1/32767/1/1", "1/32768/1/1", "1/32769/1/1", "1/1/32768/1", "1/1/32769/1", "1/1/1/32767", "1/1/1/32768", "1/1/1/32769",
                      "32767/1/1/1", "32768/1/1/1", "163841/1/1/1", "1/163842/1/1"):  # fmt: skip
                # 32,768 slices or frames are as many allocations: the guard allocator, which gives each its own
                # pages, runs out of the probe's address space (no guard runs for these)
                (many if e.startswith("1/1/") else L).append(f"mwx {k} -1 {xs(nm)} - V{e}/0/9/-/-")
            for p in ((0, 1, 2), (0, 2, 1), (1, 0, 2), (1, 2, 0), (2, 0, 1), (2, 1, 0)):
                for s in range(8):
                    m = [[0.0] * 3 for _ in range(3)]
                    for c in range(3):
                        m[c][p[c]] = -1.0 if s >> c & 1 else 1.0
                    fl = [2.0, 3.0, 1.5, *m[0], *m[1], *m[2], 5.0, -6.0, 7.0]
                    L.append(
                        f"mwx {k} -1 {xs(nm)} - V2/3/2/1/0/9/-/- geo:"
                        + ",".join(f"{to_f32bits(v):08x}" for v in fl)
                    )
            for cos in ([0.0] * 9, [1.0, 0, 0, 1.0, 0, 0, 0, 0, 1.0], [0.5, 0, 0, 0, 0.5, 0, 0, 0, 0.5], [float("nan")] * 9,
                        [float("inf"), 0, 0, 0, 1, 0, 0, 0, 1], [1e-20, 0, 0, 0, 1e-20, 0, 0, 0, 1e-20], [-1.0, 0, 0, 0, 1, 0, 0, 0, 1]):  # fmt: skip
                fl = [1.0, 1.0, 1.0, *cos, 0.0, 0.0, 0.0]
                L.append(
                    f"mwx {k} -1 {xs(nm)} - V2/3/2/1/0/9/-/- geo:"
                    + ",".join(f"{to_f32bits(v):08x}" for v in fl)
                )
        ge = [to_f32bits(v) for v in (1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0, 0, 0, 0)]
        w3 = f"wrp:3,2,{f64bits(0.25):016x} ivg:{gtok([1, 8, 9, 10], ge, b's.mgz')} avg:{gtok([1, 8, 9, 10], ge, b'd.mgz')}"
        for f in ("", w3, "xfm:" + xs(b"t.xfm"), "cmd:" + xs(b"one"), "cmd:" + xs(b"12345"), "ped:" + xs(b"ROW"), "ctb:" + ctok(2, 1, b"l", [(0, b"a", 1, 2, 3, 0)]),
                  "ctb:" + ctok(3, 0, b"", [])):  # fmt: skip
            for it in (-1, 3, 65539):
                L.append(
                    f"+gdiag=10000 mwx 24 {it} {xs(b'w/a.nii')} - V2/1/2/3/3/9/-/- {f}".rstrip()
                )
        L.append(f"+gdiag=10000 mwx 24 -1 {xs(b'w/a.nii')} - V2/1/2/3/3/9/-/- {w3} itn:3")
        L.append(f"mwx 20 -1 {xs(b'w/a.img')} - V2/1/2/3/3/9/-/- {w3} itn:3")
        for nm, k in (
            (b"w/full.nii", 24),
            (b"w/full.nii.gz", 24),
            (b"w/full.img", 20),
            (b"w/full.hdr", 20),
        ):
            for v in ("2/1/1/1/0", "60/60/1/1/0", "6000/1/1/1/0", "300/300/1/1/3"):
                L.append(f"mwx {k} -1 {xs(nm)} L{nm.hex()}:{b'/dev/full'.hex()} V{v}/9/-/-")
        noise = xs(random.Random("irules14").randbytes(40000))
        L.append(
            f"mwx 24 -1 {xs(b'w/full.nii.gz')} L{b'w/full.nii.gz'.hex()}:{b'/dev/full'.hex()} V200/100/2/1/0/9/-/- vox:0:{noise}"
        )
        for k, nm in both:
            L.append(f"mwx {k} -1 {xs(nm)} - V163842/1/1/0/0/9/-/-")
        dirs = ["w/" + "/".join([c * 200 for c in "abcd"][:i]) for i in range(1, 5)]
        deep = ",".join(self.fent("D", d) for d in dirs)
        for n, ext in ((1019, ""), (1020, ""), (1021, ""), (1022, ""), (1023, ""), (1024, ""), (1019, ".img"), (1023, ".img"), (1024, ".img"), (1027, ".img"),
                       (1024, ".hdr")):  # fmt: skip
            nm = (dirs[3] + "/").ljust(n - len(ext), "e") + ext
            L.append(f"mwx 20 -1 {xs(nm.encode())} {deep} V2/1/1/1/0/9/-/-")
        for nm in (
            b"",
            b"w/z",
            b"w/",
            b"d",
            b"nr",
            b"w/a.img ",
            b"w/a.xhdr",
            b"w/img",
            b"w/.img",
            b"w/x.y/a",
        ):
            # an empty name and nr would leave files outside w (the pair's names are made from them)
            for k in (24, 20) if nm not in (b"", b"nr") else (24,):
                L.append(f"mwx {k} -1 {xs(nm)} - V2/1/1/1/0/9/-/-")
        return [
            Batch("irules14", "irules14", alarm10(L), both=BOTH14),
            Batch("irules14", "irules14m", alarm10(many), both=BOTH14, guards=False),
        ]

    # -- part 15 (§97, §98): NIfTI files and pairs read
    #: The data types' sizes in bytes (1 bit: 0); 128 is RGB, 1024 a 64-bit integer, 1792 a double complex
    NT15: ClassVar[dict[int, int]] = {
        2: 1, 4: 2, 8: 4, 16: 4, 32: 8, 64: 8, 128: 3, 256: 1, 512: 2, 768: 4, 1024: 8, 1280: 8, 1792: 16, 0: 0, 1: 0, 5: 0,
    }  # fmt: skip

    @staticmethod
    def nhdr15(o: str, f: dict) -> bytes:
        """A NIfTI-1 header of 348 bytes in the byte order ``o`` from its fields; the floats as bits."""
        d = dict(sizeof=348, dt_text=b"", db=b"", extents=0, serr=0, regular=0x72, dim_info=0, dim=[3, 1, 1, 1, 1, 1, 1, 1], intent=[0, 0, 0],
                 icode=0, dt=2, bitpix=8, sstart=0, pixdim=[0x3F800000] * 8, vox=to_f32bits(352.0), slope=0, inter=0, send=0, scode=0, units=10,
                 cal=[0, 0], sdur=0, toff=0, glmax=0, glmin=0, descrip=b"", aux=b"", q=0, s=0, quat=[0] * 6, srow=[0] * 12, iname=b"", magic=b"n+1\0")  # fmt: skip
        d.update(f)
        return struct.pack(
            o + "i10s18sihBB8h3Ihhhh8I3IhBB2III2i80s24shh6I12I16s4s",
            d["sizeof"], d["dt_text"], d["db"], d["extents"], d["serr"], d["regular"], d["dim_info"], *d["dim"], *d["intent"], d["icode"], d["dt"],
            d["bitpix"], d["sstart"], *d["pixdim"], d["vox"], d["slope"], d["inter"], d["send"], d["scode"], d["units"], *d["cal"], d["sdur"], d["toff"],
            d["glmax"], d["glmin"], d["descrip"], d["aux"], d["q"], d["s"], *d["quat"], *d["srow"], d["iname"], d["magic"],
        )  # fmt: skip

    #: Unit quaternions with rational components: none, a turn about one axis (3-4-5), half turns, a general one
    QUAT15 = ((0.0, 0.0, 0.0), (0.6, 0.0, 0.0), (0.0, 0.6, 0.0), (0.0, 0.0, 0.6), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0),
              (0.0, 0.8, 0.6), (0.5, 0.5, 0.5), (-0.5, 0.5, 0.5), (0.1, 0.7, 0.7), (0.7, 0.7, 0.1), (0.8, 0.8, 0.8))  # fmt: skip

    def geo15(self, r: random.Random) -> tuple[list[float], list[float], list[float]]:
        """Voxel sizes, direction cosines (x, y, z columns) and a centre."""
        _, fl = self.geom12(r)
        return fl[:3], fl[3:12], fl[12:]

    @staticmethod
    def srow15(ext: list[int], sz: list[float], cos: list[float], cen: list[float]) -> list[float]:
        """The voxel-to-RAS matrix's three rows from a geometry (FreeSurfer's centre at half the extent)."""
        out = []
        for i in range(3):
            c = [cos[3 * k + i] * sz[k] for k in range(3)]
            out += [*c, cen[i] - sum(c[k] * ext[k] / 2 for k in range(3))]
        return out

    def fstags15(
        self,
        r: random.Random,
        nf: int,
        ext: list[int],
        geo: tuple[list[float], list[float], list[float]],
    ) -> bytes:
        """FreeSurfer's tags in the NIfTI extension's form (§91's order, some left out; other tags now and then)."""
        tag = lambda t, b: be32(t) + be64(len(b)) + b  # noqa: E731
        sz, cos, cen = geo
        b = b""
        if r.random() < 0.8:
            b += tag(7, be32(r.choice([0, 1, 9, -1])))
        if r.random() < 0.8:
            pe = r.choice([b"ROW\0", b"COL\0", b"UNKNOWN", b"\0"])
            b += tag(
                45,
                fb(self.fbit(r))
                + fb(self.fbit(r))
                + r.choice(DBITS).to_bytes(8, "big")
                + fb(self.fbit(r))
                + pe,
            )
        if r.random() < 0.7:
            v = [*cos, *cen]
            if r.random() < 0.3:
                v[r.randrange(12)] += r.choice([1e-7, 1e-5, 0.01, 1.0])
            b += tag(8, b"".join(fb(to_f32bits(x)) for x in v))
            if r.random() < 0.85:
                sh = (
                    [0.0] * 3
                    if r.random() < 0.8
                    else [r.choice([0.0, 0.01, -0.2]) for _ in range(3)]
                )
                b += tag(
                    9,
                    b"".join(fb(to_f32bits(x)) for x in sh)
                    + b"".join(be32(x) for x in ext)
                    + b"".join(fb(to_f32bits(x)) for x in sz),
                )
        if r.random() < 0.2:
            b += tag(31, r.choice([b"t.xfm\0", b"/no/t.xfm\0", b"\0"]))
        for t in (33, 44):
            if r.random() < 0.12:
                b += tag(t, b"".join(fb(self.fbit(r)) for _ in range(16)))
        if r.random() < 0.3 and nf > 0:
            b += tag(42, b"".join(self.frame_bytes(self.frame(r)[1], True) for _ in range(nf)))
        if r.random() < 0.15:
            _, v, n, fn, ents = self.ctab(r)
            if v != 1:
                b += tag(1, self.ct_bytes(2, n, fn, ents))
        for _ in range(r.choice([0, 0, 1, 2])):
            b += tag(3, r.choice([b"mri_convert a b\0", b"\0", b"x\0"]))
        if r.random() < 0.12:
            b += self.fst_read(r, True)[0]
        if r.random() < 0.9:
            b += tag(-1, b"*")
        return b

    def ext15(
        self,
        r: random.Random,
        o: str,
        nf: int,
        ext: list[int],
        geo: tuple[list[float], list[float], list[float]],
    ) -> bytes:
        """The four extender bytes and the extensions: none, another program's, FreeSurfer's, odd codes and sizes."""
        k = r.random()
        if k < 0.3:
            return b"\0\0\0\0"
        ex = b"\x01\0\0\0" if r.random() < 0.95 else bytes([r.choice([0, 2, 1]), 0, 0, 1])
        i32 = lambda v: struct.pack(o + "i", v)  # noqa: E731
        out = b""
        if k < 0.42:
            text = b"<AFNI_attributes/>".ljust(r.choice([24, 40]), b"\0")
            out += i32(len(text) + 8) + i32(r.choice([4, 6, 2])) + text
        if k < 0.95:
            tags = self.fstags15(r, nf, ext, geo)
            head = (
                b">"
                + struct.pack(">H", r.choice([0, 0, 1, 2, 3, 5]))
                + bytes([r.choice([1, 1, 1, 0, 2])])
            )
            n = len(tags) + 12
            size = n + (-n % 16)
            body = head + tags + b"\0" * (size - n)
            if r.random() < 0.08:
                size = r.choice([0, 8, 12, size + 16, size - 20, -1])
            out += i32(size) + i32(14 if r.random() < 0.95 else r.choice([13, 16, -2, 12])) + body
        else:
            out += i32(r.choice([16, 0, 32])) + i32(r.choice([15, 3, -4, 0, 14])) + b"abcdefgh"
        return ex + out

    def vox15(self, r: random.Random, o: str, dt: int, n: int) -> bytes:
        """``n`` numbers of the type in the byte order: any bytes, or special floats and doubles."""
        size = self.NT15.get(dt, 0)
        if dt in (16, 32) and r.random() < 0.7:
            return b"".join(struct.pack(o + "I", self.fbit(r)) for _ in range(n * size // 4))
        if dt == 64 and r.random() < 0.7:
            return b"".join(
                struct.pack(
                    o + "Q", r.choice(DBITS) if r.random() < 0.3 else f64bits(r.uniform(-300, 300))
                )
                for _ in range(n)
            )
        return r.randbytes(n * size)

    def nii15(self, r: random.Random, pair: bool = False) -> tuple[bytes, bytes, bytes]:
        """A header, what follows it before the voxels (a single file's) and the voxels, in one byte order."""
        o = ">" if r.random() < 1 / 6 else "<"
        w5 = 1 if pair else 8  # a pair has 2 to 4 dimensions
        d0 = r.choices([3, 4, 5, 2, 1, 0, -1, 6, 7, 8], weights=[38, 36, w5, 5, 2, 1, 1, 1, 1, 1])[
            0
        ]
        ext = [r.randint(1, 4), r.randint(1, 3), r.choice([1, 1, 2, 3])]
        nf = r.choice([1, 2, 3]) if d0 >= 4 else 1
        d5 = r.choice([1, 1, 2, 3, 0, -1]) if d0 >= 5 else 1
        if d0 in (1, 2) and r.random() < 0.8:
            ext[d0:] = [1] * (3 - d0)
        dim = [d0, *ext, nf, d5, 1, 1]
        f: dict = {}
        if r.random() < 0.05:
            dim[1], f["glmin"] = r.choice([-1, 0]), ext[0]
        if d0 >= 4 and r.random() < 0.06:
            dim[4] = r.choice([0, 0, -1])
        if r.random() < 0.05:
            dim[r.choice([1, 2, 3])] = r.choice([0, -2])
        if d0 < 4 and r.random() < 0.1:
            dim[4] = r.choice([0, 2])
        dt = r.choices(
            [2, 4, 8, 16, 64, 512, 768, 256, 32, 128, 1024, 1280, 1792, 0, 1, 5],
            weights=[12, 14, 9, 20, 9, 8, 6, 6, 6, 2, 1, 1, 1, 2, 1, 1],
        )[0]
        geo = self.geo15(r)
        sz, cos, cen = geo
        q, s = r.choice([1, 1, 0, 2, 4]), r.choice([1, 1, 0, 0, 2, -1])
        quat = (
            [to_f32bits(x) for x in (*r.choice(self.QUAT15), *cen)]
            if r.random() < 0.85
            else [self.fbit(r) for _ in range(6)]
        )
        srow = self.srow15(ext, sz, cos, cen)
        if r.random() < 0.12:
            srow[r.randrange(12)] += r.choice([1e-5, 0.1, -3.0])
        sb = (
            [to_f32bits(x) for x in srow]
            if r.random() < 0.94
            else [self.fbit(r) for _ in range(12)]
        )
        pix = [
            to_f32bits(r.choice([1.0, -1.0, 0.0])),
            *[to_f32bits(x) for x in sz],
            to_f32bits(r.choice([2.0, 2000.0, 0.0])),
            0x3F800000,
            0,
            0,
        ]
        if r.random() < 0.08:
            pix[r.randrange(5)] = self.fbit(r)
        slope, inter = r.choice([(0, 0), (0, 0), (0x3F800000, 0), (0, to_f32bits(5.0)), (to_f32bits(0.5), to_f32bits(-10.0)), (0x3F800000, to_f32bits(3.0)),
                                 (self.fbit(r), self.fbit(r))])  # fmt: skip
        f.update(
            dim=dim,
            dt=dt,
            bitpix=8 * self.NT15[dt],
            pixdim=pix,
            slope=slope,
            inter=inter,
            q=q,
            s=s,
            quat=quat,
            srow=sb,
        )
        f["units"] = (
            10
            if r.random() < 0.7
            else r.choice([0, 1, 2, 3, 8, 9, 16, 18, 24, 27, 32, 4, 7, 11, 255])
        )
        if r.random() < 0.12:
            f.update(
                scode=r.choice([1, 2, 3, 4, 5, 6, 7, 9]),
                dim_info=r.choice([0, 0x30, 0x10, 0x39]),
                sdur=r.choice([0, 0x3D800000, 0xBF800000]),
            )
        if r.random() < 0.08:
            f["icode"] = 1006
        if r.random() < 0.2:
            f.update(descrip=b"FreeSurfer", aux=b"none", iname=b"n", db=b"d", dt_text=b"t")
        f["magic"] = (
            r.choice([b"ni1\0", b"n+1\0"]) if r.random() < 0.05 else b"ni1\0" if pair else b"n+1\0"
        )
        if r.random() < 0.02:
            f["magic"] = r.choice([b"\0\0\0\0", b"n+2\0"])
        if r.random() < 0.04:
            f["sizeof"] = r.choice([540, 0])
        mid = b"" if pair else self.ext15(r, o, nf * max(d5, 1), ext, geo)
        f["vox"] = to_f32bits(float(0 if pair else 348 + len(mid)))
        if r.random() < 0.07:
            f["vox"] = r.choice(
                [to_f32bits(v) for v in (0.0, 348.0, 352.5, 356.0, -16.0, 1e30, 100000.0)]
                + [0x7FC00000]
            )
        n = (
            max(0, dim[1] if dim[1] > 0 else f.get("glmin", 0))
            * max(0, dim[2])
            * max(0, dim[3])
            * max(1, dim[4] if d0 >= 4 else 1)
            * max(d5, 1)
        )
        v = self.vox15(r, o, dt, n)
        k = r.random()
        if k < 0.06 and v:
            v = v[: r.randrange(len(v))]
        elif k < 0.12:
            v += v[:40]
        return self.nhdr15(o, f), mid, v

    @staticmethod
    def pre15(r: random.Random) -> str:
        s = "+gdiag=10000 " if r.random() < 0.2 else ""
        k = r.random()
        if k < 0.05:
            s += "+env=FS_SKIP_TAGS=1 "
        elif k < 0.11:
            s += "+env=TAG_RAS_XFORM_DEBUG=1 "
        elif k < 0.17:
            s += "+env=VOL_GEOM_THRESH=0.25 "
        return s

    @staticmethod
    def file15(r: random.Random, name: str, data: bytes) -> str:
        """The case's file, compressed when its name ends in ``z`` (now and then not, or cut); a ``Z`` is not one
        (the reader takes such a file as it is)."""
        h = name.encode().hex()
        if r.random() < {"z": 0.94, "Z": 0.15}.get(name[-1], 0.0):
            return f"G{h}:{r.choice([0, 0, 0, 0, 0, 0, 0, r.randint(1, 40)])}:{len(data)}+0:{data.hex()}"
        return f"F{h}:{len(data)}+0:{data.hex()}"

    def inir(self) -> list[Batch]:
        """§97: ``.nii`` files read whole or as a header: every type, scaling, orientation, unit, dimension count and
        extension, in both byte orders, plain and compressed, damaged at times."""
        r = self.rng("inir")
        L = []
        for _ in range(500):
            name = r.choice(
                [
                    "w/a.nii",
                    "w/a.nii",
                    "w/a.nii",
                    "w/a.NII",
                    "w/a.nii.gz",
                    "w/a.nii.gz",
                    "w/a.nii.Z",
                ]
            )
            h, mid, v = self.nii15(r)
            data = h + mid + v
            if r.random() < 0.04:
                data = data[: r.randint(0, 420)]
            t = r.choice([-1, -1, 24]) if name != "w/a.nii.Z" else 24
            q = name + (r.choice(["#0", "#1", "#0:1", "@nii"]) if r.random() < 0.06 else "")
            c = r.random()
            x = f"mrd {t} 1" if c < 0.72 else f"mrh {t} 1" if c < 0.9 else "mri 1"
            L.append(f"{self.pre15(r)}{x} {xs(q.encode())} {self.file15(r, name, data)}")
        return [Batch("inir", "inir", alarm10(L), both=BOTH15, slot=SLOT6)]

    def inip(self) -> list[Batch]:
        """§98: NIfTI-1 pairs read by the names of either file or the stem, whole or as a header."""
        r = self.rng("inip")
        L = []
        for _ in range(300):
            h, _, v = self.nii15(r, pair=True)
            if r.random() < 0.03:
                h = h[: r.randint(0, 347)]
            files = [
                f"F{b'w/a.hdr'.hex()}:{len(h)}+0:{h.hex()}",
                f"F{b'w/a.img'.hex()}:{len(v)}+0:{v.hex()}",
            ]
            if r.random() < 0.05:
                files.pop(r.randrange(2))
            nm = r.choice(["w/a.img", "w/a.img", "w/a.hdr", "w/a"])
            c = r.random()
            # by its own type: without one, an .img name is ANALYZE's to mri_identify when it is no NIfTI pair
            x = f"mrd 20 1 {xs(nm.encode())}" if c < 0.75 else f"mrh 20 1 {xs(nm.encode())}"
            L.append(f"{self.pre15(r)}{x} {','.join(files)}")
        return [Batch("inip", "inip", alarm10(L), both=BOTH15, slot=SLOT6)]

    def irules15(self) -> list[Batch]:
        """Fixed cases of §97 and §98: each data type scaled and not in both byte orders; every dimension count; extents
        past it; ``glmin``; the ico7 shapes; every unit; slice codes; each form alone, both and none; quaternions at the
        edge of their rule; extensions of every code, size and order; the RAS transform's check around its
        threshold; offsets; files cut at each part; the pair's names and missing files."""
        L: list[str] = []
        big = struct.pack

        def add(
            f: dict,
            vox: bytes = b"",
            mid: bytes = b"\0\0\0\0",
            o: str = "<",
            pre: str = "",
            nm: str = "w/a.nii",
            how: str = "mrd 24 1",
            pad: int = 0,
        ) -> None:
            pair = f.get("magic") == b"ni1\0"
            f = dict(f)
            f.setdefault("vox", to_f32bits(0.0 if pair else 348.0 + len(mid)))
            h = self.nhdr15(o, f)
            if pair:
                fs = f"F{b'w/a.hdr'.hex()}:{len(h)}+0:{h.hex()},F{b'w/a.img'.hex()}:{len(vox) + pad}+0:{vox.hex()}"
            else:
                d = h + mid + vox
                fs = f"F{b'w/a.nii'.hex()}:{len(d) + pad}+0:{d.hex()}"
            L.append(f"{pre}{how} {xs(nm.encode())} {fs}")

        P = {"magic": b"ni1\0"}
        ph = {"nm": "w/a.img", "how": "mrd 20 1"}
        one = to_f32bits(1.0)
        for dt, size in self.NT15.items():
            for o in "<>":
                base = {
                    "dim": [4, 2, 2, 1, 2, 1, 1, 1],
                    "dt": dt,
                    "bitpix": 8 * size,
                    "s": 1,
                    "srow": [one, 0, 0, 0, 0, one, 0, 0, 0, 0, one, 0],
                }
                vox = bytes((37 * i + 5) % 256 for i in range(8 * size))
                for sc in ((0, 0), (to_f32bits(0.5), to_f32bits(-3.0))):
                    f = {**base, "slope": sc[0], "inter": sc[1]}
                    add(f, vox, o=o)
                    add({**f, **P}, vox, o=o, **ph)
            add({**base, "slope": 0}, vox, o=o, how="mrh 24 1")
        fv = b"".join(big("<f", v) for v in (1.5, -0.0, float("nan"), float("inf")))
        F = {"dt": 16, "bitpix": 32}
        for sl, it in (
            (0x3F800000, 0),
            (0x3F800000, one),
            (0, one),
            (0x7FC00000, 0),
            (0x7FC12345, 0x7FC54321),
            (0xFF800000, 0x7F800000),
            (0x00000001, 0x80000000),
            (0x80000000, 0),
        ):
            add({"dim": [3, 4, 1, 1, 1, 1, 1, 1], **F, "slope": sl, "inter": it}, fv)
            add(
                {"dim": [3, 4, 1, 1, 1, 1, 1, 1], "dt": 4, "bitpix": 16, "slope": sl, "inter": it},
                bytes(range(8)),
            )
        b8 = bytes(range(1, 121))
        for d0 in range(-1, 10):
            for d in (
                [d0, 2, 3, 2, 2, 1, 1, 1],
                [d0, 2, 3, 2, 2, 2, 1, 1],
                [d0, 2, 1, 1, 1, 1, 1, 1],
            ):
                add({"dim": d}, b8)
                add({"dim": d, **P}, b8, **ph)
        for d in ([1, 2, 0, 0, 1, 1, 1, 1], [2, 2, 2, 0, 1, 1, 1, 1], [1, 2, 2, 2, 1, 1, 1, 1], [3, 2, 2, 2, 0, 1, 1, 1], [4, 2, 2, 2, 0, 1, 1, 1], [4, 2, 2, 2, -1, 1, 1, 1],
                  [5, 2, 2, 1, 2, 0, 1, 1], [5, 2, 2, 1, 0, 3, 1, 1], [5, 2, 2, 1, 1, -2, 1, 1], [3, 2, -1, 2, 1, 1, 1, 1], [3, 2, 0, 2, 1, 1, 1, 1], [3, 0, 2, 2, 1, 1, 1, 1]):  # fmt: skip
            add({"dim": d}, b8)
            add({"dim": d, **P}, b8, **ph)
        for o in "<>":
            for d1 in (-1, 0, -32768):
                add({"dim": [3, d1, 2, 1, 1, 1, 1, 1], "glmin": 3}, b8, o=o)
                add({"dim": [3, d1, 2, 1, 1, 1, 1, 1], "glmin": 3, **P}, b8, o=o, **ph)
        # the ico7 surface: 27,307 x 1 x 6, 163,842 in glmin, and other factors (zeros after the first bytes)
        for d, gl in (
            ([4, 27307, 1, 6, 1, 1, 1, 1], 0),
            ([4, 27307, 1, 6, 2, 1, 1, 1], 0),
            ([4, -1, 1, 1, 1, 1, 1, 1], 163842),
            ([4, 27307, 6, 1, 1, 1, 1, 1], 0),
            ([4, 27307, 1, 6, 0, 1, 1, 1], 0),
        ):
            for ff, size in (({}, 1), (F, 4), ({"dt": 32, "bitpix": 64}, 8)):
                n = 163842 * max(d[4], 1) * size
                add({"dim": d, "glmin": gl, **ff}, b8, pad=n - 120)
                add({"dim": d, "glmin": gl, **ff, **P}, b8, pad=n - 120, **ph)
            add({"dim": d, "glmin": gl}, b8, pad=163842 * max(d[4], 1) - 120, how="mrh 24 1")
        for u in (*range(8), *(2 + 8 * k for k in range(8)), 1 + 16, 3 + 24, 64, 255):
            for nf in (1, 2):
                f = {
                    "dim": [4, 2, 2, 1, nf, 1, 1, 1],
                    "units": u,
                    "s": 1,
                    "srow": [one, 0, 0, one, 0, one, 0, one, 0, 0, one, one],
                    "pixdim": [one, one, one, one, one, 0, 0, 0],
                }
                add(f, b8)
                add({**f, **P}, b8, **ph)
        for c in range(0, 9):
            for di, du in ((0x30, one), (0, one), (0x30, 0)):
                add({"dim": [3, 2, 2, 1, 1, 1, 1, 1], "scode": c, "dim_info": di, "sdur": du}, b8)
        S = [to_f32bits(v) for v in (-2, 0, 0, 10, 0, 0, 3, -20, 0, -1.5, 0, 30)]
        G = {
            "dim": [3, 2, 2, 2, 1, 1, 1, 1],
            "pixdim": [one, to_f32bits(2.0), to_f32bits(1.5), to_f32bits(3.0), one, 0, 0, 0],
        }
        for q in (0, 1, -3):
            for s in (0, 1, 2, -1):
                for p in ("", "+gdiag=10000 "):
                    add(
                        {
                            **G,
                            "q": q,
                            "s": s,
                            "quat": [to_f32bits(v) for v in (0.6, 0, 0, 1, 2, 3)],
                            "srow": S,
                        },
                        b8,
                        pre=p,
                    )
                add(
                    {
                        **G,
                        "q": q,
                        "s": s,
                        "quat": [to_f32bits(v) for v in (0.6, 0, 0, 1, 2, 3)],
                        "srow": S,
                        **P,
                    },
                    b8,
                    **ph,
                )
        near = [0x3F7FFFFF, 0x3F800000, 0x3F800001, 0x3F7FFFFE, 0x3F7FFFFD]
        for qf in (one, 0, 0x80000000, to_f32bits(-1.0), 0x7FC00000, 0xFFC00000):
            for b, c, d in (
                [(to_f32bits(x), to_f32bits(y), to_f32bits(z)) for x, y, z in self.QUAT15]
                + [(n, 0, 0) for n in near]
                + [(0x7FC00000, 0, 0), (0xFFC12345, one, 0), (0x7F800000, 0, 0)]
            ):
                add(
                    {
                        **G,
                        "q": 1,
                        "quat": [b, c, d, one, 0, to_f32bits(-7.0)],
                        "pixdim": [qf, *G["pixdim"][1:]],
                    },
                    b8,
                )
        # extensions
        geo = ([1.0, 1.0, 1.0], [-1.0, 0, 0, 0, 0, -1.0, 0, 1.0, 0], [4.0, 5.0, 6.0])
        sr = [to_f32bits(v) for v in self.srow15([2, 2, 2], *geo)]
        E = {"dim": [3, 2, 2, 2, 1, 1, 1, 1], "s": 1, "srow": sr, "pixdim": [one] * 5 + [0] * 3}
        tag = lambda t, b: be32(t) + be64(len(b)) + b  # noqa: E731

        def fs(
            tags: bytes, it: int = 2, o: str = "<", size: int | None = None, code: int = 14
        ) -> bytes:
            n = len(tags) + 12
            pad = -n % 16
            return (
                b"\x01\0\0\0"
                + big(o + "ii", n + pad if size is None else size, code)
                + b">"
                + big(">H", it)
                + b"\x01"
                + tags
                + b"\0" * pad
            )

        end = tag(-1, b"*")
        for dv in (0.0, 1e-7, 2e-7, 1e-6, 1e-3, 0.2, 0.3):
            for pre in (
                "",
                "+env=TAG_RAS_XFORM_DEBUG=1 ",
                "+gdiag=10000 ",
                "+env=VOL_GEOM_THRESH=0.25 ",
            ):
                v = [*geo[1], geo[2][0] + 0.0, *geo[2][1:]]
                v[0] += dv
                t = (
                    tag(8, b"".join(fb(to_f32bits(x)) for x in v))
                    + tag(9, b"".join(fb(x) for x in (0, 0, 0)) + be32(2) * 3 + fb(one) * 3)
                    + end
                )
                add(E, b8, fs(t), pre=pre)
        for o in "<>":
            for sz, code in (
                (None, 14),
                (None, 4),
                (24, 6),
                (0, 4),
                (4, 6),
                (16, 13),
                (16, 16),
                (16, -2),
                (-8, 4),
                (1000, 4),
                (32, 0),
            ):
                add(E, b8, fs(tag(7, be32(3)) + end, o=o, size=sz, code=code), o=o)
            two = big(o + "ii", 24, 6) + b"0123456789abcdef"
            add(E, b8, b"\x01\0\0\0" + two + fs(tag(7, be32(3)) + end, o=o)[4:], o=o)
            add(E, b8, b"\x01\0\0\0" + two, o=o)
        for x in (b"\x01\0\0\0", b"\x01\x02\x03\x04", b"\x02\0\0\0", b"\0\x01\0\0", b""):
            add({**E, "vox": to_f32bits(352.0)}, b"" if not x else b8, x)
            add({**E, "vox": to_f32bits(352.0), "icode": 1006}, b"" if not x else b8, x)
        for it in (0, 1, 3, 5, 65535):
            add({**E, "icode": 1006}, b8, fs(end, it=it), pre="+gdiag=10000 ")
        sizes = (
            tag(7, be32(9))
            + tag(45, fb(one) + fb(one) + bytes(8) + fb(one) + b"ROW\0")
            + tag(3, b"cmd one\0")
            + end
        )
        whole = (
            self.nhdr15("<", {**E, "vox": to_f32bits(float(348 + len(fs(sizes))))})
            + fs(sizes)
            + b8[:8]
        )
        for n in (
            0,
            4,
            40,
            347,
            348,
            350,
            351,
            352,
            354,
            358,
            360,
            363,
            364,
            370,
            376,
            380,
            400,
            len(whole) - 9,
            len(whole) - 8,
            len(whole) - 1,
            len(whole),
        ):
            L.append(f"mrd 24 1 {xs(b'w/a.nii')} F{b'w/a.nii'.hex()}:{n}+0:{whole[:n].hex()}")
            L.append(f"mrh 24 1 {xs(b'w/a.nii')} F{b'w/a.nii'.hex()}:{n}+0:{whole[:n].hex()}")
            L.append(
                f"mrd 24 1 {xs(b'w/a.nii.gz')} G{b'w/a.nii.gz'.hex()}:0:{n}+0:{whole[:n].hex()}"
            )
        for v in (
            0.0,
            100.0,
            348.0,
            352.9,
            356.0,
            10000.0,
            -1.0,
            -400.0,
            1e19,
            -1e19,
            1e30,
            float("nan"),
            float("inf"),
        ):
            add({**E, "vox": to_f32bits(v)}, b8)
        for nm in (b"w/none.nii", b"d", b"nr", b"w/none.nii.gz", b"w/none", b"w/none.hdr"):
            for t in (24, 20):
                L.append(f"mrd {t} 1 {xs(nm)} -")
        for nm in ("w/a", "w/a.hdr", "w/a.img", "w/a.IMG", "w/a.img.gz"):
            for t in (20, -1):
                add({**G, **P, "s": 1, "srow": S}, b8, nm=nm, how=f"mrd {t} 1")
        h = self.nhdr15("<", {**G, **P})
        L.append(f"mrd 20 1 {xs(b'w/a.img')} F{b'w/a.hdr'.hex()}:348+0:{h.hex()}")
        L.append(f"mrh 20 1 {xs(b'w/a.img')} F{b'w/a.hdr'.hex()}:348+0:{h.hex()}")
        L.append(f"mrd 20 1 {xs(b'w/a.img')} F{b'w/a.img'.hex()}:8+0:{b8[:8].hex()}")
        L.append(
            f"mrd 20 1 {xs(b'w/a.img')} F{b'w/a.hdr'.hex()}:348+0:{h.hex()},F{b'w/a.img'.hex()}:7+0:{b8[:7].hex()}"
        )
        return [Batch("irules15", "irules15", alarm10(L), both=BOTH15, slot=SLOT6)]

    # -- parts 30 and 31 (§134 to §137) and the CMA labels' names (fs.volume §23): volumes read whole with their
    # non-finite voxels removed, the conformed-size checks, the command lines
    #: Non-finite floats: quiet NaNs (a payload, a sign), signalling NaNs, the infinities
    NONF30 = (0x7FC00000, 0x7FC01234, 0xFFC00001, 0x7F800001, 0xFFBFFFFF, 0x7F800000, 0xFF800000)

    def mgh30(self, ext: list[int], nf: int, t: int, vox: bytes, o: dict | None = None) -> bytes:
        """An MGH file with a coronal geometry of 1 mm (or ``o['geo']``: 15 float bits) and no tag."""
        o = o or {}
        b = b"".join(be32(v) for v in (1, *ext, nf, t, 1)) + struct.pack(">h", o.get("ras", 1))
        g = o.get("geo") or [f32bits(v) for v in (1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)]
        b = (b + b"".join(fb(x) for x in g)).ljust(284, b"\0")
        return b + vox + b"".join(fb(f32bits(v)) for v in (2000.0, 0.1745, 30.0, 900.0, 256.0))

    def fvox30(self, r: random.Random, ext: list[int], nf: int) -> list[int]:
        """Float voxels (x fastest) with no, one, one column's or many non-finite values."""
        n = ext[0] * ext[1] * ext[2] * nf
        v = [
            r.choice([0x7F7FFFFF, 1, 0x80000000, 0x007FFFFF])
            if r.random() < 0.08
            else f32bits(r.randint(-4000, 4000) / 8)
            for _ in range(n)
        ]
        k = r.random()
        if k < 0.25:
            v[r.randrange(n)] = r.choice(self.NONF30)
        elif k < 0.5:
            x = r.randrange(ext[0])
            for i in range(x, n, ext[0]):
                if r.random() < 0.5:
                    v[i] = r.choice(self.NONF30)
        elif k < 0.8:
            for i in range(n):
                if r.random() < 0.3:
                    v[i] = r.choice(self.NONF30)
        return v

    def file30(self, r: random.Random, name: str) -> str:
        """A case entry: a volume of bytes, 32-bit integers, shorts or (mostly) floats, MGH, MGZ or NIfTI by its
        name."""
        ext, nf = [r.randint(1, 4), r.randint(1, 3), r.randint(1, 3)], r.choice([1, 1, 2, 3])
        t = r.choice([3, 3, 3, 3, 0, 1, 4])
        n = ext[0] * ext[1] * ext[2] * nf
        if name.endswith((".nii", ".nii.gz")):
            h = self.nhdr15("<", {"dim": [4, *ext, nf, 1, 1, 1], "dt": 16, "bitpix": 32, "vox": to_f32bits(352.0)})  # fmt: skip
            d = h + b"\0\0\0\0" + b"".join(struct.pack("<I", x) for x in self.fvox30(r, ext, nf))
        else:
            v = (
                b"".join(fb(x) for x in self.fvox30(r, ext, nf))
                if t == 3
                else r.randbytes(n * {0: 1, 1: 4, 4: 2}[t])
            )
            d = self.mgh30(ext, nf, t, v)
        return self.file15(r, name, d)

    def irea(self) -> list[Batch]:
        """§134: MRIread (one to three names in one process) and MRIreadEx of volumes with and without non-finite
        voxels, ``FS_LEAVE_NANS``, names with a wildcard, a frame list, a type or of no file."""
        r = self.rng("irea")
        L = []
        for _ in range(400):
            names = r.sample(
                ["w/a.mgh", "w/b.mgz", "w/ab.mgh", "w/B.mgh", "w/c.nii", "w/d.nii.gz"],
                r.randint(1, 3),
            )
            F = ",".join(self.file30(r, n) for n in names)
            p = ""
            k = r.random()
            if k < 0.3:
                p += f"+env=FS_LEAVE_NANS={r.choice(['', '1', '0'])} "
            if r.random() < 0.15:
                p += "+gdiag=10000 "

            def name(names: list[str] = names) -> str:
                k = r.random()
                if k < 0.6:
                    return r.choice(names)
                if k < 0.85:
                    return r.choice(
                        ["w/*.mgh", "w/a*", "w/*", "w/*b.mg?", "w/[ab]*", "w/z*.mgh", "*/b.mgz"]
                    )
                if k < 0.95:
                    return r.choice(names) + r.choice(["#0", "#1", "#0:1", "@mgh", "#5"])
                return r.choice(["w/none.mgh", "w/a?.mgh", "", "w", "*"])

            if r.random() < 0.6:
                q = [xs(name().encode()) for _ in range(r.choice([1, 1, 2, 3]))]
                L.append(f"{p}mrr {r.choice([1, 1, 0])} {len(q)} {' '.join(q)} {F}")
            else:
                L.append(
                    f"{p}mrx {r.choice([1, 1, 0])} {r.choice([-1, 0, 0, 1, 2, 5, -2])} {xs(name().encode())} {F}"
                )
        return [Batch("irea", "irea", alarm10(L), both=BOTH30, slot=SLOT6)]

    def irnn(self) -> list[Batch]:
        """§134: MRIremoveNaNs of a volume made in memory, in place or into a new one: every type, floats and
        complex floats with non-finite values."""
        r = self.rng("irnn")
        L = []
        for _ in range(200):
            e = [r.randint(1, 4), r.randint(1, 3), r.randint(1, 3)]
            nf, t = r.choice([1, 1, 2, 3]), r.choice([3, 3, 3, 3, 7, 7, 6, 0, 1, 2, 4, 10])
            f = [f"V{'/'.join(map(str, e))}/{nf}/{t}/{r.randint(0, 255)}/-/-"]
            if t in (3, 6, 7):
                # a complex voxel is two floats, the real part first
                v = self.fvox30(r, [e[0] * (2 if t == 7 else 1), *e[1:]], nf)
                f.append(f"vox:0:{xs(b''.join(struct.pack('<I', x) for x in v))}")
            if r.random() < 0.6:
                f.append(f"nam:{xs(r.choice([b'a.mgz', b'/data/x y.mgh', b'%d %s', b'']))}")
            p = "+env=FS_LEAVE_NANS=1 " if r.random() < 0.2 else ""
            L.append(f"{p}rnn {r.choice([0, 0, 1])} {' '.join(f)}")
        return [Batch("irnn", "irnn", alarm10(L))]

    def irules30(self) -> list[Batch]:
        """Fixed cases of §134: each non-finite value alone in each corner; the line printed once per process and once
        per volume's count; ``FS_LEAVE_NANS`` unset, empty and set; wildcards that match several files, one, none, a
        folder and a link; frames chosen by MRIreadEx around the volume's; frame counts no memory holds."""
        L = []
        one = f32bits(1.0)
        nm = lambda s: xs(s.encode())  # noqa: E731
        fe = lambda n, d: f"F{n.encode().hex()}:{len(d)}+0:{d.hex()}"  # noqa: E731
        ext = [3, 2, 2]

        def vol(bad: dict[int, int], nf: int = 1) -> bytes:
            v = [one] * (12 * nf)
            for i, x in bad.items():
                v[i] = x
            return self.mgh30(ext, nf, 3, b"".join(fb(x) for x in v))

        for x in self.NONF30:
            for i in (0, 2, 3, 11):
                L.append(f"mrr 1 1 {nm('w/a.mgh')} {fe('w/a.mgh', vol({i: x}))}")
        # the walk's order: x outermost, then y, z, the frame
        many = [
            {5: self.NONF30[0], 1: self.NONF30[5]},
            {6: self.NONF30[0], 3: self.NONF30[0]},
            {9: self.NONF30[1], 3: self.NONF30[6], 12: self.NONF30[0]},
            {12: self.NONF30[0], 6: self.NONF30[0]},
        ]
        for m in many:
            L.append(f"mrr 1 1 {nm('w/a.mgh')} {fe('w/a.mgh', vol(m, 2))}")
        a, b, c = vol(many[0]), vol(many[1]), vol({})
        two = f"{fe('w/a.mgh', a)},{fe('w/b.mgh', b)},{fe('w/c.mgh', c)}"
        for p in ("", "+env=FS_LEAVE_NANS= ", "+env=FS_LEAVE_NANS=0 "):
            for q in (["a", "b"], ["c", "a", "a"], ["b", "none", "a"], ["c", "c"]):
                L.append(f"{p}mrr 1 {len(q)} {' '.join(nm(f'w/{x}.mgh') for x in q)} {two}")
        for q in ("w/*", "w/*.mgh", "w/?.mgh", "w/[bc]*", "w/*c*", "w/x*", "*", "w/*/a.mgh", "w/a.mgh*",
                  "w/*#0", "w/*@mgh", "w/\\*.mgh"):  # fmt: skip
            L.append(f"mrr 1 1 {nm(q)} {two}")
            L.append(f"mrx 1 0 {nm(q)} {two},D{b'w/0'.hex()},L{b'w/1.mgh'.hex()}:{b'b.mgh'.hex()}")
        v3 = vol({3: self.NONF30[0], 14: self.NONF30[4]}, 3)
        for n in (-2, -1, 0, 1, 2, 3, 2147483647):
            L.append(f"mrx 1 {n} {nm('w/a.mgh')} {fe('w/a.mgh', v3)}")
            L.append(f"mrx 1 {n} {nm('w/a.mgh')} {fe('w/a.mgh', vol({}, 3))}")
            L.append(f"mrx 1 {n} {nm('w/a.mgh#1')} {fe('w/a.mgh', v3)}")
        for n in (449657401, 2147483647, 13338408):
            h = self.mgh30([1, 1, 1], n, 3, b"")
            L.append(f"mrr 1 1 {nm('w/a.mgh')} {fe('w/a.mgh', h)}")
        # voxels of other types that hold a non-finite float's bits
        for t, n in ((0, 1), (1, 4), (4, 2)):
            L.append(
                f"mrr 1 1 {nm('w/a.mgh')} {fe('w/a.mgh', self.mgh30(ext, 1, t, (fb(0x7FC00000) * 12)[: 12 * n]))}"
            )
        # complex voxels: a non-finite real part, a non-finite imaginary part
        for i in (0, 1, 22, 23):
            v = [one] * 24
            v[i] = 0x7FC00000
            L.append(
                f"mrr 1 1 {nm('w/a.mgh')} {fe('w/a.mgh', self.mgh30(ext, 1, 7, b''.join(fb(x) for x in v)))}"
            )
        return [Batch("irules30", "irules30", alarm10(L), both=BOTH30, slot=SLOT6)]

    #: Direction cosines (x, y, z columns): coronal (FreeSurfer's), axial, sagittal, coronal flipped, oblique, none
    DIRS31 = (
        (-1, 0, 0, 0, 0, -1, 0, 1, 0),
        (-1, 0, 0, 0, -1, 0, 0, 0, 1),
        (0, 1, 0, 0, 0, -1, 1, 0, 0),
        (1, 0, 0, 0, 0, 1, 0, -1, 0),
        (-0.8, 0.6, 0, 0, 0, -1, 0.6, 0.8, 0),
        (-0.6, 0.8, 0, 0, 0, -1, 0.8, 0.6, 0),
        (0, 0, 0, 0, 0, 0, 0, 0, 0),
    )

    def cnf31(
        self,
        ext: list[int],
        sz: list[int],
        cos: tuple[float, ...],
        ras: int,
        size: int,
    ) -> str:
        f = [*sz, *[to_f32bits(v) for v in cos], size]
        return f"cnf {' '.join(map(str, ext))} {ras} {' '.join(f'{x:08x}' for x in f)}"

    def icnf(self) -> list[Batch]:
        """§136: the three checks of one geometry: extents around 256 and beyond, voxel sizes around 1 mm and any
        bits, every orientation, any size asked for."""
        r = self.rng("icnf")
        L = []
        for _ in range(500):
            ext = [256] * 3
            if r.random() < 0.6:
                for i in range(3):
                    if r.random() < 0.6:
                        ext[i] = r.choice([0, 1, 40, 255, 257, 300, 512, 1000, 16777217, -1, 2147483647])  # fmt: skip
            sz = [0x3F800000] * 3
            k = r.random()
            if k < 0.6:
                sz = [
                    self.fbit(r)
                    if r.random() < 0.15
                    else to_f32bits(r.choice([1.0, 1.00004, 0.99996, 1.00005, 0.99995, 0.5, 0.7, 0.8, 1.2, 2.5, 3.0]))
                    for _ in range(3)
                ]  # fmt: skip
            size = self.fbit(r) if r.random() < 0.15 else to_f32bits(r.choice([1.0, 0.5, 0.7, 0.8, 1.1, 2.0]))  # fmt: skip
            L.append(
                self.cnf31(ext, sz, r.choice(self.DIRS31), r.choice([1, 1, 1, 1, 0, -1]), size)
            )
        return [Batch("icnf", "icnf", alarm3(L))]

    def irules31(self) -> list[Batch]:
        """Fixed cases of §136 (each test of mriConformed failing alone; voxel sizes by single bits around its limits;
        the smallest size in every order; widths around 256 and 281) and of the command lines."""
        L = []
        one, cor = 0x3F800000, self.DIRS31[0]
        for d in self.DIRS31:
            for ras in (1, 0):
                L.append(self.cnf31([256] * 3, [one] * 3, d, ras, one))
        for i in range(3):
            for v in (255, 257):
                e = [256] * 3
                e[i] = v
                L.append(self.cnf31(e, [one] * 3, cor, 1, one))
            # the float neighbours of 1.00005 and 0.99995
            for lim in (1.00005, 0.99995):
                for j in range(-3, 4):
                    s = [one] * 3
                    s[i] = to_f32bits(lim) + j
                    L.append(self.cnf31([256] * 3, s, cor, 1, one))
        sizes = [to_f32bits(v) for v in (1.0, 2.0, 3.0)]
        for p in ((0, 1, 2), (0, 2, 1), (1, 0, 2), (1, 2, 0), (2, 0, 1), (2, 1, 0), (0, 0, 1), (1, 1, 0), (0, 1, 1), (1, 0, 0)):  # fmt: skip
            L.append(self.cnf31([200, 180, 90], [sizes[k] for k in p], cor, 1, sizes[1]))
        nan = 0x7FC00000
        for i in range(3):
            for x in (nan, 0x7FA00001, 0xFFC00000, 0, 0x80000000, 0x7F800000, 0xBF800000, 1):
                s = [one, to_f32bits(1.5), to_f32bits(2.0)]
                s[i] = x
                L.append(self.cnf31([100, 90, 80], s, cor, 1, one))
        for w in (255, 256, 257, 280, 281, 282, 300, 1000):
            L.append(self.cnf31([w, 10, 10], [one] * 3, cor, 1, one))
        for z in (0.5, 0.7, 1.1, 0.91, 0.911, 0.0, -1.0, 1e-10):
            L.append(self.cnf31([256, 256, 128], [one, one, to_f32bits(2.5)], cor, 1, to_f32bits(z)))  # fmt: skip
        L.append(self.cnf31([256] * 3, [one] * 3, cor, 1, nan))
        for n in (0, 1, 2, 3, 999, 1000, 1001):
            L.append(f"acl {n} {xs(b'mri_convert -n ')}")
        for a, b in (
            (b"", b""),
            (b"x" * 3000, b""),
            (b"a\0b", b"c"),
            (b"", b"\0z"),
            (b"caf\xc3\xa9 ", b"\n"),
        ):
            L.append(f"acl 2 {xs(a)} {xs(b)}")
        return [Batch("irules31", "irules31", alarm3(L), both="FS-842")]

    def icma(self) -> list[Batch]:
        """fs.volume's §23: the name of every label from -512 to 8,191, and at the ends of ``int``."""
        L = [f"cma {a} {a + 511}" for a in range(-512, 8192, 512)]
        L += ["cma 2147483640 2147483647", "cma -2147483648 -2147483640", "cma 1000000 1000003"]
        return [Batch("icma", "icma", alarm3(L))]

    # -- part 16 (§101 to §103): ANALYZE volumes read and written
    #: The data types' sizes in bytes: the seven FreeSurfer reads, then ones it refuses
    AT16: ClassVar[dict[int, int]] = {
        2: 1, 4: 2, 8: 4, 16: 4, 64: 8, 512: 2, 768: 4, 0: 0, 1: 0, 32: 8, 128: 3, 256: 1, 1536: 16, -4: 0,
    }  # fmt: skip

    @staticmethod
    def ahdr16(o: str, f: dict) -> bytes:
        """An ANALYZE 7.5 header of 348 bytes in the byte order ``o`` from its fields; the floats as bits."""
        d = dict(sizeof=348, dt_text=b"", db=b"", extents=0, serr=0, regular=b"r", hkey=b"\0", dim=[4, 1, 1, 1, 1, 0, 0, 0], vu=b"", cu=b"",
                 dt=2, bitpix=8, pixdim=[0, 0x3F800000, 0x3F800000, 0x3F800000, 0, 0, 0, 0], vox=0, scale=0, fun=[0] * 4, glmax=0, glmin=0,
                 descrip=b"", aux=b"", orient=0, orig=[0] * 5, tail=[0] * 8)  # fmt: skip
        d.update(f)
        return struct.pack(
            o + "i10s18sihcc8h4s8s4h8I6I4i80s24sb5h53s8i",
            d["sizeof"], d["dt_text"], d["db"], d["extents"], d["serr"], d["regular"], d["hkey"], *d["dim"], d["vu"], d["cu"], 0, d["dt"], d["bitpix"], 0,
            *d["pixdim"], d["vox"], d["scale"], *d["fun"], 0, 0, d["glmax"], d["glmin"], d["descrip"], d["aux"], d["orient"], *d["orig"], b"", *d["tail"],
        )  # fmt: skip

    @staticmethod
    def mat16(rows: int, cols: int, vals: list[float], name: bytes = b"M", o: str = "<") -> bytes:
        """A MATLAB version 4 file of one real matrix of doubles, given row by row."""
        body = b"".join(
            struct.pack(o + "d", vals[i * cols + j]) for j in range(cols) for i in range(rows)
        )
        t = 0 if o == "<" else 1000
        return struct.pack(o + "5i", t, rows, cols, 0, len(name) + 1) + name + b"\0" + body

    def v2r16(self, r: random.Random, ext: list[int]) -> list[float]:
        """A 1-based voxel-to-RAS matrix as SPM stores it (16 numbers, row by row)."""
        sz, cos, cen = self.geo15(r)
        s = self.srow15(ext, sz, cos, cen)
        out = []
        for i in range(3):
            c = s[4 * i : 4 * i + 3]
            out += [*c, s[4 * i + 3] - sum(c)]
        return [*out, 0.0, 0.0, 0.0, 1.0]

    def ana16(self, r: random.Random) -> tuple[bytes, list[int], int, int, str]:
        """A header, its extents, its frames, its data type and its byte order; odd fields at times."""
        o = ">" if r.random() < 0.25 else "<"
        ext = [r.randint(1, 4), r.randint(1, 3), r.choice([1, 1, 2, 3])]
        nf = r.choice([1, 1, 2, 3])
        dt = r.choice([2, 4, 8, 16, 16, 64, 512, 768]) if r.random() < 0.94 else r.choice([0, 1, 32, 128, 256, 1536, -4])  # fmt: skip
        dim = [4, *ext, nf, *(r.choice([[0, 0, 0], [1, 1, 1], [2, 258, -1]]))]
        if r.random() < 0.08:
            dim[4] = r.choice([0, 0, -1])
        if r.random() < 0.05:
            dim[r.choice([1, 2, 3])] = r.choice([0, -1])
        sz = [r.choice([1.0, 1.0, 0.5, 2.0, -1.0, -3.0, 1.25]) for _ in range(3)]
        pix = [
            0,
            *[to_f32bits(x) for x in sz],
            to_f32bits(r.choice([0.0, 2.0, 0.72, 1.0])),
            0,
            0,
            0,
        ]
        if r.random() < 0.1:
            pix[r.randint(1, 4)] = self.fbit(r)
        f: dict = {
            "dim": dim,
            "dt": dt,
            "bitpix": 8 * self.AT16[dt],
            "pixdim": pix,
            "orient": r.choice([0, 0, 0, 1, 2, 3, 4, 5, -1])
            if r.random() < 0.95
            else r.choice([6, 9, -2, 127, 120]),
            "scale": r.choice(
                [0, 0x3F800000, 0x3F800000, to_f32bits(2.5), to_f32bits(0.5), to_f32bits(-1.0)]
            )
            if r.random() < 0.85
            else r.choice(
                [
                    self.fbit(r),
                    0x3F800001,
                    0x3F800002,
                    0x3F7FFFFF,
                    0x34000000,
                    0x34000001,
                    0x7FC00000,
                    0x7F800000,
                ]
            ),
            "vox": 0
            if r.random() < 0.85
            else r.choice(
                [to_f32bits(v) for v in (4.0, 7.9, -4.0, 1e20, 3e9, 1000.0)]
                + [0x7FC00000, 0x80000000]
            ),
        }
        if r.random() < 0.3:
            f.update(
                dt_text=b"t" * 10,
                db=b"d" * 18,
                extents=16384,
                vu=b"mm",
                cu=b"cal",
                descrip=b"spm - 3D normalized",
                aux=b"none",
                orig=[1, 2, 3, 0, 0],
                glmax=255,
                glmin=-1,
            )
        if r.random() < 0.06:
            f["sizeof"] = r.choice([0, 349, 540])
        return self.ahdr16(o, f), ext, nf, dt, o

    def avox16(self, r: random.Random, o: str, dt: int, n: int) -> bytes:
        """``n`` voxels of the type: any bytes, or special floats and doubles."""
        size = self.AT16.get(dt, 0)
        if dt == 16 and r.random() < 0.8:
            return b"".join(struct.pack(o + "I", self.fbit(r)) for _ in range(n))
        if dt == 64 and r.random() < 0.8:
            return b"".join(
                struct.pack(
                    o + "Q", r.choice(DBITS) if r.random() < 0.3 else f64bits(r.uniform(-300, 300))
                )
                for _ in range(n)
            )
        return r.randbytes(n * size)

    def matfile16(self, r: random.Random, ext: list[int]) -> bytes:
        """A ``.mat`` beside an ANALYZE volume: SPM's matrix, another shape, or no MATLAB file."""
        k = r.random()
        if k < 0.7:
            return self.mat16(4, 4, self.v2r16(r, ext), o=r.choice("<<>"))
        if k < 0.85:
            rows, cols = r.choice([(3, 4), (5, 4), (4, 4)])
            return self.mat16(rows, cols, [r.randint(-9, 9) / 2 for _ in range(rows * cols)])
        if k < 0.92:
            rows, cols = r.choice([(4, 3), (2, 4), (1, 1), (1, 4)])
            return self.mat16(rows, cols, [1.0] * (rows * cols))
        return r.choice([b"", b"not matlab", self.mat16(4, 4, [1.0] * 16)[:60]])

    @staticmethod
    def pre16(r: random.Random) -> str:
        """``DIAG_INFO`` or ``DIAG_SHOW``, and the ANALYZE reader's two switches."""
        k = r.random()
        s = "+gdiag=10000 " if k < 0.12 else "+gdiag=40 " if k < 0.18 else ""
        if r.random() < 0.06:
            s += "+env=ATROPHY_SIMULATOR=1 "
        if r.random() < 0.08:
            s += f"+env=FS_ANALYZE_NO_RESCALE={r.choice(['1', ''])} "
        return s

    SPM16 = ("0", "1", "\v1", "2", "-1", "2x", "+2", "99999999999", "abc", "")

    def iana(self) -> list[Batch]:
        """§101: ANALYZE pairs read by the image's name, the stem or another ending, whole or as a header, with a
        ``.mat`` beside them at times; SPM series of numbered pairs."""
        r = self.rng("iana")
        L = []
        fe = lambda n, d: f"F{n.encode().hex()}:{len(d)}+0:{d.hex()}"  # noqa: E731
        for _ in range(600):
            h, ext, nf, dt, o = self.ana16(r)
            n = ext[0] * ext[1] * ext[2]
            p = self.pre16(r)
            series = r.random() < 0.25
            files = []
            if not series:
                if r.random() < 0.03:
                    h = h[: r.choice([0, 100, 347])]
                v = self.avox16(r, o, dt, n * nf)
                k = r.random()
                v = v[: r.randrange(len(v))] if k < 0.05 and v else v + v[:8] if k < 0.1 else v
                files = [fe("w/a.hdr", h), fe("w/a.img", v)]
                if r.random() < 0.4:
                    files.append(fe("w/a.mat", self.matfile16(r, ext)))
                if r.random() < 0.05:
                    files.pop(r.randrange(2))
                nm = r.choice(["w/a.img"] * 8 + ["w/a", "w/a", "w/a.hdr", "w/a.IMG", "w/a.img#0", "w/a.img#1", "w/a.img@analyze", "w/a.img@img"])  # fmt: skip
                if r.random() < 0.08:
                    p += f"+env=SPM_START_FRAME={r.choice(self.SPM16)} "
                if r.random() < 0.05:
                    p += f"+zpi={r.choice([-1, 0, 3])} "
            else:
                pad = r.choice([0, 1, 2, 3, 3, 4])
                start = r.choice([1, 1, 1, 0, 2])
                for i in range(start, start + nf):
                    s = f"w/a{i:0{pad}d}" if pad else f"w/a{i}"
                    files.append(fe(s + ".img", self.avox16(r, o, dt, n)))
                    if i == start or r.random() < 0.5:
                        files.append(fe(s + ".hdr", h))
                    if i == start and r.random() < 0.4:
                        files.append(fe(s + ".mat", self.matfile16(r, ext)))
                p += f"+zpi={pad} "
                if start != 1:
                    p += f"+env=SPM_START_FRAME={start} "
                elif r.random() < 0.15:
                    p += f"+env=SPM_START_FRAME={r.choice(self.SPM16)} "
                nm = r.choice(["w/a", "w/a", "w/a", "w/a", "w/a", "w/a001.img"])
            t = r.choice([-1, 2, 16]) if nm.endswith(".img") else r.choice([2, 2, 2, 16, -1])
            c = r.random()
            x = f"mrd {t} 1" if c < 0.8 else f"mrh {t} 1"
            L.append(f"{p}{x} {xs(nm.encode())} {','.join(files) or '-'}")
        return [Batch("iana", "iana", alarm10(L), both=BOTH16, slot=SLOT6)]

    def ianw(self) -> list[Batch]:
        """§102: MRIwriteType as ANALYZE (2: one pair or a numbered series) and ANALYZE 4D (16), and MRIwrite's choice
        for a new ``.img`` name (part 14's kinds of volumes)."""
        r = self.rng("ianw")
        L = []
        for _ in range(400):
            nm = r.choice(["w/o.img"] * 5 + ["w/o", "w/o", "w/o", "w/O.IMG", "w/o.hdr", "w/no/o.img", "w/a.b.img", "ro/o.img"])  # fmt: skip
            p = self.pre16(r).split("+env")[0]
            if r.random() < 0.5:
                p += f"+zpo={r.choice([-1, -1, 0, 1, 2, 3, 4])} "
            v = self.nvol14(r, types=(0, 0, 4, 4, 10, 1, 2, 3, 3, 3))
            L.append(f"{p}mwx {r.choice([2, 2, 2, 16, 16])} -1 {xs(nm.encode())} - {v}")
        return [Batch("ianw", "ianw", alarm10(L), both=BOTH16)]

    def irules16(self) -> list[Batch]:
        """Fixed cases of §101 and §102: every data type in both byte orders with every kind of scale factor; one column
        or one row beside a file of another length; every orientation code; ``.mat`` files of every shape; start frames
        and paddings; voxel offsets; missing files; headers of the NIfTI forms; writers' names, extents around 32,768,
        types, orientations, origins and value ranges at their edges."""
        L = []
        nm = lambda s: xs(s.encode())  # noqa: E731
        fe = lambda n, d: f"F{n.encode().hex()}:{len(d)}+0:{d.hex()}"  # noqa: E731
        vx = lambda o, dt, vals: b"".join(struct.pack(o + {2: "B", 4: "h", 8: "i", 16: "f", 64: "d", 512: "H", 768: "I"}[dt], x) for x in vals)  # noqa: E731  # fmt: skip

        def add(
            f: dict,
            v: bytes,
            o: str = "<",
            pre: str = "",
            how: str = "mrd 2 1",
            name: str = "w/a.img",
            more: str = "",
            hdr: bytes | None = None,
        ) -> None:
            h = self.ahdr16(o, f) if hdr is None else hdr
            L.append(
                f"{pre}{how} {nm(name)} {fe('w/a.hdr', h)},{fe('w/a.img', v)}{',' + more if more else ''}"
            )

        def fd(ext: tuple[int, ...], nf: int, dt: int, **k) -> dict:
            return {"dim": [4, *ext, nf, 0, 0, 0], "dt": dt, "bitpix": 8 * self.AT16[dt], **k}

        fl = to_f32bits
        for dt in (2, 4, 8, 16, 64, 512, 768):
            top = {2: 255, 4: -32768, 8: -(2**31), 16: 3.5, 64: 1e-50, 512: 65535, 768: 2**32 - 1}[dt]  # fmt: skip
            vals = [1, 2, 3, 4, 5, 6, 7, top, 9, 10, 11, 12]
            for o in "<>":
                for sc in (0, 0x3F800000, fl(2.5)):
                    add(fd((3, 2, 1), 2, dt, scale=sc), vx(o, dt, vals), o)
        v6 = vx("<", 4, [1, -2, 3, -4, 5, -6])
        for sc in (0x3F800001, 0x3F800002, 0x3F7FFFFE, 0x3F7FFFFF, 0x34000000, 0x34000001, 0xB4000001, 0x80000000, 0xBF800000, 0x7F800000, 0xFF800000, 0x7FC00000, 0x7F7FFFFF, 1):  # fmt: skip
            add(fd((3, 2, 1), 1, 4, scale=sc), v6)
        for e in ("+env=FS_ANALYZE_NO_RESCALE=1 ", "+env=FS_ANALYZE_NO_RESCALE= ", "+env=ATROPHY_SIMULATOR=1 "):  # fmt: skip
            for dt in (4, 16, 64):
                add(fd((3, 2, 1), 1, dt, scale=fl(2.0)), vx("<", dt, [1, 2, 3, 4, 5, 6]), pre=e)
        for dt in (0, 1, 32, 128, 256, 1536, -4, 3):
            add({"dim": [4, 3, 2, 1, 1, 0, 0, 0], "dt": dt}, v6)
        # one column or one row: the file's own length
        for ext in ((1, 6, 1), (6, 1, 1), (1, 1, 6), (1, 1, 1)):
            for n in (0, 5, 6, 7, 12):
                add(fd(ext, 1, 4), vx("<", 4, list(range(n))))
        add(fd((1, 6, 1), 2, 2), bytes(5))
        # the orientation codes, on voxel sizes of either sign
        for c in (-1, 0, 1, 2, 3, 4, 5, 6, -2, 127, -128):
            for z in (1.5, -1.5):
                add(fd((3, 2, 1), 1, 4, orient=c, pixdim=[0, fl(z), fl(2.0), fl(3.0), fl(2.0), 0, 0, 0]), v6)  # fmt: skip
                L.append(L[-1].replace("mrd 2", "mrh 2"))
        for i in range(1, 5):
            for x in (0, 0x80000000, 0x7FC00000, 0xFFA00001, 0x7F800000, 1, 0xBF800000):
                pix = [0, fl(1.0), fl(1.0), fl(1.0), fl(2.0), 0, 0, 0]
                pix[i] = x
                add(fd((3, 2, 1), 1, 4, pixdim=pix), v6)
        # the .mat files
        m = [-1.5, 0, 0, 10, 0, 2, 0, -20, 0, 0, 3, 30, 0, 0, 0, 1]
        for rows, cols, vals in ((4, 4, m), (3, 4, m[:12]), (5, 4, [*m, 1, 2, 3, 4]), (4, 3, m[:12]), (2, 4, m[:8]), (1, 4, m[:4]), (1, 1, [2.0]), (4, 5, [*m, 1, 1, 1, 1]), (0, 4, [])):  # fmt: skip
            mf = fe("w/a.mat", self.mat16(rows, cols, [float(x) for x in vals]))
            add(fd((3, 2, 1), 1, 4), v6, more=mf)
            add(fd((3, 2, 1), 1, 4), v6, more=mf, how="mrh 2 1")
        for bad in (b"", b"x" * 100, self.mat16(4, 4, [float(x) for x in m])[:50]):
            for c in (0, -1):
                add(fd((3, 2, 1), 1, 4, orient=c), v6, more=fe("w/a.mat", bad))
        add(fd((3, 2, 1), 1, 4), v6, more=f"D{b'w/a.mat'.hex()}")
        # voxel offsets
        v12 = vx("<", 4, list(range(12)))
        for x in (0.0, 2.0, 3.9, 4.0, 12.0, 14.0, 100.0, -2.0, -0.5, 3e9, -3e9, 2147483520.0):
            add(fd((3, 2, 1), 1, 4, vox=fl(x)), v12)
        for x in (0x7FC00000, 0x7F800000, 0xFF800000):
            add(fd((3, 2, 1), 1, 4, vox=x), v12)
        # frames, extents
        for f4 in (-1, 0, 1, 2, 3, 4):
            add({**fd((3, 2, 1), 1, 4), "dim": [4, 3, 2, 1, f4, 0, 0, 0]}, vx("<", 4, list(range(18))))  # fmt: skip
        for i in (1, 2, 3):
            for x in (0, -1, -300):
                d = [4, 3, 2, 2, 1, 0, 0, 0]
                d[i] = x
                add({**fd((3, 2, 2), 1, 4), "dim": d}, v12)
        # the header's length, magic and byte order
        h = self.ahdr16("<", fd((3, 2, 1), 1, 4))
        for n in (0, 1, 4, 40, 42, 70, 71, 252, 347, 348, 400):
            add({}, v6, hdr=h[:n].ljust(n, b"\0"))
        for mg in (b"ni1\0", b"n+1\0", b"ni2\0", b"ni0\0", b"nix\0", b"ni1a", b"n-1\0", b"\0i1\0"):
            add({}, v6, hdr=h[:344] + mg)
            add({}, v6, hdr=h[:344] + mg, how="mrd 16 1")
        for s in (0, 347, 349, 540, 1543569408, -1):
            for o in "<>":
                add({**fd((3, 2, 1), 1, 4), "sizeof": s}, vx(o, 4, [1, -2, 3, -4, 5, -6]), o)
        # names and missing files
        hf, vf = fe("w/a.hdr", h), fe("w/a.img", v6)
        for q in ("w/a.img", "w/a", "w/a.hdr", "w/a.IMG", "w/a.img#0", "w/a.img#1", "w/a.img@analyze", "w/a.img@analyze4d", "w/a.img@img", "w/a.img.img", "w/.img", ".img", "w/a.", "w/none.img"):  # fmt: skip
            for t in (-1, 2, 16):
                L.append(f"mrd {t} 1 {nm(q)} {hf},{vf}")
        for files in (hf, vf, f"{hf},D{b'w/a.img'.hex()}", f"{hf},U{vf[1:]}", f"U{hf[1:]},{vf}", f"{vf},{fe('w/a.nii', b'n' * 400)}", f"{vf},{fe('w/a.nii.gz', b'n' * 400)}", f"{vf},G{b'w/a.hdr.gz'.hex()}:0:348+0:{h.hex()}"):  # fmt: skip
            L.append(f"mrd 2 1 {nm('w/a.img')} {files}")
            L.append(f"mrh 2 1 {nm('w/a.img')} {files}")
        # SPM series: the paddings, the start frame, gaps, other lengths, a NIfTI-1 pair a frame
        for pad in (0, 1, 3, 5):
            for start in (0, 1, 9):
                fs = ",".join(
                    f"{fe(f'w/s{i:0{pad}d}.hdr', h)},{fe(f'w/s{i:0{pad}d}.img', vx('<', 4, [i] * 6))}"
                    for i in range(start, start + 3)
                )
                L.append(f"+zpi={pad} +env=SPM_START_FRAME={start} mrd 2 1 {nm('w/s')} {fs}")
                L.append(f"+zpi={pad} mrh 2 1 {nm('w/s')} {fs}")
        s3 = [f"{fe(f'w/s{i:03d}.hdr', h)},{fe(f'w/s{i:03d}.img', v6)}" for i in (1, 2, 3)]
        for e in self.SPM16:
            L.append(f"+zpi=3 +env=SPM_START_FRAME={e} mrd 2 1 {nm('w/s')} {','.join(s3)}")
            L.append(f"+env=SPM_START_FRAME={e} mrd 2 1 {nm('w/a.img')} {hf},{vf}")
        L.append(f"+zpi=3 +env=SPM_START_FRAME=-1 mrd 2 1 {nm('w/s')} {fe('w/s-01.hdr', h)},{fe('w/s-01.img', v6)},{fe('w/s000.img', v6)}")  # fmt: skip
        L.append(f"+zpi=3 mrd 2 1 {nm('w/s')} {s3[0]},{s3[2]}")
        L.append(f"+zpi=3 mrd 2 1 {nm('w/s')} {s3[0]},{fe('w/s002.img', v6[:6])}")
        L.append(f"+zpi=3 mrd 2 1 {nm('w/s')} {s3[0]},D{b'w/s002.img'.hex()}")
        L.append(f"+zpi=3 mrd 2 1 {nm('w/a.img')} {hf},{vf}")
        nh = self.nhdr15("<", {"dim": [3, 3, 2, 1, 1, 1, 1, 1], "dt": 4, "bitpix": 16, "vox": 0, "magic": b"ni1\0", "s": 1, "srow": [fl(x) for x in (0, 2, 0, 5, 1, 0, 0, 6, 0, 0, 3, 7)]})  # fmt: skip
        for n in (1, 2):
            fs = ",".join(f"{fe(f'w/s{i:03d}.hdr', nh)},{fe(f'w/s{i:03d}.img', v6)}" for i in range(1, n + 1))  # fmt: skip
            L.append(f"+zpi=3 mrd 2 1 {nm('w/s')} {fs}")
        L.append(f"+zpi=3 mrd 2 1 {nm('w/s')} {fe('w/s001.hdr', nh)},{fe('w/s001.img', v6)},{fe('w/s002.img', v6)}")  # fmt: skip
        for k in (900, 994, 995, 996, 1000):
            L.append(f"mrd 2 1 {nm('w/' + 'q' * (k - 2) + '.img')} -")
        for k in (980, 991, 992, 993, 996):
            L.append(f"+zpi=3 mrd 2 1 {nm('w/' + 'q' * (k - 2))} -")
        # a series of one file whose header has several frames, of more files than its header's frames; one column
        for ext, nf, files in (((3, 2, 1), 2, 1), ((3, 2, 1), 0, 1), ((3, 2, 1), 5, 2), ((1, 6, 1), 1, 1), ((1, 6, 1), 1, 2), ((6, 1, 1), 1, 3)):  # fmt: skip
            hh = self.ahdr16("<", fd(ext, nf, 4))
            fs = ",".join(f"{fe(f'w/s{i:03d}.hdr', hh)},{fe(f'w/s{i:03d}.img', v6)}" for i in range(1, files + 1))  # fmt: skip
            L.append(f"+zpi=3 mrd 2 1 {nm('w/s')} {fs}")
            L.append(f"+zpi=3 mrh 2 1 {nm('w/s')} {fs}")
        # a series of pairs whose first header is a pair's by its magic and does not read (FS-651)
        for mg in (b"ni2\0", b"ni1\0"):
            hh = nh[:344] + mg if mg == b"ni2\0" else nh[:70] + b"\x01\0" + nh[72:]
            fs = ",".join(f"{fe(f'w/s{i:03d}.hdr', hh)},{fe(f'w/s{i:03d}.img', v6)}" for i in (1, 2))  # fmt: skip
            L.append(f"+zpi=3 mrd 2 1 {nm('w/s')} {fs}")
        # the fields the reader does not look at: the dimension count, the bits of a voxel
        for d0 in (3, 0, -1, 7, 1024):
            add({**fd((3, 2, 1), 1, 4), "dim": [d0, 3, 2, 1, 1, 0, 0, 0]}, v6)
        for bp in (0, 8, 32, -16):
            add({**fd((3, 2, 1), 1, 4), "bitpix": bp}, v6)
        # -- the writers
        V = "V3/2/2/2/4/1/-/-"
        for t in (2, 16):
            for q in ("w/o.img", "w/o", ".img", "w/.img", "w/o.IMG", "w/o.img.gz", "w/o.hdr", "w/a.b.img", "w/a.b", "w/no/o.img", "ro/o.img", "w/s.img"):  # fmt: skip
                L.append(f"+zpo=-1 mwx {t} -1 {nm(q)} {'D' + b'w/s.img'.hex() if q == 'w/s.img' else '-'} {V}")  # fmt: skip
            for ty in (0, 1, 2, 3, 4, 5, 6, 7, 9, 10):
                L.append(f"mwx {t} -1 {nm('w/o.img')} - V3/2/2/2/{ty if ty not in (5, 6, 9) else 0}/1/-/-{f' typ:{ty}' if ty in (5, 6, 9) else ''}")  # fmt: skip
            for e in ("32767/1/1/1", "32768/1/1/1", "32769/1/1/1", "1/32768/1/1", "1/32769/1/1", "1/1/32768/1", "1/1/32769/1", "1/1/1/32768", "1/1/1/32769", "0/2/2/1", "2/2/2/0"):  # fmt: skip
                L.append(f"mwx {t} -1 {nm('w/o.img')} - V{e}/0/1/-/-")
            L.append(f"mwx {t} -1 {nm('w/o.img')} - H3/2/2/1/4/1/-/-")
            # float ranges for glmin and glmax
            for vals in ((-1.5, 2.5), (3e9, 5e9), (-3e9, -1.0), (float("nan"), 1.0), (1.0, float("nan")), (float("-inf"), float("inf")), (2147483520.0, 0.0)):  # fmt: skip
                b = b"".join(struct.pack("<f", x) for x in vals)
                L.append(f"mwx {t} -1 {nm('w/o.img')} - V2/1/1/1/3/1/-/- vox:0:{xs(b)}")
            lg = b"".join(struct.pack("<q", x) for x in (1, -2, 2**31, -(2**40), 7, 8))
            L.append(f"mwx {t} -1 {nm('w/o.img')} - V3/2/1/1/2/1/-/- vox:0:{xs(lg)}")
            # every orientation of whole axes (48), one oblique, one singular; the origins
            for p in ((0, 1, 2), (0, 2, 1), (1, 0, 2), (1, 2, 0), (2, 0, 1), (2, 1, 0)):
                for s in range(8):
                    c = [0.0] * 9
                    for k in range(3):
                        c[3 * k + p[k]] = -1.0 if s >> k & 1 else 1.0
                    g = [1.0, 2.0, 3.0, *c, 5.0, -6.0, 7.0]
                    L.append(f"mwx {t} -1 {nm('w/o.img')} - V3/2/2/1/0/1/-/- geo:{','.join(f'{fl(x):08x}' for x in g)}")  # fmt: skip
            for g in (
                [1, 1, 1, 0.8, 0.6, 0, -0.6, 0.8, 0, 0, 0, 1, 0, 0, 0],
                [1, 1, 1, 1, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0],
                [0, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0],
                [-2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                [0.001, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 40, 0, 0],
                [1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 1e30, -40000, 32768.5],
                [1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0.5, 1.5, -0.5],
            ):
                L.append(f"mwx {t} -1 {nm('w/o.img')} - V3/2/2/1/0/1/-/- geo:{','.join(f'{fl(float(x)):08x}' for x in g)}")  # fmt: skip
        for pad in (-2, -1, 0, 1, 2, 3, 6):
            L.append(f"+zpo={pad} mwx 2 -1 {nm('w/o')} - V2/2/1/3/3/9/-/-")
            L.append(f"+zpo={pad} mwx 16 -1 {nm('w/o.img')} - V2/2/1/3/3/9/-/-")
        full = f"L{b'w/o.img'.hex()}:{b'/dev/full'.hex()}"
        for t in (2, 16):
            L.append(f"mwx {t} -1 {nm('w/o.img')} {full} {V}")
            L.append(f"mwx {t} -1 {nm('w/o.img')} L{b'w/o.hdr'.hex()}:{b'/dev/full'.hex()} {V}")
            L.append(f"mwx {t} -1 {nm('w/o.img')} D{b'w/o.hdr'.hex()} {V}")
            L.append(f"mwx {t} -1 {nm('w/o.img')} D{b'w/o.mat'.hex()} {V}")
        for i in (-1, 0):
            L.append(f"mwr 0 {i} {nm('w/o.img')} - {V}")
        for k in (1019, 1020, 1024):
            L.append(f"mwx 2 -1 {nm('w/' + 'q' * (k - 6) + '.img')} - {V}")
            L.append(f"mwx 16 -1 {nm('w/' + 'q' * (k - 6) + '.img')} - {V}")
        return [Batch("irules16", "irules16", alarm10(L), both=BOTH16, slot=SLOT6)]

    # -- part 33 (§142, §143): GCA morphs read as volumes
    @staticmethod
    def mtag33(bits: list[int]) -> bytes:
        """A matrix tag of its own (§12): the tag number 0, the length 1,600, the text."""
        return be32(0) + be64(1600) + matrix_text(bits).ljust(1600, b"\0")[:1600]

    def geo33(self, ext: list[int], sz: list[float], cos: list[float], cen: list[float], valid: int = 1) -> bytes:  # fmt: skip
        """A geometry block without shears (tag 10's half)."""
        fl = [to_f32bits(x) for x in (*sz, *cos, *cen)] + [0, 0, 0]
        return self.geom_bytes([valid, *ext], fl, b"/data/orig.mgz".ljust(512, b"\0"), False, True)

    @staticmethod
    def m3z33(
        ext: list[int],
        nodes: list[tuple[list[int], list[int]]],
        tags: bytes = b"",
        version: int = 0x3F800000,
        spacing: int = 1,
        expk: int = 0x41A00000,
    ) -> bytes:
        """A morph file: the version, the grid, the spacing, ``exp_k``, the nodes (six float bits, three integers;
        x outermost, then y, then z), the tags."""
        b = fb(version) + b"".join(be32(v) for v in ext) + be32(spacing) + fb(expk)
        b += b"".join(b"".join(fb(x) for x in f) + b"".join(be32(x) for x in i) for f, i in nodes)
        return b + tags

    def nodes33(self, r: random.Random, ext: list[int], spacing: int, special: float = 0.06) -> list[tuple[list[int], list[int]]]:  # fmt: skip
        """Nodes at the atlas voxels of a grid, moved by up to 3 voxels (a mirrored grid now and then); a few at
        position 0, near 0 or of special numbers."""
        out = []
        amp = r.choice([0.0, 0.2, 0.2, 1.0, 3.0])
        mir = r.random() < 0.15
        for x in range(max(0, ext[0])):
            for y in range(max(0, ext[1])):
                for z in range(max(0, ext[2])):
                    o = [float(v * spacing) for v in (x, y, z)]
                    p = [v + r.uniform(-amp, amp) + 1.0 for v in o]
                    if mir:
                        p[0] = 8.0 - p[0]
                    f = [to_f32bits(v) for v in (*o, *p)]
                    if r.random() < special:
                        k = r.random()
                        if k < 0.3:
                            f = [0] * 6
                        elif k < 0.45:
                            f = [r.choice([0, 0x33FFFFFF, 0x34000000, 0xB3FFFFFF, 0x80000000]) for _ in range(6)]  # fmt: skip
                        else:
                            f[r.randrange(6)] = self.fbit(r)
                    n = [x, y, z] if r.random() < 0.97 else [r.choice([-1, 7, 2147483647]), y, z]
                    out.append((f, n))
        return out

    #: Labels: names of FreeSurfer's list, one it lacks, a negative one, one past it
    LAB33 = (0, 2, 3, 4, 17, 41, 9, -1, 5325, 99999)

    def tags33(self, r: random.Random, ext: list[int], n: int, inv: bool) -> bytes:
        """The tags after the nodes, in any order: labels, geometries, the type, the affine, unknown ones."""
        t = []
        if r.random() < 0.6:
            t.append(be32(12) + b"".join(be32(r.choice(self.LAB33)) for _ in range(n)))
        if inv or r.random() < 0.7:
            img = [r.randint(2, 6) for _ in range(3)]
            atl = [max(1, e) for e in ext]
            if not inv and r.random() < 0.1:
                img[r.randrange(3)] = r.choice([0, 1])
            sz, cos, cen = self.geo15(r)
            i = self.geo33(img, sz, cos, cen, r.choice([1, 1, 1, 0]))
            sz, cos, cen = self.geo15(r)
            t.append(be32(10) + i + self.geo33(atl, sz, cos, cen, r.choice([1, 1, 1, 0])))
        if r.random() < 0.6:
            t.append(be32(11) + be32(r.choice([2, 2, 2, 2, 1, 1, 0, 7])))
        if r.random() < 0.5:
            m = [r.uniform(-0.3, 0.3) + (1.0 if i % 5 == 0 else 0.0) for i in range(12)]
            m = [round(v, 4) for v in m] + [0.0, 0.0, 0.0, 1.0]
            k = r.random()
            if k < 0.1:
                m[:8] = [1.0, 2.0, 3.0, 4.0, 2.0, 4.0, 6.0, 8.0]
            elif k < 0.2:
                m[0] = -m[0]
            b = [to_f32bits(v) for v in m]
            if r.random() < 0.05:
                b[r.randrange(12)] = 0x7FC00000
            t.append(be32(31) + self.mtag33(b))
        if (
            r.random() < 0.08 and not inv
        ):  # its bytes are read as tags: a 0 among them ends the reading
            t.append(be32(r.choice([3, 7, 99])) + be64(r.choice([0, 4])) + bytes(r.choice([0, 4])))
        r.shuffle(t)
        return b"".join(t) + (be32(0) if r.random() < 0.3 else b"")

    FRM33 = ("", "", "#0", "#3", "#4", "#5", "#6", "#13", "#14", "#15", "#16", "#17", "#18", "#19", "#20", "#21", "#22", "#23", "#24", "#10", "#1")  # fmt: skip

    def im3z(self) -> list[Batch]:
        """§142: morph files read whole, by each frame, and as a header; node grids of 1 to 6 a side, displacements that
        turn nodes over, special positions, tags in any order, damaged files."""
        r = self.rng("im3z")
        L = []
        for _ in range(400):
            ext = [r.choice([1, 2, 3, 3, 4, 5, 6]) for _ in range(3)]
            if r.random() < 0.03:
                ext[r.randrange(3)] = r.choice([0, -1])
            n = max(0, ext[0]) * max(0, ext[1]) * max(0, ext[2])
            sp = r.choice([1, 1, 2, 2, 3]) if r.random() < 0.92 else r.choice([0, -2])
            q = r.random()
            inv = q < 0.12
            fr = r.choice(["#7", "#8", "#9"]) if inv else r.choice(self.FRM33) if q < 0.97 else r.choice(["#11", "#12", "#25", "#-2"])  # fmt: skip
            d = self.m3z33(
                ext,
                self.nodes33(r, ext, sp, 0.0 if inv else 0.06),
                self.tags33(r, ext, n, inv),
                0x3F800000 if r.random() < 0.97 else r.choice([0x40000000, 0x3F7FBE77, 0x7FC00000]),
                sp,
                0x41A00000 if r.random() < 0.9 else self.fbit(r),
            )
            if r.random() < 0.04 and not inv:
                d = d[: r.randrange(len(d))]
            name = r.choice(["w/a.m3z"] * 13 + ["w/a.m3d"] * 6 + ["w/a.dat"])
            h = name.encode().hex()
            F = (f"G{h}:{0 if inv else r.choice([0] * 9 + [r.randint(1, 60)])}" if name == "w/a.m3z" and r.random() < 0.7 else f"F{h}") + f":{len(d)}+0:{d.hex()}"  # fmt: skip
            ask = name + fr + ("@m3z" if name.endswith("dat") else "")
            p = ""
            k = r.random()
            if (
                k < 0.06 and not inv
            ):  # without the tags the image is 256 a side: its inverse takes minutes
                p = "+env=FS_SKIP_TAGS=1 "
            elif k < 0.16:
                p = "+env=SHOW_NEG=1 "
            if r.random() < 0.12:
                p += r.choice(["+gdiag=40 ", "+gdiag=10000040 "])
            x = "mrd" if r.random() < 0.88 else "mrh"
            L.append(f"{p}{x} {r.choice([-1, -1, 29])} 1 {xs(ask.encode())} {F}")
        return [Batch("im3z", "im3z", alarm10(L), both=BOTH33, slot=SLOT6)]

    def warp33(self, r: random.Random, ext: list[int], fmt: int, sp: int, geom: bool, aff: bool, lab: bool, version: int = 0x301, vox: list[int] | None = None) -> bytes:  # fmt: skip
        """An MGH warp volume (§142 item 3): three float frames and the morph's tags."""
        n = ext[0] * ext[1] * ext[2]
        v = vox or [to_f32bits(r.randint(-24, 24) / 8 + (4.0 if fmt in (0, 2) else 0.0)) for _ in range(3 * n)]  # fmt: skip
        b = self.mgh30(ext, 3, 3, b"".join(fb(x) for x in v))
        b = be32(version) + b[4:]
        b += be32(13) + be64(12) + be32(fmt) + be32(sp) + fb(f32bits(20.0))
        if geom:
            sz, cos, cen = self.geo15(r)
            i = self.geom_bytes([1, 5, 6, 4], [to_f32bits(x) for x in (*sz, *cos, *cen)] + [0] * 3, b"i.mgz".ljust(512, b"\0"), False, False)  # fmt: skip
            sz, cos, cen = self.geo15(r)
            a = self.geom_bytes([1, *ext], [to_f32bits(x) for x in (*sz, *cos, *cen)] + [0] * 3, b"a.mgz".ljust(512, b"\0"), False, False)  # fmt: skip
            b += be32(15) + be64(len(i) + len(a)) + i + a
        if aff:
            m = [1.1, 0.1, 0.0, 2.0, 0.0, 0.9, 0.0, -3.0, 0.0, 0.0, 1.25, 1.0, 0.0, 0.0, 0.0, 1.0]
            b += be32(14) + be64(1600) + matrix_text([to_f32bits(x) for x in m]).ljust(1600, b"\0")[:1600]  # fmt: skip
        if lab:
            b += be32(12) + b"".join(be32(r.choice(self.LAB33)) for _ in range(n))
        return b

    def iwrp(self) -> list[Batch]:
        """§142 item 3: warp volumes (MGH) read as morphs, each format, with and without the geometries, the affine and
        the labels; FreeSurfer's licence check passed by its own variable, as for part 11's writers."""
        r = self.rng("iwrp")
        L = []
        for _ in range(200):
            ext = [r.choice([1, 2, 3, 4, 5]) for _ in range(3)]
            fmt = r.choice([0, 1, 2, 3]) if r.random() < 0.95 else r.choice([-1, 7])
            geom = r.random() < 0.9
            d = self.warp33(
                r,
                ext,
                fmt,
                r.choice([1, 1, 2, 2, 3]) if r.random() < 0.94 else r.choice([0, -3]),
                geom,
                r.random() < 0.4,
                r.random() < 0.4,
                0x301 if r.random() < 0.95 else r.choice([1, 0x201]),
            )
            fr = r.choice(["#7", "#8", "#9"]) if r.random() < 0.08 and geom else r.choice(self.FRM33)  # fmt: skip
            L.append(
                f"+env=SURFER_SIDEDOOR=1 mrd {r.choice([-1, 29])} 1 {xs(f'w/a.mgz{fr}@m3z'.encode())} {self.file15(r, 'w/a.mgz', d)}"
            )
        return [Batch("iwrp", "iwrp", alarm10(L), both=BOTH33, slot=SLOT6)]

    def irules33(self) -> list[Batch]:
        """Fixed cases of §142: each frame of one morph of each type; one node folded over, lost or at a position of 0;
        spacings and determinants; each tag alone, unknown ones, a tag the file cuts; versions; grids of a size of 0 or
        less in each place; names, formats and files that are no morph; a file cut at each part."""
        L = []
        r = random.Random("irules33")
        fl = to_f32bits
        nm = lambda s: xs(s.encode())  # noqa: E731
        fe = lambda n, d: f"F{n.encode().hex()}:{len(d)}+0:{d.hex()}"  # noqa: E731
        ext = [4, 4, 4]

        def grid(e: list[int], sp: int = 1, sh: float = 1.0) -> list[tuple[list[int], list[int]]]:
            return [
                ([fl(float(v)) for v in (x * sp, y * sp, z * sp, x * sp * 1.25 + sh, y * sp * 0.75 + sh, z * sp + sh)], [x, y, z])
                for x in range(e[0]) for y in range(e[1]) for z in range(e[2])
            ]  # fmt: skip

        cos = [-1.0, 0, 0, 0, 0, -1.0, 0, 1.0, 0]
        geo = be32(10) + self.geo33([7, 6, 7], [1.0, 1.0, 1.5], cos, [3.0, -4.0, 5.0]) + self.geo33(ext, [1.0, 2.0, 1.0], cos, [0.5, 0, -2.0])  # fmt: skip
        lab = be32(12) + b"".join(be32(v % 60) for v in range(64))
        aff = be32(31) + self.mtag33([fl(v) for v in (1.5, 0, 0, 1, 0, 1, 0, 2, 0, 0, 0.5, 3, 0, 0, 0, 1)])  # fmt: skip
        ty = lambda n: be32(11) + be32(n)  # noqa: E731

        def add(d: bytes, fr: str = "", pre: str = "", how: str = "mrd -1 1", n: str = "w/a.m3z") -> None:  # fmt: skip
            L.append(f"{pre}{how} {nm(n + fr)} {fe(n, d)}")

        full = self.m3z33(ext, grid(ext), geo + ty(2) + aff + lab, spacing=2)
        for f in range(-2, 27):
            add(full, f"#{f}")
        for f in ("", "#0:1", "#1:0", "#x"):
            add(full, f)
        add(full, how="mrh -1 1")
        add(full, "#16", how="mrh -1 1")
        L.append(f"mri 1 {nm('w/a.m3z')} {fe('w/a.m3z', full)}")
        # one node folded over, lost, at 0, not finite; the areas and what follows from them
        for i, p in ((21, (9.0, 1.0, 1.0)), (21, (0.0, 0.0, 0.0)), (0, (5.0, 5.0, 5.0)), (63, (-3.0, 0.0, 0.0)), (22, (float("nan"), 1.0, 1.0)), (22, (float("inf"), 1.0, 1.0))):  # fmt: skip
            g = grid(ext)
            g[i] = ([*g[i][0][:3], *[fl(v) for v in p]], g[i][1])
            for f in ("", "#16", "#17", "#19", "#20", "#21", "#22", "#24"):
                for pre in ("", "+env=SHOW_NEG=1 ") if f in ("", "#19") else ("",):
                    add(self.m3z33(ext, g, lab), f, pre)
        g = grid(ext)
        g[21] = ([0] * 6, g[21][1])
        for f in ("", "#16", "#19", "#24", "#7"):
            add(self.m3z33(ext, g, geo + lab), f)
        # the nodes at their atlas voxels: every volume exactly 1
        for f in ("", "#16", "#17", "#19", "#20", "#21", "#22", "#24"):
            same = [([*g_[0][:3], *g_[0][:3]], g_[1]) for g_ in grid(ext)]
            add(self.m3z33(ext, same), f)
            add(self.m3z33(ext, same, aff), f)
        # each kind of tag alone and in other orders, unknown tags, FS_SKIP_TAGS, the debugging lines
        for t in (b"", be32(0) + lab, lab, geo, aff, ty(1), ty(2), geo + ty(1), ty(1) + geo, geo + ty(1) + aff, ty(7) + geo, lab + lab, geo + geo, aff + aff,
                  be32(3) + be64(4) + b"abcd" + lab, be32(99) + be64(0) + lab, be32(1) + be32(5), be32(30) + be32(3) + b"ab\0", be32(12), be32(10), be32(11), be32(31), be32(12) + bytes(10), geo[:300], aff[:900]):  # fmt: skip
            for f in ("", "#16", "#18", "#23"):
                add(self.m3z33(ext, grid(ext), t), f)
        for pre in ("+env=FS_SKIP_TAGS=1 ", "+gdiag=40 ", "+gdiag=10000040 ", "+gdiag=10000 "):
            for t in (geo + ty(1) + aff + lab, geo + ty(2) + aff + lab):
                for f in ("", "#16") if "SKIP" in pre else ("", "#7", "#16"):
                    add(self.m3z33(ext, grid(ext), t), f, pre)
        # spacing and determinant
        for sp in (0, 1, 2, 3, -2, 1290, 1291, -2000, 65536):
            for a in (b"", aff):
                add(self.m3z33(ext, grid(ext), a, spacing=sp), "#18")
                add(self.m3z33(ext, grid(ext), a + geo, spacing=sp))
        for m in ((1, 2, 3, 0, 2, 4, 6, 0, 0, 0, 1, 0), (-1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0), (0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0), (1e-4, 0, 0, 0, 0, 1e-3, 0, 0, 0, 0, 1, 0)):  # fmt: skip
            t = be32(31) + self.mtag33([fl(float(v)) for v in (*m, 0, 0, 0, 1)])
            for f in ("", "#16", "#18", "#22", "#24"):
                add(self.m3z33(ext, grid(ext), t), f)
        # versions, grids
        for v in (0x3F800000, 0x3F800001, 0x3F7FFFFF, 0, 0x40000000, 0x7FC00000, 0x7F800000, 0xBF800000):  # fmt: skip
            add(self.m3z33(ext, grid(ext), version=v))
        for e in ([1, 1, 1], [1, 4, 4], [4, 1, 4], [4, 4, 1], [2, 2, 2], [3, 3, 3], [5, 2, 2], [0, 2, 2], [2, 0, 2], [2, 2, 0], [-1, 2, 2], [2, -1, 2], [2, 2, -1], [0, -1, 2], [0, 2, -1], [2, 0, -1]):  # fmt: skip
            for f in ("", "#16", "#17"):
                add(self.m3z33(e, grid([max(0, x) for x in e])), f)
        # the frames through the inverse, on images of several sizes
        for img in ([7, 6, 7], [1, 1, 1], [2, 3, 4], [12, 12, 12]):
            gg = be32(10) + self.geo33(img, [1.0, 1.0, 1.0], cos, [0.0] * 3) + self.geo33(ext, [1.0] * 3, cos, [0.0] * 3)  # fmt: skip
            for f in ("#7", "#8", "#9"):
                add(self.m3z33(ext, grid(ext), gg), f)
        # files that are no morph, names, damage
        z = f"G{b'w/a.m3z'.hex()}"
        for cut in (0, 1, 8, 9, 40, 200):
            L.append(f"mrd -1 1 {nm('w/a.m3z')} {z}:{cut}:{len(full)}+0:{full.hex()}")
        plain = self.m3z33([2, 2, 2], grid([2, 2, 2]), lab[:4] + lab[4:36])
        for k in (0, 1, 4, 5, 16, 20, 24, 27, 28, 60, 311, 312, 314, 316, 318, 330):
            add(plain[:k])
        for q, t in (("w/a.m3d", -1), ("w/a.M3Z", -1), ("w/a.M3Z", 29), ("w/a.dat", 29), ("w/a.dat@m3z", -1), ("w/a.dat@m3d", -1), ("w/a.dat@mgh_morph", -1), ("w/none.m3z", -1), ("w/none.m3z", 29), ("w", 29), ("w/s.m3z", -1), ("w/a.nii@m3z", -1), ("w/a.m3z.x", 29), ("w/am3z", 29)):  # fmt: skip
            n = q.split("@")[0]
            F = f"D{b'w/s.m3z'.hex()}" if n == "w/s.m3z" else "-" if n in ("w", "w/none.m3z") else fe(n, full)  # fmt: skip
            L.append(f"mrd {t} 1 {nm(q)} {F}")
        L.append(f"mrd 29 1 {nm('w/a.m3z')} U{fe('w/a.m3z', full)[1:]}")
        # warp volumes
        sd = "+env=SURFER_SIDEDOOR=1 "
        for fmt in (-1, 0, 1, 2, 3, 4):
            for ge, af, la in ((True, False, False), (True, True, True), (False, False, False)):
                d = self.warp33(r, [4, 3, 5], fmt, 2, ge, af, la)
                for f in ("", "#13", "#16", "#3"):
                    L.append(f"{sd}mrd -1 1 {nm(f'w/a.mgh{f}@m3z')} {fe('w/a.mgh', d)}")
        for ver in (1, 0x201, 0x301, 0x401, 0x302):
            d = self.warp33(r, [2, 3, 2], 1, 1, True, False, False, ver)
            L.append(f"{sd}mrd -1 1 {nm('w/a.mgh@m3z')} {fe('w/a.mgh', d)}")
        one = self.mgh30([2, 2, 2], 1, 3, bytes(32))
        L.append(f"{sd}mrd -1 1 {nm('w/a.mgh@m3z')} {fe('w/a.mgh', be32(0x301) + one[4:])}")
        L.append(f"{sd}mrd -1 1 {nm('w/a.mgh@m3z')} {fe('w/a.mgh', one[:60])}")
        L.append(f"{sd}mrd -1 1 {nm('w/none.mgh@m3z')} -")
        bad = self.warp33(r, [3, 3, 3], 1, 1, True, False, False, vox=[0x7FC00000, 0x7F800000, *[0] * 79])  # fmt: skip
        for f in ("", "#13", "#16"):
            L.append(f"{sd}mrd -1 1 {nm(f'w/a.mgh{f}@m3z')} {fe('w/a.mgh', bad)}")
        return [Batch("irules33", "irules33", alarm10(L), both=BOTH33, slot=SLOT6)]

    def ioseeds(self) -> list[Batch]:
        """Lines that the clean room answered otherwise when the groups were first run with the seed 101 (2026-12-23), and
        hand lines about the same rule (`seed_lines.txt`): the same at every seed."""
        text = Path(__file__).with_name("seed_lines.txt").read_text(encoding="latin-1")
        return [Batch("ioseeds", "ioseeds", text.splitlines())]

    # -- parts 34, 36, 38 and 39 (§144, §145, §150, §154, §157, §158; plan §159): transforms and GCA morphs written
    #: Points for the samplers: inside, on the borders, half voxels, outside, not finite
    def pt34(self, r: random.Random, ext: list[int]) -> list[float]:
        out = []
        for e in ext:
            k = r.random()
            if k < 0.35:
                out.append(float(r.randint(0, max(0, e - 1))))
            elif k < 0.75:
                out.append(round(r.uniform(-0.2, max(0.2, e - 0.8)), 3))
            elif k < 0.85:
                out.append(r.choice([-0.5, e - 0.5, float(e), e - 1.0 + 2**-10, -1.0]))
            elif k < 0.95:
                out.append(round(r.uniform(-8, 24), 2))
            else:
                out.append(r.choice([float("nan"), float("inf"), float("-inf"), -0.0, 1e9, 1e-40]))
        return out

    def geo34(self, r: random.Random, lo: int = 1, hi: int = 6) -> tuple[list[int], list[float]]:
        """A small geometry: the extent, then voxel sizes, direction cosines and centre."""
        sz, cos, cen = self.geo15(r)
        return [r.randint(lo, hi) for _ in range(3)], [*[v or 1.0 for v in sz], *cos, *cen]

    @staticmethod
    def vgtext34(g: tuple[list[int], list[float]], name: str, valid: int = 1) -> str:
        """A geometry as an ``.lta`` holds it."""
        ext, fl = g
        q = [f"{v:.15e}" for v in fl]
        rows = [f"valid = {valid}  # volume info valid", f"filename = {name}", "volume = " + " ".join(map(str, ext)),
                "voxelsize = " + " ".join(q[0:3]), "xras   = " + " ".join(q[3:6]), "yras   = " + " ".join(q[6:9]),
                "zras   = " + " ".join(q[9:12]), "cras   = " + " ".join(q[12:15])]  # fmt: skip
        return "\n".join(rows) + "\n"

    def mat34(self, r: random.Random, sing: float = 0.04) -> list[list[float]]:
        """A 4 x 4 matrix: a turned and scaled grid moved by up to 6, now and then singular or sheared."""
        d = self.dirs12(r) if r.random() < 0.6 else [1.0, 0, 0, 0, 1.0, 0, 0, 0, 1.0]
        k = [r.choice([1.0, 1.0, 1.05, 0.8, 1.5]) for _ in range(3)]
        m = [
            [d[3 * c + i] * k[c] + (round(r.uniform(-0.1, 0.1), 3) if r.random() < 0.3 else 0.0)
             for c in range(3)] + [r.randint(-48, 48) / 8]
            for i in range(3)
        ]  # fmt: skip
        if r.random() < sing:
            m[2] = m[1][:]
        return [*m, [0.0, 0.0, 0.0, 1.0]]

    def lta34(
        self,
        r: random.Random,
        ty: int,
        geos: list[tuple[list[int], list[float]]],
        valid: int = 1,
        sing: float = 0.04,
    ) -> bytes:
        """An ``.lta`` of ``len(geos) - 1`` transforms, each from one geometry to the next."""
        n = len(geos) - 1
        s = f"# created by x\ntype      = {ty}\nnxforms   = {max(n, 0)}\n"
        for _ in range(n):
            s += f"mean      = {r.randint(0, 40) / 8:.4f} 0.0000 -1.5000\nsigma     = 10000.0000\n1 4 4\n"
            s += "".join(" ".join(f"{v:.15e}" for v in row) + " \n" for row in self.mat34(r, sing))
        for i in range(n):
            s += "src volume info\n" + self.vgtext34(geos[i], f"a{i}.mgz", valid)
            s += "dst volume info\n" + self.vgtext34(geos[i + 1], f"a{i + 1}.mgz", valid)
        return (s + r.choice(["", "", "subject bert\n", "subject bert\nfscale 0.1500\n"])).encode()

    def morph34(
        self,
        r: random.Random,
        image: tuple[list[int], list[float]],
        atlas: tuple[list[int], list[float]],
        spacing: int,
        ty: int | None = None,
        special: float = 0.03,
    ) -> bytes:
        """A morph file of the grid ``atlas / spacing`` with both geometries (its image never the 256 voxels a side
        of a morph without them)."""
        ext = [max(1, -(-e // spacing) if spacing > 0 else e) for e in atlas[0]]
        n = ext[0] * ext[1] * ext[2]
        t = [be32(10) + self.geo33(image[0], image[1][:3], image[1][3:12], image[1][12:])
             + self.geo33(atlas[0], atlas[1][:3], atlas[1][3:12], atlas[1][12:])]  # fmt: skip
        if r.random() < 0.5:
            t.append(be32(12) + b"".join(be32(r.choice(self.LAB33)) for _ in range(n)))
        if ty is not None:
            t.append(be32(11) + be32(ty))
        if r.random() < 0.4:
            t.append(be32(31) + self.mtag33([to_f32bits(v) for row in self.mat34(r, 0.1) for v in row]))  # fmt: skip
        r.shuffle(t)
        return self.m3z33(ext, self.nodes33(r, ext, spacing, special), b"".join(t), spacing=spacing)

    def vol34(self, r: random.Random, ext: list[int], geo: list[float] | None = None) -> str:
        """A volume of an operation: a ramp of the given extent (now and then another), of any type."""
        e = ext if r.random() < 0.8 else [r.randint(1, 5) for _ in range(3)]
        nf = r.choice([1, 1, 1, 2, 3])
        ty = r.choice([3, 3, 3, 0, 1, 4, 10])
        v = f"{'R' if r.random() < 0.8 else 'V'}{e[0]}/{e[1]}/{e[2]}/{nf}/{ty}"
        if v[0] == "V":
            v += f"/{r.randrange(256)}/-/-"
        if geo and r.random() < 0.5:
            f = [f"{to_f32bits(x):08x}" for x in geo] + ["00000000"] * 3
            v += "/g" + ";".join(["1", *map(str, e), *f, "x"])
        return v

    OUT34 = ("w/o.lta", "w/o.lta", "w/o.xfm", "w/o.dat", "w/o.m3z", "w/o.m3z", "w/o.m3d", "w/o.mgz", "w/o.nii.gz", "w/o.mat", "w/o.fslmat", "w/o", "missing/o.lta", "missing/o.m3z", "d")  # fmt: skip

    def ops34(
        self,
        r: random.Random,
        morph: bool,
        src: tuple[list[int], list[float]],
        dst: tuple[list[int], list[float]],
        count: int,
    ) -> list[str]:
        """Operations on one transform from ``src`` (a morph's image) to ``dst`` (its atlas)."""
        bits = lambda v: ",".join(f"{to_f32bits(x):08x}" for x in v)  # noqa: E731
        whole = lambda e: ",".join(  # noqa: E731
            str(r.randint(0, max(0, x - 1)) if r.random() < 0.8 else r.choice([-1, x, x + 5, -30]))
            for x in e
        )
        ops = []
        if r.random() < 0.75:
            ops.append("inv:" + r.choice(["s"] * 12 + ["-" if not morph or r.random() < 0.5 else "s"] * 2 + ["4/4/4"]))  # fmt: skip
        for _ in range(count):
            k = r.choice(["smp", "smp", "smr", "sm2", "smf", "smi", "smi", "smv", "dir", "s2a", "geo", "mgs", "mgd", "mgc", "swp", "wrt", "wrt",
                          "cpy", "apl", "apt", "apt", "den", "apb", "api", "api", "v2r", "r2v", "cmp", "ivr", "prt"])  # fmt: skip
            if k in ("smp", "smr", "sm2"):
                ops.append(f"{k}:{bits(self.pt34(r, src[0]))}")
            elif k == "smf":
                ops.append(f"{k}:{bits(self.pt34(r, dst[0]))}")
            elif k == "smi":
                ops.append(f"{k}:{whole(dst[0])}")
            elif k == "smv":
                ops.append(f"{k}:{','.join(map(str, src[0]))},{whole(dst[0])}")
            elif k == "dir":
                n = [r.choice([1.0, 0.0, -1.0, 0.5, 2.0]) for _ in range(3)]
                ops.append(f"{k}:{bits(self.pt34(r, src[0]) + n)}")
            elif k == "s2a":
                ops.append(f"{k}:{whole(src[0])}")
            elif k == "wrt":
                ops.append(f"{k}:{xs(r.choice(self.OUT34).encode())}")
            elif k in ("apl", "den"):
                ops.append(f"{k}:{self.vol34(r, src[0], src[1])}")
            elif k == "apb":
                ops.append(f"{k}:{self.vol34(r, dst[0], dst[1])}")
            elif k == "apt":
                d = f":R{dst[0][0]}/{dst[0][1]}/{dst[0][2]}/1/3" if r.random() < 0.2 else ""
                ops.append(f"{k}:{r.choice([0, 1, 1, 1, 2, 3, 7])}:{self.vol34(r, src[0], src[1])}{d}")  # fmt: skip
            elif k == "api":
                d = f":R{src[0][0]}/{src[0][1]}/{src[0][2]}/1/3" if r.random() < 0.2 else ""
                ops.append(f"{k}:{r.choice([0, 1, 1, 1, 2, 3])}:{self.vol34(r, dst[0], dst[1])}{d}")
            elif k == "v2r":
                ops.append(f"{k}:{r.choice(['-', 's', 'd'])}:{r.choice(['-', 'd'])}")
            elif k == "r2v":
                ops.append(f"{k}:{'s' if not morph or r.random() < 0.6 else '-'}:{r.choice(['-', 'd'])}")  # fmt: skip
            elif k == "cmp":
                ms = [
                    "null"
                    if r.random() < 0.3
                    else mtok(4, 4, [to_f32bits(v) for row in self.mat34(r, 0.0) for v in row])
                    for _ in range(2)
                ]
                ops.append(f"{k}:{r.choice([0, 1])}:{ms[0]}:{ms[1]}")
            elif k == "ivr":
                ops.append(f"{k}:{r.choice(['s', 's', 'd', '-'])}")
            else:
                ops.append(k)
        return ops

    @staticmethod
    def fe34(name: str, d: bytes) -> str:
        return f"F{name.encode().hex()}:{len(d)}+0:{d.hex()}"

    def itrl(self) -> list[Batch]:
        """§144, §150, §154: linear transform files of every type, read and used by one to six operations."""
        r = self.rng("itrl")
        L = []
        for _ in range(400):
            a, b = self.geo34(r), self.geo34(r)
            k = r.random()
            name = "w/t.lta"
            if k < 0.78:
                ty = r.choice([0, 0, 0, 0, 1, 1, 1, 2, 14, 15, 21])
                geos = (
                    [a, b]
                    if r.random() < 0.93
                    else r.choice([[a], [a, b, self.geo34(r)], [a, b, self.geo34(r)]])
                )
                d = self.lta34(r, ty, geos, 1 if r.random() < 0.93 else 0)
                name = r.choice(["w/t.lta"] * 6 + ["w/t.LTA", "w/t", "w/t.oct"])
            elif k < 0.86:
                m = self.mat34(r, 0.1)
                d = ("MNI Transform File\n% x\n\nTransform_Type = Linear;\nLinear_Transform =\n"
                     + "\n".join(" ".join(f"{v:.6f}" for v in row) for row in m[:3]) + ";\n").encode()  # fmt: skip
                name = "w/t.xfm"
            elif k < 0.93:
                m = self.mat34(r, 0.1)
                d = ("bert\n1.000000\n2.000000\n0.150000\n" + "\n".join(" ".join(f"{v:.6f}" for v in row) for row in m)
                     + "\nround\n").encode()  # fmt: skip
                name = "w/t.dat"
            elif k < 0.97:
                d = "".join(" ".join(f"{v:.6f}" for v in row) + "\n" for row in self.mat34(r)).encode()  # fmt: skip
                name = "w/t.fslmat"
            else:
                d, name = b"", "w/t.lta"
            ask = name if r.random() < 0.97 else r.choice(["w/none.lta", "w/identity.nofile", "identity.nofile@x"])  # fmt: skip
            L.append(" ".join(["trn 1", xs(ask.encode()), self.fe34(name, d), *self.ops34(r, False, a, b, r.randint(1, 6))]))  # fmt: skip
        return [Batch("itrl", "itrl", alarm10(L), both=BOTH34, slot=SLOT6)]

    def itrm(self) -> list[Batch]:
        """§144, §150, §154, §157, §158: GCA morphs, read and used by one to five operations."""
        r = self.rng("itrm")
        L = []
        for _ in range(400):
            sp = r.choice([1, 1, 2, 2, 3])
            a, b = self.geo34(r, 2, 6), self.geo34(r, 2, 7)
            d = self.morph34(r, a, b, sp, r.choice([None, 2, 2, 2, 1, 1, 0]))
            pre = r.choice([""] * 14 + ["+env=SHOW_NEG=1 ", "+gdiag=40 "])
            L.append(pre + " ".join(["trn 1", xs(b"w/t.m3z"), self.fe34("w/t.m3z", d), *self.ops34(r, True, a, b, r.randint(1, 5))]))  # fmt: skip
        return [Batch("itrm", "itrm", alarm10(L), both=BOTH34, slot=SLOT6)]

    def itrc(self) -> list[Batch]:
        """§158: two or three transforms, arrays and morphs in any order, composed; the geometries chained, now and then
        not, or an array given the wrong way round."""
        r = self.rng("itrc")
        L = []
        for _ in range(200):
            n = r.choice([1, 2, 2, 2, 2, 3])
            g = [self.geo34(r, 2, 6) for _ in range(n + 1)]
            F, S = [], []
            for i in range(n):
                a, b = g[i], g[i + 1]
                if r.random() < 0.08:
                    b = self.geo34(r, 2, 6)
                if r.random() < 0.5:
                    if r.random() < 0.15:
                        a, b = b, a
                    F.append(self.fe34(f"w/t{i}.lta", self.lta34(r, r.choice([0, 0, 1, 1, 14]), [a, b], sing=0.02)))  # fmt: skip
                    S.append(f"w/t{i}.lta")
                else:
                    d = self.morph34(r, a, b, r.choice([1, 1, 2]), r.choice([None, 2, 2, 1]), 0.01)
                    F.append(self.fe34(f"w/t{i}.m3z", d))
                    S.append(f"w/t{i}.m3z")
            pre = "inv:s " if r.random() < 0.15 else ""
            L.append(f"trn {n} {' '.join(xs(s.encode()) for s in S)} {','.join(F)} {pre}cct:{','.join(map(str, range(n)))}")  # fmt: skip
        return [Batch("itrc", "itrc", alarm10(L), both=BOTH34, slot=SLOT6)]

    def igcw(self) -> list[Batch]:
        """§145: morph files and warp volumes read and written again as morphs and as warp volumes of each format; volumes
        of three frames (now and then another count) written as morphs by type and by name."""
        r = self.rng("igcw")
        L = []
        sd = "+env=SURFER_SIDEDOOR=1 "
        out = ("w/o.m3z", "w/o.m3z", "w/o.m3d", "w/o.m3d", "w/o.mgz", "w/o.mgh", "w/o.mgh", "w/o.nii", "w/o.nii.gz", "w/o.img", "w/o", "missing/o.m3z", "missing/o.mgz", "w/o.m3z.m3d")  # fmt: skip
        for _ in range(200):
            sp = r.choice([1, 1, 2, 3])
            a, b = self.geo34(r, 1, 5), self.geo34(r, 1, 5)
            if r.random() < 0.75:
                name, d = "w/t.m3z", self.morph34(r, a, b, sp, r.choice([None, 2, 2, 1, 1]))
            else:
                name = "w/t.mgz"
                d = self.warp33(r, b[0], r.choice([0, 1, 2, 3]), sp, True, r.random() < 0.4, r.random() < 0.4)  # fmt: skip
            L.append(f"gcw {r.choice([0, 0, 1, 2, 3])} {xs(name.encode())} {xs(r.choice(out).encode())} {self.fe34(name, d)}")  # fmt: skip
        for _ in range(200):
            e = [r.randint(1, 4) for _ in range(3)]
            nf = 3 if r.random() < 0.93 else r.choice([1, 2, 4])
            ty = r.choice([3, 3, 3, 0, 4, 1])
            sz, cos, cen = self.geo15(r)
            f = ",".join(f"{to_f32bits(x):08x}" for x in (*[v or 1.0 for v in sz], *cos, *cen))
            v = f"V{e[0]}/{e[1]}/{e[2]}/{nf}/{ty}/{r.randrange(256)}/-/- geo:{f}"
            k = r.randrange(e[0] * e[1] * e[2])
            v += f" vox:{4 * k}:{xs(struct.pack('<f', r.randint(-16, 16) / 8))}" if ty == 3 else ""
            pre = sd + r.choice([""] * 9 + ["+env=SHOW_NEG=1 "])
            if r.random() < 0.8:
                L.append(f"{pre}mwx 29 -1 {xs(r.choice(out).encode())} - {v}")
            else:
                L.append(f"{pre}mwr 0 -1 {xs(r.choice(out[:4]).encode())} - {v.split(' ')[0]}")
        return [Batch("igcw", "igcw", alarm10(L), both=BOTH34, slot=SLOT6)]

    def irules34(self) -> list[Batch]:
        """Fixed cases of §144, §145, §150, §154, §157 and §158: arrays of every type and a morph, each operation; the
        samplers on the borders; every interpolation; the switches; destinations given; conversions with and without
        their volumes; compositions whose geometries chain, do not, or chain backwards; inversions in place; the names and
        formats read and written; transforms made."""
        L = []
        r = random.Random("irules34")
        bits = lambda v: ",".join(f"{to_f32bits(x):08x}" for x in v)  # noqa: E731
        nm = lambda s: xs(s.encode())  # noqa: E731
        cor = [-1.0, 0, 0, 0, 0, -1.0, 0, 1.0, 0]
        A = ([5, 4, 6], [1.0, 1.0, 1.5, *cor, 3.0, -4.0, 5.0])
        B = ([4, 6, 4], [1.0, 2.0, 1.0, *cor, 0.5, 0.0, -2.0])
        C = ([3, 5, 4], [2.0, 1.0, 1.0, 1.0, 0, 0, 0, 1.0, 0, 0, 0, 1.0, -1.0, 2.0, 0.0])
        head = lambda n, ty: f"type      = {ty}\nnxforms   = {n}\n"  # noqa: E731
        M1 = [[1.0, 0.1, 0.0, 0.5], [0.0, 0.9, 0.0, -0.25], [0.05, 0.0, 1.1, 1.0], [0, 0, 0, 1.0]]
        ID = [[float(i == j) for j in range(4)] for i in range(4)]

        def lta(ty: int, geos: list, m: list[list[float]] = M1, valid: int = 1) -> bytes:
            n = len(geos) - 1
            s = head(n, ty) + "".join(
                "mean      = 1.0000 2.0000 3.0000\nsigma     = 10000.0000\n1 4 4\n"
                + "".join(" ".join(f"{v:.15e}" for v in row) + " \n" for row in m)
                for _ in range(n)
            )
            for i in range(n):
                s += "src volume info\n" + self.vgtext34(geos[i], f"a{i}.mgz", valid)
                s += "dst volume info\n" + self.vgtext34(geos[i + 1], f"a{i + 1}.mgz", valid)
            return s.encode()

        def morph(im, at, sp: int = 1, ty: int = 2, sh: float = 0.0, aff: bool = False, grid: list[int] | None = None) -> bytes:  # fmt: skip
            e = grid or [max(1, -(-v // sp) if sp > 0 else v) for v in at[0]]
            k = max(sp, 1)
            nodes = [
                ([to_f32bits(float(v)) for v in (x * k, y * k, z * k, x * k * 1.1 + sh, y * k * 0.6 + sh, z * k * 1.3 + sh)], [x, y, z])
                for x in range(e[0]) for y in range(e[1]) for z in range(e[2])
            ]  # fmt: skip
            t = be32(10) + self.geo33(im[0], im[1][:3], im[1][3:12], im[1][12:]) + self.geo33(at[0], at[1][:3], at[1][3:12], at[1][12:])  # fmt: skip
            t += be32(11) + be32(ty) + be32(12) + b"".join(be32((7 * i) % 50) for i in range(len(nodes)))  # fmt: skip
            if aff:
                t += be32(31) + self.mtag33([to_f32bits(v) for row in M1 for v in row])
            return self.m3z33(e, nodes, t, spacing=sp)

        def add(files: dict[str, bytes], ops: str, pre: str = "", names: list[str] | None = None) -> None:  # fmt: skip
            n = names or list(files)
            F = ",".join(self.fe34(k, d) for k, d in files.items()) or "-"
            L.append(f"{pre}trn {len(n)} {' '.join(nm(k) for k in n)} {F} {ops}".rstrip())

        gA = "/g" + ";".join(["1", *map(str, A[0]), *bits(A[1]).split(","), *["00000000"] * 3, "x"])
        gB = "/g" + ";".join(["1", *map(str, B[0]), *bits(B[1]).split(","), *["00000000"] * 3, "x"])
        RA, RB = f"R5/4/6/1/3{gA}", f"R4/6/4/1/3{gB}"
        pts = [(0, 0, 0), (1, 2, 3), (0.5, 0.25, 0.75), (1.5, 2.5, 3.5), (-0.4, 0, 0), (-0.6, 0, 0), (-1, 1, 1), (3.4, 3, 3), (3.6, 3, 3), (4, 3, 5),
               (4.4, 3.4, 5.4), (4.6, 1, 1), (5, 4, 6), (30, 30, 30), (float("nan"), 1, 1), (1, float("inf"), 1), (1e-39, 1, 1), (2 - 2**-22, 1, 1)]  # fmt: skip
        arr = {ty: lta(ty, [A, B]) for ty in (0, 1, 2, 14, 15, 21, 11, 3, -1)}
        mor = {(sp, ty): morph(A, B, sp, ty, 0.0, sp == 2) for sp in (1, 2, 3) for ty in (2, 1)}
        cases = [({"w/t.lta": arr[0]}, False), ({"w/t.lta": arr[1]}, False), ({"w/t.m3z": mor[1, 2]}, True), ({"w/t.m3z": mor[2, 2]}, True), ({"w/t.m3z": mor[2, 1]}, True)]  # fmt: skip
        for f, _m in cases:
            for inv in ("", "inv:s "):
                for k in ("smp", "smr", "sm2", "smf"):
                    for i in range(0, len(pts), 6):
                        add(f, inv + " ".join(f"{k}:{bits(p)}" for p in pts[i : i + 6]))
                add(f, inv + " ".join(f"smi:{q}" for q in ("0,0,0", "1,2,3", "3,5,3", "4,6,4", "-1,-5,2", "100,0,0", "3,4,1")))  # fmt: skip
                add(f, inv + " ".join(f"smv:{q}" for q in ("5,4,6,0,0,0", "5,4,6,3,5,3", "2,2,2,3,3,3", "5,4,6,-2,1,1", "1,1,1,2,2,2")))  # fmt: skip
                add(f, inv + " ".join(f"dir:{bits(q)}" for q in ((1, 1, 1, 1, 0, 0), (0, 0, 0, 0, 1, 0), (2, 2, 2, 0, 0, -1), (1, 1, 1, 0, 0, 0))))  # fmt: skip
                add(f, inv + "s2a:0,0,0 s2a:1,2,3 s2a:-1,0,9 geo mgs mgd mgc swp prt")
        for d in arr.values():
            add({"w/t.lta": d}, "prt inv:- prt")
            add({"w/t.lta": d}, f"inv:s smp:{bits((1, 2, 3))} smp:{bits((2, 2, 2))} prt")
            add({"w/t.lta": d}, "s2a:1,2,3")
            add({"w/t.lta": d}, f"apt:1:{RA} prt")
            add({"w/t.lta": d}, f"api:1:{RB} prt")
            add({"w/t.lta": d}, f"den:{RA}")
            for o in ("v2r:-:-", "v2r:s:d", "r2v:s:d", "r2v:s:-", "cpy", "cmp:0:null:null", "ivr:-", "ivr:s"):  # fmt: skip
                add({"w/t.lta": d}, o)
        add({"w/t.lta": arr[0]}, "r2v:-:-")
        # every interpolation, onto each side; sources of one slice, of other extents, of every type; a destination given
        for f, m in (({"w/t.lta": arr[0]}, False), ({"w/t.m3z": mor[1, 2]}, True), ({"w/t.m3z": mor[2, 2]}, True)):  # fmt: skip
            for i in (-1, 0, 1, 2, 3, 4, 5, 6, 7):
                add(f, f"apt:{i}:{RA}")
                add(f, f"inv:s api:{i}:{RB}")
            for t in (0, 1, 2, 3, 4, 10, 6):
                add(f, f"apl:R5/4/6/2/{t} den:R5/4/6/1/{t}")
                add(f, f"apb:R4/6/4/2/{t} api:1:R4/6/4/1/{t}")
            for e in ("5/4/1", "1/1/1", "2/2/2", "8/8/8"):
                add(f, f"apl:R{e}/1/3 apb:R{e}/1/3 den:R{e}/2/3")
            for d in ("R4/6/4/1/3", "R4/6/4/1/0", "R3/3/3/1/3", "R4/6/4/2/3"):
                add(f, f"apt:1:{RA}:{d}")
            for d in ("R5/4/6/1/3", "R3/3/3/1/3"):
                add(f, f"api:1:{RB}:{d}")
            for pre in ("+env=MGH_TAL=1 ", "+env=USE_AVERAGE305=1 ", "+env=FS_LTA_X=1 "):
                add(f, f"apl:{RA}", pre)
            if m:
                add(f, f"gxy:1,1,1 den:{RA}")
        # morphs far away, turned over, of spacing 0 or without nodes, without a volume
        for sh in (-3.0, 0.75, 20.0):
            add({"w/t.m3z": morph(A, B, 1, 2, sh)}, f"inv:s apl:{RA} apb:{RB} prt")
        add({"w/t.m3z": morph(A, B, 0)}, "smi:1,1,1")
        add({"w/t.m3z": morph(A, B, 0)}, f"smf:{bits((1, 1, 1))}")
        add({"w/t.m3z": morph(A, B, 0)}, f"apl:{RA}")
        add({"w/t.m3z": morph(A, B, 1, grid=[0, 2, 2])}, "smi:1,1,1")
        add({"w/t.m3z": morph(A, B, 1, grid=[2, 2, 0])}, f"smf:{bits((1, 1, 1))}")
        for i in ("inv:-", "inv:4/4/4", "inv:s inv:s", "inv:d"):
            add({"w/t.m3z": mor[1, 2]}, i + " prt")
        # conversions, copies, compositions with matrices, inversions in place of a morph
        for ty in (2, 1):
            for o in ("v2r:-:-", "v2r:s:-", "r2v:-:-", "r2v:s:-", "r2v:d:-", "r2v:4/4/4:-", "cpy", "inv:s cpy", "cmp:0:null:null", "cmp:1:null:null", "ivr:-", "ivr:s", "ivr:d", "inv:s ivr:-", "inv:s ivr:s", "inv:s ivr:d", "inv:s ivr:s smp:3f800000,3f800000,3f800000", "v2r:-:- r2v:-:-"):  # fmt: skip
                add({"w/t.m3z": mor[2, ty]}, o + " prt")
        # arrays without transforms, of two, singular, without valid geometries
        two = lta(0, [A, B, C])
        for o in ("prt", "inv:s prt", f"smp:{bits((1, 1, 1))}", f"apl:{RA}", "cpy", "swp prt", "ivr:-", f"wrt:{nm('w/o.lta')}", "geo", "cct:0"):  # fmt: skip
            add({"w/t.lta": two}, o)
            add({"w/t.lta": lta(0, [A])}, o)
            add(
                {
                    "w/t.lta": lta(
                        0, [A, B], [[1.0, 2, 3, 0], [2, 4, 6, 0], [0, 0, 1, 0], [0, 0, 0, 1]]
                    )
                },
                o,
            )
            add({"w/t.lta": lta(1, [A, B], M1, 0)}, o)
        # compositions
        X = {"AB": {"w/a.lta": lta(0, [A, B])}, "BC": {"w/b.lta": lta(0, [B, C])}, "CB": {"w/b.lta": lta(0, [C, B])}, "BCr": {"w/b.lta": lta(1, [B, C])},
             "mAB": {"w/a.m3z": morph(A, B)}, "mBC": {"w/b.m3z": morph(B, C)}, "mAB2": {"w/a.m3z": morph(A, B, 2)}, "mBC2": {"w/b.m3z": morph(B, C, 2, 1)},
             "BA": {"w/a.lta": lta(0, [B, A])}, "IA": {"w/a.lta": lta(0, [A, A], ID)}, "mBA": {"w/a.m3z": morph(B, A)}}  # fmt: skip
        for p, q in (("AB", "BC"), ("AB", "CB"), ("AB", "BCr"), ("mAB", "mBC"), ("mAB", "mBC2"), ("mAB2", "mBC"), ("mAB2", "mBC2"), ("AB", "mBC"), ("BA", "mBC"), ("mAB", "BC"), ("mAB", "CB"), ("mAB2", "BC"), ("mAB2", "BCr"),
                     ("mBA", "mBC"), ("IA", "mBC"), ("mBA", "BC"), ("IA", "BC")):  # fmt: skip
            add({**X[p], **X[q]}, "cct:0,1")
        add({**X["AB"], **X["BC"]}, "cct:1,0")
        for p in ("AB", "mAB", "mAB2"):
            add(X[p], "cct:0")
            add(X[p], "cct:0,0")
            add(X[p], "inv:s cct:0")
        add({**X["AB"], "w/c.m3z": morph(B, C, 2), "w/d.lta": lta(0, [C, A])}, "cct:0,1,2")
        # names and formats read
        for n, d, ask in (("w/t.m3z", mor[1, 2], "w/t.m3z#0"), ("w/t.M3Z", mor[1, 2], ""), ("w/t.m3d", mor[1, 2], ""), ("w/t.dat", mor[1, 2], "w/t.dat@m3z"), ("w/t.lta", arr[0], "w/t.lta#1"), ("w/t.lta", arr[0], "w/t.lta@x"), ("w/t", arr[0], ""), ("w/t.oct", arr[0], ""), ("w/t.lta", mor[1, 2], ""), ("w/t.m3z", arr[0], ""),
                          ("w/t.lta", arr[0], "w/none.lta"), ("w/t.lta", arr[0], "w/none.m3z"), ("w/t.lta", arr[0], "w/none.xfm"), ("w/t.lta", arr[0], "w/none.dat"), ("w/t.lta", arr[0], "w/none.mgz"), ("w/t.lta", arr[0], "w"), ("w/t.lta", arr[0], "identity.nofile"), ("w/t.lta", arr[0], "w/x/identity.nofile"), ("w/t.lta", arr[0], "w/identity.nofile#3"), ("w/t.lta", arr[0], "w/identity.nofile@lta"), ("w/t.lta", arr[0], "w/identity.nofile.lta"), ("w/t.lta", b"", "")):  # fmt: skip
            add({n: d}, "prt", names=[ask or n])
        warp = self.warp33(r, B[0], 1, 1, True, True, True)
        for o in ("prt", f"inv:s smp:{bits((1, 1, 1))}", f"apl:{RA}", f"wrt:{nm('w/o.m3z')}"):
            add({"w/t.mgz": warp}, o)
        # written under every name
        for f in ({"w/t.lta": arr[0]}, {"w/t.lta": arr[1]}, {"w/t.lta": arr[14]}, {"w/t.m3z": mor[1, 2]}, {"w/t.m3z": mor[2, 1]}):  # fmt: skip
            for o in ("w/o.lta", "w/o.LTA", "w/o", "w/o.xfm", "w/o.dat", "w/o.mat", "w/o.fslmat", "w/o.oct", "w/o.m3z", "w/o.m3d", "w/o.mgz", "w/o.mgh", "w/o.nii", "w/o.nii.gz", "w/o.img", "w/o.x", "missing/o.lta", "missing/o.m3z", "missing/o.xfm", "missing/o.dat", "missing/o.fslmat", "ro/o.lta", "d"):  # fmt: skip
                add(f, f"wrt:{nm(o)}")
        for k in (-1, 0, 1, 2, 3, 4, 7):
            for o in ("w/o.m3z", "w/o.mgz", "w/o.mgh", "w/o.nii"):
                for d in (mor[2, 2], mor[1, 1]):
                    L.append(f"gcw {k} {nm('w/t.m3z')} {nm(o)} {self.fe34('w/t.m3z', d)}")
                L.append(f"gcw {k} {nm('w/t.mgz')} {nm(o)} {self.fe34('w/t.mgz', warp)}")
        # made; the switches
        for ty in (0, 1, 2, 11, 14, 15, 21, 3, -1):
            L.append(f"tal {ty} null")
            L.append(f"tal {ty} R3/4/5/1/0")
            L.append(f"tal {ty} V6/5/4/1/0/9/-/-")
        for pre in ("+env=SHOW_NEG=1 ", "+gdiag=40 ", "+gdiag=10000040 ", "+gdiag=10000000 "):
            add({"w/t.m3z": mor[1, 1]}, f"inv:s r2v:-:- v2r:-:- den:{RA} prt", pre)
            add({"w/t.lta": arr[1]}, f"inv:s apl:{RA} prt", pre)
        return [Batch("irules34", "irules34", alarm10(L), both=BOTH34, slot=SLOT6)]

    # -- parts 32 and 40 (§138, §140, §160; plans §141, §161): a volume's dimensions reordered, a label's overlap removed
    PERM3: ClassVar[list[tuple[int, int, int]]] = [
        (1, 2, 3), (1, 3, 2), (2, 1, 3), (2, 3, 1), (3, 1, 2), (3, 2, 1)
    ]  # fmt: skip

    def vol32(self, r: random.Random, ext: list[int] | None = None, ty: int | None = None, nf: int | None = None) -> str:  # fmt: skip
        """A volume of 1 to 5 voxels a side, of any type, with a geometry now and then."""
        e = ext or [r.randint(1, 5) for _ in range(3)]
        t = r.choice([0, 1, 3, 3, 4, 10, 10, 2, 6, 7]) if ty is None else ty
        f = nf or r.choice([1, 1, 2, 3])
        v = f"R{e[0]}/{e[1]}/{e[2]}/{f}/{t}" if r.random() < 0.3 else f"V{e[0]}/{e[1]}/{e[2]}/{f}/{t}/{r.randrange(256)}/-/-"  # fmt: skip
        if r.random() < 0.75:
            _, g = self.geo34(r)
            v += "/g" + ";".join(["1", *map(str, e), *[f"{to_f32bits(x):08x}" for x in g], *["00000000"] * 3, "x"])  # fmt: skip
        return v

    def ireo(self) -> list[Batch]:
        """§138: volumes of every type moved by signed permutations, now and then by numbers that are none, into a new or a
        given volume (of the right extent or another; of another type or fewer frames under FS-844 and FS-845)."""
        r = self.rng("ireo")
        L = []
        for _ in range(240):
            p = [q * r.choice([1, 1, -1]) for q in r.choice(self.PERM3)]
            if r.random() < 0.06:
                p[r.randrange(3)] = r.choice([0, 1, 2, 4, -3])
            e = [r.randint(1, 5) for _ in range(3)]
            ty = r.choice([0, 0, 1, 3, 3, 4, 10, 2, 6, 7])
            nf = r.choice([1, 1, 2, 3])
            d = "null"
            if r.random() < 0.3:
                o = [1, 1, 1]
                for i, q in enumerate(p):
                    if 1 <= abs(q) <= 3:
                        o[abs(q) - 1] = e[i]
                if r.random() < 0.25:
                    o[r.randrange(3)] += 1
                d = self.vol32(r, o, ty if r.random() < 0.9 else r.choice([0, 3]), nf + (r.random() < 0.1))  # fmt: skip
            g = r.choice(["0"] * 9 + ["40"])
            L.append(f"reo {g} {p[0]} {p[1]} {p[2]} {self.vol32(r, e, ty, nf)} {d}")
        return [Batch("ireo", "ireo", alarm10(L), both=BOTH32)]

    def iro4(self) -> list[Batch]:
        """§160: the four dimensions in every order, a value repeated now and then (FS-938)."""
        r = self.rng("iro4")
        L = []
        for _ in range(120):
            o = [1, 2, 3, 4]
            r.shuffle(o)
            if r.random() < 0.12:
                o[r.randrange(4)] = r.randint(1, 4)
            L.append(f"ro4 {' '.join(map(str, o))} {self.vol32(r)}")
        return [Batch("iro4", "iro4", alarm10(L), both=BOTH32)]

    # -- §119: curvature files and annotations as volumes; §148: TIFF images ------------------------------------

    def ival(self) -> list[Batch]:
        """§119: curvature files (new format, old, cut, other counts of values per vertex) and annotations (tables of both
        versions, none, another tag; vertices out of order or outside) read by ``MRIread``."""
        r = self.rng("ival")
        L = []
        be = lambda *v: struct.pack(f">{len(v)}i", *v)  # noqa: E731
        names = [("unknown", 25, 5, 25), ("a b", 25, 100, 40), ("c", 125, 100, 160)]
        for _ in range(200):
            n = r.randint(1, 12)
            if r.random() < 0.5:
                name = r.choice(["w/lh.curv", "w/rh.sulc", "w/x.curv", "w/lh.thickness"])
                v = [f32bits(round(r.gauss(0, 2), 3)) for _ in range(n)]
                if r.random() < 0.15:
                    v[r.randrange(n)] = r.choice(self.NONF30)
                k = n if r.random() < 0.95 else r.choice([0, -1, n + 2])
                d = b"\xff\xff\xff" + be(k, 2 * n, r.choice([1] * 12 + [0, 2])) + struct.pack(f">{n}I", *v)  # fmt: skip
                if r.random() < 0.1:
                    d = b"\0\0" + bytes([n]) + b"\0\0\x04" + b"".join(struct.pack(">h", r.randint(-500, 500)) for _ in range(n))  # fmt: skip
            else:
                name = r.choice(["w/lh.aparc.annot", "w/x.annot"])
                c = [a + 256 * b + 65536 * e for _, a, b, e in names] + [0, 77]
                e = [(i, r.choice(c)) for i in range(n)]
                if r.random() < 0.15:
                    r.shuffle(e)
                if r.random() < 0.08:
                    e[r.randrange(n)] = (r.choice([n, n + 3]), 5)
                t = [be(len(x[0]) + 1) + x[0].encode() + b"\0" + be(*x[1:], 0) for x in names]
                f = be(6) + b"c.txt\0"
                table = r.choice([be(1, -2, 3) + f + be(3) + b"".join(be(i) + x for i, x in enumerate(t)), be(1, 3) + f + b"".join(t), b"", be(2, 0)])  # fmt: skip
                d = be(n) + b"".join(be(*x) for x in e) + table
            if r.random() < 0.08:
                d = d[: r.randrange(len(d))]
            L.append(f"mrr 1 1 {xs(name.encode())} {self.file15(r, name, d)}")
        return [Batch("ival", "ival", alarm10(L), both=BOTH24, slot=SLOT6)]

    @staticmethod
    def lzw(b: bytes) -> bytes:
        """TIFF's LZW: codes from 9 bits, the highest bit first, a clear code before and an end code after (TIFF 6.0, section 13)."""
        out, bits, have = bytearray(), 0, 0

        def put(code: int, width: int) -> None:
            nonlocal bits, have
            bits, have = bits << width | code, have + width
            while have >= 8:
                have -= 8
                out.append(bits >> have & 255)
                bits &= (1 << have) - 1

        table = {bytes([i]): i for i in range(256)}
        width, nxt, w = 9, 258, b""
        put(256, 9)
        for i in range(len(b)):
            c = b[i : i + 1]
            if w + c in table:
                w += c
                continue
            put(table[w], width)
            table[w + c] = nxt
            nxt += 1
            if nxt == 511:
                width = 10
            w = c
        if w:
            put(table[w], width)
            nxt += 1
            if nxt == 511:
                width = 10
        put(257, width)
        if have:
            out.append(bits << (8 - have) & 255)
        return bytes(out)

    @classmethod
    def packed(cls, b: bytes, how: int, row: int) -> bytes:
        if how == 5:
            return cls.lzw(b)
        if how in (8, 32946):
            return zlib.compress(b)
        if how == 32773:  # PackBits, each row by itself, as literal runs
            return b"".join(bytes([len(b[i : i + row]) - 1]) + b[i : i + row] for i in range(0, len(b), row))  # fmt: skip
        return b

    def tiff(self, r: random.Random, pages: list[dict], e: str = "<") -> bytes:
        """A TIFF file (TIFF 6.0): each page's fields, then its strips or tiles, then its directory."""
        out = (b"II*\0" if e == "<" else b"MM\0*") + b"\0\0\0\0"
        link = 4
        for q in pages:
            w, h, n, bits, how = q["w"], q["h"], q.get("n", 1), q["bits"], q.get("how", 1)
            row = (w * n * bits + 7) // 8
            data = q["data"]
            per = q.get("rows", h)
            offs, sizes = [], []
            for y in range(0, h, per):
                b = self.packed(data[y * row : min(h, y + per) * row], how, row)
                offs.append(len(out))
                sizes.append(len(b))
                out += b + b"\0" * (len(b) % 2)
            f: dict[int, tuple[int, list[int]]] = {256: (3, [w]), 257: (3, [h]), 258: (3, [bits] * n), 259: (3, [how]), 262: (3, [2 if n > 1 else 1]), 273: (4, offs),
                                                   274: (3, [q.get("way", 1)]), 277: (3, [n]), 278: (4, [per]), 279: (4, sizes)}  # fmt: skip
            if "res" in q:
                f[282], f[283], f[296] = (5, [q["res"][0], 10]), (5, [q["res"][1], 10]), (3, [q["res"][2]])  # fmt: skip
            if "plane" in q:
                f[284] = (3, [q["plane"]])
            if "form" in q:
                f[339] = (3, [q["form"]] * n)
            for t in q.get("drop", ()):
                f.pop(t, None)
            blob: dict[int, bytes] = {}
            for t, (kind, v) in sorted(f.items()):
                b = struct.pack(f"{e}{len(v)}{'H' if kind == 3 else 'I'}", *v)
                if len(b) > 4:
                    blob[t] = struct.pack(f"{e}I", len(out))
                    out += b + b"\0" * (len(b) % 2)
                else:
                    blob[t] = b + b"\0" * (4 - len(b))
            here = len(out)
            out = out[:link] + struct.pack(f"{e}I", here) + out[link + 4 :]
            out += struct.pack(f"{e}H", len(f))
            for t, (kind, v) in sorted(f.items()):
                out += struct.pack(f"{e}HHI", t, kind, len(v) // (2 if kind == 5 else 1)) + blob[t]
            link = len(out)
            out += b"\0\0\0\0"
        return out

    def page(self, r: random.Random, e: str, bits: int, n: int, w: int, h: int, form: int) -> dict:
        k = w * n * h
        if bits == 32 and form == 3:
            d = struct.pack(f"{e}{k}f", *(round(r.gauss(0, 50), 3) for _ in range(k)))
        elif bits == 64:
            d = struct.pack(f"{e}{k}d", *(round(r.gauss(0, 50), 3) for _ in range(k)))
        elif bits in (16, 32):
            d = struct.pack(f"{e}{k}{'h' if bits == 16 else 'i'}", *(r.randint(-300, 3000) for _ in range(k)))  # fmt: skip
        else:
            d = r.randbytes((w * n * bits + 7) // 8 * h)
        return {"w": w, "h": h, "n": n, "bits": bits, "data": d}

    def itif(self) -> list[Batch]:
        """§148: TIFF images read by ``MRIread``: one to three pages of 8, 16 and 32 bits (whole numbers and floats, the tag that says so there or
        not), bits, doubles and colours; four codecs; strips; both orientations and one it refuses; resolutions; pages asked for by the name."""
        r = self.rng("itif")
        L = []
        for _ in range(240):
            e = r.choice("<<>")
            w, h = r.randint(1, 9), r.randint(1, 7)
            bits, n, form = r.choice([(8, 1, 1), (8, 1, 1), (16, 1, 2), (32, 1, 3), (32, 1, 3), (32, 1, 3), (32, 1, 2), (8, 3, 1), (8, 4, 1), (1, 1, 1), (64, 1, 3)])  # fmt: skip
            how, way = (
                r.choice([1, 1, 5, 32773, 8, 32946, 32946]),
                r.choice([1, 1, 4, 4, 4, 1, 4, 3]),
            )
            pages = []
            for _ in range(r.choice([1, 1, 2, 3])):
                q = self.page(r, e, bits, n, w, h, form)
                q |= {"how": how, "way": way, "rows": r.choice([h, h, 1, 2])}
                if r.random() < 0.6:
                    q["res"] = (
                        r.choice([254, 100, 720]),
                        r.choice([254, 100]),
                        r.choice([1, 2, 2, 3]),
                    )
                if r.random() < 0.6:
                    q["form"] = r.choice([form, form, 2])
                if r.random() < 0.5:
                    q["plane"] = 1
                pages.append(q)
            if r.random() < 0.05:
                pages.append(self.page(r, e, bits, n, w + 1, h, form))
            d = self.tiff(r, pages, e)
            if r.random() < 0.05:
                d = d[: r.randrange(len(d))]
            name = r.choice(["w/a.tif", "w/a.tiff", "w/A.TIF"])
            k = len(pages) - 1
            ask = name + r.choice([""] * 6 + ["#0", f"#{k}", f"#0:{k}", f"#{k}", "#4" if r.random() < 0.5 else ""])  # fmt: skip
            p = "+gdiag=10000000 " if r.random() < 0.06 else ""
            L.append(
                f"{p}mrr {r.choice([1, 1, 1, 0])} 1 {xs(ask.encode())} {self.file15(r, name, d)}"
            )
        return [Batch("itif", "itif", alarm10(L), both=BOTH35, slot=SLOT6)]

    def irules32(self) -> list[Batch]:
        """Fixed cases of §138, §140 and §160: each signed permutation of one volume, each type, given volumes that do and
        do not fit, two labels with and without points in common, each order of four."""
        L = []
        g = "/g1;3;4;5;3f800000;40000000;3f400000;bf800000;00000000;00000000;00000000;00000000;bf800000;00000000;3f800000;00000000;40a00000;c1200000;3f000000;00000000;00000000;00000000;x"  # fmt: skip
        V = f"R3/4/5/2/3{g}"
        for p in self.PERM3:
            for s in range(8):
                q = [v * (-1 if s >> i & 1 else 1) for i, v in enumerate(p)]
                L.append(f"reo 0 {q[0]} {q[1]} {q[2]} {V} null")
        for q in (
            "1 1 3",
            "0 2 3",
            "1 2 4",
            "1 2 -4",
            "-2147483648 1 3",
            "2 2 2",
            "6 1 1",
            "1 -2 -2",
        ):
            L.append(f"reo 0 {q} {V} null")
        for t in (0, 1, 2, 3, 4, 6, 7, 9, 10):
            L.append(f"reo 0 2 -3 1 V2/3/4/1/{t}/7/-/- null")
        for d in ("R5/3/4/2/3", "R5/3/4/1/3", "R5/3/4/3/3", "R4/3/5/2/3", "R5/4/3/2/3", "R5/3/5/2/3", "R5/3/4/2/0", "R5/3/4/2/4", "R5/3/4/2/1"):  # fmt: skip
            for k in ("0", "40"):
                L.append(f"reo {k} 2 3 1 {V} {d}")
        L.append(f"reo 40 -1 3 2 {V} null")
        for o in itertools.permutations((1, 2, 3, 4)):
            L.append(f"ro4 {' '.join(map(str, o))} {V}")
        for o in ("1 1 3 4", "4 4 4 4", "1 2 2 4", "2 2 1 1"):
            L.append(f"ro4 {o} {V}")
        for t in (0, 1, 2, 3, 4, 6, 7, 9, 10):
            L.append(f"ro4 4 2 1 3 V2/3/2/2/{t}/7/-/-")
        point = lambda v, dl=0: f"{v}/3f800000/40000000/40400000/-1/-1/-1/{dl}/00000000"  # noqa: E731
        lab = lambda vs: f"L{len(vs)},{len(vs)},2,{xs(b'a.label')},{xs(b's')},{xs(b'')},00000000,-" + "".join("," + point(*v) for v in vs)  # noqa: E731 # fmt: skip
        sets = ([], [(1,)], [(1,), (2,), (3,)], [(3,), (5,), (3, 1)], [(-1,), (2,)], [(-1, 1), (-1,), (9,)], [(2, 1)])  # fmt: skip
        for a in sets:
            for b in sets:
                L.append(f"lro {lab(a)} {lab(b)}")
        return [Batch("irules32", "irules32", alarm10(L), both=BOTH32)]

    # -- part 19 (§104 to §106): COR folders, bshort and bfloat volumes read and written
    @staticmethod
    def fentry(name: str, data: bytes) -> str:
        return f"F{name.encode('latin-1').hex()}:{len(data)}+0:{data.hex()}"

    #: COR-.info's lines in the writer's order: the name and an ordinary value
    INFO19 = (
        ("imnr0", "1"), ("imnr1", "2"), ("ptype", "2"), ("x", "3"), ("y", "2"), ("fov", "0.003"), ("thick", "0.001"), ("psiz", "0.001"), ("locatn", "0"),
        ("strtx", "-0.0015"), ("endx", "0.0015"), ("strty", "-0.001"), ("endy", "0.001"), ("strtz", "-0.001"), ("endz", "0.001"), ("tr", "2.500000"), ("te", "0.003000"), ("ti", "0.900000"),
        ("flip angle", "8.000000"), ("ras_good_flag", "1"), ("x_ras", "-1.000000 0.000000 0.000000"), ("y_ras", "0.000000 0.000000 -1.000000"), ("z_ras", "0.000000 1.000000 0.000000"), ("c_ras", "5.100000 -2.250000 7.000000"),
    )  # fmt: skip
    REQUIRED19 = frozenset(("imnr0", "imnr1", "ptype", "x", "y", "thick", "psiz", "strtx", "endx", "strty", "endy", "strtz", "endz"))  # fmt: skip

    def icor(self) -> list[Batch]:
        """§104: COR folders of 1 to 4 slices read by every form of the name, whole or as a header: headers with other
        numbers, missing, repeated or bare lines, transforms, slices cut or missing."""
        r = self.rng("icor")
        L = []
        for _ in range(360):
            a, n = r.choice([1, 1, 1, 0, 3, -1]), r.randint(1, 4)
            w, h = r.randint(1, 5), r.randint(1, 4)
            val = {
                "imnr0": str(a), "imnr1": str(a + n - 1), "x": str(w), "y": str(h),
                "thick": r.choice(["0.001", "0.001", "0.002", "1e-3", "0.0015"]), "psiz": r.choice(["0.001", "0.001", "0.0009375"]),
                "ptype": r.choice(["2", "2", "2", "0"]), "ras_good_flag": r.choice(["1", "1", "0"]),
                "flip angle": r.choice(["8.000000", "0.000000", "7", "-12.5", "x", ""]),
                "tr": r.choice(["2.5", "0", "nan", "1e40", "abc"]), "fov": r.choice(["0.003", "0.256", "1e3x"]),
            }  # fmt: skip
            lines = [(k, val.get(k, v)) for k, v in self.INFO19]
            c = r.random()
            if c < 0.12:
                lines.pop(r.randrange(len(lines)))
            elif c < 0.2:
                i = r.randrange(len(lines))
                lines.insert(r.randrange(len(lines)), (lines[i][0], r.choice(["7", "0.5", "", "zz", "-3.5e-3"])))  # fmt: skip
            elif c < 0.25:
                i = r.randrange(len(lines))
                lines[i] = (lines[i][0], "")
            elif c < 0.3:
                lines = [(k, v) for k, v in lines if k[1:] != "_ras"]
            elif c < 0.33:
                lines.insert(0, ("junk line", "1 2 3"))
            files = [self.fent("D", "w/c")]
            if r.random() < 0.3:
                x = r.choice(["t.xfm", "t.xfm", "none.xfm", "/no/such.xfm", "../t2.xfm"])
                lines.append((r.choice(["xform", "transform"]), x))
                if x == "t.xfm":
                    files.append(self.fentry("w/c/t.xfm", self.xfm_text(r)))
                elif x == "../t2.xfm":
                    files.append(self.fentry("w/t2.xfm", self.xfm_text(r)))
                elif r.random() < 0.5:
                    files += [self.fent("D", "w/transforms"), self.fentry("w/transforms/talairach.xfm", self.xfm_text(r))]  # fmt: skip
            text = "".join(f"{k} {v}\n" for k, v in lines)
            if r.random() < 0.04:
                text = text[:-1]
            files.append(self.fentry("w/c/COR-.info", text.encode()))
            for i in range(n):
                v = bytes(r.randrange(256) for _ in range(w * h))
                k = r.random()
                if k < 0.02:
                    continue
                files.append(self.fentry(f"w/c/COR-{a + i:03d}", v[: r.randrange(len(v))] if k < 0.04 else v + b"zz" if k < 0.08 else v))  # fmt: skip
            nm = r.choice(["w/c"] * 6 + ["w/c/", "w/c/", "w/c/COR-001", "w/c/COR-.info", "w/c/x", "w/none", "w/c#0", "w/c@cor"])  # fmt: skip
            p = (
                "+gdiag=10000040 "
                if r.random() < 0.1
                else "+gdiag=40 "
                if r.random() < 0.05
                else ""
            )
            x = "mrd" if r.random() < 0.75 else "mrh"
            L.append(f"{p}{x} {r.choice([-1, 0])} 1 {xs(nm.encode())} {','.join(files)}")
        return [Batch("icor", "icor", alarm10(L), both=BOTH19, slot=SLOT6)]

    def bhdr19(self, r: random.Random, w: int, h: int, d: int, f: int) -> bytes:
        """A ``.bhdr`` file: every line form, some lines missing, unknown, repeated or without a number."""
        num = lambda: f"{r.choice([0, 1, -1, 5.5, -32.25, 120, 1e-3]):f}"  # noqa: E731
        rows = [("cols", str(w)), ("rows", str(h)), ("nslices", str(d)), ("n_time_points", str(f)), ("slice_thick", r.choice(["1.000000", "3.5"]))]  # fmt: skip
        ext = {
            "top_left": (0.0, 0.0),
            "top_right": (float(w), 0.0),
            "bottom_right": (float(w), float(h)),
        }
        o = [r.uniform(-50, 50) for _ in range(3)]
        for k, (a, b) in ext.items():
            for i, c in enumerate("ras"):
                q = o[i] + (a if i == 0 else 0.0) + (-b if i == 2 else 0.0)
                rows.append((f"{k}_{c}", f"{q:f}" if r.random() < 0.95 else num()))
        rows += [(f"normal_{c}", v) for c, v in zip("ras", ("0.000000", "1.000000", "0.000000"), strict=True)]  # fmt: skip
        rows += [("image_te", "0.003"), ("image_tr", r.choice(["2.000000", "", "x"])), ("image_ti", "0.9"), ("flip_angle", "0.157")]  # fmt: skip
        for _ in range(r.choice([0, 0, 0, 1, 2])):
            i = r.randrange(len(rows))
            k = r.random()
            if k < 0.4:
                rows.pop(i)
            elif k < 0.6:
                rows[i] = (rows[i][0], "")
            elif k < 0.8:
                rows.insert(i, ("comment", "7"))
            else:
                rows.append((rows[i][0], num()))
        t = "".join(f"{k:>16s}: {v}\n" for k, v in rows)
        return (t if r.random() < 0.95 else t[:-1]).encode()

    def ibvl(self) -> list[Batch]:
        """§105: bshort and bfloat volumes of 1 to 3 slices read by every form of the name, with and without a geometry
        file, in both byte orders, headers and slices damaged."""
        r = self.rng("ibvl")
        L = []
        for _ in range(360):
            fl = r.random() < 0.5
            ex = "bfloat" if fl else "bshort"
            st = r.choice(["b", "b", "x_y", "b.c"])
            w, h, d, f = r.randint(1, 4), r.randint(1, 3), r.randint(1, 3), r.choice([1, 1, 2, 3])
            le = r.random() < 0.4
            files = []
            for i in range(d):
                t = f"{h} {w} {f} {int(le)}\n"
                k = r.random()
                if k < 0.03:
                    t = r.choice([f"{h} {w}\n", f"{h} {w} {f}\n", f"{h}  {w}\n{f}\t{int(le)}", "", f"{h} {w} {f} 7"])  # fmt: skip
                n = w * h * f
                o = "<" if le else ">"
                v = b"".join(struct.pack(o + "I", self.fbit(r)) for _ in range(n)) if fl else b"".join(struct.pack(o + "h", r.randint(-32768, 32767)) for _ in range(n))  # fmt: skip
                q = r.random()
                if q < 0.03:
                    v = v[: r.randrange(len(v))]
                if q >= 0.985:
                    continue
                files += [self.fentry(f"w/{st}_{i:03d}.hdr", t.encode()), self.fentry(f"w/{st}_{i:03d}.{ex}", v)]  # fmt: skip
            if r.random() < 0.5:
                files.append(self.fentry(f"w/{st}.bhdr", self.bhdr19(r, w, h, d, f)))
            t = 9 if fl else 8
            nm, t = r.choice([(f"w/{st}_000.{ex}", -1), (f"w/{st}_000.{ex}", -1), (f"w/{st}.{ex}", t), (f"w/{st}_001.{ex}", -1), (f"w/{st}_.{ex}", -1), (f"w/{st}", t), (f"w/{st}.bhdr", -1), (f"w/{st}.bhdr", 23), ("w/none.bshort", -1)])  # fmt: skip
            p = "+gdiag=10000040 " if r.random() < 0.08 else ""
            L.append(f"{p}{'mrd' if r.random() < 0.8 else 'mrh'} {t} 1 {xs(nm.encode())} {','.join(files) or '-'}")  # fmt: skip
        return [Batch("ibvl", "ibvl", alarm10(L), both=BOTH19, slot=SLOT6)]

    def iwcb(self) -> list[Batch]:
        """§104 and §105: volumes written as COR folders, bshort, bfloat and bhdr files (part 14's kinds of volumes)."""
        r = self.rng("iwcb")
        L = []
        for _ in range(400):
            t = r.choice([0, 0, 0, 8, 8, 9, 9, 23])
            f = "-"
            if t == 0:
                nm = r.choice(["w/c", "w/c", "w/c/", "w/new/c", "w/f"])
                f = self.fentry("w/f", b"x") if nm == "w/f" else self.fent("D", "w/c") if r.random() < 0.3 else "-"  # fmt: skip
                v = self.nvol14(r, types=(0, 0, 0, 0, 0, 0, 0, 4, 1, 3))
                if v[0] == "V" and r.random() < 0.8:  # as many frames as COR holds
                    q = v.split(" ", 1)
                    e = q[0].split("/")
                    if e[3] != "1" and "frm:" not in v and "vox:" not in v:
                        e[3] = "1"
                        v = " ".join(["/".join(e), *q[1:]])
            else:
                ex = {8: "bshort", 9: "bfloat", 23: "bhdr"}[t]
                nm = r.choice([f"w/o.{ex}", f"w/o_000.{ex}", "w/o", "w/o_000", f"w/no/o.{ex}", f"w/a_b.{ex}"]) if t != 23 else r.choice(["w/o.bhdr", "w/o.bhdr", "w/o_000.bhdr", "w/no/o.bhdr"])  # fmt: skip
                v = self.nvol14(r, types=(4, 4, 3, 3, 3, 0, 1, 10))
                q = v.split(" ", 1)
                e = q[0].split("/")
                own = {8: "4", 9: "3", 23: r.choice("34")}[t]
                if e[4] != own and r.random() < 0.9 and "frm:" not in v and "vox:" not in v:
                    e[3] = "1"  # a converted volume of several frames: FS-671
                    v = " ".join(["/".join(e), *q[1:]])
            p = "+env=BFILE_LITTLE_ENDIAN=1 " if t and r.random() < 0.3 else ""
            if r.random() < 0.08:
                p += "+gdiag=10000040 "
            L.append(f"{p}mwx {t} -1 {xs(nm.encode())} {f} {v}")
        return [Batch("iwcb", "iwcb", alarm10(L), both=BOTH19)]

    def irules19(self) -> list[Batch]:
        """Fixed cases of §104 and §105: each header line alone missing, bare, repeated and in another form; the flip line's
        column; the transform's places; the folder's names; slices missing and cut; the slice numbers' forms; the
        bvolumes' stems, orders, counts and geometry lines; the writers' names, types, orientations and slice numbers."""
        L = []
        nm = lambda s: xs(s.encode())  # noqa: E731
        F = self.fentry
        base = [f"{k} {v}\n" for k, v in self.INFO19]
        sl = [F(f"w/c/COR-{i:03d}", bytes(range(10 * i, 10 * i + 6))) for i in (1, 2)]
        d = self.fent("D", "w/c")

        def cor(lines: list[str], how: str = "mrd 0 1", name: str = "w/c", more: list[str] | None = None, pre: str = "") -> None:  # fmt: skip
            files = [
                d,
                F("w/c/COR-.info", "".join(lines).encode()),
                *(sl if more is None else more),
            ]
            L.append(f"{pre}{how} {nm(name)} {','.join(files)}")

        cor(base)
        cor(base, "mrh 0 1")
        for i, (k, v) in enumerate(self.INFO19):
            cor(base[:i] + base[i + 1 :])
            for q in (
                k,
                f"{k} ",
                f"{k}\t{v}",
                f" {k} {v}",
                f"{k}  {v} trailing",
                f"{k} zz",
                f"{k} 1e-3",
            ):
                cor([*base[:i], q + "\n", *base[i + 1 :]])
            cor([*base, f"{k} {v.split()[0]}9\n"])
        cor([])
        cor([x for x in base if x.split()[0] not in self.REQUIRED19])
        cor([x for x in base if "_ras " not in x], pre="+gdiag=10000040 ")
        cor([x for x in base if "_ras " not in x])
        for q in ("flip angle 90", "flip angl 90", "flip       90", "flip 90", "flip 12345678901", "flip_angle 90", "flip angle", "flip"):  # fmt: skip
            i = 18
            cor([*base[:i], q + "\n", *base[i + 1 :]])
            cor([*base, q + "\n"])
        xfm = b"MNI Transform File\nTransform_Type = Linear;\nLinear_Transform =\n 1 0 0 1.5\n 0 1 0 -2\n 0 0 1 3;\n"
        for word in ("xform t.xfm", "transform t.xfm", "xform", "xform none.xfm", "xform t.xfm extra", "xform /no/t.xfm"):  # fmt: skip
            for side in ([], [F("w/c/t.xfm", xfm)], [self.fent("D", "w/transforms"), F("w/transforms/talairach.xfm", xfm)], [F("w/c/t.xfm", b"nothing")]):  # fmt: skip
                cor([*base, word + "\n"], more=[*sl, *side])
        for n in ("w/c", "w/c/", "w/c//", "w/c/COR-001", "w/c/COR-.info", "w/c/COR-", "w/c/none", "w/none", "w/none/", "w/f", "w/f/x", "w/c/COR-001/"):  # fmt: skip
            for t in (-1, 0):
                cor(base, f"mrd {t} 1", n, [*sl, F("w/f", b"x")])
        cor(base, more=[])
        cor(base, more=sl[:1])
        cor(base, more=[sl[0], F("w/c/COR-002", b"abc")])
        for a, b in ((0, 1), (-1, 0), (999, 1000), (2, 1), (1, 1), (5, 3)):
            t = [f"imnr0 {a}\n", f"imnr1 {b}\n", *base[2:]]
            cor(t, more=[F(f"w/c/COR-{i:03d}", bytes(range(6))) for i in range(a, b + 1)])
        # bvolumes
        S = struct.pack
        sv = {i: S(">6h", *range(10 * i, 10 * i + 6)) for i in range(3)}
        fv = {i: S(">6f", *(10.5 * i + k for k in range(6))) for i in range(3)}
        hd = b"2 3 1 0\n"

        def bv(files: list[str], name: str = "w/b_000.bshort", how: str = "mrd -1 1", pre: str = "") -> None:  # fmt: skip
            L.append(f"{pre}{how} {nm(name)} {','.join(files) or '-'}")

        def slices(s: str, ex: str, ns: tuple[int, ...] = (0, 1), h: bytes = hd) -> list[str]:
            v = sv if ex == "bshort" else fv
            return [
                x for i in ns for x in (F(f"w/{s}_{i:03d}.hdr", h), F(f"w/{s}_{i:03d}.{ex}", v[i]))
            ]

        geom = b"".join(b"%16s: %s\n" % (k, v) for k, v in (
            (b"cols", b"3"), (b"rows", b"2"), (b"nslices", b"2"), (b"n_time_points", b"1"), (b"slice_thick", b"2.5"), (b"top_left_r", b"10"), (b"top_left_a", b"-20"), (b"top_left_s", b"30"),
            (b"top_right_r", b"4"), (b"top_right_a", b"-20"), (b"top_right_s", b"30"), (b"bottom_right_r", b"4"), (b"bottom_right_a", b"-20"), (b"bottom_right_s", b"27"),
            (b"normal_r", b"0"), (b"normal_a", b"1"), (b"normal_s", b"0"), (b"image_te", b"0.003"), (b"image_tr", b"2"), (b"image_ti", b"0.9"), (b"flip_angle", b"0.157")))  # fmt: skip
        for ex in ("bshort", "bfloat"):
            for h in (hd, b"2 3 1 1\n", b"2 3 1\n", b"2 3\n", b"", b"2 3 1 0", b" 2\n3\n1\n0\n", b"3 2 1 0\n", b"2 3 2 0\n", b"2 3 0 0\n", b"-1 3 1 0\n", b"2 3 1 -5\n"):  # fmt: skip
                bv(slices("b", ex, h=h), f"w/b_000.{ex}")
                bv([*slices("b", ex, h=h), F("w/b.bhdr", geom)], f"w/b_000.{ex}")
            for n in (f"w/b.{ex}", f"w/b_000.{ex}", f"w/b_001.{ex}", f"w/b_.{ex}", f"w/b_0000.{ex}", f"w/b_00.{ex}", f"w/_000.{ex}", f"w/.{ex}", "w/b.bhdr", f"w/none_000.{ex}"):  # fmt: skip
                bv(slices("b", ex), n)
                bv([*slices("b", ex), F("w/b.bhdr", geom)], n)
                bv([*slices("b", ex), F("w/b.bhdr", geom)], n, "mrh -1 1")
            bv(slices("b", ex, (0, 2)), f"w/b_000.{ex}")
            bv([F("w/b_000.hdr", hd)], f"w/b_000.{ex}")
            bv(slices("b", ex)[1:], f"w/b_000.{ex}")
        for i, ln in enumerate(geom.split(b"\n")[:-1]):
            g = geom.split(b"\n")[:-1]
            k = ln.split(b":")[0]
            for q in (None, k + b":", k + b": zz", k.strip() + b": 1", k + b":7", k + b" : 7"):
                t = b"\n".join(g[:i] + ([] if q is None else [q]) + g[i + 1 :]) + b"\n"
                bv([*slices("b", "bshort"), F("w/b.bhdr", t)])
        for t in (b"", b"\n", geom[:-1], geom.replace(b"\n", b"\r\n"), b"\0\n" + geom):
            bv([*slices("b", "bshort"), F("w/b.bhdr", t)])
        bv(slices("b", "bshort"), pre="+gdiag=10000040 ")
        # the writers
        for t, names in ((0, ("w/c", "w/c/", "w/f", "w/no/c", "ro/c")), (8, ("w/o.bshort", "w/o_000.bshort", "w/o", "w/o_000", "w/o_12.bshort", "w/_000.bshort", "w/no/o.bshort")), (9, ("w/o.bfloat", "w/o_001.bfloat", "w/o.bshort")), (23, ("w/o.bhdr", "w/o_000.bhdr", "w/o.b.bhdr"))):  # fmt: skip
            for n in names:
                for ty in (0, 4, 3, 1, 2, 10):
                    if t == 0 and ty != 0 and n != "w/c":
                        continue
                    L.append(
                        f"mwx {t} -1 {nm(n)} {F('w/f', b'x')} V3/2/2/{2 if ty == {8: 4, 9: 3, 23: 4}.get(t) else 1}/{ty}/1/-/-"
                    )
        for t, n in ((0, "w/c"), (8, "w/o.bshort"), (9, "w/o.bfloat"), (23, "w/o.bhdr")):
            ty = {0: 0, 8: 4, 9: 3, 23: 4}[t]
            for p in ((0, 1, 2), (0, 2, 1), (1, 0, 2), (1, 2, 0), (2, 0, 1), (2, 1, 0)):
                c = [0.0] * 9
                for k in range(3):
                    c[3 * k + p[k]] = -1.0 if k == 1 else 1.0
                g = ",".join(f"{to_f32bits(x):08x}" for x in (1.0, 2.0, 3.0, *c, 5.0, -6.0, 7.0))
                L.append(f"mwx {t} -1 {nm(n)} - V3/2/2/1/{ty}/1/-/- geo:{g} scn:{to_f32bits(2300.0):08x},{f64bits(0.14):016x},{to_f32bits(2.98):08x},{to_f32bits(900.0):08x},{to_f32bits(256.0):08x} ras:1")  # fmt: skip
            L.append(f"mwx {t} -1 {nm(n)} - H3/2/2/1/{ty}/1/-/-")
            L.append(
                f"mwx {t} -1 {nm(n)} - V3/2/2/1/{ty}/1/-/- xfm:{xs(b'/data/t.xfm')} cmd:{xs(b'x')}"
            )
        return [Batch("irules19", "irules19", alarm10(L), both=BOTH19, slot=SLOT6)]


def alarm1(lines: list[str]) -> list[str]:
    """Part 5's lines with an alarm of 1 second (unless a line sets another): a reader
    that goes through a matrix of a size it could not allocate does not end, and every other call
    takes milliseconds."""
    return [ln if ln.startswith("@") else "@1 " + ln for ln in lines]


def alarm3(lines: list[str]) -> list[str]:
    """Part 9's groups (relay 37: two ``icra`` calls of a few milliseconds reached a 1-second alarm in one of the
    four runs while the machine's load was about 25, oracle-cache disputes of 2026-12-20) and ``imat4`` and
    ``imatz`` with an alarm of 3 seconds (relay 34, ``alarm_times.py``): their calls
    that finish with a result take at most 0.8 seconds in any of the four runs (the guard allocator's
    included); the others end by a crash when the address space is full (after 0.3 to 6 seconds, as
    the reading goes) or never, and both count as no result (``Batch.timeout_unstable``)."""
    return [ln if ln.startswith("@") else "@3 " + ln for ln in lines]


def alarm10(lines: list[str]) -> list[str]:
    """Parts 11 and 12's groups with an alarm of 10 seconds: none of their calls reads or writes for ever (each
    finishes in milliseconds), but in relay 39's trial at a load of 90 to 145 (nine agents building)
    five tiny writes of ``imwrw`` reached a 3-second alarm in one of the four runs, at random lines."""
    return [ln if ln.startswith("@") else "@10 " + ln for ln in lines]


def gz_stored(p: bytes, final: int = 1) -> bytes:
    """A deflate stored block holding p (RFC 1951 §3.2.4), final or not."""
    return bytes([final]) + struct.pack("<HH", len(p), len(p) ^ 0xFFFF) + p


def gz_member(
    p: bytes,
    flg: int = 0,
    extra: bytes = b"",
    name: bytes = b"",
    comment: bytes = b"",
    hcrc: int | None = None,
    method: int = 8,
    crc: int | None = None,
    isize: int | None = None,
    body: bytes | None = None,
) -> bytes:
    """A gzip member (RFC 1952) holding p in one stored block, its fields chosen by flg; the
    header CRC, CRC-32, length and body may be given wrong."""
    h = bytes([0x1F, 0x8B, method, flg]) + bytes(4) + b"\x00\x03"
    if flg & 4:
        h += struct.pack("<H", len(extra)) + extra
    if flg & 8:
        h += name + b"\x00"
    if flg & 16:
        h += comment + b"\x00"
    if flg & 2:
        h += struct.pack("<H", (zlib.crc32(h) & 0xFFFF) if hcrc is None else hcrc)
    b = gz_stored(p) if body is None else body
    t = struct.pack(
        "<II", zlib.crc32(p) if crc is None else crc, len(p) if isize is None else isize
    )
    return h + b + t


# ---- part 2's encodings (README.md, "Encodings of part 2") --------------------------------------


def be32(v: int) -> bytes:
    return (v % 2**32).to_bytes(4, "big")


def be64(v: int) -> bytes:
    return (v % 2**64).to_bytes(8, "big")


def fb(bits: int) -> bytes:
    """A float's bits as a file holds them (big-endian)."""
    return bits.to_bytes(4, "big")


def f32bits(x: float) -> int:
    return struct.unpack(">I", struct.pack(">f", x))[0]


def to_f32bits(x: float) -> int:
    """A double rounded to float (a NaN as the default quiet NaN, out of range as infinity)."""
    if x != x:
        return 0x7FC00000
    try:
        return f32bits(x)
    except OverflowError:
        return 0x7F800000 if x > 0 else 0xFF800000


def f64bits(x: float) -> int:
    return struct.unpack(">Q", struct.pack(">d", x))[0]


def mtok(rows: int, cols: int, bits: list[int]) -> str:
    return f"m{rows}/{cols}" + "".join(f"/{b:08x}" for b in bits)


def gtok(ints: list[int], fl: list[int], field: bytes) -> str:
    return (
        "g"
        + ",".join(str(i) for i in ints)
        + ","
        + ",".join(f"{x:08x}" for x in fl)
        + ","
        + xs(field.rstrip(b"\x00"))
    )


def ctok(v: int, n: int, fn: bytes, ents: list) -> str:
    s = f"c{v},{n},{xs(fn)}"
    for i, nm, ri, gi, bi, ai in ents:
        s += f",{i}/{xs(nm)}/{ri}/{gi}/{bi}/{ai}"
    return s


def ftok(v: list) -> str:
    f = [str(v[0])] + [f"{x:08x}" for x in v[1:6]] + [f"{v[6]:016x}", str(v[7])]
    f += [f"{x:08x}" for x in v[8:19]] + [str(v[19]), xs(v[20].rstrip(b"\x00")), str(v[21]), v[22]]
    f += [f"{v[23]:08x}", str(v[24])] + [f"{x:016x}" for x in v[25:32]]
    for i in range(4):
        f += [str(v[32 + 3 * i]), str(v[33 + 3 * i]), f"{v[34 + 3 * i]:016x}"]
    return "f" + ",".join(f)


def matrix_text(bits: list[int], word: bytes = b"Matrix") -> bytes:
    """A matrix tag's text as FreeSurfer's writers make it (the input of the readers here)."""
    t = word
    for b in bits:
        t += f" {struct.unpack('>f', b.to_bytes(4, 'big'))[0]:10f}".encode()
    return t


GROUPS = [
    "iread",
    "izread",
    "iwrite",
    "inames",
    "ifiles",
    "itsv",
    "iswap",
    "irules1",
    "irules1b",
    "itags",
    "ictab",
    "ivgs",
    "ifst",
    "irules2",
    "inpy",
    "igii",
    "idti",
    "irules3",
    "ifmt",
    "iident",
    "isig",
    "idcm",
    "irules4",
    "imos",
    "imatw",
    "imat4",
    "imat5",
    "imatz",
    "irules5",
    "imgh",
    "itag6",
    "ixfm",
    "ireg",
    "ireglta",
    "irules6",
    "ibsp",
    "ibrk",
    "ibvx",
    "ibkr",
    "irules7",
    "iial",
    "iimg",
    "iscl",
    "ired",
    "irules8",
    "icra",
    "ictq",
    "ictw",
    "ictr",
    "irules9",
    "ireg10",
    "ilab",
    "ilabw",
    "ictl",
    "iatb",
    "irules10",
    "imwr",
    "imwrw",
    "ilps",
    "irules11",
    "ilcv",
    "imwf",
    "imwfw",
    "irules12",
    "imgw",
    "itgw",
    "irules13",
    "inii",
    "inif",
    "irules14",
    "inir",
    "inip",
    "irules15",
    "iana",
    "ianw",
    "irules16",
    "icor",
    "ibvl",
    "iwcb",
    "irules19",
    "irea",
    "irnn",
    "irules30",
    "icnf",
    "irules31",
    "im3z",
    "iwrp",
    "irules33",
    "ioseeds",
    "icma",
    "itrl",
    "itrm",
    "itrc",
    "igcw",
    "irules34",
    "ireo",
    "iro4",
    "irules32",
    "ival",
    "itif",
]

# ---- running ------------------------------------------------------------------------------------

BASE_ENV = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "OMP_NUM_THREADS": "1"}
#: The guard runs: the guard allocator past the end and before the start, with two fill bytes.
GUARDS = (("over", "90"), ("under", "165"))
NOTICE = re.compile(rb"^upstream defect (\S+) .*$\n?", re.M)
#: Variables that let FreeSurfer's licence check find a licence file, and its diagnostic level:
#: never set by a line or a batch (no command of this probe reaches the check: README.md).
LICENCE_VARS = frozenset({"FREESURFER_HOME", "FS_LICENSE", "DIAG_NO"})
#: The commands that can reach the licence check (part 6's: ``licence_reach.py`` on the probe, README.md,
#: "The licence check"): never with a diagnostic level above 0 (``+gdiagno=``)
LICENCE_COMMANDS = frozenset(
    {
        "gcw",
        "mgr",
        "mrd",
        "mrh",
        "mri",
        "mrr",
        "mrx",
        "mwf",
        "mwr",
        "mwt",
        "mwx",
        "rrm",
        "rrr",
        "trn",
        "xfm",
    }
)


def parse(out: bytes) -> list[bytes]:
    return out.split(b"\n")[:-1] if out.endswith(b"\n") else out.split(b"\n")


def decode(line: bytes) -> tuple[bytes, bytes, bytes]:
    """The result, standard output and standard error of a line."""
    res, _, streams = line.rpartition(b" | ")
    parts = streams.split(b" ")
    o = bytes.fromhex(parts[0][1:].decode()) if parts and parts[0].startswith(b"x") else b""
    e = (
        bytes.fromhex(parts[1][1:].decode())
        if len(parts) > 1 and parts[1].startswith(b"x")
        else b""
    )
    return res, o, e


def licence_guard(b: Batch) -> None:
    """Refuses a batch that sets a variable of ``LICENCE_VARS`` (by a line or the batch)."""
    bad = sorted(LICENCE_VARS & set(b.env))
    if bad:
        raise SystemExit(f"{b.name}: the batch sets {', '.join(bad)} (the licence check)")
    for ln in b.lines:
        level = -1
        for tok in re.split(r"[ \t]+", ln.strip(" \t")):
            if tok.startswith("+env=") and tok[5:].split("=", 1)[0] in LICENCE_VARS:
                raise SystemExit(f"{b.name}: a line sets {tok[5:]} (the licence check)")
            if tok.startswith("+gdiagno="):
                m = re.match(r"[ \t\n\v\f\r]*([+-]?\d+)", tok[9:])
                level = int(m.group(1)) if m else 0
            elif tok and tok[0] not in "@+":
                if level > 0 and tok in LICENCE_COMMANDS:
                    raise SystemExit(f"{b.name}: a diagnostic level on {tok} (the licence check)")
                break


class Runner:
    def __init__(self, probe: Path, scratch: Path, use_cache: bool) -> None:
        self.probe = probe
        self.guard = probe.parent / "guard_malloc.so"
        self.work = scratch / "work"
        self.work.mkdir(parents=True, exist_ok=True)
        self.cache = None
        if use_cache:
            try:
                from larmorx_validation import oracle_cache

                self.cache = oracle_cache
            except ImportError:
                print(
                    "note: larmorx_validation not importable: the probe runs without the cache",
                    file=sys.stderr,
                )

    def batch_arg(self, path: Path) -> str:
        """The batch file as the probe's argument: its name relative to the working folder
        (``../batch/<name>.txt``), so that the arguments, which lie at the top of the probe's stack,
        have the same length whatever the scratch folder's name (spec finisher's relay 26: with the
        absolute name, the stack below moved with that name's length, and lines whose result takes
        memory FreeSurfer never wrote changed with it, the hashes too)."""
        return os.path.relpath(path, self.work)

    def _run(self, argv: list[str], env: dict[str, str], never: str) -> bytes:
        if self.cache is not None:
            pol = self.cache.Policy(threads=1, family="freesurfer", never=never)
            c = self.cache.run(
                argv, env=env, cwd=self.work, policy=pol, timeout=7200, runner="freesurfer-io-probe"
            )
            if c.returncode != 0:
                raise SystemExit(f"{argv[0]} failed ({c.returncode}): {c.stderr[-2000:]}")
            return c.stdout_bytes
        p = subprocess.run(
            argv, env=env, cwd=self.work, capture_output=True, timeout=7200, check=False
        )
        if p.returncode != 0:
            raise SystemExit(f"{argv[0]} failed ({p.returncode}): {p.stderr[-2000:]!r}")
        return p.stdout

    def probe_runs(self, b: Batch, path: Path) -> tuple[list[bytes], list[bool]]:
        """The probe's lines, and which of them depend on memory FreeSurfer does not own or never
        wrote: those whose results differ between the plain run, a second plain run with the stack
        below each call zeroed (MALLOC_PERTURB_=0, which leaves glibc's allocator as it is) and the
        two guard runs."""
        licence_guard(b)
        env = dict(BASE_ENV, **b.env)
        argv = [str(self.probe), "batch", self.batch_arg(path)]
        if b.fixed_layout:
            # without address-space randomization: each of the four runs then sees the same addresses
            # every time, so a line whose result depends on an address (memory contents that hold
            # one) is classified the same way in every session; the runs still differ from one another
            # (their environments move the stack, the guard allocator moves the heap)
            argv = ["setarch", "-R", *argv]
        plain = parse(self._run(argv, env, b.never))
        others = [parse(self._run(argv, dict(env, MALLOC_PERTURB_="0"), b.never))]
        for mode, fill in GUARDS if b.guards else ():
            genv = dict(env, LD_PRELOAD=str(self.guard), MALLOC_GUARD_=mode, MALLOC_PERTURB_=fill)
            others.append(parse(self._run(argv, genv, b.never)))
        memory = [any(o[i] != plain[i] for o in others) for i in range(len(plain))]
        return plain, memory

    def candidate_run(self, cand: Path, b: Batch, path: Path, mode: str) -> list[bytes]:
        licence_guard(b)
        env = dict(BASE_ENV, **b.env, LARMORX_UPSTREAM_DEFECTS=mode)
        argv = [str(cand), "batch", self.batch_arg(path)]
        if b.fixed_layout:
            # the same layout as the probe's runs (the probe as its own candidate then repeats its
            # plain run's memory contents)
            argv = ["setarch", "-R", *argv]
        p = subprocess.run(
            argv,
            env=env,
            cwd=self.work,
            capture_output=True,
            timeout=7200,
            check=False,
        )
        return parse(p.stdout)


def all_batches(gen: Gen, groups: list[str]) -> list[Batch]:
    out = []
    for g in groups:
        out += getattr(gen, g)()
    for b in out:
        licence_guard(b)
    return out


def write_batch(scratch: Path, b: Batch) -> Path:
    d = scratch / "batch"
    d.mkdir(parents=True, exist_ok=True)
    p = d / f"{b.name}.txt"
    # every call gets 10 seconds (the probe's own alarm is 2): the guard runs' allocations are slow,
    # and a call that ran out of time in one run only would count as memory
    p.write_text(
        "".join(f"@10 {ln}\n" if ln[:1] != "@" else ln + "\n" for ln in b.lines), encoding="latin-1"
    )
    return p


def only_tails(theirs: bytes, mine: bytes) -> bool:
    """Whether two answers differ only where FreeSurfer's holds the bytes that stand after a name's end in its field of 512 (a token
    ``x00...``) and the clean room's holds none (``x``): larmorx keeps a name, not what was in its place before (the orchestrator,
    2026-12-23, item 459 of the library's clean room)."""
    a, b = theirs.split(b" "), mine.split(b" ")
    pairs = [(p, q) for p, q in zip(a, b, strict=False) if p != q]
    return len(a) == len(b) and all(p[:3] == b"x00" and q == b"x" for p, q in pairs)


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("command", choices=["list", "refs", "compare"])
    ap.add_argument("--probe", type=Path)
    ap.add_argument("--candidate", type=Path)
    ap.add_argument("--scratch", type=Path, required=True)
    ap.add_argument("--mode", choices=["reproduce", "fix"], default="reproduce")
    ap.add_argument("--groups", default=",".join(GROUPS))
    ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("--no-cache", action="store_true")
    ap.add_argument("--dump", type=Path, help="refs: also write each group's lines here")
    a = ap.parse_args()
    groups = [g for g in a.groups.split(",") if g]
    unknown = [g for g in groups if g not in GROUPS]
    if unknown:
        ap.error(f"unknown groups {unknown}; the groups: {', '.join(GROUPS)}")
    scratch = a.scratch.resolve()
    batches = all_batches(Gen(a.seed), groups)
    if a.command == "list":
        per: Counter[str] = Counter()
        for b in batches:
            for ln in b.lines:
                print(f"{b.group}: {ln[:150]}")
            per[b.group] += len(b.lines)
        for g in groups:
            print(f"{g:10s} {per[g]:6d} calls", file=sys.stderr)
        return 0
    if a.probe is None:
        ap.error("--probe is needed")
    runner = Runner(a.probe.resolve(), scratch, not a.no_cache)
    if a.command == "refs":
        digest: dict[str, hashlib._Hash] = {}
        counts: dict[str, Counter[str]] = {}
        for b in batches:
            path = write_batch(scratch, b)
            plain, memory = runner.probe_runs(b, path)
            d = digest.setdefault(b.group, hashlib.sha256())
            c = counts.setdefault(b.group, Counter())
            for ln, mem in zip(plain, memory, strict=True):
                # a memory line, or one where FreeSurfer crashed, may change from run to run: only
                # its place counts
                head = ln.split(b" ", 1)[0].decode()
                unstable = mem or head == "CRASH" or (b.timeout_unstable and head == "TIMEOUT")
                d.update(b"<memory>\n" if unstable else ln + b"\n")
                c["calls"] += 1
                c["unstable"] += unstable
                c[head] += head in ("TIMEOUT", "EXIT")
            if a.dump:
                a.dump.mkdir(parents=True, exist_ok=True)
                with (a.dump / f"{b.group}.txt").open("ab") as f:
                    for src, ln, mem in zip(b.lines, plain, memory, strict=True):
                        f.write(
                            f"== {src[:300]}{'  [memory]' if mem else ''}\n".encode() + ln + b"\n"
                        )
        for g in groups:
            c = counts[g]
            print(
                f"{g:10s} {c['calls']:6d} calls {c['unstable']:5d} memory-or-crash "
                f"{c['EXIT']:4d} exit {c['TIMEOUT']:4d} timeout  {digest[g].hexdigest()}"
            )
        return 0
    if a.candidate is None:
        ap.error("--candidate is needed")
    tally: dict[str, Counter[str]] = {}
    noted: Counter[str] = Counter()
    bad = 0
    for b in batches:
        path = write_batch(scratch, b)
        plain, memory = runner.probe_runs(b, path)
        cand = runner.candidate_run(a.candidate.resolve(), b, path, a.mode)
        t = tally.setdefault(b.group, Counter())
        if len(cand) != len(plain):
            print(f"DIFFERS: {b.name}: the candidate gave {len(cand)} lines for {len(plain)}")
            t["unexplained"] += len(plain)
            bad += 1
            continue
        for src, p, q, mem in zip(b.lines, plain, cand, memory, strict=True):
            t["calls"] += 1
            res, o, e = decode(q)
            notes = re.findall(rb"^upstream defect (\S+) (.*)$", e, re.M)
            ids = sorted({i.decode() for i, _ in notes})
            e = NOTICE.sub(b"", e)
            pres, po, pe = decode(p)
            if pres == res and po == o and pe == e:
                t["identical"] += 1
                continue
            phead = pres.split(b" ", 1)[0]
            qhead = res.split(b" ", 1)[0]
            if phead in (b"TIMEOUT", b"CRASH"):
                # FreeSurfer gave no result: a difference is allowed. Where the candidate did not finish
                # either (relay 32: lines where FreeSurfer goes on from memory it never wrote end by a
                # crash or by the alarm as that memory and the timing go, and the four runs can agree by
                # chance), the line is counted apart: a candidate that crashes or does not end is a
                # defect of the candidate, for its own tests (the spec's §39.3)
                if qhead in (b"TIMEOUT", b"CRASH"):
                    t["neither finished"] += 1
                else:
                    t["FreeSurfer did not finish"] += 1
                noted.update(ids)
                continue
            if mem:
                t["memory"] += 1
                noted.update(ids)
                continue
            if a.mode == "fix" and ids:
                t["defect corrected"] += 1
                noted.update(ids)
                continue
            if b.both and any(d in ids for d in b.both.split(",")):
                t["defect corrected"] += 1
                noted.update(ids)
                continue
            # §99.3: a big-endian header's unswapped ``glmin`` asks for more memory than the probe's address
            # space gives (its result an EXIT); a candidate with more memory goes on
            if "FS-643" in ids and phead == b"EXIT" and b.group in ("inir", "inip"):
                t["defect corrected"] += 1
                noted.update(ids)
                continue
            # §17.1: a number cut by the end of the file, filled with 0 for memory contents (any
            # notice without "as in FreeSurfer") may differ in both modes
            slot = b.slot.split(",") if b.slot else []
            sn = [rest for i, rest in notes if i.decode() in slot]
            if any(b"as in FreeSurfer" not in rest for rest in sn):
                t["defect corrected"] += 1
                noted.update(ids)
                continue
            if (po, pe) == (o, e) and only_tails(pres, res):
                t["name's tail"] += 1
                continue
            t["unexplained"] += 1
            bad += 1
            if t["unexplained"] <= 3:
                print(f"DIFFERS: {b.group}: {src[:160]}")
                print(f"    probe     {p[:200]!r}\n    candidate {q[:200]!r}")
    print(
        f"mode {a.mode}: group, calls: identical, FreeSurfer did not finish, neither finished, memory, "
        "defect corrected, unexplained"
    )
    for g in groups:
        t = tally.get(g, Counter())
        print(
            f"  {g:10s} {t['calls']:6d}: {t['identical']:6d} {t['FreeSurfer did not finish']:4d} "
            f"{t['neither finished']:4d} "
            f"{t['memory']:5d} {t['defect corrected']:5d} {t['unexplained']:5d}"
            + (f"  (a name's tail {tails})" if (tails := t["name's tail"]) else "")
        )
    if noted:
        print(
            "defects the candidate noted on the allowed lines: "
            + ", ".join(f"{k} {v}" for k, v in sorted(noted.items()))
        )
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
