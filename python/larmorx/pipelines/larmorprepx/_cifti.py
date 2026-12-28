# SPDX-License-Identifier: Apache-2.0
"""CIFTI-2 files: one table of values for the vertices of both hemispheres and the voxels below the cortex.

:func:`write_series` and :func:`write_maps` give nibabel's bytes: ported from nibabel 5.4.2's ``cifti2/cifti2.py`` and
``cifti2/cifti2_axes.py`` (MIT, the nibabel developers), for the two kinds of file fMRIPrep writes. The format
is the CIFTI-2 specification's: a NIfTI-2 file whose header extension (code 32) says in XML what each row is.
"""

from __future__ import annotations

import os
import struct
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any
from xml.etree import ElementTree

import numpy as np

__all__ = ["Cortex", "Voxels", "read_matrix", "write_maps", "write_series"]

PathLike = str | os.PathLike[str]

DENSE_SERIES, DENSE_SCALARS = 3002, 3006


@dataclass(frozen=True)
class Cortex:
    """The vertices of a hemisphere that are rows of the table: ``structure`` (``"CIFTI_STRUCTURE_CORTEX_LEFT"``),
    their numbers, and how many the surface has."""

    structure: str
    vertices: np.ndarray
    of: int

    def __len__(self) -> int:
        return len(self.vertices)


@dataclass(frozen=True)
class Voxels:
    """The voxels of a structure that are rows of the table (one ``i, j, k`` a row)."""

    structure: str
    ijk: np.ndarray

    def __len__(self) -> int:
        return len(self.ijk)


def _metadata(parent: ElementTree.Element, entries: Mapping[str, Any]) -> None:
    if not entries:
        return
    metadata = ElementTree.SubElement(parent, "MetaData")
    for name, value in entries.items():
        md = ElementTree.SubElement(metadata, "MD")
        ElementTree.SubElement(md, "Name").text = str(name)
        ElementTree.SubElement(md, "Value").text = str(value)


def _models(
    matrix: ElementTree.Element,
    parts: Sequence[Cortex | Voxels],
    volume: tuple[Sequence[int], np.ndarray] | None,
) -> None:
    """What each row of the table is."""
    words = {"AppliesToMatrixDimension": "1", "IndicesMapToDataType": "CIFTI_INDEX_TYPE_BRAIN_MODELS"}  # fmt: skip
    rows = ElementTree.SubElement(matrix, "MatrixIndicesMap", words)
    start = 0
    for part in parts:
        surface = isinstance(part, Cortex)
        words = {
            "IndexOffset": str(start),
            "IndexCount": str(len(part)),
            "ModelType": f"CIFTI_MODEL_TYPE_{'SURFACE' if surface else 'VOXELS'}",
            "BrainStructure": part.structure,
        }
        if isinstance(part, Cortex):
            words["SurfaceNumberOfVertices"] = str(part.of)
            model = ElementTree.SubElement(rows, "BrainModel", words)
            text = " ".join(map(str, np.asarray(part.vertices).tolist()))
            ElementTree.SubElement(model, "VertexIndices").text = text
        else:
            model = ElementTree.SubElement(rows, "BrainModel", words)
            text = "\n".join(" ".join(map(str, row)) for row in np.asarray(part.ijk).tolist())
            ElementTree.SubElement(model, "VoxelIndicesIJK").text = text
        start += len(part)
    if volume is not None:
        shape, affine = volume
        words = {"VolumeDimensions": ",".join(str(int(n)) for n in shape)}
        element = ElementTree.SubElement(rows, "Volume", words)
        grid = ElementTree.SubElement(
            element, "TransformationMatrixVoxelIndicesIJKtoXYZ", {"MeterExponent": "-3"}
        )
        grid.text = "\n".join(" ".join(f"{v:.10f}" for v in row) for row in np.asarray(affine))


