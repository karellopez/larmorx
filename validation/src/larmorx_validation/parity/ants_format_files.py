# SPDX-License-Identifier: Apache-2.0
"""Image files of ITK's formats for the parity suites (``{gen:fmt/<file>}``), and how two written
files of these formats are compared.

:func:`path` builds the whole folder on first use (seeded, so every run compares the same files);
files with their voxels apart find them beside them. By their first letters:

- ``m_``: MetaImage: text and binary data, both byte orders, channels, data files apart (one, a
  list, a pattern, with a header of their own, compressed), 4D, fields ITK keeps in its dictionary;
- ``n_``: NRRD: raw, text, hexadecimal and compressed data, detached headers, the spaces ITK turns,
  vectors, colours, symmetric matrices with and without a mask, 4D;
- ``v_``: VTK: text and binary scalars, vectors, colours and tensors;
- ``g_``: MGH: frames, a series' times, a header without directions;
- ``c_``: MRC: every mode ITK reads, both byte orders, an extended header, a name without ending;
- ``b_``, ``j_``, ``z_``: BMP, JPEG (gray) and PNG, with palettes, transparency, 1 to 16 bits,
  interlaced, run-length and top-down, broken ones;
- ``t_``: TIFF: every compression Pillow writes, colours, palettes, the numbers ITK reads, pages;
- ``u_``: TIFF in tiles and planes, of 1 to 4 bits, with inks, chroma, CCITT and JPEG
  (:mod:`~larmorx_validation.parity.ants_tiff_files`); ``q_``: JPEG with colours
  (:mod:`~larmorx_validation.parity.ants_jpeg_files`);
- ``k_``, ``d_``: JPEG 2000 and DICOM;
- ``p_``: BioRad with and without notes; ``h_``: HDF5 as ITK lays an image out; ``w_``: GIPL and
  Stimulate.
"""

from __future__ import annotations

import functools
import gzip
import re
import struct
import tempfile
import zlib
from pathlib import Path

import numpy as np

from larmorx_validation.parity import (
    ants_dicom_files,
    ants_jpeg2000_files,
    ants_jpeg_files,
    ants_minc_files,
    ants_scanner_files,
    ants_tiff_files,
)

SIZE = (5, 4, 3)
SHAPE = SIZE[::-1]


def _text(x: np.ndarray) -> str:
    one = (lambda v: repr(float(v))) if x.dtype.kind == "f" else str
    return " ".join(one(v) for v in x.ravel()) + "\n"


class _Folder:
    def __init__(self, folder: Path) -> None:
        self.folder = folder
        rng = np.random.default_rng(3)
        self.rng = rng
        self.short = rng.integers(-500, 500, SHAPE).astype("<i2")
        self.float = (rng.normal(size=SHAPE) * 50).astype("<f4")
        self.vectors = (rng.normal(size=(*SHAPE, 3)) * 5).astype("<f4")
        self.series = (rng.normal(size=(2, *SHAPE)) * 5).astype("<f4")
        self.colours = rng.integers(0, 255, (*SHAPE, 3)).astype("u1")
        self.sevens = rng.normal(size=(*SHAPE, 7)).astype("<f4")

    def write(self, name: str, *parts: str | bytes) -> None:
        blocks = [p.encode() if isinstance(p, str) else p for p in parts]
        (self.folder / name).write_bytes(b"".join(blocks))


