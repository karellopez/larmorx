# SPDX-License-Identifier: Apache-2.0
"""Files in the rarer forms of ITK's image formats: colours, layouts and codecs its own writers never use. Each row of
``ants.py``'s "rarer forms" is one of them, read by both programs."""

from __future__ import annotations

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


def build(folder: Path) -> list[tuple[str, str, Path]]:
    """The format, what is rare about the file, and the file."""
    import tifffile
    from larmorx_validation.parity import ants_jpeg_arithmetic, ants_jpeg_files, ants_tiff_files
    from larmorx_validation.parity.ants_dicom_files import MR, Writer, meta
    from larmorx_validation.parity.ants_dicom_files import image as dicom
    from PIL import Image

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
    made = ants_tiff_files.files()
    for name, what in (
        ("group3-0", "CCITT group 3 of white on black"), ("tiff_ccitt-1", "CCITT's run lengths"),
        ("words", "CCITT's run lengths in 16-bit words"), ("g2-1", "two bits a pixel"),
        ("pal4", "a palette of 16 colours"), ("cmyk-strips", "four inks"), ("lab-strips", "L*a*b*"),
        ("ycc22-20x32-strips", "luma and chroma in blocks"), ("old-lzw", "LZW of before 1992"),
        ("g8-packed-across", "PackBits from row to row"), ("f32-pred3-zip", "the floating point predictor"),
        ("g8-turned6", "turned round"), ("rgb16-planes-tiles", "colours in planes of tiles"),
        ("jpeg-tiles", "tiles as JPEG inside"), ("no-counts-zip", "strips without their lengths"),
    ):  # fmt: skip
        path("TIFF", what, f"made-{name}.tif").write_bytes(made[f"{name}.tif"])
    for what, kw in (
        ("arithmetic coding", {}),
        ("arithmetic coding, progressive", {"progressive": True}),
    ):
        data = ants_jpeg_arithmetic.encode([gray], [(1, 1)], **kw)
        path("JPEG", what, f"{what.replace(', ', '-').replace(' ', '-')}.jpg").write_bytes(data)
    w, twelve = Writer(), gray.astype("u2")[:16, :16] * 16
    for what, name, syntax, bits, stream in (
        ("JPEG-LS", "jpegls", "80", 8, ants_jpeg_files.lossless(gray[:16, :16, None], 8)),
        ("JPEG-LS, nearly without loss", "near", "81", 8, ants_jpeg_files.lossless(gray[:16, :16, None], 8, near=2)),
        ("12-bit progressive JPEG", "progressive12", "55", 12, ants_jpeg_files.progressive12(twelve)),
    ):  # fmt: skip
        elements = dicom(None, size=(16, 16), bits=(8 if bits == 8 else 16, bits, bits - 1, 0))
        body = b"".join(w.element(*e) for e in elements) + w.fragments([stream])
        head_ = bytes(128) + b"DICM" + meta(MR, f"1.2.840.10008.1.2.4.{syntax}")
        path("GDCM", what, f"{name}.dcm").write_bytes(head_ + body)
    return out
