# SPDX-License-Identifier: Apache-2.0
"""A worked example on a surface: one mesh (its faces, the shapes it can be drawn on, the values it
can be painted with), one panel per program's run with the coordinates it wrote, and the maps of the
comparisons (one value a vertex). The site's surface viewer (``static/js/surface-example.js``) draws them in
WebGL, every panel turned together; the still pictures here are the same views without JavaScript.

What an example of this kind holds beside the volume examples' parts (:mod:`example`):

- ``surface``: ``hemisphere``, ``vertices``, ``faces``; ``mesh`` (the faces' corners, stored as the
  differences from one number to the next, which compress better: ``delta``); ``shapes`` (each with a
  blob, or ``own``: the coordinates of each panel); ``paints`` (each with a blob, or ``own``: a value of
  each panel; ``range`` and ``palette``);
- ``panels[].arrays``: ``position`` (x, y, z of every vertex, as the file stores them) and the panel's
  own paints; identical arrays are stored once (``same``);
- ``diffs[].map``: a value a vertex (the distance along the sphere in millimetres after the best
  rotation), its largest value and where.

Coordinates are the files' own float32 values, so what the reader sees is exact."""

from __future__ import annotations

import io
from collections.abc import Iterable

import numpy as np

from larmorx_validation.evidence import core

#: The camera's directions: name -> (the viewer's right, up and towards, in the surface's coordinates:
#: x to the subject's right, y to the front, z up), for a left hemisphere.
VIEWS = {
    "lateral": ((0, -1, 0), (0, 0, 1), (-1, 0, 0)),
    "medial": ((0, 1, 0), (0, 0, 1), (1, 0, 0)),
}

PAPER = np.array([240, 235, 224]) / 255.0
NEG = np.array([70, 125, 234]) / 255.0
POS = np.array([199, 103, 23]) / 255.0


def camera(hemisphere: str, view: str) -> np.ndarray:
    """The rotation (rows: the viewer's right, up and towards) of a named view."""
    if hemisphere == "rh":  # its outer side is the other way
        view = {"lateral": "medial", "medial": "lateral"}[view]
    return np.array(VIEWS[view], dtype=np.float64)


def normals(xyz: np.ndarray, faces: np.ndarray) -> np.ndarray:
    a, b, c = (xyz[faces[:, i]].astype(np.float64) for i in range(3))
    n = np.cross(b - a, c - a)
    out = np.zeros((len(xyz), 3))
    for i in range(3):
        np.add.at(out, faces[:, i], n)
    return out / np.maximum(np.linalg.norm(out, axis=1), 1e-12)[:, None]


def folds(value: np.ndarray, rng: float) -> np.ndarray:
    """Greys as FreeSurfer users know them: the valleys (above 0) dark, the ridges light."""
    t = np.clip(value / rng, -1, 1)[:, None]
    return np.array([0.62, 0.60, 0.57]) - t * np.array([0.24, 0.24, 0.23])


def sequential(value: np.ndarray, rng: float) -> np.ndarray:
    t = np.clip(value / (rng or 1.0), 0, 1)[:, None]
    return PAPER * (1 - t) + POS * t


def diverging(value: np.ndarray, rng: float) -> np.ndarray:
    t = np.clip(value / (rng or 1.0), -1, 1)[:, None]
    return PAPER * (1 - np.abs(t)) + np.where(t < 0, NEG, POS) * np.abs(t)


PALETTES = {"folds": folds, "sequential": sequential, "diverging": diverging}


