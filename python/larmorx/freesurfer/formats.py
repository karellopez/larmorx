# SPDX-License-Identifier: Apache-2.0
"""What FreeSurfer's programs read and write beside volumes, as Python objects: surfaces, one value a
vertex, labels, annotations, tables of statistics.

The formats are FreeSurfer's public ones, big-endian: a surface of triangles (three bytes ``ff ff fe``,
a line that says who made it, an empty line, the counts, the vertices' coordinates, the triangles, then
tags), a file of values (``ff ff ff``, three counts, 32-bit numbers), an annotation (a colour's number a
vertex, then the table of names and colours); the texts are labels (a vertex a line) and the tables of
recon-all's ``stats`` folder, which say themselves what they hold. Surfaces are read from GIFTI too.
"""

from __future__ import annotations

import base64
import os
import struct
import zlib
from dataclasses import dataclass, field
from pathlib import Path
from typing import NamedTuple
from xml.etree import ElementTree

import numpy as np

from larmorx.io import mgh

__all__ = [
    "Annotation",
    "Label",
    "Measure",
    "StatsTable",
    "Surface",
    "hemisphere_of",
    "read_annotation",
    "read_label",
    "read_overlay",
    "read_stats",
    "read_surface",
    "read_values",
    "write_annotation",
    "write_label",
    "write_overlay",
    "write_surface",
    "write_values",
]

_TRIANGLES = b"\xff\xff\xfe"
_VALUES = b"\xff\xff\xff"


def hemisphere_of(name: str | os.PathLike[str]) -> str | None:
    """``"lh"`` or ``"rh"`` for a file named as FreeSurfer's are (``lh.white``), else ``None``."""
    base = os.path.basename(os.fspath(name))
    return base[:2] if base[:3] in ("lh.", "rh.") else None


@dataclass(frozen=True, eq=False)
class Surface:
    """A surface of triangles.

    Attributes
    ----------
    vertices
        ``(n, 3)``, float32: the coordinates of FreeSurfer's surface space (mm).
    faces
        ``(m, 3)``, int32: each triangle's vertices, from 0.
    hemisphere
        ``"lh"``, ``"rh"`` or ``None``; FreeSurfer's programs read it from the file's name.
    created
        The file's first line: who made it, and when.
    tags
        What follows the triangles in the file (the volume it was made from, the commands that made
        it), kept as it is, so that a surface written again is the same file.
    """

    vertices: np.ndarray
    faces: np.ndarray
    hemisphere: str | None = None
    created: str = "created by larmorx"
    tags: bytes = field(default=b"", repr=False)


def is_of_triangles(path: str | os.PathLike[str]) -> bool:
    """Whether a file begins as FreeSurfer's surfaces of triangles do."""
    with open(path, "rb") as f:
        return f.read(len(_TRIANGLES)) == _TRIANGLES


#: The types and the encodings of a GIFTI file's arrays.
_GIFTI_TYPES = {"NIFTI_TYPE_FLOAT32": "f4", "NIFTI_TYPE_INT32": "i4", "NIFTI_TYPE_UINT8": "u1"}


def _gifti_array(element: ElementTree.Element, where: str) -> np.ndarray:
    """A ``DataArray`` of a GIFTI file (www.nitrc.org/projects/gifti, version 1.0)."""
    said = element.attrib
    kind = _GIFTI_TYPES.get(said.get("DataType", ""))
    encoding = said.get("Encoding", "")
    text = element.findtext("Data") or ""
    shape = [int(said[f"Dim{i}"]) for i in range(int(said.get("Dimensionality", "1")))]
    if kind is None or encoding not in ("ASCII", "Base64Binary", "GZipBase64Binary"):
        raise ValueError(f"{where}: an array of {said.get('DataType')}, {encoding}, is not read")
    if encoding == "ASCII":
        flat = np.array(text.split(), dtype=kind)
    else:
        content = base64.b64decode(text)
        if encoding == "GZipBase64Binary":
            content = zlib.decompress(content)
        order = "<" if said.get("Endian") == "LittleEndian" else ">"
        flat = np.frombuffer(content, order + kind).astype(kind)
    if flat.size != np.prod(shape):
        raise ValueError(f"{where}: an array of {flat.size} values where {shape} are named")
    rows = said.get("ArrayIndexingOrder") != "ColumnMajorOrder"
    return flat.reshape(shape, order="C" if rows else "F")


