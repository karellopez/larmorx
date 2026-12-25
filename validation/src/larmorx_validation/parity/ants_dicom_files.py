# SPDX-License-Identifier: Apache-2.0
"""DICOM files for the parity suites, made here element by element (``{gen:fmt/d_<name>.dcm}``; nobody's images): every way
of writing elements GDCM reads, every pixel type, the storage classes whose geometry it looks for in other places, and the
broken files it knows.

:func:`build` writes them into a folder; :data:`GREY`, :data:`COLOURS` and :data:`REFUSED` name them by what ANTs
makes of them.
"""

from __future__ import annotations

import struct
import zlib
from pathlib import Path

import numpy as np

MR = "1.2.840.10008.5.1.4.1.1.4"
CT = "1.2.840.10008.5.1.4.1.1.2"
ENHANCED_MR = "1.2.840.10008.5.1.4.1.1.4.1"
SYNTAXES = {
    "implicit": "1.2.840.10008.1.2",
    "explicit": "1.2.840.10008.1.2.1",
    "deflated": "1.2.840.10008.1.2.1.99",
    "big": "1.2.840.10008.1.2.2",
    "rle": "1.2.840.10008.1.2.5",
    "ge": "1.2.840.113619.5.2",
    "jpeg": "1.2.840.10008.1.2.4.50",
    "jpeg12": "1.2.840.10008.1.2.4.51",
    "lossless": "1.2.840.10008.1.2.4.70",
    "lossless14": "1.2.840.10008.1.2.4.57",
    "progressive": "1.2.840.10008.1.2.4.55",
    "jpegls": "1.2.840.10008.1.2.4.80",
    "jpeglsnear": "1.2.840.10008.1.2.4.81",
    "j2k": "1.2.840.10008.1.2.4.90",
    "j2klossy": "1.2.840.10008.1.2.4.91",
}
LONG = ("OB", "OW", "OF", "OD", "OL", "SQ", "UN", "UT", "UC", "UR")
NUMBERS = {"US": "H", "SS": "h", "UL": "I", "SL": "i", "FL": "f", "FD": "d", "OF": "f"}
UNDEFINED = 0xFFFFFFFF
SIZE = (7, 5)  # columns, rows


def _names(text: str) -> list[str]:
    return text.split()


#: The files of one value a voxel that ANTs reads.
GREY = _names("""
ls_12 ls_16 ls_8 ls_even ls_frames ls_near ls_noise ls_other_size ls_signed ls_split
jpeg12_progressive jpeg12_progressive_noise jpeg12_progressive_restarts
at_cr at_dx at_ge3d at_hardcopy at_none at_none_ot at_pet at_photo at_rtimage at_sc
at_sc_scanned at_two at_us at_us_regions at_us_retired at_xa axes_long axes_none axes_oblique
axes_rounded axes_skew axes_zero bare_explicit bare_implicit big bits bits_rest ct ct_signed cut
dark_i16 dark_i8 dark_u12 dark_u32 dark_u8 deflated enhanced_bare enhanced_lost_explicit
enhanced_lost_implicit enhanced_one enhanced_own_explicit enhanced_own_implicit
enhanced_shared_explicit enhanced_shared_implicit enhanced_still_explicit
enhanced_still_implicit enhanced_uneven_explicit enhanced_uneven_implicit explicit frames_dose
frames_mr frames_nm frames_nm_plain frames_one frames_planes frames_time ge i12 i16 i16s i32 i8
idirty implicit implicit_info intercept_only ishifted jpeg_12in16 jpeg_16 jpeg_16in12 jpeg_16in8
jpeg_8 jpeg_8in16 jpeg_ct jpeg_dark jpeg_early_end jpeg_frames jpeg_lossy jpeg_lossy12
jpeg_lossy12in12 jpeg_lossy_in16 jpeg_no_size jpeg_other_size jpeg_predictor1 jpeg_predictor2
jpeg_predictor3 jpeg_predictor4 jpeg_predictor5 jpeg_predictor6 jpeg_predictor7 jpeg_progressive
jpeg_restarts jpeg_shifted jpeg_signed12 jpeg_signed16 masks no_colour no_item_end
noinfo_explicit noinfo_implicit nopreamble_short odd_length overlay_apart overlay_inside philips
private_implicit rle16 rle32 rle8 rle_frames rle_raw rle_split sequences sequences_defined slope
slope2 slope_huge slope_i32 slope_negative slope_u8 slope_wide slope_zero spacing_none
spacing_one spacing_slices_empty spacing_space spacing_zero strange_colour texts texts_big
texts_implicit texts_unknown too_few too_many trailing twice u12 u16 u32 u8 udirty un16
unknown_explicit unknown_sequence ushifted vr16 wrong_group_length
""")

#: The files of three or four values a voxel.
COLOURS = _names("""
ls_rgb0 ls_rgb0_frames ls_rgb1 ls_rgb1_frames ls_rgb2 ls_rgb2_frames
argb ict ict_planar jpeg_lossy_rgb0 jpeg_lossy_rgb1 jpeg_lossy_rgb2 jpeg_lossy_ybr0
jpeg_lossy_ybr1 jpeg_lossy_ybr2 jpeg_lossy_ybr4220 jpeg_lossy_ybr4221 jpeg_lossy_ybr4222
jpeg_rgb jpeg_rgb_ids jpeg_rgb_scans jpeg_ybr no_colour_rgb palette palette16 palette8
palette_segments rgb rgb16 rgb_frames rgb_lower rgb_planar rle_rgb rle_rgb16 rle_ybr ybr ybr422
ybr_planar
""")

#: The files ANTs refuses, or crashes on.
REFUSED = _names("""
ls_cut
at_unknown at_waveform ct_positive cut_header i12_padded i24in32 jpeg_cut jpeg_frames_split
jpeg_missing jpeg_split no_bits no_syntax nopreamble_explicit nopreamble_implicit rle_broken
rle_missing u12_padded u24in32 u64
""")


