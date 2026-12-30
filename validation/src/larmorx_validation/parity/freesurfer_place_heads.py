# SPDX-License-Identifier: Apache-2.0
"""Small made heads for ``mris_place_surface``: one left hemisphere with its volumes, labels and surfaces, from a seed and plain
arithmetic. Shared by the suite ``freesurfer-place`` and by the black-box checks of
``validation/investigations/freesurfer-cleanroom-place/``.
"""

from __future__ import annotations

import json
from pathlib import Path

import nibabel as nib
import nibabel.freesurfer as nf
import numpy as np

from larmorx_validation.parity.freesurfer_file_names import official

STATS = """hemicode           1
white_border_hi    {0:f}
white_border_low   {1:f}
white_outside_low  {2:f}
white_inside_hi    120.000000
white_outside_hi   {0:f}
pial_border_hi    {2:f}
pial_border_low   26.530113
pial_outside_low  10.000000
pial_inside_hi    95.553856
pial_outside_hi   44.265057
use_mode 1
variablesigma 3.000000
std_scale 1.000000
adWHITE_MATTER_MEAN 110.000000
MAX_WHITE 120.000000
MIN_BORDER_WHITE 85.000000
MAX_BORDER_WHITE 105.000000
MAX_GRAY 95.000000
MID_GRAY {3:f}
MIN_GRAY_AT_CSF_BORDER 40.000000
MAX_GRAY_AT_CSF_BORDER 75.000000
MIN_CSF 10.000000
adMAX_CSF 40.000000
white_mean 105.000000
white_mode 105.000000
white_std 9.446143
gray_mean {1:f}
gray_mode {1:f}
gray_std 11.823296
min_border_white {1:f}
max_border_white {0:f}
min_gray_at_white_border {2:f}
max_gray 95.553856
min_gray_at_csf_border 26.530113
max_gray_at_csf_border {2:f}
min_csf 10.000000
max_csf 38.353409
max_gray_scale 0.000000
max_scale_down 0.200000
"""


def ball(steps: int) -> tuple[np.ndarray, np.ndarray]:
    """An octahedron cut `steps` times: unit vectors and faces (six vertices have four neighbours)."""
    v = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
    f = [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)]
    v = [np.array(p, float) for p in v]
    for _ in range(steps):
        middle: dict[tuple[int, int], int] = {}

        def half(a: int, b: int, middle: dict[tuple[int, int], int] = middle) -> int:
            key = (min(a, b), max(a, b))
            if key not in middle:
                p = v[a] + v[b]
                v.append(p / np.sqrt((p * p).sum()))
                middle[key] = len(v) - 1
            return middle[key]

        cut = []
        for a, b, c in f:
            d, e, g = half(a, b), half(b, c), half(c, a)
            cut += [(a, d, g), (d, b, e), (g, e, c), (d, e, g)]
        f = cut
    return np.array(v), np.array(f)


def radius(u: np.ndarray, base: float, folds: float) -> np.ndarray:
    """A folded ball: the distance of its surface in the directions `u`."""
    x, y, z = u.T
    return base * (
        1 + folds * (4 * x * y * (3 * z * z - 1) + 6 * x * z * (x * x - 3 * y * y) + y * z)
    )


def converted(where: Path, volumes: tuple[str, ...], endings: tuple[str, ...]) -> None:
    """Volumes (``.mgz``) of a folder in other formats too, by FreeSurfer's own converter; NRRD, which it does not write, by hand."""
    for name, ending in ((n, e) for n in volumes for e in endings):
        if ending != "nrrd":
            official("mri_convert", [f"{name}.mgz", f"{name}.{ending}"], where, {})
            continue
        image = nib.load(where / f"{name}.mgz")
        v, way = np.asanyarray(image.dataobj), image.affine
        kind = {"uint8": "uint8", "int16": "int16", "float32": "float"}[v.dtype.newbyteorder("=").name]  # fmt: skip
        place = lambda c: f"({','.join(repr(float(x)) for x in c)})"  # noqa: E731
        header = [
            "NRRD0004", f"type: {kind}", "dimension: 3", "space: right-anterior-superior", f"sizes: {' '.join(map(str, v.shape))}",
            f"space directions: {' '.join(place(way[:3, k]) for k in range(3))}", "kinds: domain domain domain", "endian: little", "encoding: raw",
            f"space origin: {place(way[:3, 3])}",
        ]  # fmt: skip
        body = v.astype(v.dtype.newbyteorder("<")).tobytes("F")
        (where / f"{name}.nrrd").write_bytes("\n".join([*header, "", ""]).encode() + body)


