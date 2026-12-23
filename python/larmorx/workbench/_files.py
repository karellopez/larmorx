# SPDX-License-Identifier: Apache-2.0
"""Surfaces and metrics in memory, and as the GIFTI files that ``wb_command`` reads and writes.

A small reader and writer of the GIFTI format (its published description, version 1.0) for these
wrappers: numpy arrays in, numpy arrays out."""

from __future__ import annotations

import base64
import os
import zlib
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from types import MappingProxyType
from xml.etree import ElementTree
from xml.sax.saxutils import escape

import numpy as np

from larmorx._replica import Implementation

__all__ = ["Affine", "Metric", "MetricLike", "Surface", "SurfaceLike"]

_PRIMARY = "AnatomicalStructurePrimary"
_TYPES = {"NIFTI_TYPE_FLOAT32": "f4", "NIFTI_TYPE_INT32": "i4", "NIFTI_TYPE_UINT8": "u1"}
_NAMES = {v: k for k, v in _TYPES.items()}

PathLike = str | os.PathLike[str]


def _readonly(values: np.ndarray, dtype: str) -> np.ndarray:
    out = np.array(values, dtype=dtype, copy=True)
    out.setflags(write=False)
    return out


@dataclass(frozen=True, eq=False)
class Metric:
    """Values on a surface's vertices: ``data`` has a row for each vertex and a column for each
    map (float32, read-only); ``names`` the columns' names; ``structure`` the brain structure
    (``"CortexLeft"``, ``"CortexRight"``, ...)."""

    data: np.ndarray
    names: tuple[str, ...] = ()
    structure: str | None = None
    #: The file's metadata.
    metadata: Mapping[str, str] = field(default_factory=lambda: MappingProxyType({}))
    #: What made it, when a function of this package did.
    implementation: Implementation | None = None
    #: The messages of the program that made it.
    log: str = ""

    def __post_init__(self) -> None:
        data = np.asarray(self.data)
        if data.ndim == 1:
            data = data[:, None]
        if data.ndim != 2:
            raise ValueError(f"a metric has vertices and columns, not {data.ndim} dimensions")
        object.__setattr__(self, "data", _readonly(data, "f4"))
        names = tuple(self.names) or tuple(f"#{k + 1}" for k in range(data.shape[1]))
        if len(names) != data.shape[1]:
            raise ValueError(f"{len(names)} names for {data.shape[1]} columns")
        object.__setattr__(self, "names", names)

    @classmethod
    def load(cls, path: PathLike) -> Metric:
        """Reads a metric file."""
        arrays, metadata = _read(path)
        columns = [a.values.reshape(len(a.values), -1) for a in arrays]
        names = [a.metadata.get("Name", "") for a in arrays]
        if len(columns) == 1 and columns[0].shape[1] > 1:
            names = []
        names = [n or f"#{k + 1}" for k, n in enumerate(names)]
        data = np.concatenate(columns, axis=1) if columns else np.zeros((0, 0), "f4")
        return cls(data, tuple(names), metadata.get(_PRIMARY), MappingProxyType(metadata))

    def save(self, path: PathLike) -> None:
        """Writes a metric file (its name should end in ``.func.gii`` or ``.shape.gii``)."""
        metadata = {**self.metadata, **({_PRIMARY: self.structure} if self.structure else {})}
        arrays = [
            _Array("NIFTI_INTENT_NONE", c, {"Name": n})
            for c, n in zip(self.data.T, self.names, strict=True)
        ]
        _write(path, arrays, metadata)


@dataclass(frozen=True, eq=False)
class Surface:
    """A surface: ``coordinates`` has a row of x, y, z in millimetres for each vertex (float32,
    read-only), ``triangles`` three vertices, counted from 0, for each triangle (int32,
    read-only); ``structure`` the brain structure (``"CortexLeft"``, ``"CortexRight"``, ...)."""

    coordinates: np.ndarray
    triangles: np.ndarray
    structure: str | None = None
    #: The file's metadata.
    metadata: Mapping[str, str] = field(default_factory=lambda: MappingProxyType({}))
    #: What made it, when a function of this package did.
    implementation: Implementation | None = None
    #: The messages of the program that made it.
    log: str = ""

    def __post_init__(self) -> None:
        for name, dtype in (("coordinates", "f4"), ("triangles", "i4")):
            values = np.asarray(getattr(self, name))
            if values.ndim != 2 or values.shape[1] != 3:
                raise ValueError(f"{name} must have three columns, not the shape {values.shape}")
            object.__setattr__(self, name, _readonly(values, dtype))

    @classmethod
    def load(cls, path: PathLike) -> Surface:
        """Reads a surface file."""
        arrays, metadata = _read(path)
        by_intent = {a.intent: a for a in arrays}
        try:
            points = by_intent["NIFTI_INTENT_POINTSET"]
            triangles = by_intent["NIFTI_INTENT_TRIANGLE"]
        except KeyError:
            raise ValueError(f"{os.fspath(path)}: no surface (coordinates and triangles)") from None
        structure = points.metadata.get(_PRIMARY)
        return cls(points.values, triangles.values, structure, MappingProxyType(metadata))

    def save(self, path: PathLike) -> None:
        """Writes a surface file (its name should end in ``.surf.gii``)."""
        points = {_PRIMARY: self.structure} if self.structure else {}
        arrays = [
            _Array("NIFTI_INTENT_POINTSET", self.coordinates, points),
            _Array("NIFTI_INTENT_TRIANGLE", self.triangles, {}),
        ]
        _write(path, arrays, dict(self.metadata))


