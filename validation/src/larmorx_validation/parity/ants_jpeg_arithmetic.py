# SPDX-License-Identifier: Apache-2.0
"""JPEG files packed with arithmetic coding (ITU-T T.81, annexes D, F.1.4 and G.1.3): an encoder in exact whole numbers, for
sequential and progressive files. No common program writes them; the Independent JPEG Group's library reads them since release 7."""

from __future__ import annotations

import struct

import numpy as np

from larmorx_validation.parity.ants_jpeg_files import _COS, ZIGZAG

#: Table D.3: the unlikely answer's probability, the next states after the unlikely and the likely
#: answer, and whether the answers change their places.
_TABLE = (
    "5a1d 1 1 1, 2586 14 2 0, 1114 16 3 0, 080b 18 4 0, 03d8 20 5 0, 01da 23 6 0, 00e5 25 7 0, "
    "006f 28 8 0, 0036 30 9 0, 001a 33 10 0, 000d 35 11 0, 0006 9 12 0, 0003 10 13 0, "
    "0001 12 13 0, 5a7f 15 15 1, 3f25 36 16 0, 2cf2 38 17 0, 207c 39 18 0, 17b9 40 19 0, "
    "1182 42 20 0, 0cef 43 21 0, 09a1 45 22 0, 072f 46 23 0, 055c 48 24 0, 0406 49 25 0, "
    "0303 51 26 0, 0240 52 27 0, 01b1 54 28 0, 0144 56 29 0, 00f5 57 30 0, 00b7 59 31 0, "
    "008a 60 32 0, 0068 62 33 0, 004e 63 34 0, 003b 32 35 0, 002c 33 9 0, 5ae1 37 37 1, "
    "484c 64 38 0, 3a0d 65 39 0, 2ef1 67 40 0, 261f 68 41 0, 1f33 69 42 0, 19a8 70 43 0, "
    "1518 72 44 0, 1177 73 45 0, 0e74 74 46 0, 0bfb 75 47 0, 09f8 77 48 0, 0861 78 49 0, "
    "0706 79 50 0, 05cd 48 51 0, 04de 50 52 0, 040f 50 53 0, 0363 51 54 0, 02d4 52 55 0, "
    "025c 53 56 0, 01f8 54 57 0, 01a4 55 58 0, 0160 56 59 0, 0125 57 60 0, 00f6 58 61 0, "
    "00cb 59 62 0, 00ab 61 63 0, 008f 61 32 0, 5b12 65 65 1, 4d04 80 66 0, 412c 81 67 0, "
    "37d8 82 68 0, 2fe8 83 69 0, 293c 84 70 0, 2379 86 71 0, 1edf 87 72 0, 1aa9 87 73 0, "
    "174e 72 74 0, 1424 72 75 0, 119c 74 76 0, 0f6b 74 77 0, 0d51 75 78 0, 0bb6 77 79 0, "
    "0a40 77 48 0, 5832 80 81 1, 4d1c 88 82 0, 438e 89 83 0, 3bdd 90 84 0, 34ee 91 85 0, "
    "2eae 92 86 0, 299a 93 87 0, 2516 86 71 0, 5570 88 89 1, 4ca9 95 90 0, 44d9 96 91 0, "
    "3e22 97 92 0, 3824 99 93 0, 32b4 99 94 0, 2e17 93 86 0, 56a8 95 96 1, 4f46 101 97 0, "
    "47e5 102 98 0, 41cf 103 99 0, 3c3d 104 100 0, 375e 99 93 0, 5231 105 102 0, 4c0f 106 103 0, "
    "4639 107 104 0, 415e 103 99 0, 5627 105 106 1, 50e7 108 107 0, 4b85 109 103 0, "
    "5597 110 109 0, 504f 111 107 0, 5a10 110 111 1, 5522 112 109 0, 59eb 112 111 1"
)
STATES = [
    (int(q, 16), int(a), int(b), int(s)) for q, a, b, s in (r.split() for r in _TABLE.split(", "))
]
FIXED = "fixed"