def _read_gifti(path: str | os.PathLike[str]) -> Surface:
    """A surface of a GIFTI file: its points and triangles as they stand there."""
    where = os.fspath(path)
    try:
        root = ElementTree.parse(where).getroot()
    except ElementTree.ParseError as e:
        raise ValueError(f"{where} is not a GIFTI file: {e}") from None
    found = {}
    for name in ("POINTSET", "TRIANGLE"):
        arrays = [a for a in root.iter("DataArray") if a.get("Intent") == f"NIFTI_INTENT_{name}"]
        if len(arrays) != 1:
            raise ValueError(f"{where}: {len(arrays)} arrays of the intent {name}, not one")
        found[name] = arrays[0]
    said = {md.findtext("Name"): md.findtext("Value") for md in root.iter("MD")}
    side = {"CortexLeft": "lh", "CortexRight": "rh"}.get(
        (said.get("AnatomicalStructurePrimary") or "").strip()
    )
    vertices, faces = (_gifti_array(a, where) for a in found.values())
    return Surface(vertices.astype(np.float32), faces.astype(np.int32), side or hemisphere_of(path))


def read_surface(path: str | os.PathLike[str]) -> Surface:
    """Reads a surface of triangles: FreeSurfer's own format, or GIFTI (``.gii``), whose coordinates are
    given as they stand in the file."""
    if os.fspath(path).lower().endswith(".gii"):
        return _read_gifti(path)
    content = Path(path).read_bytes()
    if not content.startswith(_TRIANGLES):
        raise ValueError(
            f"{os.fspath(path)} is not a surface of triangles in FreeSurfer's format "
            "(lx.freesurfer.mris_convert makes a GIFTI file of other formats)"
        )
    line = content.index(b"\n", 3)
    start = content.index(b"\n", line + 1) + 1
    n, m = struct.unpack_from(">2i", content, start)
    start += 8
    vertices = np.frombuffer(content, ">f4", 3 * n, start).astype(np.float32).reshape(n, 3)
    start += 12 * n
    faces = np.frombuffer(content, ">i4", 3 * m, start).astype(np.int32).reshape(m, 3)
    created = content[3:line].decode("utf-8", "replace")
    return Surface(vertices, faces, hemisphere_of(path), created, content[start + 12 * m :])


def write_surface(surface: Surface, path: str | os.PathLike[str]) -> None:
    """Writes a surface of triangles, FreeSurfer's own format."""
    vertices = np.asarray(surface.vertices, dtype=">f4")
    faces = np.asarray(surface.faces, dtype=">i4")
    for name, a in (("vertices", vertices), ("faces", faces)):
        if a.ndim != 2 or a.shape[1] != 3:
            raise ValueError(f"a surface's {name} are an array (n, 3), not of the shape {a.shape}")
    if faces.size and not (faces.min() >= 0 and faces.max() < len(vertices)):
        raise ValueError(f"a triangle names a vertex that is not one of the {len(vertices)}")
    created = surface.created.replace("\n", " ").encode("utf-8")
    with open(path, "wb") as f:
        f.write(_TRIANGLES + created + b"\n\n" + struct.pack(">2i", len(vertices), len(faces)))
        f.write(vertices.tobytes())
        f.write(faces.tobytes())
        f.write(surface.tags)


def read_values(path: str | os.PathLike[str]) -> np.ndarray:
    """Reads one value a vertex (``lh.sulc``, ``lh.thickness``): float32."""
    content = Path(path).read_bytes()
    if not content.startswith(_VALUES):
        raise ValueError(f"{os.fspath(path)} is not a file of values in FreeSurfer's format")
    n, _, each = struct.unpack_from(">3i", content, 3)
    values = np.frombuffer(content, ">f4", n * each, 15).astype(np.float32)
    return values if each == 1 else values.reshape(n, each)


def write_values(values: np.ndarray, path: str | os.PathLike[str], faces: int = 0) -> None:
    """Writes one value a vertex; ``faces`` is the surface's number of triangles, which the format
    holds and FreeSurfer's programs do not ask for."""
    data = np.asarray(values, dtype=">f4")
    if data.ndim != 1:
        raise ValueError(f"one value a vertex is an array (n,), not of the shape {data.shape}")
    with open(path, "wb") as f:
        f.write(_VALUES + struct.pack(">3i", len(data), int(faces), 1) + data.tobytes())


@dataclass(frozen=True, eq=False)
class Label:
    """Some of a surface's vertices.

    Attributes
    ----------
    vertices
        ``(n,)``, int32: the vertices' numbers, from 0 (-1 for a point that is no vertex).
    positions
        ``(n, 3)``, float64: their coordinates; 0 where only the numbers are known.
    values
        ``(n,)``, float64: a value of each (a probability in recon-all's own labels), else 0.
    head
        The file's first line, which names the subject.
    """

    vertices: np.ndarray
    positions: np.ndarray | None = None
    values: np.ndarray | None = None
    head: str = "#!ascii label  , from subject  vox2ras=TkReg"


