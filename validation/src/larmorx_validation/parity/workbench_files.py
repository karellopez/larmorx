# SPDX-License-Identifier: Apache-2.0
"""Small GIFTI and NIfTI files for the Workbench suites, written by hand so that they can be wrong in
every way a file can be wrong. Open to clean-room implementers: it holds nothing of Workbench's."""

from __future__ import annotations

import base64
import struct
import zlib
from collections.abc import Sequence
from pathlib import Path

import numpy as np

HEAD = '<?xml version="1.0" encoding="UTF-8"?>\n'
DOCTYPE = '<!DOCTYPE GIFTI SYSTEM "http://www.nitrc.org/frs/download.php/115/gifti.dtd">\n'
TYPES = {"f4": "NIFTI_TYPE_FLOAT32", "i4": "NIFTI_TYPE_INT32", "u1": "NIFTI_TYPE_UINT8",
         "f8": "NIFTI_TYPE_FLOAT64", "i2": "NIFTI_TYPE_INT16"}  # fmt: skip
IDENTITY = "<CoordinateSystemTransformMatrix><DataSpace><![CDATA[NIFTI_XFORM_UNKNOWN]]></DataSpace><TransformedSpace><![CDATA[NIFTI_XFORM_TALAIRACH]]></TransformedSpace><MatrixData>1 0 0 5 0 1 0 6 0 0 1 7 0 0 0 1</MatrixData></CoordinateSystemTransformMatrix>"


def meta(entries: dict[str, str]) -> str:
    """A ``MetaData`` element."""
    return "<MetaData>" + "".join(f"<MD><Name><![CDATA[{k}]]></Name><Value><![CDATA[{v}]]></Value></MD>" for k, v in entries.items()) + "</MetaData>"  # fmt: skip


def text(values: np.ndarray) -> str:
    """Values as text."""
    return " ".join(repr(v.item()) for v in values.ravel())


def payload(v: np.ndarray, encoding: str, big: bool) -> str:
    """The text of a ``Data`` element."""
    if encoding == "ASCII":
        return text(v)
    data = v.astype(v.dtype.newbyteorder(">" if big else "<")).tobytes()
    if encoding == "GZipBase64Binary":
        data = zlib.compress(data)
    return base64.b64encode(data).decode()


def array(values: np.ndarray, *, intent: str = "NONE", kind: str = "f4", encoding: str = "GZipBase64Binary",
          big: bool = False, column: bool = False, names: dict[str, str] | None = None, dims: Sequence[int] | None = None,
          data: str | None = None, extra: str = "", drop: str = "", **change: str) -> str:  # fmt: skip
    """A ``DataArray`` element. ``column``: the first index varies fastest. ``data``: another text than the
    values'. ``drop``: an attribute left out; ``change``: attributes given another text."""
    v = np.asarray(values).astype(kind)
    dims = v.shape if dims is None else dims
    body = payload(v.T if column else v, encoding, big) if data is None else data
    a = {"Intent": f"NIFTI_INTENT_{intent}", "DataType": TYPES[kind], "ArrayIndexingOrder": "ColumnMajorOrder" if column else "RowMajorOrder",
         "Dimensionality": str(len(dims)), **{f"Dim{i}": str(d) for i, d in enumerate(dims)}, "Encoding": encoding,
         "Endian": "BigEndian" if big else "LittleEndian", "ExternalFileName": "", "ExternalFileOffset": "", **change}  # fmt: skip
    a.pop(drop, None)
    attributes = " ".join(f'{k}="{x}"' for k, x in a.items())
    return f"<DataArray {attributes}>{meta(names or {})}{extra}<Data>{body}</Data></DataArray>\n"


def gifti(*arrays: str, entries: dict[str, str] | None = None, labels: str = "<LabelTable/>", head: str = HEAD + DOCTYPE,
          version: str = "1.0", tail: str = "") -> str:  # fmt: skip
    """A GIFTI file."""
    return f'{head}<GIFTI Version="{version}" NumberOfDataArrays="{len(arrays)}">\n{meta(entries or {})}\n{labels}\n{"".join(arrays)}</GIFTI>\n{tail}'