def _write(path: PathLike, root: ElementTree.Element, table: np.ndarray, intent: int) -> Path:
    """A NIfTI-2 file: its header, the XML as an extension whose length is a multiple of 16, the table."""
    text = ElementTree.tostring(root, "utf-8")
    size = (len(text) + 8 + 15) // 16 * 16
    start = (540 + 4 + size + 15) // 16 * 16
    header = struct.pack(
        "<i8s2h8q3d8dq6d2q80s24s2i6d12d3i16sB15s",
        540, b"n+2\0\r\n\x1a\n", 16, 32,  # float32
        6, 1, 1, 1, 1, *table.shape, 1,  # the first four sizes are for space and time
        *([0.0] * 3), *([1.0] * 8), start,
        1.0, *([0.0] * 5), 0, 0, b"", b"", 0, 0, *([0.0] * 6), *([0.0] * 12),
        0, 0, intent, b"", 0, b"",
    )  # fmt: skip
    p = Path(path)
    with p.open("wb") as f:
        f.write(header + b"\1\0\0\0" + struct.pack("<ii", size, 32) + text)
        f.write(b"\0" * (start - f.tell()))
        # a row of the table after the other: the first dimension runs fastest
        f.write(np.asarray(table, "<f4").tobytes("F"))
    return p


def _root(metadata: Mapping[str, Any]) -> tuple[ElementTree.Element, ElementTree.Element]:
    root = ElementTree.Element("CIFTI", {"Version": "2.0"})
    matrix = ElementTree.SubElement(root, "Matrix")
    _metadata(matrix, metadata)
    return root, matrix


def write_series(
    path: PathLike,
    table: np.ndarray,
    parts: Sequence[Cortex | Voxels],
    volume: tuple[Sequence[int], np.ndarray] | None,
    repetition_time: float,
    metadata: Mapping[str, Any],
) -> Path:
    """A dense time series (``.dtseries.nii``). ``table``: a row a volume, a column a vertex or voxel, in the order of
    ``parts``; ``volume``: the size and the axes of the grid the voxels' numbers belong to."""
    root, matrix = _root(metadata)
    words = {
        "AppliesToMatrixDimension": "0",
        "IndicesMapToDataType": "CIFTI_INDEX_TYPE_SERIES",
        "NumberOfSeriesPoints": str(table.shape[0]),
        "SeriesExponent": "0",
        "SeriesStart": "0.0",
        "SeriesStep": str(float(repetition_time)),
        "SeriesUnit": "SECOND",
    }
    ElementTree.SubElement(matrix, "MatrixIndicesMap", words)
    _models(matrix, parts, volume)
    return _write(path, root, table, DENSE_SERIES)


def write_maps(
    path: PathLike,
    table: np.ndarray,
    parts: Sequence[Cortex | Voxels],
    names: Sequence[str],
    metadata: Mapping[str, Any],
) -> Path:
    """Maps with names (``.dscalar.nii``). ``table``: a row a map, a column a vertex."""
    root, matrix = _root(metadata)
    words = {"AppliesToMatrixDimension": "0", "IndicesMapToDataType": "CIFTI_INDEX_TYPE_SCALARS"}
    maps = ElementTree.SubElement(matrix, "MatrixIndicesMap", words)
    for name in names:
        ElementTree.SubElement(ElementTree.SubElement(maps, "NamedMap"), "MapName").text = name
    _models(matrix, parts, None)
    return _write(path, root, table, DENSE_SCALARS)


def read_matrix(path: PathLike) -> tuple[np.ndarray, str]:
    """The table of a file this module wrote (or nibabel, in floating point), and its XML."""
    raw = Path(path).read_bytes()
    sizes = struct.unpack_from("<8q", raw, 16)
    (start,) = struct.unpack_from("<q", raw, 168)
    if struct.unpack_from("<i", raw)[0] != 540 or struct.unpack_from("<h", raw, 12)[0] != 16:
        raise ValueError(f"{path}: not a CIFTI-2 file of 32-bit floating point")
    size, code = struct.unpack_from("<ii", raw, 544)
    if code != 32:
        raise ValueError(f"{path}: a NIfTI-2 file without CIFTI's extension")
    text = raw[552 : 544 + size].rstrip(b"\0").decode("utf-8")
    table = np.frombuffer(raw, "<f4", int(np.prod(sizes[5:7])), start)
    return table.reshape(sizes[5:7], order="F"), text
