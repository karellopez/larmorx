# SPDX-License-Identifier: Apache-2.0
"""Make DICOM files with voxels in every form dcm2niix decodes, and what their voxels are.

    python -P made_voxels.py <folder> [--count N] [--seed S] [--damaged]

Random small images: 1, 8, 12, 16 and 32 bits, floats of 32 and 64, colours (triplets, planes, luminance and
chrominance, two pixels sharing one), little and big endian; as they are, in DICOM's and in Philips'
run lengths, in lossless JPEG (every predictor, 2 to 16 bits, Huffman codes of up to 16 bits, point
transforms, tables in any order) and in lossy JPEG (Pillow's encoder: every sampling, restart
marks); single files, mosaics of Siemens and United Imaging, multi-frame files whose frames come in any
order with their own scales; oblique directions, missing or senseless ones, comments. ``--damaged`` changes, cuts
and repeats bytes of the voxels and of what describes them.

``<folder>/truth.txt`` tells, for each file whose voxels are known exactly, the hash of every slice of the
image that should come out (the harness's hash; ``check_corrected.py`` compares). The same seed gives the
same files.
"""

from __future__ import annotations

import argparse
import io
import math
import random
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.append(str(Path(__file__).parent))
from made_up import Writer

UNCOMPRESSED = {"<e": "1.2.840.10008.1.2.1", "<i": "1.2.840.10008.1.2", ">e": "1.2.840.10008.1.2.2"}
LOSSLESS = ["1.2.840.10008.1.2.4.57", "1.2.840.10008.1.2.4.70"]
LOSSY = "1.2.840.10008.1.2.4.50"
RLE = "1.2.840.10008.1.2.5"
PMSCT = "1.3.46.670589.33.1.4.1"


def mixed(data: bytes) -> int:
    """The harness's hash."""
    mask = (1 << 64) - 1
    h = 0xCBF29CE484222325 ^ len(data)
    for i in range(0, len(data), 8):
        h = ((h ^ int.from_bytes(data[i : i + 8], "little")) * 0x9E3779B97F4A7C15) & mask
        h ^= h >> 29
    return h


class BitWriter:
    def __init__(self) -> None:
        self.value, self.count, self.out = 0, 0, bytearray()

    def put(self, value: int, n: int) -> None:
        self.value = self.value << n | value
        self.count += n
        while self.count >= 8:
            self.count -= 8
            byte = self.value >> self.count & 255
            self.out.append(byte)
            if byte == 255:
                self.out.append(0)
        self.value &= (1 << self.count) - 1

    def end(self) -> bytes:
        if self.count:
            self.put((1 << (8 - self.count)) - 1, 8 - self.count)
        return bytes(self.out)


def huffman(r: random.Random, needed: list[int]) -> tuple[bytes, dict[int, tuple[int, int]]]:
    """A random prefix code for the values: the segment's bytes (counts, values), and the codes."""
    values = sorted(set(needed) | set(r.sample(range(17), r.randint(1, 6))))
    r.shuffle(values)
    # Lengths that fit: split the shortest leaf of a random tree until there is one for each.
    leaves = [1, 1]
    while len(leaves) < len(values) + 1:  # one code stays free: all ones is not allowed
        i = r.randrange(len(leaves)) if r.random() < 0.5 else leaves.index(max(leaves))
        if leaves[i] >= 16:
            i = leaves.index(min(leaves))
        leaves[i] += 1
        leaves.append(leaves[i])
    lengths = sorted(leaves)[: len(values)]
    codes, code, length = {}, 0, lengths[0]
    for value, n in zip(values, lengths, strict=True):
        code <<= n - length
        length = n
        codes[value] = (code, n)
        code += 1
    counts = bytes(lengths.count(n) for n in range(1, 17))
    return counts + bytes(values), codes


