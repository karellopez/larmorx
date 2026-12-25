# SPDX-License-Identifier: Apache-2.0
"""JPEG files with sampling factors, component names and markers no common encoder writes: a small baseline encoder
(ITU-T T.81: 8 x 8 cosine transform, the standard's own Huffman tables), and Pillow's files beside it."""

from __future__ import annotations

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


def adobe(transform: int) -> bytes:
    return b"\xff\xee" + struct.pack(">H5sHHHB", 14, b"Adobe", 100, 0, 0, transform)


JFIF = b"\xff\xe0" + struct.pack(">H5sHBHHBB", 16, b"JFIF\0", 0x102, 1, 72, 96, 0, 0)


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
    out["cut"] = out["rgb420"][: len(out["rgb420"]) * 2 // 3]
    out["cut-progressive"] = out["rgb-progressive"][: len(out["rgb-progressive"]) // 2]
    return {f"{k}.jpg": v for k, v in out.items()}


def write(folder: Path) -> list[Path]:
    """The files in a folder."""
    folder.mkdir(parents=True, exist_ok=True)
    paths = []
    for name, data in files().items():
        paths.append(folder / name)
        paths[-1].write_bytes(data)
    return paths
