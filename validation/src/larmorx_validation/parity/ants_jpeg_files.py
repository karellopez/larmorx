# SPDX-License-Identifier: Apache-2.0
"""JPEG files with sampling factors, component names and markers no common encoder writes: a small baseline encoder
(ITU-T T.81: 8 x 8 cosine transform, the standard's own Huffman tables), and Pillow's files beside it."""

from __future__ import annotations

import functools
import io
import struct
from pathlib import Path

import numpy as np

ZIGZAG = [0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63]  # fmt: skip
# Table K.3 and K.5: the numbers of codes of each length, and their symbols.
DC = (bytes([0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0]), bytes(range(12)))
AC = (
    bytes([0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7D]),
    bytes.fromhex(
        "01020300041105122131410613516107227114328191a1082342b1c11552d1f02433627282090a161718191a25262728292a3435363738"
        "393a434445464748494a535455565758595a636465666768696a737475767778797a838485868788898a92939495969798999aa2a3a4a5"
        "a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7d8d9dae1e2e3e4e5e6e7e8e9eaf1f2f3f4f5f6f7f8f9fa"
    ),
)


def _codes(table: tuple[bytes, bytes]) -> dict[int, str]:
    out, code, at = {}, 0, 0
    for length, n in enumerate(table[0], 1):
        for _ in range(n):
            out[table[1][at]] = format(code, f"0{length}b")
            code, at = code + 1, at + 1
        code <<= 1
    return out


_DC, _AC = _codes(DC), _codes(AC)
_COS = np.array([[(0.5 if u else 0.5 / np.sqrt(2)) * np.cos((2 * x + 1) * u * np.pi / 16) for x in range(8)] for u in range(8)])  # fmt: skip


def _bits(v: int) -> tuple[int, str]:
    n = abs(v).bit_length()
    return n, (format(v if v > 0 else v + (1 << n) - 1, f"0{n}b") if n else "")


def _block(values: np.ndarray, step: int, before: int) -> tuple[str, int]:
    c = np.rint(_COS @ (values.astype(float) - 128) @ _COS.T / step).astype(int).ravel()[ZIGZAG]
    n, more = _bits(int(c[0]) - before)
    out, run = [_DC[n] + more], 0
    last = max((k for k in range(1, 64) if c[k]), default=0)
    for k in range(1, last + 1):
        if not c[k]:
            run += 1
            continue
        while run > 15:
            out.append(_AC[0xF0])
            run -= 16
        n, more = _bits(int(c[k]))
        out.append(_AC[run << 4 | n] + more)
        run = 0
    if last < 63:
        out.append(_AC[0])
    return "".join(out), int(c[0])