def points(surface: Path, out: Path, space: str, count: int = 12, far: float = 1.2) -> None:
    """A point set near some of a surface's vertices, for ``--tps``, by numbers of its own."""
    at = nf.read_geometry(surface)[0]
    rng = np.random.default_rng(1)
    from_middle = at - at.mean(0)
    k = rng.choice(len(at), count, replace=False)
    way = from_middle[k] / np.linalg.norm(from_middle[k], axis=1)[:, None]
    places = at[k] + way * rng.uniform(-far, far, (count, 1))
    listed = [{"coordinates": dict(zip("xyz", map(float, q), strict=True))} for q in places]
    out.write_text(json.dumps({"points": listed, "vox2ras": space}))


CONFORMED = np.array([[-1.0, 0, 0], [0, 0, 1], [0, -1, 0]])


def make(home: Path, seed: int, size: int = 48, voxel: float = 1.0, axes: np.ndarray = CONFORMED, kind: type = np.uint8, steps: int = 4,
         noise: float = 0.15, folds: float = 0.12, crush: bool = False, regions: bool = False, second: bool = False, close: bool = False) -> None:  # fmt: skip
    """A subject of one left hemisphere in `home`."""
    r = np.random.default_rng(seed)
    for d in ("mri", "surf", "label"):
        (home / d).mkdir(parents=True)
    side = size * voxel
    base = 0.3 * side
    affine = np.eye(4)
    affine[:3, :3] = axes * voxel
    affine[:3, 3] = np.array([3.0, -7.0, 11.0]) - affine[:3, :3] @ np.full(3, size / 2)
    # where each voxel lies from the middle, in the surface's own axes (its coordinates run along the conformed directions)
    grid = np.stack(np.meshgrid(*[np.arange(size)] * 3, indexing="ij"), -1).astype(float) - size / 2
    p = grid @ (CONFORMED.T * voxel)
    far = np.sqrt((p * p).sum(-1))
    u = p / np.maximum(far, 1e-9)[..., None]
    white = radius(u.reshape(-1, 3), base, folds).reshape(far.shape)
    pial = white + 2.6
    t1 = np.full(far.shape, 4.0)
    t1[far < pial + 2] = 24
    t1[far < pial] = 66
    t1[far < white] = 104
    # softened borders, noise, some bright spots outside
    for axis in range(3):
        t1 = 0.25 * np.roll(t1, 1, axis) + 0.5 * t1 + 0.25 * np.roll(t1, -1, axis)
    t1 += 5 * (r.random(t1.shape) - 0.5) * 2
    for _ in range(12):
        c = r.integers(4, size - 5, 3)
        t1[tuple(slice(i, i + 3) for i in c)] = 180 + 70 * r.random()
    wm = np.where(far < white - 0.3, 110, 0)
    seg = np.zeros(far.shape, np.int32)
    seg[far < pial] = 3
    seg[far < white] = 2
    x, y, z = np.moveaxis(p, -1, 0)
    # beside the midline: ventricle, thalamus, the other hemisphere; the putamen's side; frozen voxels; a lesion
    seg[(x > 0.62 * base) & (far < pial)] = 4
    seg[(x > 0.8 * base) & (far < pial + 1)] = 10
    seg[x > 1.02 * base] = 42
    seg[(y > 0.75 * base) & (far < white) & (np.abs(z) < 0.4 * base)] = 12
    seg[(y < -0.8 * base) & (far < white) & (z > 0)] = 26
    seg[(z > 0.9 * base) & (np.abs(x) < 3 * voxel)] = 247
    seg[(z < -0.75 * base) & (far < white) & (np.abs(y) < 3 * voxel)] = 77
    if kind is np.uint8:
        t1 = np.clip(np.round(t1), 0, 255)
    t1 = t1.astype(kind)
    for name, data in (
        ("brain.finalsurfs", t1),
        ("wm", wm.astype(np.uint8)),
        ("aseg.presurf", seg),
    ):
        nib.save(nib.MGHImage(data, affine), home / "mri" / f"{name}.mgz")
    # a mask that begins in the middle of the cortex, to end the way in
    stop = np.where(far > white + 1.2, 1, 0).astype(np.uint8)
    nib.save(nib.MGHImage(stop, affine), home / "mri" / "stop.mgz")
    if second:
        r2 = np.random.default_rng(seed + 2)
        for name, levels, noisy in (
            ("T2", (60, 330, 190, 125), 12),
            ("FLAIR", (8, 14, 105, 82), 6),
        ):
            image = np.full(far.shape, float(levels[0]))
            for radius_of, level in zip((pial + 2, pial, white), levels[1:], strict=True):
                image[far < radius_of] = level
            for axis in range(3):
                image = 0.2 * np.roll(image, 1, axis) + 0.6 * image + 0.2 * np.roll(image, -1, axis)
            # patches darker than cortex near the pial surface, as dura and vessels are
            for _ in range(20):
                c = r2.integers(3, size - 5, 3)
                image[tuple(slice(i, i + 3) for i in c)] *= 0.4
            image = np.clip(image + noisy * (r2.random(far.shape) - 0.5) * 2, 0, 400)
            nib.save(
                nib.MGHImage(np.round(image).astype(np.int16), affine), home / "mri" / f"{name}.mgz"
            )
    # the surface: near the white one, a little rough
    v, f = ball(steps)
    at = v * (radius(v, base, folds) + 0.4)[:, None] + noise * (r.random(v.shape) - 0.5) * 2
    if crush:
        # vertices on top of each other, faces of nearly no area, folds through the sheet
        pick = r.integers(6, len(v), 25)
        at[pick] = at[pick - 1] + 1e-3 * (r.random((25, 3)) - 0.5)
        pick = r.integers(6, len(v), 25)
        at[pick] += 1.6 * (r.random((25, 3)) - 0.5)
    if close:
        # a third of the vertices some thousandths of a millimetre from a neighbour, each on its own edge: nothing crosses
        r3 = np.random.default_rng(seed)
        at = at.astype(np.float32).astype(float)
        beside: dict[int, list[int]] = {}
        for i, j, k in f:
            beside.setdefault(int(i), []).append(int(j))
            beside.setdefault(int(j), []).append(int(k))
            beside.setdefault(int(k), []).append(int(i))
        for k in r3.choice(len(at), len(at) // 3, replace=False):
            w = beside[k][r3.integers(len(beside[k]))]
            d = at[k] - at[w]
            at[k] = at[w] + float(r3.uniform(0.001, 0.02)) * d / max(np.linalg.norm(d), 1e-9)
    m = nib.load(home / "mri" / "brain.finalsurfs.mgz").header
    info = {"head": np.array([2, 0, 20], np.int32), "valid": "1  # volume info valid", "filename": "../mri/filled.mgz", "volume": m["dims"][:3],
            "voxelsize": m["delta"], "xras": m["Mdc"][0], "yras": m["Mdc"][1], "zras": m["Mdc"][2], "cras": m["Pxyz_c"]}  # fmt: skip
    stamp = "made by cases.py"
    nf.write_geometry(home / "surf" / "lh.orig", at, f, create_stamp=stamp, volume_info=info)
    outer = v * (radius(v, base, folds) + 1.0)[:, None]
    nf.write_geometry(home / "surf" / "lh.white0", outer, f, create_stamp=stamp, volume_info=info)
    (home / "surf" / "autodet.gw.stats.lh.dat").write_text(STATS.format(114.4, 62.0, 50.2, 61.7))
    inside = np.where(v[:, 0] < 0.55)[0]
    lines = [f"{i}  {at[i, 0]:.3f}  {at[i, 1]:.3f}  {at[i, 2]:.3f} 0.0000000000" for i in inside]
    text = (
        "\n".join(["#!ascii label  , from subject  vox2ras=TkReg", str(len(inside)), *lines]) + "\n"
    )
    (home / "label" / "lh.cortex.label").write_text(text)
    names = ["unknown", "insula", "medialorbitofrontal", "rostralanteriorcingulate", "precentral"]
    colours = np.array(
        [[25, 5, 25, 0], [255, 192, 32, 0], [35, 75, 50, 0], [80, 20, 140, 0], [60, 20, 220, 0]]
    )
    of = np.where(v[:, 1] > 0.3, 1, np.where(v[:, 1] < -0.5, 2, 4))
    if regions:
        # patches of every region a step asks for, some vertices without one
        names += ["entorhinal", "lateralorbitofrontal"]
        colours = np.vstack([colours, [[220, 20, 10, 0], [35, 75, 51, 0]]])
        seeds = r.normal(size=(24, 3))
        of = r.permutation(np.arange(24) % 7)[np.argmax(v @ seeds.T, 1)]
        of[(v[:, 0] > 0.3) & (r.random(len(v)) < 0.8)] = 0
        of[r.random(len(v)) < 0.1] = -1
        r2 = np.random.default_rng(seed + 1)
        overlay = (r2.random(len(v)) < 0.1).astype(np.float32)
        nib.save(
            nib.MGHImage(overlay.reshape(-1, 1, 1), np.eye(4)), home / "surf" / "lh.overlay.mgz"
        )
    nf.write_annot(str(home / "label" / "lh.aparc.annot"), of, np.c_[colours, colours @ [1, 256, 65536, 0]], names, fill_ctab=False)  # fmt: skip
    for space in ("tkreg", "scanner_ras"):
        points(home / "surf" / "lh.white0", home / f"{space}.json", space, min(12, len(v) // 2))
