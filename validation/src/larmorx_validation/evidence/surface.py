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
- ``outputs``: the files compared, each a ``position`` (coordinates) or a ``value`` (a number a vertex);
- ``diffs[].maps``, an output each: a value a vertex (how far apart the two surfaces put it, on a sphere along
  the sphere after the best rotation; or the two values' difference), its average, 95th percentile and
  largest size and where that is.

Coordinates are the files' own float32 values, so what the reader sees is exact. A **compact** example
(:mod:`surface_store`; the newer pages) keeps them to 1/256 mm, in a third of the room; its numbers and
verdicts still come from the files' values. ``cut`` (:mod:`surface_cut`): the image cut through the
chosen vertex, with the surfaces' lines."""

from __future__ import annotations

import io
from collections.abc import Iterable

import numpy as np

from larmorx_validation.evidence import core, surface_store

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


def regions(value: np.ndarray, colors: dict[str, list]) -> np.ndarray:
    """Each vertex in its region's colour; one without a region light grey."""
    out = np.tile(np.array([200, 195, 186]) / 255.0, (len(value), 1))
    for k, c in colors.items():
        out[value == float(k)] = np.array(c[:3]) / 255.0
    return out


PALETTES = {"folds": folds, "sequential": sequential, "diverging": diverging}


def picture(
    xyz: np.ndarray,
    faces: np.ndarray,
    colour: np.ndarray,
    rot: np.ndarray,
    size: int = 480,
    ball: bool = False,
    zoom: float = 1.0,
    at: int | None = None,
) -> np.ndarray:
    """A still of a mesh (RGBA): orthographic, lit from the viewer, as the site's viewer draws it: every
    face sampled more finely than a pixel, the nearest sample of each pixel kept, at twice the
    size and then halved. ``zoom`` and ``at``: nearer, the vertex ``at`` kept in the view."""
    n = 2 * size
    centre = (xyz.min(0) + xyz.max(0)) / 2.0
    p = (xyz - centre) @ rot.T
    half = 1.06 * float(np.abs(p[:, :2]).max())
    if zoom > 1:
        half = 1.06 * float(np.linalg.norm(p, axis=1).max()) / zoom
        p = p - np.array([*p[at or 0, :2], 0.0]) * (1 - 1 / zoom)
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

    def __init__(
        self,
        ctx: core.Context,
        hemisphere: str,
        faces: np.ndarray,
        compact: bool = False,
        exact: Iterable[str] = (),
    ):
        """``compact``: coordinates and paints stored as :mod:`surface_store` says, but the arrays
        named ``exact`` (values a program wrote, which the reader looks up)."""
        self.ctx, self.hemisphere, self.faces = ctx, hemisphere, faces.astype("<i4")
        self.compact, self.exact = compact, set(exact)
        self.shapes: list[dict] = []
        self.paints: list[dict] = []
        self.values: dict[str, np.ndarray] = {}  # "panel:array", "shapes:<id>", "paints:<id>"
        self.panels: list[dict] = []
        self.stills: dict[str, str] = {}  # each still picture drawn, by what is in it

    @property
    def count(self) -> int:
        """The mesh's vertices."""
        return int(self.faces.max()) + 1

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
        name = key.split(":")[1]
        if self.compact and name not in self.exact:
            if key.startswith("shapes:") or name == "position":
                return core.blob(self.ctx, surface_store.near(a, self.faces), pack="near", scale=surface_store.STEP)  # fmt: skip
            low, high = self.span(name)
            packed, scale, inter = surface_store.paint(a, low, high)
            return core.blob(self.ctx, packed, scale=scale, inter=inter)
        return core.blob(self.ctx, a.reshape(-1))

    def span(self, paint: str) -> tuple[float, float]:
        """The values a paint's colours reach over."""
        p = next(x for x in self.paints if x["id"] == paint)
        return (0.0 if p["palette"] == "sequential" else -p["range"]), p["range"]

    def shape(self, sid: str, label: str, xyz: np.ndarray | None, ball: bool = False) -> None:
        """A surface the panels can be drawn on; ``None``: each panel's own coordinates (``ball``: a sphere,
        lit by its places: a folded face's own normal points inwards)."""
        d = {"id": sid, "label": label, **({"ball": True} if ball else {})}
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
        instead: str = "",
        ends: tuple[str, str] | None = None,
        colors: dict[int, tuple] | None = None,
    ) -> None:
        """Values the panels can be painted with; ``None``: each panel's own (``instead``: the paint of a panel
        that has none, an input's). ``ends``: words at the colour bar's two ends in place of its numbers.
        ``colors`` with the palette ``regions``: value -> (red, green, blue, name), a colour table's."""
        d = {
            "id": pid,
            "label": label,
            "range": float(rng),
            "palette": palette,
            "unit": unit,
            "note": note,
            **({"else": instead} if instead else {}),
            **({"ends": list(ends)} if ends else {}),
            **({"colors": {str(k): list(c) for k, c in colors.items()}} if colors else {}),
        }
        self.paints.append(d)
        d |= {"own": True} if value is None else self._store(f"paints:{pid}", value.astype("<f4"))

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
        if self.compact:
            parts = surface_store.fan(self.faces, self.count)
            mesh = {"pack": "fan", "parts": {k: core.blob(self.ctx, a) for k, a in parts.items()}}
        else:
            delta = np.diff(self.faces.reshape(-1), prepend=0).astype("<i4")
            mesh = {**core.blob(self.ctx, delta), "delta": True}
        return {
            "hemisphere": self.hemisphere,
            "vertices": self.count,
            "faces": len(self.faces),
            "mesh": mesh,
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
        signed: bool = False,
        zoom: float = 1.0,
        at: int | None = None,
    ) -> str:
        spec = next(s for s in self.shapes if s["id"] == shape)
        own = spec.get("own")
        xyz = self.values[f"{pid}:position" if own else f"shapes:{shape}"].reshape(-1, 3)
        if value is None:
            p = next(x for x in self.paints if x["id"] == paint)
            if p.get("own") and f"{pid}:{paint}" not in self.values:
                p = next(x for x in self.paints if x["id"] == p["else"])
                paint = p["id"]
            value = self.values[f"{pid}:{paint}" if p.get("own") else f"paints:{paint}"]
            colour = (
                regions(value, p["colors"])
                if p["palette"] == "regions"
                else PALETTES[p["palette"]](value.astype(np.float64), p["range"])
            )
        else:
            colour = (diverging if signed else sequential)(value.astype(np.float64), rng)
        # (two programs' panels are often the same picture: it is drawn once)
        import hashlib

        h = hashlib.sha256(xyz.tobytes() + colour.tobytes() + rot.tobytes())
        h.update(repr((bool(spec.get("ball")), zoom, at)).encode())
        name = h.hexdigest()
        if name not in self.stills:
            self.stills[name] = still(
                self.ctx,
                picture(
                    xyz.astype(np.float64),
                    self.faces,
                    colour,
                    rot,
                    ball=bool(spec.get("ball")),
                    zoom=zoom,
                    at=at,
                ),
            )
        return self.stills[name]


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