class _Coder:
    """Section D.1, the code's base as one long number."""

    def __init__(self) -> None:
        self.base, self.size, self.bits = 0, 0x10000, 16
        self.bins: dict[object, tuple[int, int]] = {}

    def put(self, at: object, bit: int) -> None:
        state, likely = self.bins.get(at, (0, 0))
        q, after_unlikely, after_likely, turn = (0x5A1D, 0, 0, 0) if at == FIXED else STATES[state]
        a = self.size - q
        if bit == likely:
            if a >= 0x8000:
                self.size = a
                return
            upper, state = a < q, after_likely
        else:
            upper, state, likely = a >= q, after_unlikely, likely ^ turn
        if upper:
            self.base += a
            a = q
        while a < 0x8000:
            a, self.base, self.bits = a << 1, self.base << 1, self.bits + 1
        self.size = a
        if at != FIXED:
            self.bins[at] = (state, likely)

    def value(self, at: tuple, v: int, start: int) -> int:
        """The size category and the bits of a value less one; gives the highest bit."""
        kind, table, i = at
        m = 0
        if v:
            self.put(at, 1)
            m, i, rest = 1, start, v >> 1
            while rest:
                self.put((kind, table, i), 1)
                m, i, rest = m << 1, i + 1, rest >> 1
        self.put((kind, table, i), 0)
        return self.below(kind, table, i, m, v)

    def below(self, kind: str, table: int, i: int, m: int, v: int) -> int:
        k = m >> 1
        while k:
            self.put((kind, table, i + 14), int(bool(k & v)))
            k >>= 1
        return m

    def bytes(self) -> bytes:
        """The shortest number within the last interval."""
        code = self.base + self.size - 1
        code &= ~0x7FFF if code & ~0x7FFF >= self.base else ~0
        fill = -self.bits % 8
        data = (code << fill).to_bytes((self.bits + fill) // 8, "big").rstrip(b"\0")
        return data.replace(b"\xff", b"\xff\0")


def _first(e: _Coder, table: int, context: int, d: int, limits: tuple[int, int]) -> int:
    """A DC difference; gives the next one's context."""
    e.put(("dc", table, context), int(d != 0))
    if not d:
        return 0
    e.put(("dc", table, context + 1), int(d < 0))
    m = e.value(("dc", table, context + 2 + (d < 0)), abs(d) - 1, 20)
    if m < (1 << limits[0]) >> 1:
        return 0
    return (12 if m > (1 << limits[1]) >> 1 else 4) + 4 * (d < 0)


def _coefficients(e: _Coder, table: int, b: list[int], first: int, last: int, limit: int) -> None:
    end = max((k for k in range(first, last + 1) if b[k]), default=first - 1)
    k = first
    while k <= end:
        e.put(("ac", table, 3 * k - 3), 0)
        while not b[k]:
            e.put(("ac", table, 3 * k - 2), 0)
            k += 1
        i = 3 * k - 3
        e.put(("ac", table, i + 1), 1)
        e.put(FIXED, int(b[k] < 0))
        v, m, i = abs(b[k]) - 1, 0, i + 2
        if v:
            e.put(("ac", table, i), 1)
            m, rest = 1, v >> 1
            if rest:
                e.put(("ac", table, i), 1)
                m, i, rest = 2, 189 if k <= limit else 217, rest >> 1
                while rest:
                    e.put(("ac", table, i), 1)
                    m, i, rest = m << 1, i + 1, rest >> 1
        e.put(("ac", table, i), 0)
        e.below("ac", table, i, m, v)
        k += 1
    if k <= last:
        e.put(("ac", table, 3 * k - 3), 1)


def _refine(e: _Coder, table: int, b: list[int], first: int, last: int, low: int) -> None:
    v = [abs(c) >> low for c in b]
    end = max((k for k in range(first, last + 1) if v[k]), default=first - 1)
    known = max((k for k in range(1, last + 1) if v[k] >> 1), default=0)
    k = first
    while k <= end:
        if k > known:
            e.put(("ac", table, 3 * k - 3), 0)
        while not v[k]:
            e.put(("ac", table, 3 * k - 2), 0)
            k += 1
        if v[k] >> 1:
            e.put(("ac", table, 3 * k - 1), v[k] & 1)
        else:
            e.put(("ac", table, 3 * k - 2), 1)
            e.put(FIXED, int(b[k] < 0))
        k += 1
    if k <= last:
        e.put(("ac", table, 3 * k - 3), 1)


#: Scans of a progressive file: components, first and last coefficient, the bits before and now left.
STEPS = (
    (None, 0, 0, 0, 1),
    *((c, 1, 5, 0, 2) for c in range(3)),
    *((c, 6, 63, 0, 2) for c in range(3)),
    (None, 0, 0, 1, 0),
    *((c, 1, 63, 2, 1) for c in range(3)),
    *((c, 1, 63, 1, 0) for c in range(3)),
)


def encode(planes: list[np.ndarray], factors: list[tuple[int, int]], *, markers: bytes = b"", step: int = 6, restart: int = 0, progressive: bool = False, limits: tuple[int, int] = (0, 1), ac_limit: int = 5, tables: tuple[int, ...] = (0, 1, 1, 0)) -> bytes:  # fmt: skip
    """A file with arithmetic coding; ``planes`` as for :func:`ants_jpeg_files.encode`."""
    height, width = planes[0].shape
    n = len(planes)
    big = (max(h for h, _ in factors), max(v for _, v in factors))
    across, down = -(-width // (8 * big[0])), -(-height // (8 * big[1]))
    grids = []
    for p, (h, v) in zip(planes, factors, strict=True):
        rows = np.minimum((np.arange(down * 8 * v) * big[1]) // v, height - 1)
        columns = np.minimum((np.arange(across * 8 * h) * big[0]) // h, width - 1)
        s = p[np.ix_(rows, columns)].astype(float) - 128
        grids.append([[np.rint(_COS @ s[y : y + 8, x : x + 8] @ _COS.T / step).astype(int).ravel()[ZIGZAG].tolist() for x in range(0, s.shape[1], 8)] for y in range(0, s.shape[0], 8)])  # fmt: skip
    out = b"\xff\xd8" + markers + b"\xff\xdb" + struct.pack(">HB", 67, 0) + bytes([step] * 64)
    out += b"\xff" + (b"\xca" if progressive else b"\xc9")
    out += struct.pack(">HBHHB", 8 + 3 * n, 8, height, width, n)
    out += b"".join(bytes([c + 1, h << 4 | v, 0]) for c, (h, v) in enumerate(factors))
    if limits != (0, 1) or ac_limit != 5:
        used = sorted(set(tables[:n]))
        out += b"\xff\xcc" + struct.pack(">H", 2 + 4 * len(used))
        out += b"".join(bytes([t, limits[1] << 4 | limits[0], 16 + t, ac_limit]) for t in used)
    if restart:
        out += b"\xff\xdd" + struct.pack(">HH", 4, restart)
    steps = [s for s in STEPS if s[0] is None or s[0] < n] if progressive else [(None, 0, 63, 0, 0)]
    for one, first, last, high, low in steps:
        used = list(range(n)) if one is None else [one]
        out += b"\xff\xda" + struct.pack(">HB", 6 + 2 * len(used), len(used))
        out += b"".join(bytes([c + 1, tables[c] * 17]) for c in used)
        out += bytes([first, last, high << 4 | low])
        if len(used) == 1:
            c = used[0]
            (h, v), g = factors[c], grids[c]
            wide, tall = -(-width * h // (8 * big[0])), -(-height * v // (8 * big[1]))
            units = [[(c, g[y][x])] for y in range(tall) for x in range(wide)]
        else:
            units = [
                [(c, grids[c][my * v + by][mx * h + bx]) for c, (h, v) in enumerate(factors) for by in range(v) for bx in range(h)]
                for my in range(down) for mx in range(across)
            ]  # fmt: skip
        e, before, context, marks = _Coder(), [0] * n, [0] * n, 0
        for i, unit in enumerate(units):
            if restart and i and i % restart == 0:
                out += e.bytes() + bytes([0xFF, 0xD0 + marks % 8])
                e, before, context, marks = _Coder(), [0] * n, [0] * n, marks + 1
            for c, b in unit:
                t = tables[c]
                if first == 0 and high:
                    e.put(FIXED, b[0] >> low & 1)
                    continue
                if first == 0:
                    d = b[0] >> low
                    context[c] = _first(e, t, context[c], d - before[c], limits)
                    before[c] = d
                if last and high:
                    _refine(e, t, b, first, last, low)
                elif last:
                    a = [abs(v) >> low if v >= 0 else -(abs(v) >> low) for v in b] if low else b
                    _coefficients(e, t, a, max(first, 1), last, ac_limit)
        out += e.bytes()
    return out + b"\xff\xd9"
