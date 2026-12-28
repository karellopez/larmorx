# SPDX-License-Identifier: Apache-2.0
"""The image a surface was placed in, cut through the vertex the reader has chosen, with the surfaces' lines on it: the
way surfaces are looked at in FreeSurfer's own viewer. A part of a surface example (:mod:`surface`): the site draws it
in three directions (``static/js/surface-cut.js``), and this module the still picture without JavaScript.

An example's ``cut``:

- ``images``: each a volume of bytes cropped to the hemisphere, x to the subject's right, y to the front, z up, with the
  place of its first voxel in the surfaces' own coordinates (``origin``), its ``spacing`` and the image value of a
  byte (``scale``, ``inter``); stored as one picture without loss, its layers side by side, ``columns`` in a row (three quarters
  of a compressed volume's room);
- ``lines``: the surfaces cut (a panel's own, or a shape all share), each with its name and its line's form (``style``:
  the ports' marks on this site; ``input`` and ``other``: dotted and thin);
- ``follow``: the surface the chosen vertex is looked up on; ``fields``: the widths offered, in millimetres."""

from __future__ import annotations

import io
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np

from larmorx_validation.evidence import core

#: A plane: the axis it is cut across, the axes to the reader's right and up, whether the first runs backwards.
PLANES = {
    "coronal": (1, 0, 2, False),
    "axial": (2, 0, 1, False),
    "sagittal": (0, 1, 2, True),
}
#: Each form of a line on a still: colour, width and dashes (on, off, start) in millimetres of a 40 mm field.
STYLES = {
    "original": ((255, 253, 247), 0.36, None),
    "replica": ((70, 125, 234), 0.2, (0.8, 1.2, 0.0)),
    "clean-room": ((224, 112, 20), 0.2, (0.8, 1.2, 1.0)),
    "input": ((242, 193, 78), 0.16, None),
    "other": ((94, 196, 178), 0.16, None),
}


@dataclass(frozen=True)
class Image:
    id: str
    label: str
    note: str
    file: Path
    window: tuple[float, float]
    #: another image of the head (0 outside the brain): what lies farther than this many millimetres from it is left out
    brain: Path | None = None
    beyond: float = 5.0
    #: how many steps the window is kept in, for an image that is not of bytes
    steps: int = 255


@dataclass(frozen=True)
class Line:
    """A surface's line: ``of`` a panel ("fs") or a shape ("shapes:white")."""

    of: str
    name: str
    style: str
    shown: bool = True


@dataclass(frozen=True)
class Cut:
    images: list[Image]
    lines: list[Line]
    follow: str = "fs"
    fields: tuple[int, ...] = (40, 90)
    note: str = ""
    #: surfaces the images are cropped around in place of the lines' (one box for several examples of a head)
    around: list[np.ndarray] = field(default_factory=list)


def volume(file: Path) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """A volume in the surfaces' coordinates: its values (x to the right, y to the front, z up), the place of its
    first voxel's middle and its voxels' sides."""
    import nibabel as nib

    img = nib.load(file)
    own = nib.Nifti1Image(np.asanyarray(img.dataobj), img.header.get_vox2ras_tkr())
    turned = nib.as_closest_canonical(own)
    a = turned.affine
    if np.abs(a[:3, :3] - np.diag(np.diag(a[:3, :3]))).max() > 1e-5:
        raise ValueError(f"{file}: its axes are not the surface's")
    return np.asanyarray(turned.dataobj), a[:3, 3].copy(), np.diag(a)[:3].copy()


