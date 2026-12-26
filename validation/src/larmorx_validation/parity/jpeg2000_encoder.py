# SPDX-License-Identifier: Apache-2.0
"""A small JPEG 2000 encoder for the test files: what Pillow's OpenJPEG has no option for (the code-block styles, regions of
interest, a coding of its own for a component, changes of the packets' order, packet headers kept apart, markers around the
packets). Written from ISO/IEC 15444-1; lossless (5-3 wavelet), one layer, one precinct a resolution; slow.
"""

from __future__ import annotations

import struct
from dataclasses import dataclass, field

import numpy as np

BYPASS, RESET, TERMINATE, CAUSAL, PREDICTABLE, SEGMENTATION = 1, 2, 4, 8, 16, 32

#: Table C.2: the estimate, the next states after a more and a less probable symbol, the switch.
_STATES = [
    (0x5601, 1, 1, 1), (0x3401, 2, 6, 0), (0x1801, 3, 9, 0), (0x0AC1, 4, 12, 0), (0x0521, 5, 29, 0), (0x0221, 38, 33, 0),
    (0x5601, 7, 6, 1), (0x5401, 8, 14, 0), (0x4801, 9, 14, 0), (0x3801, 10, 14, 0), (0x3001, 11, 17, 0), (0x2401, 12, 18, 0),
    (0x1C01, 13, 20, 0), (0x1601, 29, 21, 0), (0x5601, 15, 14, 1), (0x5401, 16, 14, 0), (0x5101, 17, 15, 0),
    (0x4801, 18, 16, 0), (0x3801, 19, 17, 0), (0x3401, 20, 18, 0), (0x3001, 21, 19, 0), (0x2801, 22, 19, 0),
    (0x2401, 23, 20, 0), (0x2201, 24, 21, 0), (0x1C01, 25, 22, 0), (0x1801, 26, 23, 0), (0x1601, 27, 24, 0),
    (0x1401, 28, 25, 0), (0x1201, 29, 26, 0), (0x1101, 30, 27, 0), (0x0AC1, 31, 28, 0), (0x09C1, 32, 29, 0),
    (0x08A1, 33, 30, 0), (0x0521, 34, 31, 0), (0x0441, 35, 32, 0), (0x02A1, 36, 33, 0), (0x0221, 37, 34, 0),
    (0x0141, 38, 35, 0), (0x0111, 39, 36, 0), (0x0085, 40, 37, 0), (0x0049, 41, 38, 0), (0x0025, 42, 39, 0),
    (0x0015, 43, 40, 0), (0x0009, 44, 41, 0), (0x0005, 45, 42, 0), (0x0001, 45, 43, 0), (0x5601, 46, 46, 0),
]  # fmt: skip


def _contexts() -> list[list[int]]:
    c = [[0, 0] for _ in range(19)]
    c[0][0], c[17][0], c[18][0] = 4, 3, 46
    return c


class _Coded:
    """The arithmetic coder (C.2)."""

    def __init__(self) -> None:
        self.a, self.c, self.ct = 0x8000, 0, 12
        self.out = bytearray([0])  # the byte before the first

    def _byte(self) -> None:
        if self.out[-1] == 0xFF:
            full = False
        elif self.c < 0x8000000:
            full = True
        else:
            self.out[-1] += 1
            full = self.out[-1] != 0xFF
            self.c = self.c & 0x7FFFFFF
        if full:
            self.out.append(self.c >> 19 & 0xFF)
            self.c, self.ct = self.c & 0x7FFFF, 8
        else:
            self.out.append(self.c >> 20 & 0xFF)
            self.c, self.ct = self.c & 0xFFFFF, 7

    def bit(self, d: int, context: list[int]) -> None:
        qe, more, less, switch = _STATES[context[0]]
        self.a -= qe
        if d == context[1]:
            if self.a & 0x8000:
                self.c += qe
                return
            if self.a < qe:
                self.a = qe
            else:
                self.c += qe
            context[0] = more
        else:
            if self.a < qe:
                self.c += qe
            else:
                self.a = qe
            context[1] ^= switch
            context[0] = less
        while True:
            self.a, self.c, self.ct = self.a << 1, self.c << 1, self.ct - 1
            if self.ct == 0:
                self._byte()
            if self.a & 0x8000:
                return

    def end(self) -> bytes:
        top = self.c + self.a
        self.c |= 0xFFFF
        if self.c >= top:
            self.c -= 0x8000
        for _ in range(2):
            self.c <<= self.ct
            self._byte()
        out = bytes(self.out[1:])
        return out[:-1] if out.endswith(b"\xff") else out


