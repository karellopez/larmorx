# SPDX-License-Identifier: Apache-2.0
"""TIFF files in the layouts, colours and codecs ITK's own writer never uses, written byte by byte (nothing but numpy, and
Pillow for CCITT and JPEG): what ITK hands to libtiff's RGBA interface, and the same pictures in strips beside them."""

from __future__ import annotations

import functools
import io
import struct
import zlib
from pathlib import Path

import numpy as np

TYPES = {"H": 3, "I": 4, "f": 11, "s": 2}


def picture(shape: tuple[int, int] = (21, 35), seed: int = 5) -> np.ndarray:
    """A smooth picture of 0 to 255 with some noise, as a float array."""
    rng = np.random.default_rng(seed)
    y, x = np.indices(shape)
    a = 120 + 60 * ((x % 14) / 7 - 1) * ((y % 10) / 5 - 1) + rng.integers(-40, 40, shape)
    return np.clip(a, 0, 255)


def pack(a: np.ndarray, bits: int, order: str) -> np.ndarray:
    """Rows of values as their bytes: values of fewer than 8 bits packed, the first highest."""
    if bits >= 8:
        kind = a.dtype.newbyteorder(order)
        return np.ascontiguousarray(a.astype(kind)).view("u1").reshape(len(a), -1)
    each = np.unpackbits(a.astype("u1")[..., None], axis=-1)[..., 8 - bits :]
    return np.packbits(each.reshape(len(a), -1), axis=-1)


def differences(rows: np.ndarray, samples: int) -> np.ndarray:
    """The horizontal predictor on whole samples, rows of (columns * samples)."""
    out = rows.copy()
    out[:, samples:] = rows[:, samples:] - rows[:, :-samples]
    return out


def tiff(pages: list[dict]) -> bytes:
    """A TIFF file. A page: ``data`` (rows, columns, samples), ``bits``, ``photometric``, and what
    is not the default: ``tile`` (rows, columns), ``strip`` (rows), ``planar`` 2, ``codec`` 1, 5, 8,
    ``predictor``, ``tags`` {tag: (type, values), or None for none}, ``order``, ``raw`` (the chunks as
    they are), ``big`` (BigTIFF)."""
    order = pages[0].get("order", "<")
    big = pages[0].get("big", False)
    word, short, room = ("Q", "Q", 8) if big else ("I", "H", 4)
    mark = b"II" if order == "<" else b"MM"
    head = (
        struct.pack(order + "2sHHH", mark, 43, 8, 0)
        if big
        else struct.pack(order + "2sH", mark, 42)
    )
    at = len(head)
    out = bytearray(head + bytes(room))
    for page in pages:
        a, bits = page["data"], page["bits"]
        height, width, samples = a.shape
        planes = [a] if page.get("planar", 1) == 1 else [a[..., k : k + 1] for k in range(samples)]
        rows, columns = page.get("tile") or (page.get("strip", height), width)
        chunks = page.get("raw")
        if chunks is None:
            chunks = []
            for p in planes:
                for top in range(0, height, rows):
                    for left in range(0, width, columns):
                        part = p[top : top + rows, left : left + columns]
                        if "tile" in page:
                            pad = (rows - part.shape[0], columns - part.shape[1])
                            part = np.pad(part, ((0, pad[0]), (0, pad[1]), (0, 0)), mode="edge")
                        flat = part.reshape(len(part), -1)
                        if page.get("predictor", 1) == 2:
                            flat = differences(flat, part.shape[2])
                        if page.get("predictor", 1) == 3:
                            # All highest bytes of a row first, then each byte less the one before.
                            be = np.ascontiguousarray(flat.astype(">f4")).view("u1")
                            be = be.reshape(len(flat), -1, 4).transpose(0, 2, 1)
                            data = differences(be.reshape(len(flat), -1), part.shape[2])
                        else:
                            data = pack(flat, bits, order)
                        data = data.tobytes()
                        if page.get("codec", 1) == 8:
                            data = zlib.compress(data, 6)
                        chunks.append(data)
        tags = {
            256: ("I", [width]),
            257: ("I", [height]),
            258: ("H", [bits] * samples),
            259: ("H", [page.get("codec", 1)]),
            277: ("H", [samples]),
            284: ("H", [page.get("planar", 1)]),
        }
        if page["photometric"] is not None:
            tags[262] = ("H", [page["photometric"]])
        if "predictor" in page:
            tags[317] = ("H", [page["predictor"]])
        offsets = []
        for c in chunks:
            offsets.append(len(out))
            out += c + bytes(len(c) % 2)
        if "tile" in page:
            tags |= {322: ("I", [columns]), 323: ("I", [rows])}
            tags |= {324: ("I", offsets), 325: ("I", [len(c) for c in chunks])}
        else:
            tags |= {278: ("I", [rows]), 273: ("I", offsets), 279: ("I", [len(c) for c in chunks])}
        tags = {k: v for k, v in (tags | page.get("tags", {})).items() if v is not None}
        entries = b""
        for tag, (kind, values) in sorted(tags.items()):
            data = values if kind == "s" else struct.pack(f"{order}{len(values)}{kind}", *values)
            if len(data) > room:
                where = len(out)
                out += data + bytes(len(data) % 2)
                data = struct.pack(order + word, where)
            entries += struct.pack(order + "HH" + word, tag, TYPES[kind], len(values))
            entries += data.ljust(room, b"\0")
        out[at : at + room] = struct.pack(order + word, len(out))
        out += struct.pack(order + short, len(tags)) + entries
        at = len(out)
        out += bytes(room)
    return bytes(out)