def lossless(r: random.Random, planes: list[np.ndarray], precision: int) -> bytes:
    """A lossless JPEG image."""
    predictor = r.choice([1, 1, 1, 2, 3, 4, 5, 6, 7])
    low = 0
    if r.random() < 0.05 and precision > 3 and all(((p & 1) == 0).all() for p in planes):
        low = 1
    n = len(planes)
    differences = []
    for p in planes:
        v = (p.astype(np.int64)) >> low
        d = np.empty_like(v)
        a = np.zeros_like(v)
        a[:, 1:] = v[:, :-1]
        b = np.zeros_like(v)
        b[1:] = v[:-1]
        c = np.zeros_like(v)
        c[1:, 1:] = v[:-1, :-1]
        e = {
            1: a,
            2: b,
            3: c,
            4: a + b - c,
            5: a + ((b - c) >> 1),
            6: b + ((a - c) >> 1),
            7: (a + b) >> 1,
        }[predictor].copy()
        e[0, 1:] = a[0, 1:]
        e[1:, 0] = b[1:, 0]
        e[0, 0] = 1 << (precision - low - 1)
        d = (v - e) & 0xFFFF
        differences.append(np.where(d > 32768, d - 65536, d))
    sizes = [np.array([int(abs(int(x))).bit_length() for x in d.ravel()]) for d in differences]
    shared = n == 1 or r.random() < 0.4
    sets = [sizes] if shared else [[s] for s in sizes]
    tables = [huffman(r, [int(x) for s in part for x in np.unique(s)]) for part in sets]
    use = [0] * n if shared else list(range(n))
    order = list(range(len(tables)))
    if len(tables) > 1 and r.random() < 0.2:
        r.shuffle(order)
    spare = r.random() < 0.05 and n == 1  # an unused table first
    segments = []
    if spare:
        segments.append(bytes([1]) + huffman(r, [0, 3])[0])
    segments += [bytes([i]) + tables[i][0] for i in order]
    segment = lambda mark, body: struct.pack(">BBH", 255, mark, len(body) + 2) + body  # noqa: E731
    dht = b"".join(segment(0xC4, s) for s in segments)
    if r.random() < 0.5:
        dht = segment(0xC4, b"".join(segments))
    h, w = planes[0].shape
    frame = struct.pack(">BHHB", precision, h, w, n)
    frame += b"".join(bytes([i + 1, 0x11, 0]) for i in range(n))
    sof = segment(0xC3, frame)
    head = [dht, sof] if r.random() < 0.5 else [sof, dht]
    if r.random() < 0.3:
        head.insert(0, segment(0xE0, b"JFIF\0\1\1\0\0\1\0\1\0\0"))
    if r.random() < 0.1:
        head.insert(0, segment(0xFE, b"a comment"))
    scan = bytes([n]) + b"".join(bytes([i + 1, use[i] << 4]) for i in range(n))
    scan += bytes([predictor, 0, low])
    bits = BitWriter()
    for i in range(h * w):
        for f in range(n):
            d, s = int(differences[f].flat[i]), int(sizes[f][i])
            code, length = tables[use[f]][1][s]
            bits.put(code, length)
            if 0 < s < 16:
                bits.put(d if d > 0 else d + (1 << s) - 1, s)
    return b"\xff\xd8" + b"".join(head) + segment(0xDA, scan) + bits.end() + b"\xff\xd9"


def packed(data: bytes) -> bytes:
    """PackBits."""
    out, i = bytearray(), 0
    while i < len(data):
        run = 1
        while i + run < len(data) and run < 128 and data[i + run] == data[i]:
            run += 1
        if run > 2:
            out += bytes([257 - run, data[i]])
            i += run
            continue
        j = i
        while j < len(data) and j - i < 128 and data[j : j + 3] != data[j : j + 1] * 3:
            j += 1
        out += bytes([j - i - 1]) + data[i:j]
        i = j
    return bytes(out) + b"\x80" * (len(out) % 2)


def run_lengths(frame: np.ndarray) -> bytes:
    """DICOM's run lengths of a frame (rows, columns, samples)."""
    segments = []
    for sample in range(frame.shape[2]):
        raw = np.ascontiguousarray(frame[:, :, sample]).tobytes()
        size = frame.dtype.itemsize
        segments += [packed(raw[k::size]) for k in reversed(range(size))]
    head, at = [len(segments)], 64
    for s in segments:
        head.append(at)
        at += len(s)
    return struct.pack("<16I", *(head + [0] * 16)[:16]) + b"".join(segments)


