# SPDX-License-Identifier: Apache-2.0
"""`mris_expand`'s search over the sphere (specs/mris_expand.md §6): the axes of every vertex and the arithmetic of its pull, worked out
from the text and compared with the numbers of a copy of FreeSurfer's program that prints them; the end against the official surface.

    search.py <table> <folder with the made head> [--rings 2] [--left-out-normal] [--surface <the official program's surface>]

``<table>``: one line a vertex: vertex, left out before the search (0 or 1), the place on the sphere as read (3), the normal (3), e1 (3),
e2 (3), the place at the pull (3), E(x + h e1), E(x - h e1), E(x + h e2), E(x - h e2), s1, s2, E0, E1, E2 (-1: not asked), the area's
pull (3), the lines' part (3), the place after the step (3); its header holds h and the step."""

import argparse
import re
from pathlib import Path

import nibabel as nb
import numpy as np

PIAL_REACH = 8.0


def axes(
    normal: np.ndarray, place: np.ndarray, faces: np.ndarray, left: np.ndarray, rings: int
) -> np.ndarray:
    n = len(place)
    one: list[set[int]] = [set() for _ in range(n)]
    for f in faces:
        for k in range(3):
            one[f[k]].update((int(f[(k + 1) % 3]), int(f[(k + 2) % 3])))
    near = [set(b) for b in one]
    for _ in range(rings - 1):
        near = [set().union(*[one[j] for j in g]) | g for g in near]
    out = np.zeros((n, 6))
    for i in range(n):
        m = normal[i]
        if np.linalg.norm(m) < 0.5:  # no face left: no axes
            continue
        a = np.cross(m, [m[1], m[2], m[0]])
        if np.linalg.norm(a) < 0.001:
            a = np.cross(m, [m[1], -m[2], m[0]])
        b = np.cross(m, a)
        a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
        if not left[i]:
            y = place[[j for j in near[i] - {i} if not left[j]]] - place[i]
            u, v, z = y @ a, y @ b, y @ m
            c = np.linalg.lstsq(np.c_[u * u, 2 * u * v, v * v], z, rcond=None)[0]
            k, p = np.linalg.eigh(2 * np.array([[c[0], c[1]], [c[1], c[2]]]))
            p = p[:, np.argsort(-np.abs(k))]
            a, b = a * p[0, 0] + b * p[1, 0], a * p[0, 1] + b * p[1, 1]
        out[i] = [*a, *b]
    return out


def angle(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    return np.degrees(np.arccos(np.clip(np.abs((a * b).sum(1)), 0, 1)))


def pull(t: np.ndarray, h: float) -> np.ndarray:
    """The lines' part from the printed energies, in the text's types and order."""
    f4, f8 = np.float32, np.float64
    e1, e2, e, e0, e_1, e_2 = t[:, 8:11], t[:, 11:14], t[:, 17:21], t[:, 23], t[:, 24], t[:, 25]
    s = np.c_[
        (e[:, 0] - e[:, 1]).astype(f8) / (2 * h), (e[:, 2] - e[:, 3]).astype(f8) / (2 * h)
    ].astype(f4)
    long = np.sqrt((s.astype(f8) ** 2).sum(1)).astype(f4)
    s = np.where((long > 1)[:, None], s / np.maximum(long, 1)[:, None], s).astype(f4)
    p = -(s[:, :1] * e1 + s[:, 1:] * e2)
    rises = e_1 > e0
    turned = rises & (e_2 < e0)
    return np.where(turned[:, None], -p, np.where(rises[:, None], 0, p))


def end(t: np.ndarray, d: Path, surface: Path) -> None:
    read = lambda name: nb.freesurfer.read_geometry(d / name)  # noqa: E731
    (white, f), (pial, _), (c, _) = read("lh.white"), read("lh.pial"), read("lh.sphere")
    white, pial, c = (x.astype(float) for x in (white, pial, c))
    corner = c[f]
    middle, normal = (
        corner.mean(1),
        np.cross(corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0]),
    )
    radius = np.linalg.norm(c, axis=1).mean()
    got = np.zeros_like(white)
    for i, x in enumerate(t[:, 32:35].astype(float)):
        q = x * radius / np.linalg.norm(x)
        away = np.linalg.norm(middle - q, axis=1)
        for k in np.argsort(away)[:60]:
            o = corner[k]
            w = np.array(
                [
                    np.cross(o[(j + 2) % 3] - o[(j + 1) % 3], q - o[(j + 1) % 3]) @ normal[k]
                    for j in range(3)
                ]
            )
            w = w / (normal[k] @ normal[k])
            if w.min() >= -1e-6 and away[k] <= PIAL_REACH:
                break
        else:
            k, w = int(np.argmin(away)), np.ones(3) / 3
        got[i] = w @ pial[f[k]]
    off = np.linalg.norm(
        white + 0.5 * (got - white) - nb.freesurfer.read_geometry(surface)[0], axis=1
    )
    print(
        f"the end: {(off <= 0.001).sum()} of {len(off)} vertices within 0.001 mm of the official surface, {off.max():.4f} mm at most"
    )


def main() -> None:
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument("table", type=Path)
    a.add_argument("head", type=Path)
    a.add_argument("--rings", type=int, default=2)
    a.add_argument("--surface", type=Path)
    g = a.parse_args()
    h = float(re.search(r"h = ([0-9.]+)", g.table.read_text(encoding="utf-8"))[1])
    t = np.loadtxt(g.table, dtype=np.float32)
    _, faces = nb.freesurfer.read_geometry(g.head / "lh.white")
    left = t[:, 1] > 0
    mine = axes(t[:, 5:8].astype(float), t[:, 2:5].astype(float), faces, left, g.rings)
    has = np.linalg.norm(t[:, 5:8], axis=1) > 0.5
    worst = max(
        angle(mine[has][:, :3], t[has][:, 8:11]).max(),
        angle(mine[has][:, 3:], t[has][:, 11:14]).max(),
    )
    print(
        f"axes: {has.sum()} vertices, {left.sum()} of them left out before; {worst:.4f} degrees from FreeSurfer's at most"
    )
    print(
        f"the lines' part: {(pull(t, h) == t[:, 29:32]).all(1).sum()} of {len(t)} vertices to the last bit"
    )
    if g.surface:
        end(t, g.head, g.surface)


if __name__ == "__main__":
    main()
