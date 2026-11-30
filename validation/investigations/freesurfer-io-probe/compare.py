# SPDX-License-Identifier: Apache-2.0
"""The comparison loop of ``specs/freesurfer-io.md``'s validation plan (part 1, §9): seeded cases of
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
import random
import re
import struct
import subprocess
import sys
import zlib
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path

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


GROUPS = ["iread", "izread", "iwrite", "inames", "ifiles", "itsv", "iswap", "irules1", "irules1b"]

# ---- running ------------------------------------------------------------------------------------

BASE_ENV = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "OMP_NUM_THREADS": "1"}
#: The guard runs: the guard allocator past the end and before the start, with two fill bytes.
GUARDS = (("over", "90"), ("under", "165"))
NOTICE = re.compile(rb"^upstream defect (\S+) .*$\n?", re.M)
#: Variables that let FreeSurfer's licence check find a licence file, and its diagnostic level:
#: never set by a line or a batch (no command of this probe reaches the check: README.md).
LICENCE_VARS = frozenset({"FREESURFER_HOME", "FS_LICENSE", "DIAG_NO"})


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
        for tok in re.split(r"[ \t]+", ln.strip(" \t")):
            if tok.startswith("+env=") and tok[5:].split("=", 1)[0] in LICENCE_VARS:
                raise SystemExit(f"{b.name}: a line sets {tok[5:]} (the licence check)")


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
        argv = [str(self.probe), "batch", str(path)]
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
        p = subprocess.run(
            [str(cand), "batch", str(path)],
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
                unstable = mem or head == "CRASH"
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
            ids = sorted({m.decode() for m in re.findall(rb"^upstream defect (\S+) ", e, re.M)})
            e = NOTICE.sub(b"", e)
            pres, po, pe = decode(p)
            if pres == res and po == o and pe == e:
                t["identical"] += 1
                continue
            phead = pres.split(b" ", 1)[0]
            qhead = res.split(b" ", 1)[0]
            if phead in (b"TIMEOUT", b"CRASH") and qhead not in (b"TIMEOUT", b"CRASH"):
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
            t["unexplained"] += 1
            bad += 1
            if t["unexplained"] <= 3:
                print(f"DIFFERS: {b.group}: {src[:160]}")
                print(f"    probe     {p[:200]!r}\n    candidate {q[:200]!r}")
    print(
        f"mode {a.mode}: group, calls: identical, FreeSurfer did not finish, memory, defect "
        "corrected, unexplained"
    )
    for g in groups:
        t = tally.get(g, Counter())
        print(
            f"  {g:10s} {t['calls']:6d}: {t['identical']:6d} {t['FreeSurfer did not finish']:4d} "
            f"{t['memory']:5d} {t['defect corrected']:5d} {t['unexplained']:5d}"
        )
    if noted:
        print(
            "defects the candidate noted on the allowed lines: "
            + ", ".join(f"{k} {v}" for k, v in sorted(noted.items()))
        )
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