def picture(
    xyz: np.ndarray,
    faces: np.ndarray,
    colour: np.ndarray,
    rot: np.ndarray,
    size: int = 480,
    ball: bool = False,
) -> np.ndarray:
    """A still of a mesh (RGBA): orthographic, lit from the viewer, as the site's viewer draws it: every
    face sampled more finely than a pixel, the nearest sample of each pixel kept, at twice the
    size and then halved."""
    n = 2 * size
    centre = (xyz.min(0) + xyz.max(0)) / 2.0
    p = (xyz - centre) @ rot.T
    half = 1.06 * float(np.abs(p[:, :2]).max())
    # a sphere is lit by its places (a folded face's own normal points inwards)
    light = np.clip((unit(xyz) if ball else normals(xyz, faces)) @ rot.T[:, 2], 0, 1)
    shade = (0.45 + 0.6 * light)[:, None] * colour
    corners = p[faces]
    side = np.linalg.norm(corners - np.roll(corners, 1, axis=1), axis=2).max(1)
    per = np.clip(np.ceil(side / (2 * half / n) * 1.3), 1, 40).astype(int)
    depth = np.full(n * n, -np.inf)
    rgb = np.zeros((n * n, 3))
    for k in np.unique(per):
        f = faces[per == k]
        i, j = np.meshgrid(np.arange(k + 1), np.arange(k + 1), indexing="ij")
        keep = i + j <= k
        w = np.stack([i[keep], j[keep], k - i[keep] - j[keep]], 1) / k
        for part in np.array_split(np.arange(len(f)), max(1, len(f) * len(w) // 2_000_000 + 1)):
            q = np.einsum("sc,fcx->fsx", w, p[f[part]]).reshape(-1, 3)
            c = np.einsum("sc,fcx->fsx", w, shade[f[part]]).reshape(-1, 3)
            u = np.floor((q[:, 0] / half + 1) * n / 2).astype(int)
            v = np.floor((1 - q[:, 1] / half) * n / 2).astype(int)
            ok = (u >= 0) & (u < n) & (v >= 0) & (v < n)
            at, z, c = (v * n + u)[ok], q[ok, 2], c[ok]
            order = np.argsort(z, kind="stable")
            at, z, c = at[order], z[order], c[order]
            better = z > depth[at]
            depth[at[better]] = z[better]
            rgb[at[better]] = c[better]
    alpha = np.isfinite(depth).astype(np.float64)
    img = np.dstack(
        [np.clip(rgb, 0, 1).reshape(n, n, 3) * alpha.reshape(n, n, 1), alpha.reshape(n, n)]
    )
    img = img.reshape(size, 2, size, 2, 4).mean((1, 3))
    a = np.maximum(img[..., 3:], 1e-9)
    return (np.dstack([img[..., :3] / a, img[..., 3]]) * 255 + 0.5).astype(np.uint8)


def still(ctx: core.Context, rgba: np.ndarray) -> str:
    from PIL import Image

    buf = io.BytesIO()
    Image.fromarray(rgba, "RGBA").save(buf, format="WEBP", quality=90, method=6)
    return core.put(ctx, buf.getvalue(), "webp")


class Surface:
    """A surface example being exported."""

    def __init__(self, ctx: core.Context, hemisphere: str, faces: np.ndarray):
        self.ctx, self.hemisphere, self.faces = ctx, hemisphere, faces.astype("<i4")
        self.shapes: list[dict] = []
        self.paints: list[dict] = []
        self.values: dict[str, np.ndarray] = {}  # "panel:array", "shapes:<id>", "paints:<id>"
        self.panels: list[dict] = []

    def _store(self, key: str, a: np.ndarray) -> dict:
        """A new array's blob; one that a panel already holds is named (``same``)."""
        self.values[key] = a
        for k, b in self.values.items():
            if (
                k != key
                and b.dtype == a.dtype
                and b.shape == a.shape
                and b.tobytes() == a.tobytes()
            ):
                return {"same": k, "dtype": core.dtype_code(a)}
        return core.blob(self.ctx, a.reshape(-1))

    def shape(self, sid: str, label: str, xyz: np.ndarray | None) -> None:
        d = {"id": sid, "label": label}
        d |= {"own": True} if xyz is None else self._store(f"shapes:{sid}", xyz.astype("<f4"))
        self.shapes.append(d)

    def paint(
        self,
        pid: str,
        label: str,
        value: np.ndarray | None,
        rng: float,
        palette: str,
        unit: str = "",
        note: str = "",
    ) -> None:
        d = {
            "id": pid,
            "label": label,
            "range": float(rng),
            "palette": palette,
            "unit": unit,
            "note": note,
        }
        d |= {"own": True} if value is None else self._store(f"paints:{pid}", value.astype("<f4"))
        self.paints.append(d)

    def add(
        self,
        pid: str,
        port: str,
        label: str,
        sub: str,
        arrays: dict[str, np.ndarray],
        shape: str = "",
    ) -> None:
        self.panels.append({
            "id": pid, "role": {"input": "input", "original": "original"}.get(port, "larmorx"), "port": port, "label": label, "sub": sub,
            "arrays": {k: self._store(f"{pid}:{k}", a) for k, a in arrays.items()}, **({"shape": shape} if shape else {}),
        })  # fmt: skip

    def describe(self) -> dict:
        flat = self.faces.reshape(-1)
        delta = np.diff(flat, prepend=0).astype("<i4")
        return {
            "hemisphere": self.hemisphere,
            "vertices": len(self.values[next(k for k in self.values if k.startswith("shapes:"))]),
            "faces": len(self.faces),
            "mesh": {**core.blob(self.ctx, delta), "delta": True},
            "shapes": self.shapes,
            "paints": self.paints,
        }

    def poster(
        self,
        pid: str,
        shape: str,
        paint: str,
        rot: np.ndarray,
        value: np.ndarray | None = None,
        rng: float = 0.0,
    ) -> str:
        own = next(s for s in self.shapes if s["id"] == shape).get("own")
        xyz = self.values[f"{pid}:position" if own else f"shapes:{shape}"].reshape(-1, 3)
        if value is None:
            p = next(x for x in self.paints if x["id"] == paint)
            value = self.values[f"{pid}:{paint}" if p.get("own") else f"paints:{paint}"]
            colour = PALETTES[p["palette"]](value.astype(np.float64), p["range"])
        else:
            colour = sequential(value.astype(np.float64), rng)
        return still(
            self.ctx, picture(xyz.astype(np.float64), self.faces, colour, rot, ball=bool(own))
        )


# -------------------------------------------------------------------------------- measures


def unit(xyz: np.ndarray) -> np.ndarray:
    x = xyz.astype(np.float64)
    return x / np.linalg.norm(x, axis=1)[:, None]


def apart(a: np.ndarray, b: np.ndarray, radius: float = 100.0) -> np.ndarray:
    """How far apart two spheres put each vertex: millimetres along the sphere, after the rotation
    that brings ``a`` nearest to ``b``."""
    u, v = unit(b), unit(a)
    w, _, z = np.linalg.svd(v.T @ u)
    turn = (w @ np.diag([1.0, 1.0, np.sign(np.linalg.det(w @ z))]) @ z).T
    v = v @ turn.T
    return radius * 2 * np.arctan2(np.linalg.norm(u - v, axis=1), np.linalg.norm(u + v, axis=1))


def vertex_areas(xyz: np.ndarray, faces: np.ndarray) -> np.ndarray:
    """A third of the area of the faces around each vertex."""
    a, b, c = (xyz[faces[:, i]].astype(np.float64) for i in range(3))
    area = np.linalg.norm(np.cross(b - a, c - a), axis=1) / 2
    return np.bincount(faces.reshape(-1), np.repeat(area / 3, 3), minlength=len(xyz))


def folded(xyz: np.ndarray, faces: np.ndarray) -> np.ndarray:
    """The faces of a sphere that point inwards."""
    a, b, c = (xyz[faces[:, i]].astype(np.float64) for i in range(3))
    return (np.cross(b - a, c - a) * (a + b + c)).sum(1) < 0


def area_change(sphere: np.ndarray, white: np.ndarray, faces: np.ndarray) -> np.ndarray:
    """log2 of each vertex's area on the sphere over its area on the folded surface, the sphere
    scaled to the folded surface's area: 0 where the sphere keeps the area, 1 where it doubles it."""
    s, w = vertex_areas(sphere, faces), vertex_areas(white, faces)
    s = s * (w.sum() / s.sum())
    return np.log2(np.maximum(s, 1e-6) / np.maximum(w, 1e-6)).astype("<f4")


def bends(xyz: np.ndarray, faces: np.ndarray, passes: int = 5) -> np.ndarray:
    """Where a folded surface bends: each vertex's distance below the plane of its neighbours (the mean
    of the neighbours less the vertex, along its normal), averaged a few times over the neighbours."""
    n = len(xyz)
    x = xyz.astype(np.float64)
    e = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    e = np.unique(np.sort(e, axis=1), axis=0)
    i, j = np.concatenate([e[:, 0], e[:, 1]]), np.concatenate([e[:, 1], e[:, 0]])
    count = np.maximum(np.bincount(i, minlength=n), 1)

    def mean(v: np.ndarray) -> np.ndarray:
        if v.ndim == 1:
            return np.bincount(i, v[j], minlength=n) / count
        return np.stack([mean(v[:, k]) for k in range(v.shape[1])], 1)

    h = ((mean(x) - x) * normals(x, faces)).sum(1)
    for _ in range(passes):
        h = 0.5 * h + 0.5 * mean(h)
    return h.astype("<f4")


def summary(values: Iterable[float]) -> dict:
    v = np.asarray(list(values), dtype=np.float64)
    return {
        "mean": float(v.mean()),
        "p95": float(np.percentile(v, 95)),
        "max": float(v.max()),
        "at": int(np.argmax(v)),
    }