def read_label(path: str | os.PathLike[str]) -> Label:
    """Reads a label (``lh.cortex.label``)."""
    lines = Path(path).read_text(encoding="utf-8", errors="replace").splitlines()
    head = lines.pop(0) if lines and lines[0].startswith("#") else ""
    rows = [line.split() for line in lines if line.strip()]
    if not rows or len(rows[0]) != 1 or len(rows) - 1 < int(rows[0][0]):
        raise ValueError(f"{os.fspath(path)} is not a label in FreeSurfer's format")
    points = np.array(rows[1 : int(rows[0][0]) + 1], dtype=float).reshape(-1, 5)
    return Label(points[:, 0].astype(np.int32), points[:, 1:4], points[:, 4], head)


def write_label(label: Label, path: str | os.PathLike[str]) -> None:
    """Writes a label."""
    vertices = np.asarray(label.vertices)
    n = len(vertices)
    if vertices.ndim != 1 or vertices.dtype.kind not in "iu":
        raise ValueError("a label's vertices are an array (n,) of whole numbers")
    positions = np.zeros((n, 3)) if label.positions is None else np.asarray(label.positions)
    values = np.zeros(n) if label.values is None else np.asarray(label.values)
    if positions.shape != (n, 3) or values.shape != (n,):
        raise ValueError(f"a label of {n} vertices has as many positions (n, 3) and values (n,)")
    lines = [label.head or "#!ascii label", str(n)]
    for v, (x, y, z), value in zip(vertices, positions, values, strict=True):
        lines.append(f"{v}  {x:.3f}  {y:.3f}  {z:.3f} {value:.10f}")
    Path(path).write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")


@dataclass(frozen=True, eq=False)
class Annotation:
    """The region of each vertex of a surface.

    Attributes
    ----------
    regions
        ``(n,)``, int32: the number of each vertex's region, -1 for none.
    names
        The regions' names by their numbers.
    colors
        Their colours by their numbers: red, green, blue, and a fourth number that is 0.
    """

    regions: np.ndarray
    names: dict[int, str]
    colors: dict[int, tuple[int, int, int, int]] = field(repr=False)


def _code(color: tuple[int, int, int, int]) -> int:
    """A colour as an annotation holds it at each vertex."""
    r, g, b, t = color
    return r + (g << 8) + (b << 16) + (t << 24)


def read_annotation(path: str | os.PathLike[str]) -> Annotation:
    """Reads an annotation with its table of names and colours (``lh.aparc.annot``)."""
    content = Path(path).read_bytes()
    wrong = ValueError(f"{os.fspath(path)} is not an annotation with a table of its regions")
    at = 0

    def numbers(k: int) -> tuple[int, ...]:
        nonlocal at
        at += 4 * k
        if k < 0 or at > len(content):
            raise wrong
        return struct.unpack_from(f">{k}i", content, at - 4 * k)

    def text() -> str:
        nonlocal at
        (k,) = numbers(1)
        at += k
        if k < 0 or at > len(content):
            raise wrong
        return content[at - k : at].split(b"\0")[0].decode("utf-8", "replace")

    (n,) = numbers(1)
    pairs = np.array(numbers(2 * n), dtype=np.int64).reshape(n, 2)
    names: dict[int, str] = {}
    colors: dict[int, tuple[int, int, int, int]] = {}
    if at == len(content) or numbers(1) != (1,):
        raise wrong
    (count,) = numbers(1)
    if count > 0:  # the older table: its regions in order
        text()
        for k in range(count):
            names[k] = text()
            colors[k] = numbers(4)  # type: ignore[assignment]
    else:
        if count != -2:
            raise wrong
        numbers(1)
        text()
        for _ in range(numbers(1)[0]):
            (k,) = numbers(1)
            names[k] = text()
            colors[k] = numbers(4)  # type: ignore[assignment]
    regions = np.full(n, -1, dtype=np.int32)
    codes = np.zeros(n, dtype=np.int64)
    if n and not (pairs[:, 0].min() >= 0 and pairs[:, 0].max() < n):
        raise wrong
    codes[pairs[:, 0]] = pairs[:, 1]
    for k in reversed(names):  # (of two regions of one colour the first counts)
        regions[codes == _code(colors[k])] = k
    return Annotation(regions, names, colors)