class _Bits:
    """Bits with a zero stuffed after a byte of ones."""

    def __init__(self) -> None:
        self.out, self.n, self.v = bytearray(), 8, 0

    def bit(self, b: int, _context: object = None) -> None:
        self.n -= 1
        self.v |= b << self.n
        if self.n == 0:
            self._byte()

    def _byte(self) -> None:
        self.out.append(self.v)
        self.n, self.v = (7 if self.v == 0xFF else 8), 0

    def many(self, v: int, n: int) -> None:
        for k in reversed(range(n)):
            self.bit(v >> k & 1)

    def end(self) -> bytes:
        if (self.n < 8 and not (self.n == 7 and self.out[-1:] == b"\xff")) or self.out[
            -1:
        ] == b"\xff":
            self._byte()
        return bytes(self.out)

    def raw_end(self) -> bytes:
        """The end of a segment of raw bits, which may not be a byte of ones."""
        if self.n < (7 if self.out[-1:] == b"\xff" else 8):
            self.out.append(self.v)
        return bytes(self.out[:-1]) if self.out[-1:] == b"\xff" else bytes(self.out)


def _block(x: np.ndarray, band: int, style: int) -> tuple[int, list[tuple[int, bytes]]]:
    """A code-block's bit planes, and its segments: the passes in each and its bytes."""
    h, w = x.shape
    size, planes = np.abs(x), int(np.abs(x).max()).bit_length()
    if planes == 0:
        return 0, []
    seen = np.zeros((h + 2, w + 2), int)  # the sign of the significant ones
    visited, refined = np.zeros((h, w), bool), np.zeros((h, w), bool)
    contexts, segments, coder, count = _contexts(), [], None, 0

    def around(r: int, c: int) -> np.ndarray:
        n = seen[r : r + 3, c : c + 3].copy()
        if style & CAUSAL and r % 4 == 3:
            n[2] = 0
        return n

    def zero(r: int, c: int) -> int:
        n = np.abs(around(r, c))
        a, b, d = n[1, 0] + n[1, 2], n[0, 1] + n[2, 1], n[0, 0] + n[0, 2] + n[2, 0] + n[2, 2]
        if band == 3:
            return (min(2, a + b), 3 + min(2, a + b), 6 + min(1, a + b))[d] if d < 3 else 8
        if band == 1:
            a, b = b, a
        if a == 2:
            return 8
        if a == 1:
            return 7 if b else 6 if d else 5
        return 2 + b if b else min(2, d)

    def sign(r: int, c: int, raw: bool) -> None:
        negative = int(x[r, c] < 0)
        if raw:
            coder.bit(negative)
        else:
            n = around(r, c)
            a, b = (int(np.clip(v, -1, 1)) for v in (n[1, 0] + n[1, 2], n[0, 1] + n[2, 1]))
            turned = a < 0 or (a == 0 and b < 0)
            if turned:
                a, b = -a, -b
            coder.bit(
                negative ^ turned,
                contexts[{(1, 1): 13, (1, 0): 12, (1, -1): 11, (0, 1): 10, (0, 0): 9}[a, b]],
            )
        seen[r + 1, c + 1] = -1 if negative else 1

    places = [(top, c) for top in range(0, h, 4) for c in range(w)]
    number, room = 0, 0
    for plane in reversed(range(planes)):
        one = size >> plane & 1
        for kind in range(3):
            if plane == planes - 1 and kind < 2:
                continue
            raw = bool(style & BYPASS) and kind < 2 and plane + 1 <= planes - 4
            if coder is None:
                coder, count = (_Bits() if raw else _Coded()), 0
                if style & TERMINATE:
                    room = 1
                elif style & BYPASS:
                    room = 10 if number == 0 else (2 if room in (1, 10) else 1)
                else:
                    room = 109
            for top, c in places:
                rows = range(top, min(top + 4, h))
                if kind == 2 and len(rows) == 4 and not any(
                    seen[r + 1, c + 1] or visited[r, c] or np.abs(around(r, c)).any() for r in rows
                ):  # fmt: skip
                    first = next((k for k, r in enumerate(rows) if one[r, c]), None)
                    coder.bit(int(first is not None), contexts[17])
                    if first is None:
                        continue
                    coder.bit(first >> 1, contexts[18])
                    coder.bit(first & 1, contexts[18])
                    sign(top + first, c, raw)
                    rows = range(top + first + 1, top + 4)
                for r in rows:
                    known = seen[r + 1, c + 1] != 0
                    if kind == 1:
                        if known and not visited[r, c]:
                            k = 16 if refined[r, c] else 14 + int(np.abs(around(r, c)).sum() > 1)
                            coder.bit(int(one[r, c]), contexts[k])
                            refined[r, c] = True
                    elif not known and (zero(r, c) > 0 if kind == 0 else not visited[r, c]):
                        coder.bit(int(one[r, c]), contexts[zero(r, c)])
                        if one[r, c]:
                            sign(r, c, raw)
                        if kind == 0:
                            visited[r, c] = True
            if kind == 2:
                visited[:] = False
                if style & SEGMENTATION:
                    for b in (1, 0, 1, 0):
                        coder.bit(b, contexts[18])
            count += 1
            number += 1
            if style & RESET and not raw:
                contexts = _contexts()
            if count == room:
                segments.append((count, coder.raw_end() if raw else coder.end()))
                coder = None
    if coder is not None:
        segments.append((count, coder.raw_end() if isinstance(coder, _Bits) else coder.end()))
    return planes, segments