def encode(planes: list[np.ndarray], factors: list[tuple[int, int]], ids: list[int], markers: bytes = b"", step: int = 6) -> bytes:  # fmt: skip
    """A baseline file of one scan: ``planes`` at the picture's full size, brought to each component's by
    taking the first of the samples it stands for."""
    height, width = planes[0].shape
    big = (max(h for h, _ in factors), max(v for _, v in factors))
    across, down = -(-width // (8 * big[0])), -(-height // (8 * big[1]))
    small = []
    for p, (h, v) in zip(planes, factors, strict=True):
        rows = np.minimum((np.arange(down * 8 * v) * big[1]) // v, height - 1)
        columns = np.minimum((np.arange(across * 8 * h) * big[0]) // h, width - 1)
        small.append(p[np.ix_(rows, columns)])
    if len(planes) == 1:
        across, down = -(-width // 8), -(-height // 8)
        small, factors = [np.pad(planes[0], ((0, 8), (0, 8)), mode="edge")], [(1, 1)]
    text, before = [], [0] * len(planes)
    for my in range(down):
        for mx in range(across):
            for c, (h, v) in enumerate(factors):
                for by in range(v):
                    for bx in range(h):
                        y, x = 8 * (my * v + by), 8 * (mx * h + bx)
                        part, before[c] = _block(small[c][y : y + 8, x : x + 8], step, before[c])
                        text.append(part)
    bits = "".join(text)
    data = int(bits.ljust(-(-len(bits) // 8) * 8, "1"), 2).to_bytes(-(-len(bits) // 8), "big")
    out = b"\xff\xd8" + markers + b"\xff\xdb" + struct.pack(">HB", 67, 0) + bytes([step] * 64)
    out += b"\xff\xc0" + struct.pack(">HBHHB", 8 + 3 * len(ids), 8, height, width, len(ids))
    out += b"".join(bytes([i, h << 4 | v, 0]) for i, (h, v) in zip(ids, factors, strict=True))
    for kind, table in ((0, DC), (0x10, AC)):
        out += b"\xff\xc4" + struct.pack(">HB", 19 + len(table[1]), kind) + table[0] + table[1]
    out += b"\xff\xda" + struct.pack(">HB", 6 + 2 * len(ids), len(ids))
    out += b"".join(bytes([i, 0]) for i in ids) + b"\x00\x3f\x00"
    return out + data.replace(b"\xff", b"\xff\x00") + b"\xff\xd9"


#: A table with a code for every symbol: 200 of 8 bits and 56 of 9.
FLAT = (bytes([0] * 7 + [200, 56] + [0] * 7), bytes(range(256)))
_FLAT = _codes(FLAT)
#: One for the lengths of the differences of 12-bit samples: 0 to 15, of 5 bits.
LENGTHS = (bytes([0] * 4 + [16] + [0] * 11), bytes(range(16)))
_LENGTHS = _codes(LENGTHS)


def progressive12(x: np.ndarray, step: int = 7, restart: int = 0) -> bytes:
    """A gray picture of 12 bits (rows, columns) as a progressive stream (T.81, annex G): its DC and AC
    coefficients in six scans, each but the first two of a kind one bit finer than the one before."""
    height, width = x.shape
    across, down = -(-width // 8), -(-height // 8)
    full = np.pad(x.astype(float), ((0, down * 8 - height), (0, across * 8 - width)), mode="edge")
    blocks = []
    for y in range(down):
        for i in range(across):
            b = full[8 * y : 8 * y + 8, 8 * i : 8 * i + 8] - 2048
            blocks.append(np.rint(_COS @ b @ _COS.T / step).astype(int).ravel()[ZIGZAG].tolist())

    def shifted(c: int, low: int) -> int:
        return (abs(c) >> low) * (1 if c >= 0 else -1)

    def scan(first: int, last: int, high: int, low: int) -> list[str]:
        """The bits between one restart and the next."""
        parts, out, before, run, later = [], [], 0, 0, []

        def ended() -> None:
            nonlocal run
            if run:
                n = run.bit_length() - 1
                out.append(_FLAT[n << 4] + (format(run - (1 << n), f"0{n}b") if n else ""))
                out.extend(later)
                later.clear()
                run = 0

        for at, b in enumerate(blocks):
            if restart and at and at % restart == 0:
                ended()
                parts.append("".join(out))
                out, before = [], 0
            if first == 0:
                if high:
                    out.append(str(b[0] >> low & 1))
                else:
                    n, more = _bits((b[0] >> low) - before)
                    before = b[0] >> low
                    out.append(_LENGTHS[n] + more)
                continue
            values = [shifted(b[k], low) for k in range(first, last + 1)]
            new = [k for k, v in enumerate(values) if (abs(v) == 1 if high else v)]
            zeros, held = 0, []
            for v in values[: new[-1] + 1] if new else []:
                if v == 0:
                    zeros += 1
                    continue
                while zeros > 15:
                    ended()
                    out.append(_FLAT[0xF0] + "".join(held))
                    held = []
                    zeros -= 16
                if high and abs(v) > 1:
                    held.append(str(abs(v) & 1))
                    continue
                ended()
                n, more = _bits(v)
                out.append(
                    _FLAT[zeros << 4 | (1 if high else n)] + (str(int(v > 0)) if high else more)
                )
                out.extend(held)
                zeros, held = 0, []
            rest = values[new[-1] + 1 :] if new else values
            if rest:
                run += 1
                if high:
                    later.extend(str(abs(v) & 1) for v in rest if v)
                if run == 0x7FFF or len(later) > 900:
                    ended()
        ended()
        return [*parts, "".join(out)]

    out = b"\xff\xd8\xff\xdb" + struct.pack(">HB", 67, 0) + bytes([step] * 64)
    out += b"\xff\xc2" + struct.pack(">HBHHB", 11, 12, height, width, 1) + bytes([1, 0x11, 0])
    for kind, table in ((0, LENGTHS), (0x10, FLAT)):
        out += b"\xff\xc4" + struct.pack(">HB", 19 + len(table[1]), kind) + table[0] + table[1]
    if restart:
        out += b"\xff\xdd" + struct.pack(">HH", 4, restart)
    for first, last, high, low in ((0, 0, 0, 1), (1, 5, 0, 2), (6, 63, 0, 2), (1, 63, 2, 1), (0, 0, 1, 0), (1, 63, 1, 0)):  # fmt: skip
        out += b"\xff\xda" + struct.pack(">HB", 8, 1) + bytes([1, 0, first, last, high << 4 | low])
        for k, bits in enumerate(scan(first, last, high, low)):
            if k:
                out += bytes([0xFF, 0xD0 + (k - 1) % 8])
            data = int((bits or "1").ljust(-(-len(bits) // 8) * 8, "1") or "1", 2)
            data = data.to_bytes(max(-(-len(bits) // 8), 1), "big") if bits else b""
            out += data.replace(b"\xff", b"\xff\x00")
    return out + b"\xff\xd9"


class _Lossless:
    """The coder of JPEG-LS (T.87) for one scan; ``near``: how far a sample may be off."""

    RUNS = (
        0,
        0,
        0,
        0,
        1,
        1,
        1,
        1,
        2,
        2,
        2,
        2,
        3,
        3,
        3,
        3,
        4,
        4,
        5,
        5,
        6,
        6,
        7,
        7,
        8,
        9,
        10,
        11,
        12,
        13,
        14,
        15,
    )

    def __init__(self, bits: int, near: int, runs: int) -> None:
        self.most, self.near = (1 << bits) - 1, near
        self.range = (self.most + 2 * near) // (2 * near + 1) + 1
        self.width = (self.range - 1).bit_length()
        self.limit = 2 * (bits + max(8, bits))
        f = (min(self.most, 4095) + 128) // 256
        one = f + 2 + 3 * near
        two = max(4 * f + 3 + 5 * near, one)
        self.steps = (one, two, max(17 * f + 4 + 7 * near, two))
        a = max(2, (self.range + 32) >> 6)
        self.context = {}
        self.start = a
        self.ends = [[a, 1, 0], [a, 1, 0]]
        self.at = [0] * runs
        self.text: list[str] = []

    def kind(self, d: int) -> int:
        n = 0 if abs(d) <= self.near else 1 + sum(abs(d) >= s for s in self.steps)
        return n if d > 0 else -n

    def golomb(self, v: int, k: int, limit: int) -> None:
        high = v >> k
        if high < limit - self.width - 1:
            self.text.append("0" * high + "1" + (format(v & (1 << k) - 1, f"0{k}b") if k else ""))
        else:
            self.text.append(
                "0" * (limit - self.width - 1) + "1" + format(v - 1, f"0{self.width}b")
            )

    def coded(self, x: int, expected: int, sign: int) -> tuple[int, int]:
        """The error as it is written, and the sample the reader makes of it."""
        part = 2 * self.near + 1
        e = sign * (x - expected)
        e = (e + self.near) // part if e > 0 else -((self.near - e) // part)
        got = min(max(expected + sign * e * part, 0), self.most)
        if e < 0:
            e += self.range
        return (e - self.range if e >= (self.range + 1) // 2 else e), got

    def regular(self, q: int, x: int, expected: int) -> int:
        sign = 1 if q > 0 else -1
        c = self.context.setdefault(abs(q), [self.start, 0, 0, 1])
        k = 0
        while c[3] << k < c[0]:
            k += 1
        e, got = self.coded(x, min(max(expected + sign * c[2], 0), self.most), sign)
        turned = self.near == 0 and k == 0 and 2 * c[1] <= -c[3]
        v = -e - 1 if turned else e
        self.golomb(2 * v if v >= 0 else -2 * v - 1, k, self.limit)
        c[0] += abs(e)
        c[1] += e * (2 * self.near + 1)
        if c[3] == 64:
            c[0], c[1], c[3] = c[0] >> 1, c[1] >> 1, 32
        c[3] += 1
        if c[1] <= -c[3]:
            c[1], c[2] = max(c[1] + c[3], 1 - c[3]), max(c[2] - 1, -128)
        elif c[1] > 0:
            c[1], c[2] = min(c[1] - c[3], 0), min(c[2] + 1, 127)
        return got

    def ending(self, x: int, a: int, b: int, even: bool, which: int) -> int:
        e, got = self.coded(x, a if even else b, 1 if even or a <= b else -1)
        c = self.ends[even]
        total = c[0] + (c[1] >> 1 if even else 0)
        k = 0
        while c[1] << k < total:
            k += 1
        odd = (k == 0 and e > 0 and 2 * c[2] < c[1]) or (e < 0 and (2 * c[2] >= c[1] or k != 0))
        v = 2 * abs(e) - even - odd
        self.golomb(v, k, self.limit - self.RUNS[self.at[which]] - 1)
        c[2] += e < 0
        c[0] += (v + 1 - even) >> 1
        if c[1] == 64:
            c[0], c[1], c[2] = c[0] >> 1, 32, c[2] >> 1
        c[1] += 1
        return got

    def line(self, x: np.ndarray, above: list, which: int) -> list:
        """A line of pixels (columns, samples); ``above`` and the result have one more on each side."""
        width, n = x.shape
        above[width + 1] = above[width]
        line = [above[1], *([None] * (width + 1))]
        at = 1
        while at <= width:
            a, b, c, d = line[at - 1], above[at], above[at - 1], above[at + 1]
            q = [81 * self.kind(d[i] - b[i]) + 9 * self.kind(b[i] - c[i]) + self.kind(c[i] - a[i]) for i in range(n)]  # fmt: skip
            now = [int(v) for v in x[at - 1]]
            if any(q):
                got = []
                for i in range(n):
                    p = min(a[i], b[i]) if c[i] >= max(a[i], b[i]) else max(a[i], b[i]) if c[i] <= min(a[i], b[i]) else a[i] + b[i] - c[i]  # fmt: skip
                    got.append(self.regular(q[i] or 1, now[i], p) if q[i] else self.zero(now[i], p))
                line[at] = got
                at += 1
                continue
            run = 0
            while at <= width and all(abs(int(x[at - 1][i]) - a[i]) <= self.near for i in range(n)):
                line[at] = a
                run, at = run + 1, at + 1
            while run >= 1 << self.RUNS[self.at[which]]:
                self.text.append("1")
                run -= 1 << self.RUNS[self.at[which]]
                self.at[which] = min(self.at[which] + 1, 31)
            if at > width:
                if run:
                    self.text.append("1")
                break
            bits = self.RUNS[self.at[which]]
            self.text.append("0" + (format(run, f"0{bits}b") if bits else ""))
            b, now = above[at], [int(v) for v in x[at - 1]]
            line[at] = [self.ending(now[i], a[i], b[i], n == 1 and abs(a[i] - b[i]) <= self.near, which) for i in range(n)]  # fmt: skip
            self.at[which] = max(self.at[which] - 1, 0)
            at += 1
        line[width + 1] = line[width]
        return line

    def zero(self, x: int, expected: int) -> int:
        """A sample of even surroundings among others that are not (colours together): context 0."""
        c = self.context.setdefault(0, [self.start, 0, 0, 1])
        saved = self.context.get(1)
        self.context[1] = c
        got = self.regular(1, x, expected)
        if saved is None:
            del self.context[1]
        else:
            self.context[1] = saved
        return got

    def data(self) -> bytes:
        text, out = "".join(self.text), bytearray()
        at = 0
        while at < len(text):
            n = 7 if out and out[-1] == 0xFF else 8
            out.append(int(text[at : at + n].ljust(n, "0"), 2))
            at += n
        if out and out[-1] == 0xFF:
            out.append(0)
        return bytes(out)


def lossless(x: np.ndarray, bits: int, near: int = 0, together: int = 0) -> bytes:
    """JPEG-LS (T.87) of a picture (rows, columns, samples). ``together``: 0 each colour in a scan of its
    own, 1 the lines of the colours in turn, 2 the samples in turn."""
    height, width, n = x.shape
    ids = list(range(1, n + 1))
    out = b"\xff\xd8\xff\xf7" + struct.pack(">HBHHB", 8 + 3 * n, bits, height, width, n)
    out += b"".join(bytes([i, 0x11, 0]) for i in ids)
    scans = [([i], x[..., i - 1 : i]) for i in ids] if together == 0 else [(ids, x)]
    for names, part in scans:
        if together == 1:
            coder, count = _Lossless(bits, near, n), n
            lines = [part[..., i : i + 1] for i in range(n)]
        else:
            coder, count, lines = _Lossless(bits, near, 1), 1, [part]
        above = [[[0] * lines[0].shape[2] for _ in range(width + 2)] for _ in range(count)]
        for y in range(height):
            for i in range(count):
                above[i] = coder.line(lines[i][y], above[i], i)
        out += b"\xff\xda" + struct.pack(">HB", 6 + 2 * len(names), len(names))
        out += b"".join(bytes([i, 0]) for i in names) + bytes([near, together, 0]) + coder.data()
    return out + b"\xff\xd9"


def adobe(transform: int) -> bytes:
    return b"\xff\xee" + struct.pack(">H5sHHHB", 14, b"Adobe", 100, 0, 0, transform)


JFIF = b"\xff\xe0" + struct.pack(">H5sHBHHBB", 16, b"JFIF\0", 0x102, 1, 72, 96, 0, 0)


@functools.cache
def files() -> dict[str, bytes]:
    """Every file by its name."""
    from PIL import Image

    from larmorx_validation.parity.ants_tiff_files import picture

    shape = (37, 51)
    p = [picture(shape, seed=k).astype("u1") for k in (5, 6, 7, 8)]
    rgb = np.stack(p[:3], -1)
    out: dict[str, bytes] = {}
    for name, kind, kw in (
        ("rgb444", "RGB", {"subsampling": 0}),
        ("rgb422", "RGB", {"subsampling": 1}),
        ("rgb420", "RGB", {"subsampling": 2}),
        ("rgb-progressive", "RGB", {"progressive": True}),
        ("rgb-best", "RGB", {"quality": 100, "subsampling": 2}),
        ("rgb-poor", "RGB", {"quality": 5}),
        ("cmyk", "CMYK", {}),
        ("gray", "L", {}),
    ):
        buffer = io.BytesIO()
        Image.fromarray(rgb).convert(kind).save(buffer, "JPEG", **({"quality": 90} | kw))
        out[name] = buffer.getvalue()
    for h, v in ((1, 2), (2, 1), (2, 2), (4, 1), (1, 4), (4, 2), (2, 4), (3, 1), (3, 2)):
        if h * v <= 8:
            out[f"ycc{h}{v}"] = encode(p[:3], [(h, v), (1, 1), (1, 1)], [1, 2, 3], JFIF)
    out["ycc-mixed"] = encode(p[:3], [(2, 2), (1, 2), (2, 1)], [1, 2, 3], JFIF)
    out["ycc-chroma-large"] = encode(p[:3], [(1, 1), (2, 2), (2, 2)], [1, 2, 3], JFIF)
    out["names-rgb"] = encode(p[:3], [(1, 1)] * 3, [0x52, 0x47, 0x42], JFIF)
    out["names-none"] = encode(p[:3], [(2, 1), (1, 1), (1, 1)], [7, 8, 9])
    out["wide-ycc"] = encode(p[:3], [(2, 2), (1, 1), (1, 1)], [1, 0x22, 0x23], JFIF)
    out["wide-rgb"] = encode(p[:3], [(1, 1)] * 3, [0x72, 0x67, 0x62], JFIF)
    for t in (0, 1, 2):
        out[f"adobe{t}"] = encode(p[:3], [(1, 1)] * 3, [0, 1, 2], adobe(t))
        out[f"adobe{t}-inks"] = encode(p, [(1, 1)] * 4, [0, 1, 2, 3], adobe(t))
    out["ycck"] = encode(p, [(2, 2), (1, 1), (1, 1), (2, 2)], [1, 2, 3, 4])
    out["inks"] = encode(p, [(1, 1)] * 4, [0x43, 0x4D, 0x59, 0x4B])
    out["two"] = encode(p[:2], [(1, 1)] * 2, [1, 2])
    from larmorx_validation.parity.ants_jpeg_arithmetic import encode as arithmetic

    ones, halves = [(1, 1)] * 3, [(2, 2), (1, 1), (1, 1)]
    out["arithmetic-gray"] = arithmetic(p[:1], [(1, 1)])
    out["arithmetic-colours"] = arithmetic(p[:3], ones, markers=JFIF)
    out["arithmetic-420"] = arithmetic(p[:3], halves, markers=JFIF, step=2)
    out["arithmetic-restarts"] = arithmetic(p[:3], halves, markers=JFIF, restart=3)
    out["arithmetic-tables"] = arithmetic(p[:3], ones, limits=(2, 5), ac_limit=11, step=1)
    out["arithmetic-inks"] = arithmetic(p, [(1, 1)] * 4)
    out["arithmetic-progressive"] = arithmetic(
        p[:3], halves, markers=JFIF, progressive=True, step=3
    )
    out["arithmetic-progressive-gray"] = arithmetic(p[:1], [(1, 1)], progressive=True, restart=5)
    out["arithmetic-cut"] = out["arithmetic-420"][: len(out["arithmetic-420"]) // 2]
    out["arithmetic-cut-progressive"] = out["arithmetic-progressive"][: len(out["arithmetic-progressive"]) // 2]  # fmt: skip
    out["cut"] = out["rgb420"][: len(out["rgb420"]) * 2 // 3]
    out["cut-progressive"] = out["rgb-progressive"][: len(out["rgb-progressive"]) // 2]
    return {f"{k}.jpg": v for k, v in out.items()}


#: The file ITK refuses.
REFUSED = ("wide-rgb",)


def names() -> list[str]:
    """Every file's name without its ending."""
    return [n.removesuffix(".jpg") for n in files()]


def write(folder: Path, prefix: str = "") -> list[Path]:
    """The files in a folder."""
    folder.mkdir(parents=True, exist_ok=True)
    paths = []
    for name, data in files().items():
        paths.append(folder / f"{prefix}{name}")
        paths[-1].write_bytes(data)
    return paths