def ball(n: int = 6) -> tuple[np.ndarray, np.ndarray]:
    """A closed surface: an octahedron whose triangles are divided ``n`` times along each edge."""
    corners = np.array([[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]], float)
    faces = [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)]
    seen: dict[tuple, int] = {}
    points, triangles = [], []

    def vertex(p: np.ndarray) -> int:
        key = tuple(np.rint(p * n).astype(int))
        if key not in seen:
            seen[key] = len(points)
            points.append(p / np.sqrt((p**2).sum()))
        return seen[key]

    for a, b, c in faces:
        A, B, C = corners[[a, b, c]]
        at = {
            (i, j): vertex(A + (B - A) * i / n + (C - A) * j / n)
            for i in range(n + 1)
            for j in range(n + 1 - i)
        }
        for i in range(n):
            for j in range(n - i):
                triangles.append([at[i, j], at[i + 1, j], at[i, j + 1]])
                if i + j < n - 1:
                    triangles.append([at[i + 1, j], at[i + 1, j + 1], at[i, j + 1]])
    return np.array(points), np.array(triangles)


def surface(points: np.ndarray, triangles: np.ndarray, *, entries: dict[str, str] | None = None,
            first: dict | None = None, second: dict | None = None, **more) -> str:  # fmt: skip
    """A surface file; ``first`` and ``second``: options of its two arrays."""
    one = {"names": {"AnatomicalStructurePrimary": "CortexLeft", "GeometricType": "Pial"}, "extra": IDENTITY, **(first or {})}  # fmt: skip
    two = {"kind": "i4", **(second or {})}
    return gifti(
        array(points, intent="POINTSET", **one),
        array(triangles, intent="TRIANGLE", **two),
        entries=entries,
        **more,
    )


def nifti(shape: Sequence[int], *, sform=None, qform=None, sizes=(1.0, 1.0, 1.0), units: int = 2, version: int = 1, big: bool = False,
          offset: float | None = None, datatype: int = 16, bitpix: int = 32, magic: bytes | None = None, qfac: float = 1.0, extension: bytes = b"",
          dim0: int | None = None, data: bool = True) -> bytes:  # fmt: skip
    """A NIfTI-1 or NIfTI-2 volume of zeros. ``qform``: (b, c, d, x, y, z)."""
    e = ">" if big else "<"
    dims = [len(shape) if dim0 is None else dim0, *shape, *[1] * (7 - len(shape))]
    pixdim = [qfac, *sizes, 1.0, 0.0, 0.0, 0.0]
    q = [0.0] * 6 if qform is None else list(qform)
    rows = np.zeros((3, 4)) if sform is None else np.asarray(sform, float)[:3]
    codes = (0 if qform is None else 1, 0 if sform is None else 1)
    start = (352 if version == 1 else 544) + len(extension)
    at = float(start) if offset is None else offset
    if version == 1:
        h = struct.pack(e + "i10s18sih2b8h3f4h8f3fhbb4f2i80s24s2h6f12f16s4s", 348, b"", b"", 0, 0, 0, 0, *dims, 0, 0, 0, 0, datatype, bitpix, 0,
                        *pixdim, at, 1, 0, 0, 0, units, 0, 0, 0, 0, 0, 0, b"", b"", *codes, *q, *rows.ravel(), b"", b"n+1\0" if magic is None else magic)  # fmt: skip
    else:
        h = struct.pack(e + "i8s2h8q3d8dq2d2d2d2q80s24s2i6d12d3i16sb15s", 540, b"n+2\0\r\n\x1a\n" if magic is None else magic, datatype, bitpix, *dims,
                        0, 0, 0, *pixdim, int(at), 1, 0, 0, 0, 0, 0, 0, 0, b"", b"", *codes, *q, *rows.ravel(), 0, units, 0, b"", 0, b"")  # fmt: skip
    body = b"" if not data else bytes(int(np.prod(shape)) * max(bitpix // 8, 1))
    return h + (b"\1\0\0\0" if extension else b"\0\0\0\0") + extension + body


def write(where: Path, files: dict[str, str | bytes]) -> None:
    """Writes the files; texts as UTF-8."""
    for name, content in files.items():
        (where / name).parent.mkdir(parents=True, exist_ok=True)
        (where / name).write_bytes(content.encode() if isinstance(content, str) else content)