def _meta(d: _Folder) -> None:
    head = (
        "ObjectType = Image\nNDims = 3\nOffset = 1.5 -2 3\nTransformMatrix = 0 1 0 -1 0 0 0 0 1\n"
        "ElementSpacing = 2 2.5 -3\nDimSize = 5 4 3\n"
    )

    def binary(name: str, element: str, *data: bytes, extra: str = "", at: str = "LOCAL") -> None:
        text = f"BinaryData = True\n{extra}ElementType = MET_{element}\nElementDataFile = {at}\n"
        d.write(name, head, text, *data)

    def text(name: str, element: str, data: np.ndarray, extra: str = "") -> None:
        tail = f"{extra}ElementType = MET_{element}\nElementDataFile = LOCAL\n"
        d.write(name, head, "BinaryData = False\n", tail, _text(data))

    a, f = d.short, d.float
    text("m_ascii.mha", "SHORT", a)
    text("m_asciif.mha", "FLOAT", f)
    text("m_asciiv.mha", "FLOAT", d.vectors, "ElementNumberOfChannels = 3\n")
    binary("m_msb.mha", "FLOAT", f.astype(">f4").tobytes(), extra="BinaryDataByteOrderMSB = True\n")
    extra = "ElementByteOrderMSB = True\nComment = hello there\nMyKey = some value \n"
    extra += "AnatomicalOrientation = RAI\n"
    binary("m_msb2.mha", "SHORT", a.astype(">i2").tobytes(), extra=extra)
    d.write("ext.raw", b"1234567", a.tobytes())
    binary("m_ext.mhd", "SHORT", extra="HeaderSize = 7\n", at="ext.raw")
    binary("m_end.mhd", "SHORT", extra="HeaderSize = -1\n", at="ext.raw")
    for i in range(3):
        d.write(f"s{i + 1}.raw", a[i].tobytes())
    binary("m_list.mhd", "SHORT", at="LIST\ns1.raw\ns2.raw\ns3.raw")
    binary("m_pat.mhd", "SHORT", at="s%d.raw 1 3 1")
    binary("m_vec.mha", "FLOAT", d.vectors.tobytes(), extra="ElementNumberOfChannels = 3\n")
    binary("m_long.mha", "LONG", a.astype("<i4").tobytes())
    extra = "Modality = MET_MOD_MR\nDistanceUnits = mm\nAcquisitionDate = today\n"
    binary("m_ll.mha", "LONG_LONG", a.astype("<i8").tobytes(), extra=extra)
    d.write(
        "m_size.mha",
        "NDims = 3\nDimSize = 5 4 3\nElementSize = 1 2 3\nPosition = 4 5 6\n",
        "ElementType = MET_UCHAR\nElementDataFile = LOCAL\n",
        (a & 255).astype("u1").tobytes(),
    )
    d.write(
        "m_4.mha",
        "NDims = 4\nDimSize = 5 4 3 2\nElementSpacing = 1 2 3 0.5\n",
        "ElementType = MET_FLOAT\nElementDataFile = LOCAL\n",
        d.series.tobytes(),
    )
    binary("m_bad.mha", "SHORT", at="nofile.raw")
    d.write("m_noorder.mha", "DimSize = 5 4 3\nNDims = 3\nElementType = MET_SHORT\n", a.tobytes())
    binary("m_short.mha", "FLOAT", f.tobytes()[:100])


