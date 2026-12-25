# SPDX-License-Identifier: Apache-2.0
"""The atlas file (specs/freesurfer-io.md §132) with every input and the neighbour statistics: small atlases, plain Python."""

from __future__ import annotations

import struct
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np

F = np.float32


@dataclass
class Class:
    label: int
    means: np.ndarray
    cov: np.ndarray  # the upper triangle, row by row
    sides: list[dict[int, float]] = field(default_factory=list)
    training: int = 0


@dataclass
class Node:
    training: int
    classes: list[Class]


@dataclass
class Point:
    training: int
    labels: list[int]
    priors: list[float]


class Atlas:
    def __init__(self, path: str) -> None:
        raw = Path(path).read_bytes()
        self.version, self.sp, self.sn = struct.unpack_from(">3f", raw, 0)
        *_x, nw, nh, nd, self.n, self.flags = struct.unpack_from(">8i", raw, 12)
        size = [int(self.sn * k) for k in (nw, nh, nd)]
        self.size = size
        self.nodes_shape = tuple(int(w / self.sn + 0.99) for w in size)
        self.points_shape = tuple(int(w / self.sp + 0.99) for w in size)
        off = 44
        byte = self.version == 4.0

        def label() -> int:
            nonlocal off
            if byte:
                off += 1
                return raw[off - 1]
            off += 4
            return struct.unpack_from(">i", raw, off - 4)[0]

        tri = self.n * (self.n + 1) // 2
        self.nodes: dict[tuple[int, int, int], Node] = {}
        for p in np.ndindex(self.nodes_shape):
            k, t = struct.unpack_from(">2i", raw, off)
            off += 8
            node = Node(t, [])
            for _ in range(k):
                lab = label()
                v = np.frombuffer(raw, ">f4", self.n + tri, off).astype(F)
                off += 4 * (self.n + tri)
                c = Class(lab, v[: self.n].copy(), v[self.n :].copy())
                if not self.flags & 1:
                    for _g in range(6):
                        m = struct.unpack_from(">i", raw, off)[0]
                        off += 4
                        side: dict[int, float] = {}
                        for _j in range(m):
                            a, b = struct.unpack_from(">if", raw, off)
                            off += 8
                            side.setdefault(a, F(b))
                        c.sides.append(side)
                node.classes.append(c)
            self.nodes[p] = node
        self.points: dict[tuple[int, int, int], Point] = {}
        for p in np.ndindex(self.points_shape):
            k, t = struct.unpack_from(">2i", raw, off)
            off += 8
            pt = Point(t, [], [])
            for _ in range(k):
                pt.labels.append(label())
                pt.priors.append(F(struct.unpack_from(">f", raw, off)[0]))
                off += 4
            self.points[p] = pt
        self.tail = off
        for p, node in self.nodes.items():
            for c in node.classes:
                c.training = int(F(node.training) * self.node_prior(p, c.label))

    def point_of(self, node) -> tuple[int, int, int]:
        return tuple(int(k * self.sn / self.sp) for k in node)

    def node_of(self, point) -> tuple[int, int, int]:
        return tuple(int(k * self.sp / self.sn) for k in point)

    def prior(self, point, label: int):
        """The prior of a label at a prior point, the absent and the zero ones included (float)."""
        q = self.points[point]
        for a, b in zip(q.labels, q.priors, strict=True):
            if a == label:
                return F(1e-10) if abs(float(b)) < 1e-15 else b
        return F(F(0.1) / F(q.training)) if q.training > 0 else F(1e-10)

    def node_prior(self, node, label: int):
        return self.prior(self.point_of(node), label)

    def cls(self, node, label: int):
        return next((c for c in self.nodes[node].classes if c.label == label), None)