class Writer:
    """Data elements as bytes: explicit or implicit, little or big endian."""

    def __init__(self, implicit: bool = False, big: bool = False) -> None:
        self.implicit, self.order = implicit, ">" if big else "<"

    def tag(self, tag: int) -> bytes:
        return struct.pack(self.order + "HH", tag >> 16, tag & 0xFFFF)

    def length(self, n: int) -> bytes:
        return struct.pack(self.order + "I", n)

    def head(self, tag: int, vr: str, n: int) -> bytes:
        if self.implicit:
            return self.tag(tag) + self.length(n)
        if vr in LONG:
            return self.tag(tag) + vr.encode() + b"\0\0" + self.length(n)
        return self.tag(tag) + vr.encode() + struct.pack(self.order + "H", n)

    def value(self, vr: str, value) -> bytes:
        if isinstance(value, np.ndarray):
            return value.astype(value.dtype.newbyteorder(self.order)).tobytes()
        if isinstance(value, bytes):
            return value + b"\0" * (len(value) % 2)
        if vr in NUMBERS:
            values = value if isinstance(value, (list, tuple)) else [value]
            return struct.pack(self.order + NUMBERS[vr] * len(values), *values)
        if vr == "AT":
            return b"".join(self.tag(t) for t in value)
        text = str(value).encode()
        return text + (b"\0" if vr == "UI" else b" ") * (len(text) % 2)

    def element(self, tag: int, vr: str, value) -> bytes:
        if vr == "SQ":
            return self.sequence(tag, value)
        data = self.value(vr, value)
        return self.head(tag, vr, len(data)) + data

    def sequence(
        self, tag: int, items: list[list], *, defined: bool = False, vr: str = "SQ"
    ) -> bytes:
        """Items of elements ``(tag, vr, value)``, with or without lengths."""
        out = b""
        for item in items:
            body = b"".join(self.element(*e) for e in item)
            out += self.tag(0xFFFEE000) + self.length(len(body) if defined else UNDEFINED) + body
            out += b"" if defined else self.tag(0xFFFEE00D) + self.length(0)
        if not defined:
            out += self.tag(0xFFFEE0DD) + self.length(0)
        return self.head(tag, vr, len(out) if defined else UNDEFINED) + out

    def fragments(self, parts: list[bytes], table: bytes = b"") -> bytes:
        out = self.tag(0x7FE00010) + b"OB\0\0" + self.length(UNDEFINED)
        for p in [table, *parts]:
            p += b"\0" * (len(p) % 2)
            out += self.tag(0xFFFEE000) + self.length(len(p)) + p
        return out + self.tag(0xFFFEE0DD) + self.length(0)


def meta(storage: str | None, syntax: str, *, implicit: bool = False) -> bytes:
    """The file's own information (group 0002)."""
    w = Writer(implicit)
    body = w.element(0x00020001, "OB", b"\0\1")
    if storage:
        body += w.element(0x00020002, "UI", storage)
    body += w.element(0x00020003, "UI", "1.2.3.4.5") + w.element(0x00020010, "UI", syntax)
    body += w.element(0x00020012, "UI", "1.2.3")
    return w.element(0x00020000, "UL", len(body)) + body


def image(
    pixels: np.ndarray | bytes | None,
    *,
    storage: str | None = MR,
    size: tuple[int, int] = SIZE,
    frames: int | None = None,
    samples: int = 1,
    colour: str | None = "MONOCHROME2",
    bits: tuple[int, int, int, int] = (16, 16, 15, 0),
    extra: dict[int, tuple] | None = None,
    without: tuple[int, ...] = (),
    pixel_vr: str = "OW",
) -> list[tuple]:
    """The elements of one image, in order; ``extra`` replaces and adds, ``without`` leaves out."""
    columns, rows = size
    d: dict[int, tuple] = {
        0x00080008: ("CS", "ORIGINAL\\PRIMARY"),
        0x00080018: ("UI", "1.2.3.4.5"),
        0x00080060: ("CS", "MR"),
        0x00100010: ("PN", "Phantom^Made"),
        0x00100030: ("DA", "19700101"),
        0x00180050: ("DS", "3.5"),
        0x00180088: ("DS", "4.25"),
        0x00200032: ("DS", "-10.5\\20.25\\30.125"),
        0x00200037: ("DS", "1\\0\\0\\0\\0.8\\0.6"),
        0x00280002: ("US", samples),
        0x00280010: ("US", rows),
        0x00280011: ("US", columns),
        0x00280030: ("DS", "1.25\\0.75"),
        **{
            0x00280000 + e: ("US", v)
            for e, v in zip((0x100, 0x101, 0x102, 0x103), bits, strict=True)
        },
    }
    if storage:
        d[0x00080016] = ("UI", storage)
    if colour:
        d[0x00280004] = ("CS", colour)
    if frames is not None:
        d[0x00280008] = ("IS", str(frames))
    if pixels is not None:
        d[0x7FE00010] = (pixel_vr, pixels)
    d.update(extra or {})
    return [(t, *d[t]) for t in sorted(d) if t not in without]


def run_lengths(planes: list[bytes]) -> bytes:
    """One frame as DICOM's run lengths: a segment for every plane of bytes."""
    segments = []
    for plane in planes:
        out, i = b"", 0
        while i < len(plane):
            n = 1
            while n < 128 and i + n < len(plane) and plane[i + n] == plane[i]:
                n += 1
            if n > 1:
                out += bytes([257 - n, plane[i]])
            else:
                while n < 128 and i + n < len(plane) and plane[i + n] != plane[i + n - 1]:
                    n += 1
                out += bytes([n - 1]) + plane[i : i + n]
            i += n
        segments.append(out + b"\0" * (len(out) % 2))
    starts = [64 + sum(map(len, segments[:k])) for k in range(len(segments))]
    head = struct.pack("<16I", len(segments), *starts, *([0] * (15 - len(segments))))
    return head + b"".join(segments)


def planes(x: np.ndarray) -> list[bytes]:
    """The bytes of every sample, the highest first."""
    b = x.astype(x.dtype.newbyteorder(">")).tobytes()
    n = x.dtype.itemsize
    return [b[k::n] for k in range(n)]


def _segment(marker: int, body: bytes) -> bytes:
    return struct.pack(">BBH", 0xFF, marker, len(body) + 2) + body


class _Bits:
    """A JPEG scan's bits, a zero after every 0xff."""

    def __init__(self) -> None:
        self.bits = ""

    def code(self, value: int, length: int) -> None:
        self.bits += format(value, f"0{length}b") if length else ""

    def signed(self, v: int) -> None:
        """The extra bits of ``v`` after its category."""
        n = abs(v).bit_length()
        self.code(v if v > 0 else v + (1 << n) - 1, n)

    def done(self) -> bytes:
        bits = self.bits + "1" * (-len(self.bits) % 8)
        return bytes(int(bits[i : i + 8], 2) for i in range(0, len(bits), 8)).replace(
            b"\xff", b"\xff\0"
        )