def write_annotation(annotation: Annotation, path: str | os.PathLike[str]) -> None:
    """Writes an annotation with its table of names and colours."""
    regions = np.asarray(annotation.regions)
    if regions.ndim != 1 or regions.dtype.kind not in "iu":
        raise ValueError("an annotation's regions are an array (n,) of whole numbers")
    if annotation.names.keys() != annotation.colors.keys():
        raise ValueError("an annotation has a colour for every name")
    unknown = set(np.unique(regions).tolist()) - {-1, *annotation.names}
    if unknown:
        raise ValueError(f"regions without a name: {sorted(unknown)[:10]}")
    pairs = np.zeros((len(regions), 2), dtype=">i4")
    pairs[:, 0] = np.arange(len(regions))
    for k, color in annotation.colors.items():
        pairs[regions == k, 1] = _code(color)

    def text(s: str) -> bytes:
        b = s.encode("utf-8") + b"\0"
        return struct.pack(">i", len(b)) + b

    table = struct.pack(">3i", 1, -2, max(annotation.names, default=-1) + 1) + text("larmorx")
    table += struct.pack(">i", len(annotation.names))
    for k, name in annotation.names.items():
        table += struct.pack(">i", k) + text(name) + struct.pack(">4i", *annotation.colors[k])
    Path(path).write_bytes(struct.pack(">i", len(regions)) + pairs.tobytes() + table)


def read_overlay(path: str | os.PathLike[str]) -> np.ndarray:
    """Reads what a program wrote for a surface's vertices, one number or several: ``(n,)``, or
    ``(n, frames)``; from a volume with a voxel a vertex, or a file of :func:`read_values`."""
    if not mgh.is_mgh(path):
        return read_values(path)
    data = np.asarray(mgh.read_mgh(path).data)
    if data.ndim == 3:
        return data.reshape(-1, order="F")
    return data.reshape(-1, data.shape[3], order="F")


def write_overlay(values: np.ndarray, path: str | os.PathLike[str]) -> None:
    """Writes numbers of a surface's vertices, ``(n,)`` or ``(n, frames)``, as a volume of one row."""
    data = np.asarray(values)
    if data.ndim not in (1, 2) or 0 in data.shape:
        raise ValueError(
            f"values of vertices are (n,) or (n, frames), not of the shape {data.shape}"
        )
    mgh.write_mgh((data.reshape(len(data), 1, 1, -1), np.eye(4)), path)


class Measure(NamedTuple):
    """A number of a table's head: its ``value``, ``unit`` and what it is (``name``)."""

    value: float
    unit: str
    name: str


@dataclass(frozen=True, eq=False)
class StatsTable:
    """A table of recon-all's ``stats`` folder.

    Attributes
    ----------
    columns
        The table's columns by their names, a row for each structure: arrays of numbers, the
        structures' names an array of text.
    measures
        The numbers of the table's head by their short names (``"BrainSegVol"``).
    head
        The whole head, as it is in the file.
    """

    columns: dict[str, np.ndarray]
    measures: dict[str, Measure]
    head: str = field(repr=False)

    @property
    def rows(self) -> list[dict[str, float | int | str]]:
        """The table's rows, each ``{column: value}``."""
        names = list(self.columns)
        values = [c.tolist() for c in self.columns.values()]
        return [dict(zip(names, row, strict=True)) for row in zip(*values, strict=True)]


def _column(words: list[str]) -> np.ndarray:
    for kind in (np.int64, np.float64):
        try:
            return np.array(words, dtype=kind)
        except (ValueError, OverflowError):
            continue
    return np.array(words, dtype=str)


def read_stats(path: str | os.PathLike[str]) -> StatsTable:
    """Reads a table of statistics (``lh.aparc.stats``, ``aseg.stats``)."""
    head, rows, names, measures = [], [], [], {}
    for line in Path(path).read_text(encoding="utf-8", errors="replace").splitlines():
        if not line.startswith("#"):
            if line.strip():
                rows.append(line.split())
            continue
        head.append(line)
        words = line[1:].split(None, 1)
        if len(words) == 2 and words[0] == "ColHeaders":
            names = words[1].split()
        elif len(words) == 2 and words[0] == "Measure":
            # Measure <structure>, <short name>, <name>, <value>, <unit>
            parts = [p.strip() for p in words[1].split(",")]
            if len(parts) >= 5:
                measures[parts[1]] = Measure(float(parts[-2]), parts[-1], ", ".join(parts[2:-2]))
    if any(len(r) != len(names) for r in rows):
        raise ValueError(f"{os.fspath(path)}: a row has not the {len(names)} columns of its head")
    columns = {n: _column([r[k] for r in rows]) for k, n in enumerate(names)}
    return StatsTable(columns, measures, "\n".join(head))