def _tree(bits: _Bits, values: np.ndarray, r: int, c: int, threshold: int, state: list) -> None:
    """A tag tree's bits for a leaf up to a threshold (B.10.2)."""
    if not state:
        level = values
        while True:
            state.append((level, np.zeros(level.shape, int), np.zeros(level.shape, bool)))
            if level.size == 1:
                break
            hh, ww = (level.shape[0] + 1) // 2, (level.shape[1] + 1) // 2
            level = np.array(
                [
                    [level[2 * i : 2 * i + 2, 2 * j : 2 * j + 2].min() for j in range(ww)]
                    for i in range(hh)
                ]
            )
    low = 0
    for k in reversed(range(len(state))):
        level, known, told = state[k]
        i, j = r >> k, c >> k
        low = max(low, known[i, j])
        while low < threshold and not told[i, j]:
            if low >= level[i, j]:
                bits.bit(1)
                told[i, j] = True
            else:
                bits.bit(0)
                low += 1
        known[i, j] = low


def _forward(x: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """The 5-3 wavelet along the first axis: the low and the high half."""
    n = x.shape[0]
    if n < 2:
        return x, x[:0]
    at = lambda v, k: v[np.abs((k + n - 1) % (2 * n - 2) - (n - 1))]  # noqa: E731
    x = x.copy()
    odd, even = np.arange(1, n, 2), np.arange(0, n, 2)
    x[odd] -= (at(x, odd - 1) + at(x, odd + 1)) >> 1
    x[even] += (at(x, even - 1) + at(x, even + 1) + 2) >> 2
    return x[even], x[odd]


@dataclass
class Component:
    """A component's own coding (``None``: the image's)."""

    levels: int | None = None
    style: int | None = None
    block: tuple[int, int] | None = None
    #: The region of interest (a mask of the samples) and its shift.
    region: int = 0
    guard: int | None = None


@dataclass
class Options:
    levels: int = 2
    style: int = 0
    #: The exponents of a code-block's width and height.
    block: tuple[int, int] = (4, 3)
    guard: int = 2
    bits: int = 8
    signed: bool = False
    #: ``SOP`` and ``EPH`` markers.
    starts: bool = False
    ends: bool = False
    order: int = 0
    #: Changes of the order: (first resolution, first component, end layer, end resolution, end component, order).
    changes: tuple[tuple[int, int, int, int, int, int], ...] = ()
    #: ``"PPM"``, ``"PPT"`` or nothing: where the packet headers stand.
    headers: str = ""
    #: The packets of each tile-part.
    parts: int = 0
    #: The step between the samples of each component.
    steps: tuple[tuple[int, int], ...] = ()
    components: dict[int, Component] = field(default_factory=dict)
    end: bytes = b"\xff\xd9"


def encode(planes: list[np.ndarray], o: Options) -> bytes:
    """The codestream of the components ``planes``."""
    own = [o.components.get(k, Component()) for k in range(len(planes))]

    def get(c: int, name: str):
        value = getattr(own[c], name)
        return getattr(o, name) if value is None else value

    steps = o.steps or ((1, 1),) * len(planes)
    size = (planes[0].shape[1] * steps[0][0], planes[0].shape[0] * steps[0][1])
    packets: dict[tuple[int, int], tuple[bytes, bytes]] = {}
    for c, x in enumerate(planes):
        levels, style, (bw, bh), shift = (
            get(c, "levels"),
            get(c, "style"),
            get(c, "block"),
            own[c].region,
        )
        low = x.astype(np.int64) - (0 if o.signed else 1 << (o.bits - 1))
        bands = []
        for _ in range(levels):
            a, b = _forward(low)
            (ll, hl), (lh, hh) = (tuple(v.T for v in _forward(p.T)) for p in (a, b))
            bands.append([(1, hl), (2, lh), (3, hh)])
            low = ll
        bands.append([(0, low)])
        for r, parts in enumerate(reversed(bands)):
            head, body = _Bits(), b""
            head.bit(1)
            for kind, v in parts:
                if v.size == 0:
                    continue
                most = o.bits + (0, 1, 1, 2)[kind] + get(c, "guard") - 1 + shift
                if shift:
                    v = np.where((np.arange(v.size).reshape(v.shape) % 7) < 3, v << shift, v)
                rows = [v[i : i + (1 << bh)] for i in range(0, v.shape[0], 1 << bh)]
                blocks = [
                    [
                        _block(p[:, j : j + (1 << bw)], kind, style)
                        for j in range(0, v.shape[1], 1 << bw)
                    ]
                    for p in rows
                ]
                empty = np.array([[most - b[0] for b in row] for row in blocks])
                late = np.array([[int(not b[1]) for b in row] for row in blocks])
                first, zeros = [], []
                for i, row in enumerate(blocks):
                    for j, (_, segments) in enumerate(row):
                        _tree(head, late, i, j, 1, first)
                        if not segments:
                            continue
                        _tree(head, empty, i, j, empty[i, j] + 1, zeros)
                        n = sum(s[0] for s in segments)
                        for start, last, ones, width in (
                            (1, 1, "0", 0),
                            (2, 2, "10", 0),
                            (3, 5, "11", 2),
                            (6, 36, "1111", 5),
                            (37, 164, "111111111", 7),
                        ):
                            if start <= n <= last:
                                for b in ones:
                                    head.bit(int(b))
                                head.many(n - start, width)
                        need = max(len(b).bit_length() - (k.bit_length() - 1) for k, b in segments)
                        for _ in range(max(0, need - 3)):
                            head.bit(1)
                        head.bit(0)
                        for k, b in segments:
                            head.many(len(b), max(3, need) + k.bit_length() - 1)
                            body += b
            packets[r, c] = (head.end(), body)

    most = max(get(c, "levels") for c in range(len(planes))) + 1
    whole = ((0, 0, 1, most, len(planes), o.order),)
    order: list[tuple[int, int]] = []
    for r0, c0, _, r1, c1, kind in o.changes or whole:
        rs, cs = range(r0, min(r1, most)), range(c0, min(c1, len(planes)))
        # (By position the packets of one precinct a resolution stand by resolution or by component.)
        some = (
            [(r, c) for c in cs for r in rs] if kind in (3, 4) else [(r, c) for r in rs for c in cs]
        )
        order += [p for p in some if p in packets and p not in order]

    segment = lambda marker, body: struct.pack(">HH", marker, len(body) + 2) + body  # noqa: E731
    coding = lambda levels, block, style: bytes((levels, block[0] - 2, block[1] - 2, style, 1))  # noqa: E731

    def quantized(levels: int, guard: int) -> bytes:
        return bytes([guard << 5, *(o.bits + g << 3 for g in (0, *(1, 1, 2) * levels))])

    siz = struct.pack(">HIIIIIIIIH", 0, *size, 0, 0, *size, 0, 0, len(planes))
    siz += b"".join(bytes((o.bits - 1 | o.signed << 7, dx, dy)) for dx, dy in steps)
    out = b"\xff\x4f" + segment(0xFF51, siz)
    style = o.starts << 1 | o.ends << 2
    out += segment(
        0xFF52, struct.pack(">BBHB", style, o.order, 1, 0) + coding(o.levels, o.block, o.style)
    )
    out += segment(0xFF5C, quantized(o.levels, o.guard))
    for c, p in o.components.items():
        if (p.levels, p.style, p.block) != (None,) * 3:
            out += segment(
                0xFF53, bytes((c, 0)) + coding(get(c, "levels"), get(c, "block"), get(c, "style"))
            )
        out += segment(0xFF5D, bytes((c,)) + quantized(get(c, "levels"), get(c, "guard")))
        if p.region:
            out += segment(0xFF5E, bytes((c, 0, p.region)))
    if o.changes:
        out += segment(0xFF5F, b"".join(struct.pack(">BBHBBB", *p) for p in o.changes))
    size_of = o.parts or len(order)
    parts = [order[i : i + size_of] for i in range(0, len(order), size_of)]
    heads = []
    data = []
    number = 0
    for part in parts:
        h, d = b"", b""
        for p in part:
            head, body = packets[p]
            head += b"\xff\x92" if o.ends else b""
            if o.starts:
                d += b"\xff\x91" + struct.pack(">HH", 4, number)
            number += 1
            if o.headers:
                h += head
                d += body
            else:
                d += head + body
        heads.append(h)
        data.append(d)
    if o.headers == "PPM":
        out += segment(0xFF60, b"\0" + b"".join(struct.pack(">I", len(h)) + h for h in heads))
    for i, (h, d) in enumerate(zip(heads, data, strict=True)):
        extra = segment(0xFF61, bytes((i,)) + h) if o.headers == "PPT" else b""
        length = 12 + len(extra) + 2 + len(d)
        out += (
            b"\xff\x90"
            + struct.pack(">HHIBB", 10, 0, length, i, len(parts))
            + extra
            + b"\xff\x93"
            + d
        )
    return out + o.end
