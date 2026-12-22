# SPDX-License-Identifier: Apache-2.0
"""MGH volumes made for tests, with every tag a FreeSurfer volume program reads or prints.

Written from FreeSurfer's public description of the format (a 284-byte big-endian header, the
voxels with the first index fastest, the scan parameters, then tagged data) and from
``specs/freesurfer-io.md`` §12 to §16 and §43, §44 (the tags' numbers and forms). Headers are
written as asked, valid or not.
"""

from __future__ import annotations

import gzip
import struct
from collections.abc import Sequence
from pathlib import Path

import numpy as np

UCHAR, INT, LONG, FLOAT, SHORT, BITMAP, TENSOR, COMPLEX, _, RGB, USHRT = range(11)
#: NumPy's big-endian types of the voxel types.
STORED = {UCHAR: ">u1", INT: ">i4", LONG: ">i8", FLOAT: ">f4", SHORT: ">i2", TENSOR: ">f4",
          COMPLEX: ">c8", RGB: ">i4", USHRT: ">u2"}  # fmt: skip
CORONAL = ((-1.0, 0.0, 0.0), (0.0, 0.0, -1.0), (0.0, 1.0, 0.0))


def text_field(text: str | bytes, size: int) -> bytes:
    b = text.encode() if isinstance(text, str) else text
    return b[:size].ljust(size, b"\0")


def matrix_text(m: np.ndarray) -> bytes:
    """A matrix tag's 1,600 bytes: ``Matrix`` and its sixteen numbers, then NULs."""
    return text_field("Matrix" + "".join(f" {v:10.6f}" for v in np.asarray(m, float).ravel()), 1600)


def tag(number: int, data: bytes, *, length: bool = True) -> bytes:
    return struct.pack(">i", number) + (struct.pack(">q", len(data)) if length else b"") + data


def colour_table(entries: Sequence[tuple[int, str, int, int, int, int]], name: str = "lut.txt") -> bytes:  # fmt: skip
    """The binary colour table, version 2 (with the old tag 1 before it)."""
    n = max(e[0] for e in entries) + 1
    out = struct.pack(">4i", 1, -2, n, len(name) + 1) + name.encode() + b"\0"
    out += struct.pack(">i", len(entries))
    for k, what, r, g, b, t in entries:
        out += struct.pack(">ii", k, len(what) + 1) + what.encode() + b"\0"
        out += struct.pack(">4i", r, g, b, t)
    return out


def frames_tag(labels: Sequence[tuple[int, str, float]]) -> bytes:
    """Tag 42: each frame's label, name and threshold, every other number 0."""
    out = b""
    for label, name, thresh in labels:
        out += bytes(4 * (7 + 1 + 2 + 9)) + struct.pack(">i", label) + text_field(name, 1024)
        out += bytes(4) + tag(0, matrix_text(np.zeros((4, 4)))) + struct.pack(">fi", thresh, 0)
    return tag(42, out.ljust(10 * len(labels) * 1288, b"\0"))


def geometry(
    size: Sequence[int],
    voxel: Sequence[float],
    axes: Sequence[Sequence[float]],
    centre: Sequence[float],
    name: str = "",
    *,
    valid: int = 1,
    shears: Sequence[float] | None = None,
) -> bytes:
    """A morph's image or atlas geometry as its tags hold it."""
    out = struct.pack(">4i3f", valid, *size, *voxel)
    out += struct.pack(">12f", *[v for a in axes for v in a], *centre)
    if shears is not None:
        out += struct.pack(">3f", *shears)
    return out + text_field(name, 512)


def mgh(
    data: np.ndarray | None = None,
    *,
    kind: int = FLOAT,
    shape: Sequence[int] | None = None,
    voxel: Sequence[float] = (1.0, 1.0, 1.0),
    axes: Sequence[Sequence[float]] = CORONAL,
    centre: Sequence[float] = (0.0, 0.0, 0.0),
    good: int = 1,
    dof: int = 0,
    version: int = 1,
    scan: Sequence[float] | None = (0.0, 0.0, 0.0, 0.0, 0.0),
    tags: Sequence[bytes] = (),
) -> bytes:
    """An MGH file's bytes. ``data`` has 3 or 4 dimensions; ``scan``: TR, flip angle (radians), TE,
    TI, field of view; ``shape`` replaces the header's four sizes."""
    if data is None:
        data = np.zeros(tuple(shape or (1, 1, 1, 1))[:4])
    data = data.reshape(*data.shape[:3], -1, order="F")
    head = struct.pack(">7i", version, *(shape or data.shape), kind, dof)
    head += struct.pack(">h", good)
    if good > 0:
        head += struct.pack(">15f", *voxel, *[v for a in axes for v in a], *centre)
    voxels = data.astype(STORED.get(kind, ">f4")).tobytes(order="F")
    after = struct.pack(">5f", *scan) if scan is not None else b""
    return head.ljust(284, b"\0") + voxels + after + b"".join(tags)


def write(path: Path, content: bytes) -> Path:
    """``content`` in ``path``, compressed for ``.mgz`` and ``.mgh.gz``."""
    path.write_bytes(
        gzip.compress(content, 1, mtime=0) if path.suffix in (".mgz", ".gz") else content
    )
    return path
