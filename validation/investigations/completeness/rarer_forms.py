# SPDX-License-Identifier: Apache-2.0
"""Files in the rarer forms of ITK's image formats: colours, layouts and codecs its own writers never use. Each row of
``ants.py``'s "rarer forms" is one of them, read by both programs."""

from __future__ import annotations

import struct
from pathlib import Path

import numpy as np


def picture(shape: tuple[int, int] = (40, 48)) -> np.ndarray:
    """A smooth 8-bit picture with some noise."""
    rng = np.random.default_rng(5)
    y, x = np.indices(shape)
    return np.clip(
        120 + 60 * np.sin(x / 7) * np.cos(y / 5) + rng.normal(size=shape) * 5, 0, 255
    ).astype("u1")


def colours(shape: tuple[int, int] = (40, 48)) -> np.ndarray:
    a = picture(shape)
    return np.stack([a, a[::-1], a[:, ::-1]], -1)


class _Bits:
    def __init__(self) -> None:
        self.text = ""

    def put(self, value: int, n: int) -> None:
        self.text += format(value, f"0{n}b") if n else ""

    def bytes(self) -> bytes:
        """With a zero bit after each byte of ones (ITU-T T.87)."""
        out, text = bytearray(), self.text
        while text:
            n = 7 if out and out[-1] == 0xFF else 8
            part, text = text[:n].ljust(n, "0"), text[n:]
            out.append(int(part, 2))
        return bytes(out)


def jpeg_ls(width: int, height: int) -> bytes:
    """A picture of zeros in JPEG-LS: run lengths only."""
    j = [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 9, 10]
    bits, index = _Bits(), 0
    for _ in range(height):
        left = width
        while left:
            bits.put(1, 1)
            left -= min(left, 1 << j[index])
            if left or (1 << j[index]) <= width:
                index = min(index + 1, 31)
    frame = struct.pack(">HBHHB3B", 11, 8, height, width, 1, 1, 0x11, 0)
    scan = struct.pack(">HB2B3B", 8, 1, 1, 0, 0, 0, 0)
    return b"\xff\xd8\xff\xf7" + frame + b"\xff\xda" + scan + bits.bytes() + b"\xff\xd9"


def build(folder: Path) -> list[tuple[str, str, Path]]:
    """The format, what is rare about the file, and the file."""
    import tifffile
    from PIL import Image

    from larmorx_validation.parity.ants_dicom_files import MR, Writer, meta
    from larmorx_validation.parity.ants_dicom_files import image as dicom

    folder.mkdir(parents=True, exist_ok=True)
    gray, rgb = picture(), colours()
    out: list[tuple[str, str, Path]] = []

    def path(fmt: str, what: str, name: str) -> Path:
        out.append((fmt, what, folder / name))
        return folder / name

    for name, kind, what, kw in (
        ("rgb420.jpg", "RGB", "colours, their colour at half the size", {}),
        ("rgb444.jpg", "RGB", "colours at full size", {"subsampling": 0}),
        ("rgb-progressive.jpg", "RGB", "colours, progressive", {"progressive": True}),
        ("cmyk.jpg", "CMYK", "four inks", {}),
    ):
        Image.fromarray(rgb).convert(kind).save(path("JPEG", what, name), quality=90, **kw)
    for name, what, data, kw in (
        ("tiles.tif", "tiles", gray, {"tile": (16, 16)}),
        ("tiles-lzw.tif", "tiles in Deflate", gray, {"tile": (16, 16), "compression": "zlib"}),
        ("planes.tif", "colours in separate planes", np.moveaxis(rgb, -1, 0), {"photometric": "rgb", "planarconfig": "separate"}),
        ("big.tif", "BigTIFF", gray, {"bigtiff": True}),
        ("rgb16.tif", "colours of 16 bits", rgb.astype("u2") * 257, {"photometric": "rgb"}),
        ("double.tif", "double precision", gray.astype("f8"), {}),
    ):  # fmt: skip
        big = kw.pop("bigtiff", False)
        with tifffile.TiffWriter(path("TIFF", what, name), bigtiff=big) as t:
            t.write(data, contiguous=False, **kw)
    bilevel = Image.fromarray((gray > 120).astype("u1") * 255).convert("1")
    bilevel.save(path("TIFF", "one bit a pixel", "bits.tif"))
    for codec, what in (("group3", "CCITT group 3"), ("group4", "CCITT group 4")):
        bilevel.save(path("TIFF", what, f"{codec}.tif"), compression=codec)
    for kind, what, picture_ in (
        ("jpeg-gray", "JPEG inside", gray),
        ("jpeg-colours", "colours as JPEG inside", rgb),
    ):
        Image.fromarray(picture_).save(path("TIFF", what, f"{kind}.tif"), compression="jpeg")
    Image.fromarray(gray).quantize(16).save(path("TIFF", "a palette", "palette.tif"))
    head = (
        "ObjectType = Image\nNDims = 2\nDimSize = 48 40\nElementType = MET_UCHAR\n"
        "ElementDataFile = LOCAL\n"
    )
    path("Meta", "a file cut short", "cut.mha").write_bytes(head.encode() + gray.tobytes()[:1000])
    w = Writer()
    elements = dicom(None, size=(16, 16), bits=(8, 8, 7, 0))
    body = b"".join(w.element(*e) for e in elements) + w.fragments([jpeg_ls(16, 16)])
    head_ = bytes(128) + b"DICM" + meta(MR, "1.2.840.10008.1.2.4.80")
    path("GDCM", "JPEG-LS", "jpegls.dcm").write_bytes(head_ + body)
    return out