def philips(values: np.ndarray) -> bytes:
    """Philips' and Elscint's run lengths of 16-bit values."""
    out, before = bytearray(), 0
    for v in values.astype(np.int64).ravel():
        d = int(v) - before
        if -128 <= d < 128 and d & 255 != 0x5A:
            out.append(d & 255)
        else:
            out += bytes([0x5A]) + struct.pack("<H", int(v) & 0xFFFF)
        before = int(v)
    packed_out, i = bytearray(), 0
    while i < len(out):
        run = 1
        while i + run < len(out) and run < 256 and out[i + run] == out[i]:
            run += 1
        if run > 3 or out[i] == 0xA5:
            packed_out += bytes([0xA5, run - 1, out[i]])
            i += run
        else:
            packed_out.append(out[i])
            i += 1
    return bytes(packed_out)


def picture(
    r: random.Random, g: np.random.Generator, shape: tuple, low: int, high: int
) -> np.ndarray:
    """A smooth picture with noise, or noise only, or nearly nothing."""
    kind = r.random()
    if kind < 0.15:
        return g.integers(low, high + 1, shape)
    y, x = np.mgrid[0 : shape[0], 0 : shape[1]]
    wave = 0.5 + 0.5 * np.sin(x[..., None] / r.uniform(2, 9) + y[..., None] / r.uniform(2, 9))
    values = low + (high - low) * wave * r.uniform(0.05, 1)
    values = values + g.normal(0, r.choice([0, 1, (high - low) / 50]), shape)
    if kind > 0.9:
        values[values < np.quantile(values, 0.8)] = low
    return np.clip(np.rint(values), low, high).astype(np.int64)


def directions(r: random.Random) -> tuple[list[float], list[float]]:
    """Two directions and their normal."""
    kind = r.random()
    if kind < 0.35:
        rows, cols = r.sample([(1, 0, 0), (0, 1, 0), (0, 0, 1)], 2)
        rows, cols = (
            [s * v for v in d] for s, d in zip(r.choices([1, -1], k=2), (rows, cols), strict=True)
        )
    else:
        q = np.linalg.qr(np.array([[r.gauss(0, 1) for _ in range(3)] for _ in range(3)]))[0]
        if kind < 0.7:  # nearly along the axes
            tilt = np.eye(3) + 0.1 * np.array([[r.gauss(0, 1) for _ in range(3)] for _ in range(3)])
            q = np.linalg.qr(tilt)[0][:, r.sample(range(3), 3)]
        rows, cols = list(q[:, 0]), list(q[:, 1])
    return [float(v) for v in rows], [float(v) for v in cols]


def number(v: float) -> str:
    return f"{v:.10g}"[:16]


def planes_of(frame: np.ndarray, dtype: str) -> bytes:
    """A frame (rows, columns, samples) as the image holds it."""
    return np.moveaxis(frame, 2, 0).astype(dtype).tobytes()


