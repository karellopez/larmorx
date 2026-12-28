# SPDX-License-Identifier: Apache-2.0
"""GIFTI files (surfaces and values on their vertices) read and written with everything in them: metadata, coordinate
systems, label table. :mod:`larmorx.workbench` reads what its commands need; the pipeline changes a file FreeSurfer
or Workbench made and must keep the rest.

:func:`write` gives nibabel's bytes: ported from nibabel 5.4.2's ``gifti/gifti.py`` and ``gifti/parse_gifti_fast.py``
(MIT, the nibabel developers), what fMRIPrep's surface steps write with.
"""

from __future__ import annotations

import base64
import os
import sys
import zlib
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from xml.etree import ElementTree

import numpy as np

__all__ = ["Array", "CoordinateSystem", "Gifti", "Label", "read", "write"]

PathLike = str | os.PathLike[str]

_TYPES = {
    "NIFTI_TYPE_UINT8": "u1",
    "NIFTI_TYPE_INT32": "i4",
    "NIFTI_TYPE_FLOAT32": "f4",
}
_HEAD = b"""<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE GIFTI SYSTEM "http://www.nitrc.org/frs/download.php/115/gifti.dtd">
"""


@dataclass
class CoordinateSystem:
    """The space of a surface's points, the space ``matrix`` moves them to."""

    space: str = "NIFTI_XFORM_UNKNOWN"
    to: str = "NIFTI_XFORM_UNKNOWN"
    matrix: np.ndarray = field(default_factory=lambda: np.eye(4))


@dataclass
class Label:
    """An entry of a label table."""

    key: int
    name: str
    colour: Mapping[str, float]


@dataclass
class Array:
    """One data array: ``intent`` (``"NIFTI_INTENT_POINTSET"``), its values, and its metadata in
    their order. ``type``, ``order`` and ``encoding``: how the file holds it. An array without coordinates of
    its own gets the identity, as nibabel gives every one."""

    intent: str
    data: np.ndarray
    metadata: dict[str, str] = field(default_factory=dict)
    coordinates: CoordinateSystem = field(default_factory=CoordinateSystem)
    type: str = "NIFTI_TYPE_FLOAT32"
    order: str = "RowMajorOrder"
    encoding: str = "GZipBase64Binary"


@dataclass
class Gifti:
    """A GIFTI file."""

    arrays: list[Array]
    metadata: dict[str, str] = field(default_factory=dict)
    labels: Sequence[Label] = ()
    version: str = "1.0"

    def of(self, intent: str) -> Array:
        """The first array of ``intent`` (``"POINTSET"``, ``"TRIANGLE"``)."""
        for a in self.arrays:
            if a.intent == f"NIFTI_INTENT_{intent}":
                return a
        raise ValueError(f"the GIFTI file has no array of the intent {intent}")


# -- reading ------------------------------------------------------------------------------------


def _text(element: ElementTree.Element, name: str) -> str:
    return (element.findtext(name) or "").strip()


def _metadata(element: ElementTree.Element) -> dict[str, str]:
    return {_text(md, "Name"): _text(md, "Value") for md in element.iterfind("MetaData/MD")}


def _values(element: ElementTree.Element, path: Path) -> np.ndarray:
    a = element.attrib
    if a["DataType"] not in _TYPES:
        raise ValueError(f"{path}: a GIFTI array cannot hold {a['DataType']}")
    kind = np.dtype(_TYPES[a["DataType"]])
    stored = kind.newbyteorder(">" if a.get("Endian") == "BigEndian" else "<")
    shape = tuple(int(a[f"Dim{i}"]) for i in range(int(a["Dimensionality"])))
    text = element.findtext("Data") or ""
    if a["Encoding"] == "ASCII":
        values = np.array(text.split(), dtype=np.float64).astype(kind)
    elif a["Encoding"] == "ExternalFileBinary":
        beside = path.parent / a["ExternalFileName"]
        start = int(a.get("ExternalFileOffset") or 0)
        values = np.fromfile(beside, stored, int(np.prod(shape)), offset=start)
    else:
        raw = base64.b64decode(text)
        if a["Encoding"] == "GZipBase64Binary":
            raw = zlib.decompress(raw)
        values = np.frombuffer(raw, stored)
    order = "F" if a["ArrayIndexingOrder"] == "ColumnMajorOrder" else "C"
    return values.astype(kind).reshape(shape, order=order)


