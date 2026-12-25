# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's volume format, MGH (``.mgh``) and its compressed form (``.mgz``), read and written.

From FreeSurfer's public description of the format: a big-endian header of 284 bytes (a version, four
extents, a type, whether the coordinates are known, the voxels' sizes, the three axes' directions and
the centre), then the voxels, the first index fastest, then parameters of the scan and tags, which are
not read here.
"""

from __future__ import annotations

import gzip
import math
import os
import struct
from typing import TYPE_CHECKING, Any

import numpy as np

if TYPE_CHECKING:
    from larmorx.image import Image

__all__ = ["is_mgh", "read_mgh", "write_mgh"]

type PathLike = str | os.PathLike[str]

#: The types the format has, with its codes.
TYPES = {"uint8": 0, "int32": 1, "float32": 3, "int16": 4, "uint16": 10}
#: The header's length; the voxels follow.
_HEADER = 284
#: The voxels' sizes, the axes' directions and the centre of a file that says none.
_UNKNOWN = [1.0, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]


def is_mgh(path: PathLike) -> bool:
    """Whether a file's name says that it is in this format."""
    return os.fspath(path).lower().endswith((".mgh", ".mgz", ".mgh.gz"))


def read_mgh(path: PathLike) -> Image:
    """Reads a volume: its voxels in the stored type (a fourth axis with more than one frame) and its
    affine, from voxel indices to scanner coordinates."""
    from larmorx.image import Image

    name = os.fspath(path)
    with open(name, "rb") as f:
        content = f.read()
    if content[:2] == b"\x1f\x8b":
        content = gzip.decompress(content)
    if len(content) < _HEADER or content[:4] != b"\0\0\0\1":
        raise ValueError(f"{name} is not a volume in FreeSurfer's MGH format")
    _, *shape, code, _ = struct.unpack(">7i", content[:28])
    known, *numbers = struct.unpack(">h15f", content[28:90])
    names = {code: name for name, code in TYPES.items()}
    if code not in names:
        raise ValueError(f"{name}: an MGH volume of the type {code}, which larmorx does not read")
    kind = np.dtype(names[code]).newbyteorder(">")
    count = int(np.prod(shape, dtype=np.int64))
    if min(shape) < 1 or len(content) < _HEADER + count * kind.itemsize:
        raise ValueError(f"{name}: the file is shorter than its header says ({shape} voxels)")
    data = np.frombuffer(content, kind, count, _HEADER)
    data = data.astype(kind.newbyteorder("=")).reshape(shape, order="F")
    if known < 1:
        numbers = _UNKNOWN
    affine = np.eye(4)
    affine[:3, :3] = np.array(numbers[3:12]).reshape(3, 3).T * numbers[:3]
    # (written out: a matrix product of numpy's may round otherwise on another processor)
    x, y, z = (n / 2 for n in shape[:3])
    affine[:3, 3] = [
        c - (m[0] * x + m[1] * y + m[2] * z) for c, m in zip(numbers[12:], affine[:3], strict=True)
    ]
    return Image(data[..., 0] if shape[3] == 1 else data, affine)


def storable(data: np.ndarray) -> np.ndarray:
    """``data`` in a type the format has: truth values as 8-bit numbers, other whole numbers as 16 or
    32 bits when they fit (:class:`TypeError` when they do not), other real numbers as float32, the
    only real type there is."""
    kind = data.dtype
    if kind.name in TYPES:
        return data
    if kind == np.bool_:
        return data.astype(np.uint8)
    if kind.kind == "f":
        return data.astype(np.float32)
    if kind.kind in "iu":
        for name in ("int16", "int32"):
            limits = np.iinfo(name)
            if not data.size or (data.min() >= limits.min and data.max() <= limits.max):
                return data.astype(name)
        raise TypeError(f"an MGH volume holds no whole numbers of more than 32 bits ({kind})")
    raise TypeError(f"an MGH volume cannot store data of type {kind}")


def write_mgh(image: Any, path: PathLike, *, dtype: Any = None, compression_level: int = 6) -> None:
    """Writes a volume of three or four dimensions; compressed for the names ``.mgz`` and ``.mgh.gz``
    (the same bytes every time). The scan's parameters are written as unknown."""
    from larmorx.image import as_image

    image = as_image(image)
    data = np.asarray(image.data) if dtype is None else np.asarray(image.data).astype(dtype)
    if data.ndim not in (3, 4) or 0 in data.shape:
        raise ValueError(f"an MGH volume has three or four dimensions, not the shape {data.shape}")
    data = storable(data).reshape(*data.shape[:3], -1, order="F")
    axes = [[float(v) for v in image.affine[:3, a]] for a in range(3)]
    sizes = [math.sqrt(sum(v * v for v in axis)) for axis in axes]
    if not all(0 < s < float("inf") for s in sizes):
        raise ValueError(f"the image's affine gives voxel sizes {sizes}")
    centre = [
        float(image.affine[i, 3]) + sum(axes[a][i] * (data.shape[a] / 2) for a in range(3))
        for i in range(3)
    ]
    cosines = [v / s for axis, s in zip(axes, sizes, strict=True) for v in axis]
    header = struct.pack(">7i", 1, *data.shape, TYPES[data.dtype.name], 0)
    header += struct.pack(">h15f", 1, *sizes, *cosines, *centre)
    content = header.ljust(_HEADER, b"\0")
    content += data.astype(data.dtype.newbyteorder(">")).tobytes(order="F")
    if os.fspath(path).lower().endswith(("z", "gz")):
        content = gzip.compress(content, compression_level, mtime=0)
    with open(path, "wb") as f:
        f.write(content)
