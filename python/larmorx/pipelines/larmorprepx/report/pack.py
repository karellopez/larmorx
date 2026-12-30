# SPDX-License-Identifier: Apache-2.0
"""Images, surfaces and series as text inside one HTML file.

An array becomes bytes that compress well (differences of neighbours, one byte plane after the other), those are compressed (zlib)
and written in base64; the page's ``core.js`` turns them back into the same numbers. Nothing is lost here: where something is
rounded, it is before, by the caller, and the page says how.
"""

from __future__ import annotations

import base64
import zlib
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from typing import Any

import numpy as np

from larmorx.pipelines.larmorprepx.report.grids import Grid, apply

__all__ = ["Blobs", "ordered_mesh", "rounded", "unpacked"]


def rounded(values: np.ndarray, step: float, dtype: Any) -> np.ndarray:
    """``values`` in whole steps, the ends of ``dtype`` where they go beyond; not a number: the lowest value of a signed type,
    which means *no value* on the page."""
    ends = np.iinfo(dtype)
    low = ends.min + 1 if ends.min < 0 else 0
    whole = np.clip(np.rint(np.nan_to_num(np.asarray(values, np.float64)) / step), low, ends.max)
    out = whole.astype(dtype)
    if ends.min < 0:
        out[~np.isfinite(values)] = ends.min
    return out


def _zigzag(values: np.ndarray) -> np.ndarray:
    """Whole numbers with small sizes for small numbers of either sign: 0, -1, 1, -2, ..."""
    v = values.astype(np.int64)
    return ((v << 1) ^ (v >> 63)).astype(np.uint32)


def _planes(values: np.ndarray) -> bytes:
    """The lowest byte of every number, then the next one, as many as the largest needs (the first byte says how many)."""
    v = values.astype("<u4")
    count = max(1, (int(v.max(initial=0)).bit_length() + 7) // 8)
    parts = v.view(np.uint8).reshape(-1, 4)
    return bytes([count]) + b"".join(parts[:, k].tobytes() for k in range(count))


@dataclass
class Blobs:
    """The page's data by their names. Each is made once."""

    texts: dict[str, str] = field(default_factory=dict)
    sizes: dict[str, int] = field(default_factory=dict)

    def _add(self, name: str, raw: bytes) -> str:
        if name in self.texts:
            raise ValueError(f"two parts of the page are named {name}")
        made = base64.b64encode(zlib.compress(raw, 9)).decode("ascii")
        self.texts[name], self.sizes[name] = made, len(made)
        return name

    def numbers(self, name: str, values: np.ndarray) -> dict[str, Any]:
        """Float64 numbers, bit for bit."""
        v = np.ascontiguousarray(np.asarray(values, "<f8"))
        parts = v.view(np.uint8).reshape(-1, 8)
        return {"blob": self._add(name, b"".join(parts[:, k].tobytes() for k in range(8))), "shape": list(v.shape), "type": "f8"}  # fmt: skip

    def whole(self, name: str, values: np.ndarray, *, along: bool = False) -> dict[str, Any]:
        """Whole numbers; ``along``: neighbours in the array are alike, so their differences are kept."""
        v = np.asarray(values).ravel()
        coded = np.diff(v.astype(np.int64), prepend=0) if along else v
        return {
            "blob": self._add(name, _planes(_zigzag(coded))),
            "shape": list(np.shape(values)),
            "type": "along" if along else "whole",
        }

    def bytes(self, name: str, values: np.ndarray) -> dict[str, Any]:
        """Signed bytes as they are (a series: voxels x volumes)."""
        v = np.ascontiguousarray(np.asarray(values, np.int8))
        return {"blob": self._add(name, v.tobytes()), "shape": list(v.shape), "type": "i1"}

    def volume(self, name: str, image: Grid, *, step: float = 1.0, smooth: bool = True) -> dict[str, Any]:  # fmt: skip
        """A volume of whole numbers, each times ``step``: its box alone (the page takes 0 around it). ``smooth``: an image, whose
        voxels are told from their neighbours; else labels."""
        data = np.asarray(image.data)
        index = np.argwhere(data)
        if not len(index):
            index = np.zeros((1, 3), np.int64)
        low, high = index.min(axis=0), index.max(axis=0) + 1
        box = data[tuple(slice(a, b) for a, b in zip(low, high, strict=True))].astype(np.int64)
        affine = image.affine.copy()
        affine[:3, 3] = apply(image.affine, low[None].astype(np.float64))[0]
        if smooth:
            guess = np.zeros_like(box)
            guess[1:] += box[:-1]
            guess[:, 1:] += box[:, :-1]
            guess[:, :, 1:] += box[:, :, :-1]
            box = box - np.floor_divide(guess, 3)
        return {
            "blob": self._add(name, _planes(_zigzag(box.ravel(order="F")))),
            "shape": list(box.shape),
            "type": "volume" if smooth else "labels",
            "step": step,
            "affine": [[round(float(v), 6) for v in row] for row in affine[:3]],
        }


def unpacked(spec: Mapping[str, Any], text: str) -> np.ndarray:
    """The numbers of a part of the page, as its scripts read them (whole numbers before their ``step``)."""
    raw = zlib.decompress(base64.b64decode(text))
    shape = tuple(spec["shape"])
    if spec["type"] == "i1":
        return np.frombuffer(raw, np.int8).reshape(shape)
    if spec["type"] == "f8":
        return np.frombuffer(raw, np.uint8).reshape(8, -1).T.copy().view("<f8").reshape(shape)
    planes = np.frombuffer(raw, np.uint8, offset=1).reshape(raw[0], -1).astype(np.int64)
    v = (planes << (8 * np.arange(raw[0]))[:, None]).sum(axis=0)
    v = (v >> 1) ^ -(v & 1)
    if spec["type"] == "along":
        return np.cumsum(v).reshape(shape)
    if spec["type"] in ("volume", "labels"):
        out = v.reshape(shape, order="F")
        if spec["type"] == "volume":
            for x, y, z in np.ndindex(*shape):
                before = (out[x - 1, y, z] if x else 0) + (out[x, y - 1, z] if y else 0) + (out[x, y, z - 1] if z else 0)  # fmt: skip
                out[x, y, z] += before // 3
        return out
    return v.reshape(shape)


def ordered_mesh(faces: np.ndarray, sphere: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """An order of a hemisphere's vertices in which neighbours have near numbers (rings around the sphere's axis), and the triangles
    in it, sorted. Every value on the vertices is written in this order; no vertex is left out or moved."""
    u = np.asarray(sphere, np.float64)
    u = u / np.linalg.norm(u, axis=1)[:, None]
    ring = np.floor(np.arccos(np.clip(u[:, 2], -1, 1)) / 0.01).astype(np.int64)
    order = np.lexsort((np.arctan2(u[:, 1], u[:, 0]), ring))
    new = np.empty(len(order), np.int64)
    new[order] = np.arange(len(order))
    f = new[np.asarray(faces, np.int64)]
    turn = np.argmin(f, axis=1)
    f = np.stack([f[np.arange(len(f)), (turn + k) % 3] for k in range(3)], axis=1)
    return order, f[np.lexsort((f[:, 2], f[:, 1], f[:, 0]))]


def columns(values: Sequence[Any] | np.ndarray) -> np.ndarray:
    """A table of points with one coordinate after the other, for :meth:`Blobs.whole`."""
    return np.asarray(values).T.ravel()