def _array(element: ElementTree.Element, path: Path) -> Array:
    system = element.find("CoordinateSystemTransformMatrix")
    coordinates = CoordinateSystem()
    if system is not None:
        rows = [line.split() for line in (system.findtext("MatrixData") or "").splitlines()]
        coordinates = CoordinateSystem(
            _text(system, "DataSpace"),
            _text(system, "TransformedSpace"),
            np.array([r for r in rows if r], dtype=np.float64).reshape(-1, 4),
        )
    a = element.attrib
    return Array(
        a["Intent"],
        _values(element, path),
        _metadata(element),
        coordinates,
        a["DataType"],
        a["ArrayIndexingOrder"],
        a["Encoding"],
    )


def read(path: PathLike) -> Gifti:
    """A GIFTI file, whole."""
    p = Path(path)
    try:
        root = ElementTree.parse(p).getroot()
    except ElementTree.ParseError as exc:
        raise ValueError(f"{p}: not a GIFTI file ({exc})") from exc
    labels = [
        Label(
            int(e.get("Key", e.get("Index", 0))),
            (e.text or "").strip(),
            {k: float(e.attrib[k]) for k in ("Red", "Green", "Blue", "Alpha") if k in e.attrib},
        )
        for e in root.iterfind("LabelTable/Label")
    ]
    return Gifti(
        [_array(e, p) for e in root.iterfind("DataArray")],
        _metadata(root),
        labels,
        root.get("Version", "1.0"),
    )


# -- writing ------------------------------------------------------------------------------------


def _add_metadata(parent: ElementTree.Element, entries: Mapping[str, str]) -> None:
    metadata = ElementTree.SubElement(parent, "MetaData")
    for name, value in entries.items():
        md = ElementTree.SubElement(metadata, "MD")
        ElementTree.SubElement(md, "Name").text = str(name)
        ElementTree.SubElement(md, "Value").text = str(value)


def _add_array(parent: ElementTree.Element, a: Array) -> None:
    values = np.asanyarray(a.data, _TYPES[a.type])
    if a.encoding not in ("GZipBase64Binary", "Base64Binary"):
        raise ValueError(f"a GIFTI array is written as GZipBase64Binary, not {a.encoding}")
    words = {
        "Intent": a.intent,
        "DataType": a.type,
        "ArrayIndexingOrder": a.order,
        "Dimensionality": str(values.ndim),
        "Encoding": a.encoding,
        "Endian": "LittleEndian" if sys.byteorder == "little" else "BigEndian",
        "ExternalFileName": "",
        "ExternalFileOffset": "0",
    }
    words |= {f"Dim{i}": str(n) for i, n in enumerate(values.shape)}
    element = ElementTree.SubElement(parent, "DataArray", words)
    _add_metadata(element, a.metadata)
    system = ElementTree.SubElement(element, "CoordinateSystemTransformMatrix")
    ElementTree.SubElement(system, "DataSpace").text = a.coordinates.space
    ElementTree.SubElement(system, "TransformedSpace").text = a.coordinates.to
    ElementTree.SubElement(system, "MatrixData").text = "\n".join(
        " ".join(f"{v:10.6f}" for v in row) for row in a.coordinates.matrix
    )
    raw = values.tobytes("F" if a.order == "ColumnMajorOrder" else "C")
    if a.encoding == "GZipBase64Binary":
        raw = zlib.compress(raw)
    ElementTree.SubElement(element, "Data").text = base64.b64encode(raw).decode("ascii")


def write(gifti: Gifti, path: PathLike) -> Path:
    """``gifti`` as a file, nibabel's byte for byte."""
    root = ElementTree.Element(
        "GIFTI", {"Version": gifti.version, "NumberOfDataArrays": str(len(gifti.arrays))}
    )
    _add_metadata(root, gifti.metadata)
    table = ElementTree.SubElement(root, "LabelTable")
    for label in gifti.labels:
        element = ElementTree.SubElement(table, "Label", {"Key": str(label.key)})
        element.text = label.name
        element.attrib.update({k: str(v) for k, v in label.colour.items()})
    for a in gifti.arrays:
        _add_array(root, a)
    p = Path(path)
    p.write_bytes(_HEAD + ElementTree.tostring(root, "utf-8"))
    return p