def lossless_jpeg(
    x: np.ndarray,
    precision: int,
    predictor: int = 1,
    shift: int = 0,
    *,
    rows: int = 0,
    ids: bytes = b"\1\2\3",
    scans: bool = False,
) -> bytes:
    """A lossless JPEG stream (process 14) of ``x`` (rows, columns[, samples]), restarted every ``rows`` rows."""
    x = x.reshape(*x.shape[:2], -1).astype(int) >> shift
    height, width, n = x.shape
    # Seventeen categories, codes of five bits.
    head = b"\xff\xd8" + _segment(
        0xC4, b"\0" + bytes([0, 0, 0, 0, 17] + [0] * 11) + bytes(range(17))
    )
    parts = b"".join(bytes([ids[k], 0x11, 0]) for k in range(n))
    head += _segment(0xC3, struct.pack(">BHHB", precision, height, width, n) + parts)
    if rows:
        head += _segment(0xDD, struct.pack(">H", rows * width))
    out = head
    for part in [[k] for k in range(n)] if scans else [list(range(n))]:
        body = bytes([len(part)]) + b"".join(bytes([ids[k], 0]) for k in part)
        out += _segment(0xDA, body + bytes([predictor, 0, shift]))
        w = _Bits()
        for r in range(height):
            fresh = r % rows == 0 if rows else r == 0
            if fresh and r:
                out += w.done() + bytes([0xFF, 0xD0 + (r // rows - 1) % 8])
                w = _Bits()
            for c in range(width):
                for k in part:
                    a, b = int(x[r, c - 1, k]) if c else 0, int(x[r - 1, c, k]) if r else 0
                    d = int(x[r - 1, c - 1, k]) if r and c else 0
                    if fresh:
                        p = a if c else 1 << (precision - shift - 1)
                    elif c == 0:
                        p = b
                    else:
                        p = (
                            a,
                            b,
                            d,
                            a + b - d,
                            a + ((b - d) >> 1),
                            b + ((a - d) >> 1),
                            (a + b) >> 1,
                        )[predictor - 1]
                    v = (int(x[r, c, k]) - p + 32767) % 65536 - 32767
                    s = abs(v).bit_length()
                    w.code(s, 5)
                    if s < 16:
                        w.signed(v)
        out += w.done()
    return out + b"\xff\xd9"


def jpeg12(x: np.ndarray, step: int = 7) -> bytes:
    """A sequential JPEG stream of 12 bits (process 4) of a gray image, every coefficient in steps of ``step``."""
    height, width = x.shape
    padded = np.pad(x.astype(float), ((0, -height % 8), (0, -width % 8)), mode="edge") - 2048
    k = np.arange(8)
    basis = np.cos((2 * k[:, None] + 1) * k[None] * np.pi / 16) * np.where(
        k == 0, np.sqrt(1 / 8), 0.5
    )
    order = sorted(
        range(64), key=lambda i: (i // 8 + i % 8, (i // 8 if (i // 8 + i % 8) % 2 else i % 8))
    )
    symbols = [r << 4 | s for r in range(16) for s in range(1, 15)] + [0, 0xF0]
    dc = b"\0" + bytes([0, 0, 0, 0, 16] + [0] * 11) + bytes(range(16))
    ac = b"\x10" + bytes([0] * 7 + [len(symbols)] + [0] * 8) + bytes(symbols)
    out = (
        b"\xff\xd8"
        + _segment(0xDB, b"\0" + bytes([step] * 64))
        + _segment(0xC4, dc)
        + _segment(0xC4, ac)
    )
    out += _segment(0xC1, struct.pack(">BHHB", 12, height, width, 1) + b"\1\x11\0")
    out += _segment(0xDA, b"\1\1\0\0\x3f\0")
    w, last = _Bits(), 0
    for r in range(0, padded.shape[0], 8):
        for c in range(0, padded.shape[1], 8):
            q = (
                np.rint(basis.T @ padded[r : r + 8, c : c + 8] @ basis / step)
                .astype(int)
                .ravel()[order]
            )
            d, last = int(q[0]) - last, int(q[0])
            w.code(abs(d).bit_length(), 5)
            w.signed(d)
            run = 0
            filled = np.flatnonzero(q[1:])
            for v in q[1 : 2 + filled[-1]] if len(filled) else []:
                if v == 0:
                    run += 1
                    continue
                while run > 15:
                    w.code(symbols.index(0xF0), 8)
                    run -= 16
                w.code(symbols.index(run << 4 | abs(int(v)).bit_length()), 8)
                w.signed(int(v))
                run = 0
            if not len(filled) or filled[-1] < 62:
                w.code(symbols.index(0), 8)
    return out + w.done() + b"\xff\xd9"


class _Files:
    def __init__(self, folder: Path) -> None:
        self.folder = folder
        rng = np.random.default_rng(23)
        shape = SIZE[::-1]
        self.rng = rng
        self.u12 = rng.integers(0, 4096, shape).astype("<u2")
        self.i12 = rng.integers(-2048, 2048, shape).astype("<i2")
        self.u8 = rng.integers(0, 256, shape).astype("u1")
        self.stack = rng.integers(0, 4096, (4, *shape)).astype("<u2")
        self.rgb = rng.integers(0, 256, (*shape, 3)).astype("u1")

    def save(
        self,
        name: str,
        elements: list[tuple] | bytes,
        syntax: str = "explicit",
        *,
        preamble: bool = True,
        information: bytes | None = None,
        storage: str | None = MR,
        tail: bytes = b"",
    ) -> None:
        """One file ``d_<name>.dcm``; ``information`` instead of the usual group 0002."""
        w = Writer(syntax in ("implicit", "ge"), syntax == "big")
        body = (
            elements if isinstance(elements, bytes) else b"".join(w.element(*e) for e in elements)
        )
        if syntax == "deflated":
            z = zlib.compressobj(6, zlib.DEFLATED, -15)
            body = z.compress(body) + z.flush()
        info = meta(storage, SYNTAXES[syntax]) if information is None else information
        head = bytes(128) + b"DICM" if preamble else b""
        (self.folder / f"d_{name}.dcm").write_bytes(head + info + body + tail)

    def fragments(
        self, name: str, elements: list[tuple], parts: list[bytes], syntax: str, **kw
    ) -> None:
        w = Writer()
        body = b"".join(w.element(*e) for e in elements)
        self.save(name, body + w.fragments(parts), syntax, **kw)


def _ways(f: _Files) -> None:
    """How the elements are written."""
    mr = image(f.u12, bits=(16, 12, 11, 0))
    for syntax in ("explicit", "implicit", "big", "deflated"):
        f.save(syntax, mr, syntax)
    f.save("ge", image(f.u12.byteswap(), bits=(16, 12, 11, 0)), "ge")
    for syntax in ("explicit", "implicit"):
        f.save(f"bare_{syntax}", mr, syntax, preamble=False, information=b"")
        f.save(f"noinfo_{syntax}", mr, syntax, information=b"")
        f.save(f"nopreamble_{syntax}", mr, syntax, preamble=False)
    short = meta(MR, SYNTAXES["explicit"]).replace(b"\2\0\1\0OB\0\0\2\0\0\0\0\1", b"")
    f.save("nopreamble_short", mr, preamble=False, information=short)
    f.save("implicit_info", mr, information=meta(MR, SYNTAXES["explicit"], implicit=True))
    f.save("wrong_group_length", mr, information=meta(MR, SYNTAXES["explicit"])[:8] + b"\7\0\0\0"
           + meta(MR, SYNTAXES["explicit"])[12:])  # fmt: skip
    f.save("no_syntax", mr, information=Writer().element(0x00020000, "UL", 26)
           + Writer().element(0x00020002, "UI", MR))  # fmt: skip
    w = Writer()
    body = b"".join(w.element(*e) for e in mr)
    f.save("trailing", mr, tail=w.element(0xFFFCFFFC, "OB", bytes(12)))
    f.save("twice", w.element(0x00080008, "CS", "FIRST") + body)
    # Sequences: with and without lengths, nested, unknown, private and implicit within explicit ones.
    inner = [(0x00081150, "UI", MR), (0x00081155, "UI", "1.2.3.9")]
    nested = [[(0x00081140, "SQ", [inner, inner]), (0x00081150, "UI", CT)], []]
    start = 0x00081160
    before = b"".join(w.element(*e) for e in mr if e[0] < start)
    after = b"".join(w.element(*e) for e in mr if e[0] > start)
    f.save("sequences", before + w.sequence(0x00081199, nested) + after)
    f.save("sequences_defined", before + w.sequence(0x00081199, nested, defined=True) + after)
    i = Writer(implicit=True)
    unknown = lambda s, vr: w.tag(0x00091010) + vr + b"\0\0" + w.length(UNDEFINED) + s[8:]  # noqa: E731
    creator = w.element(0x00090010, "LO", "MADE HERE")
    implicit = i.sequence(0x00091010, nested)
    f.save("unknown_sequence", before + creator + unknown(implicit, b"UN") + after)
    explicit = w.sequence(0x00091010, nested)
    f.save(
        "unknown_explicit",
        before + creator + w.head(0x00091010, "UN", UNDEFINED) + explicit[12:] + after,
    )
    f.save("private_implicit", before + creator + i.element(0x00091011, "LO", "no VR here") + after)
    f.save("vr16", before + w.tag(0x00091011) + b"\0\0" + struct.pack("<H", 4) + b"abcd" + after)
    f.save("un16", before + w.tag(0x00091011) + b"UN" + struct.pack("<H", 4) + b"abcd" + after)
    f.save("no_item_end", before + w.head(0x00081199, "SQ", UNDEFINED) + w.tag(0xFFFEE000) + w.length(UNDEFINED)
           + w.element(0x00081150, "UI", MR) + w.tag(0xFFFEE0DD) + w.length(0) + after)  # fmt: skip
    f.save("odd_length", before + w.tag(0x00081199) + b"LO" + struct.pack("<H", 3) + b"abc" + after)
    f.save("cut", body[:-20])
    f.save("cut_header", body[:200])
    f.save("too_few", image(f.u12.tobytes()[:-10], bits=(16, 12, 11, 0)))
    f.save("too_many", image(f.u12.tobytes() + bytes(10), bits=(16, 12, 11, 0)))


def _types(f: _Files) -> None:
    """The types of the pixels, and what is done with their values."""
    r = f.rng
    shape = SIZE[::-1]
    f.save("u8", image(f.u8, bits=(8, 8, 7, 0), pixel_vr="OB"))
    f.save("i8", image(f.u8.astype("i1"), bits=(8, 8, 7, 1), pixel_vr="OB"))
    f.save("i16", image(f.i12 * 9))
    f.save("i16s", image(f.i12 * 9, bits=(16, 16, 15, 1)))
    f.save("i12", image(f.i12, bits=(16, 12, 11, 1)))
    f.save("u16", image(f.u12 * 15))
    for sign in (0, 1):
        wide = r.integers(-(2**31) * sign, 2 ** (32 - sign), shape).astype("<i4" if sign else "<u4")
        f.save(f"{'iu'[1 - sign]}32", image(wide, bits=(32, 32, 31, sign)))
        f.save(f"{'iu'[1 - sign]}24in32", image(wide // 256, bits=(32, 24, 23, sign)))
        packed = r.integers(0, 256, 3 * 7 * 5).astype("u1").tobytes()
        f.save(f"{'iu'[1 - sign]}12_padded", image(packed, size=(14, 5), bits=(12, 12, 11, sign)))
        packed = r.integers(0, 256, 3 * 8 * 5).astype("u1").tobytes()
        f.save(f"{'iu'[1 - sign]}12", image(packed, size=(16, 5), bits=(12, 12, 11, sign)))
        dirty = r.integers(0, 65536, shape).astype("<u2")
        f.save(f"{'iu'[1 - sign]}dirty", image(dirty, bits=(16, 12, 11, sign)))
        f.save(f"{'iu'[1 - sign]}shifted", image(dirty, bits=(16, 12, 9, sign)))
    f.save("masks", image(f.u12, bits=(0xFFFF, 0x0FFF, 0x0FFE, 0)))
    f.save(
        "bits",
        image(
            r.integers(0, 256, 5).astype("u1").tobytes(),
            size=(8, 5),
            bits=(1, 1, 0, 0),
            pixel_vr="OB",
        ),
    )
    f.save(
        "bits_rest",
        image(r.integers(0, 256, 6).astype("u1").tobytes(), bits=(1, 1, 0, 0), pixel_vr="OB"),
    )
    f.save("u64", image(r.integers(0, 256, 8 * 35).astype("u1").tobytes(), bits=(64, 64, 63, 0)))
    f.save("no_bits", image(f.u12, without=(0x00280100,)))
    scale = lambda i, s: {0x00281052: ("DS", i), 0x00281053: ("DS", s)}  # noqa: E731
    ct = {"storage": CT, "bits": (16, 12, 11, 0)}
    f.save("ct", image(f.u12, extra=scale("-1024", "1"), **ct))
    f.save("ct_signed", image(f.i12, storage=CT, bits=(16, 12, 11, 1), extra=scale("-1024", "1")))
    f.save("ct_positive", image(f.i12, storage=CT, bits=(16, 12, 11, 1), extra=scale("2048", "1")))
    f.save("slope", image(f.u12, extra=scale("-3.5", "0.0721"), **ct))
    f.save("slope2", image(f.u12, extra=scale("0", "2"), **ct))
    f.save("slope_wide", image(f.u12, extra=scale("-100000", "300"), **ct))
    f.save("slope_huge", image(f.u12, extra=scale("0", "2000000"), **ct))
    f.save("slope_negative", image(f.u12, extra=scale("5", "-1"), **ct))
    f.save("slope_zero", image(f.u12, extra=scale("7", "0"), **ct))
    f.save("intercept_only", image(f.u12, extra={0x00281052: ("DS", "12")}, **ct))
    f.save("slope_u8", image(f.u8, bits=(8, 8, 7, 0), pixel_vr="OB", extra=scale("-3", "1")))
    f.save(
        "slope_i32", image(f.i12.astype("<i4") * 7, bits=(32, 32, 31, 1), extra=scale("1", "0.5"))
    )
    f.save("philips", image(f.u12, bits=(16, 12, 11, 0), extra={
        0x20050010: ("LO", "Philips MR Imaging DD 005"), 0x20051009: ("DS", "3"), 0x2005100A: ("DS", "2")}))  # fmt: skip
    for name, x, bits in (
        ("u8", f.u8, (8, 8, 7, 0)),
        ("i8", f.u8.astype("i1"), (8, 8, 7, 1)),
        ("u12", f.u12, (16, 12, 11, 0)),
        ("i16", f.i12 * 9, (16, 16, 15, 1)),
        ("u32", f.u12.astype("<u4"), (32, 32, 31, 0)),
    ):
        f.save(f"dark_{name}", image(x, colour="MONOCHROME1", bits=bits))
    overlay = {
        0x60000010: ("US", 5),
        0x60000011: ("US", 7),
        0x60000100: ("US", 16),
        0x60000102: ("US", 13),
    }
    f.save("overlay_inside", image(f.u12 | 0x2000, bits=(16, 12, 11, 0), extra=overlay))
    own = {
        **overlay,
        0x60000102: ("US", 0),
        0x60000100: ("US", 1),
        0x60003000: ("OW", bytes(range(6))),
    }
    f.save("overlay_apart", image(f.u12, bits=(16, 12, 11, 0), extra=own))


def _colours(f: _Files) -> None:
    eight = {"samples": 3, "bits": (8, 8, 7, 0), "pixel_vr": "OB"}
    planar = np.moveaxis(f.rgb, -1, 0)
    for name, colour in (("rgb", "RGB"), ("ybr", "YBR_FULL"), ("ict", "YBR_ICT")):
        f.save(name, image(f.rgb, colour=colour, **eight))
        f.save(
            f"{name}_planar", image(planar, colour=colour, extra={0x00280006: ("US", 1)}, **eight)
        )
    f.save("rgb16", image(f.rgb.astype("<u2") * 200, samples=3, colour="RGB", bits=(16, 16, 15, 0)))
    f.save("rgb_frames", image(np.stack([planar, planar[::-1]]), colour="RGB", frames=2,
                               extra={0x00280006: ("US", 1)}, **eight))  # fmt: skip
    f.save("argb", image(np.concatenate([f.rgb, f.rgb[..., :1]], -1), colour="ARGB", samples=4,
                         bits=(8, 8, 7, 0), pixel_vr="OB"))  # fmt: skip
    f.save(
        "ybr422",
        image(
            f.rng.integers(0, 256, (5, 8, 2)).astype("u1"),
            size=(8, 5),
            colour="YBR_FULL_422",
            **eight,
        ),
    )
    f.save("rgb_lower", image(f.rgb, colour="rgb", **eight))
    f.save("no_colour", image(f.u12, colour=None))
    f.save("no_colour_rgb", image(f.rgb, colour=None, **eight))
    f.save("strange_colour", image(f.u12, colour="GREY"))
    tables = f.rng.integers(0, 65536, (3, 256)).astype("<u2")
    descriptor = {0x00281101 + k: ("US", [256, 0, 16]) for k in range(3)}
    data = {0x00281201 + k: ("OW", tables[k]) for k in range(3)}
    palette = {"colour": "PALETTE COLOR", "bits": (8, 8, 7, 0), "pixel_vr": "OB"}
    f.save("palette", image(f.u8, extra={**descriptor, **data}, **palette))
    d8 = {0x00281101 + k: ("US", [200, 0, 8]) for k in range(3)}
    t8 = {0x00281201 + k: ("OW", tables[k, :100]) for k in range(3)}
    f.save("palette8", image(f.u8 % 200, extra={**d8, **t8}, **palette))
    wide = {0x00281101 + k: ("US", [0, 0, 16]) for k in range(3)}
    t16 = {0x00281201 + k: ("OW", f.rng.integers(0, 65536, 65536).astype("<u2")) for k in range(3)}
    f.save("palette16", image(f.u12 * 16, colour="PALETTE COLOR", extra={**wide, **t16}))
    # Values, a line to a value, the first two segments again.
    segments = np.array(
        [0, 4, 100, 9000, 70, 65535, 1, 65500, 40, 2, 1, 0, 0, 0, 28, *range(28)], "<u2"
    )
    seg = {0x00281221 + k: ("OW", segments + 0) for k in range(3)}
    f.save("palette_segments", image(f.u12 * 16, colour="PALETTE COLOR", extra={**wide, **seg}))


def _places(f: _Files) -> None:
    """Spacing, position and direction by the class of the file."""
    b = {"bits": (16, 12, 11, 0)}
    classes = {
        "cr": "1.2.840.10008.5.1.4.1.1.1",
        "dx": "1.2.840.10008.5.1.4.1.1.1.1",
        "xa": "1.2.840.10008.5.1.4.1.1.12.1",
        "sc": "1.2.840.10008.5.1.4.1.1.7",
        "pet": "1.2.840.10008.5.1.4.1.1.128",
        "us": "1.2.840.10008.5.1.4.1.1.6.1",
        "us_retired": "1.2.840.10008.5.1.4.1.1.6",
        "rtimage": "1.2.840.10008.5.1.4.1.1.481.1",
        "hardcopy": "1.2.840.10008.5.1.1.29",
        "photo": "1.2.840.10008.5.1.4.1.1.77.1.4",
        "ge3d": "1.2.840.113619.4.26",
        "unknown": "1.2.3.4",
        "waveform": "1.2.840.10008.5.1.4.1.1.9.1.1",
    }
    more = {
        0x00181164: ("DS", "0.2\\0.3"),
        0x30020011: ("DS", "0.4\\0.5"),
        0x00182010: ("DS", "0.6\\0.7"),
    }
    for name, uid in classes.items():
        f.save(f"at_{name}", image(f.u12, storage=uid, extra=more, **b), storage=uid)
    f.save("at_sc_scanned", image(f.u12, storage=classes["sc"], extra=more, without=(0x00280030,), **b),
           storage=classes["sc"])  # fmt: skip
    f.save("at_none", image(f.u12, storage=None, **b), storage=None)
    f.save(
        "at_none_ot",
        image(f.u12, storage=None, extra={0x00080060: ("CS", "OT")}, **b),
        storage=None,
    )
    f.save("at_two", image(f.u12, storage=CT, **b), storage=MR)
    region = [[(0x0018602C, "FD", 0.031), (0x0018602E, "FD", 0.042)]]
    f.save("at_us_regions", image(f.u12, storage=classes["us"], extra={0x00186011: ("SQ", region)}, **b),
           storage=classes["us"])  # fmt: skip
    for name, spacing in (("one", "1.5"), ("zero", "0\\0.75"), ("space", " 1.5 \\ 0.25 ")):
        f.save(f"spacing_{name}", image(f.u12, extra={0x00280030: ("DS", spacing)}, **b))
    f.save("spacing_none", image(f.u12, without=(0x00280030, 0x00180088), **b))
    f.save("spacing_slices_empty", image(f.u12, extra={0x00180088: ("DS", "")}, **b))
    for name, cosines in (
        ("long", "2\\0\\0\\0\\1.6\\1.2"),
        ("skew", "1\\0\\0\\0.5\\0.8\\0.6"),
        ("rounded", "0.9998\\0.02\\0\\-0.02\\0.8\\0.6"),
        ("zero", "0\\0\\0\\0\\0\\0"),
        ("oblique", "0.36\\0.48\\-0.8\\-0.8\\0.6\\0"),
    ):
        f.save(f"axes_{name}", image(f.u12, extra={0x00200037: ("DS", cosines)}, **b))
    f.save("axes_none", image(f.u12, without=(0x00200037, 0x00200032), **b))
    # Frames.
    f.save("frames_mr", image(f.stack, frames=4, **b))
    f.save("frames_one", image(f.u12, frames=1, **b))
    f.save(
        "frames_planes", image(f.stack, extra={0x00280005: ("US", 3), 0x00280012: ("US", 4)}, **b)
    )
    time = {0x00280009: ("AT", [0x00181063]), 0x00181063: ("DS", "33.3")}
    f.save("frames_time", image(f.stack, storage=classes["xa"], frames=4, extra=time,
                                without=(0x00180088,), **b), storage=classes["xa"])  # fmt: skip
    dose = "1.2.840.10008.5.1.4.1.1.481.2"
    grid = {0x3004000C: ("DS", "0\\2.5\\5\\7.5"), 0x3004000E: ("DS", "0.01")}
    f.save("frames_dose", image(f.stack, storage=dose, frames=4, extra=grid, **b), storage=dose)
    nm = "1.2.840.10008.5.1.4.1.1.20"
    detector = [[(0x00200032, "DS", "1\\2\\3"), (0x00200037, "DS", "0\\1\\0\\0\\0\\-1")]]
    f.save(
        "frames_nm",
        image(f.stack, storage=nm, frames=4, extra={0x00540022: ("SQ", detector)}, **b),
        storage=nm,
    )
    f.save("frames_nm_plain", image(f.stack, storage=nm, frames=4, **b), storage=nm)
    measures = (
        0x00289110,
        "SQ",
        [[(0x00180050, "DS", "2"), (0x00180088, "DS", "2.2"), (0x00280030, "DS", "1.1\\0.9")]],
    )
    turned = (0x00209116, "SQ", [[(0x00200037, "DS", "0\\1\\0\\0\\0\\-1")]])
    change = (0x00289145, "SQ", [[(0x00281052, "DS", "-5"), (0x00281053, "DS", "0.5")]])
    at = lambda x: (0x00209113, "SQ", [[(0x00200032, "DS", f"{x}\\2\\3")]])  # noqa: E731
    plain = (0x00200032, 0x00200037, 0x00280030, 0x00180088)
    for name, shared, frames in (
        ("shared", [measures, turned, change], [[at(-3 * k)] for k in range(4)]),
        ("own", [], [[at(-3 * k), turned, measures, change] for k in range(4)]),
        ("uneven", [measures, turned], [[at(-(k**2))] for k in range(4)]),
        ("still", [measures, turned], [[at(1)] for _ in range(4)]),
        ("lost", [measures], [[(0x00209111, "SQ", [[]])] for _ in range(4)]),
    ):
        groups = {0x52009229: ("SQ", [shared]), 0x52009230: ("SQ", frames)}
        stack = image(f.stack, storage=ENHANCED_MR, frames=4, extra=groups, without=plain, **b)
        for syntax in ("explicit", "implicit"):
            f.save(f"enhanced_{name}_{syntax}", stack, syntax, storage=ENHANCED_MR)
    one = {0x52009229: ("SQ", [[measures, turned]]), 0x52009230: ("SQ", [[at(5)]])}
    f.save(
        "enhanced_one",
        image(f.u12, storage=ENHANCED_MR, frames=1, extra=one, without=plain, **b),
        storage=ENHANCED_MR,
    )
    f.save("enhanced_bare", image(f.stack, storage=ENHANCED_MR, frames=4, **b), storage=ENHANCED_MR)


def _texts(f: _Files) -> None:
    """Elements of every representation, for the writers that keep them."""
    every = {
        0x00080005: ("CS", "ISO_IR 100"),
        0x00080020: ("DA", "20200102"),
        0x00080070: ("LO", "Nobody "),
        0x00081030: ("LO", "study"),
        0x00100020: ("LO", "ID7"),
        0x00100040: ("CS", "O"),
        0x00101010: ("AS", "042Y"),
        0x00104000: ("LT", "a comment\r\nof two lines"),
        0x00180020: ("CS", "GR\\SE"),
        0x00180081: ("DS", "12.5"),
        0x00181310: ("US", [0, 64, 64, 0]),
        0x00189074: ("DT", "20200102101112"),
        0x00189087: ("FD", 1000.123456789),
        0x00189089: ("FD", [0.1, 1e-7, 123456789.0]),
        0x00186020: ("SL", -7),
        0x00280009: ("AT", [0x00181063, 0x00180081]),
        0x00280106: ("SS", -3),
        0x00280107: ("SS", 77),
        0x00280120: ("US", 0),
        0x00281050: ("DS", "40\\80"),
        0x00200062: ("CS", ""),
        0x00089459: ("FL", 3.14159274),
        0x00700084: ("PN", "Some^One"),
        0x00420011: ("OB", b"%PDF-"),
        0x00091001: ("LO", "private"),
        0x00090010: ("LO", "MADE HERE"),
        0x00180028: ("LO", "unknown to the dictionary"),
        0x50000005: ("US", 1),
        0x50003000: ("OW", b"\1\2\3\4"),
    }
    f.save("texts", image(f.i12, bits=(16, 12, 11, 1), extra=every))
    f.save("texts_implicit", image(f.i12, bits=(16, 12, 11, 1), extra=every), "implicit")
    f.save("texts_big", image(f.i12, bits=(16, 12, 11, 1), extra=every), "big")
    unknown = {
        t: ("UN", v[1] if isinstance(v[1], bytes) else str(v[1]).encode()) for t, v in every.items()
    }
    f.save("texts_unknown", image(f.u12, extra=unknown))


def _runs(f: _Files) -> None:
    low = f.u12 // 512 * 512
    f.fragments("rle16", image(None, bits=(16, 12, 11, 0)), [run_lengths(planes(low))], "rle")
    f.fragments(
        "rle8", image(None, bits=(8, 8, 7, 0)), [run_lengths([(f.u8 // 64).tobytes()])], "rle"
    )
    rgb = [f.rgb[..., k].tobytes() for k in range(3)]
    f.fragments(
        "rle_rgb",
        image(None, samples=3, colour="RGB", bits=(8, 8, 7, 0)),
        [run_lengths(rgb)],
        "rle",
    )
    f.fragments(
        "rle_ybr",
        image(None, samples=3, colour="YBR_FULL", bits=(8, 8, 7, 0)),
        [run_lengths(rgb)],
        "rle",
    )
    wide = f.rgb.astype("<u2") * 257 + 3
    six = [p for k in range(3) for p in planes(wide[..., k])]
    f.fragments(
        "rle_rgb16",
        image(None, samples=3, colour="RGB", bits=(16, 16, 15, 0)),
        [run_lengths(six)],
        "rle",
    )
    f.fragments(
        "rle32",
        image(None, bits=(32, 32, 31, 0)),
        [run_lengths(planes(f.u12.astype("<u4") * 70000))],
        "rle",
    )
    stack = [run_lengths(planes(s)) for s in f.stack]
    f.fragments("rle_frames", image(None, frames=4, bits=(16, 12, 11, 0)), stack, "rle")
    f.fragments(
        "rle_split", image(None, bits=(16, 12, 11, 0)), [stack[0][:64], stack[0][64:]], "rle"
    )
    f.fragments("rle_missing", image(None, frames=4, bits=(16, 12, 11, 0)), stack[:3], "rle")
    f.fragments("rle_broken", image(None, bits=(16, 12, 11, 0)), [stack[0][:80]], "rle")
    f.save("rle_raw", image(f.u12, bits=(16, 12, 11, 0)), information=meta(MR, SYNTAXES["rle"]))


def _jpegs(f: _Files) -> None:
    import io

    from PIL import Image

    gray = lambda *bits: image(None, bits=bits)  # noqa: E731
    for p in range(1, 8):
        f.fragments(
            f"jpeg_predictor{p}", gray(16, 12, 11, 0), [lossless_jpeg(f.u12, 12, p)], "lossless14"
        )
    f.fragments("jpeg_shifted", gray(16, 12, 11, 0), [lossless_jpeg(f.u12, 12, 4, 2)], "lossless14")
    f.fragments(
        "jpeg_restarts", gray(16, 12, 11, 0), [lossless_jpeg(f.u12, 12, 7, rows=2)], "lossless14"
    )
    f.fragments("jpeg_16", gray(16, 16, 15, 0), [lossless_jpeg(f.u12 * 16 + 5, 16)], "lossless")
    f.fragments(
        "jpeg_signed16",
        gray(16, 16, 15, 1),
        [lossless_jpeg((f.i12 * 15).view("<u2"), 16)],
        "lossless",
    )
    f.fragments(
        "jpeg_signed12",
        gray(16, 12, 11, 1),
        [lossless_jpeg(f.i12.view("<u2") & 0xFFF, 12)],
        "lossless",
    )
    f.fragments("jpeg_12in16", gray(16, 16, 15, 0), [lossless_jpeg(f.u12, 12)], "lossless")
    f.fragments("jpeg_16in12", gray(16, 12, 11, 0), [lossless_jpeg(f.u12, 16)], "lossless")
    f.fragments("jpeg_8", gray(8, 8, 7, 0), [lossless_jpeg(f.u8, 8, 6)], "lossless14")
    f.fragments("jpeg_8in16", gray(16, 16, 15, 0), [lossless_jpeg(f.u8, 8)], "lossless")
    f.fragments("jpeg_16in8", gray(8, 8, 7, 0), [lossless_jpeg(f.u12, 16)], "lossless")
    rgb = image(None, samples=3, colour="RGB", bits=(8, 8, 7, 0))
    f.fragments("jpeg_rgb", rgb, [lossless_jpeg(f.rgb, 8)], "lossless")
    f.fragments("jpeg_rgb_ids", rgb, [lossless_jpeg(f.rgb, 8, ids=b"RGB")], "lossless")
    f.fragments("jpeg_rgb_scans", rgb, [lossless_jpeg(f.rgb, 8, 5, scans=True)], "lossless14")
    ybr = image(None, samples=3, colour="YBR_FULL", bits=(8, 8, 7, 0))
    f.fragments("jpeg_ybr", ybr, [lossless_jpeg(f.rgb, 8)], "lossless")
    stack = [lossless_jpeg(s, 12) for s in f.stack]
    frames = image(None, frames=4, bits=(16, 12, 11, 0))
    f.fragments("jpeg_frames", frames, stack, "lossless")
    f.fragments("jpeg_split", gray(16, 12, 11, 0), [stack[0][:60], stack[0][60:]], "lossless")
    f.fragments(
        "jpeg_frames_split", frames, [p for s in stack for p in (s[:60], s[60:])], "lossless"
    )
    f.fragments("jpeg_missing", frames, stack[:3], "lossless")
    f.fragments("jpeg_cut", gray(16, 12, 11, 0), [stack[0][:90]], "lossless")
    f.fragments("jpeg_early_end", gray(16, 12, 11, 0), [stack[0][:90] + b"\xff\xd9"], "lossless")
    f.fragments(
        "jpeg_other_size", image(None, size=(9, 9), bits=(16, 12, 11, 0)), [stack[0]], "lossless"
    )
    f.fragments(
        "jpeg_no_size", image(None, size=(0, 0), bits=(16, 12, 11, 0)), [stack[0]], "lossless"
    )
    dark = image(None, colour="MONOCHROME1", bits=(16, 12, 11, 0))
    f.fragments("jpeg_dark", dark, [stack[0]], "lossless")
    f.fragments("jpeg_ct", image(None, storage=CT, bits=(16, 12, 11, 0), extra={
        0x00281052: ("DS", "-1024"), 0x00281053: ("DS", "1")}), [stack[0]], "lossless")  # fmt: skip
    # Smooth images for the lossy ones.
    y, x = np.mgrid[:21, :19]
    smooth = (120 + 90 * np.sin(x / 4) * np.cos(y / 5)).astype("u1")
    colours = np.stack([smooth, smooth[::-1], 255 - smooth], -1)
    size = {"size": (19, 21)}
    twelve = smooth.astype("<u2") * 15
    f.fragments(
        "jpeg_lossy12", image(None, bits=(16, 12, 11, 0), **size), [jpeg12(twelve)], "jpeg12"
    )
    f.fragments(
        "jpeg_lossy12in12", image(None, bits=(12, 12, 11, 0), **size), [jpeg12(twelve)], "jpeg12"
    )

    def pillow(a: np.ndarray, **kw) -> bytes:
        b = io.BytesIO()
        Image.fromarray(a).save(b, "JPEG", **kw)
        return b.getvalue()

    eight = {"bits": (8, 8, 7, 0), **size}
    f.fragments("jpeg_lossy", image(None, **eight), [pillow(smooth, quality=60)], "jpeg")
    f.fragments(
        "jpeg_lossy_in16",
        image(None, bits=(16, 16, 15, 0), **size),
        [pillow(smooth, quality=60)],
        "jpeg",
    )
    f.fragments(
        "jpeg_progressive", image(None, **eight), [pillow(smooth, progressive=True)], "jpeg"
    )
    for name, colour in (("rgb", "RGB"), ("ybr", "YBR_FULL"), ("ybr422", "YBR_FULL_422")):
        for sampling in (0, 1, 2):
            f.fragments(f"jpeg_lossy_{name}{sampling}", image(None, samples=3, colour=colour, **eight),
                        [pillow(colours, subsampling=sampling)], "jpeg")  # fmt: skip


def _wavelets(f: _Files) -> None:
    """JPEG 2000 in a fragment, in several, a frame each, in a ``.jp2`` file, of other bits than the file says."""
    from larmorx_validation.parity import ants_jpeg2000_files as pictures
    from larmorx_validation.parity import jpeg2000_encoder as e

    eight = {"bits": (8, 8, 7, 0)}
    g8, g16 = pictures.picture(SIZE[::-1]), pictures.picture(SIZE[::-1], "u2")
    colour = pictures.picture((*SIZE[::-1], 3))
    stream = lambda x, **kw: pictures.saved(x, "j2k", **{"num_resolutions": 2} | kw)  # noqa: E731
    f.fragments("j2k_8", image(None, **eight), [stream(g8)], "j2k")
    f.fragments("j2k_16", image(None), [stream(g16)], "j2k")
    f.fragments("j2k_lossy", image(None, **eight), [stream(g8, irreversible=True)], "j2klossy")
    f.fragments("j2k_lossy16", image(None), [stream(g16, irreversible=True)], "j2klossy")
    f.fragments("j2k_8in16", image(None), [stream(g8)], "j2k")
    f.fragments("j2k_16in8", image(None, **eight), [stream(g16)], "j2k")
    whole = stream(g16)
    f.fragments("j2k_split", image(None), [whole[:80], whole[80:]], "j2k")
    f.fragments("j2k_padded", image(None), [whole + bytes(5)], "j2k")
    f.fragments("j2k_cut", image(None), [whole[:-40]], "j2k")
    f.fragments("j2k_no_end", image(None), [whole[:-2] + b"\1\1"], "j2k")
    f.fragments("j2k_file", image(None), [pictures.saved(g16, num_resolutions=2)], "j2k")
    signed = e.encode([f.i12.astype("i4")], e.Options(bits=12, signed=True, levels=1))
    f.fragments("j2k_signed12", image(None, bits=(16, 12, 11, 1)), [signed], "j2k")
    f.fragments("j2k_signed12_as16", image(None, bits=(16, 16, 15, 1)), [signed], "j2k")
    f.fragments("j2k_unsigned12_as_signed", image(None, bits=(16, 12, 11, 1)),
                [e.encode([f.u12.astype("i4")], e.Options(bits=12, levels=1))], "j2k")  # fmt: skip
    frames = [stream((s * 16).astype("u2")) for s in f.stack]
    f.fragments("j2k_frames", image(None, frames=4), frames, "j2k")
    f.fragments("j2k_frames_few", image(None, frames=4), frames[:3], "j2k")
    three = {"samples": 3} | eight
    f.fragments("j2k_rgb", image(None, colour="YBR_RCT", **three), [stream(colour, mct=1)], "j2k")
    f.fragments("j2k_rgb_apart", image(None, colour="RGB", **three), [stream(colour, mct=0)], "j2k")
    lossy = stream(colour, mct=1, irreversible=True)
    f.fragments("j2k_rgb_lossy", image(None, colour="YBR_ICT", **three), [lossy], "j2klossy")
    f.fragments("j2k_other_size", image(None, size=(6, 5)), [whole], "j2k")
    parts = e.encode(
        [f.u12.astype("i4")], e.Options(bits=16, levels=1, parts=1, headers="PPT", starts=True)
    )
    f.fragments("j2k_parts", image(None), [parts], "j2k")
    f.fragments("j2k_main_heads", image(None),
                [e.encode([f.u12.astype("i4")], e.Options(bits=16, levels=1, headers="PPM", style=e.BYPASS))], "j2k")  # fmt: skip


def _newer(f: _Files) -> None:
    """JPEG-LS, without loss and nearly so, of colours in each of the three orders, in one fragment, in
    several, a frame each; and progressive JPEG of 12 bits."""
    from larmorx_validation.parity import ants_jpeg_files as j
    from larmorx_validation.parity.ants_tiff_files import picture

    big = (SIZE[0] * 3, SIZE[1] * 3)
    shape = big[::-1]
    smooth = picture(shape).astype("u1")
    noise = f.rng.integers(0, 256, shape).astype("u1")
    size = {"size": big}
    eight = {"bits": (8, 8, 7, 0)} | size
    whole = {"bits": (16, 12, 11, 0)} | size
    twelve = (smooth.astype("<u2") * 16 + noise % 16).astype("<u2")
    f.fragments("ls_8", image(None, **eight), [j.lossless(smooth[..., None], 8)], "jpegls")
    f.fragments("ls_noise", image(None, **eight), [j.lossless(noise[..., None], 8)], "jpegls")
    f.fragments(
        "ls_even", image(None, **eight), [j.lossless(smooth[..., None] // 100, 8)], "jpegls"
    )
    stream = j.lossless(twelve[..., None], 12)
    f.fragments("ls_12", image(None, **whole), [stream], "jpegls")
    f.fragments("ls_split", image(None, **whole), [stream[:60], stream[60:]], "jpegls")
    f.fragments("ls_cut", image(None, **whole), [stream[:-30]], "jpegls")
    f.fragments("ls_16", image(None, **size), [j.lossless(twelve[..., None] * 15, 16)], "jpegls")
    f.fragments(
        "ls_near", image(None, **eight), [j.lossless(smooth[..., None], 8, near=3)], "jpeglsnear"
    )
    signed = ((twelve.astype("i4") - 2048) & 0xFFF)[..., None]
    f.fragments(
        "ls_signed", image(None, bits=(16, 12, 11, 1), **size), [j.lossless(signed, 12)], "jpegls"
    )
    colours = np.stack([smooth, smooth[::-1], smooth[:, ::-1]], -1)
    three = {"samples": 3, "colour": "RGB"} | eight
    for way in (0, 1, 2):
        f.fragments(
            f"ls_rgb{way}", image(None, **three), [j.lossless(colours, 8, together=way)], "jpegls"
        )
        frames = [j.lossless(np.roll(colours, k, 0), 8, together=way) for k in range(2)]
        f.fragments(f"ls_rgb{way}_frames", image(None, frames=2, **three), frames, "jpegls")
    frames = [j.lossless(np.roll(twelve, k, 0)[..., None], 12) for k in range(3)]
    f.fragments("ls_frames", image(None, frames=3, **whole), frames, "jpegls")
    f.fragments("ls_other_size", image(None, size=(6, 5), bits=(16, 12, 11, 0)), [stream], "jpegls")
    for name, x, restart in (("", twelve, 0), ("_noise", noise * np.uint16(16), 0), ("_restarts", twelve, 2)):  # fmt: skip
        made = j.progressive12(x, restart=restart)
        f.fragments(f"jpeg12_progressive{name}", image(None, **whole), [made], "progressive")


def build(folder: Path) -> None:
    f = _Files(folder)
    for part in (_ways, _types, _colours, _places, _texts, _runs, _jpegs, _wavelets, _newer):
        part(f)