def cropped(image: Image, around: list[np.ndarray], margin: float = 8.0) -> tuple[np.ndarray, dict]:
    """The part of an image around the surfaces, as bytes; how to read it."""
    v, origin, side = volume(image.file)
    if image.brain:
        from scipy import ndimage

        far = ndimage.distance_transform_edt(volume(image.brain)[0] == 0, sampling=side)
        v = np.where(far <= image.beyond, v, 0).astype(v.dtype)
    pts = np.concatenate([x.reshape(-1, 3) for x in around])
    lo = np.maximum(np.floor((pts.min(0) - margin - origin) / side), 0).astype(int)
    hi = np.minimum(np.ceil((pts.max(0) + margin - origin) / side) + 1, v.shape).astype(int)
    part = v[tuple(slice(a, b) for a, b in zip(lo, hi, strict=True))]
    scale, inter = 1.0, 0.0
    if part.dtype != np.uint8:  # the values shown, in steps over the window
        inter, scale = image.window[0], (image.window[1] - image.window[0]) / image.steps
        part = np.clip(np.rint((part.astype(np.float64) - inter) / scale), 0, image.steps).astype("u1")  # fmt: skip
    return part, {
        "id": image.id, "label": image.label, "note": image.note, "shape": list(part.shape),
        "origin": (origin + lo * side).tolist(), "spacing": side.tolist(), "window": list(image.window), "scale": scale, "inter": inter,
    }  # fmt: skip