def _nrrd(d: _Folder) -> None:
    a, f = d.short, d.float

    def head(kind: str, dims: int = 3) -> str:
        return f"NRRD0004\n# c\ntype: {kind}\ndimension: {dims}\n"

    def space(name: str, endian: str, encoding: str) -> str:
        return (
            f"space: {name}\nsizes: 5 4 3\nspace directions: (2,0,0) (0,2.5,0.5) (0,-0.1,3)\n"
            f"kinds: domain domain domain\nendian: {endian}\nencoding: {encoding}\n"
            "space origin: (1,2,3)\n"
        )

    d.write(
        "n_ras.nrrd",
        head("short"),
        space("RAS", "little", "raw"),
        "my key:=a \\n b\n\n",
        a.tobytes(),
    )
    big = space("left-anterior-superior", "big", "raw")
    d.write("n_las.nrrd", head("float"), big, "\n", f.astype(">f4").tobytes())
    d.write("n_asc.nrrd", head("short"), space("LPS", "little", "ascii"), "\n", _text(a))
    comma = _text(f).replace(" ", ", ")
    d.write("n_ascf.nrrd", head("float"), space("LPS", "little", "text"), "\n", comma)
    d.write("n_hex.nrrd", head("short"), space("LPS", "little", "hex"), "\n", a.tobytes().hex())
    packed = gzip.compress(b"abc" + a.tobytes(), mtime=0)
    skip = space("scanner-xyz", "little", "gz") + "byte skip: 3\n\n"
    d.write("n_gz.nrrd", head("short"), skip, packed)
    raw = space("LPS", "little", "raw")
    d.write("n_det.nhdr", head("short"), raw, "byte skip: -1\ndata file: ext.raw\n")
    d.write("n_list.nhdr", head("short"), raw, "data file: LIST\ns1.raw\ns2.raw\ns3.raw\n")
    d.write("n_pat.nhdr", head("short"), raw, "data file: s%d.raw 1 3 1\n")
    plain = "NRRD0001\ntype: short\ndimension: 3\nsizes: 5 4 3\nspacings: 1 2 3\n"
    d.write("n_plain.nrrd", plain, "endian: little\nencoding: raw\n\n", a.tobytes())
    more = (
        'axis mins: 1 2 3\ncenters: cell node cell\nlabels: "x" "y \\" z" ""\n'
        "thicknesses: 1 2 nan\nold min: -5\ncontent: something here\nendian: little\nencoding: raw\n\n"
    )
    d.write("n_mins.nrrd", plain, more, a.tobytes())

    def more_axes(name: str, kind: str, sizes: str, kinds: str, data: np.ndarray) -> None:
        axes = "(1,0,0) (0,1,0) (0,0,1)"
        axes = f"{axes} none" if sizes.startswith("5") else f"none {axes}"
        d.write(
            name,
            head(kind, 4),
            f"space: LPS\nsizes: {sizes}\nspace directions: {axes}\nkinds: {kinds}\n"
            "endian: little\nencoding: raw\nspace origin: (1,2,3)\n"
            "measurement frame: (1,0,0) (0,1,0) (0,0,1)\n\n",
            data.tobytes(),
        )

    domain = "domain domain domain"
    more_axes("n_vec.nrrd", "float", "3 5 4 3", f"vector {domain}", d.vectors)
    last = np.moveaxis(d.vectors, -1, 0)
    more_axes("n_vecl.nrrd", "float", "5 4 3 3", f"{domain} vector", last)
    six = f"3D-symmetric-matrix {domain}"
    more_axes("n_sym.nrrd", "float", "6 5 4 3", six, d.sevens[..., :6].copy())
    seven = f"3D-masked-symmetric-matrix {domain}"
    more_axes("n_mask.nrrd", "float", "7 5 4 3", seven, d.sevens)
    more_axes("n_rgb.nrrd", "uchar", "3 5 4 3", f"RGB-color {domain}", d.colours)
    d.write(
        "n_4.nrrd",
        head("float", 4),
        "space: right-anterior-superior-time\nsizes: 5 4 3 2\n",
        "space directions: (1,0,0,0) (0,1,0,0) (0,0,1,0) (0,0,0,2)\n",
        "kinds: space space space time\nendian: little\nencoding: raw\nspace origin: (1,2,3,4)\n\n",
        d.series.tobytes(),
    )
    d.write("n_noend.nrrd", head("short"), "sizes: 5 4 3\nencoding: raw\n\n", a.tobytes())
    twice = "sizes: 5 4 3\nsizes: 5 4 3\nendian: little\nencoding: raw\n\n"
    d.write("n_dup.nrrd", head("short"), twice, a.tobytes())
    d.write("n_bz.nrrd", head("short"), space("LPS", "little", "bzip2"), "\n", a.tobytes())


def _vtk(d: _Folder) -> None:
    def write(name: str, kind: str, what: str, data: str | bytes, size: str = "5 4 3") -> None:
        d.write(
            name,
            f"# vtk DataFile Version 3.0\nt\n{kind}\nDATASET STRUCTURED_POINTS\nDIMENSIONS {size}\n"
            f"SPACING 1 2 3\nORIGIN 4 5 6\nPOINT_DATA 60\n{what}\n",
            data,
        )

    table = "\nLOOKUP_TABLE default"
    write("v_asc.vtk", "ASCII", "SCALARS s short" + table, _text(d.short))
    write("v_ascf.vtk", "ASCII", "SCALARS s float 1" + table, _text(d.float))
    write("v_nolut.vtk", "BINARY", "SCALARS s float 1", d.float.astype(">f4").tobytes())
    write("v_vec.vtk", "BINARY", "VECTORS s float", d.vectors.astype(">f4").tobytes())
    write("v_col.vtk", "BINARY", "COLOR_SCALARS s 3", d.colours.tobytes())
    nine = np.zeros((*SHAPE, 9), ">f4")
    nine[..., [0, 1, 2, 4, 5, 8]] = d.sevens[..., :6]
    write("v_ten.vtk", "BINARY", "TENSORS s float", nine.tobytes())
    write("v_asct.vtk", "ASCII", "TENSORS s float", _text(nine))
    write("v_2.vtk", "ASCII", "SCALARS s int" + table, _text(d.short[0]), "5 4 1")
    write("v_short.vtk", "BINARY", "SCALARS s float 1" + table, bytes(10))