@dataclass(frozen=True, eq=False)
class Affine:
    """An affine transform from millimetres to millimetres: ``matrix`` has four rows of four numbers
    (float64, read-only), the last one 0 0 0 1."""

    matrix: np.ndarray
    #: What made it, when a function of this package did.
    implementation: Implementation | None = None
    #: The messages of the program that made it.
    log: str = ""

    def __post_init__(self) -> None:
        matrix = _readonly(self.matrix, "f8")
        if matrix.shape != (4, 4):
            raise ValueError(f"an affine has 4 x 4 numbers, not the shape {matrix.shape}")
        object.__setattr__(self, "matrix", matrix)


#: A metric given to a function: a file, a :class:`Metric`, or an array of vertices (and columns).
MetricLike = PathLike | Metric | np.ndarray
#: A surface given to a function: a file or a :class:`Surface`.
SurfaceLike = PathLike | Surface


@dataclass(frozen=True)
class _Array:
    intent: str
    values: np.ndarray
    metadata: dict[str, str]


def _metadata(element: ElementTree.Element) -> dict[str, str]:
    return {
        md.findtext("Name") or "": md.findtext("Value") or ""
        for md in element.iterfind("MetaData/MD")
    }


def _read(path: PathLike) -> tuple[list[_Array], dict[str, str]]:
    try:
        root = ElementTree.parse(os.fspath(path)).getroot()
    except ElementTree.ParseError as e:
        raise ValueError(f"{os.fspath(path)}: no valid GIFTI file: {e}") from None
    arrays = [_array(e, path) for e in root.iterfind("DataArray")]
    return arrays, _metadata(root)


def _array(element: ElementTree.Element, path: PathLike) -> _Array:
    a = element.attrib
    dtype = _TYPES.get(a["DataType"])
    if dtype is None:
        raise ValueError(f"{os.fspath(path)}: a GIFTI array cannot hold {a['DataType']}")
    dims = [int(a[f"Dim{i}"]) for i in range(int(a["Dimensionality"]))]
    text = element.findtext("Data") or ""
    stored = np.dtype(dtype).newbyteorder(">" if a["Endian"] == "BigEndian" else "<")
    if a["Encoding"] == "ASCII":
        values = np.array(text.split(), dtype=float).astype(dtype)
    elif a["Encoding"] == "ExternalFileBinary":
        external = os.path.join(os.path.dirname(os.fspath(path)), a["ExternalFileName"])
        values = np.fromfile(
            external, stored, int(np.prod(dims)), offset=int(a["ExternalFileOffset"])
        )
    else:
        data = base64.b64decode(text)
        values = np.frombuffer(
            zlib.decompress(data) if a["Encoding"] == "GZipBase64Binary" else data, stored
        )
    order = "F" if a["ArrayIndexingOrder"] == "ColumnMajorOrder" else "C"
    return _Array(a["Intent"], values.astype(dtype).reshape(dims, order=order), _metadata(element))


def _write(path: PathLike, arrays: Sequence[_Array], metadata: Mapping[str, str]) -> None:
    def meta(entries: Mapping[str, str]) -> str:
        rows = "".join(
            f"<MD><Name>{escape(k)}</Name><Value>{escape(v)}</Value></MD>"
            for k, v in entries.items()
        )
        return f"<MetaData>{rows}</MetaData>\n"

    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write('<?xml version="1.0" encoding="UTF-8"?>\n')
        f.write(f'<GIFTI Version="1.0" NumberOfDataArrays="{len(arrays)}">\n{meta(metadata)}')
        f.write("<LabelTable/>\n")
        for a in arrays:
            v = np.ascontiguousarray(a.values)
            dims = " ".join(f'Dim{i}="{n}"' for i, n in enumerate(v.shape))
            f.write(
                f'<DataArray Intent="{a.intent}" DataType="{_NAMES[v.dtype.str[1:]]}" '
                f'ArrayIndexingOrder="RowMajorOrder" Dimensionality="{v.ndim}" {dims} '
                'Encoding="GZipBase64Binary" Endian="LittleEndian" ExternalFileName="" '
                f'ExternalFileOffset="">\n{meta(a.metadata)}<Data>'
            )
            data = v.astype(v.dtype.newbyteorder("<")).tobytes()
            f.write(base64.b64encode(zlib.compress(data, 1)).decode("ascii"))
            f.write("</Data>\n</DataArray>\n")
        f.write("</GIFTI>\n")
