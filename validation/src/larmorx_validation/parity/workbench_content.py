# SPDX-License-Identifier: Apache-2.0
"""What ``wb_command``'s files and messages hold, for judging a clean room by value (``workbench_values.py``):
GIFTI files and Caret's extension as XML content, arrays and volumes as numbers, a text's messages. Open to clean-room
implementers: it is written from ``specs/wb-command.md``."""

from __future__ import annotations

import base64
import gzip
import re
import struct
import xml.etree.ElementTree as ET
import zlib
from dataclasses import dataclass, field

import numpy as np

_TYPES = {"NIFTI_TYPE_FLOAT32": "f4", "NIFTI_TYPE_INT32": "i4", "NIFTI_TYPE_UINT8": "u1"}
#: Metadata that names the program, the folder or the time: only whether they are there counts.
_OWN = {"ProgramProvenance", "WorkingDirectory"}
#: Metadata that holds XML.
_XML = {"PaletteColorMapping", "CaretHierarchy"}
_LEVELS = "SEVERE|WARNING|Info|Config|Fine|Finer|Finest|ERROR"


def numbers(text: str | None) -> list[float] | None:
    """The numbers a text consists of (``None``: it holds something else, or nothing)."""
    try:
        return [float(w) for w in (text or "").replace(",", " ").split()] or None
    except ValueError:
        return None


def _near(a: float, b: float) -> bool:
    # (texts have six decimals or six digits)
    return a == b or (a != a and b != b) or abs(a - b) <= max(2e-6, 1e-5 * abs(b))


def _texts(a: str | None, b: str | None) -> bool:
    if a == b:
        return True
    x, y = numbers(a), numbers(b)
    return bool(x and y) and len(x) == len(y) and all(map(_near, x, y))


def _entries(node: ET.Element, program: str) -> dict[str, str]:
    """A ``MetaData``'s entries."""
    found = {}
    for md in node.iter("MD"):
        name, value = (md.findtext(k) or "" for k in ("Name", "Value"))
        found[name] = "" if name in _OWN else value.replace(program, "wb_command") if program else value  # fmt: skip
    return found


def unlike(a: ET.Element, b: ET.Element, programs: tuple[str, str] = ("", "")) -> str:
    """Where two elements differ as XML content (empty: nowhere): names, attributes, texts (numbers by value), and
    what is in them; metadata by name, arrays' ``Data`` and ``Date`` left out."""
    if a.tag != b.tag:
        return f"<{a.tag}> / <{b.tag}>"
    if a.tag in ("Data", "Date"):
        return ""
    if sorted(a.attrib) != sorted(b.attrib) or not all(_texts(a.attrib[k], v) for k, v in b.attrib.items()):  # fmt: skip
        return f"<{a.tag}>'s attributes {a.attrib} / {b.attrib}"
    if a.tag == "MetaData":
        x, y = _entries(a, programs[0]), _entries(b, programs[1])
        if list(x) != list(y):
            return f"metadata {sorted(x)} / {sorted(y)}"
        for name in y:
            if x[name] == y[name]:
                continue
            if name in _XML and (p := tree(x[name])) is not None and (q := tree(y[name])) is not None:  # fmt: skip
                if not (why := unlike(p, q)):
                    continue
                return f"metadata {name}: {why}"
            return f"metadata {name}: {x[name][:200]!r} / {y[name][:200]!r}"
        return ""
    if len(a) != len(b):
        return f"<{a.tag}> holds {[c.tag for c in a]} / {[c.tag for c in b]}"
    if not len(b) and not _texts(a.text, b.text):
        return f"<{a.tag}> {(a.text or '')[:200]!r} / {(b.text or '')[:200]!r}"
    return next((why for c, d in zip(a, b, strict=True) if (why := unlike(c, d, programs))), "")


def tree(content: str | bytes) -> ET.Element | None:
    """The XML content of a text (``None``: it has none)."""
    try:
        return ET.fromstring(content)
    except (ET.ParseError, ValueError, LookupError):
        return None


def values_of(node: ET.Element) -> np.ndarray:
    """A ``DataArray``'s values, in rows."""
    kind = np.dtype(_TYPES.get(node.get("DataType", ""), "f4"))
    dims = [int(node.get(f"Dim{i}", "1")) for i in range(int(node.get("Dimensionality", "1")))]
    data = node.findtext("Data") or ""
    how = node.get("Encoding")
    if how == "ASCII":
        found = np.array(data.split()[: int(np.prod(dims))], dtype=float).astype(kind)
    else:
        content = base64.b64decode(re.sub(r"\s", "", data))
        if how == "GZipBase64Binary":
            content = zlib.decompress(content)
        order = ">" if node.get("Endian") == "BigEndian" else "<"
        found = np.frombuffer(content, kind.newbyteorder(order), count=int(np.prod(dims)))
    if node.get("ArrayIndexingOrder") == "ColumnMajorOrder":
        return found.reshape(dims[::-1]).T
    return found.reshape(dims)


