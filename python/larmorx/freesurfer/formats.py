# SPDX-License-Identifier: Apache-2.0
"""What FreeSurfer's programs read and write beside volumes, as Python objects: surfaces, one value a
vertex, tables of statistics.

The formats are FreeSurfer's public ones, big-endian: a surface of triangles (three bytes ``ff ff fe``,
a line that says who made it, an empty line, the counts, the vertices' coordinates, the triangles, then
tags), a file of values (``ff ff ff``, three counts, 32-bit numbers) and the text tables of recon-all's
``stats`` folder, which say themselves what they hold.
"""

from __future__ import annotations

import os
import struct
from dataclasses import dataclass, field
from pathlib import Path
from typing import NamedTuple

import numpy as np

__all__ = [
    "Measure",
    "StatsTable",
    "Surface",
    "hemisphere_of",
    "read_stats",
    "read_surface",
    "read_values",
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


def read_surface(path: str | os.PathLike[str]) -> Surface:
    """Reads a surface of triangles, FreeSurfer's own format."""
    content = Path(path).read_bytes()
    if not content.startswith(_TRIANGLES):
        raise ValueError(f"{os.fspath(path)} is not a surface of triangles in FreeSurfer's format")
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