def in_folds(
    xyz: np.ndarray, faces: np.ndarray, far: float = 40.0, step: float = 0.75
) -> np.ndarray:
    """The vertices that look onto another part of the same surface: going straight out from them, along the
    surface's normal, one meets it again within ``far`` millimetres, turned the other way (the other bank
    of a fold)."""
    from scipy.spatial import cKDTree

    x = xyz.astype(np.float64)
    n = normals(xyz, faces)
    tree = cKDTree(x)
    out = np.zeros(len(x), dtype=bool)
    going = np.arange(len(x))
    for d in np.arange(2.0, far, step):  # the first 2 mm: the vertex's own neighbours
        away, near = tree.query(x[going] + d * n[going], distance_upper_bound=step)
        met = np.isfinite(away)
        met[met] = (n[near[met]] * n[going[met]]).sum(1) < 0.2
        out[going[met]] = True
        going = going[~met]
    return out


def edges(faces: np.ndarray) -> np.ndarray:
    """Each pair of neighbouring vertices, once."""
    e = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    return np.unique(np.sort(e, axis=1), axis=0)


def stretch(a: np.ndarray, b: np.ndarray, faces: np.ndarray) -> np.ndarray:
    """How many times as far apart neighbouring vertices are on ``b`` as on ``a``, a number a pair."""
    e = edges(faces)
    la, lb = (np.linalg.norm(x[e[:, 0]].astype(np.float64) - x[e[:, 1]], axis=1) for x in (a, b))
    return lb / np.maximum(la, 1e-9)


def tilt(xyz: np.ndarray, faces: np.ndarray) -> np.ndarray:
    """The average angle, in degrees, between the two faces at each side around a vertex: 0 on a plane."""
    a, b, c = (xyz[faces[:, i]].astype(np.float64) for i in range(3))
    n = np.cross(b - a, c - a)
    n /= np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]
    sides = np.sort(
        np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]).astype(np.int64),
        axis=1,
    )
    key = sides[:, 0] * len(xyz) + sides[:, 1]
    order = np.argsort(key, kind="stable")
    face = np.tile(np.arange(len(faces)), 3)[order]
    pair = np.flatnonzero(key[order][1:] == key[order][:-1])
    f, g = face[pair], face[pair + 1]
    angle = np.degrees(np.arccos(np.clip((n[f] * n[g]).sum(1), -1.0, 1.0)))
    ends = sides[order][pair]
    at = np.concatenate([ends[:, 0], ends[:, 1]])
    total = np.bincount(at, np.concatenate([angle, angle]), minlength=len(xyz))
    return (total / np.maximum(np.bincount(at, minlength=len(xyz)), 1)).astype("<f4")