@dataclass
class Gifti:
    """A GIFTI file."""

    root: ET.Element
    arrays: list[np.ndarray] = field(default_factory=list)

    @classmethod
    def of(cls, content: bytes) -> Gifti | None:
        """The file ``content`` holds (``None``: it is none)."""
        if b"<GIFTI" not in content or (root := tree(content)) is None:
            return None
        return cls(root, [values_of(n) for n in root.iter("DataArray")])

    def names(self) -> list[str]:
        """The arrays' names (``#1`` for one without)."""
        found = []
        for i, n in enumerate(self.root.iter("DataArray")):
            m = n.find("MetaData")
            found.append((_entries(m, "") if m is not None else {}).get("Name") or f"#{i + 1}")
        return found

    def columns(self) -> np.ndarray:
        """A metric's values, vertices by columns."""
        if not self.arrays:
            return np.zeros((0, 0), np.float32)
        if len(self.arrays) == 1 and self.arrays[0].ndim == 2:
            return self.arrays[0].astype(np.float32)
        return np.stack([a.reshape(len(a)) for a in self.arrays], 1).astype(np.float32)

    def surface(self) -> tuple[np.ndarray, np.ndarray]:
        """A surface's coordinates and triangles."""
        found = {n.get("Intent", "")[13:]: a for n, a in zip(self.root.iter("DataArray"), self.arrays, strict=True)}  # fmt: skip
        return found["POINTSET"].astype(np.float32), found["TRIANGLE"].astype(np.int64)

    def column(self, text: str) -> int:
        """The column a text names: a number from 1, or a name."""
        return int(text) - 1 if re.fullmatch(r"[+-]?\d+", text) else self.names().index(text)


_KINDS = {2: "u1", 4: "i2", 8: "i4", 16: "f4", 32: "c8", 64: "f8", 128: "3u1", 256: "i1", 512: "u2", 768: "u4",
          1024: "i8", 1280: "u8", 1536: "f16", 1792: "c16", 2048: "c32", 2304: "4u1"}  # fmt: skip
_HEAD = {
    348: ("dim_info:39:B dim:40:8h intent:56:3f intent_code:68:h datatype:70:h bitpix:72:h pixdim:76:8f vox_offset:108:f scl_slope:112:f scl_inter:116:f xyzt:123:B "
          "cal:124:4f descrip:148:80s aux:228:24s codes:252:2h quatern:256:6f srow:280:12f name:328:16s magic:344:4s"),
    540: ("magic:4:8s datatype:12:h bitpix:14:h dim:16:8q intent:80:3d pixdim:104:8d vox_offset:168:q scl_slope:176:d scl_inter:184:d cal:192:4d "
          "descrip:240:80s aux:320:24s codes:344:2i quatern:352:6d srow:400:12d xyzt:500:i intent_code:504:i name:508:16s dim_info:524:B"),
}  # fmt: skip