def made(i: int, seed: int) -> tuple[bytes, list[int] | None]:
    r = random.Random(f"{seed}-{i}")
    g = np.random.default_rng([seed, i])
    form = r.choice(["plain"] * 5 + ["rle"] * 3 + ["lossless"] * 5 + ["lossy"] * 3 + ["philips"])
    kinds = {
        "plain": ["1", "8", "12", "u16", "i16", "s12", "i32", "f32", "f64", "rgb", "rgb", "422"],
        "rle": ["8", "u16", "i16", "s12", "i32", "rgb"],
        "lossless": ["8", "u16", "i16", "s12", "s12", "low", "rgb"],
        "lossy": ["8", "rgb", "rgb"],
        "philips": ["s12", "i16"],
    }
    kind = r.choice(kinds[form])
    exact = form != "lossy"
    order, implicit = "<", False
    if form == "plain":
        syntax = r.choice(["<e", "<e", "<e", "<i", ">e"])
        order, implicit = syntax[0], syntax[1] == "i"
        uid = UNCOMPRESSED[syntax]
    else:
        uid = {"rle": RLE, "lossy": LOSSY, "philips": PMSCT}.get(form) or r.choice(LOSSLESS)
    w = Writer(order, not implicit, r)
    maker = r.choice(
        ["SIEMENS", "GE MEDICAL SYSTEMS", "Philips Medical Systems", "UIH", "Canon", "X"]
    )
    most = 40 if form == "plain" else 24
    rows, cols = r.randint(2, most), r.randint(2, most)
    frames, tiles = 1, 0
    if kind != "422" and form != "philips" and r.random() < 0.3:
        frames = r.randint(2, 9)
    elif maker in ("SIEMENS", "UIH") and kind in ("s12", "u16", "i16") and r.random() < 0.6:
        tiles = r.randint(2, 11)
        across = math.ceil(math.sqrt(tiles))
        down = across if maker == "SIEMENS" else math.ceil(tiles / across)
        rows, cols = down * r.randint(2, 8), across * r.randint(2, 8)
    if kind == "422":
        cols += cols % 2
    samples = 3 if kind in ("rgb", "422") else 1
    bits = {
        "1": 1,
        "8": 8,
        "low": 8,
        "12": 12,
        "i32": 32,
        "f32": 32,
        "f64": 64,
        "rgb": 8,
        "422": 8,
    }.get(kind, 16)
    stored = {"s12": 12, "low": r.randint(2, 8)}.get(kind, bits)
    signed = kind in ("i16", "i32")
    low, high = {
        "1": (0, 1),
        "12": (0, 4095),
        "s12": (0, 4095),
        "i16": (-32768, 32767),
        "i32": (-100000, 100000),
    }.get(kind, (0, (1 << min(stored, 16)) - 1))
    dtype = {
        "f32": "f4",
        "f64": "f8",
        "i32": "i4",
        "u16": "u2",
        "i16": "i2",
        "s12": "u2",
        "12": "u2",
    }.get(kind, "u1")
    data = [picture(r, g, (rows, cols, samples), low, high) for _ in range(frames)]
    if kind in ("f32", "f64"):
        data = [d * 0.37 - 5.5 for d in data]
    if r.random() < 0.1 and kind in ("8", "low", "s12"):
        data = [d & ~1 for d in data]
    truth = [planes_of(d, "<" + dtype) for d in data]
    planar = r.random() < 0.4 if samples == 3 else False
    photometric = "MONOCHROME2"
    if samples == 3:
        photometric = r.choice(["RGB", "RGB", "YBR_FULL"]) if form != "lossy" else "YBR_FULL_422"
        if kind == "422":
            photometric, planar = "YBR_FULL_422", False
        if photometric.startswith("YBR") and form != "lossy":
            exact = False
    pieces = []
    for d in data:
        if form == "plain":
            if kind == "1":
                pieces.append(d.astype(np.uint8).ravel())
            elif kind == "12":
                pieces.append(d.astype(np.uint16).ravel())
            elif kind == "422":
                p = d.astype(np.uint8)
                pairs = np.stack([p[:, ::2, 0], p[:, 1::2, 0], p[:, ::2, 1], p[:, ::2, 2]], -1)
                pieces.append(pairs.tobytes())
            else:
                pieces.append(
                    (np.moveaxis(d, 2, 0) if planar else d).astype(order + dtype).tobytes()
                )
        elif form == "rle":
            pieces.append(run_lengths(d.astype("<" + dtype)))
        elif form == "philips":
            pieces.append(philips(d))
        elif form == "lossless":
            unsigned = d & 0xFFFF
            precision = 16 if kind in ("u16", "i16") else 12 if kind == "s12" else 8
            if kind == "low":
                precision = stored
            piece = lossless(r, [unsigned[:, :, s] for s in range(samples)], precision)
            pieces.append(piece)
        else:
            keep = io.BytesIO()
            image = Image.fromarray(
                d.astype(np.uint8) if samples == 3 else d[:, :, 0].astype(np.uint8)
            )
            options = {"quality": r.choice([30, 75, 95]), "optimize": r.random() < 0.5}
            if samples == 3:
                options["subsampling"] = r.choice([0, 1, 2])
            if r.random() < 0.3:
                options["restart_marker_blocks"] = r.randint(1, 5)
            if samples == 3 and r.random() < 0.15:
                options |= {"keep_rgb": True, "subsampling": 0}
            image.save(keep, "JPEG", **options)
            pieces.append(keep.getvalue())
    if kind == "1":
        voxels = np.packbits(np.concatenate(pieces), bitorder="little").tobytes()
    elif kind == "12":
        v = np.concatenate([*pieces, [0]]).astype(np.uint32)
        v = v[: len(v) // 2 * 2].reshape(-1, 2)
        three = np.stack([v[:, 0], v[:, 0] >> 8 | (v[:, 1] & 15) << 4, v[:, 1] >> 4], -1) & 255
        voxels = three.astype(np.uint8).tobytes()
    else:
        voxels = b"".join(pieces) if form == "plain" else b""
    if order == ">" and bits < 16:  # bytes in big-endian words
        voxels += b"\0" * (len(voxels) % 2)
        if r.random() < 0.7:
            voxels = np.frombuffer(voxels, np.uint8).reshape(-1, 2)[:, ::-1].tobytes()
            word = b"OW"
        else:
            word = b"OB"
    else:
        word = b"OW"
    across_dir, down_dir = directions(r)
    text = lambda v: "\\".join(number(x) for x in v).encode()  # noqa: E731
    normal = np.cross(across_dir, down_dir)
    position = [r.uniform(-200, 200) for _ in range(3)]
    spacing = [r.choice([1, 2.5, 0.9375, r.uniform(0.1, 9)]) for _ in range(3)]
    slope, inter = r.choice([(1, 0), (1, -1024), (r.uniform(0.01, 5), r.uniform(-9, 9))])
    kind_of_image = r.choice([b"ORIGINAL\\PRIMARY\\M\\ND", b"DERIVED\\SECONDARY"])
    if tiles:
        kind_of_image += b"\\MOSAIC"
    e = w.element
    elements = [
        (0x00080008, e(0x0008, 0x0008, b"CS", kind_of_image)),
        (
            0x00080032,
            e(
                0x0008,
                0x0032,
                b"TM",
                f"{r.randrange(24):02d}{r.randrange(60):02d}30.{r.randrange(999)}".encode(),
            ),
        ),
        (0x00080060, e(0x0008, 0x0060, b"CS", r.choice([b"MR", b"CT", b"OT"]))),
        (0x00080070, e(0x0008, 0x0070, b"LO", maker.encode())),
        (0x00180050, e(0x0018, 0x0050, b"DS", number(spacing[2]).encode())),
        (0x00180080, e(0x0018, 0x0080, b"DS", r.choice([b"2000", b"8.6", b"720"]))),
        (0x00180081, e(0x0018, 0x0081, b"DS", r.choice([b"30", b"2.98", b"101.5"]))),
        (0x00200011, e(0x0020, 0x0011, b"IS", str(r.randint(1, 99)).encode())),
        (0x00200013, e(0x0020, 0x0013, b"IS", b"1")),
        (0x00280002, e(0x0028, 0x0002, b"US", w.number(b"US", samples))),
        (0x00280004, e(0x0028, 0x0004, b"CS", photometric.encode())),
        (0x00280010, e(0x0028, 0x0010, b"US", w.number(b"US", rows))),
        (0x00280011, e(0x0028, 0x0011, b"US", w.number(b"US", cols))),
        (0x00280030, e(0x0028, 0x0030, b"DS", text(spacing[1::-1]))),
        (0x00280100, e(0x0028, 0x0100, b"US", w.number(b"US", bits))),
        (0x00280101, e(0x0028, 0x0101, b"US", w.number(b"US", stored))),
        (0x00280102, e(0x0028, 0x0102, b"US", w.number(b"US", 0 if bits == 1 else stored - 1))),
        (0x00280103, e(0x0028, 0x0103, b"US", w.number(b"US", int(signed)))),
        (0x00281052, e(0x0028, 0x1052, b"DS", number(inter).encode())),
        (0x00281053, e(0x0028, 0x1053, b"DS", number(slope).encode())),
    ]
    if r.random() < 0.93:
        elements.append((0x00200032, e(0x0020, 0x0032, b"DS", text(position))))
    if r.random() < 0.93:
        elements.append((0x00200037, e(0x0020, 0x0037, b"DS", text([*across_dir, *down_dir]))))
    if samples == 3:
        elements.append((0x00280006, e(0x0028, 0x0006, b"US", w.number(b"US", int(planar)))))
    if r.random() < 0.2:
        comment = r.choice([b"a comment", b"a comment of more than twenty-three characters", b"\t"])
        elements.append((0x00204000, e(0x0020, 0x4000, b"LT", comment)))
    if r.random() < 0.3:
        elements.append((0x00181312, e(0x0018, 0x1312, b"CS", r.choice([b"ROW", b"COL"]))))
    if tiles and maker == "SIEMENS":
        turn = r.choice([1, -1])
        elements.append((0x00190010, e(0x0019, 0x0010, b"LO", b"SIEMENS MR HEADER")))
        elements.append((0x0019100A, e(0x0019, 0x100A, b"US", w.number(b"US", tiles))))
        norm = [float(turn * v) for v in normal]
        elements.append((0x00291010, e(0x0029, 0x1010, b"OB", csa_of(norm, tiles))))
        elements.append((0x00290010, e(0x0029, 0x0010, b"LO", b"SIEMENS CSA HEADER")))
    if tiles and maker == "UIH":
        elements.append((0x00650010, e(0x0065, 0x0010, b"LO", b"Image Private Header")))
        elements.append((0x00651050, e(0x0065, 0x1050, b"DS", str(tiles).encode())))
    if maker.startswith("Philips") and frames > 2 and frames % 2 == 0 and r.random() < 0.5:
        elements.append((0x20011018, e(0x2001, 0x1018, b"SL", w.number(b"SL", frames // 2))))
        elements.append((0x20010010, e(0x2001, 0x0010, b"LO", b"Philips Imaging DD 001")))
    places = list(range(frames))
    if frames > 1:
        elements.append((0x00280008, e(0x0028, 0x0008, b"IS", str(frames).encode())))
        if r.random() < 0.7:
            if r.random() < 0.7:
                r.shuffle(places)
            items = []
            for z in places:
                inner = e(0x0020, 0x9057, b"UL", w.number(b"UL", z + 1))
                inner += e(0x0020, 0x9157, b"UL", w.number(b"UL", 1, z + 1))
                at = [p + z * spacing[2] * n for p, n in zip(position, normal, strict=True)]
                item = w.sequence(0x0020, 0x9111, [inner])
                item += w.sequence(0x0020, 0x9113, [e(0x0020, 0x0032, b"DS", text(at))])
                scale = [r.uniform(0.1, 3), r.uniform(-5, 5)] if r.random() < 0.7 else [1, 0]
                one = e(0x0028, 0x1052, b"DS", number(scale[1]).encode())
                one += e(0x0028, 0x1053, b"DS", number(scale[0]).encode())
                item += w.sequence(0x0028, 0x9145, [one])
                items.append(item)
            elements.append((0x52009230, w.sequence(0x5200, 0x9230, items)))
    elements.sort(key=lambda x: x[0])
    body = b"".join(x for _, x in elements)
    if kind in ("f32", "f64"):
        tag = (0x7FE0, 0x0008, b"OF") if kind == "f32" else (0x7FE0, 0x0009, b"OD")
        body += e(*tag, voxels)
    elif form == "plain":
        body += e(0x7FE0, 0x0010, word, voxels)
    elif form == "philips":
        # Philips' compressed voxels stand in a private group, before the image's description.
        body = b"".join(x for k, x in elements if k < 0x07A10000)
        body += e(0x07A1, 0x0010, b"LO", b"ELSCINT1") + e(0x07A1, 0x100A, b"OB", pieces[0])
        body += e(0x07A1, 0x1011, b"LO", b"PMSCT_RLE1")
        body += b"".join(x for k, x in elements if k > 0x07A10000)
    else:
        item = lambda b: w.head(0xFFFE, 0xE000, b"", len(b)) + b  # noqa: E731
        inside = item(b"")
        for p in pieces:
            inside += item(p + b"\0" * (len(p) % 2))
        body += w.head(0x7FE0, 0x0010, b"OB", 0xFFFFFFFF) + inside + w.head(0xFFFE, 0xE0DD, b"", 0)
    meta = Writer("<", True, r)
    head = meta.element(0x0002, 0x0002, b"UI", b"1.2.840.10008.5.1.4.1.1.4")
    head += meta.element(0x0002, 0x0003, b"UI", f"1.2.{i}".encode())
    head += meta.element(0x0002, 0x0010, b"UI", uid.encode())
    head = meta.element(0x0002, 0x0000, b"UL", struct.pack("<I", len(head))) + head
    out = bytes(128) + b"DICM" + head + body
    if not exact or (form == "philips" and len(pieces[0]) < 66):
        return out, None
    if tiles:
        size, across = np.dtype(dtype).itemsize, math.ceil(math.sqrt(tiles))
        down = across if maker == "SIEMENS" else math.ceil(tiles / across)
        a = np.frombuffer(truth[0], np.uint8).reshape(rows, cols, size)
        th, tw = rows // down, cols // across
        truth = [
            a[k // across * th :][:th, k % across * tw :][:, :tw].tobytes() for k in range(tiles)
        ]
    known = [b""] * len(truth)
    for from_, to in enumerate(places if frames > 1 else range(len(truth))):
        known[to] = truth[from_]
    return out, [mixed(k) for k in known]


def csa_of(normal: list[float], tiles: int) -> bytes:
    """Siemens' own header with a mosaic's normal."""
    tags = [
        ("NumberOfImagesInMosaic", b"US\0\0", [str(tiles)]),
        ("SliceNormalVector", b"FD\0\0", [f"{v:.8f}" for v in normal]),
    ]
    out = b"SV10\4\3\2\1" + struct.pack("<II", len(tags), 77)
    for name, vr, values in tags:
        out += name.encode().ljust(64, b"\0") + struct.pack("<I4sIII", len(values), vr, 0, 6, 77)
        for k in range(6):
            item = values[k].encode() + b"\0" if k < len(values) else b""
            out += struct.pack("<IIII", len(item), len(item), 77, len(item))
            out += item.ljust((len(item) + 3) // 4 * 4, b"\0")
    return out


def damaged(r: random.Random, data: bytearray) -> bytes:
    for _ in range(r.randint(1, 4)):
        at = r.randrange(300, len(data))
        kind = r.random()
        if kind < 0.45:
            data[at] = r.choice([0, 255, 0xD9, r.randrange(256)])
        elif kind < 0.65:
            data[at] ^= 1 << r.randrange(8)
        elif kind < 0.8:
            del data[at : at + r.choice([1, 2, 8, 40])]
        elif kind < 0.9:
            data[at:at] = data[at : at + r.choice([2, 8, 64])]
        else:
            del data[max(at, 600) :]
        if len(data) < 400:
            break
    return bytes(data)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folder", type=Path)
    ap.add_argument("--count", type=int, default=2000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--damaged", action="store_true")
    args = ap.parse_args()
    args.folder.mkdir(parents=True, exist_ok=True)
    truth = []
    for i in range(args.count):
        data, known = made(i, args.seed)
        name = f"{i:06d}.dcm"
        if args.damaged:
            data = damaged(random.Random(f"damage-{args.seed}-{i}"), bytearray(data))
        elif known:
            truth.append(f"{name} " + " ".join(f"{k:016x}" for k in known))
        (args.folder / name).write_bytes(data)
    if truth:
        (args.folder / "truth.txt").write_text("\n".join(truth) + "\n", "utf-8")


if __name__ == "__main__":
    main()