def _mgh_mrc(d: _Folder) -> None:
    import nibabel as nib

    affine = np.array([[-1, 0, 0, 3], [0, 0, 2, 4], [0, -1.5, 0, 5], [0, 0, 0, 1.0]])
    rng = d.rng

    def mgh(name: str, data: np.ndarray, **fields) -> None:
        image = nib.MGHImage(data, affine)
        for key, value in fields.items():
            image.header[key] = value
        nib.save(image, d.folder / name)

    mgh("g_frames.mgz", rng.normal(size=(5, 4, 3, 6)).astype("f4"), tr=2500)
    mgh("g_vec.mgz", rng.normal(size=(5, 4, 3, 3)).astype("f4"))
    mgh("g_int.mgh", rng.integers(0, 99, (5, 4, 3)).astype("i4"))
    mgh("g_tags.mgz", rng.integers(0, 99, (5, 4, 3)).astype("i2"), tr=2000, te=30, flip_angle=1.2)
    flat = rng.normal(size=(9, 10, 1)).astype("f4") * 20
    mgh("g_flat.mgh", flat)
    mgh("g_flat.mgz", flat)
    mgh("g_series.mgz", np.abs(rng.normal(size=(9, 10, 8, 6)) * 20).astype("f4"), tr=1500)
    b = bytearray((d.folder / "g_int.mgh").read_bytes())
    b[28:30] = b"\0\0"
    d.write("g_noras.mgh", bytes(b))

    def mrc(name: str, mode: int, data: np.ndarray, e: str = "<", ext: int = 0, low=-1.0) -> None:
        h = bytearray(1024)
        for i, n in enumerate(SIZE):
            for at, v in ((4 * i, n), (28 + 4 * i, n), (64 + 4 * i, i + 1)):
                struct.pack_into(e + "i", h, at, v)
            struct.pack_into(e + "f", h, 40 + 4 * i, n * (i + 1.5))
            struct.pack_into(e + "f", h, 196 + 4 * i, i * 2.5)
        struct.pack_into(e + "i", h, 12, mode)
        struct.pack_into(e + "ff", h, 76, low, 9)
        struct.pack_into(e + "i", h, 92, ext)
        h[208:214] = b"MAP " + (b"\x11\x11" if e == ">" else b"DD")
        d.write(name, bytes(h), b"x" * ext, data.astype(data.dtype.newbyteorder(e)).tobytes())

    a, f = d.short, d.float
    mrc("c_be.mrc", 1, a, ">")
    mrc("c_i8.mrc", 0, (a & 127).astype("i1"))
    mrc("c_u8.mrc", 0, (a & 255).astype("u1"), low=0)
    mrc("c_ext.mrc", 2, f, ext=40)
    mrc("c_cx.mrc", 4, np.stack([f, f + 1], -1))
    mrc("c_noext.bin", 6, (a & 255).astype("u2"), ">")


def _pictures(d: _Folder) -> None:
    from PIL import Image

    rng = np.random.default_rng(9)
    g = rng.integers(0, 256, (13, 17), dtype="u1")
    c = rng.integers(0, 256, (13, 17, 3), dtype="u1")
    rgba = rng.integers(0, 256, (13, 17, 4), dtype="u1")
    of = Image.fromarray

    def save(image, name: str, **kw) -> None:
        image.save(d.folder / name, **kw)

    two = np.stack([g, 255 - g], -1)
    palette = of(c).quantize(7)
    save(of(g), "z_g8.png")
    save(of(c), "z_rgb.png")
    save(of(rgba), "z_rgba.png")
    save(of(g).convert("1"), "z_1.png")
    save(of(two), "z_la.png")
    save(palette, "z_pal.png")
    save(palette, "z_palt.png", transparency=bytes([10, 200, 30]))
    save(of(g.astype("u2") * 257 + 3), "z_g16.png")
    save(of(g), "z_gt.png", transparency=int(g[0, 0]))

    def chunk(kind: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(kind + data)
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", crc)

    def png(name, w, h, depth, rows, extra=b"", interlaced=0) -> None:
        head = struct.pack(">IIBBBBB", w, h, depth, 0, 0, 0, interlaced)
        body = chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")
        d.write(name, b"\x89PNG\r\n\x1a\n", chunk(b"IHDR", head), extra, body)

    rows = b"".join(b"\0" + bytes(r) for r in g)
    png("z_sbit.png", 17, 13, 8, rows, chunk(b"sBIT", b"\5") + chunk(b"sCAL", b"\x010.5\x001.25"))
    four = b"".join(b"\2" + bytes(rng.integers(0, 256, 5, dtype="u1")) for _ in range(3))
    png("z_4.png", 10, 3, 4, four, chunk(b"tRNS", b"\0\7"))
    passes = [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2)]
    passes.append((0, 1, 1, 2))
    adam = b"".join(
        b"\0" + bytes(g[y, x0::dx]) for x0, y0, dx, dy in passes for y in range(y0, 13, dy)
    )
    png("z_il.png", 17, 13, 8, adam, interlaced=1)
    png("z_trunc.png", 17, 13, 8, rows[: 18 * 5])

    save(of(g), "b_8.bmp")
    save(of(c), "b_24.bmp")
    save(of(rgba), "b_32.bmp")
    save(palette, "b_pal.bmp")
    info = struct.pack("<IIIIiiHHIIiiII", 0, 0, 54, 40, 3, -2, 1, 24, 0, 24, 0, 0, 0, 0)
    d.write("b_top.bmp", b"BM", info, bytes(range(24)))
    table = b"".join(bytes([i * 3 % 256, i, 255 - i, 0]) for i in range(256))
    # Two whole rows and a row in one run and one absolute part: no pixel is skipped.
    runs = b"\7\5\0\0\3\1\4\2\0\0\0\7abcdefg\0\0\1"
    info = struct.pack("<IIIIiiHHIIiiII", 0, 0, 1078, 40, 7, 3, 1, 8, 1, len(runs), 0, 0, 0, 0)
    d.write("b_rle.bmp", b"BM", info, table, runs)

    save(of(g), "j_base.jpg", quality=80)
    save(of(g), "j_prog.jpg", quality=60, progressive=True, dpi=(100, 50))
    waves = 127 + 100 * np.arange(99)[:, None] / 99 * np.where(np.arange(77) % 9 < 4, 1, -1)
    save(of(waves.clip(0, 255).astype("u1")), "j_big.jpg", quality=30, restart_marker_blocks=5)