#: CCITT's codes of white and of black runs of 2 to 8 pixels.
RUNS = (
    dict(zip(range(2, 9), ["0111", "1000", "1011", "1100", "1110", "1111", "10011"], strict=True)),
    dict(zip(range(2, 9), ["11", "10", "011", "0011", "0010", "00011", "000101"], strict=True)),
)


def in_runs(rows: int, columns: int, align: int, seed: int = 3) -> bytes:
    """Rows of white and black runs in CCITT's codes, each row filled up to ``align`` bits."""
    rng = np.random.default_rng(seed)
    bits = ""
    for _ in range(rows):
        left, black, row = columns, 0, ""
        while left:
            n = int(rng.integers(2, 9))
            n = left if left <= 8 else min(n, left - 2)
            row, left, black = row + RUNS[black][n], left - n, 1 - black
        bits += row.ljust(-(-len(row) // align) * align, "0")
    return bytes(int(bits[i : i + 8], 2) for i in range(0, len(bits), 8))


def packed_across(a: np.ndarray) -> bytes:
    """PackBits of the whole picture, its runs going on from row to row."""
    out, v, i = b"", a.tobytes(), 0
    while i < len(v):
        n = 1
        while n < 128 and i + n < len(v) and v[i + n] == v[i]:
            n += 1
        if n > 1:
            out += bytes([257 - n, v[i]])
        else:
            while n < 128 and i + n < len(v) and v[i + n] != v[i + n - 1]:
                n += 1
            out += bytes([n - 1]) + v[i : i + n]
        i += n
    return out


def old_lzw(data: bytes) -> bytes:
    """LZW as before the format's fifth version, low bits first; every byte a code of its own."""
    codes = []
    for i in range(0, len(data), 200):
        codes += [256, *data[i : i + 200]]
    bits = "".join(f"{c:09b}"[::-1] for c in [*codes, 257])
    bits += "0" * (-len(bits) % 8)
    return bytes(int(bits[i : i + 8][::-1], 2) for i in range(0, len(bits), 8))


@functools.cache
def files() -> dict[str, bytes]:
    """Every file by its name."""
    g = picture()
    g8 = g.astype("u1")[..., None]
    g16 = (g * 257 + np.arange(35) * 3 % 200).clip(0, 65535).astype("u2")[..., None]
    f32 = (g / 7 - 9).astype("f4")[..., None]
    rgb = np.stack([g, picture(seed=6), picture(seed=7)], -1).astype("u1")
    rgb16 = rgb.astype("u2") * 251
    alpha = np.concatenate([rgb, picture(seed=8).astype("u1")[..., None]], -1)
    alpha16 = alpha.astype("u2") * 257
    la = alpha[..., [0, 3]]
    levels = {b: (g8 >> (8 - b)) for b in (1, 2, 4)}
    colours = {
        b: ("H", list(np.random.default_rng(b).integers(0, 65536, 3 << b))) for b in (1, 2, 4, 8)
    }
    old = ("H", list(np.random.default_rng(9).integers(0, 256, 3 << 8)))
    tile = {"tile": (16, 16)}
    extra = {k: {"tags": {338: ("H", [k])}} for k in (0, 1, 2)}
    out: dict[str, list[dict]] = {}

    def add(name: str, data: np.ndarray, bits: int, photometric: int | None, **kw) -> None:
        out[name] = [{"data": data, "bits": bits, "photometric": photometric} | kw]

    for name, kw in (
        ("tiles", tile),
        ("tiles-zip", tile | {"codec": 8}),
        ("tiles-pred", tile | {"codec": 8, "predictor": 2}),
        ("tiles-be", tile | {"order": ">"}),
        ("tiles-wide", {"tile": (32, 48)}),
    ):
        add(f"g8-{name}", g8, 8, 1, **kw)
        add(f"g16-{name}", g16, 16, 1, **kw)
        add(f"rgb-{name}", rgb, 8, 2, **kw)
        add(f"rgb16-{name}", rgb16, 16, 2, **kw)
    add("g8-white-tiles", g8, 8, 0, **tile)
    add("g16-white-tiles", g16, 16, 0, **tile)
    add("f32-tiles", f32, 32, 1, **(tile | {"tags": {339: ("H", [3])}}))
    add("u32-tiles", g16.astype("u4") * 7, 32, 1, **tile)
    for name, kw in (("zip", {"codec": 8}), ("tiles", tile | {"codec": 8})):
        add(f"f32-pred3-{name}", f32, 32, 1, **(kw | {"predictor": 3, "tags": {339: ("H", [3])}}))
    add("pal8-tiles", g8, 8, 3, **(tile | {"tags": {320: colours[8]}}))
    add("pal8-old", g8, 8, 3, **(tile | {"tags": {320: old}}))
    add("pal8-extra-tiles", la, 8, 3, **(tile | {"tags": {320: colours[8], 338: ("H", [0])}}))
    for b, a in levels.items():
        for white in (0, 1):
            add(f"g{b}-{white}", a, b, white, strip=5)
        add(f"g{b}-tiles", a, b, 1, **tile)
        add(f"pal{b}", a, b, 3, tags={320: colours[b]})
        add(f"pal{b}-tiles", a, b, 3, **(tile | {"tags": {320: colours[b]}}))
        add(f"rgb{b}", rgb >> (8 - b), b, 2)
    for name, a, bits in (("rgb", rgb, 8), ("rgb16", rgb16, 16)):
        add(f"{name}-planes", a, bits, 2, planar=2, strip=8)
        add(f"{name}-planes-tiles", a, bits, 2, **(tile | {"planar": 2, "codec": 8}))
    for k, kw in extra.items():
        add(f"rgba{k}-tiles", alpha, 8, 2, **(tile | kw))
        add(f"rgba{k}-planes", alpha, 8, 2, **({"planar": 2} | kw))
        add(f"rgba16-{k}-tiles", alpha16, 16, 2, **(tile | kw))
        add(f"rgba16-{k}-planes", alpha16, 16, 2, **({"planar": 2} | kw))
        add(f"la{k}-tiles", la, 8, 1, **(tile | kw))
        add(f"la{k}-planes", la, 8, 1, **({"planar": 2} | kw))
    add("rgba-tiles", alpha, 8, 2, **tile)
    for name, kw in (("strips", {"strip": 6}), ("tiles", tile), ("planes", {"planar": 2})):
        add(f"cmyk-{name}", alpha, 8, 5, **kw)
        add(f"ycc11-{name}", rgb, 8, 6, **(kw | {"tags": {530: ("H", [1, 1])}}))
    add("cmyk16", alpha16, 16, 5)
    add("ink", alpha, 8, 5, tags={332: ("H", [2])})
    add("lab-strips", rgb, 8, 8, strip=4)
    add("lab-white", rgb, 8, 8, **(tile | {"tags": {318: ("f", [0.3127, 0.329])}}))
    add("mask", levels[1], 1, 4)
    add("icclab", rgb, 8, 9)
    add("no-colour", g8, 8, None)
    add("no-colour-rgb", rgb, 8, None)
    add("no-colour-2", la, 8, None)
    for k in range(2, 9):
        add(f"g8-turned{k}", g8, 8, 1, tags={274: ("H", [k])})
        add(f"rgb-tiles-turned{k}", rgb, 8, 2, **(tile | {"tags": {274: ("H", [k])}}))
    rng = np.random.default_rng(12)
    for h, v in ((4, 4), (4, 2), (4, 1), (2, 2), (2, 1), (1, 2)):
        for shape in ((20, 32), (21, 35), (20, 34)):
            for name, area in (("strips", (shape[0], shape[1])), ("tiles", (16, 16))):
                rows, columns = area
                n = -(-columns // h) * (h * v + 2) * -(-rows // v)
                count = -(-shape[0] // rows) * -(-shape[1] // columns)
                kw = {"tile": area} if name == "tiles" else {}
                raw = [rng.integers(0, 256, n).astype("u1").tobytes() for _ in range(count)]
                add(f"ycc{h}{v}-{shape[0]}x{shape[1]}-{name}", np.zeros((*shape, 3), "u1"), 8, 6, raw=raw, tags={530: ("H", [h, v])}, **kw)  # fmt: skip
    out["pages-tiles"] = [
        {"data": np.roll(a, k, 0), "bits": 16, "photometric": 1} | tile
        for k, a in enumerate((g16, g16 // 3, g16 // 5))
    ]
    out["pages-bits"] = [
        {"data": np.roll(levels[1], k, 1), "bits": 1, "photometric": 1} for k in range(3)
    ]
    steps = (g8 // 24 * 24).astype("u1")
    add("g8-packed-across", steps, 8, 1, codec=32773, raw=[packed_across(steps)])
    add("old-lzw", g8, 8, 1, codec=5, raw=[old_lzw(g8.tobytes())])
    add("old-lzw-tiles", g8, 8, 1, codec=5, tile=(32, 48), raw=[old_lzw(np.pad(g8, ((0, 11), (0, 13), (0, 0))).tobytes())])  # fmt: skip
    runs = {"data": np.zeros((21, 48, 1), "u1"), "bits": 1, "photometric": 0}
    out["words"] = [runs | {"codec": 32771, "raw": [in_runs(21, 48, 16)]}]
    out["words-be"] = [runs | {"codec": 32771, "raw": [in_runs(21, 48, 16, 4)], "order": ">"}]
    out["bytes"] = [runs | {"codec": 2, "raw": [in_runs(21, 48, 8)]}]
    out["bytes-big"] = [runs | {"codec": 2, "raw": [in_runs(21, 48, 8)], "big": True}]
    torn = in_runs(32, 48, 8)
    out["bytes-torn-tile"] = [
        runs | {"codec": 2, "tile": (32, 48), "raw": [torn[: len(torn) // 3]]}
    ]
    add("no-counts", g16, 16, 1, tags={279: None})
    add("no-counts-zip", g16, 16, 1, codec=8, tags={279: None})
    add("no-lengths", g8, 8, 1, codec=8, tags={279: ("I", [0])})
    add("pal8-no-map", g8, 8, 3)
    add("pal8-no-map-3", rgb, 8, 3)
    add("g8-turned9", g8, 8, 1, tags={274: ("H", [9])})
    add("g16-big-tiles", g16, 16, 1, **(tile | {"big": True}))
    done = {f"{k}.tif": tiff(v) for k, v in out.items()}
    from PIL import Image

    bilevel = Image.fromarray(np.where(g > 120, 255, 0).astype("u1")).convert("1")
    for codec in ("group3", "group4", "tiff_ccitt", "tiff_lzw", "packbits"):
        for white in (0, 1):
            buffer = io.BytesIO()
            bilevel.save(buffer, "TIFF", compression=codec, tiffinfo={262: white})
            done[f"{codec}-{white}.tif"] = buffer.getvalue()
    buffer = io.BytesIO()
    bilevel.save(buffer, "TIFF", compression="group4")
    with Image.open(io.BytesIO(buffer.getvalue())) as made:
        (start,), (length,) = made.tag_v2[273], made.tag_v2[279]
        kind = made.tag_v2[262]
    codes = buffer.getvalue()[start : start + length]
    page = {"data": levels[1], "bits": 1, "photometric": kind, "codec": 4}
    done["group4-unended.tif"] = tiff([page | {"raw": [codes[: length * 2 // 3]]}])
    jpeg = {"compression": "jpeg"}
    for name, a, kw in (
        ("jpeg-gray", g8[..., 0], {}),
        ("jpeg-colours", rgb, {}),
        ("jpeg-colours-poor", rgb, {"quality": 25}),
    ):
        buffer = io.BytesIO()
        Image.fromarray(a).save(buffer, "TIFF", **(jpeg | kw))
        done[f"{name}.tif"] = buffer.getvalue()

    def whole(a: np.ndarray, kind: str, **kw) -> bytes:
        buffer = io.BytesIO()
        Image.fromarray(a, kind).save(buffer, "JPEG", **kw)
        return buffer.getvalue()

    wide = np.pad(rgb, ((0, 27), (0, 13), (0, 0)), mode="edge")
    tiles = [wide[t : t + 16, c : c + 16] for t in (0, 16) for c in (0, 16, 32)]
    kw = {"codec": 7}
    ycc = {530: ("H", [2, 2])}
    for name, page in {
        "jpeg-tiles": tile | {"data": rgb, "photometric": 6, "raw": [whole(t, "RGB") for t in tiles], "tags": ycc},
        "jpeg-tiles-444": tile | {"data": rgb, "photometric": 6, "raw": [whole(t, "RGB", subsampling=0) for t in tiles], "tags": {530: ("H", [1, 1])}},
        "jpeg-rgb": {"data": rgb, "photometric": 2, "raw": [whole(rgb, "RGB", subsampling=0)]},
        "jpeg-gray-tiles": tile | {"data": g8, "photometric": 1, "raw": [whole(t[..., 0], "L") for t in tiles]},
        "jpeg-planes": {"data": rgb, "photometric": 2, "planar": 2, "raw": [whole(rgb[..., k], "L") for k in range(3)]},
        "jpeg-planes-ycc": {"data": rgb, "photometric": 6, "planar": 2, "raw": [whole(rgb[..., k], "L") for k in range(3)], "tags": {530: ("H", [1, 1])}},
    }.items():  # fmt: skip
        done[f"{name}.tif"] = tiff([{"bits": 8} | kw | page])
    return done


#: The files ITK refuses, or its library dies of.
REFUSED = [
    "rgb1",
    "rgb2",
    "rgb4",
    "cmyk16",
    "ink",
    "mask",
    "icclab",
    "no-colour-2",
    "f32-tiles",
    "u32-tiles",
    "f32-pred3-tiles",
    "ycc42-20x34-tiles",
    "ycc41-21x35-tiles",
    "ycc41-20x34-tiles",
]
#: Those of whose pixels some come from the memory behind a tile, and the defect.
MEMORY = {
    "ycc21-21x35-tiles": "ITK-172: the pixels past the last tile's end",
    "ycc42-20x34-strips": "ITK-172: the last pixels, which libtiff never writes",
}
#: The gray ones that ITK reads as colours, and which picture they are.
GRAY = {
    "g16-big-tiles": "g16",
    "g8-packed-across": "steps",
    **{f"g8-{k}": "g8" for k in ("tiles", "tiles-zip", "tiles-pred", "tiles-be", "tiles-wide")},
    **{f"g16-{k}": "g16" for k in ("tiles", "tiles-zip", "tiles-pred", "tiles-be", "tiles-wide")},
    **{k: "f32" for k in ("f32-tiles", "f32-pred3-tiles")},
    "u32-tiles": "u32",
    "g8-turned2": "g8 across",
    "g8-turned3": "g8 across down",
}


def expected(name: str) -> np.ndarray:
    """The values of one of :data:`GRAY`, first axis along the rows."""
    kind, *turned = GRAY[name].split()
    g = picture()
    a = {
        "g8": lambda: g.astype("u1"),
        "steps": lambda: g.astype("u1") // 24 * 24,
        "g16": lambda: (g * 257 + np.arange(35) * 3 % 200).clip(0, 65535).astype("u2"),
        "u32": lambda: (g * 257 + np.arange(35) * 3 % 200).clip(0, 65535).astype("u2").astype("u4") * 7,
        "f32": lambda: (g / 7 - 9).astype("f4"),
    }[kind]()  # fmt: skip
    a = a[:, ::-1] if "across" in turned else a
    return (a[::-1] if "down" in turned else a).T


def names() -> list[str]:
    """Every file's name without its ending."""
    return [n.removesuffix(".tif") for n in files()]


def write(folder: Path, prefix: str = "") -> list[Path]:
    """The files in a folder."""
    folder.mkdir(parents=True, exist_ok=True)
    paths = []
    for name, data in files().items():
        paths.append(folder / f"{prefix}{name}")
        paths[-1].write_bytes(data)
    return paths