@dataclass
class Volume:
    """A NIfTI volume: its header's fields, the matrix from indices to millimetres, Caret's extension, and its values
    by the three indices, then maps, then components."""

    header: dict[str, tuple]
    extension: ET.Element | None
    raw: np.ndarray

    @classmethod
    def of(cls, content: bytes) -> Volume | None:
        """The volume ``content`` holds, compressed or not (``None``: it is none)."""
        if content[:2] == b"\x1f\x8b":
            try:
                content = gzip.decompress(content)
            except (OSError, EOFError, zlib.error):
                return None
        order = next((e for e in "<>" if len(content) > 348 and struct.unpack(e + "i", content[:4])[0] in _HEAD), "")  # fmt: skip
        if not order:
            return None
        size = struct.unpack(order + "i", content[:4])[0]
        header = {}
        for word in _HEAD[size].split():
            name, at, form = word.split(":")
            header[name] = struct.unpack_from(order + form, content, int(at))
        start = int(header["vox_offset"][0])
        kind = np.dtype(_KINDS[header["datatype"][0]]).newbyteorder(order)
        dims = [max(int(n), 1) for n in header["dim"][1 : 1 + header["dim"][0]]]
        dims += [1] * (4 - len(dims))
        count = int(np.prod(dims))
        body = content[start:]
        have = min(count, len(body) // kind.itemsize)
        flat = np.frombuffer(body, kind, count=have)
        if have < count:
            flat = np.concatenate([flat, np.zeros((count - have, *flat.shape[1:]), kind)])
        if flat.dtype.kind == "c":
            flat = np.stack([flat.real, flat.imag], -1)
        flat = flat.reshape(count, -1)
        shape = (*dims[:3], int(np.prod(dims[3:])))
        raw = np.stack([f.reshape(shape, order="F") for f in flat.T], -1)
        text = None
        if content[size : size + 1] == b"\1" and struct.unpack_from(order + "i", content, size + 8)[0] == 30:  # fmt: skip
            length = struct.unpack_from(order + "i", content, size + 4)[0]
            text = tree(content[size + 12 : size + 4 + length].split(b"\0")[0])
        return cls(header, text, raw)

    @property
    def step(self) -> float:
        """From one number that can be stored to the next, for a whole-number type (else 0)."""
        whole = self.raw.dtype.kind in "iu"
        return abs(self.header["scl_slope"][0] or 1.0) if whole else 0.0

    def values(self) -> np.ndarray:
        """The scaled values, in double precision."""
        slope, inter = self.header["scl_slope"][0], self.header["scl_inter"][0]
        found = self.raw.astype(float)
        if slope and np.isfinite(slope) and np.isfinite(inter) and self.header["datatype"][0] != 128:  # fmt: skip
            found = found * slope + inter
        return found

    def matrix(self) -> np.ndarray:
        """From indices to millimetres."""
        h = self.header
        form = np.eye(4)
        if h["codes"][1]:
            form[:3] = np.reshape(h["srow"], (3, 4))
        elif h["codes"][0]:
            b, c, d, *offset = h["quatern"]
            a = np.sqrt(max(1 - b * b - c * c - d * d, 0))
            turn = np.array([[a * a + b * b - c * c - d * d, 2 * (b * c - a * d), 2 * (b * d + a * c)],
                             [2 * (b * c + a * d), a * a + c * c - b * b - d * d, 2 * (c * d - a * b)],
                             [2 * (b * d - a * c), 2 * (c * d + a * b), a * a + d * d - b * b - c * c]])  # fmt: skip
            sizes = np.array(h["pixdim"][1:4]) * [1, 1, -1 if h["pixdim"][0] < 0 else 1]
            form[:3, :3], form[:3, 3] = turn * sizes, offset
        else:
            form[:3, :3] = np.diag(h["pixdim"][1:4])
        form[:3] *= {1: 1000.0, 3: 0.001}.get(h["xyzt"][0] & 7, 1.0)
        return form


def unlike_volumes(a: Volume, b: Volume, programs: tuple[str, str]) -> str:
    """Where two volumes differ but in their values (empty: nowhere)."""
    for name, y in b.header.items():
        x = a.header[name]
        if name == "vox_offset" or x == y:
            continue
        scale = max((abs(v) for v in y if isinstance(v, float)), default=0.0)
        if not all(p == q or (isinstance(q, float) and ((p != p and q != q) or abs(p - q) <= 1e-6 * scale)) for p, q in zip(x, y, strict=True)):  # fmt: skip
            return f"the header's {name}: {x} / {y}"
    if (a.extension is None) != (b.extension is None):
        return "Caret's extension is in one of the two"
    if a.extension is not None and b.extension is not None and (why := unlike(a.extension, b.extension, programs)):  # fmt: skip
        return f"the extension: {why}"
    return "" if a.raw.shape == b.raw.shape else f"dimensions {a.raw.shape} / {b.raw.shape}"


def messages(text: str) -> list[tuple[str, str]]:
    """What a run says on standard error, each message by its level and what of it is compared: the first line; of an
    error about a file, the file and the first line below it."""
    # (what stands before an error's own text is the command line)
    text = re.sub(r"(?s)\nWhile running:\n.*?(?=\nERROR: )", "", text)
    parts = re.split(rf"(?m)^({_LEVELS}): ", text)
    found = [("", line) for line in parts[0].splitlines() if line]
    for level, said in zip(parts[1::2], parts[2::2], strict=True):
        lines = said.strip("\n").split("\n")
        keep = lines[:1]
        if lines[0].startswith("NAME OF FILE"):
            keep = next((lines[: i + 1] for i, x in enumerate(lines) if x.startswith("   ")), lines)
        found.append((level, "\n".join(keep)))
    return found