def _tiff(d: _Folder) -> None:
    from PIL import Image

    rng = np.random.default_rng(11)
    g = rng.integers(0, 256, (23, 17), dtype="u1")
    c = rng.integers(0, 256, (23, 17, 3), dtype="u1")
    rgba = rng.integers(0, 256, (23, 17, 4), dtype="u1")
    ramp = np.repeat((np.arange(120) * 2).astype("u1")[:, None], 90, axis=1)
    of = Image.fromarray

    def save(image, name: str, **kw) -> None:
        image.save(d.folder / name, **kw)

    packs = {"raw": None, "lzw": "tiff_lzw", "def": "tiff_deflate", "pb": "packbits"}
    for key, pack in packs.items():
        save(of(ramp), f"t_s_{key}.tif", compression=pack, dpi=(100, 50))
        save(of(c), f"t_rgb_{key}.tif", compression=pack)
    save(of(ramp), "t_pred.tif", compression="tiff_lzw", tiffinfo={317: 2})
    save(of(c), "t_predc.tif", compression="tiff_lzw", tiffinfo={317: 2})
    save(of(rgba), "t_rgba.tif")
    save(of(np.stack([g, 255 - g], -1)), "t_la.tif")
    save(of(c).quantize(9), "t_pal.tif")
    tags = {270: "a description", 305: "me", 272: "model x", 282: 30.5, 283: 12.25, 296: 3}
    save(of(g), "t_name.tif", tiffinfo=tags)
    save(of(g.astype("u2") * 200), "t_u16.tif")
    save(of(g.astype("f4") / 3), "t_f32.tif")
    save(of(g), "t_multi.tif", save_all=True, append_images=[of(255 - g), of(g // 2)])

    def one_strip(name: str, x: np.ndarray, e: str, fmt: int = 1, **more: int) -> None:
        h, w = x.shape
        data = x.astype(x.dtype.newbyteorder(e)).tobytes()
        entries = [(256, 3, w), (257, 3, h), (258, 3, 8 * x.itemsize), (259, 3, 1)]
        entries += [(262, 3, more.get("photometric", 1)), (273, 4, 8), (278, 3, h)]
        entries += [(279, 4, len(data)), (339, 3, fmt)]
        if "orientation" in more:
            entries.append((274, 3, more["orientation"]))
        out = (b"MM\0*" if e == ">" else b"II*\0") + struct.pack(e + "I", 8 + len(data)) + data
        out += struct.pack(e + "H", len(entries))
        for tag, kind, v in sorted(entries):
            value = struct.pack(e + "HH", v, 0) if kind == 3 else struct.pack(e + "I", v)
            out += struct.pack(e + "HHI", tag, kind, 1) + value
        d.write(name, out, bytes(4))

    wide = g.astype("u2")
    one_strip("t_be.tif", wide * 200, ">")
    one_strip("t_bes.tif", g.astype("i2") * 100 - 9000, ">", 2)
    one_strip("t_bef.tif", g.astype("f4") / 7, ">", 3)
    one_strip("t_bot.tif", wide, "<", orientation=4)
    one_strip("t_white.tif", wide, "<", photometric=0)
    d.write("t_cut.tif", (d.folder / "t_name.tif").read_bytes()[:200])


def _not_yet(d: _Folder) -> None:
    """JPEG 2000 (``k_``) and one DICOM slice under both of its endings (``d_mr``: MR, 16 bits, explicit little
    endian); the other DICOM files are :mod:`~larmorx_validation.parity.ants_dicom_files`'."""
    from PIL import Image

    rng = np.random.default_rng(17)
    g = rng.integers(0, 256, (23, 17), dtype="u1")
    for ending in ("jp2", "j2k"):
        Image.fromarray(g).save(d.folder / f"k_a.{ending}")

    def element(tag: int, kind: bytes, value: bytes) -> bytes:
        value += (b"\0" if kind in (b"UI", b"OW") else b" ") * (len(value) % 2)
        head = struct.pack("<HH", tag >> 16, tag & 0xFFFF) + kind
        if kind == b"OW":
            return head + struct.pack("<HI", 0, len(value)) + value
        return head + struct.pack("<H", len(value)) + value

    mr, instance = b"1.2.840.10008.5.1.4.1.1.4", b"1.2.3.4.5"
    meta = element(0x00020002, b"UI", mr) + element(0x00020003, b"UI", instance)
    meta += element(0x00020010, b"UI", b"1.2.840.10008.1.2.1")
    meta += element(0x00020012, b"UI", b"1.2.3")
    short = lambda tag, v: element(tag, b"US", struct.pack("<H", v))  # noqa: E731
    body = [
        element(0x00080016, b"UI", mr),
        element(0x00080018, b"UI", instance),
        element(0x00080060, b"CS", b"MR"),
        element(0x00180050, b"DS", b"3.5"),
        element(0x00200032, b"DS", b"-10\\20\\30.5"),
        element(0x00200037, b"DS", b"1\\0\\0\\0\\0.8\\0.6"),
        short(0x00280002, 1),
        element(0x00280004, b"CS", b"MONOCHROME2"),
        short(0x00280010, 23),
        short(0x00280011, 17),
        element(0x00280030, b"DS", b"1.25\\0.75"),
        *(short(0x00280000 + e, v) for e, v in ((0x100, 16), (0x101, 12), (0x102, 11), (0x103, 0))),
        element(0x7FE00010, b"OW", (g.astype("<u2") * 9).tobytes()),
    ]
    length = element(0x00020000, b"UL", struct.pack("<I", len(meta)))
    for ending in ("dcm", "dicom"):
        d.write(f"d_mr.{ending}", bytes(128), b"DICM", length, meta, *body)


def _others(d: _Folder) -> None:
    import h5py

    rng = np.random.default_rng(13)

    def pic(name: str, shape, kind: str, notes=()) -> None:
        nz, ny, nx = shape
        data = rng.integers(0, 200 if kind == "<u1" else 3000, shape).astype(kind)
        h = bytearray(76)
        struct.pack_into("<5H", h, 0, nx, ny, nz, 0, 255)
        struct.pack_into("<I", h, 10, bool(notes))
        struct.pack_into("<h", h, 14, kind == "<u1")
        struct.pack_into("<H", h, 54, 12345)
        struct.pack_into("<hf", h, 64, 2, 1.5)
        parts = [bytes(h), data.tobytes()]
        for what, text in notes:
            note = struct.pack("<hihhhhh", 1, 1, 0, 256, what, 0, 0) + text
            parts.append(note.ljust(96, b"\0"))
        d.write(name, *parts)

    axes = [(20, f"AXIS_{i + 2} 257 0.0 {v}e-3 x".encode()) for i, v in enumerate((2.5, 3, 4))]
    pic("p_8.pic", (5, 6, 7), "<u1")
    pic("p_16.pic", (5, 6, 7), "<u2")
    pic("p_flat.PIC", (1, 6, 7), "<u2")
    pic("p_notes.pic", (1, 6, 7), "<u1", axes)
    pic("p_deep.pic", (5, 24, 24), "<u1", axes)
    pic("p_after.pic", (1, 6, 7), "<u1", [*axes, (20, b"INFO 12 other")])

    def hdf5(name: str, data: np.ndarray, ndim: int, meta: bool = False) -> None:
        with h5py.File(d.folder / name, "w") as f:
            f["ITKVersion"] = "5.4.5"
            g = f.create_group("ITKImage/0")
            g["Origin"] = np.arange(ndim) * 1.5
            turn = np.eye(ndim)
            turn[:2, :2] = [[0.8, 0.6], [-0.6, 0.8]]
            g["Directions"] = turn
            g["Spacing"] = np.arange(ndim) + 0.5
            g["Dimension"] = np.array(data.shape[:ndim][::-1], "u8")
            g["VoxelType"] = "whatever"
            g.create_dataset("VoxelData", data=data, chunks=True, compression=5)
            m = g.create_group("MetaData")
            if meta:
                m.create_dataset("a text", data=["words"], dtype=h5py.string_dtype("ascii"))
                m["f"] = np.array([1.5], "f4")
                m["n"] = np.array([-3], "i4")

    hdf5("h_float.h5", d.float, 3, meta=True)
    hdf5("h_vec.hdf5", d.vectors, 3)
    hdf5("h_series.h5", d.series, 4)
    hdf5("h_flat.hdf", (d.short[0] & 255).astype("u1"), 2)
    hdf5("h_be.h5", d.short.astype(">i2"), 3)
    with h5py.File(d.folder / "h_other.h5", "w") as f:
        f["x"] = 1

    def gipl(name: str, code: int, data: np.ndarray, size=(5, 4, 3, 1)) -> None:
        h = bytearray(256)
        struct.pack_into(">4HH4f", h, 0, *size, code, 1, 2, 3, 0)
        struct.pack_into(">4d", h, 204, 4, 5, 6, 0)
        struct.pack_into(">I", h, 252, 4026526128)
        d.write(name, bytes(h), data.astype(data.dtype.newbyteorder(">")).tobytes())

    gipl("w_short.gipl", 15, d.short)
    gipl("w_float.gipl", 64, d.float)
    gipl("w_cut.gipl", 64, d.float[:1])
    b = (d.folder / "w_short.gipl").read_bytes()
    d.write("w_pack.gipl.gz", gzip.compress(b, mtime=0))
    d.write("w_a.sdt", d.short.astype(">i2").tobytes())
    spr = "numDim: 3\ndim: 5 4 3\norigin: 1 2 3\nfov: 10 8 9\ninterval: 2 2 3\ndataType: WORD\n"
    d.write("w_a.spr", spr, "sdtOrient: ax\ndisplayRange: 0 100\nfidName: x\n")


@functools.cache
def folder() -> Path:
    """The folder of the files, built on first use."""
    d = _Folder(Path(tempfile.mkdtemp(prefix="lx-itk-formats-")))
    for build in (_meta, _nrrd, _vtk, _mgh_mrc, _pictures, _tiff, _others, _not_yet):
        build(d)
    ants_dicom_files.build(d.folder)
    ants_minc_files.build(d.folder)
    ants_jpeg2000_files.build(d.folder)
    ants_tiff_files.write(d.folder, "u_")
    ants_jpeg_files.write(d.folder, "q_")
    ants_scanner_files.build(d.folder)
    return d.folder


def path(name: str) -> Path:
    """The file ``name``."""
    return folder() / name


# ------------------------------------------------------------------------------------------------
# Comparing written files

NIFTI_ENDINGS = (".nii", ".nii.gz", ".hdr", ".img", ".hdr.gz", ".img.gz")


def is_format(path: Path) -> bool:
    """Whether an output is another file than a NIfTI image or a text."""
    from larmorx_validation.parity.ants_programs import is_text

    name = path.name.lower()
    return not name.endswith(NIFTI_ENDINGS) and not is_text(path)


def _hdf5(data: bytes) -> bytes:
    import io

    import h5py

    out: list[str] = []

    def visit(name: str, o) -> None:
        # (A MINC file's ``ident`` names the person, the machine, the time and the process.)
        named = [(k, o.attrs.get_id(k), repr(v)) for k, v in o.attrs.items() if k != "ident"]
        what: tuple = (name, sorted((k, str(i.dtype), i.shape, v) for k, i, v in named))
        if isinstance(o, h5py.Dataset):
            v = o[()]
            stored = v.tobytes() if o.dtype.kind != "O" else repr(np.asarray(v).tolist())
            what += (str(o.dtype), o.shape, o.chunks, o.compression, o.compression_opts, stored)
            what += (repr(o.fillvalue),)
        out.append(repr(what))

    with h5py.File(io.BytesIO(data), "r") as f:
        f.visititems(visit)
    return "\n".join(out).encode()


#: What GDCM makes anew in every DICOM file it writes: the length of the file's own group, the
#: identifiers of the image, its study, its series and its place, the study's date and time.
#: larmorx's identifiers follow from the image, and it leaves the date and the time empty.
_ANEW = {
    (0x0002, 0x0000),
    (0x0002, 0x0003),
    (0x0008, 0x0018),
    (0x0008, 0x0020),
    (0x0008, 0x0030),
    (0x0020, 0x000D),
    (0x0020, 0x000E),
    (0x0020, 0x0052),
}


def _dicom(data: bytes) -> bytes:
    """A DICOM file as a program of ITK's writes it, without the values made anew."""
    out = [data[:132]]
    at, explicit = 132, True
    while at < len(data):
        tag = struct.unpack_from("<HH", data, at)
        if tag[0] != 2 and tag[0] < 0xFFFE:
            explicit = b"1.2.840.10008.1.2\0" not in data[132:600]
        begin = at
        if tag[0] == 0xFFFE or not explicit:
            (n,) = struct.unpack_from("<I", data, at + 4)
            at += 8
        elif data[at + 4 : at + 6] in (b"OB", b"OW", b"SQ", b"UN", b"UT"):
            (n,) = struct.unpack_from("<I", data, at + 8)
            at += 12
        else:
            (n,) = struct.unpack_from("<H", data, at + 6)
            at += 8
        if tag in _ANEW:
            out.append(data[begin : begin + 4])
            at += n
            continue
        # Sequences and their items are walked through; a frame is an item of the pixels.
        frame = tag == (0xFFFE, 0xE000) and data[at : at + 4] == b"\xff\x4f\xff\x51"
        if n != 0xFFFFFFFF and (tag != (0xFFFE, 0xE000) or frame):
            at += n
        out.append(data[begin:at])
    return b"".join(out)


def opened(name: str, data: bytes) -> bytes:
    """A file's bytes with its compressed parts opened (deflate's output depends on the library's
    build, never what it holds); an HDF5 file as the list of what it holds; a DICOM file without
    what is made anew in every run."""
    if data[128:132] == b"DICM":
        return _dicom(data)
    if data.startswith(b"\x89HDF\r\n\x1a\n"):
        return _hdf5(data)
    if data.startswith(b"\x1f\x8b"):
        return zlib.decompress(data, 47)
    if data.startswith(b"\x89PNG"):
        at, out, idat = 8, [], b""
        while at < len(data):
            (n,) = struct.unpack_from(">I", data, at)
            kind, body = data[at + 4 : at + 8], data[at + 8 : at + 8 + n]
            if kind == b"IDAT":
                idat += body
            else:
                out.append(kind + body)
            at += n + 12
        return b"".join(out) + zlib.decompress(idat)
    if name.endswith((".mha", ".mhd")) and b"CompressedData = True" in data:
        at = data.index(b"\n", data.index(b"ElementDataFile")) + 1
        head = re.sub(rb"CompressedDataSize = \d+", b"CompressedDataSize = N", data[:at])
        return head + (zlib.decompress(data[at:], 47) if data[at:] else b"")
    if name.endswith(".zraw"):
        return zlib.decompress(data, 47)
    if data.startswith(b"NRRD") and b"\nencoding: gzip" in data[:4096] and b"\n\n" in data:
        at = data.index(b"\n\n") + 2
        return data[:at] + (zlib.decompress(data[at:], 47) if data[at:] else b"")
    return data


def files_of(output: Path) -> dict[str, bytes]:
    """The bytes of ``output`` and of the files written with it (the voxels of ``o.mhd`` are in
    ``o.raw`` or ``o.zraw``), by name; the folder's own name, which some headers hold, left out."""
    stem = output.name.split(".")[0] + "."
    beside = sorted(p for p in output.parent.iterdir() if p.name.startswith(stem))
    folder = f"{output.parent}/".encode()
    return {p.name: p.read_bytes().replace(folder, b"") for p in beside}


def difference(a: Path, b: Path) -> tuple[bool, str]:
    """Whether two outputs hold the same (their files opened), and how they first differ, or
    ``"every byte"``."""
    fa, fb = files_of(a), files_of(b)
    if set(fa) != set(fb):
        return False, f"files {sorted(fa)} and {sorted(fb)}"
    if fa == fb:
        return True, "every byte"
    for name, x in fa.items():
        ox, oy = opened(name, x), opened(name, fb[name])
        if ox != oy:
            n = min(len(ox), len(oy))
            k = next((i for i in range(n) if ox[i] != oy[i]), n)
            here = slice(max(0, k - 20), k + 30)
            sizes = f"{len(ox)} and {len(oy)} bytes"
            return False, f"{name}: {sizes}, first other at {k}: {ox[here]!r}, {oy[here]!r}"
    return True, "the content; the compressed bytes differ"


__all__ = ["difference", "folder", "is_format", "opened", "path"]