def tiles(part: np.ndarray) -> tuple[bytes, int]:
    """A volume as one picture: its layers (z) side by side, the first row at the top; the picture and how many a row."""
    from PIL import Image as Pic

    nx, ny, nz = part.shape
    columns = min(nz, max(1, 8000 // nx))
    rows = -(-nz // columns)
    sheet = np.zeros((rows * ny, columns * nx), "u1")
    for k in range(nz):
        i, j = divmod(k, columns)
        sheet[i * ny : (i + 1) * ny, j * nx : (j + 1) * nx] = part[:, :, k].T
    buf = io.BytesIO()
    Pic.fromarray(np.repeat(sheet[:, :, None], 3, 2), "RGB").save(buf, "WEBP", lossless=True, quality=100, method=4)  # fmt: skip
    return buf.getvalue(), columns


def section(xyz: np.ndarray, faces: np.ndarray, axis: int, at: float) -> list[np.ndarray]:
    """Where a plane cuts a surface: lines of points (their three coordinates), each face's piece joined to the next's."""
    d = xyz[:, axis].astype(np.float64) - at
    up = d >= 0
    s = up[faces]
    f = faces[s.any(1) & ~s.all(1)]
    s = up[f]
    pieces = []
    for tri, side in zip(f.tolist(), s.tolist(), strict=True):
        cut = [tuple(sorted((tri[i], tri[(i + 1) % 3]))) for i in range(3) if side[i] != side[(i + 1) % 3]]  # fmt: skip
        pieces.append(cut)
    at_side: dict[tuple, list[int]] = {}
    for k, piece in enumerate(pieces):
        for e in piece:
            at_side.setdefault(e, []).append(k)
    used = [False] * len(pieces)

    def go(k: int, e: tuple) -> list[tuple]:
        out = []
        while k is not None and not used[k]:
            used[k] = True
            a, b = pieces[k]
            e = b if e == a else a
            out.append(e)
            k = next((q for q in at_side[e] if not used[q]), None)
        return out

    lines = []
    for k in range(len(pieces)):
        if used[k]:
            continue
        a = pieces[k][0]
        ahead = go(k, a)
        back = next((q for q in at_side[a] if not used[q]), None)
        behind = go(back, a) if back is not None else []
        lines.append([*behind[::-1], a, *ahead])
    out = []
    for line in lines:
        e = np.array(line)
        t = (d[e[:, 0]] / (d[e[:, 0]] - d[e[:, 1]]))[:, None]
        out.append(xyz[e[:, 0]] * (1 - t) + xyz[e[:, 1]] * t)
    return out


def _dashed(points: np.ndarray, dash: tuple[float, float, float]) -> list[np.ndarray]:
    """A line's dashes: pieces of ``on`` every ``on + off``, from ``start`` along it."""
    on, off, start = dash
    step = np.linalg.norm(np.diff(points, axis=0), axis=1)
    s = np.concatenate([[0.0], np.cumsum(step)])
    out, a = [], start
    while a < s[-1]:
        t = np.unique(np.concatenate([[a, min(a + on, s[-1])], s[(s > a) & (s < a + on)]]))
        out.append(np.stack([np.interp(t, s, points[:, k]) for k in range(2)], 1))
        a += on + off
    return out


def still(
    part: np.ndarray,
    spec: dict,
    lines: list[tuple[str, np.ndarray]],
    faces: np.ndarray,
    at: np.ndarray,
    wide: float,
    size: int = 420,
) -> np.ndarray:
    """The three cuts side by side: the image between its two nearest layers, the lines over it."""
    from PIL import Image as Pic
    from PIL import ImageDraw

    n = 2 * size
    px = n / wide
    panes = []
    lo, hi = ((w - spec["inter"]) / spec["scale"] for w in spec["window"])
    for axis, u, v, back in PLANES.values():
        k = np.clip((at[axis] - spec["origin"][axis]) / spec["spacing"][axis], 0, part.shape[axis] - 1.001)  # fmt: skip
        i, w = int(k), k - int(k)
        layer = (1 - w) * np.take(part, i, axis) + w * np.take(part, i + 1, axis)
        grey = np.clip((layer - lo) / (hi - lo) * 255, 0, 255)
        g = (np.arange(n) + 0.5) / px - wide / 2
        a = (at[u] + (-g if back else g) - spec["origin"][u]) / spec["spacing"][u]
        b = (at[v] - g - spec["origin"][v]) / spec["spacing"][v]
        grey = np.pad(grey, 1)  # (black outside the image)
        a, b = (np.clip(q + 1, 0, m - 1.001) for q, m in zip((a, b), grey.shape, strict=True))
        i0, j0 = a.astype(int), b.astype(int)
        wa, wb = (a - i0)[None, :], (b - j0)[:, None]
        img = sum(
            x * y * grey[np.ix_(p, q)].T
            for p, x in ((i0, 1 - wa), (i0 + 1, wa))
            for q, y in ((j0, 1 - wb), (j0 + 1, wb))
        )
        pic = Pic.fromarray(np.repeat(np.rint(img).astype("u1")[:, :, None], 3, 2), "RGB")
        draw = ImageDraw.Draw(pic)
        for style, xyz in lines:
            colour, width, dash = STYLES[style]
            for line in section(xyz, faces, axis, float(at[axis])):
                q = np.stack([(line[:, u] - at[u]) * (-1 if back else 1), at[v] - line[:, v]], 1)
                if (np.abs(q) > wide / 2 + 2).all():
                    continue
                for piece in _dashed(q, dash) if dash else [q]:
                    draw.line([tuple(p) for p in ((piece + wide / 2) * px).tolist()], fill=colour,
                              width=max(1, round(width * px * wide / 40)), joint="curve")  # fmt: skip
        panes.append(np.asarray(pic.resize((size, size), Pic.LANCZOS)))
    gap = np.full((size, 8, 3), 255, "u1")
    return np.concatenate([panes[0], gap, panes[1], gap, panes[2]], 1)


def store(
    ctx: core.Context,
    cut: Cut,
    surfaces: dict[str, np.ndarray],
    faces: np.ndarray,
    vertex: int,
) -> tuple[dict, str]:
    """The example's ``cut`` and its still picture's blob. ``surfaces``: each line's coordinates by its ``of``."""
    from PIL import Image as Pic

    around = cut.around or [surfaces[x.of].reshape(-1, 3) for x in cut.lines]
    images, first = [], None
    for image in cut.images:
        part, spec = cropped(image, around)
        sheet, columns = tiles(part)
        images.append({"blob": core.put(ctx, sheet, "webp"), "columns": columns, "bytes": len(sheet), **spec})  # fmt: skip
        first = first or (part, spec)
    at = surfaces[cut.follow].reshape(-1, 3)[vertex].astype(np.float64)
    drawn = [(x.style, surfaces[x.of].reshape(-1, 3)) for x in cut.lines if x.shown]
    buf = io.BytesIO()
    Pic.fromarray(still(*first, drawn, faces, at, cut.fields[0]), "RGB").save(
        buf, "WEBP", quality=88, method=6
    )
    return {
        "images": images,
        "lines": [{"of": x.of if ":" in x.of else f"{x.of}:position", "name": x.name, "style": x.style, "shown": x.shown} for x in cut.lines],
        "follow": f"{cut.follow}:position", "fields": list(cut.fields), "note": cut.note,
    }, core.put(ctx, buf.getvalue(), "webp")  # fmt: skip
