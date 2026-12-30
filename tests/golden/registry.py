# SPDX-License-Identifier: Apache-2.0
"""The golden cases of the larmorx package (CLAUDE.md rule 10, PLAN.md §11.4).

Every platform must reproduce larmorx's own Linux x86_64 output, bit for bit. A case builds
its inputs itself, calls larmorx, and returns its outputs by name; ``test_golden.py`` hashes
them and compares the hashes with ``golden.json``, which ``scripts/record_golden.py`` writes
on Linux x86_64. How it works, the time budget and the cases are described in
``docs/validation/golden.md``.

Inputs are built from seeded integers (SplitMix64, written out below, so they do not depend
on numpy's random streams) and plain arithmetic: ``+ - * /`` and squares, in Python floats
or elementwise numpy operations. No ``sin``, ``exp``, ``log``, general powers, reductions or
matrix products: they can differ between platforms, and the inputs must be the same
everywhere.

**Adding a case** (one per distinct code path, not per parameter value; inputs at most 32³
voxels, 4 volumes in 4D):

1. Write ``def _(ctx: Context) -> dict[str, Any]`` below, decorated with
   ``@case("<id>", covers=(...))``. ``covers`` names what it runs: CLI tools
   (``"cli:ants ImageMath"``), ImageMath operations (``"imagemath:MD"``) and public Python
   functions by their public name (``"lx.ants.fill_holes"``, ``"lx.mri.HmcResult.save_par"``).
   Return arrays, ``bytes``, :class:`Nifti` (a NIfTI file: its header bytes and its data are
   hashed separately) or :class:`File` (any other file, hashed as bytes).
2. Record on Linux x86_64 (``python scripts/record_golden.py``) and commit ``golden.json``.
"""

from __future__ import annotations

import base64
import contextlib
import dataclasses
import datetime
import functools
import gzip
import hashlib
import inspect
import itertools
import json
import math
import os
import platform
import re
import shlex
import shutil
import struct
import sys
import warnings
import zlib
from collections.abc import Callable, Iterator, Sequence
from dataclasses import dataclass
from pathlib import Path, PurePath
from typing import Any
from unittest import mock

import numpy as np

import larmorx as lx
import larmorx.pipelines.larmorprepx.confounds  # lx.pipelines, for NAMESPACES
import larmorx.pipelines.larmorprepx.estimators  # lx.pipelines, for NAMESPACES
import larmorx.pipelines.larmorprepx.fieldmaps  # lx.pipelines, for NAMESPACES
from larmorx import _core, _replica
from larmorx.freesurfer import _programs as _freesurfer_programs
from larmorx.io import NiftiHeader
from larmorx.transforms import ItkTransform

GOLDEN_JSON = Path(__file__).with_name("golden.json")

#: Values kept per array output, at fixed positions, to measure a mismatch (``sample``).
N_SAMPLES = 8

# ------------------------------------------------------------------------------------------------
# Deterministic inputs

_U64 = np.uint64


def splitmix64(seed: int, n: int) -> np.ndarray:
    """``n`` pseudo-random 64-bit integers: SplitMix64 (Steele, Lea and Flood 2014) started at
    ``seed``. Unsigned numpy arithmetic wraps modulo 2⁶⁴ on every platform. The AFNI
    replicas' golden test (``crates/larmorx-cli/tests/afni_replica_golden.rs``) uses the same
    generator."""
    x = np.arange(1, n + 1, dtype=_U64) * _U64(0x9E3779B97F4A7C15) + _U64(seed)
    x = (x ^ (x >> _U64(30))) * _U64(0xBF58476D1CE4E5B9)
    x = (x ^ (x >> _U64(27))) * _U64(0x94D049BB133111EB)
    return x ^ (x >> _U64(31))


def ints(seed: int, shape: tuple[int, ...], lo: int, hi: int) -> np.ndarray:
    """Integers in ``[lo, hi)`` (int64), in Fortran order."""
    n = math.prod(shape)
    values = (splitmix64(seed, n) % _U64(hi - lo)).astype(np.int64) + np.int64(lo)
    return values.reshape(shape, order="F")


def _centred(shape: tuple[int, ...]) -> list[np.ndarray]:
    """Twice each voxel's offset from the grid centre (exact integers)."""
    idx = np.indices(shape, dtype=np.int64)
    return [2 * idx[d] - (shape[d] - 1) for d in range(len(shape))]


def ellipsoid(shape: tuple[int, ...], num: int, den: int, shift: int = 0) -> np.ndarray:
    """The voxels inside the ellipsoid inscribed in the grid, scaled by ``num/den`` and moved
    ``shift`` voxels along the first axis (integer arithmetic only)."""
    c = _centred(shape)
    c[0] = c[0] - 2 * shift
    radii = [n - 1 for n in shape]
    prod = math.prod(radii)
    q = sum(c[d] * c[d] * (prod // radii[d]) ** 2 for d in range(len(shape)))
    return q * den * den <= (prod * num) ** 2


def phantom(shape: tuple[int, ...], seed: int, shift: int = 0) -> np.ndarray:
    """A head-like integer volume: noise, a head, a brighter brain with an intensity gradient
    and a dark ventricle."""
    head = ellipsoid(shape, 9, 10, shift).astype(np.int64)
    brain = ellipsoid(shape, 7, 10, shift).astype(np.int64)
    vent = ellipsoid(shape, 2, 10, shift).astype(np.int64)
    i = np.indices(shape, dtype=np.int64)[0]
    return ints(seed, shape, 0, 32) + 300 * head + 400 * brain - 450 * vent + 3 * i * head


def _mat3(a: list[list[float]], b: list[list[float]]) -> list[list[float]]:
    """``a @ b`` for 3×3 lists, in Python floats in a fixed order (numpy's matrix products go
    through BLAS, whose last bits depend on the platform)."""
    return [
        [a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j] for j in range(3)]
        for i in range(3)
    ]


#: An oblique rotation with rational cosines (3-4-5 and 5-12-13 triangles).
ROTATION = _mat3(
    [[3 / 5, -4 / 5, 0.0], [4 / 5, 3 / 5, 0.0], [0.0, 0.0, 1.0]],
    [[1.0, 0.0, 0.0], [0.0, 12 / 13, -5 / 13], [0.0, 5 / 13, 12 / 13]],
)


def affine(
    shape: tuple[int, ...],
    zooms: tuple[float, float, float],
    centre: tuple[float, float, float] = (0.0, 0.0, 0.0),
    oblique: bool = True,
) -> np.ndarray:
    """A voxel-to-RAS affine for a grid of ``shape``: ``ROTATION`` (or the identity) times the
    voxel sizes, with the grid's centre at ``centre`` (Python floats, in a fixed order)."""
    a = np.eye(4)
    for i in range(3):
        middle = 0.0
        for j in range(3):
            column = (ROTATION[i][j] if oblique else float(i == j)) * zooms[j]
            a[i, j] = column
            middle = middle + column * ((shape[j] - 1 if j < len(shape) else 0) / 2)
        a[i, 3] = centre[i] - middle
    return a


def header_for(data: np.ndarray, aff: np.ndarray, **fields: Any) -> NiftiHeader:
    """The header larmorx would write for ``data``, with ``fields`` changed."""
    raw = _core.nifti_header_for_image(list(data.shape), data.dtype.name, aff, None, None)
    return NiftiHeader.from_dict(raw).replace(**fields)


def _frozen(img: lx.Image) -> lx.Image:
    img.data.setflags(write=False)
    return img


SHAPE3 = (24, 20, 16)
SHAPE4 = (16, 14, 12, 4)
#: 3dTshift needs at least 5 time points (AFNI refuses fewer), so its series has 10.
SHAPE_TSHIFT = (8, 6, 5, 10)
SHAPE2 = (32, 24)
#: The grid ``apply_transforms`` resamples onto (axis-aligned, 2.2 mm).
REFERENCE = (20, 18, 14)


@functools.cache
def anat() -> lx.Image:
    """3D float32 on an oblique 2 × 2.5 × 3 mm grid; values ``(4·phantom + noise) / 7``."""
    v = (phantom(SHAPE3, 1) * 4 + ints(2, SHAPE3, 0, 7)) / 7
    return _frozen(
        lx.Image(v.astype(np.float32), affine(SHAPE3, (2.0, 2.5, 3.0), (1.5, -2.25, 0.75)))
    )


@functools.cache
def anat2() -> lx.Image:
    """A second 3D image on the same grid (another seed, shifted one voxel)."""
    v = (phantom(SHAPE3, 3, shift=1) * 3 + ints(4, SHAPE3, 0, 11)) / 11 + 0.5
    return _frozen(anat().with_data(v.astype(np.float32)))


@functools.cache
def signed() -> lx.Image:
    """``anat - 40``: negative and positive values."""
    return _frozen(anat().with_data((anat().data.astype(np.float64) - 40).astype(np.float32)))


@functools.cache
def probability() -> lx.Image:
    """Values in ``(0, 1]``, multiples of 1/1000."""
    v = ints(5, SHAPE3, 1, 1001) / 1000
    return _frozen(anat().with_data(v.astype(np.float32)))


@functools.cache
def mask() -> lx.Image:
    """A uint8 brain mask with a jagged edge, an enclosed hole and a separate 8-voxel blob."""
    brain = ellipsoid(SHAPE3, 7, 10)
    shell = brain & ~ellipsoid(SHAPE3, 6, 10)
    m = brain & ~(shell & (ints(6, SHAPE3, 0, 3) == 0)) & ~ellipsoid(SHAPE3, 2, 10)
    m[1:3, 1:3, 1:3] = True
    return _frozen(anat().with_data(m.astype(np.uint8)))


@functools.cache
def labels() -> lx.Image:
    """int16 labels: 1-4 by quadrant inside the brain, 5 in the ventricle, 0 outside."""
    c = _centred(SHAPE3)
    lab = 1 + (c[0] > 0).astype(np.int64) + 2 * (c[1] > 0).astype(np.int64)
    lab = np.where(ellipsoid(SHAPE3, 7, 10), lab, 0)
    lab = np.where(ellipsoid(SHAPE3, 2, 10), 5, lab)
    return _frozen(anat().with_data(lab.astype(np.int16)))


@functools.cache
def labels2() -> lx.Image:
    """``labels`` moved one voxel along the first axis (a moving label image)."""
    return _frozen(labels().with_data(np.roll(labels().data, 1, axis=0)))


def point_set(shift: int) -> tuple[np.ndarray, np.ndarray]:
    """Every 5th labelled voxel of ``labels`` as a point of exact coordinates
    ``(2i - 20 + shift, 2j - 18, 3k - 20)`` mm, with its label."""
    lab = labels().data
    idx = np.argwhere(lab > 0)[::5]
    pts = np.stack([2.0 * idx[:, 0] - 20 + shift, 2.0 * idx[:, 1] - 18, 3.0 * idx[:, 2] - 20], 1)
    return pts, lab[tuple(idx.T)].astype(np.int64)


def _points_text(shift: int) -> str:
    """``point_set(shift)`` as ANTs' text point set, with a final newline."""
    pts, lab = point_set(shift)
    rows = [f"{x:.1f} {y:.1f} {z:.1f} {int(v)}" for (x, y, z), v in zip(pts, lab, strict=True)]
    return "\n".join(rows) + "\n"


@functools.cache
def plane() -> lx.Image:
    """2D float32 (32 × 24); the affine places it in the z = 0 plane."""
    v = (phantom(SHAPE2, 7) * 2 + ints(8, SHAPE2, 0, 5)) / 3
    return _frozen(lx.Image(v.astype(np.float32), affine(SHAPE2, (1.5, 2.0, 1.0), oblique=False)))


@functools.cache
def plane2() -> lx.Image:
    """A second 2D image on the plane's grid (another seed, shifted one pixel)."""
    v = (phantom(SHAPE2, 12, shift=1) * 3 + ints(13, SHAPE2, 0, 7)) / 4 + 0.25
    return _frozen(plane().with_data(v.astype(np.float32)))


@functools.cache
def bold() -> lx.Image:
    """4D float32 (16 × 14 × 12 × 4, TR 2 s) on an oblique 3 mm grid: one volume moved by
    fractions of a voxel (weighted averages of shifted copies) and noise."""
    shape = SHAPE4[:3]
    base = phantom(shape, 9).astype(np.float64)
    vols = [
        base,
        (3 * base + np.roll(base, 1, axis=0)) / 4,
        (base + np.roll(base, 1, axis=1)) / 2,
        (3 * base + np.roll(base, -1, axis=2)) / 4 + ints(10, shape, 0, 64) / 64,
    ]
    data = np.stack(vols, axis=-1).astype(np.float32)
    aff = affine(shape, (3.0, 3.0, 3.25), (-0.5, 1.25, -1.0))
    hdr = header_for(data, aff, pixdim=(1.0, 3.0, 3.0, 3.25, 2.0, 1.0, 1.0, 1.0), xyzt_units=10)
    return _frozen(lx.Image(np.asfortranarray(data), aff, hdr))


# --- antsAI's blob alignment ------------------------------------------------------------------

#: The blob planes (32,400 pixels): ``antsAI -b`` compares blobs by patches of radius 20 pixels,
#: so the blobs lie at least 23 pixels inside every edge, rotated or not.
BLOB_SHAPE = (180, 180)


def _blob_params(seed: int, n: int = 20) -> list[tuple[float, float, int, int]]:
    """``n`` blobs: centre (fractions of a pixel), radius 5-9 and amplitude 80-200."""
    v = splitmix64(seed, 5 * n)
    out = []
    for k in range(n):
        x = 44 + int(v[5 * k] % _U64(92)) + int(v[5 * k + 1] % _U64(8)) / 8
        y = 44 + int(v[5 * k + 2] % _U64(92)) + int(v[5 * k + 1] % _U64(5)) / 5
        out.append((x, y, 5 + int(v[5 * k + 3] % _U64(5)), 80 + int(v[5 * k + 4] % _U64(121))))
    return out


@functools.cache
def blob_plane(move: str = "fixed") -> lx.Image:
    """2D float32 (180 × 180, ITK's identity direction): 20 blobs, each ``a·(1 − r²/R²)²``
    inside radius ``R``, over a background of 10 with integer noise (quarters, 0-1.75).
    ``move``: ``"shift"`` moves the blobs (3, −2) pixels; ``"rotated"`` turns them by
    2·atan(0.04) (4.6°: cosine and sine rational) about the centre and moves them (2, 1)."""
    c, s = (1 - 0.04 * 0.04) / (1 + 0.04 * 0.04), 2 * 0.04 / (1 + 0.04 * 0.04)
    mid = (BLOB_SHAPE[0] - 1) / 2
    i, j = np.indices(BLOB_SHAPE, dtype=np.float64)
    v = 10.0 + ints(41, BLOB_SHAPE, 0, 8) / 4
    for x, y, r, amp in _blob_params(40):
        if move == "shift":
            x, y = x + 3, y - 2
        elif move == "rotated":
            dx, dy = x - mid, y - mid
            x, y = mid + c * dx - s * dy + 2, mid + s * dx + c * dy + 1
        q = np.maximum(1.0 - ((i - x) * (i - x) + (j - y) * (j - y)) / (r * r), 0.0)
        v = v + amp * (q * q)
    aff = np.diag([-1.0, -1.0, 1.0, 1.0])
    return _frozen(lx.Image(np.asfortranarray(v.astype(np.float32)), aff))


# --- Atropos' inputs ---------------------------------------------------------------------------


@functools.cache
def tissues() -> lx.Image:
    """Atropos' input: three tissues in nested ellipsoids (40, 100 and 160) with integer noise
    (0-39) and a background of noise, on ``anat``'s grid."""
    level = (
        40 * ellipsoid(SHAPE3, 9, 10).astype(np.int64)
        + 60 * ellipsoid(SHAPE3, 6, 10).astype(np.int64)
        + 60 * ellipsoid(SHAPE3, 3, 10).astype(np.int64)
    )
    v = level + ints(31, SHAPE3, 0, 40)
    return _frozen(anat().with_data(v.astype(np.float32)))


@functools.cache
def tissues2() -> lx.Image:
    """A second contrast of ``tissues`` (bright, middle, dark) with its own noise."""
    level = (
        150 * ellipsoid(SHAPE3, 9, 10).astype(np.int64)
        - 50 * ellipsoid(SHAPE3, 6, 10).astype(np.int64)
        - 50 * ellipsoid(SHAPE3, 3, 10).astype(np.int64)
    )
    v = level + ints(32, SHAPE3, 0, 30)
    return _frozen(anat().with_data(v.astype(np.float32)))


@functools.cache
def tissue_mask() -> lx.Image:
    """The outer ellipsoid of ``tissues`` (uint8)."""
    return _frozen(anat().with_data(ellipsoid(SHAPE3, 9, 10).astype(np.uint8)))


@functools.cache
def tissue_labels() -> lx.Image:
    """The tissues' labels (1 outer, 2 middle, 3 inner; 0 outside), int16."""
    lab = (
        ellipsoid(SHAPE3, 9, 10).astype(np.int64)
        + ellipsoid(SHAPE3, 6, 10).astype(np.int64)
        + ellipsoid(SHAPE3, 3, 10).astype(np.int64)
    )
    return _frozen(anat().with_data(lab.astype(np.int16)))


def tissue_prior(c: int) -> lx.Image:
    """Class ``c``'s prior probability: 0.75 on its tissue, 0.125 elsewhere, plus multiples of
    1/200 of noise."""
    lab = tissue_labels().data
    v = np.where(lab == c, 0.75, 0.125) + ints(33 + c, SHAPE3, 0, 10) / 200
    return _frozen(anat().with_data(v.astype(np.float32)))


@functools.cache
def tissue_brain() -> lx.Image:
    """FAST's input (a brain-extracted T1-like image): ``tissues`` inside its outer ellipsoid
    (CSF 40, grey matter 100, white matter 160, with noise 0-39), 0 outside."""
    v = np.where(ellipsoid(SHAPE3, 9, 10), tissues().data, 0)
    return _frozen(anat().with_data(v.astype(np.float32)))


@functools.cache
def tissue_brain2() -> lx.Image:
    """FAST's second channel: ``tissues2`` (a T2-like contrast) inside the same brain, 0
    outside."""
    v = np.where(ellipsoid(SHAPE3, 9, 10), tissues2().data, 0)
    return _frozen(anat().with_data(v.astype(np.float32)))


@functools.cache
def tissue_brain_bright() -> lx.Image:
    """``tissue_brain`` with one white-matter voxel at 2^24: the maximum FAST's own mask leaves
    out (FSL-103)."""
    v = tissue_brain().data.copy()
    v[12, 10, 8] = 2.0**24
    return _frozen(anat().with_data(v))


#: topup's pair: 16 x 16 x 8 voxels of 3 mm, two volumes.
SHAPE_PAIR = (16, 16, 8)


def _blip(seed: int, shift: int) -> np.ndarray:
    """A head (200 inside, 100 more in its core, integer noise 0-19) moved ``shift`` voxels
    along y, as a phase encoding along y displaces it."""
    s = (SHAPE_PAIR[1], SHAPE_PAIR[0], SHAPE_PAIR[2])
    v = 200 * ellipsoid(s, 8, 10, shift).astype(np.int64)
    v = v + 100 * ellipsoid(s, 4, 10, shift).astype(np.int64) + ints(seed, s, 0, 20)
    return np.swapaxes(v, 0, 1).astype(np.float32)


@functools.cache
def blip(direction: str) -> lx.Image:
    """One volume of topup's pair: ``"up"`` (moved +1 voxel along y) or ``"down"`` (-1)."""
    v = _blip(61, 1) if direction == "up" else _blip(62, -1)
    aff = affine(SHAPE_PAIR, (3.0, 3.0, 3.0), oblique=False)
    return _frozen(lx.Image(np.asfortranarray(v), aff))


@functools.cache
def blip_pair() -> lx.Image:
    """topup's input: the two volumes of :func:`blip` (phase encodings +y and -y)."""
    v = np.stack([blip("up").data, blip("down").data], axis=-1)
    return _frozen(blip("up").with_data(np.asfortranarray(v)))


@functools.cache
def blip_series() -> lx.Image:
    """applytopup's 4D input: three volumes of ``blip("up")``, the later ones brighter."""
    up = blip("up").data
    v = np.stack([up, up + 10, up + 20], axis=-1)
    return _frozen(blip("up").with_data(np.asfortranarray(v)))


# --- fslmaths' and fslstats' clean-room originals ----------------------------------------------


@functools.cache
def anat_nan() -> lx.Image:
    """``signed`` with five non-finite voxels (NaN at three, +inf and -inf at one each): the
    filters', reductions' and statistics' NaN paths (every NaN they make from numbers is x86-64's
    default NaN on every platform)."""
    v = signed().data.copy()
    for at, x in (((3, 4, 5), np.nan), ((12, 10, 8), np.nan), ((16, 3, 10), np.nan),
                  ((20, 15, 3), np.inf), ((5, 17, 12), -np.inf)):  # fmt: skip
        v[at] = x
    return _frozen(signed().with_data(v))


@functools.cache
def bold_nan() -> lx.Image:
    """``bold`` with one voxel NaN in its second volume and one +inf in its third."""
    v = bold().data.copy()
    v[4, 5, 6, 1] = np.nan
    v[10, 3, 2, 2] = np.inf
    return _frozen(bold().with_data(np.asfortranarray(v)))


@functools.cache
def tensor6() -> lx.Image:
    """``-tensor_decomp``'s input: six volumes (Dxx, Dxy, Dxz, Dyy, Dyz, Dzz) of 6 x 5 x 4
    voxels (the operation needs six; 720 voxels in all), diagonally dominant, multiples of
    1/1000; one voxel all zero."""
    shape = (6, 5, 4)
    diag = [(ints(40 + k, shape, 500, 3000) / 1000) for k in range(3)]
    off = [(ints(43 + k, shape, -300, 300) / 1000) for k in range(3)]
    v = np.stack([diag[0], off[0], off[1], diag[1], off[2], diag[2]], axis=-1)
    v[0, 0, 0, :] = 0
    aff = affine(shape, (2.0, 2.0, 2.0), oblique=False)
    data = np.asfortranarray(v.astype(np.float32))
    return _frozen(lx.Image(data, aff, header_for(data, aff)))


def _write_analyze(path: Path) -> None:
    """A big-endian int16 ANALYZE 7.5 pair (12 x 10 x 8) whose voxel sizes' product is negative
    (-2, 2, 2: FSL reads it radiologically, without the x reversal) and whose scale field
    (``funused1``) is 0.5, which FSL does not apply; written byte by byte (``lx.save`` writes
    NIfTI)."""
    import struct

    shape = (12, 10, 8)
    h = bytearray(348)
    struct.pack_into(">i", h, 0, 348)
    struct.pack_into(">i", h, 32, 16384)
    h[38] = ord("r")
    struct.pack_into(">8h", h, 40, 3, *shape, 1, 0, 0, 0)
    struct.pack_into(">2h", h, 70, 4, 16)
    struct.pack_into(">8f", h, 76, 0.0, -2.0, 2.0, 2.0, 1.0, 0.0, 0.0, 0.0)
    struct.pack_into(">2f", h, 108, 0.0, 0.5)
    v = ints(43, shape, 0, 50) + 200 * ellipsoid(shape, 7, 10) + 6 * np.indices(shape)[0]
    path.write_bytes(bytes(h))
    path.with_suffix(".img").write_bytes(v.astype(">i2").tobytes(order="F"))


def _series_values() -> np.ndarray:
    """Integer time series with a trend and a slice- and voxel-dependent oscillation."""
    shape = SHAPE_TSHIFT
    idx = np.indices(shape, dtype=np.int64)
    v = idx[0] + shape[0] * (idx[1] + shape[1] * idx[2])
    t = idx[3]
    return 800 + 3 * v + 5 * ((7 * t + 3 * v) % 11) + 2 * t + ints(11, shape, 0, 7)


@functools.cache
def series() -> lx.Image:
    """The 3dTshift input as float32 in memory (TR 2 s, no slice timing in the header)."""
    shape = SHAPE_TSHIFT
    data = (_series_values() / 4).astype(np.float32)
    aff = affine(shape, (2.0, 2.0, 3.0), oblique=False)
    hdr = header_for(data, aff, pixdim=(1.0, 2.0, 2.0, 3.0, 2.0, 1.0, 1.0, 1.0), xyzt_units=10)
    return _frozen(lx.Image(np.asfortranarray(data), aff, hdr))


#: An ITK affine transform (matrix, translation, centre; LPS), close to the identity. The
#: centre is not a multiple of a power of two, so nitransforms' matrix products round.
AFFINE_XFM = ItkTransform(
    "AffineTransform_double_3_3",
    np.array([1.02, -0.05, 0.01, 0.04, 0.97, 0.03, -0.02, 0.06, 1.01, 1.5, -2.25, 0.75]),
    np.array([0.3, -1.1, 2.7]),
)
#: A rigid transform (versor and translation) for an inverted ``-t [file,1]``.
RIGID_XFM = ItkTransform(
    "Euler3DTransform_double_3_3",
    np.array([0.03, -0.02, 0.05, -1.0, 0.5, 1.25]),
    np.array([1.0, 2.0, -0.5, 0.0]),
)
FIELD_SIZE = (12, 11, 9)
FIELD_ORIGIN = (-24.0, -22.0, -18.0)


@functools.cache
def field_xfm() -> ItkTransform:
    """A displacement field (LPS mm, multiples of 1/8 up to ±1.5) on a 4 mm grid."""
    n = math.prod(FIELD_SIZE)
    vectors = ints(12, (3 * n,), -12, 13) / 8
    fixed = [*FIELD_SIZE, *FIELD_ORIGIN, 4.0, 4.0, 4.0, 1, 0, 0, 0, 1, 0, 0, 0, 1]
    return ItkTransform("DisplacementFieldTransform_double_3_3", vectors, np.array(fixed, float))


@functools.cache
def bspline_xfm() -> ItkTransform:
    """A cubic B-spline transform (``antsRegistration``'s ``BSpline`` stage output) of mesh
    2 x 2 x 2 whose valid region is [-30, 30) mm on each LPS axis, its coefficients multiples of
    1/8 up to ±1.5 mm."""
    n = 5 * 5 * 5
    coefficients = ints(13, (3 * n,), -12, 13) / 8
    fixed = [5, 5, 5, -60.0, -60.0, -60.0, 30.0, 30.0, 30.0, 1, 0, 0, 0, 1, 0, 0, 0, 1]
    return ItkTransform("BSplineTransform_double_3_3", coefficients, np.array(fixed, float))


def itk_text(matrices: list[list[float]], centre: str = "0 0 0") -> str:
    """An ITK text transform file with one ``MatrixOffsetTransformBase`` per parameter list
    (parameters written with ``repr``, so they read back exactly)."""
    lines = ["#Insight Transform File V1.0"]
    for i, params in enumerate(matrices):
        lines += [
            f"#Transform {i}",
            "Transform: MatrixOffsetTransformBase_double_3_3",
            "Parameters: " + " ".join(repr(float(p)) for p in params),
            f"FixedParameters: {centre}",
        ]
    return "\n".join(lines) + "\n"


#: Head-motion-like affines (LPS), one per volume of ``bold()``.
HMC_PARAMS = [
    [1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0],
    [0.9995, -0.03, 0.0, 0.03, 0.9995, 0.0, 0.0, 0.0, 1.0, 0.4, -0.25, 0.1],
    [1.0, 0.0, 0.02, 0.0, 1.0, 0.0, -0.02, 0.0, 1.0, -0.3, 0.6, 0.0],
    [0.999, 0.01, -0.01, -0.01, 0.999, 0.04, 0.01, -0.04, 0.999, 0.2, 0.1, -0.5],
]
#: An affine from the BOLD reference to an anatomical image (LPS).
COREG_PARAMS = [0.98, 0.07, -0.02, -0.06, 1.01, 0.05, 0.03, -0.04, 0.99, 2.5, -1.75, 3.0]


class Inputs:
    """Input files, written on first use into ``root`` and shared by the cases."""

    def __init__(self, root: Path) -> None:
        self.root = root

    def file(self, name: str) -> str:
        path = self.root / name
        if not path.exists():
            _WRITERS[name](path)
        return os.fspath(path)


def _write_scaled_series(path: Path) -> None:
    """The 3dTshift series as int16 with ``scl_slope`` 0.25 (``lx.save`` never scales)."""
    img = series()
    data = np.asfortranarray(_series_values().astype(np.int16))
    fields = img.header.replace(datatype=4, bitpix=16, scl_slope=0.25, scl_inter=0.0).to_dict()
    _core.nifti_write(os.fspath(path), data, fields, 2, 1)


def _write_negative_series(path: Path) -> None:
    """The 3dTshift series as int16 with a negative ``scl_slope`` (-0.25)."""
    img = series()
    data = np.asfortranarray(_series_values().astype(np.int16))
    fields = img.header.replace(datatype=4, bitpix=16, scl_slope=-0.25, scl_inter=0.0).to_dict()
    _core.nifti_write(os.fspath(path), data, fields, 2, 1)


def _write_slope_inter_series(path: Path) -> None:
    """The 3dTshift series as int16 with ``scl_slope`` 0.25 and ``scl_inter`` 12.5."""
    img = series()
    data = np.asfortranarray(_series_values().astype(np.int16))
    fields = img.header.replace(datatype=4, bitpix=16, scl_slope=0.25, scl_inter=12.5).to_dict()
    _core.nifti_write(os.fspath(path), data, fields, 2, 1)


def _write_metre_series(path: Path) -> None:
    """The 3dTshift series in metres, 1e-4 rad (0.006°) from plumb with an origin: AFNI writes
    it plumb (AFNI-16), its offsets in metres (AFNI-07)."""
    data = np.asfortranarray((_series_values() / 4).astype(np.float32))
    aff = np.array(
        [
            [0.002, 0.0, -3e-7, -0.1],
            [0.0, 0.002, 0.0, 0.05],
            [2e-7, 0.0, 0.003, 0.02],
            [0.0, 0.0, 0.0, 1.0],
        ]
    )
    hdr = header_for(data, aff, pixdim=(1.0, 0.002, 0.002, 0.003, 2.0, 1.0, 1.0, 1.0), xyzt_units=9)
    lx.save(lx.Image(data, aff, hdr), path)


def _write_tiny_times_series(path: Path) -> None:
    """The 3dTshift series with header slice timing 0.5 ms apart beyond a 1 ms TR: a copy of
    the input, keeping slice times all within 3 ms of 0 (AFNI-08)."""
    img = series()
    hdr = img.header.replace(
        dim_info=48,
        slice_code=1,
        slice_start=0,
        slice_end=4,
        slice_duration=0.0005,
        pixdim=(1.0, 2.0, 2.0, 3.0, 0.001, 1.0, 1.0, 1.0),
    )
    lx.save(lx.Image(img.data, img.affine, hdr), path)


def _write_warp(path: Path) -> None:
    """``field_xfm()`` as ANTs writes a displacement field: a 5D NIfTI vector image."""
    t = field_xfm()
    vectors = np.asfortranarray(
        np.stack([t.parameters[c::3].reshape(FIELD_SIZE, order="F") for c in range(3)], -1)
    )[:, :, :, np.newaxis, :]
    aff = np.diag([-4.0, -4.0, 4.0, 1.0])  # the field's LPS grid (FIELD_ORIGIN) in RAS
    aff[:3, 3] = (-FIELD_ORIGIN[0], -FIELD_ORIGIN[1], FIELD_ORIGIN[2])
    hdr = header_for(vectors, aff, intent_code=1007)
    lx.save(lx.Image(vectors, aff, hdr), path)


def _write_composite(path: Path) -> None:
    lx.transforms.write(
        path,
        [
            ItkTransform("CompositeTransform_double_3_3", np.zeros(0), np.zeros(0)),
            AFFINE_XFM,
            field_xfm(),
        ],
    )


_WRITERS: dict[str, Callable[[Path], None]] = {
    "anat.nii": lambda p: lx.save(anat(), p),
    "anat2.nii": lambda p: lx.save(anat2(), p),
    "signed.nii": lambda p: lx.save(signed(), p),
    "probability.nii": lambda p: lx.save(probability(), p),
    "mask.nii": lambda p: lx.save(mask(), p),
    "labels.nii": lambda p: lx.save(labels(), p),
    "labels2.nii": lambda p: lx.save(labels2(), p),
    "mask2.nii": lambda p: lx.save(mask().with_data(np.roll(mask().data, 1, axis=0)), p),
    "points.txt": lambda p: p.write_text(_points_text(0)),
    "points2.txt": lambda p: p.write_text(_points_text(1)),
    "plane.nii": lambda p: lx.save(plane(), p),
    "plane2.nii": lambda p: lx.save(plane2(), p),
    "plane_mask.nii": lambda p: lx.save(
        plane().with_data(ellipsoid(SHAPE2, 3, 5).astype(np.uint8)), p
    ),
    "bold.nii": lambda p: lx.save(bold(), p),
    "bold_mask.nii": lambda p: lx.save(
        lx.Image(ellipsoid(SHAPE4[:3], 3, 5).astype(np.uint8), bold().affine), p
    ),
    "blobs.nii": lambda p: lx.save(blob_plane(), p),
    "blobs_shift.nii": lambda p: lx.save(blob_plane("shift"), p),
    "blobs_rotated.nii": lambda p: lx.save(blob_plane("rotated"), p),
    "tissues.nii": lambda p: lx.save(tissues(), p),
    "tissues2.nii": lambda p: lx.save(tissues2(), p),
    "tissue_mask.nii": lambda p: lx.save(tissue_mask(), p),
    "tissue_labels.nii": lambda p: lx.save(tissue_labels(), p),
    "tissue_prior01.nii": lambda p: lx.save(tissue_prior(1), p),
    "tissue_prior02.nii": lambda p: lx.save(tissue_prior(2), p),
    "tissue_prior03.nii": lambda p: lx.save(tissue_prior(3), p),
    "tissue_brain.nii": lambda p: lx.save(tissue_brain(), p),
    "tissue_brain2.nii": lambda p: lx.save(tissue_brain2(), p),
    "tissue_brain_bright.nii": lambda p: lx.save(tissue_brain_bright(), p),
    "blip_pair.nii": lambda p: lx.save(blip_pair(), p),
    "blip_up.nii": lambda p: lx.save(blip("up"), p),
    "blip_down.nii": lambda p: lx.save(blip("down"), p),
    "blip_series.nii": lambda p: lx.save(blip_series(), p),
    "anat_nan.nii": lambda p: lx.save(anat_nan(), p),
    "bold_nan.nii": lambda p: lx.save(bold_nan(), p),
    "tensor6.nii": lambda p: lx.save(tensor6(), p),
    "analyze_scaled.hdr": _write_analyze,
    "identity.mat": lambda p: p.write_text("1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n"),
    "series.nii": _write_scaled_series,
    "series_negative.nii": _write_negative_series,
    "series_slope_inter.nii": _write_slope_inter_series,
    "series_metre.nii": _write_metre_series,
    "series_tiny_times.nii": _write_tiny_times_series,
    "reference.nii": lambda p: lx.save(
        lx.Image(np.zeros(REFERENCE, np.uint8), affine(REFERENCE, (2.2, 2.2, 2.2), oblique=False)),
        p,
    ),
    "affine.mat": lambda p: lx.transforms.write(p, AFFINE_XFM),
    "rigid.txt": lambda p: lx.transforms.write(p, RIGID_XFM),
    "warp.nii.gz": _write_warp,
    "composite.h5": _write_composite,
    "bspline.txt": lambda p: lx.transforms.write(p, bspline_xfm()),
    "affine_bspline.h5": lambda p: lx.transforms.write(
        p,
        [
            ItkTransform("CompositeTransform_double_3_3", np.zeros(0), np.zeros(0)),
            AFFINE_XFM,
            bspline_xfm(),
        ],
    ),
    "hmc.txt": lambda p: p.write_bytes(itk_text(HMC_PARAMS).encode()),
    "coreg.txt": lambda p: p.write_bytes(itk_text([COREG_PARAMS], "1.7 -0.9 2.3").encode()),
}


# ------------------------------------------------------------------------------------------------
# Outputs and their fingerprints


@dataclass(frozen=True)
class Nifti:
    """A NIfTI file written by a tool: its header bytes (up to ``vox_offset``, extensions
    included) and its data are hashed separately; ``.gz`` files are decompressed first."""

    path: str


@dataclass(frozen=True)
class File:
    """Any other file, hashed as bytes."""

    path: str


def _raw(path: str) -> bytes:
    with open(path, "rb") as f:
        raw = f.read()
    return gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw


def _nifti_parts(path: str) -> tuple[bytes, np.ndarray]:
    header = lx.io.read_header(path)
    raw = _raw(path)
    offset = int(header.vox_offset)
    dtype = header.data_dtype
    if dtype is None:
        raise ValueError(f"{path}: unsupported data type {header.datatype}")
    data = np.frombuffer(raw, dtype=dtype, count=math.prod(header.shape), offset=offset)
    return raw[:offset], data.reshape(header.shape, order="F")


def expand(outputs: dict[str, Any]) -> dict[str, np.ndarray | bytes]:
    """Outputs as arrays and byte strings: a :class:`Nifti` becomes ``<name>:header`` and
    ``<name>:data``, a :class:`File` its bytes, numbers and sequences float64 arrays."""
    out: dict[str, np.ndarray | bytes] = {}
    for name, value in outputs.items():
        if isinstance(value, Nifti):
            header, data = _nifti_parts(value.path)
            out[f"{name}:header"] = header
            out[f"{name}:data"] = data
        elif isinstance(value, File):
            with open(value.path, "rb") as f:
                out[name] = f.read()
        elif isinstance(value, str):
            out[name] = value.encode("utf-8")
        elif isinstance(value, (bytes, np.ndarray)):
            out[name] = value
        else:
            out[name] = np.asarray(value, dtype=np.float64)
    return out


def _system_words(release: str) -> re.Pattern[bytes]:
    """What only the system a case runs on can say: its name, and its release where that is a number no
    result holds (Linux's ``6.8.0-138-generic``; Windows' is ``11``, which stands in many)."""
    words = [rb"(?<![\w./-])(?:Linux|Darwin|Windows_NT)(?![\w./-])"]
    if re.match(r"\d+\.\d+\.\d+-", release):
        words.append(re.escape(release.encode()))
    return re.compile(b"|".join(words))


_SYSTEM = _system_words(platform.release())


def _day_words(day: datetime.date) -> re.Pattern[bytes]:
    """What an output holds only on ``day``: its date with the year, or a line that begins with its weekday."""
    dates = {
        day.strftime(f)
        for f in ("%Y-%m-%d", "%Y/%m/%d", "%d/%m/%Y", "%m/%d/%Y", "%b %d %Y", "%b %e %Y")
    }
    weekday = "(?m:^)" + day.strftime("%a") + r"(?= |$)"
    return re.compile("|".join([*map(re.escape, sorted(dates)), weekday]).encode())


def names_the_day(outputs: dict[str, Any]) -> list[str]:
    """The outputs that hold today's date or weekday, each with its line: tomorrow they differ (2026-12-26:
    `bbregister`'s case had kept the word ``Fri``)."""
    return _found(outputs, _day_words(datetime.datetime.now().date()))


def names_the_system(outputs: dict[str, Any]) -> list[str]:
    """The outputs whose text names the system it runs on, each with its line: no other platform can
    give them (2026-12-25: `bbregister` printed ``Linux``, and GitHub's macOS and Windows runs failed)."""
    return _found(outputs, _SYSTEM)


def _found(outputs: dict[str, Any], words: re.Pattern[bytes]) -> list[str]:
    found = []
    for name, value in outputs.items():
        if isinstance(value, str):
            text = value.encode()
        elif isinstance(value, np.ndarray) and value.dtype == np.uint8:
            text = value.tobytes()
        else:
            text = value if isinstance(value, bytes) else b""
        if m := words.search(text):
            begin = text.rfind(b"\n", 0, m.start()) + 1
            found.append(f"{name}: {text[begin:][:100].splitlines()[0].decode('latin-1')}")
    return found


def canonical_bytes(a: np.ndarray) -> bytes:
    """The array's values, little-endian, in Fortran (index) order."""
    a = np.asarray(a)
    if a.dtype == np.bool_:
        a = a.astype(np.uint8)
    return np.asfortranarray(a.astype(a.dtype.newbyteorder("<"), copy=False)).tobytes(order="F")


def _sample_positions(n: int) -> np.ndarray:
    """``N_SAMPLES`` evenly spread indices into ``n`` values (integer arithmetic, as the AFNI
    replicas' golden test computes them)."""
    return np.array(
        sorted({s * (n - 1) // (N_SAMPLES - 1) for s in range(N_SAMPLES)} if n else ()), np.int64
    )


def fingerprint(value: np.ndarray | bytes) -> dict[str, Any]:
    """SHA-256 and, for arrays, the type, shape, a few values at fixed positions and the
    exact sum (``math.fsum``), to tell how large a mismatch is."""
    if isinstance(value, bytes):
        return {"sha256": hashlib.sha256(value).hexdigest(), "bytes": len(value)}
    a = np.asarray(value)
    if a.dtype == np.bool_:
        a = a.astype(np.uint8)
    a = a.astype(a.dtype.newbyteorder("<"), copy=False)
    flat = a.ravel(order="F")
    finite = flat[np.isfinite(flat)] if a.dtype.kind in "fc" else flat
    return {
        "sha256": hashlib.sha256(canonical_bytes(a)).hexdigest(),
        "dtype": a.dtype.str,
        "shape": list(a.shape),
        "sample": flat[_sample_positions(flat.size)].tobytes().hex(),
        "sum": repr(math.fsum(finite.astype(np.float64).tolist())) if a.dtype.kind != "c" else "",
    }


def fingerprints(outputs: dict[str, Any]) -> dict[str, dict[str, Any]]:
    return {name: fingerprint(v) for name, v in sorted(expand(outputs).items())}


def _ordered(bits: int, width: int) -> int:
    """A float's bits as an integer that increases with the float (for ulp distances)."""
    sign = 1 << (width - 1)
    return sign - (bits & (sign - 1)) if bits & sign else sign + bits


def ulp_distance(a: np.ndarray, b: np.ndarray) -> int:
    """The largest distance in units in the last place between two float arrays."""
    width = a.dtype.itemsize * 8
    ints_a = a.view(f"<u{a.dtype.itemsize}").tolist()
    ints_b = b.view(f"<u{b.dtype.itemsize}").tolist()
    return max(
        (abs(_ordered(x, width) - _ordered(y, width)) for x, y in zip(ints_a, ints_b, strict=True)),
        default=0,
    )


def describe_difference(expected: dict[str, Any], actual: dict[str, Any]) -> str:
    """How two fingerprints of the same array output differ, from their samples and sums."""
    parts = []
    if expected.get("dtype") != actual.get("dtype") or expected.get("shape") != actual.get("shape"):
        return (
            f"type/shape {expected.get('dtype')} {expected.get('shape')} expected, "
            f"{actual.get('dtype')} {actual.get('shape')} found"
        )
    if expected.get("sample") and actual.get("sample") and expected["dtype"][1] != "c":
        dtype = np.dtype(expected["dtype"])
        e = np.frombuffer(bytes.fromhex(expected["sample"]), dtype=dtype)
        a = np.frombuffer(bytes.fromhex(actual["sample"]), dtype=dtype)
        bits = f"<u{dtype.itemsize}"
        differ = int(np.count_nonzero(e.view(bits) != a.view(bits)))
        detail = f"{differ} of {len(e)} sampled values differ"
        if differ and dtype.kind in "fiu":
            with np.errstate(all="ignore"):
                diff = np.abs(e.astype(np.float64) - a.astype(np.float64))
            detail += f", max |difference| {np.nanmax(diff):.6g}"
            if dtype.kind == "f":
                detail += f", max {ulp_distance(e, a)} ulp"
        parts.append(detail)
    if expected.get("sum") and actual.get("sum") and expected["sum"] != actual["sum"]:
        delta = float(actual["sum"]) - float(expected["sum"])
        n = max(math.prod(expected["shape"]), 1)
        parts.append(f"sum differs by {delta:.6g} ({delta / n:.3g} per value)")
    return "; ".join(parts) if parts else "the sampled values and the sum agree"


def mismatched(expected: dict[str, Any], actual: dict[str, Any]) -> set[str]:
    """The outputs whose recorded and actual fingerprints differ (or exist on one side only)."""
    return {
        name
        for name in set(expected) | set(actual)
        if name not in expected
        or name not in actual
        or expected[name]["sha256"] != actual[name]["sha256"]
    }


def compare(expected: dict[str, Any], actual: dict[str, Any]) -> list[str]:
    """The differences between the recorded and the actual fingerprints of a case."""
    problems = []
    for name in sorted(set(expected) | set(actual)):
        if name not in actual:
            problems.append(f"{name}: recorded but not produced")
        elif name not in expected:
            problems.append(f"{name}: produced but not recorded (re-record)")
        elif expected[name]["sha256"] != actual[name]["sha256"]:
            e, a = expected[name], actual[name]
            line = f"{name}: sha256 {e['sha256'][:16]}… expected, {a['sha256'][:16]}… found"
            if "dtype" in e:
                line += f"; {describe_difference(e, a)}"
            else:
                line += f"; {e.get('bytes')} bytes expected, {a.get('bytes')} found"
            problems.append(line)
    return problems


def safe_name(name: str) -> str:
    """``name`` as a file name on every platform: other characters than letters, digits, ``-``,
    ``_`` and ``.`` become ``%xx`` (``cli.ants.ImageMath.%2f`` for ``/``)."""
    return "".join(
        c if c.isascii() and (c.isalnum() or c in "-_.") else f"%{ord(c):02x}" for c in name
    )


def dump(case_id: str, outputs: dict[str, Any], names: set[str], root: Path) -> Path:
    """Save the outputs ``names`` of a case for the CI artifact: arrays as ``.npy``, bytes as
    ``.bin``, and the files the tool wrote. ``scripts/record_golden.py --compare`` reads them
    back."""
    d = root / safe_name(case_id)
    d.mkdir(parents=True, exist_ok=True)
    for name, value in expand(outputs).items():
        if name not in names:
            continue
        if isinstance(value, bytes):
            (d / f"{safe_name(name)}.bin").write_bytes(value)
        else:
            np.save(d / f"{safe_name(name)}.npy", np.asarray(value), allow_pickle=False)
    for name, value in outputs.items():
        parts = {name, f"{name}:header", f"{name}:data"}
        if isinstance(value, (Nifti, File)) and parts & names:
            shutil.copyfile(
                value.path, d / f"{safe_name(name)}{''.join(Path(value.path).suffixes)}"
            )
    return d


# ------------------------------------------------------------------------------------------------
# The registry


@dataclass(frozen=True)
class Context:
    """What a case gets: an empty directory of its own and the shared input files."""

    dir: Path
    inputs: Inputs

    def out(self, name: str) -> str:
        return os.fspath(self.dir / name)

    def file(self, name: str) -> str:
        return self.inputs.file(name)


@dataclass(frozen=True)
class Case:
    id: str
    run: Callable[[Context], dict[str, Any]]
    covers: tuple[str, ...]


CASES: dict[str, Case] = {}

#: What a terminal with FreeSurfer set up holds: its programs find tables, subjects and threads by them.
_FREESURFER_VARIABLES = ("FREESURFER_HOME", "FREESURFER", "SUBJECTS_DIR", "FS_OVERRIDE", "FSFAST_HOME", "FIX_VERTEX_AREA", "OMP_NUM_THREADS")  # fmt: skip


def _without_replicas(fn: Callable[[Context], dict[str, Any]]) -> Callable:
    """``fn`` where no program of FreeSurfer's replicas can be found: these cases are the clean
    rooms', whatever this machine has installed; and without FreeSurfer's own variables, which a case sets
    itself where it needs them."""

    @functools.wraps(fn)
    def run(ctx: Context) -> dict[str, Any]:
        saved_env, saved_dirs = dict(os.environ), _replica.search_dirs
        for name in ("LARMORX_FREESURFER_BIN", *_FREESURFER_VARIABLES):
            os.environ.pop(name, None)
        os.environ["PATH"] = ""
        _replica.search_dirs = list
        try:
            return fn(ctx)
        finally:
            _replica.search_dirs = saved_dirs
            os.environ.clear()
            os.environ.update(saved_env)

    return run


def case(case_id: str, covers: tuple[str, ...] | list[str] = ()) -> Callable:
    def register(fn: Callable[[Context], dict[str, Any]]) -> Callable:
        if case_id in CASES:
            raise ValueError(f"duplicate golden case {case_id!r}")
        run = _without_replicas(fn) if ".freesurfer." in case_id else fn
        CASES[case_id] = Case(case_id, run, tuple(covers))
        return fn

    return register


def cli(*argv: str, upstream_defects: str = "fix") -> str:
    """Run ``larmorx <argv...>`` in process (``larmorx.cli``); its standard output. Tools with a
    replica run the original (the AFNI replicas have their own golden cases, in
    ``crates/larmorx-cli/tests/afni_replica_golden.rs``; the FSL replicas in ``crates-nc``).
    ``upstream_defects`` is set as ``LARMORX_UPSTREAM_DEFECTS`` for the call (D13), and AFNI's
    variables of the test run are removed (``larmorx afni`` reads them, as AFNI does), so that
    the environment of the test run cannot change the result."""
    saved = dict(os.environ)
    for name in list(os.environ):
        if name.upper().startswith(("AFNI_", "NIML_")):
            del os.environ[name]
    os.environ["LARMORX_UPSTREAM_DEFECTS"] = upstream_defects
    try:
        code, out, err = _core.cli_main(["larmorx", *argv], [], "clean-room")
    finally:
        os.environ.clear()
        os.environ.update(saved)
    if code != 0:
        raise RuntimeError(f"larmorx {' '.join(argv)} exited with {code}:\n{err}{out}")
    return out


def cli_status(
    *argv: str, upstream_defects: str = "fix", env: dict[str, str] | None = None
) -> tuple[int, list[str]]:
    """``cli`` for a call that may be refused: its exit status and the defects its standard
    error names (in order, once each), with ``env`` set for the call."""
    saved = dict(os.environ)
    for name in list(os.environ):
        if name.upper().startswith(("AFNI_", "NIML_")):
            del os.environ[name]
    os.environ.update(env or {})
    os.environ["LARMORX_UPSTREAM_DEFECTS"] = upstream_defects
    try:
        code, _, err = _core.cli_main(["larmorx", *argv], [], "clean-room")
    finally:
        os.environ.clear()
        os.environ.update(saved)
    named: list[str] = []
    for d in re.findall(r"\b((?:AFNI|FSL|GLIBC)-\d\d)\b", err):
        if d not in named:
            named.append(d)
    return code, named


def files_under(root: str) -> str:
    """Every file under ``root``, by its relative name with ``/``, one per line."""
    base = Path(root)
    return "\n".join(sorted(p.relative_to(base).as_posix() for p in base.rglob("*") if p.is_file()))


#: D13: the cases below named ``*.reproduce`` run the original programs' defects reproduced
#: (``upstream_defects="reproduce"``); the others run larmorx's default, with the defects
#: corrected (``docs/api/upstream-defects.md``).
REPRODUCE = "reproduce"


def image_outputs(
    name: str, img: lx.Image, *, geometry: bool = False, header: bool = False
) -> dict[str, Any]:
    """An image's data, and its affine and header bytes when the tool computes them."""
    out: dict[str, Any] = {name: img.data}
    if geometry:
        out[f"{name}.affine"] = img.affine
    if header and img.header is not None:
        out[f"{name}.header"] = img.header.to_bytes()
    return out


# --- what must be covered -----------------------------------------------------------------------

#: The public namespaces whose functions need golden cases; classes contribute their public
#: methods (properties and constants are not functions and are not enforced).
NAMESPACES = (
    "lx.ants",
    "lx.afni",
    "lx.freesurfer",
    "lx.fsl",
    "lx.mri",
    "lx.surface",
    "lx.transforms",
    "lx.ndimage",
    "lx.io",
    "lx.sdcflows",
    "lx.tedana",
    "lx.skimage",
    "lx.niworkflows",
    "lx.confounds",
    "lx.dicom",
    "lx.nipype",
    "lx.pipelines.larmorprepx.fieldmaps",
    "lx.pipelines.larmorprepx.estimators",
    "lx.pipelines.larmorprepx.confounds",
    "lx.bids",
    "lx",
    "lx.workbench",
)


def resolve(name: str) -> Any:
    """The object a public name (``lx.ants.fill_holes``, ``lx.io.NiftiHeader.replace``) refers
    to; methods resolve to their functions."""
    parts = name.split(".")
    if parts[0] != "lx":
        raise KeyError(name)
    obj: Any = lx
    for p in parts[1:]:
        obj = inspect.getattr_static(obj, p) if inspect.isclass(obj) else getattr(obj, p)
    if isinstance(obj, (classmethod, staticmethod)):
        obj = obj.__func__
    return obj


def public_functions() -> dict[Any, str]:
    """Every public function and method of :data:`NAMESPACES`, with its first public name."""
    found: dict[Any, str] = {}
    for space in NAMESPACES:
        module = resolve(space) if space != "lx" else lx
        for name in module.__all__:
            if name.startswith("_"):
                continue
            obj = getattr(module, name)
            if inspect.isfunction(obj) or inspect.isbuiltin(obj):
                found.setdefault(obj, f"{space}.{name}")
            elif inspect.isclass(obj) and obj.__module__.startswith("larmorx"):
                for attr, value in vars(obj).items():
                    fn = value.__func__ if isinstance(value, (classmethod, staticmethod)) else value
                    if not attr.startswith("_") and inspect.isfunction(fn):
                        found.setdefault(fn, f"{space}.{name}.{attr}")
    return found


def cli_tools() -> list[str]:
    """``"cli:<family> <tool>"`` for every tool of the ``larmorx`` command line."""
    names = []
    for family, tools in _core.cli_tools():
        # (A program without a family: ``larmorx dcm2niix``.)
        names += [f"cli:{family} {tool}" for tool in tools] or [f"cli:{family}"]
    return names


def image_math_operations() -> list[str]:
    return [f"imagemath:{op}" for op in lx.ants.image_math_operations()]


#: The public functions that run a tool which has only a replica (no clean-room original yet),
#: with the tool: the replica's program is not installed where these tests run, so their golden
#: cases are the replica's own (``crates-nc/larmorx-nc-cli/tests/golden.rs``, run on every
#: platform by the replicas' jobs). ``replica_only`` checks that each tool has one there.
#: Since 2026-11-02 every FLIRT program has its clean-room original (part 2 of FLIRT's original),
#: and since 2026-11-03 FAST, topup, applytopup, fslmaths and fslstats have theirs (the cases
#: of ``lx.fsl.fast``, ``lx.fsl.topup``, ``lx.fsl.applytopup`` and the fslmaths and fslstats
#: functions below). ``lx.fsl.fslroi`` and ``lx.fsl.standard_space_roi`` had only their
#: replicas from 2026-11-04 to 2026-11-05, when their clean-room originals came (their cases
#: below). ``lx.fsl.prelude`` ran a tool with only its replica (FSL's prelude) from 2026-11-06
#: until its clean-room original came the next day (its cases below); since 2026-11-06
#: ``lx.afni.volreg`` ran a tool with only its replica (AFNI's 3dvolreg) from 2026-11-06 until its
#: clean-room original came on 2026-11-08 (its cases below). ``lx.tedana.t2smap`` ran tedana's
#: t2smap with only its replica (``larmorx-gpl``, since 2026-11-08, its cases in ``crates-gpl``)
#: until its clean-room original was wired in on 2026-11-12 (its cases below). Since 2026-12-24:
#: FreeSurfer's programs that have no clean room yet, whose functions are written from their
#: descriptions (``validation/wrappers/``); their golden cases are in ``crates-freesurfer``. Since
#: 2026-12-23 ``lx.workbench``'s functions whose commands of Connectome Workbench have no clean room yet.
REPLICA_ONLY_FUNCTIONS: dict[str, str] = {} | {
    f"lx.freesurfer.{name}": f"freesurfer {tool}"
    for name, tool in (
        (n, sys.modules[getattr(_freesurfer_programs, n).__module__].PROGRAM.tool)
        for n in _freesurfer_programs.__all__
        if n.islower()
    )
    # (a program without an entry has a clean room only: `mris_preproc`)
    if (own := _replica.registry().get(("freesurfer", tool))) is not None and not own.original
}

#: The replicas' golden cases: the AFNI replicas' (built into larmorx since 2026-10-29, cases
#: in the larmorx command line's tests, run by ``cargo test`` in every platform's test job), the
#: FSL replicas' and the GPL family's (tedana's t2smap; CI's gpl job runs both workspaces).
AFNI_REPLICA_GOLDEN = (
    Path(__file__).resolve().parents[2] / "crates/larmorx-cli/tests/afni_replica_golden.rs"
)
NC_GOLDEN = Path(__file__).resolve().parents[2] / "crates-nc/larmorx-nc-cli/tests/golden.rs"
GPL_GOLDEN = Path(__file__).resolve().parents[2] / "crates-gpl/larmorx-gpl-cli/tests/golden.rs"
WORKBENCH_GOLDEN = GPL_GOLDEN.with_name("workbench_golden.rs")
REPLICA_GOLDEN = (AFNI_REPLICA_GOLDEN, NC_GOLDEN, GPL_GOLDEN, WORKBENCH_GOLDEN)
#: The tests of FreeSurfer's replicas, which name the program they run (CorTechs' beside FSL's).
FREESURFER_TESTS = ("crates-freesurfer", "crates-nc/larmorx-nc-tkregister2")


def replica_only() -> dict[str, str]:
    """``{key: tool}`` of every command-line tool and public function that has only a replica
    (``larmorx_cli::replica::REPLICAS`` without an original), keyed as :func:`required` keys
    them."""
    out = {
        f"cli:{r['family']} {r['tool']}": f"{r['family']} {r['tool']}"
        for r in _core.replica_registry()
        if not r["original"]
    }
    for name, tool in REPLICA_ONLY_FUNCTIONS.items():
        out[f"fn:{id(resolve(name))}"] = tool
    return out


def required() -> dict[str, str]:
    """Every name that needs a golden case here: ``{key: public name}``. Functions are keyed by
    identity (``fn:<id>``), so aliases (``lx.save``, ``lx.io.save``) count once. The tools and
    functions with only a replica (:func:`replica_only`) have theirs in ``crates-nc`` or
    ``crates-gpl``."""
    out = {key: key for key in [*cli_tools(), *image_math_operations()]}
    for fn, name in public_functions().items():
        out[f"fn:{id(fn)}"] = name
    for key in replica_only():
        out.pop(key, None)
    return out


def covered_key(name: str) -> str:
    """The key of :func:`required` that a ``covers`` entry stands for."""
    if name.startswith(("cli:", "imagemath:")):
        return name
    return f"fn:{id(resolve(name))}"


# ================================================================================================
# The cases
# ================================================================================================

# --- I/O ----------------------------------------------------------------------------------------


@case(
    "io.nifti1",
    covers=(
        "lx.io.save",
        "lx.io.load",
        "lx.io.read_header",
        "lx.io.NiftiHeader.to_dict",
        "lx.io.NiftiHeader.from_dict",
        "lx.io.NiftiHeader.to_bytes",
        "lx.Image.save",
        "lx.as_image",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """An oblique float32 image written uncompressed, memory-mapped back; the header's
    computed geometry (qform quaternion, sform, ITK's view of it)."""
    path = ctx.out("img.nii")
    anat().save(path)
    img = lx.load(path, mmap=True)
    header = lx.io.read_header(path)
    again = NiftiHeader.from_dict(header.to_dict())
    geometry = header.itk_geometry
    return {
        "file": Nifti(path),
        "load": img.data,
        "load.affine": img.affine,
        "header.bytes": again.to_bytes(),
        "header.qform": header.qform,
        "header.sform": header.sform,
        "itk.direction": geometry.direction,
        "itk.origin": np.array(geometry.origin),
        "itk.spacing": np.array(geometry.spacing),
        "as_image": lx.as_image((img.data, img.affine)).affine,
    }


@case(
    "io.nifti1_gz_scaled",
    covers=("lx.io.NiftiHeader.replace", "lx.Image.replace", "lx.Image.with_data"),
)
def _(ctx: Context) -> dict[str, Any]:
    """A 4D int16 image with ``scl_slope``/``scl_inter``, gzip-compressed: the compressed file
    bytes, and the data read back scaled (float64), as float32 and unscaled."""
    img = bold().with_data((bold().data * 4).astype(np.int16))
    header = img.header.replace(datatype=4, bitpix=16, scl_slope=0.5, scl_inter=-3.0)
    img = img.replace(header=header)
    path = ctx.out("img.nii.gz")
    _core.nifti_write(path, np.asfortranarray(img.data), header.to_dict(), 6, 2)
    resaved = ctx.out("resaved.nii.gz")
    lx.save(lx.load(path), resaved, dtype=np.float32, n_threads=3)
    return {
        "file": Nifti(path),
        "file.gz": File(path),
        "scaled": lx.load(path).data,
        "float32": lx.load(path, dtype=np.float32).data,
        "unscaled": lx.load(path, scaled=False).data,
        "resaved.gz": File(resaved),
    }


@case("io.save_nibabel", covers=("lx.io.save_nibabel", "lx.io.nibabel_stored"))
def _(ctx: Context) -> dict[str, Any]:
    """nibabel's scaled writer: a float image (NaN and an infinity included) written in its
    int16 header's type (slope and intercept from the x87-precision path), and the stored
    values of a uint8 scaling without writing."""
    data = (anat().data.astype(np.float32) * np.float32(0.37)) - np.float32(41.5)
    data[0, 0, 0] = np.nan
    data[1, 0, 0] = np.inf
    header = NiftiHeader.from_dict(
        _core.nifti_header_for_image(list(data.shape), "int16", anat().affine, None, None)
    )
    path = ctx.out("scaled.nii.gz")
    lx.io.save_nibabel(lx.Image(data, anat().affine, header), path, n_threads=2)
    stored, slope, inter = lx.io.nibabel_stored(bold().data[..., 0], np.uint8)
    return {
        "file": Nifti(path),
        "file.gz": File(path),
        "stored": stored,
        "scale": np.array([slope, inter]),
    }


@case("io.load_nibabel", covers=("lx.io.load_nibabel", "lx.io.nibabel_affine"))
def _(ctx: Context) -> dict[str, Any]:
    """nibabel's header arithmetic: an oblique qform (the rotation of the rational quaternion
    (2, 1, -1, 3), exact rationals) stored as nibabel's set_qform stores it (numpy's SVD and
    eigh replicated), read back as nibabel's get_qform reads it (x87 extended precision); the
    base affine of a header without codes (its -0.0 translations)."""
    from larmorx.io.nibabel_header import header_for_image

    w, x, y, z = 2.0, 1.0, -1.0, 3.0
    n2 = w * w + x * x + y * y + z * z
    rot = (
        np.array(
            [
                [n2 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                [2 * (x * y + z * w), n2 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                [2 * (x * z - y * w), 2 * (y * z + x * w), n2 - 2 * (x * x + y * y)],
            ]
        )
        / n2
    )
    aff = np.eye(4)
    aff[:3, :3] = rot * np.array([2.5, 2.0, 3.0])
    aff[:3, 3] = [-90.0, 12.5, 33.0]
    data = anat().data.astype(np.float32)
    fields = header_for_image(data.shape, "float32", aff)
    fields.update(qform_code=1, sform_code=0)
    path = ctx.out("qform-only.nii")
    _core.nifti_write(str(path), data, fields, 1, 1)
    img = lx.io.load_nibabel(path)
    base = dict(fields, qform_code=0, sform_code=0)
    return {
        "file": File(path),
        "affine": np.asarray(img.affine),
        "data": img.data,
        "base_affine": lx.io.nibabel_affine(NiftiHeader.from_dict(base)),
    }


@case("io.nifti2")
def _(ctx: Context) -> dict[str, Any]:
    """NIfTI-2: written and read back."""
    path = ctx.out("img.nii")
    lx.save(labels(), path, version=2)
    return {"file": Nifti(path), "load": lx.load(path).data}


@case("io.nibabel", covers=("lx.Image.to_nibabel", "lx.Image.from_nibabel"))
def _(ctx: Context) -> dict[str, Any]:
    """An image converted from nibabel (the header parsed by larmorx) and to nibabel (needs
    nibabel). Only what larmorx computes is hashed: nibabel's own header updates may change
    between its versions."""
    import pytest

    nib = pytest.importorskip("nibabel")
    image = lx.Image.from_nibabel(nib.load(ctx.file("bold.nii")))
    nimg = bold().to_nibabel()
    return {
        **image_outputs("from_nibabel", image, header=True),
        "to_nibabel": np.asanyarray(nimg.dataobj),
        "to_nibabel.affine": np.asarray(nimg.affine),
    }


# --- ANTs: the command line ---------------------------------------------------------------------

#: ImageMath on the 3D inputs: ``{operation: arguments after it}``. ``total`` and ``mean`` print
#: their result.
IMAGE_MATH_3D: dict[str, tuple[str, ...]] = {
    "m": ("anat.nii", "anat2.nii"),
    "+": ("anat.nii", "2.5"),
    "-": ("anat.nii", "anat2.nii"),
    "/": ("anat.nii", "signed.nii"),
    "^": ("anat.nii", "1.5"),
    "exp": ("anat.nii", "0.01"),
    "max": ("anat.nii", "anat2.nii"),
    "abs": ("signed.nii",),
    "addtozero": ("mask.nii", "anat.nii"),
    "overadd": ("anat.nii", "mask.nii"),
    "Decision": ("probability.nii", "anat2.nii"),
    "total": ("anat.nii", "probability.nii"),
    "mean": ("anat.nii",),
    "vtotal": ("anat.nii", "anat2.nii"),
    "Neg": ("signed.nii",),
    "TruncateImageIntensity": ("anat.nii", "0.01", "0.999", "256"),
    "Normalize": ("anat.nii",),
    "RescaleImage": ("signed.nii", "-1", "1"),
    "ThresholdAtMean": ("anat.nii", "0.9"),
    "ReplaceVoxelValue": ("labels.nii", "2", "3", "7"),
    "G": ("anat.nii", "1.5"),
    "Grad": ("anat.nii", "1.2", "1"),
    "Laplacian": ("anat.nii", "1.5", "1"),
    "UnsharpMask": ("anat.nii", "0.7", "1.5", "2", "0"),
    "MD": ("mask.nii", "1"),
    "ME": ("mask.nii", "2"),
    "MO": ("mask.nii", "1"),
    "MC": ("mask.nii", "2"),
    "GD": ("anat.nii", "1"),
    "GE": ("anat.nii", "2"),
    "GO": ("anat.nii", "1"),
    "GC": ("anat.nii", "1"),
    "FillHoles": ("mask.nii", "2"),
    "PadImage": ("anat.nii", "3", "7"),
    "GetLargestComponent": ("mask.nii", "5"),
    "D": ("mask.nii",),
    "MaurerDistance": ("mask.nii", "1"),
    "ExtractContours": ("labels.nii", "1"),
}


#: The operations whose only output is ANTs' defect: with the defects corrected, larmorx
#: refuses them (``vtotal``, ANTS-10), so their case runs them reproduced.
IMAGE_MATH_REPRODUCED_ONLY = ("vtotal",)


def _image_math(ctx: Context, op: str, out: str, upstream_defects: str = "fix") -> dict[str, Any]:
    """ImageMath ``op`` on its :data:`IMAGE_MATH_3D` arguments: the image, and what
    ``total`` and ``mean`` print."""
    args = IMAGE_MATH_3D[op]
    stdout = cli(
        "ants",
        "ImageMath",
        "3",
        out,
        op,
        *(ctx.file(a) if a.endswith(".nii") else a for a in args),
        upstream_defects=upstream_defects,
    )
    result: dict[str, Any] = {"out": Nifti(out)}
    if op in ("total", "mean"):
        result["stdout"] = stdout
    return result


def _image_math_case(op: str) -> None:
    reproduced = op in IMAGE_MATH_REPRODUCED_ONLY
    name = f"cli.ants.ImageMath.{op}" + (".reproduce" if reproduced else "")

    @case(name, covers=("cli:ants ImageMath", f"imagemath:{op}"))
    def _(ctx: Context) -> dict[str, Any]:
        return _image_math(ctx, op, ctx.out("out.nii"), REPRODUCE if reproduced else "fix")


for _op in IMAGE_MATH_3D:
    _image_math_case(_op)


#: ImageMath's other operations (the parts of 2026-12-23 on): the dimension, the name given as
#: the output, the operands, and what the operation writes: files, or ``None`` for what it
#: prints.
IMAGE_MATH_MORE: dict[str, tuple[str, str, tuple[str, ...], tuple[str, ...] | None]] = {
    # values and statistics
    "Byte": ("3", "out.nii", ("anat.nii",), ("out.nii",)),
    "WindowImage": ("3", "out.nii", ("signed.nii", "-20", "30", "0", "1"), ("out.nii",)),
    "SigmoidImage": ("3", "out.nii", ("signed.nii", "7.5", "3"), ("out.nii",)),
    "FlattenImage": ("3", "out.nii", ("anat.nii", "0.4"), ("out.nii",)),
    "Finite": ("3", "out.nii", ("anat_nan.nii", "7"), ("out.nii",)),
    "CorruptImage": ("3", "out.nii", ("anat.nii", "25", "1.5"), ("out.nii",)),
    "PValueImage": ("3", "out.nii", ("signed.nii", "12"), ("out.nii",)),
    "HistogramMatch": ("3", "out.nii", ("anat.nii", "anat2.nii", "64", "9", "1"), ("out.nii",)),
    "NeighborhoodStats": ("3", "out.nii", ("anat.nii", "7", "1"), ("out.nii",)),
    "CorrelationUpdate": ("3", "out.nii", ("anat.nii", "anat2.nii", "1"), ("out.nii",)),
    "PearsonCorrelation": ("3", "none.nii", ("anat.nii", "anat2.nii", "mask.nii"), None),
    "CountVoxelDifference": (
        "3",
        "out.txt",
        ("anat.nii", "anat2.nii", "mask.nii"),
        ("out.txt",),
    ),
    "MinMaxMean": ("3", "none.nii", ("anat.nii",), None),
    "Where": ("2", "none.nii", ("plane_mask.nii", "1"), None),
    "SetOrGetPixel": ("3", "out.nii", ("anat.nii", "-5", "3", "4.5", "-2", "1"), ("out.nii",)),
    "MajorityVoting": (
        "3",
        "out.nii",
        ("0.6", "labels.nii", "labels2.nii", "mask.nii"),
        ("out.nii", "out_Mask.nii"),
    ),
    "MostLikely": ("3", "out.nii", ("0.2", "probability.nii", "mask.nii"), ("out.nii",)),
    "AverageLabels": (
        "3",
        "out.nii",
        ("labels.nii", "labels2.nii", "mask.nii"),
        ("out0001.nii", "out0002.nii"),
    ),
    # grids and headers
    "mresample": ("3", "out.nii", ("reference.nii", "anat.nii"), ("out.nii",)),
    "ExtractSlice": ("3", "out.nii", ("anat.nii", "7"), ("out.nii",)),
    "SetTimeSpacing": ("4", "out.nii", ("bold.nii", "0.8"), ("out.nii",)),
    "ClosestSimplifiedHeaderMatrix": ("3", "out.nii", ("anat.nii",), ("out.nii",)),
    "CoordinateComponentImages": (
        "3",
        "out",
        ("anat.nii",),
        ("out0.nii.gz", "out1.nii.gz", "out2.nii.gz"),
    ),
    "MakeImage": ("3", "out.nii", ("5", "4", "3"), ("out.nii",)),
    "stack": ("4", "out.nii", ("bold.nii", "bold.nii"), ("out.nii",)),
    "stack2": ("3", "out.nii", ("anat.nii", "reference.nii"), ("out.nii",)),
    "TileImages": ("2", "out.nii", ("2", "plane.nii", "blobs.nii", "plane2.nii"), ("out.nii",)),
    "TriPlanarView": ("3", "out.nii", ("anat.nii", "0.05", "0.2", "5"), ("out.nii",)),
    "Project": ("3", "out.nii", ("anat.nii", "1", "0"), ("out.nii",)),
    "Translate": ("3", "out.nii", ("anat.nii", "1.5", "-2.25", "3"), ("out.nii",)),
    "CenterImage2inImage1": ("3", "out.nii", ("reference.nii", "anat.nii"), ("out.nii",)),
    "ReplicateImage": ("2", "out.nii", ("plane.nii", "3", "2.5", "1"), ("out.nii",)),
    "ShiftImageSlicesInTime": ("4", "out.nii", ("bold.nii", "-1"), ("out.nii",)),
    "ConvertVectorToImage": ("2", "out.nii", ("plane_mask.nii", "plane.nii"), ("out.nii",)),
    "ConvertImageToFile": ("2", "out.txt", ("plane.nii", "plane_mask.nii"), ("out.txt",)),
    # time series
    "nvols": ("4", "none.nii", ("bold.nii",), None),
    "TimeSeriesMask": ("4", "out.nii", ("bold.nii", "bold_mask.nii"), ("out.nii",)),
    "TimeSeriesAssemble": ("4", "out.nii", ("2.5", "1", "anat.nii", "anat2.nii"), ("out.nii",)),
    "TimeSeriesDisassemble": ("4", "out.nii", ("bold.nii",), ("out1000.nii", "out1003.nii")),
    "TimeSeriesSubset": ("4", "out.nii", ("bold.nii", "3"), ("out100.nii", "out102.nii")),
    "TimeSeriesSimpleSubtraction": ("4", "out.nii", ("bold.nii", "1"), ("out.nii",)),
    "SplitAlternatingTimeSeries": ("4", "out.nii", ("bold.nii",), ("out0.nii", "out1.nii")),
    "AverageOverDimension": ("4", "out.nii", ("bold.nii", "0"), ("out.nii",)),
    "PCASLQuantifyCBF": ("4", "none.nii", ("bold.nii",), None),
    # tables of a series
    "TimeSeriesToMatrix": ("4", "out.csv", ("bold.nii", "bold_mask.nii"), ("out.csv",)),
    "ComputeTimeSeriesLeverage": ("4", "out.csv", ("course.nii", "4"), ("out.csv",)),
    "ThreeTissueConfounds": (
        "4",
        "out.nii",
        ("course.nii", "course_labels.nii", "1", "2"),
        ("out_compcorr.csv",),
    ),
    "CompCorrAuto": (
        "4",
        "out.nii",
        ("course.nii", "course_mask.nii", "2"),
        ("out_compcorr.csv", "out_corrected.nii", "out_variance.nii"),
    ),
    # perfusion, and interpolation in time
    "PASL": ("4", "out.nii", ("course.nii", "1", "course_m0.nii"), ("out.nii",)),
    "pCASL": ("4", "out.nii", ("course.nii", "0", "course_m0.nii"), ("out.nii",)),
    "PASLQuantifyCBF": ("4", "out.nii", ("course.nii", "course_m0.nii", "TI2=1800"), ("out.nii",)),
    "MTR": ("3", "out.nii", ("anat.nii", "anat2.nii", "mask.nii"), ("out.nii",)),
    "TimeSeriesInterpolationSubtraction": (
        "4",
        "out.nii",
        ("course.nii", "sinc", "0", "out_control.nii", "out_label.nii"),
        ("out.nii", "out_control.nii", "out_label.nii"),
    ),
    "SliceTimingCorrection": ("4", "out.nii", ("course.nii", "0.3", "bspline"), ("out.nii",)),
    # labels
    "LabelStats": ("3", "out.txt", ("labels.nii", "anat.nii"), ("out.txt",)),
    "ROIStatistics": ("3", "out.txt", ("region_names.txt", "labels.nii", "anat.nii"), ("out.txt",)),
    "LabelThickness": ("3", "out.nii", ("labels.nii",), ("out.nii",)),
    "LabelSurfaceArea": ("3", "out.nii", ("labels.nii", "2"), ("out.nii",)),
    "DiceAndMinDistSum": (
        "3",
        "out.txt",
        ("labels.nii", "labels2.nii", "out_distance.nii"),
        ("out.txt", "out.txt.csv", "outmds.nii.gz", "outdice.nii.gz", "out_distance.nii"),
    ),
    "RemoveLabelInterfaces": ("3", "out.nii", ("course_labels.nii",), ("out.nii",)),
    "EnumerateLabelInterfaces": (
        "3",
        "out.nii",
        ("course_labels.nii", "out_colors.nii", "0.05"),
        ("out.nii", "faceout.nii", "out_colors.nii"),
    ),
    "ClusterThresholdVariate": ("3", "out.nii", ("sparse.nii", "mask.nii", "3"), ("out.nii",)),
    "STAPLE": (
        "3",
        "out.nii",
        ("0.5", "labels.nii", "labels2.nii", "mask.nii"),
        ("out0001.nii", "out0002.nii"),
    ),
    "CorrelationVoting": (
        "3",
        "out.nii",
        (
            *(
                [
                    "anat.nii",
                    "anat.nii",
                    "anat2.nii",
                    "signed.nii",
                    "labels.nii",
                    "labels2.nii",
                    "mask.nii",
                ]
            ),
            "2",
        ),
        ("out.nii",),
    ),
    "PureTissueN4WeightMask": ("3", "out.nii", ("probability.nii", "mask.nii"), ("out.nii",)),
    # fronts and filters
    "PropagateLabelsThroughMask": (
        "3",
        "out.nii",
        ("probability.nii", "labels.nii", "40", "2"),
        ("out.nii",),
    ),
    "oldPropagateLabelsThroughMask": (
        "3",
        "out.nii",
        ("probability.nii", "labels.nii", "100", "1"),
        ("out.nii", "out_speed.nii", "out_label.nii"),
    ),
    "FastMarchingExtension": (
        "3",
        "out.nii",
        ("probability.nii", "mask.nii", "anat.nii"),
        ("out.nii",),
    ),
    "Sharpen": ("3", "out.nii", ("anat.nii",), ("out.nii",)),
    "Canny": ("3", "out.nii", ("anat.nii", "1.5", "2", "6"), ("out.nii",)),
    "PeronaMalik": ("3", "out.nii", ("anat.nii", "3", "0.5"), ("out.nii",)),
    "Convolve": ("3", "out.nii", ("anat.nii", "course_labels.nii"), ("out.nii",)),
    "InPaint": ("3", "out.nii", ("probability.nii", "3"), ("out.nii",)),
    "PoissonDiffusion": (
        "3",
        "out.nii",
        ("probability.nii", "mask.nii", "1", "1", "8"),
        ("out.nii",),
    ),
    # vectors and transforms
    "vm": ("3", "out.nii", ("apply_vectors.nii", "apply_vectors.nii"), ("out.nii",)),
    "v+": ("2", "out.nii", ("apply_plane_vectors.nii", "1.5"), ("out.nii",)),
    "v-": ("3", "out.nii", ("apply_vectors.nii", "0.25"), ("out.nii",)),
    "vmresample": ("3", "out.nii", ("apply_vectors.nii", "apply_vectors.nii"), ("out.nii",)),
    "ExtractVectorComponent": ("3", "out.nii", ("apply_vectors.nii", "2"), ("out.nii",)),
    "ComponentToVector": ("3", "out.nii", ("anat.nii", "anat2.nii"), ("out.nii",)),
    "FuseNImagesIntoNDVectorField": (
        "3",
        "out.nii",
        ("anat.nii", "anat2.nii", "signed.nii"),
        ("out.nii",),
    ),
    "SetTimeSpacingWarp": ("3", "out.nii", ("apply_vectors.nii", "2.5"), ("out.nii",)),
    "ReplicateDisplacement": (
        "2",
        "out.nii",
        ("apply_plane_vectors.nii", "3", "2", "1"),
        ("out.nii",),
    ),
    "InvId": ("3", "out.nii", ("apply_vectors.nii", "apply_vectors.nii"), ("out.nii",)),
    "Lipschitz": ("2", "out.nii", ("apply_plane_vectors.nii",), ("out.nii",)),
    "KinematicTensor": ("3", "out.nii", ("apply_vectors.nii", "ls"), ("out.nii",)),
    "ReflectionMatrix": ("3", "out.mat", ("anat.nii", "1"), ("out.mat",)),
    "MakeAffineTransform": ("4", "out.txt", ("1",), ("out.txt",)),
    # tensors
    "4DTensorTo3DTensor": ("3", "out.nii", ("tensor6.nii",), ("out.nii",)),
    "FSLTensorToITK": ("3", "out.nii", ("tensor6.nii",), ("out.nii",)),
    "ITKTensorToFSL": ("3", "out.nii", ("apply_tensors.nii",), ("out.nii",)),
    "ExtractComponentFrom3DTensor": ("3", "out.nii", ("apply_tensors.nii", "xy"), ("out.nii",)),
    "SmoothTensorImage": ("3", "out.nii", ("apply_tensors.nii", "2"), ("out.nii",)),
    "TensorColor": ("3", "out.hdr", ("apply_tensors.nii",), ("out.hdr", "out.img")),
    "TensorFA": ("3", "out.nii", ("apply_tensors.nii",), ("out.nii",)),
    "TensorFANumerator": ("3", "out.nii", ("apply_tensors.nii",), ("out.nii",)),
    "TensorFADenominator": ("3", "out.nii", ("apply_tensors.nii",), ("out.nii",)),
    "TensorIOTest": ("3", "out.nii", ("apply_tensors.nii",), ("out.nii",)),
    "TensorMeanDiffusion": ("3", "out.nii", ("apply_tensors.nii",), ("out.nii",)),
    "TensorRadialDiffusion": ("3", "out.nii", ("apply_tensors.nii",), ("out.nii",)),
    "TensorAxialDiffusion": ("3", "out.nii", ("apply_tensors.nii",), ("out.nii",)),
    "TensorEigenvalue": ("3", "out.nii", ("apply_tensors.nii", "1"), ("out.nii",)),
    "TensorToVector": ("3", "out.nii", ("apply_tensors.nii",), ("out.nii",)),
    "TensorToVectorComponent": ("3", "out.nii", ("apply_tensors.nii", "1"), ("out.nii",)),
    "TensorMask": ("3", "out.nii", ("apply_tensors.nii", "apply_mask.nii", "1"), ("out.nii",)),
    "TensorToPhysicalSpace": ("3", "out.nii", ("apply_tensors.nii",), ("out.nii",)),
    "TensorToLocalSpace": ("3", "out.nii", ("apply_tensors.nii",), ("out.nii",)),
    "ValidTensor": ("3", "out.nii", ("apply_tensors.nii",), ("out.nii",)),
    # metrics, tables, features and headers
    "NeighborhoodCorrelation": ("3", "none.nii", ("anat.nii", "anat2.nii", "2", "mask.nii"), None),
    "NormalizedCorrelation": ("3", "none.nii", ("anat.nii", "anat2.nii"), None),
    "Demons": ("2", "none.nii", ("plane.nii", "plane2.nii"), None),
    "Mattes": ("3", "none.nii", ("anat.nii", "anat2.nii", "16"), None),
    "ConvertImageSetToMatrix": (
        "3",
        "out.csv",
        ("0", "mask.nii", "anat.nii", "anat2.nii"),
        ("out.csv",),
    ),
    "RandomlySampleImageSetToCSV": ("3", "out.csv", ("20", "anat.nii", "anat2.nii"), ("out.csv",)),
    "ConvertImageSetToEigenvectors": (
        "3",
        "out",
        ("2", "labels.nii", "anat.nii", "anat2.nii", "signed.nii"),
        ("outevecs_for_label1.csv", "outavg_for_labels.csv"),
    ),
    "TimeSeriesRegionCorr": ("2", "out.nii", ("plane_mask.nii", "plane.nii", "2"), ("out.nii",)),
    "TimeSeriesRegionSCCA": ("2", "out.nii", ("plane_mask.nii", "plane.nii"), ("out.nii",)),
    "BlobDetector": (
        "3",
        "out.nii",
        ("anat.nii", "12", "anat2.nii", "out_second.nii", "4", "2", "0.5"),
        ("out.nii", "out_second.nii"),
    ),
    "MatchBlobs": (
        "3",
        "out",
        ("anat.nii", "landmarks.nii", "anat2.nii", "12", "2", "0.5"),
        (
            "outlm1.nii.gz",
            "outlm2.nii.gz",
            "outconf2.nii.gz",
            "outtemp_corrmat.csv",
            "outtemp_distmat2.csv",
        ),
    ),
    "ConvertLandmarkFile": ("3", "out.vtk", ("labels.nii",), ("out.vtk",)),
    "CompareHeadersAndImages": ("3", "out.nii", ("reference.nii", "anat_nan.nii"), ("out.nii",)),
    "PH": ("3", "none.nii", ("anat.nii",), None),
}
#: Of these, the ones larmorx refuses with ANTs' defects corrected.
IMAGE_MATH_MORE_REPRODUCED = ("PCASLQuantifyCBF",)


def _image_math_more(op: str) -> None:
    dimension, name, operands, written = IMAGE_MATH_MORE[op]
    reproduced = op in IMAGE_MATH_MORE_REPRODUCED

    @case(
        f"cli.ants.ImageMath.{op}" + (".reproduce" if reproduced else ""),
        covers=("cli:ants ImageMath", f"imagemath:{op}"),
    )
    def _(ctx: Context) -> dict[str, Any]:
        stdout = cli(
            "--n-threads",
            "1",
            "ants",
            "ImageMath",
            dimension,
            ctx.out(name),
            op,
            *(_image_math_operand(ctx, a) for a in operands),
            upstream_defects=REPRODUCE if reproduced else "fix",
        )
        if written is None:
            return {"stdout": stdout}
        return {
            file: Nifti(ctx.out(file))
            if file.endswith((".nii", ".nii.gz"))
            else File(ctx.out(file))
            for file in written
        }


def _image_math_operand(ctx: Context, operand: str) -> str:
    """An input file, a further output (``out_...``) or a word."""
    if operand.startswith("out_"):
        return ctx.out(operand)
    return ctx.file(operand) if operand.endswith((".nii", ".txt")) else operand


for _op in IMAGE_MATH_MORE:
    _image_math_more(_op)


def _course() -> lx.Image:
    """A series of 12 volumes (multiples of 1/8): a mean, a common course and noise in each voxel."""
    shape = (9, 8, 7)
    mean = ints(821, shape, 4000, 8000)[..., None]
    share = ints(822, shape, 0, 5)[..., None]
    steps = np.array([0, 3, 5, 4, 1, -2, -5, -4, -1, 2, 5, 3], np.int64) * 40
    data = (mean + share * steps + ints(823, (*shape, 12), -40, 40)) / 8
    aff = affine(shape, (2.0, 2.5, 3.0), (1.5, -2.25, 0.75))
    data = data.astype(np.float32)
    header = header_for(data, aff)
    pixdim = list(header.pixdim)
    pixdim[4] = 2.5
    return lx.Image(data, aff, header.replace(pixdim=pixdim))


def _course_volume(values: np.ndarray, dtype: type = np.uint8) -> lx.Image:
    return lx.Image(np.asfortranarray(values.astype(dtype)), _course().affine)


def _landmarks() -> np.ndarray:
    """Four landmarks in the inside of ``anat``'s grid."""
    data = np.zeros(SHAPE3, np.uint8, order="F")
    x, y, z = (n // 2 for n in SHAPE3)
    for k, at in enumerate(((x, y, z), (x - 3, y, z), (x, y + 3, z), (x + 2, y - 2, z)), 1):
        data[at] = k
    return data


def _course_labels() -> np.ndarray:
    """Blocks of labels 0 to 3 of 3 x 2 x 2 voxels."""
    i, j, k = np.indices((9, 8, 7))
    return ints(824, (3, 4, 4), 0, 4)[i // 3, j // 2, k // 2]


_WRITERS.update(
    {
        "course.nii": lambda p: lx.save(_course(), p),
        "course_labels.nii": lambda p: lx.save(_course_volume(_course_labels()), p),
        "course_mask.nii": lambda p: lx.save(_course_volume(_course_labels() > 0), p),
        "course_m0.nii": lambda p: lx.save(
            _course_volume(
                ints(825, (9, 8, 7), 0, 3) * 500 + 100 * (_course_labels() > 1), np.int16
            ),
            p,
        ),
        "sparse.nii": lambda p: lx.save(
            anat().with_data((ints(826, SHAPE3, 0, 4) == 0).astype(np.uint8)), p
        ),
        "region_names.txt": lambda p: p.write_bytes(b"First\nSecond\nThird\n"),
        "landmarks.nii": lambda p: lx.save(anat().with_data(_landmarks()), p),
    }
)


@case(
    "cli.ants.ImageMath.Check3TissueLabeling",
    covers=("cli:ants ImageMath", "imagemath:Check3TissueLabeling"),
)
def _(ctx: Context) -> dict[str, Any]:
    """The three labels of a segmentation called 2, 3 and 1, and their posteriors."""
    regions = _course_labels()
    names = ["labels.nii", "posterior1.nii", "posterior2.nii", "posterior3.nii"]
    lx.save(_course_volume(np.array([0, 2, 3, 1])[regions]), ctx.out(names[0]))
    for k in (1, 2, 3):
        prior = (np.where(regions == k, 13, 2) / 16).astype(np.float32)
        lx.save(_course_volume(prior, np.float32), ctx.out(f"prior{k}.nii"))
        posterior = ints(830 + k, regions.shape, 0, 64) / 64
        lx.save(_course_volume(posterior, np.float32), ctx.out(names[k]))
    priors = (ctx.out(f"prior{k}.nii") for k in (1, 2, 3))
    cli("--n-threads", "1", "ants", "ImageMath", "3", ctx.out(names[0]), "Check3TissueLabeling", *priors, *map(ctx.out, names[1:]))  # fmt: skip
    return {name: Nifti(ctx.out(name)) for name in names}


@case("lx.ants.image_math_outputs", covers=("lx.ants.image_math_outputs",))
def _(ctx: Context) -> dict[str, Any]:
    """An operation that writes several images, one that writes text and one that prints."""
    halves = lx.ants.image_math_outputs("SplitAlternatingTimeSeries", bold(), dimension=4)
    text = lx.ants.image_math_outputs("CountVoxelDifference", anat(), anat2(), mask())
    printed = lx.ants.image_math_outputs("PearsonCorrelation", anat(), anat2())
    return {
        "0": halves.images["0"].data,
        "1": halves.images["1"].data,
        "text": text.text,
        "printed": printed.printed,
    }


#: Operations whose corrected and reproduced results are computed by different code: the name
#: given as the output, the operands.
IMAGE_MATH_REPRODUCED: dict[str, tuple[str, str, tuple[str, ...]]] = {
    "PropagateLabelsThroughMask": ("3", "fronts.nii", ("probability.nii", "labels.nii", "40", "2")),
    "KinematicTensor": ("3", "strain.nii", ("apply_vectors.nii", "rs")),
    "TensorToPhysicalSpace": ("3", "physical.nii", ("apply_tensors.nii",)),
    "SmoothTensorImage": ("3", "smooth.nii", ("apply_tensors.nii", "2")),
    "Canny": ("3", "edges.nii", ("anat.nii", "1.5", "2", "6")),
    "BlobDetector": (
        "3",
        "blobs.nii",
        ("anat.nii", "12", "anat2.nii", "out_second.nii", "4", "2", "0.5"),
    ),
}


@case("cli.ants.ImageMath.fields_reproduce", covers=("cli:ants ImageMath",))
def _(ctx: Context) -> dict[str, Any]:
    """Six operations as ANTs computes them (ITK-160, ITK-161, ANTS-225, ANTS-221, ANTS-223,
    ANTS-227, ANTS-112, ANTS-116)."""
    out: dict[str, Any] = {}
    for op, (dimension, name, operands) in IMAGE_MATH_REPRODUCED.items():
        files = (_image_math_operand(ctx, a) for a in operands)
        cli("--n-threads", "1", "ants", "ImageMath", dimension, ctx.out(name), op, *files, upstream_defects=REPRODUCE)  # fmt: skip
        out[name] = Nifti(ctx.out(name))
    return out


@case("cli.ants.ImageMath.ComponentTo3DTensor", covers=("imagemath:ComponentTo3DTensor",))
def _(ctx: Context) -> dict[str, Any]:
    """Tensors from the images of their six elements, which another operation takes out."""
    one = ("--n-threads", "1", "ants", "ImageMath", "3")
    for e in ("xx", "xy", "xz", "yy", "yz", "zz"):
        tensors = ctx.file("apply_tensors.nii")
        cli(*one, ctx.out(f"t{e}.nii"), "ExtractComponentFrom3DTensor", tensors, e)
    out = ctx.out("out.nii")
    cli(*one, out, "ComponentTo3DTensor", ctx.out("t"), ".nii")
    return {"out": Nifti(out)}


@case(
    "cli.ants.ImageMath.FastMarchingSegmentation.reproduce",
    covers=("imagemath:FastMarchingSegmentation",),
)
def _(ctx: Context) -> dict[str, Any]:
    """The operation ANTs has disabled: its text, without the output's name."""
    args = ("3", ctx.out("none.nii"), "FastMarchingSegmentation", ctx.file("anat.nii"))
    said = cli("--n-threads", "1", "ants", "ImageMath", *args, upstream_defects=REPRODUCE)
    return {"stdout": said.replace(ctx.out("none.nii"), "none.nii")}


@case("cli.ants.ImageMath.reproduce", covers=("cli:ants ImageMath",))
def _(ctx: Context) -> dict[str, Any]:
    """``/``, ``total`` and ``mean`` with ANTs' defects reproduced (ANTS-08, ANTS-09): their
    cases' outputs before D13."""
    out: dict[str, Any] = {}
    for op, name in (("/", "divide"), ("total", "total"), ("mean", "mean")):
        result = _image_math(ctx, op, ctx.out(f"{name}.nii"), REPRODUCE)
        out.update({name if k == "out" else f"{name}.{k}": v for k, v in result.items()})
    return out


@case("cli.ants.ImageMath.2d", covers=("cli:ants ImageMath",))
def _(ctx: Context) -> dict[str, Any]:
    """ImageMath on a 2D image (a distance map: dimension-dependent code)."""
    out = ctx.out("out.nii")
    cli("ants", "ImageMath", "2", out, "MaurerDistance", ctx.file("plane_mask.nii"), "1")
    return {"out": Nifti(out)}


@case("cli.ants.ImageMath.4d", covers=("cli:ants ImageMath",))
def _(ctx: Context) -> dict[str, Any]:
    """ImageMath on a 4D image (Gaussian smoothing along time too)."""
    out = ctx.out("out.nii")
    cli("ants", "ImageMath", "4", out, "G", ctx.file("bold.nii"), "1.2")
    return {"out": Nifti(out)}


@case("cli.ants.ThresholdImage", covers=("cli:ants ThresholdImage",))
def _(ctx: Context) -> dict[str, Any]:
    """Inclusive thresholds, and ITK's Otsu (no mask)."""
    a, b = ctx.out("thresholds.nii"), ctx.out("otsu.nii")
    cli("ants", "ThresholdImage", "3", ctx.file("anat.nii"), a, "160", "320", "1", "0")
    cli("ants", "ThresholdImage", "3", ctx.file("anat.nii"), b, "Otsu", "3")
    return {"thresholds": Nifti(a), "otsu": Nifti(b)}


@case("cli.ants.MultiplyImages", covers=("cli:ants MultiplyImages",))
def _(ctx: Context) -> dict[str, Any]:
    out = ctx.out("out.nii")
    cli("ants", "MultiplyImages", "3", ctx.file("anat.nii"), ctx.file("anat2.nii"), out)
    return {"out": Nifti(out)}


def _without_folder(path: str) -> bytes:
    """A file's bytes, with the folder left out of the names it holds (its own, its data file's)."""
    folder = os.path.join(os.path.dirname(path), "")
    return Path(path).read_bytes().replace(os.fsencode(folder), b"")


@case("cli.ants.image_formats", covers=("cli:ants MultiplyImages", "cli:ants ImageMath"))
def _(ctx: Context) -> dict[str, Any]:
    """ITK's image formats beside NIfTI, written plain (every byte but in HDF5 files, whose voxels
    are always compressed) and compressed (read back: deflate's output is the library's)."""
    out: dict[str, Any] = {}
    plain = [".mha", ".mhd", ".nrrd", ".nhdr", ".vtk", ".gipl", ".mgh", ".mrc", ".spr", ".tif"]
    for ending in [*plain, ".nia", ".h5"]:
        name = ctx.out(f"plain{ending.replace('.', '-')}{ending}")
        cli("ants", "MultiplyImages", "3", ctx.file("anat.nii"), "2", name)
        if ending == ".h5":
            continue
        out[f"plain {ending}"] = _without_folder(name)
        beside = {".mhd": ".raw", ".nhdr": ".raw", ".spr": ".sdt"}.get(ending)
        if beside:
            out[f"plain {ending} voxels"] = File(name[: -len(ending)] + beside)
    for ending in (".bmp", ".jpg", ".pic", ".lsm"):
        name = ctx.out(f"byte{ending.replace('.', '-')}{ending}")
        cli("ants", "ImageMath", "2", name, "Byte", ctx.file("plane.nii"))
        out[f"8 bits {ending}"] = File(name)
    for ending in (".mha", ".nrrd", ".mgz", ".gipl.gz", ".h5"):
        name = ctx.out(f"packed{ending.replace('.', '-')}{ending}")
        back = ctx.out(f"back{ending.replace('.', '-')}.nii")
        cli("ants", "ImageMath", "3", name, "Byte", ctx.file("anat.nii"))
        cli("ants", "ImageMath", "3", back, "Normalize", name)
        out[f"packed {ending}"] = Nifti(back)
    png, back = ctx.out("byte.png"), ctx.out("back.nii")
    cli("ants", "ImageMath", "2", png, "Byte", ctx.file("plane.nii"))
    cli("ants", "ImageMath", "2", back, "Normalize", png)
    out["packed .png"] = Nifti(back)
    return out


def _dicom_image(path: str, syntax: str, pixels: bytes, *, encapsulated: bool = False) -> None:
    """A made DICOM file (nobody's): 8-bit frames of 24 by 20 with a name, a date and a rescale."""

    def element(group: int, number: int, kind: bytes, value: bytes) -> bytes:
        value += (b"\0" if kind == b"UI" else b" ") * (len(value) % 2)
        return struct.pack("<HH2sH", group, number, kind, len(value)) + value

    short = lambda number, v: element(0x28, number, b"US", struct.pack("<H", v))  # noqa: E731
    mr = b"1.2.840.10008.5.1.4.1.1.4"
    head = (
        element(2, 2, b"UI", mr)
        + element(2, 3, b"UI", b"1.2.3")
        + element(2, 16, b"UI", syntax.encode())
    )
    body = [
        element(8, 0x16, b"UI", mr),
        element(8, 0x20, b"DA", b"20200102"),
        element(0x10, 0x10, b"PN", b"Nobody^Known"),
        element(0x18, 0x50, b"DS", b"3.5"),
        element(0x20, 0x32, b"DS", b"-10\\20\\30.5"),
        element(0x20, 0x37, b"DS", b"1\\0\\0\\0\\0.8\\0.6"),
        short(2, 1),
        element(0x28, 4, b"CS", b"MONOCHROME2"),
        short(0x10, 20),
        short(0x11, 24),
        element(0x28, 0x30, b"DS", b"1.25\\0.75"),
        *(short(k, v) for k, v in ((0x100, 8), (0x101, 8), (0x102, 7), (0x103, 0))),
        element(0x28, 0x1052, b"DS", b"-3.5"),
        element(0x28, 0x1053, b"DS", b"0.25"),
    ]
    pixels += b"\0" * (len(pixels) % 2)
    if encapsulated:
        items = (
            b"\xfe\xff\0\xe0"
            + bytes(4)
            + b"\xfe\xff\0\xe0"
            + struct.pack("<I", len(pixels))
            + pixels
        )
        body.append(
            b"\xe0\x7f\x10\0OB\0\0\xff\xff\xff\xff" + items + b"\xfe\xff\xdd\xe0" + bytes(4)
        )
    else:
        body.append(b"\xe0\x7f\x10\0OB\0\0" + struct.pack("<I", len(pixels)) + pixels)
    length = element(2, 0, b"UL", struct.pack("<I", len(head)))
    Path(path).write_bytes(bytes(128) + b"DICM" + length + head + b"".join(body))


@case("cli.ants.image_formats.more", covers=("cli:ants ImageMath",))
def _(ctx: Context) -> dict[str, Any]:
    """MINC and JPEG 2000 written and read back, DICOM read (plain and JPEG 2000) and written, and a DICOM file's personal
    details in an NRRD file: kept by default, taken out on request."""
    out: dict[str, Any] = {}
    one = ("--n-threads", "1", "ants", "ImageMath")
    minc, again, back = ctx.out("a.mnc"), ctx.out("b.mnc"), ctx.out("minc.nii")
    cli(*one, "3", minc, "m", ctx.file("anat.nii"), "0.37")
    cli(*one, "3", again, "Normalize", minc)
    cli(*one, "3", back, "m", again, "2")
    out["MINC"] = Nifti(back)
    wavelets, back = ctx.out("a.j2k"), ctx.out("wavelets.nii")
    cli(*one, "2", wavelets, "Byte", ctx.file("plane.nii"))
    out["JPEG 2000"] = File(wavelets)
    cli(*one, "2", back, "m", wavelets, "1")
    out["JPEG 2000 read"] = Nifti(back)
    pixels = bytes((7 * x + 3 * y + (x * y) % 5) % 256 for y in range(20) for x in range(24))
    flat = ctx.out("flat.nii")
    lx.save(
        lx.Image(np.frombuffer(pixels, "u1").reshape(20, 24).T.astype(np.float32), np.eye(4)), flat
    )
    stream = ctx.out("flat.j2k")
    cli(*one, "2", stream, "Byte", flat)
    for name, syntax, data in (
        ("plain", "1.2.840.10008.1.2.1", pixels),
        ("wavelets", "1.2.840.10008.1.2.4.90", Path(stream).read_bytes()),
    ):
        dicom, back = ctx.out(f"{name}.dcm"), ctx.out(f"{name}.nii")
        _dicom_image(dicom, syntax, data, encapsulated=name != "plain")
        cli(*one, "3", back, "m", dicom, "2")
        out[f"DICOM {name}"] = Nifti(back)
    for choice in ("keep", "remove"):
        kept = ctx.out(f"{choice}.nrrd")
        cli(
            "--personal-details",
            choice,
            "ants",
            "ImageMath",
            "3",
            kept,
            "Normalize",
            ctx.out("plain.dcm"),
        )
        head = Path(kept).read_bytes().split(b"\n\n")[0]
        assert (b"Nobody" in head) == (choice == "keep")
        out[f"DICOM's elements, {choice}"] = head
    # Written: a volume, a slice of 16 bits and one of 32, and read back.
    volume, back = ctx.out("volume.dcm"), ctx.out("volume.nii")
    cli(*one, "3", volume, "Byte", ctx.file("anat.nii"))
    out["DICOM written, a volume"] = File(volume)
    cli(*one, "3", back, "m", volume, "1")
    out["DICOM written, read back"] = Nifti(back)
    for kind in ("3", "5"):
        slice_ = ctx.out(f"slice{kind}.dcm")
        cli(*one[:3], "ResampleImage", "2", flat, slice_, "24x20", "1", "1", kind)
        out[f"DICOM written, a slice of type {kind}"] = File(slice_)
    return out


def _tiff(path: str, values: np.ndarray, bits: int, photometric: int, **layout: Any) -> None:
    """A little-endian TIFF picture of ``values`` (rows, columns, samples): in tiles of 16 by 16 (``tiles``) or one
    strip, its samples side by side or in ``planes``; ``tags`` {tag: 16-bit numbers}."""
    rows, columns, samples = values.shape
    whole = layout.get("planes", False)
    parts = [values[..., k : k + 1] for k in range(samples)] if whole else [values]
    chunks = []
    for part in parts:
        side = (16, 16) if layout.get("tiles") else (rows, columns)
        for y in range(0, rows, side[0]):
            for x in range(0, columns, side[1]):
                block = np.zeros((*side, part.shape[2]), values.dtype)
                piece = part[y : y + side[0], x : x + side[1]]
                block[: piece.shape[0], : piece.shape[1]] = piece
                if bits < 8:
                    each = np.unpackbits(block.astype("u1").reshape(side[0], -1, 1), axis=2)
                    data = np.packbits(each[..., 8 - bits :].reshape(side[0], -1), axis=1)
                else:
                    data = block.astype(f"<u{bits // 8}")
                chunks.append(data.tobytes())
    out = bytearray(b"II\x2a\0" + bytes(4))
    offsets = []
    for chunk in chunks:
        offsets.append(len(out))
        out += chunk + bytes(len(chunk) % 2)
    tags = {
        256: ("I", [columns]),
        257: ("I", [rows]),
        258: ("H", [bits] * samples),
        259: ("H", [1]),
    }
    tags |= {262: ("H", [photometric]), 277: ("H", [samples]), 284: ("H", [2 if whole else 1])}
    if layout.get("tiles"):
        tags |= {322: ("I", [16]), 323: ("I", [16])}
    where = (324, 325) if layout.get("tiles") else (273, 279)
    tags |= {where[0]: ("I", offsets), where[1]: ("I", [len(c) for c in chunks])}
    tags |= {k: ("H", v) for k, v in layout.get("tags", {}).items()}
    entries = b""
    for tag, (kind, numbers) in sorted(tags.items()):
        data = struct.pack(f"<{len(numbers)}{kind}", *numbers)
        if len(data) > 4:
            data, at = struct.pack("<I", len(out)), data
            out += at
        entries += struct.pack("<HHI", tag, 3 if kind == "H" else 4, len(numbers)) + data.ljust(
            4, b"\0"
        )
    out[4:8] = struct.pack("<I", len(out))
    Path(path).write_bytes(bytes(out) + struct.pack("<H", len(tags)) + entries + bytes(4))


def _jpeg(
    path: str, size: tuple[int, int], factors: Sequence[tuple[int, int]], ids: bytes, draw: Any
) -> None:
    """A baseline JPEG file of components with these sampling factors whose coefficients are drawn, not transformed
    (``draw(n)``: a number from 0 to n - 1), with a code of 8 or 9 bits for every symbol."""
    width, height = size
    big = max(h for h, _ in factors), max(v for _, v in factors)
    code = lambda s: format(s, "08b") if s < 200 else format(400 + s - 200, "09b")  # noqa: E731
    lengths = lambda s: format(s, "05b")  # noqa: E731
    bits: list[str] = []
    last = [0] * len(factors)

    def number(v: int) -> tuple[int, str]:
        n = abs(v).bit_length()
        return n, format(v if v > 0 else v + (1 << n) - 1, f"0{n}b") if n else ""

    for _ in range(-(-width // (8 * big[0])) * -(-height // (8 * big[1]))):
        for c, (h, v) in enumerate(factors):
            for _ in range(h * v):
                level = draw(120) - 60
                n, more = number(level - last[c])
                last[c] = level
                bits.append(lengths(n) + more)
                for _ in range(3):
                    n, more = number(draw(31) - 15 or 1)
                    bits.append(code(draw(6) << 4 | n) + more)
                bits.append(code(0))
    text = "".join(bits)
    text += "1" * (-len(text) % 8)
    data = int(text, 2).to_bytes(len(text) // 8, "big").replace(b"\xff", b"\xff\0")
    out = b"\xff\xd8\xff\xdb\0\x43\0" + bytes([9] * 64)
    out += b"\xff\xc0" + struct.pack(">HBHHB", 8 + 3 * len(ids), 8, height, width, len(ids))
    out += b"".join(bytes([i, h << 4 | v, 0]) for i, (h, v) in zip(ids, factors, strict=True))
    for kind, counts, symbols in (
        (0, [0] * 4 + [16] + [0] * 11, 16),
        (0x10, [0] * 7 + [200, 56] + [0] * 7, 256),
    ):
        out += (
            b"\xff\xc4"
            + struct.pack(">HB", 19 + symbols, kind)
            + bytes(counts)
            + bytes(range(symbols))
        )
    out += b"\xff\xda" + struct.pack(">HB", 6 + 2 * len(ids), len(ids))
    out += b"".join(bytes([i, 0]) for i in ids) + b"\0\x3f\0" + data + b"\xff\xd9"
    Path(path).write_bytes(out)


@case("cli.ants.image_formats.pictures", covers=("cli:ants ImageMath",))
def _(ctx: Context) -> dict[str, Any]:
    """TIFF pictures in tiles, in planes and of few bits, read as they are and as ITK's 8-bit colours; JPEG pictures
    whose colours have half the size, or four inks."""
    out: dict[str, Any] = {}
    y, x = np.indices((21, 35))
    gray = ((x * 1877 + y * 911 + x * y * 13) % 65536).astype("u2")[..., None]
    rgb = np.concatenate([(gray >> k) % 256 for k in (0, 3, 6)], -1)
    pictures = {
        "tiles of 16 bits": (gray, 16, 1, {"tiles": True}),
        "planes": (rgb, 8, 2, {"planes": True}),
        "tiles with alpha": (np.concatenate([rgb, gray % 251], -1), 8, 2, {"tiles": True, "tags": {338: [2]}}),
        "four levels": (gray % 4, 2, 0, {}),
        "palette of 16": (gray % 16, 4, 3, {"tags": {320: [(k * 977) % 65536 for k in range(48)]}}),
        "inks": (np.concatenate([rgb, gray % 200], -1), 8, 5, {}),
    }  # fmt: skip
    for k, (name, (values, bits, photometric, layout)) in enumerate(pictures.items()):
        path = ctx.out(f"p{k}.tif")
        _tiff(path, values, bits, photometric, **layout)
        for mode in (
            ("fix", "reproduce") if values.shape[2] == 1 and photometric < 3 else ("reproduce",)
        ):
            back = ctx.out(f"p{k}-{mode}.nii")
            cli("--upstream-defects", mode, "ants", "ImageMath", "2", back, "m", path, "1")
            out[f"TIFF, {name}, {mode}"] = Nifti(back)
    state = 7

    def draw(n: int) -> int:
        nonlocal state
        state = (state * 1103515245 + 12345) % (1 << 31)
        return (state >> 16) % n

    for k, (name, factors, ids) in enumerate(
        (
            ("colours of half the size", [(2, 2), (1, 1), (1, 1)], b"\1\2\3"),
            ("colours of half and a quarter", [(4, 1), (1, 1), (2, 1)], b"\1\2\3"),
            ("four inks from luma", [(1, 2), (1, 1), (1, 1), (1, 2)], b"\1\2\3\4"),
        )
    ):
        path, back = ctx.out(f"j{k}.jpg"), ctx.out(f"j{k}.nii")
        _jpeg(path, (37, 29), factors, ids, draw)
        cli("--upstream-defects", "reproduce", "ants", "ImageMath", "2", back, "m", path, "1")
        out[f"JPEG, {name}"] = Nifti(back)
    return out


@case("cli.ants.ImageMath.thin", covers=("cli:ants ImageMath",))
def _(ctx: Context) -> dict[str, Any]:
    """Images one or two voxels wide (ITK-95) and images of another size (ANTS-07), both ways ANTs' and ours."""
    out: dict[str, Any] = {}

    def save(name: str, shape: tuple[int, ...], step: int) -> str:
        n = math.prod(shape)
        values = np.array([(k * step) % 23 for k in range(n)], np.float32)
        path = ctx.out(name)
        lx.save(lx.Image(values.reshape(shape, order="F"), np.eye(4)), path)
        return path

    thin, flat = save("thin.nii", (1, 9, 7), 5), save("flat.nii", (6, 2, 5), 7)
    big, small = save("big.nii", (8, 9, 6), 3), save("small.nii", (9, 11, 7), 11)
    calls = {
        "GD": ("GD", thin, "0"),
        "GC": ("GC", thin, "0"),
        "statistics": ("NeighborhoodStats", flat, "3", "1"),
        "clusters": ("ClusterThresholdVariate", big, small, "3"),
        "votes": ("CorrelationVoting", big, small, big, small, small, "1"),
        "labels grown": ("PropagateLabelsThroughMask", big, small, "20"),
        "ratio": ("MTR", big, small, small),
    }
    for name, (op, *args) in calls.items():
        back = ctx.out(f"{name.replace(' ', '-')}.nii")
        one = ("--n-threads", "1", "--upstream-defects", "reproduce")
        cli(*one, "ants", "ImageMath", "3", back, op, *args)
        out[f"{name}, as ANTs"] = Nifti(back)
        if args[0] in (thin, flat):
            own = ctx.out(f"{name}-own.nii")
            cli("--n-threads", "1", "ants", "ImageMath", "3", own, op, *args)
            out[name] = Nifti(own)
    return out


@case("cli.ants.SmoothImage", covers=("cli:ants SmoothImage",))
def _(ctx: Context) -> dict[str, Any]:
    out = ctx.out("out.nii")
    cli("ants", "SmoothImage", "3", ctx.file("anat.nii"), "1.5x1x2", out, "1", "0")
    return {"out": Nifti(out)}


@case("cli.ants.ResampleImageBySpacing", covers=("cli:ants ResampleImageBySpacing",))
def _(ctx: Context) -> dict[str, Any]:
    out = ctx.out("out.nii")
    cli(
        "ants",
        "ResampleImageBySpacing",
        "3",
        ctx.file("anat.nii"),
        out,
        "3",
        "3.5",
        "4",
        "1",
        "0",
        "0",
    )
    return {"out": Nifti(out)}


@case("cli.ants.ResampleImage", covers=("cli:ants ResampleImage",))
def _(ctx: Context) -> dict[str, Any]:
    out = ctx.out("out.nii")
    cli("ants", "ResampleImage", "3", ctx.file("anat.nii"), out, "2.2x3x2.6", "0", "0")
    return {"out": Nifti(out)}


@case("cli.ants.antsApplyTransforms", covers=("cli:ants antsApplyTransforms",))
def _(ctx: Context) -> dict[str, Any]:
    """A chain: displacement field (NIfTI), affine (MATLAB), an inverted rigid (text)."""
    out = ctx.out("out.nii")
    cli(
        "ants", "antsApplyTransforms", "-d", "3",
        "-i", ctx.file("anat.nii"), "-r", ctx.file("reference.nii"), "-o", out,
        "-n", "Linear", "-f", "-1",
        "-t", ctx.file("warp.nii.gz"), "-t", ctx.file("affine.mat"), "-t", f"[{ctx.file('rigid.txt')},1]",
    )  # fmt: skip
    return {"out": Nifti(out)}


@case("cli.ants.antsApplyTransforms.float", covers=("cli:ants antsApplyTransforms",))
def _(ctx: Context) -> dict[str, Any]:
    """``--float 1``, ANTs' single-precision pipeline: the nonlinear path (a field, an affine
    and an inverted Euler transform read from text as float: float sin/cos, the float SVD
    inverse) with a windowed sinc and a float default value; and the scan-line path (linear
    transforms only) with nearest-neighbour rounding in float."""
    out, lines = ctx.out("out.nii"), ctx.out("lines.nii")
    cli(
        "ants", "antsApplyTransforms", "-d", "3", "--float", "1",
        "-i", ctx.file("anat.nii"), "-r", ctx.file("reference.nii"), "-o", out,
        "-n", "LanczosWindowedSinc", "-f", "-1.1",
        "-t", ctx.file("warp.nii.gz"), "-t", ctx.file("affine.mat"), "-t", f"[{ctx.file('rigid.txt')},1]",
    )  # fmt: skip
    cli(
        "ants", "antsApplyTransforms", "-d", "3", "--float", "1",
        "-i", ctx.file("anat.nii"), "-r", ctx.file("reference.nii"), "-o", lines,
        "-n", "NearestNeighbor", "-t", ctx.file("affine.mat"), "-t", f"[{ctx.file('rigid.txt')},1]",
    )  # fmt: skip
    return {"out": Nifti(out), "lines": Nifti(lines)}


@case("cli.ants.antsApplyTransforms.4d", covers=("cli:ants antsApplyTransforms",))
def _(ctx: Context) -> dict[str, Any]:
    """A time series (``-e 3``) through an ``.h5`` composite, as float."""
    out = ctx.out("out.nii")
    cli(
        "ants", "antsApplyTransforms", "-d", "3", "-e", "3", "--float",
        "-i", ctx.file("bold.nii"), "-r", ctx.file("reference.nii"), "-o", out,
        "-n", "BSpline[3]", "-t", ctx.file("composite.h5"),
    )  # fmt: skip
    return {"out": Nifti(out)}


@case("cli.ants.antsApplyTransforms.bspline", covers=("cli:ants antsApplyTransforms",))
def _(ctx: Context) -> dict[str, Any]:
    """B-spline transforms (``antsRegistration``'s ``BSpline`` stage output): a text file after
    an affine (``-t bspline -t affine``); an HDF5 composite of the affine and the B-spline
    transform in float (``--float 1``)."""
    out, float_out = ctx.out("out.nii"), ctx.out("float.nii")
    cli(
        "ants", "antsApplyTransforms", "-d", "3",
        "-i", ctx.file("anat.nii"), "-r", ctx.file("reference.nii"), "-o", out,
        "-t", ctx.file("bspline.txt"), "-t", ctx.file("affine.mat"),
    )  # fmt: skip
    cli(
        "ants", "antsApplyTransforms", "-d", "3", "--float", "1",
        "-i", ctx.file("anat.nii"), "-r", ctx.file("reference.nii"), "-o", float_out,
        "-n", "BSpline[3]", "-t", ctx.file("affine_bspline.h5"),
    )  # fmt: skip
    return {"out": Nifti(out), "float": Nifti(float_out)}


#: antsApplyTransforms' other kinds of images (``-e``), small grids of their own.
APPLY_SHAPE = (12, 10, 9)
#: One file of every linear transform class ITK reads, by dimension: ``name -> (class,
#: parameters, fixed parameters)``.
_CENTRE = "1.5 -2.25 0.75"
_MATRIX3 = "1.1 0.1 -0.05 -0.2 0.9 0.15 0.05 0.1 1.05"
APPLY_CLASSES: dict[str, tuple[str, str, str]] = {
    "CenteredAffine-3": ("CenteredAffineTransform", f"{_MATRIX3} 3 -1.5 0.5 1 -1 0.5", _CENTRE),
    "CenteredEuler3D-3": ("CenteredEuler3DTransform", "0.2 -0.1 0.3 3 -1.5 0.5 1 -1 0.5", _CENTRE),
    "ComposeScaleSkewVersor3D-3": (
        "ComposeScaleSkewVersor3DTransform",
        "0.1 -0.2 0.15 1 -1 0.5 1.1 0.9 1.05 0.05 -0.02 0.03",
        _CENTRE,
    ),
    "FixedCenterOfRotationAffine-3": (
        "FixedCenterOfRotationAffineTransform",
        f"{_MATRIX3} 1 -1 0.5",
        _CENTRE,
    ),
    "Rigid3D-3": ("Rigid3DTransform", "0.6 -0.8 0 0.8 0.6 0 0 0 1 1 -1 0.5", _CENTRE),
    "Scale-3": ("ScaleTransform", "1.2 0.8 1.1", _CENTRE),
    "ScaleLogarithmic-3": ("ScaleLogarithmicTransform", "0.2 -0.1 0.05", _CENTRE),
    "Versor-3": ("VersorTransform", "0.1 -0.2 0.15", _CENTRE),
    "CenteredAffine-2": ("CenteredAffineTransform", "1.1 0.1 -0.2 0.9 3 -1.5 1 -1", "1 2"),
    "CenteredRigid2D-2": ("CenteredRigid2DTransform", "0.3 3 -1.5 1 -1", "0 0"),
    "CenteredSimilarity2D-2": ("CenteredSimilarity2DTransform", "1.1 0.3 3 -1.5 1 -1", "0 0"),
    "Scale-2": ("ScaleTransform", "1.2 0.8", "1 2"),
    "Similarity2D-2": ("Similarity2DTransform", "0.9 0.25 1 -1", "1 2"),
    "Affine-2": ("AffineTransform", "1.1 0.1 -0.2 0.9 1 -1", "1 2"),
    "Affine-4": (
        "AffineTransform",
        "1.1 0.1 -0.05 0 -0.2 0.9 0.15 0 0.05 0.1 1.05 0.1 0 0 0.1 1.02 1 -1 0.5 0.3",
        "1 2 3 0.5",
    ),
    "Scale-4": ("ScaleTransform", "1.2 0.8 1.1 0.9", "1 2 3 0.5"),
}


def _write_class(name: str) -> Callable[[Path], None]:
    def write(p: Path) -> None:
        cls, parameters, fixed = APPLY_CLASSES[name]
        d = name[-1]
        p.write_bytes(
            f"#Insight Transform File V1.0\n#Transform 0\nTransform: {cls}_double_{d}_{d}\n"
            f"Parameters: {parameters}\nFixedParameters: {fixed}\n".encode()
        )

    return write


def _components(seed: int, grid: tuple[int, ...], n: int, intent: int) -> lx.Image:
    """An image of ``n`` components per voxel (multiples of 1/16) as a NIfTI file holds it."""
    data = (ints(seed, (*grid, *(1,) * (4 - len(grid)), n), -160, 160) / 16).astype(np.float32)
    aff = affine(grid[:3], (2.0, 2.5, 3.0), (1.5, -2.25, 0.75), oblique=len(grid) > 2)
    return lx.Image(data, aff, header_for(data, aff, intent_code=intent))


def _tensor_mask() -> lx.Image:
    """Two of every three voxels of the tensors' grid."""
    inside = np.indices(APPLY_SHAPE).sum(0) % 3 > 0
    return lx.Image(inside.astype(np.float32), _tensor_image().affine)


def _tensor_image() -> lx.Image:
    """Symmetric positive definite tensors ``A·Aᵀ + I`` over 4096 (``A`` integers), a background
    of zeros; the lower triangle row by row."""
    a = ints(811, (*APPLY_SHAPE, 3, 3), -4, 5)
    m = [
        [sum(a[..., i, k] * a[..., j, k] for k in range(3)) + int(i == j) for j in range(3)]
        for i in range(3)
    ]
    data = np.stack([m[0][0], m[1][0], m[1][1], m[2][0], m[2][1], m[2][2]], axis=-1) / 4096
    data[:2] = 0
    data = np.asfortranarray(data[..., np.newaxis, :].astype(np.float32))
    aff = affine(APPLY_SHAPE, (2.0, 2.5, 3.0), (1.5, -2.25, 0.75))
    return lx.Image(data, aff, header_for(data, aff, intent_code=1005))


def _apply_reference(shape: tuple[int, ...]) -> lx.Image:
    zooms = (1.7, 2.2, 2.6)
    return lx.Image(
        np.zeros(shape, np.uint8), affine(shape[:3], zooms, (0.5, 1.0, -0.5), oblique=False)
    )


def _five_dimensional() -> lx.Image:
    data = (ints(812, (*APPLY_SHAPE, 2, 3), 0, 1600) / 16).astype(np.float32)
    aff = affine(APPLY_SHAPE, (2.0, 2.5, 3.0), (1.5, -2.25, 0.75))
    return lx.Image(data, aff)


_WRITERS.update(
    {
        "apply_vectors.nii": lambda p: lx.save(_components(801, APPLY_SHAPE, 3, 1007), p),
        "apply_field.nii": lambda p: lx.save(_components(802, APPLY_SHAPE, 3, 1007), p),
        "apply_channels.nii": lambda p: lx.save(_components(803, APPLY_SHAPE, 4, 1007), p),
        "apply_tensors.nii": lambda p: lx.save(_tensor_image(), p),
        "apply_mask.nii": lambda p: lx.save(_tensor_mask(), p),
        "apply_five.nii": lambda p: lx.save(_five_dimensional(), p),
        "apply_reference.nii": lambda p: lx.save(_apply_reference((11, 9, 8)), p),
        "apply_plane_vectors.nii": lambda p: lx.save(_components(804, SHAPE2, 2, 1007), p),
        "apply_plane_field.nii": lambda p: lx.save(_components(805, SHAPE2, 2, 1007), p),
        "apply_plane_reference.nii": lambda p: lx.save(_apply_reference((21, 19)), p),
        "apply_bold_reference.nii": lambda p: lx.save(_apply_reference((9, 8, 7, 3)), p),
        **{f"apply_{name}.txt": _write_class(name) for name in APPLY_CLASSES},
    }
)


@case("cli.ants.antsApplyTransforms.kinds", covers=("cli:ants antsApplyTransforms",))
def _(ctx: Context) -> dict[str, Any]:
    """The other kinds of images in 3D through a displacement field and an affine: vectors in
    index space, vectors in physical space and tensors (float), turned by the chain; channels;
    a five-dimensional image with two axes beyond the grid."""
    chain = ("-t", ctx.file("apply_field.nii"), "-t", ctx.file("affine.mat"))
    calls = {
        "vectors": ("1", "apply_vectors.nii", ()),
        "physical": ("6", "apply_vectors.nii", ("--float", "1", "-u", "short")),
        "tensors": ("2", "apply_tensors.nii", ("-f", "0.001")),
        "tensors_float": ("2", "apply_tensors.nii", ("--float", "1", "-n", "NearestNeighbor")),
        "channels": ("4", "apply_channels.nii", ("-n", "BSpline[2]")),
        "five": ("5", "apply_five.nii", ()),
    }
    out = {}
    for name, (kind, image, extra) in calls.items():
        path = ctx.out(f"{name}.nii")
        cli(
            "--n-threads", "1", "ants", "antsApplyTransforms", "-d", "3", "-e", kind, "-i", ctx.file(image),
            "-r", ctx.file("apply_reference.nii"), "-o", path, *extra, *chain,
        )  # fmt: skip
        out[name] = Nifti(path)
    return out


@case("cli.ants.antsApplyTransforms.reproduce", covers=("cli:ants antsApplyTransforms",))
def _(ctx: Context) -> dict[str, Any]:
    """ANTs' defects reproduced: the order of the rotations of a chain (ANTS-187, ITK-120), a
    five-dimensional image's last volumes (ANTS-188), a scalar image read as vectors (ANTS-190), a
    vector image read as a series (ITK-124)."""
    chain = ("-t", ctx.file("apply_field.nii"), "-t", ctx.file("affine.mat"))
    calls = {
        "vectors": ("1", "apply_vectors.nii", chain),
        "tensors": ("2", "apply_tensors.nii", chain),
        "five": ("5", "apply_five.nii", ()),
        "scalar": ("1", "anat.nii", ()),
        "gray": ("3", "apply_channels.nii", ()),
    }
    out = {}
    for name, (kind, image, transforms) in calls.items():
        path = ctx.out(f"{name}.nii")
        cli(
            "--n-threads", "1", "ants", "antsApplyTransforms", "-d", "3", "-e", kind, "-i", ctx.file(image),
            "-r", ctx.file("apply_reference.nii"), "-o", path, *transforms,
            upstream_defects=REPRODUCE,
        )  # fmt: skip
        out[name] = Nifti(path)
    return out


@case("cli.ants.antsApplyTransforms.dimensions", covers=("cli:ants antsApplyTransforms",))
def _(ctx: Context) -> dict[str, Any]:
    """``-d 2`` and ``-d 4``: images, vectors and labels through a 2D field and transforms, a
    series of 2D images, a 4D image through a 4D affine; the 2D chain as a displacement field,
    and collapsed."""
    flat = ("-r", ctx.file("apply_plane_reference.nii"))
    chain = ("-t", ctx.file("apply_plane_field.nii"), "-t", ctx.file("apply_Affine-2.txt"))
    turn = ("-t", ctx.file("apply_Similarity2D-2.txt"))
    deep = ("-r", ctx.file("apply_bold_reference.nii"), "-t", ctx.file("apply_Affine-4.txt"))
    calls = {
        "plane": ("2", "-i", ctx.file("plane.nii"), *flat, *chain, "-n", "Gaussian"),
        "plane_sinc": ("2", "-i", ctx.file("plane.nii"), *flat, *turn, "-n", "LanczosWindowedSinc"),
        "plane_label": (
            "2", "-i", ctx.file("plane_mask.nii"), *flat, *chain, "-n", "MultiLabel", "-u", "uchar",
        ),
        "plane_vectors": ("2", "-e", "1", "-i", ctx.file("apply_plane_vectors.nii"), *flat, *chain),
        "plane_series": ("2", "-e", "3", "-i", ctx.file("anat.nii"), *flat, *turn, "--float", "1"),
        "deep": ("4", "-i", ctx.file("bold.nii"), *deep),
        "deep_spline": ("4", "-i", ctx.file("bold.nii"), *deep, "-n", "BSpline", "--float", "1"),
    }  # fmt: skip
    out: dict[str, Any] = {}
    for name, (d, *args) in calls.items():
        path = ctx.out(f"{name}.nii")
        cli("--n-threads", "1", "ants", "antsApplyTransforms", "-d", d, *args, "-o", path)
        out[name] = Nifti(path)
    field, linear = ctx.out("field.nii"), ctx.out("linear.txt")
    cli(
        "--n-threads",
        "1",
        "ants",
        "antsApplyTransforms",
        "-d",
        "2",
        *flat,
        *chain,
        "-o",
        f"DisplacementField[{field}]",
    )
    cli(
        "--n-threads",
        "1",
        "ants",
        "antsApplyTransforms",
        "-d",
        "2",
        *turn,
        *chain[2:],
        "-o",
        f"Linear[{linear},1]",
    )
    return {**out, "field": Nifti(field), "linear": File(linear)}


@case("cli.ants.antsApplyTransforms.classes", covers=("cli:ants antsApplyTransforms",))
def _(ctx: Context) -> dict[str, Any]:
    """The transform classes ITK reads from files, each written back with its inverse, and the
    inverse collapsed to an affine transform."""
    out: dict[str, Any] = {}
    for name in APPLY_CLASSES:
        f = ctx.file(f"apply_{name}.txt")
        both, inverse = ctx.out(f"{name}.txt"), ctx.out(f"{name}-inverse.txt")
        run = ("--n-threads", "1", "ants", "antsApplyTransforms", "-d", name[-1])
        cli(*run, "-t", f, "-t", f"[{f},1]", "-o", f"CompositeTransform[{both}]")
        cli(*run, "-t", f"[{f},1]", "-o", f"Linear[{inverse}]")
        out[name], out[f"{name}.inverse"] = File(both), File(inverse)
    return out


@case("cli.ants.antsRegistration", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """Two linear registrations of ``anat2`` onto ``anat``: a rigid stage with Mattes mutual
    information on regularly sampled points over two levels (shrunk and smoothed), collapsed
    to ``0GenericAffine.mat``, with the warped image; and an affine stage in float with mean
    squares on random points, written as a composite. The sampling seeds are fixed."""
    prefix = ctx.out("rigid_")
    warped = ctx.out("warped.nii")
    cli(
        "ants",
        "antsRegistration",
        "-d", "3",
        "-o", f"[{prefix},{warped}]",
        "-t", "Rigid[0.1]",
        "-m", f"Mattes[{ctx.file('anat.nii')},{ctx.file('anat2.nii')},1,16,Regular,0.5]",
        "-c", "[6x4,1e-6,3]",
        "-f", "2x1",
        "-s", "1x0vox",
        "--random-seed", "7",
    )  # fmt: skip
    affine = ctx.out("affine_")
    cli(
        "ants",
        "antsRegistration",
        "-d", "3",
        "--float", "1",
        "-a", "1",
        "-o", affine,
        "-t", "Affine[0.2]",
        "-m", f"MeanSquares[{ctx.file('anat.nii')},{ctx.file('anat2.nii')},1,0,Random,0.4]",
        "-c", "[5,1e-6,3]",
        "-f", "1",
        "-s", "0.5mm",
        "--random-seed", "11",
    )  # fmt: skip
    out: dict[str, Any] = {"rigid": File(prefix + "0GenericAffine.mat"), "warped": Nifti(warped)}
    for key, name in (("composite", "Composite.h5"), ("inverse", "InverseComposite.h5")):
        structure, values = _h5_structure(affine + name)
        out[f"{key}.structure"] = structure
        out[f"{key}.values"] = values
    return out


@case("cli.ants.antsRegistration.metrics", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """The other metrics, in one affine stage of three (neighbourhood correlation on sampled
    points, joint-histogram MI with its marginals corrected, global correlation, weighed and
    normalised), then a composite-affine stage (``ANTSAffine3DTransform``) with the gradient
    filter, not collapsed, from an initial centre-of-mass alignment."""
    a, b = ctx.file("anat.nii"), ctx.file("anat2.nii")
    prefix = ctx.out("metrics_")
    cli(
        "ants", "antsRegistration", "-d", "3", "-z", "0", "-o", prefix,
        "-r", f"[{a},{b},1]",
        "-t", "Affine[0.2]",
        "-m", f"CC[{a},{b},0.5,2,Regular,0.5]",
        "-m", f"MI2[{a},{b},1,12,Regular,0.5]",
        "-m", f"GC[{a},{b},0.25,0,Regular,0.5]",
        "-c", "[3,1e-6,3]", "-f", "1", "-s", "0",
        "-t", "CompositeAffine[0.1]",
        "-m", f"Mattes[{a},{b},1,12,Random,0.6,1]",
        "-c", "[3,1e-6,3]", "-f", "1", "-s", "1vox",
        "--random-seed", "5",
    )  # fmt: skip
    return {
        "derived": File(prefix + "0DerivedInitialMovingTranslation.mat"),
        "affine": File(prefix + "1Affine.mat"),
        "composite_affine": File(prefix + "2Affine.mat"),
    }


@case("cli.ants.antsRegistration.dimensions", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """2D: a similarity then an ``ANTSCenteredAffine2DTransform`` (mean squares, dense), then a
    rigid stage from the inverted similarity file with the warped images (the 2D rotations'
    own inverses, the scan-line resampler); 4D: a translation then an affine (4D
    interpolation's general path), collapsed, with the nearest-neighbour warped image; and
    warped images with the B-spline, label-Gaussian, windowed-sinc and generic-label
    interpolators in 2D and 4D."""
    p2 = ctx.out("plane_")
    plane = ctx.file("plane.nii")
    cli(
        "ants", "antsRegistration", "-d", "2", "-o", p2, "-z", "0",
        "-r", f"[{plane},{plane},2]",
        "-t", "Similarity[0.1]", "-m", f"MeanSquares[{plane},{plane},1,0]",
        "-c", "[3,1e-6,3]", "-f", "1", "-s", "0",
        "-t", "CompositeAffine[0.1]", "-m", f"Mattes[{plane},{plane},1,10,Regular,0.5]",
        "-c", "[3,1e-6,3]", "-f", "2", "-s", "1vox", "--random-seed", "3",
    )  # fmt: skip
    p2r = ctx.out("plane_rigid_")
    w2, iw2 = ctx.out("plane_warped.nii"), ctx.out("plane_inverse_warped.nii")
    cli(
        "ants", "antsRegistration", "-d", "2", "-o", f"[{p2r},{w2},{iw2}]",
        "-r", f"[{p2}1Similarity.mat,1]",
        "-t", "Rigid[0.1]", "-m", f"Mattes[{plane},{plane},1,10,Regular,0.5]",
        "-c", "[3,1e-6,3]", "-f", "1", "-s", "0", "--random-seed", "4",
    )  # fmt: skip
    p4 = ctx.out("bold_")
    bold = ctx.file("bold.nii")
    w4 = ctx.out("bold_warped.nii")
    cli(
        "ants", "antsRegistration", "-d", "4", "-o", f"[{p4},{w4}]", "-n", "NearestNeighbor",
        "-t", "Translation[0.1]", "-m", f"MeanSquares[{bold},{bold},1,0,Random,0.5]",
        "-c", "[2,1e-6,3]", "-f", "1", "-s", "0",
        "-t", "Affine[0.1]", "-m", f"Mattes[{bold},{bold},1,8,Regular,0.5]",
        "-c", "[2,1e-6,3]", "-f", "1", "-s", "0", "--random-seed", "9",
    )  # fmt: skip
    # The other warped-image interpolators outside 3D (larmorx_interp::nd, the generic label).
    extra = {}
    for d, image, interp in (
        ("2", plane, "BSpline[3]"),
        ("2", plane, "MultiLabel"),
        ("4", bold, "LanczosWindowedSinc"),
        ("4", bold, "GenericLabel"),
    ):
        name = f"{d}d.warped.{interp.split('[')[0]}"
        warped = ctx.out(f"{name}.nii")
        cli(
            "ants", "antsRegistration", "-d", d, "-o", f"[{ctx.out(name + '_')},{warped}]",
            "-n", interp, "-t", "Translation[0.1]", "-m", f"MeanSquares[{image},{image},1,0]",
            "-c", "[1,1e-6,3]", "-f", "1", "-s", "0", "--random-seed", "2",
        )  # fmt: skip
        extra[name] = Nifti(warped)
    return {
        **extra,
        "2d.similarity": File(p2 + "1Similarity.mat"),
        "2d.composite_affine": File(p2 + "2Affine.mat"),
        "2d.rigid": File(p2r + "0GenericAffine.mat"),
        "2d.warped": Nifti(w2),
        "2d.inverse_warped": Nifti(iw2),
        "4d.affine": File(p4 + "0GenericAffine.mat"),
        "4d.warped": Nifti(w4),
    }


@case("cli.ants.antsRegistration.reproduce", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """ANTs' defects reproduced: the joint-histogram MI's swapped marginals (ITK-18), and a
    Demons stage that throws and is dropped (ANTS-49), the run going on."""
    a, b = ctx.file("anat.nii"), ctx.file("anat2.nii")
    prefix = ctx.out("rep_")
    cli(
        "ants", "antsRegistration", "-d", "3", "-o", prefix,
        "-t", "Rigid[0.1]", "-m", f"MI2[{a},{b},1,12,Regular,0.5]",
        "-c", "[3,1e-6,3]", "-f", "1", "-s", "0",
        "-t", "Rigid[0.1]", "-m", f"Demons[{a},{b},1,0]",
        "-c", "[3,1e-6,3]", "-f", "1", "-s", "0", "--random-seed", "2",
        upstream_defects="reproduce",
    )  # fmt: skip
    return {"rigid": File(prefix + "0GenericAffine.mat")}


@case("cli.ants.antsRegistration.pointsets", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """The point-set metrics with ANTs' defects corrected: ICP between label images, PSE between
    text point sets (their final newlines, ANTS-62), JHCT with anisotropic covariances (ITK-26),
    IGDM between masked images (ANTS-65), each one rigid stage of 3 iterations whose virtual
    domain is the fixed mask."""
    a, b, m = ctx.file("anat.nii"), ctx.file("anat2.nii"), ctx.file("mask.nii")
    m2 = ctx.file("mask2.nii")
    la, lb = ctx.file("labels.nii"), ctx.file("labels2.nii")
    pa, pb = ctx.file("points.txt"), ctx.file("points2.txt")
    files = {}
    for name, metric in [
        ("icp", f"ICP[{la},{lb},1]"),
        ("pse", f"PSE[{pa},{pb},1,1,0,2,10]"),
        ("jhct", f"JHCT[{la},{lb},1,1,0,1,10,1.1,1]"),
        ("igdm", f"IGDM[{a},{b},1,{m},{m2}]"),
    ]:
        prefix = ctx.out(f"{name}_")
        cli(
            "ants", "antsRegistration", "-d", "3", "-o", prefix, "-t", "Rigid[0.1]", "-m", metric,
            "-c", "[3,1e-6,3]", "-f", "1", "-s", "0", "-x", m,
        )  # fmt: skip
        files[name] = File(prefix + "0GenericAffine.mat")
    return files


@case("cli.ants.antsRegistration.pointsets.reproduce", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """``cli.ants.antsRegistration.pointsets``' PSE, JHCT and IGDM with ANTs' defects
    reproduced, and JHCT with isotropic covariances of sigma 1 (ITK-23)."""
    a, b, m = ctx.file("anat.nii"), ctx.file("anat2.nii"), ctx.file("mask.nii")
    m2 = ctx.file("mask2.nii")
    la, lb = ctx.file("labels.nii"), ctx.file("labels2.nii")
    pa, pb = ctx.file("points.txt"), ctx.file("points2.txt")
    files = {}
    for name, metric in [
        ("pse", f"PSE[{pa},{pb},1,1,0,2,10]"),
        ("jhct", f"JHCT[{la},{lb},1,1,0,1,10,1.1,1]"),
        ("jhct_isotropic", f"JHCT[{la},{lb},1,1,0,1,10,1.1,0]"),
        ("igdm", f"IGDM[{a},{b},1,{m},{m2}]"),
    ]:
        prefix = ctx.out(f"{name}_")
        cli(
            "ants", "antsRegistration", "-d", "3", "-o", prefix, "-t", "Rigid[0.1]", "-m", metric,
            "-c", "[3,1e-6,3]", "-f", "1", "-s", "0", "-x", m, upstream_defects=REPRODUCE,
        )  # fmt: skip
        files[name] = File(prefix + "0GenericAffine.mat")
    return files


@case("cli.ants.antsRegistration.syn", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """SyN: an affine stage then SyN with CC over two levels, collapsed (``0GenericAffine.mat``,
    ``1Warp``, ``1InverseWarp``) with the warped images; then, in float, as composites and not
    collapsed, SyN from the first run's field (``-r`` a displacement field image) with Mattes
    and MeanSquares, a total-field variance and ``-g`` weighting the third axis, its state
    saved."""
    a, b = ctx.file("anat.nii"), ctx.file("anat2.nii")
    p = ctx.out("syn_")
    w, iw = ctx.out("syn_warped.nii"), ctx.out("syn_inverse_warped.nii")
    cli(
        "ants", "antsRegistration", "-d", "3", "-o", f"[{p},{w},{iw}]",
        "-t", "Affine[0.2]", "-m", f"MeanSquares[{a},{b},1,0]",
        "-c", "[3,1e-6,3]", "-f", "1", "-s", "0",
        "-t", "SyN[0.25,3,0]", "-m", f"CC[{a},{b},1,2]",
        "-c", "[3x2,1e-6,3]", "-f", "2x1", "-s", "1x0vox",
    )  # fmt: skip
    q = ctx.out("synf_")
    cli(
        "ants", "antsRegistration", "-d", "3", "--float", "1", "-a", "1", "-z", "0", "-o", q,
        "--save-state", q + "state.h5", "-r", p + "1Warp.nii.gz",
        "-t", "SyN[0.2,2,0.5]", "-m", f"Mattes[{a},{b},0.6,12]", "-m", f"MeanSquares[{a},{b},0.4,0]",
        "-c", "[3,1e-6,3]", "-f", "1", "-s", "0", "-g", "1x1x0.5",
    )  # fmt: skip
    out: dict[str, Any] = {
        "affine": File(p + "0GenericAffine.mat"),
        "warp": Nifti(p + "1Warp.nii.gz"),
        "inverse_warp": Nifti(p + "1InverseWarp.nii.gz"),
        "warped": Nifti(w),
        "inverse_warped": Nifti(iw),
    }
    # The initial field has no inverse: no InverseComposite.h5.
    for key, name in (("composite", "Composite.h5"), ("state", "state.h5")):
        structure, values = _h5_structure(q + name)
        out[f"{key}.structure"] = structure
        out[f"{key}.values"] = values
    return out


@case("cli.ants.antsRegistration.syn.dimensions", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """SyN in 2D (CC, two levels, Demons in a second stage) and in 4D (MeanSquares): the
    fields' interpolation, composition, inversion and smoothing outside 3D."""
    plane, plane2 = ctx.file("plane.nii"), ctx.file("plane2.nii")
    p2 = ctx.out("plane_syn_")
    cli(
        "ants", "antsRegistration", "-d", "2", "-o", p2,
        "-t", "SyN[0.3,2,0.5]", "-m", f"CC[{plane},{plane2},1,2]",
        "-c", "[3x2,1e-6,3]", "-f", "2x1", "-s", "1x0vox",
        "-t", "SyN[0.2,3,0]", "-m", f"Demons[{plane},{plane2},1]",
        "-c", "[2,1e-6,3]", "-f", "1", "-s", "0",
    )  # fmt: skip
    bold = ctx.file("bold.nii")
    p4 = ctx.out("bold_syn_")
    cli(
        "ants", "antsRegistration", "-d", "4", "-o", p4,
        "-t", "SyN[0.3,2,0]", "-m", f"MeanSquares[{bold},{bold},1,0]",
        "-c", "[2,1e-6,3]", "-f", "1", "-s", "0",
    )  # fmt: skip
    return {
        "2d.warp": Nifti(p2 + "0Warp.nii.gz"),
        "2d.inverse_warp": Nifti(p2 + "0InverseWarp.nii.gz"),
        "4d.warp": Nifti(p4 + "0Warp.nii.gz"),
    }


@case("cli.ants.antsRegistration.syn.pointsets", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """SyN with the point-set metrics, ANTs' defects corrected: ICP alone (in tangent space,
    each evaluation's own label metrics, ITK-32), CC with ICP through the transforms (ITK-33),
    CC with IGDM given its point sets (ANTS-61; IGDM's gradients mapped into the virtual
    domain)."""
    a, b, m = ctx.file("anat.nii"), ctx.file("anat2.nii"), ctx.file("mask.nii")
    m2 = ctx.file("mask2.nii")
    la, lb = ctx.file("labels.nii"), ctx.file("labels2.nii")
    files = {}
    for name, metrics in [
        ("icp", [f"ICP[{la},{lb},1]"]),
        ("cc_icp", [f"CC[{a},{b},1,2]", f"ICP[{la},{lb},0.5]"]),
        ("cc_igdm", [f"CC[{a},{b},1,2]", f"IGDM[{a},{b},1,{m},{m2}]"]),
    ]:
        prefix = ctx.out(f"{name}_")
        args = [x for metric in metrics for x in ("-m", metric)]
        cli(
            "ants", "antsRegistration", "-d", "3", "-o", prefix, "-t", "SyN[0.3,2,0]", *args,
            "-c", "[3,1e-6,3]", "-f", "1", "-s", "0", "-x", m,
        )  # fmt: skip
        files[name] = Nifti(prefix + "0Warp.nii.gz")
    return files


@case("cli.ants.antsRegistration.syn.reproduce", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """SyN with ANTs' defects reproduced: GC's derivative all in the first voxel (ITK-30), a
    moving mask only (the stale fixed mask, ITK-31), ICP's frozen label metrics (ITK-32), CC
    with ICP given identity transforms (ITK-33)."""
    a, b, m = ctx.file("anat.nii"), ctx.file("anat2.nii"), ctx.file("mask.nii")
    la, lb = ctx.file("labels.nii"), ctx.file("labels2.nii")
    files = {}
    for name, metrics, masks in [
        ("gc", [f"GC[{a},{b},1]"], ()),
        ("moving_mask", [f"MeanSquares[{a},{b},1,0]"], ("-x", f"[NULL,{m}]")),
        ("icp", [f"ICP[{la},{lb},1]"], ("-x", m)),
        ("cc_icp", [f"CC[{a},{b},1,2]", f"ICP[{la},{lb},0.5]"], ("-x", m)),
    ]:
        prefix = ctx.out(f"{name}_")
        args = [x for metric in metrics for x in ("-m", metric)]
        cli(
            "ants", "antsRegistration", "-d", "3", "-o", prefix, "-t", "SyN[0.3,2,0]", *args,
            "-c", "[3,1e-6,3]", "-f", "1", "-s", "0", *masks, upstream_defects=REPRODUCE,
        )  # fmt: skip
        files[name] = Nifti(prefix + "0Warp.nii.gz")
    return files


@case("cli.ants.antsRegistration.bsplinesyn", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """B-spline SyN: CC over two levels with update and total meshes (the B-spline fits of the
    fields, their adaptors), then MeanSquares with masks (the fits weighted by the resampled
    masks) and a knot spacing, in float; and ICP alone (each point's derivative fitted at the
    point)."""
    a, b, m = ctx.file("anat.nii"), ctx.file("anat2.nii"), ctx.file("mask.nii")
    la, lb = ctx.file("labels.nii"), ctx.file("labels2.nii")
    p, q, r = ctx.out("bsyn_"), ctx.out("bsynf_"), ctx.out("bsynp_")
    cli(
        "ants", "antsRegistration", "-d", "3", "-o", p,
        "-t", "BSplineSyN[0.25,2x2x2,1x1x1,3]", "-m", f"CC[{a},{b},1,2]",
        "-c", "[3x2,1e-6,3]", "-f", "2x1", "-s", "1x0vox",
    )  # fmt: skip
    cli(
        "ants", "antsRegistration", "-d", "3", "--float", "1", "-o", q,
        "-x", f"[{m},{ctx.file('mask2.nii')}]",
        "-t", "BSplineSyN[0.25,20,0,2]", "-m", f"MeanSquares[{a},{b},1,0]",
        "-c", "[3,1e-6,3]", "-f", "1", "-s", "0",
    )  # fmt: skip
    cli(
        "ants", "antsRegistration", "-d", "3", "-o", r, "-x", m,
        "-t", "BSplineSyN[0.3,2x2x2,0,3]", "-m", f"ICP[{la},{lb},1]",
        "-c", "[3,1e-6,3]", "-f", "1", "-s", "0",
    )  # fmt: skip
    return {
        "warp": Nifti(p + "0Warp.nii.gz"),
        "inverse_warp": Nifti(p + "0InverseWarp.nii.gz"),
        "float.warp": Nifti(q + "0Warp.nii.gz"),
        "icp.warp": Nifti(r + "0Warp.nii.gz"),
    }


@case("cli.ants.antsRegistration.fields", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """The displacement-field stages: a Gaussian field (Mattes, two levels, the field adaptor,
    the smoothing on update, the scales of a field), then a B-spline field after it (a knot
    spacing, CC), collapsed into one field and written as a composite; in 2D a B-spline field
    with MeanSquares."""
    a, b = ctx.file("anat.nii"), ctx.file("anat2.nii")
    p = ctx.out("fields_")
    cli(
        "ants", "antsRegistration", "-d", "3", "-a", "1", "-o", p,
        "-t", "GaussianDisplacementField[0.25,2,0.5]", "-m", f"Mattes[{a},{b},1,12]",
        "-c", "[3x2,1e-6,3]", "-f", "2x1", "-s", "1x0vox",
        "-t", "BSplineDisplacementField[0.25,15,0,3]", "-m", f"CC[{a},{b},1,2]",
        "-c", "[2,1e-6,3]", "-f", "1", "-s", "0",
    )  # fmt: skip
    plane, plane2 = ctx.file("plane.nii"), ctx.file("plane2.nii")
    p2 = ctx.out("plane_bdf_")
    cli(
        "ants", "antsRegistration", "-d", "2", "-o", p2,
        "-t", "BSplineDisplacementField[0.3,3x2,0,3]", "-m", f"MeanSquares[{plane},{plane2},1,0]",
        "-c", "[3,1e-6,3]", "-f", "1", "-s", "0",
    )  # fmt: skip
    structure, values = _h5_structure(p + "Composite.h5")
    return {
        "composite.structure": structure,
        "composite.values": values,
        "2d.warp": Nifti(p2 + "0Warp.nii.gz"),
    }


@case("cli.ants.antsRegistration.bspline", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """The B-spline transform: an affine stage then BSpline with MeanSquares over two levels
    (the domain, the adaptor's resampling and decomposition, the scales of a B-spline
    transform, its sparse derivative), collapsed (``0GenericAffine.mat``, ``1BSpline.txt``), the
    warped image; in float with CC and ICP; then that B-spline transform as an initial
    transform (read back) before a SyN stage, collapsed with ANTS-76 corrected (both kept)."""
    a, b = ctx.file("anat.nii"), ctx.file("anat2.nii")
    la, lb = ctx.file("labels.nii"), ctx.file("labels2.nii")
    p, w = ctx.out("bsp_"), ctx.out("bsp_warped.nii")
    cli(
        "ants", "antsRegistration", "-d", "3", "-o", f"[{p},{w}]",
        "-t", "Affine[0.2]", "-m", f"MeanSquares[{a},{b},1,0]",
        "-c", "[3,1e-6,3]", "-f", "1", "-s", "0",
        "-t", "BSpline[0.2,2x2x1]", "-m", f"MeanSquares[{a},{b},1,0]",
        "-c", "[3x2,1e-6,3]", "-f", "2x1", "-s", "1x0vox",
    )  # fmt: skip
    q = ctx.out("bspf_")
    cli(
        "ants", "antsRegistration", "-d", "3", "--float", "1", "-o", q,
        "-t", "BSpline[0.2,20]", "-m", f"CC[{a},{b},1,2]", "-m", f"ICP[{la},{lb},0.5]",
        "-c", "[3,1e-6,3]", "-f", "1", "-s", "0",
    )  # fmt: skip
    r = ctx.out("bspr_")
    cli(
        "ants", "antsRegistration", "-d", "3", "-o", r, "-r", p + "1BSpline.txt",
        "-t", "SyN[0.25,3,0]", "-m", f"MeanSquares[{a},{b},1,0]",
        "-c", "[2,1e-6,3]", "-f", "1", "-s", "0",
    )  # fmt: skip
    return {
        "affine": File(p + "0GenericAffine.mat"),
        "bspline": File(p + "1BSpline.txt"),
        "warped": Nifti(w),
        "float.bspline": File(q + "0BSpline.txt"),
        "initial.bspline": File(r + "0BSpline.txt"),
        "initial.warp": Nifti(r + "1Warp.nii.gz"),
    }


@case("cli.ants.antsRegistration.bspline.reproduce", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """The B-spline stages with ANTs' defects reproduced: the collapse after an initial
    B-spline transform loses the SyN stage's fields (ANTS-76)."""
    a, b = ctx.file("anat.nii"), ctx.file("anat2.nii")
    p = ctx.out("bsp1_")
    cli(
        "ants", "antsRegistration", "-d", "3", "-o", p,
        "-t", "BSpline[0.2,1x1x1]", "-m", f"MeanSquares[{a},{b},1,0]",
        "-c", "[2,1e-6,3]", "-f", "1", "-s", "0", upstream_defects=REPRODUCE,
    )  # fmt: skip
    r = ctx.out("bsp1r_")
    cli(
        "ants", "antsRegistration", "-d", "3", "-o", r, "-r", p + "0BSpline.txt",
        "-t", "SyN[0.25,3,0]", "-m", f"MeanSquares[{a},{b},1,0]",
        "-c", "[2,1e-6,3]", "-f", "1", "-s", "0", upstream_defects=REPRODUCE,
    )  # fmt: skip
    return {
        "bspline": File(p + "0BSpline.txt"),
        "files": "\n".join(sorted(x.name for x in Path(r).parent.glob("bsp1r_*"))),
    }


@case("cli.ants.antsRegistration.velocity", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """The velocity-field stages, one level of two iterations each: Exponential (MeanSquares,
    scaling and squaring, the Gaussian update; ``-z 0`` writes the velocity field),
    BSplineExponential (CC), TimeVaryingVelocityField (MeanSquares, RK4 integration of the
    space-time field, its Gaussian smoothing), TimeVaryingBSplineVelocityField (MeanSquares,
    the space-time B-spline fit) and, in float, TimeVaryingVelocityField with Mattes."""
    a, b = ctx.file("anat.nii"), ctx.file("anat2.nii")
    files: dict[str, Any] = {}
    one = ("-c", "[2,1e-6,3]", "-f", "1", "-s", "0")
    runs = [
        ("exp", "Exponential[0.5,2,0.5]", f"MeanSquares[{a},{b},1,0]", ("-z", "0"), ("0Warp.nii.gz", "0InverseWarp.nii.gz", "0VelocityField.nii.gz")),
        ("bexp", "BSplineExponential[0.5,2x2x2,0,0,3]", f"CC[{a},{b},1,2]", (), ("0Warp.nii.gz", "0InverseWarp.nii.gz")),
        ("tvf", "TimeVaryingVelocityField[0.5,4,1,0,1,0]", f"MeanSquares[{a},{b},1,0]", ("-z", "0"), ("0Warp.nii.gz", "0InverseWarp.nii.gz", "0VelocityField.nii.gz")),
        ("tvb", "TimeVaryingBSplineVelocityField[0.5,2x2x2x2,3,3]", f"MeanSquares[{a},{b},1,0]", (), ("0Warp.nii.gz", "0InverseWarp.nii.gz")),
        ("tvf_float", "TimeVaryingVelocityField[0.5,3,1,0,1,0]", f"Mattes[{a},{b},1,12]", ("--float", "1"), ("0Warp.nii.gz", "0InverseWarp.nii.gz")),
    ]  # fmt: skip
    for name, transform, metric, extra, outputs in runs:
        prefix = ctx.out(f"{name}_")
        cli(
            "ants", "antsRegistration", "-d", "3", *extra, "-o", prefix,
            "-t", transform, "-m", metric, *one,
        )  # fmt: skip
        for o in outputs:
            files[f"{name}.{o.removesuffix('.nii.gz')}"] = Nifti(prefix + o)
    return files


@case("cli.ants.antsRegistration.corrections", covers=("cli:ants antsRegistration",))
def _(ctx: Context) -> dict[str, Any]:
    """Paths of the corrections decided on 2026-10-21: an affine stage after a ``BSpline``
    stage, through the B-spline transform's Jacobian with respect to position (ITK-35); IGDM
    over its k nearest points with Gaussian gradients and its true derivative (ANTS-67,
    ANTS-68); a B-spline displacement field with its base-level mesh at the base level
    (ANTS-78)."""
    a, b, m = ctx.file("anat.nii"), ctx.file("anat2.nii"), ctx.file("mask.nii")
    m2 = ctx.file("mask2.nii")
    one = ("-c", "[2,1e-6,3]", "-f", "1", "-s", "0")
    p = ctx.out("chain_")
    cli(
        "ants", "antsRegistration", "-d", "3", "-x", m, "-o", p,
        "-t", "BSpline[0.2,1x1x1]", "-m", f"MeanSquares[{a},{b},1,0]", *one,
        "-t", "Affine[0.1]", "-m", f"MeanSquares[{a},{b},1,0]", *one,
    )  # fmt: skip
    q = ctx.out("igdm_")
    cli(
        "ants", "antsRegistration", "-d", "3", "-x", m, "-o", q,
        "-t", "Rigid[0.1]", "-m", f"IGDM[{a},{b},1,{m},{m2},0x0x0,0,0,3,1.5]", *one,
    )  # fmt: skip
    r = ctx.out("bdf_")
    cli(
        "ants", "antsRegistration", "-d", "3", "-o", r,
        "-t", "BSplineDisplacementField[0.3,4x4x4,0,3]", "-m", f"MeanSquares[{a},{b},1,0]", *one,
    )  # fmt: skip
    return {
        "chain.bspline": File(p + "0BSpline.txt"),
        "chain.affine": File(p + "1GenericAffine.mat"),
        "igdm": File(q + "0GenericAffine.mat"),
        "bdf": Nifti(r + "0Warp.nii.gz"),
    }


@case("cli.ants.antsAI", covers=("cli:ants antsAI",))
def _(ctx: Context) -> dict[str, Any]:
    """``antsAI``'s paths: a rigid search from the principal axes with Mattes on regularly
    sampled points and a fixed mask; the centres of mass (a text file); an affine search with
    the joint-histogram MI and a translation grid; a similarity search with global
    correlation; a 2D rigid search over every pixel. Few start points (90-degree steps over a quarter turn)."""
    a, b, m = ctx.file("anat.nii"), ctx.file("anat2.nii"), ctx.file("mask.nii")
    files = {
        "rigid": ctx.out("rigid.mat"),
        "mass": ctx.out("mass.txt"),
        "affine": ctx.out("affine.mat"),
        "similarity": ctx.out("similarity.mat"),
        "rigid_2d": ctx.out("rigid2d.mat"),
    }
    search = ("-s", "[90,0.25]", "-c", "[2,1e-6,3]")
    cli(
        "ants", "antsAI", "-d", "3", "-m", f"Mattes[{a},{b},16,Regular,0.5]", "-x", m,
        "-t", "Rigid[0.1]", "-p", "1", *search, "-o", files["rigid"],
    )  # fmt: skip
    cli(
        "ants", "antsAI", "-d", "3", "-m", f"Mattes[{a},{b}]", "-t", "AlignCentersOfMass",
        "-o", files["mass"],
    )  # fmt: skip
    cli(
        "ants", "antsAI", "-d", "3", "-m", f"MI[{a},{b},12,Regular,0.5]", "-t", "Affine[0.1]",
        *search, "-g", "[2,2x0x0]", "-o", files["affine"],
    )  # fmt: skip
    cli(
        "ants", "antsAI", "-d", "3", "-m", f"GC[{a},{b},0,Regular,0.5]",
        "-t", "Similarity[0.1]", "-s", "[180,0.5]", "-c", "[2,1e-6,3]",
        "-o", files["similarity"],
    )  # fmt: skip
    cli(
        "ants", "antsAI", "-d", "2", "-m",
        f"Mattes[{ctx.file('plane.nii')},{ctx.file('plane2.nii')},12]", "-t", "Rigid[0.1]",
        "-s", "[45,0.5]", "-c", "[2,1e-6,3]", "-o", files["rigid_2d"],
    )  # fmt: skip
    return {name: File(path) for name, path in files.items()}


@case("cli.ants.antsAI.reproduce", covers=("cli:ants antsAI",))
def _(ctx: Context) -> dict[str, Any]:
    """ANTs' defects reproduced: a 3D similarity search whose translation grid is ignored
    (ANTS-52), and an alignment given iterations, which writes an empty transform file
    (ANTS-53)."""
    a, b = ctx.file("anat.nii"), ctx.file("anat2.nii")
    similarity, empty = ctx.out("similarity.mat"), ctx.out("empty.mat")
    cli(
        "ants", "antsAI", "-d", "3", "-m", f"Mattes[{a},{b},16,Regular,0.5]",
        "-t", "Similarity[0.1]", "-s", "[180,0.5]", "-c", "[2,1e-6,3]", "-g", "[2,2x0x0]",
        "-o", similarity, upstream_defects=REPRODUCE,
    )  # fmt: skip
    cli(
        "ants", "antsAI", "-d", "3", "-m", f"Mattes[{a},{b}]", "-t", "AlignGeometricCenters",
        "-c", "2", "-o", empty, upstream_defects=REPRODUCE,
    )  # fmt: skip
    return {"similarity": File(similarity), "empty": File(empty)}


@case("cli.ants.antsAffineInitializer", covers=("cli:ants antsAffineInitializer",))
def _(ctx: Context) -> dict[str, Any]:
    """``antsAffineInitializer``: a 3D search from the principal axes with a fixed mask; a 2D
    search of 5 local iterations (ANTS-54 corrected), one without a local search (0); the 4D
    path (the initial alignment only). Each start point's local search begins at the learning
    rate 0.1 (ITK-21 corrected)."""
    files = {
        "3d": ctx.out("init3d.mat"),
        "2d": ctx.out("init2d.mat"),
        "2d0": ctx.out("init2d0.mat"),
        "4d": ctx.out("init4d.mat"),
    }
    cli(
        "ants", "antsAffineInitializer", "3", ctx.file("anat.nii"), ctx.file("anat2.nii"),
        files["3d"], "45", "0.25", "1", "20", ctx.file("mask.nii"),
    )  # fmt: skip
    cli(
        "ants", "antsAffineInitializer", "2", ctx.file("plane.nii"), ctx.file("plane2.nii"),
        files["2d"], "30", "0.5", "0", "5",
    )  # fmt: skip
    cli(
        "ants", "antsAffineInitializer", "2", ctx.file("plane.nii"), ctx.file("plane2.nii"),
        files["2d0"], "30", "0.5", "0", "0",
    )  # fmt: skip
    cli(
        "ants", "antsAffineInitializer", "4", ctx.file("bold.nii"), ctx.file("bold.nii"),
        files["4d"], "10", "0.1", "1",
    )  # fmt: skip
    return {name: File(path) for name, path in files.items()}


@case("cli.ants.antsAffineInitializer.reproduce", covers=("cli:ants antsAffineInitializer",))
def _(ctx: Context) -> dict[str, Any]:
    """``cli.ants.antsAffineInitializer``'s 3D and 2D searches with ANTs' defects reproduced:
    the learning rate carried from one start point to the next (ITK-21) and the local-search
    argument not read (ANTS-54: the 2D search's 5 runs 20)."""
    files = {"3d": ctx.out("init3d.mat"), "2d": ctx.out("init2d.mat")}
    cli(
        "ants", "antsAffineInitializer", "3", ctx.file("anat.nii"), ctx.file("anat2.nii"),
        files["3d"], "45", "0.25", "1", "20", ctx.file("mask.nii"), upstream_defects=REPRODUCE,
    )  # fmt: skip
    cli(
        "ants", "antsAffineInitializer", "2", ctx.file("plane.nii"), ctx.file("plane2.nii"),
        files["2d"], "30", "0.5", "0", "5", upstream_defects=REPRODUCE,
    )  # fmt: skip
    return {name: File(path) for name, path in files.items()}


@case("py.ants.ai", covers=("lx.ants.ai",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.ants.ai``: an in-memory moving image, a rigid search with a translation grid and
    the parsed metric values."""
    res = lx.ants.ai(
        ctx.file("anat.nii"), anat2(), transform="Rigid", bins=12, sampling="Regular",
        sampling_percentage=0.5, search_factor=90, arc_fraction=0.25,
        translation_search_grid=(2, (2, 0, 0)), iterations=2, convergence_window=3,
    )  # fmt: skip
    return {
        "parameters": res.transform.parameters,
        "fixed": res.transform.fixed_parameters,
        "values": np.array(res.values, dtype=np.float64),
        "best": res.best_value,
    }


@case("cli.ants.antsAI.blobs", covers=("cli:ants antsAI",))
def _(ctx: Context) -> dict[str, Any]:
    """``antsAI -b`` (the blob alignment) in 2D: a rigid search from the blobs of a rotated
    plane, an affine one from 12 matched pairs of a shifted plane (ANTS-110 and ANTS-111
    corrected)."""
    a = ctx.file("blobs.nii")
    files = {"rigid": ctx.out("blobs_rigid.mat"), "affine": ctx.out("blobs_affine.mat")}
    cli(
        "ants", "antsAI", "-d", "2", "-m", f"Mattes[{a},{ctx.file('blobs_rotated.nii')},32]",
        "-t", "Rigid[0.1]", "-b", "20", "-s", "[90,0.25]", "-c", "[2,1e-6,3]",
        "-o", files["rigid"],
    )  # fmt: skip
    cli(
        "ants", "antsAI", "-d", "2", "-m", f"Mattes[{a},{ctx.file('blobs_shift.nii')},32]",
        "-t", "Affine[0.1]", "-b", "[20,12]", "-s", "[90,0.25]", "-o", files["affine"],
    )  # fmt: skip
    return {name: File(path) for name, path in files.items()}


def _blob_outputs(name: str, r: Any) -> dict[str, Any]:
    """Every step of a blob alignment. A NaN transform (ANTs' rigid fit without landmarks) is
    hashed as where it is NaN: NaN's sign bit differs between processors."""

    def blobs(items: list) -> np.ndarray:
        return np.array([[*b.index, b.sigma, b.radius, b.value] for b in items], np.float64)

    params = np.asarray(r.transform.parameters, np.float64)
    return {
        f"{name}.fixed_blobs": blobs(r.fixed_blobs),
        f"{name}.moving_blobs": blobs(r.moving_blobs),
        f"{name}.correspondence": r.correspondence,
        f"{name}.pairs": np.array(r.pairs, np.int64).reshape(-1, 2),
        f"{name}.landmarks": np.array(r.landmarks, np.int64),
        f"{name}.fixed_landmarks": r.fixed_landmarks,
        f"{name}.moving_landmarks": r.moving_landmarks,
        f"{name}.parameters": np.where(np.isnan(params), 0.0, params),
        f"{name}.nan": np.isnan(params),
    }


@case("py.ants.blob_alignment", covers=("lx.ants.blob_alignment",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.ants.blob_alignment`` (larmorx's default): the rotated plane fitted rigidly and
    affinely, from 4 threads (ANTS-110 corrected: 10 landmarks, where ANTs keeps 4); the
    shifted plane from files, rigidly, with at most 16 pairs (ANTS-111 corrected)."""
    fixed = blob_plane()
    rotated = blob_plane("rotated")
    calls = {
        "rigid": lambda: lx.ants.blob_alignment(fixed, rotated, blobs=20, n_threads=4),
        "affine": lambda: lx.ants.blob_alignment(fixed, rotated, blobs=20, transform="Affine"),
        "shift": lambda: lx.ants.blob_alignment(
            ctx.file("blobs.nii"), ctx.file("blobs_shift.nii"), blobs=(20, 16)
        ),
    }
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for name, call in calls.items():
            out |= _blob_outputs(name, call())
    return out


@case("py.ants.blob_alignment.reproduce", covers=("lx.ants.blob_alignment",))
def _(ctx: Context) -> dict[str, Any]:
    """ANTs' blob alignment reproduced: the rotated plane (ANTS-111's extra pair, ANTS-110's
    test of displacement lengths) fitted rigidly and affinely; the shifted plane, rigidly
    (ANTs' landmarks give the shift exactly); 3D, ``anat`` against ``anat2`` (no patch fits in
    a 24 × 20 × 16 grid: every pair is blob 0 with blob 0, ANTS-111, and the versor fit of
    coincident landmarks); a 2D rigid fit without landmarks (NaN, ANTS-114)."""
    fixed = blob_plane()
    kw = {"upstream_defects": REPRODUCE}
    calls = {
        "rigid": lambda: lx.ants.blob_alignment(fixed, blob_plane("rotated"), blobs=20, **kw),
        "affine": lambda: lx.ants.blob_alignment(
            fixed, blob_plane("rotated"), blobs=20, transform="Affine", **kw
        ),
        "shift": lambda: lx.ants.blob_alignment(fixed, blob_plane("shift"), blobs=20, **kw),
        "3d": lambda: lx.ants.blob_alignment(anat(), anat2(), blobs=8, **kw),
        "none": lambda: lx.ants.blob_alignment(fixed, blob_plane("rotated"), blobs=8, **kw),
    }
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for name, call in calls.items():
            out |= _blob_outputs(name, call())
    return out


@case("py.ants.affine_initializer", covers=("lx.ants.affine_initializer",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.ants.affine_initializer``: in-memory images, from the principal axes."""
    t = lx.ants.affine_initializer(
        anat(), anat2(), search_factor=45, radian_fraction=0.25, principal_axes=True
    )
    return {"parameters": t.parameters, "fixed": t.fixed_parameters}


@case("cli.ants.antsApplyTransforms.outputs", covers=("cli:ants antsApplyTransforms",))
def _(ctx: Context) -> dict[str, Any]:
    """The transform outputs: the chain collapsed to one affine (text) and inverted (MATLAB),
    as a composite (HDF5, an inverted Euler as a ``MatrixOffsetTransformBase``; MATLAB in
    float), and as a displacement field on the reference grid (NIfTI, the pointwise path through
    the field; float, the scan-line path of a linear chain)."""
    chain = ("-t", ctx.file("affine.mat"), "-t", f"[{ctx.file('rigid.txt')},1]")
    files = {
        "linear": ctx.out("linear.txt"),
        "linear_inverse": ctx.out("inverse.mat"),
        "composite": ctx.out("composite.h5"),
        "composite_float": ctx.out("composite_float.mat"),
        "field": ctx.out("field.nii.gz"),
        "field_float": ctx.out("field_float.nii"),
    }
    cli("ants", "antsApplyTransforms", "-d", "3", "-o", f"Linear[{files['linear']}]", *chain)
    cli(
        "ants", "antsApplyTransforms", "-d", "3", "-o", f"Linear[{files['linear_inverse']},1]",
        *chain,
    )  # fmt: skip
    cli(
        "ants", "antsApplyTransforms", "-d", "3",
        "-o", f"CompositeTransform[{files['composite']}]", "-t", ctx.file("warp.nii.gz"), *chain,
    )  # fmt: skip
    cli(
        "ants", "antsApplyTransforms", "-d", "3", "--float", "1",
        "-o", f"CompositeTransform[{files['composite_float']}]", *chain,
    )  # fmt: skip
    cli(
        "ants", "antsApplyTransforms", "-d", "3", "-r", ctx.file("reference.nii"),
        "-o", f"DisplacementField[{files['field']}]", "-t", ctx.file("warp.nii.gz"), *chain,
    )  # fmt: skip
    cli(
        "ants", "antsApplyTransforms", "-d", "3", "--float", "1", "-r", ctx.file("reference.nii"),
        "-o", f"[{files['field_float']},1]", *chain,
    )  # fmt: skip
    out: dict[str, Any] = {}
    for key, path in files.items():
        if path.endswith(".h5"):
            structure, values = _h5_structure(path)
            out[f"{key}.structure"] = structure
            out[f"{key}.values"] = values
        elif ".nii" in path:
            out[key] = Nifti(path)
        else:
            out[key] = File(path)
    return out


@case("py.ants.combine_transforms", covers=("lx.ants.combine_transforms",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.ants.combine_transforms``: a composite, the collapsed affine and its inverse in
    float, and a displacement field on the reference grid."""
    chain = [ctx.file("warp.nii.gz"), ctx.file("affine.mat"), ctx.file("rigid.txt")]
    flags = [False, False, True]
    composite = lx.ants.combine_transforms(chain, invert=flags)
    linear = lx.ants.combine_transforms(
        chain[1:], invert=flags[1:], output="linear", invert_linear=True, precision="float32"
    )
    field = lx.ants.combine_transforms(
        chain, invert=flags, output="displacement_field", reference=ctx.file("reference.nii")
    )
    out: dict[str, Any] = {}
    for key, xfms in (("composite", composite), ("linear", linear), ("field", field)):
        out[f"{key}.names"] = "\n".join(t.name for t in xfms)
        out[f"{key}.parameters"] = np.concatenate([np.asarray(t.parameters) for t in xfms])
        out[f"{key}.fixed"] = np.concatenate([t.fixed_parameters for t in xfms])
    return out


@case("py.ants.registration", covers=("lx.ants.registration",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.ants.registration``: an in-memory moving image, an initial centre alignment, a
    rigid stage with a fixed mask then an affine stage, not collapsed, with the warped images
    and the parsed iterations."""
    stage = lx.ants.RegistrationStage
    metric = lx.ants.RegistrationMetric
    a = ctx.file("anat.nii")
    res = lx.ants.registration(
        [
            stage("Rigid", 0.1, metric("Mattes", a, anat2(), bins=12, sampling="Regular",
                                       sampling_percentage=0.5),
                  iterations=[3, 2], shrink_factors=[2, 1], smoothing_sigmas=[1, 0],
                  convergence_window=3, masks=ctx.file("mask.nii")),
            stage("Affine", 0.1, metric("MeanSquares", a, anat2(), sampling="Random",
                                        sampling_percentage=0.5),
                  iterations=[3], shrink_factors=[1], smoothing_sigmas=[0], convergence_window=3),
        ],
        initial_moving_transforms=[lx.ants.AlignCenters(a, anat2(), "geometry")],
        collapse_output_transforms=False, warped=True, inverse_warped=True, random_seed=4,
    )  # fmt: skip
    out: dict[str, Any] = {
        "files": "\n".join(sorted(res.files)),
        "warped": res.warped.data,
        "inverse_warped": res.inverse_warped.data,
        "iterations": np.array([[i.stage, i.level, i.iteration, i.value] for i in res.iterations]),
    }
    for name, xfms in res.files.items():
        out[f"{name}.parameters"] = np.concatenate([np.asarray(t.parameters) for t in xfms])
    return out


@case("py.ants.registration.syn", covers=("lx.ants.registration",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.ants.registration`` with a SyN stage (CC on an in-memory moving image, two levels,
    the update and total variances): its field files and the warped image."""
    stage = lx.ants.RegistrationStage
    a = ctx.file("anat.nii")
    res = lx.ants.registration(
        [
            stage("SyN", 0.25, lx.ants.RegistrationMetric("CC", a, anat2(), radius=2),
                  iterations=[3, 2], shrink_factors=[2, 1], smoothing_sigmas=[1, 0],
                  convergence_window=3, update_field_variance=2.5, total_field_variance=0.5),
        ],
        warped=True,
    )  # fmt: skip
    out: dict[str, Any] = {
        "files": "\n".join(sorted(res.files)),
        "warped": res.warped.data,
        "iterations": np.array([[i.stage, i.level, i.iteration, i.value] for i in res.iterations]),
    }
    for name, xfms in res.files.items():
        out[f"{name}.parameters"] = np.concatenate([np.asarray(t.parameters) for t in xfms])
    return out


@case("py.ants.registration.bspline", covers=("lx.ants.registration",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.ants.registration`` with the B-spline and displacement-field stages: BSplineSyN (a
    knot spacing), then BSpline (a mesh), not collapsed; the files and the iterations."""
    stage = lx.ants.RegistrationStage
    a = ctx.file("anat.nii")
    metric = lx.ants.RegistrationMetric("MeanSquares", a, anat2())
    res = lx.ants.registration(
        [
            stage("BSplineSyN", 0.25, metric, iterations=[3], shrink_factors=[1],
                  smoothing_sigmas=[0], convergence_window=3, mesh_size=20.0),
            stage("GaussianDisplacementField", 0.25, metric, iterations=[2], shrink_factors=[1],
                  smoothing_sigmas=[0], convergence_window=3, update_field_variance=2.0),
            stage("BSpline", 0.2, metric, iterations=[2], shrink_factors=[1],
                  smoothing_sigmas=[0], convergence_window=3, mesh_size=(2, 2, 1)),
        ],
        collapse_output_transforms=False,
    )  # fmt: skip
    out: dict[str, Any] = {
        "files": "\n".join(sorted(res.files)),
        "iterations": np.array([[i.stage, i.level, i.iteration, i.value] for i in res.iterations]),
    }
    for name, xfms in res.files.items():
        out[f"{name}.parameters"] = np.concatenate([np.asarray(t.parameters) for t in xfms])
    return out


@case("py.ants.registration.pointsets", covers=("lx.ants.registration",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.ants.registration`` with point-set metrics: ICP between in-memory point arrays
    and a label image, then IGDM and Mattes in one stage."""
    stage = lx.ants.RegistrationStage
    a, m = ctx.file("anat.nii"), ctx.file("mask.nii")
    res = lx.ants.registration(
        [
            stage("Rigid", 0.1, lx.ants.PointSetMetric("ICP", point_set(0), point_set(1)),
                  iterations=[3], shrink_factors=[1], smoothing_sigmas=[0], convergence_window=3,
                  masks=m),
            stage("Affine", 0.1, [lx.ants.IntensityPointSetMetric(a, anat2(), m,
                                                                   ctx.file("mask2.nii")),
                                  lx.ants.RegistrationMetric("Mattes", a, anat2(), bins=12)],
                  iterations=[2], shrink_factors=[1], smoothing_sigmas=[0], convergence_window=3,
                  masks=m),
        ],
        dimension=3,
    )  # fmt: skip
    out: dict[str, Any] = {
        "iterations": np.array([[i.stage, i.level, i.iteration, i.value] for i in res.iterations])
    }
    for name, xfms in res.files.items():
        out[f"{name}.parameters"] = np.concatenate([np.asarray(t.parameters) for t in xfms])
    return out


# --- ANTs: the Python functions -----------------------------------------------------------------


@case("cli.ants.N4BiasFieldCorrection", covers=("cli:ants N4BiasFieldCorrection",))
def _(ctx: Context) -> dict[str, Any]:
    """A mask (outside restored, inside rescaled), a spline distance (padding), shrink 2, two
    fitting levels (lattice refinement), the bias field; on the oblique grid, whose first two
    axes ITK's gcc build computes in double precision."""
    out, bias = ctx.out("out.nii"), ctx.out("bias.nii")
    cli(
        "ants",
        "N4BiasFieldCorrection",
        "-d", "3",
        "-i", ctx.file("anat.nii"),
        "-x", ctx.file("mask.nii"),
        "-b", "[20]",
        "-s", "2",
        "-c", "[6x4,0]",
        "-o", f"[{out},{bias}]",
    )  # fmt: skip
    return {"out": Nifti(out), "bias": Nifti(bias)}


@case("cli.ants.N4BiasFieldCorrection.reproduce", covers=("cli:ants N4BiasFieldCorrection",))
def _(ctx: Context) -> dict[str, Any]:
    """``cli.ants.N4BiasFieldCorrection`` with ITK's defects reproduced (ANTS-38: the mask's
    first voxel is the log image's minimum)."""
    out, bias = ctx.out("out.nii"), ctx.out("bias.nii")
    cli(
        "ants",
        "N4BiasFieldCorrection",
        "-d", "3",
        "-i", ctx.file("anat.nii"),
        "-x", ctx.file("mask.nii"),
        "-b", "[20]",
        "-s", "2",
        "-c", "[6x4,0]",
        "-o", f"[{out},{bias}]",
        upstream_defects=REPRODUCE,
    )  # fmt: skip
    return {"out": Nifti(out), "bias": Nifti(bias)}


@case("cli.ants.DenoiseImage", covers=("cli:ants DenoiseImage",))
def _(ctx: Context) -> dict[str, Any]:
    """sMRIPrep's Rician model with a mask and the noise image; the Gaussian model with
    shrink 2 (the noise resampled with float coordinates) and per-axis radii; on the oblique
    grid."""
    out, noise = ctx.out("out.nii"), ctx.out("noise.nii")
    cli(
        "ants",
        "DenoiseImage",
        "-d", "3",
        "-i", ctx.file("anat.nii"),
        "-n", "Rician",
        "-x", ctx.file("mask.nii"),
        "-o", f"[{out},{noise}]",
    )  # fmt: skip
    shrunk, shrunk_noise = ctx.out("shrunk.nii"), ctx.out("shrunk_noise.nii")
    cli(
        "ants",
        "DenoiseImage",
        "-d", "3",
        "-i", ctx.file("anat.nii"),
        "-s", "2",
        "-p", "1x2x1",
        "-r", "2x1x1",
        "-o", f"[{shrunk},{shrunk_noise}]",
    )  # fmt: skip
    return {
        "out": Nifti(out),
        "noise": Nifti(noise),
        "shrunk": Nifti(shrunk),
        "shrunk_noise": Nifti(shrunk_noise),
    }


@case("cli.ants.DenoiseImage.reproduce", covers=("cli:ants DenoiseImage",))
def _(ctx: Context) -> dict[str, Any]:
    """``cli.ants.DenoiseImage``'s Rician model with ITK's defects reproduced (ANTS-43: the
    Rician correction factor becomes NaN at a high SNR; ANTS-44: the voxels outside the mask
    keep an unsmoothed bias)."""
    out, noise = ctx.out("out.nii"), ctx.out("noise.nii")
    cli(
        "ants",
        "DenoiseImage",
        "-d", "3",
        "-i", ctx.file("anat.nii"),
        "-n", "Rician",
        "-x", ctx.file("mask.nii"),
        "-o", f"[{out},{noise}]",
        upstream_defects=REPRODUCE,
    )  # fmt: skip
    return {"out": Nifti(out), "noise": Nifti(noise)}


@case("py.ants.denoise_image", covers=("lx.ants.denoise_image",))
def _(ctx: Context) -> dict[str, Any]:
    """The Rician model (sMRIPrep's); the Gaussian model with a mask; shrink 2; 2D; 4D with
    shrink 2 (4D patches, and the 4D interpolation with float coordinates)."""
    dn = lx.ants.denoise_image
    calls = {
        "rician": lambda: dn(anat()),
        "gaussian_mask": lambda: dn(anat2(), "Gaussian", mask=mask()),
        "shrink": lambda: dn(anat(), shrink_factor=2),
        "plane": lambda: dn(plane(), patch_radius=(1, 2)),
        "bold": lambda: dn(bold(), shrink_factor=2, search_radius=1),
    }  # fmt: skip
    out: dict[str, Any] = {}
    for name, call in calls.items():
        r = call()
        out[f"{name}.denoised"] = r.denoised.data
        out[f"{name}.noise"] = r.noise.data
    return out


@case("py.ants.denoise_image.reproduce", covers=("lx.ants.denoise_image",))
def _(ctx: Context) -> dict[str, Any]:
    """``py.ants.denoise_image``'s Rician cases with ITK's defect reproduced (ANTS-43)."""
    dn = lx.ants.denoise_image
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for name, r in (
            ("rician", dn(anat(), upstream_defects=REPRODUCE)),
            ("plane", dn(plane(), patch_radius=(1, 2), upstream_defects=REPRODUCE)),
        ):
            out[f"{name}.denoised"] = r.denoised.data
            out[f"{name}.noise"] = r.noise.data
    return out


def _atropos_cli(
    ctx: Context,
    name: str,
    args: list[str],
    classes: int,
    extra: tuple[str, ...] = (),
    upstream_defects: str = "fix",
) -> dict[str, Any]:
    """``Atropos <args> -o [<name>.nii,<name>_post%02d.nii(,...extra series)]``: the classified
    image and the series written."""
    seg = ctx.out(f"{name}.nii")
    series = [f"{name}_{s}%02d.nii" for s in ("post", *extra)]
    spec = ",".join([seg, *(ctx.out(s) for s in series)])
    cli("ants", "Atropos", *args, "-o", f"[{spec}]", upstream_defects=upstream_defects)
    out: dict[str, Any] = {name: Nifti(seg)}
    for s in series:
        for c in range(1, classes + 1):
            path = ctx.out(s.replace("%02d", f"{c:02d}"))
            out[os.path.basename(path)] = Nifti(path)
    return out


@case("cli.ants.Atropos", covers=("cli:ants Atropos",))
def _(ctx: Context) -> dict[str, Any]:
    """sMRIPrep's call (k-means, Gaussian, MRF 0.1); prior probability images (a ``%02d``
    series) with the Aristotle formulation, a label's Euclidean propagation, the likelihood and
    distance images; Otsu on two images with histogram Parzen windows, box-plot winsorizing and
    synchronous updates; 2D."""
    t, m = ctx.file("tissues.nii"), ctx.file("tissue_mask.nii")
    ctx.file("tissue_prior01.nii"), ctx.file("tissue_prior02.nii"), ctx.file("tissue_prior03.nii")
    priors = ctx.file("tissue_prior01.nii").replace("01.nii", "%02d.nii")
    out = _atropos_cli(ctx, "smriprep", [
        "-d", "3", "-a", t, "-x", m, "-i", "KMeans[3]", "-k", "Gaussian", "-m", "[0.1,1x1x1]",
        "-c", "[3,0]", "-r", "0",
    ], 3)  # fmt: skip
    out |= _atropos_cli(ctx, "priors", [
        "-d", "3", "-a", t, "-x", m, "-i", f"PriorProbabilityImages[3,{priors},0.5]",
        "-p", "Aristotle[1]", "-l", "1[1,0.5]", "-e", "1", "-r", "0",
    ], 3, ("lik", "dist"))  # fmt: skip
    out |= _atropos_cli(ctx, "otsu", [
        "-d", "3", "-a", t, "-a", ctx.file("tissues2.nii"), "-x", m, "-i", "Otsu[3]",
        "-k", "HistogramParzenWindows[1,16]", "-w", "BoxPlot[0.25,0.75,1.5]", "-g", "0",
        "-r", "0",
    ], 3)  # fmt: skip
    out |= _atropos_cli(ctx, "plane", [
        "-d", "2", "-a", ctx.file("plane.nii"), "-x", ctx.file("plane_mask.nii"),
        "-i", "KMeans[2]", "-r", "0",
    ], 2)  # fmt: skip
    return out


@case("cli.ants.Atropos.reproduce", covers=("cli:ants Atropos",))
def _(ctx: Context) -> dict[str, Any]:
    """ANTs' defects reproduced: sMRIPrep's call (ITK-50: the k-means centres); Grubbs-Rosner
    winsorizing, whose outputs ANTs keeps between calls (ANTS-94) and whose Student quantiles
    are NaN (ITK-51)."""
    t, m = ctx.file("tissues.nii"), ctx.file("tissue_mask.nii")
    out = _atropos_cli(ctx, "smriprep", [
        "-d", "3", "-a", t, "-x", m, "-i", "KMeans[3]", "-k", "Gaussian", "-m", "[0.1,1x1x1]",
        "-c", "[3,0]", "-r", "0",
    ], 3, upstream_defects=REPRODUCE)  # fmt: skip
    out |= _atropos_cli(ctx, "grubbs", [
        "-d", "3", "-a", t, "-x", m, "-i", "KMeans[3,50x110x170]",
        "-w", "GrubbsRosner[0.05,0.1]", "-r", "0",
    ], 3, upstream_defects=REPRODUCE)  # fmt: skip
    return out


def _atropos_tensors() -> list[lx.Image]:
    """Six tensor components (xx xy xz yy yz zz) per tissue of ``tissue_labels``, with integer
    noise, in tenths."""
    lab = tissue_labels().data.astype(np.int64)
    diag = [
        np.select([lab == 1, lab == 2, lab == 3], [a, b, c], 10)
        for a, b, c in ((20, 10, 15), (10, 10, 30), (10, 10, 5))
    ]
    out = []
    for q in range(6):
        base = {0: diag[0], 3: diag[1], 5: diag[2]}.get(q, 0)
        v = (base + ints(40 + q, SHAPE3, 0, 5)) / 10
        out.append(tissues().with_data(v.astype(np.float32)))
    return out


def _atropos_outputs(name: str, r: Any) -> dict[str, Any]:
    out: dict[str, Any] = {f"{name}.labels": r.labels.data}
    for kind in ("posteriors", "likelihoods", "distances", "smoothed"):
        for c, img in enumerate(getattr(r, kind), 1):
            out[f"{name}.{kind}{c}"] = img.data
    if r.icm_codes is not None:
        out[f"{name}.icm"] = r.icm_codes.data
    return out


@case("py.ants.atropos", covers=("lx.ants.atropos",))
def _(ctx: Context) -> dict[str, Any]:
    """In-memory images: given k-means centres with Grubbs-Rosner winsorizing (outliers found,
    ITK-51 corrected); prior probabilities with adaptive B-spline smoothing and the sigmoid
    formulation; a prior label image with the Plato formulation, annealing and the ICM codes;
    random labels; manifold Parzen windows with local covariances; the log-Euclidean and the
    joint shape and orientation models on tensors; partial-volume classes, without and with the
    MRF (ANTS-106 corrected: a partial-volume label is a member of its own set); minimized
    memory; a 4D series."""
    a = lx.ants
    t, m, lab = tissues(), tissue_mask(), tissue_labels()
    priors = [tissue_prior(c) for c in (1, 2, 3)]
    tens = _atropos_tensors()
    b = bold()
    bmask = b.with_data(np.repeat(ellipsoid(SHAPE4[:3], 9, 10)[..., None], 4, 3).astype(np.uint8))
    calls = {
        "centres": lambda: a.atropos(t, m, kmeans_centers=[50, 110, 170],
                                     outliers=a.GrubbsRosner(), use_random_seed=False),
        "smooth": lambda: a.atropos(t, m, initialization="prior-probabilities", priors=priors,
                                    prior_weight=0.25, prior_threshold=0.2,
                                    posterior_formulation="sigmoid", adaptive_smoothing=0.5,
                                    bspline=(2, 2, 3), smoothed_images=True, iterations=2,
                                    use_random_seed=False),
        "label": lambda: a.atropos(t, m, initialization="prior-label", prior_label=lab,
                                   prior_weight=0.5, posterior_formulation="plato",
                                   label_propagation=(1.0, 0.75), icm_code_image=True,
                                   annealing=(2.0, 0.5, 0.6), use_random_seed=False),
        "random": lambda: a.atropos(t, m, classes=2, initialization="random",
                                    mrf_smoothing=0.0, iterations=2),
        "mpw": lambda: a.atropos(t, m, likelihood=a.ManifoldParzenWindows(1.0, 10, 5, 1.0),
                                 iterations=2, use_random_seed=False),
        "logeuc": lambda: a.atropos(tens, m, likelihood=a.LogEuclideanGaussian(), iterations=2,
                                    use_random_seed=False),
        "joint": lambda: a.atropos(tens, m, iterations=1, use_random_seed=False,
                                   likelihood=a.JointShapeAndOrientationProbability(2.0, 16, 1.0, 8)),
        "pv": lambda: a.atropos(t, m, partial_volume=[(1, 2), (2, 3)],
                                partial_volume_likelihoods=True, mrf_smoothing=0.0, iterations=2,
                                use_random_seed=False),
        "pv_mrf": lambda: a.atropos(t, m, partial_volume=[(1, 2), (2, 3)],
                                    partial_volume_likelihoods=True, mrf_smoothing=0.1,
                                    iterations=2, use_random_seed=False),
        "minmem": lambda: a.atropos(t, m, minimize_memory=True, use_random_seed=False),
        "bold": lambda: a.atropos(b, bmask, mrf_radius=(1, 1, 1, 0), iterations=2,
                                  use_random_seed=False),
    }  # fmt: skip
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for name, call in calls.items():
            out |= _atropos_outputs(name, call())
    return out


@case("py.ants.atropos.reproduce", covers=("lx.ants.atropos",))
def _(ctx: Context) -> dict[str, Any]:
    """ANTs' defects reproduced: partial-volume classes that keep their first means (ANTS-96),
    the joint shape and orientation model at the raw components (ANTS-103), prior label
    propagation, and several images' k-means (ANTS-90)."""
    a = lx.ants
    t, m, lab = tissues(), tissue_mask(), tissue_labels()
    calls = {
        "pv": lambda: a.atropos(t, m, partial_volume=[(1, 2), (2, 3)],
                                partial_volume_likelihoods=True, mrf_smoothing=0.0, iterations=2,
                                use_random_seed=False, upstream_defects=REPRODUCE),
        "joint": lambda: a.atropos(_atropos_tensors(), m, iterations=1, use_random_seed=False,
                                   likelihood=a.JointShapeAndOrientationProbability(2.0, 16, 1.0, 8),
                                   upstream_defects=REPRODUCE),
        "label": lambda: a.atropos(t, m, initialization="prior-label", prior_label=lab,
                                   prior_weight=0.5, label_propagation=(1.0, 0.75),
                                   use_random_seed=False, upstream_defects=REPRODUCE),
        "multi": lambda: a.atropos([t, tissues2()], m, use_random_seed=False,
                                   upstream_defects=REPRODUCE),
    }  # fmt: skip
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for name, call in calls.items():
            out |= _atropos_outputs(name, call())
    return out


@case("py.ants.n4", covers=("lx.ants.n4_bias_field_correction",))
def _(ctx: Context) -> dict[str, Any]:
    """ANTs' defaults with few iterations; a weight image with a mesh, quadratic splines and
    other histogram settings; quintic splines (Cox-de Boor kernels); a convergence threshold
    that ends the level; 2D; 4D."""
    n4 = lx.ants.n4_bias_field_correction
    calls = {
        "default": lambda: n4(anat(), convergence=([5], 0.0)),
        "weight_mesh": lambda: n4(
            anat(),
            weight=probability(),
            shrink_factor=2,
            convergence=([4, 3], 0.0),
            bspline_fitting=(2, 1, 1),
            spline_order=2,
            histogram_sharpening=(0.2, 0.02, 64),
        ),
        "quintic": lambda: n4(anat(), shrink_factor=2, convergence=([3], 0.0), bspline_fitting=(1, 1, 1), spline_order=5),
        "threshold": lambda: n4(anat2(), mask=mask(), shrink_factor=2, convergence=([30], 0.02), rescale_intensities=True),
        "plane": lambda: n4(plane(), bspline_fitting=12.0, shrink_factor=2, convergence=([4, 4], 0.0)),
        "bold": lambda: n4(bold(), shrink_factor=2, convergence=([3, 2], 0.0)),
    }  # fmt: skip
    out: dict[str, Any] = {}
    for name, call in calls.items():
        r = call()
        out[f"{name}.corrected"] = r.corrected.data
        out[f"{name}.bias"] = r.bias_field.data
        out[f"{name}.convergence"] = np.array([it.convergence for it in r.iterations], np.float32)
    return out


@case("py.ants.n4.reproduce", covers=("lx.ants.n4_bias_field_correction",))
def _(ctx: Context) -> dict[str, Any]:
    """``py.ants.n4``'s masked case with ITK's defects reproduced (ANTS-38), and its unmasked
    4D case, whose zero voxels ITK keeps in its log image (ANTS-40)."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        r = lx.ants.n4_bias_field_correction(anat2(), mask=mask(), shrink_factor=2, convergence=([30], 0.02), rescale_intensities=True, upstream_defects=REPRODUCE)  # fmt: skip
        b = lx.ants.n4_bias_field_correction(bold(), shrink_factor=2, convergence=([3, 2], 0.0), upstream_defects=REPRODUCE)  # fmt: skip
    return {
        "threshold.corrected": r.corrected.data,
        "threshold.bias": r.bias_field.data,
        "threshold.convergence": np.array([it.convergence for it in r.iterations], np.float32),
        "bold.corrected": b.corrected.data,
        "bold.bias": b.bias_field.data,
        "bold.convergence": np.array([it.convergence for it in b.iterations], np.float32),
    }


@case("py.ants.image_math", covers=("lx.ants.image_math",))
def _(ctx: Context) -> dict[str, Any]:
    """The generic ``image_math`` on in-memory images (Normalize by the mean)."""
    return {"normalize": lx.ants.image_math("Normalize", anat(), 1).data}


@case("py.ants.image_math_operations", covers=("lx.ants.image_math_operations",))
def _(ctx: Context) -> dict[str, Any]:
    ops = lx.ants.image_math_operations()
    return {"operations": json.dumps(ops, sort_keys=True)}


@case(
    "py.ants.arithmetic",
    covers=("lx.ants.image_arithmetic", "lx.ants.add_to_zero", "lx.ants.negative_image"),
)
def _(ctx: Context) -> dict[str, Any]:
    return {
        "divide": lx.ants.image_arithmetic(anat(), "divide", signed()).data,
        "power": lx.ants.image_arithmetic(anat(), "power", 0.75).data,
        "add_to_zero": lx.ants.add_to_zero(mask(), anat()).data,
        "negative": lx.ants.negative_image(signed()).data,
    }


@case("py.ants.arithmetic.reproduce", covers=("lx.ants.image_arithmetic",))
def _(ctx: Context) -> dict[str, Any]:
    """``py.ants.arithmetic``'s division with ANTs' defect reproduced (ANTS-08)."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        divide = lx.ants.image_arithmetic(anat(), "divide", signed(), upstream_defects=REPRODUCE)
    return {"divide": divide.data}


@case(
    "py.ants.intensity",
    covers=("lx.ants.truncate_image_intensity", "lx.ants.normalize_image", "lx.ants.rescale_image"),
)
def _(ctx: Context) -> dict[str, Any]:
    return {
        "truncate": lx.ants.truncate_image_intensity(anat(), 0.02, 0.98, 128, mask=mask()).data,
        "normalize": lx.ants.normalize_image(anat(), mask()).data,
        "rescale": lx.ants.rescale_image(anat(), -1.0, 1.0).data,
    }


@case(
    "py.ants.threshold",
    covers=(
        "lx.ants.threshold_image",
        "lx.ants.otsu_threshold",
        "lx.ants.kmeans_threshold",
        "lx.ants.multiply_images",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    otsu = lx.ants.otsu_threshold(anat(), 2, mask=mask())
    kmeans = lx.ants.kmeans_threshold(anat(), 3, mask=mask())
    return {
        "threshold": lx.ants.threshold_image(anat(), 300.0, 460.0, 2.0, -1.0).data,
        "otsu": otsu.image.data,
        "otsu.thresholds": np.array(otsu.thresholds),
        "kmeans": kmeans.image.data,
        "kmeans.means": np.array(kmeans.means),
        "multiply": lx.ants.multiply_images(anat(), 0.37).data,
    }


@case(
    "py.ants.smoothing",
    covers=(
        "lx.ants.smooth_image",
        "lx.ants.discrete_gaussian",
        "lx.ants.laplacian",
        "lx.ants.gradient_magnitude",
        "lx.ants.unsharp_mask",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    return {
        "smooth": lx.ants.smooth_image(anat(), [1.0, 1.5, 0.5], sigma_in_physical_units=True).data,
        "median": lx.ants.smooth_image(anat(), 1, median=True).data,
        "discrete_gaussian": lx.ants.discrete_gaussian(anat(), [1.2, 2.0, 1.5]).data,
        "laplacian": lx.ants.laplacian(anat(), 1.0).data,
        "gradient": lx.ants.gradient_magnitude(anat(), 1.5, normalize=True).data,
        "unsharp": lx.ants.unsharp_mask(anat(), 0.5, 1.0, 0.0, radius_in_physical_units=True).data,
    }


@case("py.ants.resample", covers=("lx.ants.resample_image_by_spacing", "lx.ants.resample_image"))
def _(ctx: Context) -> dict[str, Any]:
    """Each interpolator of ResampleImage once, by spacing and by size, an integer pixel type,
    and the 4D path."""
    out: dict[str, Any] = {}
    calls = {
        "by_spacing": lambda: lx.ants.resample_image_by_spacing(anat(), [3.0, 2.0, 2.5], smooth=False, nearest=True, add_voxels=1),
        "by_spacing_smooth": lambda: lx.ants.resample_image_by_spacing(anat(), [4.0, 5.0, 6.0]),
        "nearest_short": lambda: lx.ants.resample_image(anat(), size=[20, 16, 12], interpolation="nearest", pixel_type="short"),
        "gaussian": lambda: lx.ants.resample_image(anat(), [2.5, 2.5, 2.5], interpolation="gaussian"),
        "sinc": lambda: lx.ants.resample_image(anat(), [2.2, 2.8, 3.3], interpolation="sinc", window="welch"),
        "bspline": lambda: lx.ants.resample_image(anat(), [2.6, 2.1, 2.9], interpolation="bspline", order=5),
        "linear_4d": lambda: lx.ants.resample_image(bold(), [2.5, 3.5, 3.0, 2.0]),
    }  # fmt: skip
    for name, call in calls.items():
        out.update(image_outputs(name, call(), geometry=True))
    return out


@case("py.ants.resample.reproduce", covers=("lx.ants.resample_image_by_spacing",))
def _(ctx: Context) -> dict[str, Any]:
    """``py.ants.resample``'s ResampleImageBySpacing calls with ANTs' defect reproduced
    (ANTS-32: the sigma in millimetres, the outside value at index (1, 1, 1))."""
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        calls = {
            "by_spacing": lambda: lx.ants.resample_image_by_spacing(anat(), [3.0, 2.0, 2.5], smooth=False, nearest=True, add_voxels=1, upstream_defects=REPRODUCE),
            "by_spacing_smooth": lambda: lx.ants.resample_image_by_spacing(anat(), [4.0, 5.0, 6.0], upstream_defects=REPRODUCE),
        }  # fmt: skip
        for name, call in calls.items():
            out.update(image_outputs(name, call(), geometry=True))
    return out


def fractional_labels() -> lx.Image:
    """``labels`` times 0.4: label values 0.4 to 2 (ANTS-23's fractional labels)."""
    return labels().with_data((labels().data * 0.4).astype(np.float32))


@case(
    "py.ants.morphology",
    covers=(
        "lx.ants.morphology",
        "lx.ants.morphological_dilate",
        "lx.ants.morphological_erode",
        "lx.ants.morphological_open",
        "lx.ants.morphological_close",
        "lx.ants.grayscale_dilate",
        "lx.ants.grayscale_erode",
        "lx.ants.grayscale_open",
        "lx.ants.grayscale_close",
        "lx.ants.fill_holes",
        "lx.ants.pad_image",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    out = {
        "MO": lx.ants.morphology(labels(), "MO", 1, value=2).data,
        "dilate": lx.ants.morphological_dilate(mask(), 2).data,
        "erode": lx.ants.morphological_erode(mask(), 1).data,
        "open": lx.ants.morphological_open(mask(), 2).data,
        "close": lx.ants.morphological_close(mask(), 1).data,
        "grayscale_dilate": lx.ants.grayscale_dilate(anat(), 2).data,
        "grayscale_erode": lx.ants.grayscale_erode(anat(), 1).data,
        "grayscale_open": lx.ants.grayscale_open(anat(), 2).data,
        "grayscale_close": lx.ants.grayscale_close(anat(), 2).data,
        "fill_holes": lx.ants.fill_holes(mask(), 0.5).data,
        "erode_labels": lx.ants.morphological_erode(labels(), 1, value=1).data,
        "open_zeros": lx.ants.morphological_open(mask(), 1, value=0).data,
    }
    out.update(image_outputs("pad", lx.ants.pad_image(anat(), -2.5), geometry=True))
    return out


@case(
    "py.ants.morphology.reproduce",
    covers=(
        "lx.ants.morphological_erode",
        "lx.ants.morphological_open",
        "lx.ants.pad_image",
        "lx.ants.extract_contours",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """The corrected paths of ``py.ants.morphology`` and ``py.ants.components`` with ANTs'
    defects reproduced: ``ME`` on labels and ``MO`` with the foreground 0 (ANTS-17), a
    fractional pad (ANTS-22), contours of fractional labels (ANTS-23)."""
    r = REPRODUCE
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        out = {
            "erode_labels": lx.ants.morphological_erode(labels(), 1, value=1, upstream_defects=r).data,
            "open_zeros": lx.ants.morphological_open(mask(), 1, value=0, upstream_defects=r).data,
            "extract_contours_fractional": lx.ants.extract_contours(fractional_labels(), upstream_defects=r).data,
        }  # fmt: skip
        out.update(
            image_outputs("pad", lx.ants.pad_image(anat(), -2.5, upstream_defects=r), geometry=True)
        )
    return out


@case(
    "py.ants.components",
    covers=(
        "lx.ants.largest_component",
        "lx.ants.distance_map",
        "lx.ants.maurer_distance",
        "lx.ants.extract_contours",
        "lx.ants.threshold_at_mean",
        "lx.ants.replace_voxel_value",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    return {
        "largest_component": lx.ants.largest_component(mask(), 0).data,
        "distance_map": lx.ants.distance_map(labels()).data,
        "maurer_distance": lx.ants.maurer_distance(labels(), 2.0).data,
        "extract_contours": lx.ants.extract_contours(labels(), fully_connected=False).data,
        "extract_contours_fractional": lx.ants.extract_contours(fractional_labels()).data,
        "threshold_at_mean": lx.ants.threshold_at_mean(anat(), 1.2).data,
        "replace_voxel_value": lx.ants.replace_voxel_value(labels(), 1, 2, 9).data,
    }


#: Every interpolator of antsApplyTransforms (``-n``); the windowed sincs use different
#: window functions.
APPLY_INTERPOLATORS = (
    "linear",
    "nearest",
    "bspline",
    "gaussian",
    "multilabel",
    "genericlabel",
    "lanczos",
    "hamming",
    "cosine",
    "welch",
    "blackman",
)


@case("py.ants.apply_transforms", covers=("lx.ants.apply_transforms",))
def _(ctx: Context) -> dict[str, Any]:
    """Every interpolator once, through a displacement field and an affine onto another grid;
    labels for the label interpolators; an integer output type."""
    reference = lx.load(ctx.file("reference.nii"))
    out: dict[str, Any] = {}
    for interp in APPLY_INTERPOLATORS:
        image = labels() if "label" in interp else anat()
        img = lx.ants.apply_transforms(
            image, reference, [field_xfm(), AFFINE_XFM], interpolation=interp, default_value=-1.0
        )
        out[interp] = img.data
    out["affine"] = img.affine
    out["int16"] = lx.ants.apply_transforms(
        anat(), reference, [AFFINE_XFM], invert=[True], dtype=np.int16
    ).data
    return out


@case("py.ants.apply_transforms.float32", covers=("lx.ants.apply_transforms",))
def _(ctx: Context) -> dict[str, Any]:
    """``precision="float32"`` (``--float 1``): every interpolator once through a displacement
    field and an affine (each interpolator's float coordinate handling), and the scan-line path
    through an inverted Euler transform (float sin/cos and inverse)."""
    reference = lx.load(ctx.file("reference.nii"))
    out: dict[str, Any] = {}
    for interp in APPLY_INTERPOLATORS:
        image = labels() if "label" in interp else anat()
        out[interp] = lx.ants.apply_transforms(
            image,
            reference,
            [field_xfm(), AFFINE_XFM],
            interpolation=interp,
            default_value=-1.0,
            precision="float32",
        ).data
    out["lines"] = lx.ants.apply_transforms(
        anat(), reference, [AFFINE_XFM, RIGID_XFM], invert=[False, True], precision="float32"
    ).data
    return out


@case("py.ants.apply_transforms.4d", covers=("lx.ants.apply_transforms",))
def _(ctx: Context) -> dict[str, Any]:
    """A time series from a file, read as ITK reads it."""
    img = lx.ants.apply_transforms(
        ctx.file("bold.nii"), anat(), [RIGID_XFM], interpolation="bspline", order=2
    )
    return image_outputs("series", img, geometry=True)


@case("py.ants.apply_transforms_to_points", covers=("lx.ants.apply_transforms_to_points",))
def _(ctx: Context) -> dict[str, Any]:
    points = np.stack([ints(20 + d, (50,), -400, 400) / 16 for d in range(4)], axis=1)
    return {
        "lps": lx.ants.apply_transforms_to_points(points, [AFFINE_XFM, field_xfm()]),
        "ras": lx.ants.apply_transforms_to_points(
            points[:, :3], [RIGID_XFM], invert=[True], coordinates="ras"
        ),
    }


# --- AFNI ---------------------------------------------------------------------------------------


@case("cli.afni.3dTshift", covers=("cli:afni 3dTshift",))
def _(ctx: Context) -> dict[str, Any]:
    """The int16 series with a scale factor, Fourier interpolation (AFNI's default)."""
    out = ctx.out("out.nii")
    stdout = cli("afni", "3dTshift", "-tpattern", "alt+z2", "-prefix", out, ctx.file("series.nii"))
    return {"out": Nifti(out), "stdout": stdout}


#: Slice times (s) for the 5 slices of the 3dTshift series.
SLICE_TIMES = (0.0, 1.2, 0.4, 1.6, 0.8)


#: ``lx.afni.tshift`` cases run the clean-room original (the replica's golden cases are in
#: ``crates/larmorx-cli/tests/afni_replica_golden.rs``).
ORIGINAL = "clean-room"


@case("py.afni.tshift", covers=("lx.afni.tshift",))
def _(ctx: Context) -> dict[str, Any]:
    """Every interpolation method on float32 data in memory."""
    out: dict[str, Any] = {}
    for method in lx.afni.METHODS:
        img = lx.afni.tshift(
            series(), slice_times=SLICE_TIMES, method=method, implementation=ORIGINAL
        )
        out[method] = img.data
    out["header"] = img.header.to_bytes()
    return out


@case("py.afni.tshift.options", covers=("lx.afni.tshift",))
def _(ctx: Context) -> dict[str, Any]:
    """A scaled int16 file (AFNI's reading rules), uint8 data, and the restore and detrend
    options."""
    u8 = series().with_data(np.asfortranarray((_series_values() // 8 - 80).astype(np.uint8)))
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        no_detrend = lx.afni.tshift(u8, slice_times="seq-z", slice=1, detrend=False, method="cubic", implementation=ORIGINAL)  # fmt: skip
    file_img = lx.afni.tshift(
        ctx.file("series.nii"),
        slice_times="alt-z",
        ignore=2,
        restore="intercept",
        method="quintic",
        implementation=ORIGINAL,
    )
    return {
        **image_outputs("file", file_img, header=True),
        "uint8_no_detrend": no_detrend.data,
        "restore_none": lx.afni.tshift(series(), slice_times=SLICE_TIMES, tzero=0.3, restore="none", method="wsinc5", tr=2.5, implementation=ORIGINAL).data,
    }  # fmt: skip


@case("cli.afni.3dTshift.reproduce", covers=("cli:afni 3dTshift",))
def _(ctx: Context) -> dict[str, Any]:
    """AFNI's defects reproduced: a negative scl_slope (AFNI-01), with -no_detrend (every voxel
    de-meaned in both modes since AFNI 26.3.05; AFNI 25.2.09's voxel pairs were AFNI-05)."""
    out = ctx.out("out.nii")
    cli("afni", "3dTshift", "-tpattern", "alt-z", "-cubic", "-no_detrend", "-prefix", out, ctx.file("series_negative.nii"), upstream_defects=REPRODUCE)  # fmt: skip
    return {"out": Nifti(out)}


@case("cli.afni.3dTshift.wsinc")
def _(ctx: Context) -> dict[str, Any]:
    """3dTshift's weighted sinc with ``reproduce``: glibc 2.35's ``sinf`` and ``cosf`` (spec
    §5.3, GLIBC-07; the default's are correctly rounded) on slice times whose weights the two
    give other last bits (``-wsinc5``, ``-wsinc9``); the default names GLIBC-07 exactly where
    its values differ."""
    src = ctx.out("series_f32.nii")
    lx.save(series(), src)
    out: dict[str, Any] = {}
    for method, times in (("-wsinc5", "0 0.567 1.409 1.372 0.416"), ("-wsinc9", "0 0.003 1.85 0.567 0.597")):  # fmt: skip
        o = ctx.out(f"{method[1:]}.nii")
        cli("afni", "3dTshift", method, "-tpattern", f"@1D: {times}", "-prefix", o, src, upstream_defects=REPRODUCE)  # fmt: skip
        out[method[1:]] = Nifti(o)
    code, named = cli_status("afni", "3dTshift", "-wsinc5", "-tpattern", "@1D: 0 0.567 1.409 1.372 0.416", "-prefix", ctx.out("fix.nii"), src)  # fmt: skip
    out["fix:status"], out["fix:named"] = code, " ".join(named)
    return out


@case("py.afni.tshift.reproduce", covers=("lx.afni.tshift",))
def _(ctx: Context) -> dict[str, Any]:
    """``py.afni.tshift.options``' uint8 series without detrending, reproduced: every voxel
    de-meaned, as AFNI 26.3.05 does (AFNI 25.2.09's voxel pairs were AFNI-05)."""
    u8 = series().with_data(np.asfortranarray((_series_values() // 8 - 80).astype(np.uint8)))
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        no_detrend = lx.afni.tshift(u8, slice_times="seq-z", slice=1, detrend=False, method="cubic", implementation=ORIGINAL, upstream_defects=REPRODUCE)  # fmt: skip
    return {"uint8_no_detrend": no_detrend.data}


@case("cli.afni.3dTshift.geometry", covers=("cli:afni 3dTshift",))
def _(ctx: Context) -> dict[str, Any]:
    """A slightly oblique grid in metres: the tilt and the metres converted by default; AFNI's
    plumb matrix with its offsets in metres reproduced (AFNI-16, AFNI-07; the quaternion of
    the cardinal matrix, the steps converted)."""
    fixed, afni = ctx.out("fix.nii"), ctx.out("reproduce.nii")
    args = ("afni", "3dTshift", "-tpattern", "alt+z", "-linear")
    cli(*args, "-prefix", fixed, ctx.file("series_metre.nii"))
    cli(*args, "-prefix", afni, ctx.file("series_metre.nii"), upstream_defects=REPRODUCE)
    return {"fix": Nifti(fixed), "reproduce": Nifti(afni)}


@case("cli.afni.3dTshift.copy", covers=("cli:afni 3dTshift",))
def _(ctx: Context) -> dict[str, Any]:
    """A copy of the input keeping its header slice times (all within 3 ms of 0): the slice
    fields derived from them, slice_end nz - 1 by default and 0 reproduced (AFNI-08)."""
    fixed, afni = ctx.out("fix.nii"), ctx.out("reproduce.nii")
    cli("afni", "3dTshift", "-prefix", fixed, ctx.file("series_tiny_times.nii"))
    cli("afni", "3dTshift", "-prefix", afni, ctx.file("series_tiny_times.nii"), upstream_defects=REPRODUCE)  # fmt: skip
    return {"fix": Nifti(fixed), "reproduce": Nifti(afni)}


@case("cli.afni.3dTshift.scale-no", covers=("cli:afni 3dTshift",))
def _(ctx: Context) -> dict[str, Any]:
    """AFNI_NIFTI_SCALE=NO (as -D) on int16 data with a slope and an intercept: the intercept
    kept in the header by default, the data read as without the variable with -rlt -ignore,
    and AFNI's output (the intercept dropped) reproduced (AFNI-23)."""
    out = {name: ctx.out(f"{name}.nii") for name in ("fix", "rlt_ignore", "reproduce")}
    src = ctx.file("series_slope_inter.nii")
    args = ("afni", "3dTshift", "-DAFNI_NIFTI_SCALE=NO", "-tpattern", "alt+z", "-cubic")
    cli(*args, "-prefix", out["fix"], src)
    cli(*args, "-rlt", "-ignore", "2", "-prefix", out["rlt_ignore"], src)
    cli(*args, "-prefix", out["reproduce"], src, upstream_defects=REPRODUCE)
    return {name: Nifti(path) for name, path in out.items()}


@case("cli.afni.3dTshift.globals", covers=("cli:afni 3dTshift",))
def _(ctx: Context) -> dict[str, Any]:
    """AFNI's global options: -overwrite after the dataset replaces an existing output, and
    -D sets AFNI's variables (renaming the output to _AA1, NIfTI-2 output, the tlrc view)."""
    out = ctx.out("out.nii")
    with open(out, "wb") as f:
        f.write(b"taken")
    src = ctx.file("series.nii")
    stdout = cli("afni", "3dTshift", "-tpattern", "seq+z", "-prefix", out, src, "-overwrite")
    cli("afni", "3dTshift", "-DAFNI_DECONFLICT=YES", "-DAFNI_NIFTI_WRITE_TYPE=2", "-DAFNI_NIFTI_VIEW=tlrc", "-tpattern", "seq+z", "-prefix", out, src)  # fmt: skip
    return {"out": Nifti(out), "renamed": Nifti(ctx.out("out_AA1.nii")), "stdout": stdout}


@case("py.afni.tshift.settings", covers=("lx.afni.tshift",))
def _(ctx: Context) -> dict[str, Any]:
    """``afni_settings`` in the clean-room original: AFNI_NIFTI_SCALE=NO (the intercept in the
    header) and NIfTI-2 header fields."""
    settings = {"AFNI_NIFTI_SCALE": "NO", "AFNI_NIFTI_WRITE_TYPE": "2"}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        img = lx.afni.tshift(
            ctx.file("series_slope_inter.nii"),
            slice_times=SLICE_TIMES,
            method="heptic",
            afni_settings=settings,
            implementation=ORIGINAL,
        )
    return image_outputs("out", img, header=True)


@case("cli.afni.3dAutomask", covers=("cli:afni 3dAutomask",))
def _(ctx: Context) -> dict[str, Any]:
    """fMRIPrep's call (-apply_prefix, -dilate 1) with -depth on the oblique float32 volume:
    the gradual clip level, clusters, peeling, holes, the masked input."""
    mask, masked, depth = ctx.out("mask.nii"), ctx.out("masked.nii"), ctx.out("depth.nii")
    cli("afni", "3dAutomask", "-q", "-apply_prefix", masked, "-dilate", "1", "-depth", depth, "-prefix", mask, ctx.file("anat.nii"))  # fmt: skip
    return {"mask": Nifti(mask), "masked": Nifti(masked), "depth": Nifti(depth)}


@case("cli.afni.3dAutomask.options", covers=("cli:afni 3dAutomask",))
def _(ctx: Context) -> dict[str, Any]:
    """A 4D series averaged; one clip level, the exterior clip, two peels, NN3 dilations and
    erosions, -SI; and the 2D method on a plane."""
    out, plane_out = ctx.out("mask.nii"), ctx.out("plane.nii")
    cli("afni", "3dAutomask", "-q", "-nograd", "-eclip", "-clfrac", "0.3", "-peels", "2", "-NN3", "-dilate", "2", "-erode", "1", "-SI", "20", "-prefix", out, ctx.file("bold.nii"))  # fmt: skip
    cli("afni", "3dAutomask", "-q", "-apply_prefix", plane_out, ctx.file("plane.nii"))
    return {"mask": Nifti(out), "plane": Nifti(plane_out)}


@case("cli.afni.3dAutomask.reproduce", covers=("cli:afni 3dAutomask",))
def _(ctx: Context) -> dict[str, Any]:
    """-peels 0 and a negative scl_slope in a series: no peeling and the factor applied by
    default; one peel and the factor dropped reproduced (AFNI-43, AFNI-01)."""
    fixed, afni = ctx.out("fix.nii"), ctx.out("reproduce.nii")
    args = ("afni", "3dAutomask", "-q", "-peels", "0", "-nbhrs", "12")
    cli(*args, "-apply_prefix", fixed, ctx.file("series_negative.nii"))
    cli(*args, "-apply_prefix", afni, ctx.file("series_negative.nii"), upstream_defects=REPRODUCE)
    return {"fix": Nifti(fixed), "reproduce": Nifti(afni)}


@case("py.afni.automask", covers=("lx.afni.automask",))
def _(ctx: Context) -> dict[str, Any]:
    """The clean-room original on an image in memory: the mask, the masked input, the depth."""
    r = lx.afni.automask(
        anat2(), exterior_clip=True, erode=1, nn=1, apply=True, depth=True, implementation=ORIGINAL
    )
    return {
        **image_outputs("mask", r.mask, header=True),
        "masked": r.masked.data,
        "depth": r.depth.data,
    }


@case("cli.afni.3dUnifize", covers=("cli:afni 3dUnifize",))
def _(ctx: Context) -> dict[str, Any]:
    """The defaults on the oblique float32 volume (the ball's local intensity, the squash, the
    final mask), with -ssave and -amsave."""
    out, scale, am = ctx.out("uni.nii"), ctx.out("scale.nii"), ctx.out("am.nii")
    cli("afni", "3dUnifize", "-quiet", "-ssave", scale, "-amsave", am, "-prefix", out, ctx.file("anat.nii"))  # fmt: skip
    return {"uni": Nifti(out), "scale": Nifti(scale), "am": Nifti(am)}


@case("cli.afni.3dUnifize.options", covers=("cli:afni 3dUnifize",))
def _(ctx: Context) -> dict[str, Any]:
    """fMRIPrep's call (-clfrac 0.2 -rbt 18.3 65 90 -T2), -T2 -T2 with -GM (no inversion back,
    the edges clipped), and -EPI on a series."""
    out = {name: ctx.out(f"{name}.nii") for name in ("fmriprep", "t2t2_gm", "epi")}
    cli("afni", "3dUnifize", "-quiet", "-clfrac", "0.2", "-rbt", "18.3", "65.0", "90.0", "-T2", "-prefix", out["fmriprep"], "-input", ctx.file("anat2.nii"))  # fmt: skip
    cli("afni", "3dUnifize", "-quiet", "-T2", "-T2", "-GM", "-rbt", "6", "70", "80", "-prefix", out["t2t2_gm"], ctx.file("anat2.nii"))  # fmt: skip
    cli("afni", "3dUnifize", "-quiet", "-EPI", "-prefix", out["epi"], ctx.file("bold.nii"))
    return {name: Nifti(path) for name, path in out.items()}


@case("cli.afni.3dUnifize.reproduce", covers=("cli:afni 3dUnifize",))
def _(ctx: Context) -> dict[str, Any]:
    """-T2up 100: the percentile one past the sorted values, the largest value by default and
    AFNI's 0 reproduced (AFNI-45)."""
    fixed, afni = ctx.out("fix.nii"), ctx.out("reproduce.nii")
    args = ("afni", "3dUnifize", "-quiet", "-T2", "-T2up", "100", "-Urad", "6")
    cli(*args, "-prefix", fixed, ctx.file("anat2.nii"))
    cli(*args, "-prefix", afni, ctx.file("anat2.nii"), upstream_defects=REPRODUCE)
    return {"fix": Nifti(fixed), "reproduce": Nifti(afni)}


@case("cli.afni.3dUnifize.guard", covers=("cli:afni 3dUnifize",))
def _(ctx: Context) -> dict[str, Any]:
    """AFNI-75's guard (``specs/3dUnifize.md`` §9.1): ``-EPI`` on a series whose header gives its
    voxels in micrometres (a radius of 6100 voxels) refused by default before any work, the limit
    given (``LARMORX_MEMORY_LIMIT=4G``, so the case depends on no machine): exit 1, AFNI-75
    named, nothing written."""
    img = bold()
    data = np.asarray(img.data)
    hdr = img.header.replace(xyzt_units=3 | 8)  # micrometres, seconds
    path = ctx.out("um.nii")
    lx.save(lx.Image(data, img.affine, hdr), path)
    out = ctx.out("uni.nii")
    env = {"LARMORX_MEMORY_LIMIT": "4G", "OMP_NUM_THREADS": "2"}
    code, ids = cli_status("afni", "3dUnifize", "-quiet", "-EPI", "-prefix", out, path, env=env)
    return {
        "status": np.array([code]),
        "named": " ".join(i for i in ids if i == "AFNI-75"),
        "files": files_under(str(ctx.dir)),
    }


@case("cli.afni.3dUnifize.glibc05", covers=("cli:afni 3dUnifize",))
def _(ctx: Context) -> dict[str, Any]:
    """GLIBC-05 (``specs/cbrtf.md``): ``-EPI``'s radius from the correctly rounded cube root by
    default and from glibc 2.35's with ``reproduce`` (the clean-room ``cbrtf_glibc``). Voxels of
    2 x 2 x 2.9924254 mm (11.969702 mm³): radius 7.9999995 and 8 voxels, a different ball;
    voxels of 1 x 1 x 1.0421294 mm: radius 18.05 and 18.050001, the same ball, printed 18.0 and
    18.1. GLIBC-05 named in both modes of both."""
    shape = (24, 24, 16)
    x, y, z = np.meshgrid(*(np.arange(n, dtype=np.float64) for n in shape), indexing="ij")
    r2 = ((x - 11.5) / 9) ** 2 + ((y - 11.5) / 10) ** 2 + ((z - 7.5) / 6) ** 2
    head = 800.0 * np.clip(1.2 - r2, 0.0, 1.0) + 300.0 * (r2 < 0.5)
    vols = [head * (1.0 + t / 100) + ints(31 + t, shape, 0, 16) for t in range(4)]
    data = np.asfortranarray(np.stack(vols, axis=-1).astype(np.float32))
    out: dict[str, Any] = {}
    for name, bits in (("ball", 0x403F83E6), ("printed", 0x3F85647F)):
        z = float(np.array([bits], dtype=np.uint32).view(np.float32)[0])
        sizes = (2.0, 2.0, z) if name == "ball" else (1.0, 1.0, z)
        aff = np.diag([*sizes, 1.0])
        hdr = header_for(data, aff, pixdim=(1.0, *sizes, 2.0, 1.0, 1.0, 1.0), xyzt_units=10)
        path = ctx.out(f"{name}-input.nii")
        lx.save(lx.Image(data, aff, hdr), path)
        for mode in ("fix", REPRODUCE):
            o = ctx.out(f"{name}-{mode}.nii")
            code, ids = cli_status("afni", "3dUnifize", "-quiet", "-EPI", "-prefix", o, path, upstream_defects=mode)  # fmt: skip
            out[f"{name}.{mode}.status"] = np.array([code])
            out[f"{name}.{mode}.named"] = " ".join(i for i in ids if i == "GLIBC-05")
            out[f"{name}.{mode}"] = Nifti(o)
    return out


@case("py.afni.unifize", covers=("lx.afni.unifize",))
def _(ctx: Context) -> dict[str, Any]:
    """The clean-room original on an image in memory, with the scale factors and the
    automasked input."""
    r = lx.afni.unifize(
        anat(), t2=True, radius=8.0, save_scale=True, save_automask=True, implementation=ORIGINAL
    )
    return {
        **image_outputs("uni", r.image, header=True),
        "scale": r.scale.data,
        "automasked": r.automasked.data,
    }


@case("py.afni.fmriprep_unifize_options", covers=("lx.afni.fmriprep_unifize_options",))
def _(ctx: Context) -> dict[str, Any]:
    o = lx.afni.fmriprep_unifize_options()
    return {"options": np.array([o["clfrac"], o["radius"], *o["percentiles"], float(o["t2"])])}


@case("py.afni.fmriprep_volreg_options", covers=("lx.afni.fmriprep_volreg_options",))
def _(ctx: Context) -> dict[str, Any]:
    o = lx.afni.fmriprep_volreg_options()
    return {
        "options": np.array([float(o["twopass"]), float(o["zpad"])]),
        "method": o["interpolation"],
    }


def _volreg_numbers(path: str) -> np.ndarray:
    """A 3dvolreg text output's numbers, its comment lines (``-maxdisp1D``'s first holds the
    command line, with the run's paths) set aside."""
    rows = [
        [float(x) for x in line.split()]
        for line in Path(path).read_text(encoding="utf-8").splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    ]
    return np.array(rows, dtype=np.float64)


#: 3dvolreg's text outputs of a case: option -> file name.
VOLREG_TEXT = {"-1Dfile": "p.1D", "-dfile": "d.1D", "-1Dmatrix_save": "m.aff12.1D"}


def _volreg(ctx: Context, src: str, *opts: str, upstream_defects: str = "fix") -> dict[str, Any]:
    """3dvolreg's clean-room original (the ``larmorx`` command line runs the original) with
    every text output and ``-maxdisp1D``: the registered dataset, the text files as bytes, the
    maximum displacements as numbers; standard output (``-rotcom``)."""
    out = ctx.out("out.nii")
    texts = {opt: ctx.out(name) for opt, name in VOLREG_TEXT.items()}
    md = ctx.out("md.1D")
    words = [w for opt, path in texts.items() for w in (opt, path)]
    stdout = cli("afni", "3dvolreg", *opts, "-prefix", out, *words, "-maxdisp1D", md, src, upstream_defects=upstream_defects)  # fmt: skip
    got: dict[str, Any] = {"out": Nifti(out), "stdout": stdout}
    for opt, path in texts.items():
        got[VOLREG_TEXT[opt]] = File(path)
    got["md"] = _volreg_numbers(md)
    got["md_delt"] = _volreg_numbers(ctx.out("md_delt.1D"))
    return got


@case("cli.afni.3dvolreg", covers=("cli:afni 3dvolreg",))
def _(ctx: Context) -> dict[str, Any]:
    """The default heptic method on the oblique float32 series (fractional shifts): the
    registered volumes, the parameters, ``-dfile``'s rms, the matrices, the maximum
    displacements."""
    return _volreg(ctx, ctx.file("bold.nii"))


@case("cli.afni.3dvolreg.fmriprep", covers=("cli:afni 3dvolreg",))
def _(ctx: Context) -> dict[str, Any]:
    """fMRIPrep's call (``-Fourier -twopass -zpad 4``): the first pass on blurred volumes, the
    coarse rotation and shift searches, the Fourier resampling (row pairs, padded lengths)."""
    return _volreg(ctx, ctx.file("bold.nii"), "-Fourier", "-twopass", "-zpad", "4")


@case("cli.afni.3dvolreg.options", covers=("cli:afni 3dvolreg",))
def _(ctx: Context) -> dict[str, Any]:
    """An int16 series (rounded and clamped output), cubic without clipping or padding, a
    weight from the input (``-wtinp``), ``-savedisp``'s three datasets and ``-rotcom``'s
    commands."""
    img = bold()
    data = np.asfortranarray(np.round(np.asarray(img.data) * 3).astype(np.int16))
    src = ctx.out("bold_i16.nii")
    lx.save(lx.Image(data, img.affine, header_for(data, img.affine, pixdim=(1.0, 3.0, 3.0, 3.25, 2.0, 1.0, 1.0, 1.0), xyzt_units=10)), src)  # fmt: skip
    sd = ctx.out("sd.nii")
    got = _volreg(ctx, src, "-cubic", "-noclip", "-zpad", "0", "-wtinp", "-savedisp", sd, "-rotcom")  # fmt: skip
    for axis in ("DX", "DY", "DZ"):
        got[f"sd_{axis}"] = Nifti(ctx.out(f"sd_{axis}.nii"))
    return got


@case("cli.afni.3dvolreg.reproduce", covers=("cli:afni 3dvolreg",))
def _(ctx: Context) -> dict[str, Any]:
    """AFNI's defects reproduced: a uint8 series stretched by each volume's range (AFNI-87),
    the maximum displacements with the axes' signs (AFNI-99), glibc's sine and cosine
    (GLIBC-07), with -twopass (its coarse searches) and ``-final linear``."""
    img = bold()
    data = np.asfortranarray(np.clip(np.round(np.asarray(img.data) / 4), 0, 255).astype(np.uint8))
    src = ctx.out("bold_u8.nii")
    lx.save(lx.Image(data, img.affine, header_for(data, img.affine, pixdim=(1.0, 3.0, 3.0, 3.25, 2.0, 1.0, 1.0, 1.0), xyzt_units=10)), src)  # fmt: skip
    return _volreg(ctx, src, "-twopass", "-final", "linear", upstream_defects=REPRODUCE)


@case("cli.afni.3dvolreg.SAVEDISP", covers=("cli:afni 3dvolreg",))
def _(ctx: Context) -> dict[str, Any]:
    """``-SAVEDISP`` without an output dataset (``-prefix NULL``): the three displacements
    normalised and their sixteen products."""
    sd = ctx.out("sd.nii")
    cli("afni", "3dvolreg", "-quintic", "-prefix", "NULL", "-SAVEDISP", sd, ctx.file("bold.nii"))
    names = ("DX", "DY", "DZ", "DXX", "DYY", "DZZ", "DXY", "DXZ", "DYZ", "DXXX", "DYYY", "DZZZ",
             "DXXY", "DXXZ", "DXYY", "DXZZ", "DYYZ", "DYZZ", "DXYZ")  # fmt: skip
    return {f"sd_{n}": Nifti(ctx.out(f"sd_{n}.nii")) for n in names}


@case("py.afni.volreg", covers=("lx.afni.volreg",))
def _(ctx: Context) -> dict[str, Any]:
    """The clean-room original on an image in memory, the base an external volume: the
    registered series, the reported parameters, the matrices, the rms, the maximum
    displacements and the per-voxel displacements."""
    img = bold()
    base = lx.Image(np.asfortranarray(np.asarray(img.data)[..., 2]), img.affine)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # AFNI-99's notice (corrected)
        r = lx.afni.volreg(img, base=base, interpolation="quintic", save_displacements=True, implementation=ORIGINAL)  # fmt: skip
    out = {
        **image_outputs("registered", r.registered, header=True),
        "parameters": r.parameters,
        "matrices": r.matrices,
        "rms": r.rms,
        "max_displacement": r.max_displacement,
        "max_delta_displacement": r.max_delta_displacement,
    }
    for axis, d in zip("XYZ", r.displacements, strict=True):
        out[f"d{axis}"] = d.data
    return out


@case("py.afni.fmriprep_slice_timing", covers=("lx.afni.fmriprep_slice_timing",))
def _(ctx: Context) -> dict[str, Any]:
    times, t0 = lx.afni.fmriprep_slice_timing([0.0, 0.5125, 1.025, 0.25625, 0.76875], "k-")
    return {"times": np.array([*times, t0])}


# --- MRI ----------------------------------------------------------------------------------------


@case("cli.mri.hmc", covers=("cli:mri hmc",))
def _(ctx: Context) -> dict[str, Any]:
    out = ctx.out("out")
    previous = os.environ.get("FSLOUTPUTTYPE")
    os.environ["FSLOUTPUTTYPE"] = "NIFTI_GZ"
    try:
        cli(
            "mri",
            "hmc",
            "-in",
            ctx.file("bold.nii"),
            "-out",
            out,
            "-refvol",
            "1",
            "-mats",
            "-plots",
            "-stats",
        )
    finally:
        if previous is None:
            del os.environ["FSLOUTPUTTYPE"]
        else:
            os.environ["FSLOUTPUTTYPE"] = previous
    result: dict[str, Any] = {"out": Nifti(f"{out}.nii.gz"), "par": File(f"{out}.par")}
    for stat in ("meanvol", "sigma", "variance"):
        result[stat] = Nifti(f"{out}_{stat}.nii.gz")
    for t in range(SHAPE4[3]):
        result[f"MAT_{t:04d}"] = File(os.path.join(f"{out}.mat", f"MAT_{t:04d}"))
    return result


def _regular_sphere(level: int) -> tuple[np.ndarray, np.ndarray]:
    """An icosahedron whose triangles are split in four ``level`` times, on the unit sphere:
    square roots and plain arithmetic in Python floats."""
    g = (1.0 + math.sqrt(5.0)) / 2.0
    a = [(-1, g, 0), (1, g, 0), (-1, -g, 0), (1, -g, 0)]
    raw = [*a, *((z, x, y) for x, y, z in a), *((y, z, x) for x, y, z in a)]

    def unit(p: Sequence[float]) -> tuple[float, float, float]:
        n = math.sqrt(p[0] * p[0] + p[1] * p[1] + p[2] * p[2])
        return (p[0] / n, p[1] / n, p[2] / n)

    points = [unit(p) for p in raw]

    def apart(i: int, j: int) -> float:
        return sum((points[i][k] - points[j][k]) ** 2 for k in range(3))

    def volume(i: int, j: int, k: int) -> float:
        (x, y, z), (u, v, w), (p, q, r) = points[i], points[j], points[k]
        return x * (v * r - w * q) + y * (w * p - u * r) + z * (u * q - v * p)

    faces = [
        (i, j, k) if volume(i, j, k) > 0 else (i, k, j)
        for i in range(12)
        for j in range(i + 1, 12)
        for k in range(j + 1, 12)
        if max(apart(i, j), apart(j, k), apart(k, i)) < 1.2
    ]
    for _ in range(level):
        middle: dict[tuple[int, int], int] = {}

        def between(i: int, j: int, middle: dict = middle) -> int:
            key = (min(i, j), max(i, j))
            if key not in middle:
                middle[key] = len(points)
                points.append(unit([points[i][k] + points[j][k] for k in range(3)]))
            return middle[key]

        split = []
        for i, j, k in faces:
            u, v, w = between(i, j), between(j, k), between(k, i)
            split += [(i, u, w), (j, v, u), (k, w, v), (u, v, w)]
        faces = split
    return np.array(points), np.array(faces, dtype=np.int64)


@case(
    "surface.register",
    covers=(
        "cli:surface register",
        "lx.surface.register",
        "lx.surface.lesion_weight",
        "lx.surface.read_surface",
        "lx.surface.read_map",
        "lx.surface.Surface.save_sphere",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """A person whose maps are the standard's bent and turned, one vertex of the sphere pushed over
    its neighbours: two maps with a weight (Python, moderate), then one map from files (command
    line, gentle) beside a lesion's mask with a margin, on meshes of at most 642 points."""
    points, faces = _regular_sphere(3)

    def first(p: np.ndarray) -> np.ndarray:
        x, y, z = p.T
        return x * y + 2.0 * z * z * x - y + 0.5 * z * y * y + z * z * z

    def second(p: np.ndarray) -> np.ndarray:
        x, y, z = p.T
        return 4.0 * x * x * x - 3.0 * x + y * z

    x, y, z = points.T
    bent = np.stack([x + 0.09 * y * z + 0.1 * y, y - 0.08 * x * x - 0.1 * x, z + 0.07 * x * y], 1)
    bent = bent / np.sqrt(bent[:, :1] ** 2 + bent[:, 1:2] ** 2 + bent[:, 2:] ** 2)
    sphere = points * 100.0
    beside = faces[(faces == 300).any(axis=1)][0]
    other = int(beside[beside != 300][0])
    sphere[300] = 1.5 * sphere[other] - 0.5 * sphere[300]
    person = lx.surface.Surface(sphere, faces, "CortexLeft")
    weight = np.where(points[:, 2] > 0.9, 0.0, 1.0)
    done = lx.surface.register(
        person,
        [-3.0 * first(bent) + 1.0, second(bent)],
        (points, faces),
        [-first(points), second(points)],
        weight=weight,
        importance=(1.0, 0.5),
        finest=3,
        n_threads=2,
    )
    out = {
        "sphere": done.sphere.points,
        "numbers": np.array(
            [
                done.agreement_rotated,
                *done.agreement,
                done.ambiguity,
                done.area_95,
                done.shape_mean,
            ]
        ),
        "turned": np.array([done.turned_over_found, done.laid_out_anew, done.turned_over_left]),
    }
    moved, target = ctx.out("person.surf.gii"), ctx.out("moved.surf.gii")
    person.save_sphere(moved)
    back = lx.surface.read_surface(moved)
    # (a map read from the positions of a file: every array of GIFTI is read alike)
    out["read"] = back.points
    out["map"] = lx.surface.read_map(moved)
    write = np.asarray(first(bent), dtype=np.float32)
    for name, values in (("m", write), ("r", np.asarray(first(points), dtype=np.float32))):
        text = (
            '<?xml version="1.0" encoding="UTF-8"?>\n<GIFTI Version="1.0" NumberOfDataArrays="1">\n'
            '<DataArray Intent="NIFTI_INTENT_SHAPE" DataType="NIFTI_TYPE_FLOAT32" '
            'ArrayIndexingOrder="RowMajorOrder" Dimensionality="1" '
            f'Dim0="{len(values)}" Encoding="ASCII" Endian="LittleEndian" ExternalFileName="" '
            'ExternalFileOffset="">\n<Data>'
            + " ".join(repr(float(v)) for v in values)
            + "</Data>\n</DataArray>\n</GIFTI>\n"
        )
        Path(ctx.out(f"{name}.shape.gii")).write_text(text, encoding="utf-8", newline="\n")
    # the lesion: a corner of an oblique image; the cortex between two balls
    grid = np.indices((20, 20, 20)).reshape(3, -1)
    mask = (grid.sum(0) > 42).reshape(20, 20, 20).astype(np.uint8)
    turned = np.array([[0.6, -0.8, 0, 0], [0.8, 0.6, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1.0]])
    affine = turned @ np.array([[8.0, 0, 0, -76], [0, 8, 0, -76], [0, 0, 8, -76], [0, 0, 0, 1]])
    lesion = ctx.out("lesion.nii")
    lx.save(lx.Image(mask, affine), lesion)
    pair = []
    for name, r in (("white", 60.0), ("pial", 64.0)):
        lx.surface.Surface(points * r, faces).save_sphere(ctx.out(f"{name}.surf.gii"))
        pair.append(ctx.out(f"{name}.surf.gii"))
    out["known"] = lx.surface.lesion_weight(lesion, *pair, margin=9.0)
    printed = cli(
        "--n-threads",
        "2",
        "surface",
        "register",
        "--lesion",
        lesion,
        "--white",
        pair[0],
        "--pial",
        pair[1],
        "--lesion-margin=9",
        "--sphere",
        moved,
        "--map",
        ctx.out("m.shape.gii"),
        "--reference-sphere",
        moved,
        "--reference-map",
        ctx.out("r.shape.gii"),
        "--out",
        target,
        "--distortion",
        "gentle",
        "--finest",
        "3",
    )
    out["printed"] = printed.encode()
    out["moved"] = File(target)
    return out


@case("cli.mri.hmc.reproduce", covers=("cli:mri hmc",))
def _(ctx: Context) -> dict[str, Any]:
    """``cli.mri.hmc`` with mcflirt's defects reproduced (FSL-01, FSL-08)."""
    out = ctx.out("out")
    previous = os.environ.get("FSLOUTPUTTYPE")
    os.environ["FSLOUTPUTTYPE"] = "NIFTI_GZ"
    try:
        cli("mri", "hmc", "-in", ctx.file("bold.nii"), "-out", out, "-refvol", "1", "-mats", "-stats", upstream_defects=REPRODUCE)  # fmt: skip
    finally:
        if previous is None:
            del os.environ["FSLOUTPUTTYPE"]
        else:
            os.environ["FSLOUTPUTTYPE"] = previous
    result: dict[str, Any] = {"out": Nifti(f"{out}.nii.gz"), "meanvol": Nifti(f"{out}_meanvol.nii.gz")}  # fmt: skip
    for t in range(SHAPE4[3]):
        result[f"MAT_{t:04d}"] = File(os.path.join(f"{out}.mat", f"MAT_{t:04d}"))
    return result


@case("cli.mri.hmc.compressed", covers=("cli:mri hmc",))
def _(ctx: Context) -> dict[str, Any]:
    """FSL 6.0.7.23's output types and reading (2026-10-29): a zstd pair written with
    ``-nn_final`` (FSL-59 by default: nearest neighbour), then read back by its name without an
    extension (completed, read by content) and written as bzip2 with ``-sinc_final`` reproduced
    (FSL-59: trilinear). The compressed bytes are hashed: ruzstd's and libbz2-rs-sys' encoders
    are deterministic."""
    a, b = ctx.out("a"), ctx.out("b")
    previous = os.environ.get("FSLOUTPUTTYPE")
    try:
        os.environ["FSLOUTPUTTYPE"] = "NIFTI_PAIR_ZST"
        cli("mri", "hmc", "-in", ctx.file("bold.nii"), "-out", a, "-refvol", "1", "-stages", "1", "-nn_final")  # fmt: skip
        os.environ["FSLOUTPUTTYPE"] = "NIFTI_BZ2"
        cli("mri", "hmc", "-in", a, "-out", b, "-refvol", "1", "-stages", "1", "-sinc_final", upstream_defects=REPRODUCE)  # fmt: skip
    finally:
        if previous is None:
            del os.environ["FSLOUTPUTTYPE"]
        else:
            os.environ["FSLOUTPUTTYPE"] = previous
    return {
        "a.hdr.zst": File(f"{a}.hdr.zst"),
        "a.img.zst": File(f"{a}.img.zst"),
        "b.nii.bz2": File(f"{b}.nii.bz2"),
    }


@case("cli.mri.hmc.unwritable", covers=("cli:mri hmc",))
def _(ctx: Context) -> dict[str, Any]:
    """Outputs mcflirt cannot write (``specs/mcflirt.md`` §10.6): ``-mats`` in a directory that
    does not exist (FSL-20) and a directory named like the ``.par`` file (FSL-65). By default
    refused (exit 1, nothing written); reproduced, mcflirt's exit 0 (FSL-65: the first matrix and
    the ``.rms`` files only)."""
    env = {"FSLOUTPUTTYPE": "NIFTI_GZ"}
    bold_nii = ctx.file("bold.nii")
    missing = os.path.join(ctx.out("missing"), "o")
    os.makedirs(ctx.out("par/o.par"))
    par = os.path.join(ctx.out("par"), "o")
    status, named = [], []
    for args in (
        ("-out", missing, "-mats", "-stages", "1"),
        ("-out", par, "-mats", "-plots", "-rmsrel", "-refvol", "1", "-stages", "1"),
    ):
        for mode in ("fix", REPRODUCE):
            code, ids = cli_status("mri", "hmc", "-in", bold_nii, *args, upstream_defects=mode, env=env)  # fmt: skip
            status.append(code)
            named.append(" ".join(i for i in ids if i in ("FSL-20", "FSL-65")))
            if mode == "fix":
                # Nothing written by the default.
                assert files_under(ctx.out("par")) == "", files_under(ctx.out("par"))
    return {
        "status": np.array(status),
        "named": "\n".join(named),
        "files": files_under(str(ctx.dir)),
        "MAT_0000": File(os.path.join(f"{par}.mat", "MAT_0000")),
        "rel": File(f"{par}_rel.rms"),
    }


@case("cli.mri.hmc.bins", covers=("cli:mri hmc",))
def _(ctx: Context) -> dict[str, Any]:
    """Bins no histogram can have (``specs/mcflirt.md`` §12.1): ``mutualinfo`` with ``-bins 4``
    (FSL-21) and ``-bins -16`` (FSL-66) refused by default (exit 1, nothing written); reproduced,
    ``-bins -16`` stops where mcflirt aborts (exit 1) and ``mutualinfo`` with ``-bins 7`` runs
    with no bins in its stage (its matrices hashed: the zero-bin histograms of appendix B)."""
    env = {"FSLOUTPUTTYPE": "NIFTI_GZ"}
    bold_nii = ctx.file("bold.nii")
    out = ctx.out("o")
    status, named = [], []
    for args, mode in (
        (("-cost", "mutualinfo", "-bins", "4", "-mats"), "fix"),
        (("-bins", "-16", "-mats"), "fix"),
        (("-bins", "-16", "-mats"), REPRODUCE),
    ):
        code, ids = cli_status("mri", "hmc", "-in", bold_nii, "-out", out, *args, upstream_defects=mode, env=env)  # fmt: skip
        status.append(code)
        named.append(" ".join(i for i in ids if i in ("FSL-21", "FSL-66")))
    nothing = files_under(str(ctx.dir))
    code, ids = cli_status("mri", "hmc", "-in", bold_nii, "-out", out, "-cost", "mutualinfo", "-bins", "7", "-stages", "1", "-refvol", "1", "-mats", upstream_defects=REPRODUCE, env=env)  # fmt: skip
    status.append(code)
    named.append(" ".join(i for i in ids if i == "FSL-21"))
    result: dict[str, Any] = {"status": np.array(status), "named": "\n".join(named), "before": nothing}  # fmt: skip
    for t in range(SHAPE4[3]):
        result[f"MAT_{t:04d}"] = File(os.path.join(f"{out}.mat", f"MAT_{t:04d}"))
    return result


@case("cli.mri.hmc.cog", covers=("cli:mri hmc",))
def _(ctx: Context) -> dict[str, Any]:
    """A series whose second volume is 0 everywhere (``specs/mcflirt.md`` §6.1): its centre of
    mass has a total below 1e-5, so each registration of it to the middle volume prints
    mcflirt's ``WARNING::in calculating COG, total = 0.0`` on standard error (counted); the
    matrices and ``.par`` lines of the others as usual."""
    v = np.array(bold().data, dtype=np.float32)
    v[..., 1] = 0
    series = ctx.dir / "zero-volume.nii"
    lx.save(bold().with_data(np.asfortranarray(v)), series)
    out = ctx.out("o")
    saved = dict(os.environ)
    os.environ["FSLOUTPUTTYPE"] = "NIFTI_GZ"
    os.environ["LARMORX_UPSTREAM_DEFECTS"] = "fix"
    try:
        code, _, err = _core.cli_main(["larmorx", "mri", "hmc", "-in", os.fspath(series), "-out", out, "-mats", "-plots"], [], "clean-room")  # fmt: skip
    finally:
        os.environ.clear()
        os.environ.update(saved)
    result: dict[str, Any] = {
        "status": code,
        "cog_warnings": err.count("WARNING::in calculating COG, total = 0.0"),
        "out": Nifti(f"{out}.nii.gz"),
        "par": File(f"{out}.par"),
    }
    for t in range(SHAPE4[3]):
        result[f"MAT_{t:04d}"] = File(os.path.join(f"{out}.mat", f"MAT_{t:04d}"))
    return result


@case("cli.fsl.mcflirt", covers=("cli:fsl mcflirt",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl mcflirt``: mcflirt's command line, run by the clean-room original of
    ``larmorx mri hmc`` (the replica, ``larmorx-nc``, has its golden cases in ``crates-nc``)."""
    out = ctx.out("out")
    previous = os.environ.get("FSLOUTPUTTYPE")
    os.environ["FSLOUTPUTTYPE"] = "NIFTI_GZ"
    try:
        cli("fsl", "mcflirt", "-in", ctx.file("bold.nii"), "-out", out, "-refvol", "0", "-mats", "-plots", "-rmsabs")  # fmt: skip
    finally:
        if previous is None:
            del os.environ["FSLOUTPUTTYPE"]
        else:
            os.environ["FSLOUTPUTTYPE"] = previous
    result: dict[str, Any] = {"out": Nifti(f"{out}.nii.gz"), "par": File(f"{out}.par"), "abs": File(f"{out}_abs.rms")}  # fmt: skip
    for t in range(SHAPE4[3]):
        result[f"MAT_{t:04d}"] = File(os.path.join(f"{out}.mat", f"MAT_{t:04d}"))
    return result


def _hmc_outputs(name: str, r: lx.mri.HmcResult) -> dict[str, Any]:
    out = {
        f"{name}.matrices": r.matrices,
        f"{name}.affines": r.affines,
        f"{name}.itk": r.itk,
        f"{name}.params": r.params,
        f"{name}.rms": np.concatenate([r.rms_abs, r.rms_rel, r.fd]),
    }
    if r.image is not None:
        out[f"{name}.image"] = r.image.data
    if r.mean is not None:
        out[f"{name}.mean"] = r.mean.data
    return out


@case("cli.fsl.mcflirt.reproduce")
def _(ctx: Context) -> dict[str, Any]:
    """mcflirt's mutual-information cost with ``reproduce``: the histogram costs' ``logf`` is
    glibc 2.35's (``specs/mcflirt.md`` appendix B, GLIBC-07), whose last bits move the
    matrices; named by neither mode (an iterative fit)."""
    out = ctx.out("out")
    previous = os.environ.get("FSLOUTPUTTYPE")
    os.environ["FSLOUTPUTTYPE"] = "NIFTI_GZ"
    try:
        cli("fsl", "mcflirt", "-in", ctx.file("bold.nii"), "-out", out, "-refvol", "0", "-mats", "-cost", "mutualinfo", upstream_defects=REPRODUCE)  # fmt: skip
    finally:
        if previous is None:
            del os.environ["FSLOUTPUTTYPE"]
        else:
            os.environ["FSLOUTPUTTYPE"] = previous
    result: dict[str, Any] = {"out": Nifti(f"{out}.nii.gz")}
    for t in range(SHAPE4[3]):
        result[f"MAT_{t:04d}"] = File(os.path.join(f"{out}.mat", f"MAT_{t:04d}"))
    return result


@case(
    "py.mri.hmc",
    covers=(
        "lx.mri.hmc",
        "lx.mri.HmcResult.save_mats",
        "lx.mri.HmcResult.save_par",
        "lx.mri.HmcResult.save_itk",
        "lx.mri.read_mats",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """The default (normcorr, trilinear, resampled) and the result's files."""
    r = lx.mri.hmc(bold(), implementation=ORIGINAL)
    r.save_mats(ctx.dir / "mats")
    r.save_par(ctx.dir / "out.par")
    r.save_itk(ctx.dir / "out.txt")
    return {
        **_hmc_outputs("default", r),
        "header": r.image.header.to_bytes(),
        "par": File(ctx.out("out.par")),
        "itk": File(ctx.out("out.txt")),
        "MAT_0003": File(ctx.out("mats/MAT_0003")),
        "read_mats": lx.mri.read_mats(ctx.dir / "mats"),
    }


@case("py.mri.hmc.costs", covers=("lx.mri.hmc",))
def _(ctx: Context) -> dict[str, Any]:
    """The other cost functions (estimation only)."""
    out: dict[str, Any] = {}
    for cost in lx.mri.COSTS:
        if cost != "normcorr":
            out[cost] = lx.mri.hmc(bold(), cost=cost, resample=False, implementation=ORIGINAL).matrices  # fmt: skip
    return out


@case("py.mri.hmc.options", covers=("lx.mri.hmc",))
def _(ctx: Context) -> dict[str, Any]:
    """Mean volume with sinc interpolation; a separate reference file with splines and 12
    degrees of freedom; the in-plane mode with nearest neighbour and an initial matrix."""
    init = np.eye(4)
    init[:3, 3] = (0.5, -0.25, 0.0)
    reference = lx.Image(np.asfortranarray(bold().data[..., 2]), bold().affine)
    return {
        **_hmc_outputs("mean_sinc", lx.mri.hmc(bold(), mean=True, final="sinc", stages=4, implementation=ORIGINAL)),
        **_hmc_outputs("reference_spline", lx.mri.hmc(ctx.file("bold.nii"), reference=reference, final="spline", dof=12, smooth=0.0, implementation=ORIGINAL)),
        **_hmc_outputs("in_plane", lx.mri.hmc(bold(), in_plane="always", final="nearest", init=init, fudge=True, bins=64, rotation=2.0, implementation=ORIGINAL)),
    }  # fmt: skip


@case("py.mri.hmc.reproduce", covers=("lx.mri.hmc",))
def _(ctx: Context) -> dict[str, Any]:
    """``py.mri.hmc.options``' separate reference and in-plane mode with mcflirt's defects
    reproduced (FSL-01, FSL-03), and the corrected correlation count (FSL-02, opt-in)."""
    reference = lx.Image(np.asfortranarray(bold().data[..., 2]), bold().affine)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        rep = {"upstream_defects": REPRODUCE, "resample": False, "implementation": ORIGINAL}
        return {
            "reference": lx.mri.hmc(ctx.file("bold.nii"), reference=reference, dof=12, smooth=0.0, **rep).matrices,
            "in_plane": lx.mri.hmc(bold(), in_plane="always", fudge=True, bins=64, rotation=2.0, **rep).matrices,
            "weights": lx.mri.hmc(bold(), reference=reference, normcorr_count="weights", resample=False, implementation=ORIGINAL).matrices,
        }  # fmt: skip


# --- transforms ---------------------------------------------------------------------------------


@case(
    "py.transforms.files",
    covers=(
        "lx.transforms.write",
        "lx.transforms.read",
        "lx.transforms.load_itk_linear",
        "lx.transforms.load_itk_composite",
        "lx.transforms.load_transforms",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """ITK transform files written and read (text, MATLAB, HDF5), and loaded as fMRIPrep
    loads them (the 4×4 products and inverses: ``larmorx_transform::openblas``)."""
    txt, mat = ctx.out("x.txt"), ctx.out("x.mat")
    lx.transforms.write(txt, [AFFINE_XFM, RIGID_XFM])
    lx.transforms.write(mat, AFFINE_XFM)
    h5 = lx.transforms.read(ctx.file("composite.h5"))
    chain = lx.transforms.load_transforms(
        [ctx.file("hmc.txt"), ctx.file("coreg.txt"), ctx.file("composite.h5")], [False, True, False]
    )
    composite = lx.transforms.load_itk_composite(ctx.file("composite.h5"))
    return {
        "txt": File(txt),
        "mat": File(mat),
        "read.txt": np.concatenate([t.parameters for t in lx.transforms.read(txt)]),
        "read.mat": lx.transforms.read(mat)[0].parameters,
        "read.h5": np.concatenate([t.parameters for t in h5[1:]]),
        "load_itk_linear": lx.transforms.load_itk_linear(ctx.file("hmc.txt")).matrices,
        "load_itk_linear.mat": lx.transforms.load_itk_linear(mat).matrix,
        "composite.affine": composite[1].matrix,
        "composite.field": composite[0].deltas,
        "load_transforms": np.stack([s.matrix for s in chain.steps() if hasattr(s, "matrix")]),
    }  # fmt: skip


@case(
    "py.transforms.map",
    covers=(
        "lx.transforms.Affine.map",
        "lx.transforms.DenseField.map",
        "lx.transforms.TransformChain.map",
        "lx.transforms.TransformChain.steps",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """Points through an affine, a displacement field (on and off its grid) and a chain; a
    single point takes numpy's ``dgemv`` order instead of ``dgemm``'s."""
    aff = lx.transforms.Affine(affine((3, 3, 3), (1.0, 1.0, 1.0), (1.5, -2.0, 0.25)))
    grid = (9, 8, 7)
    deltas = ints(30, (*grid, 3), -16, 17) / 8
    field = lx.transforms.DenseField(deltas, affine(grid, (3.0, 3.0, 3.0), oblique=False))
    points = np.stack([ints(31 + d, (64,), -200, 200) / 16 for d in range(3)], axis=1)
    # Grid nodes (-12 + 3i, -10.5 + 3j, -9 + 3k): the field is looked up, not interpolated.
    nodes = np.stack([ints(34 + d, (64,), 0, n) for d, n in enumerate(grid)], axis=1)
    on_grid = nodes * 3.0 + np.array([-12.0, -10.5, -9.0])
    chain = lx.transforms.TransformChain((aff, lx.transforms.TransformChain((field,))))
    return {
        "affine": aff.map(points),
        "field": field.map(points),
        "field.on_grid": field.map(on_grid),
        "chain": chain.map(points, n_threads=2),
        "affine.one_point": aff.map(points[:1]),
        "field.one_point": field.map(points[:1]),
        "steps": np.array([len(chain.steps())], np.float64),
    }  # fmt: skip


def _write_long_composite(path: Path) -> None:
    """A composite of 11 affines: name order (1, 10, 11, 2, ...) is not numeric order."""
    rows = [ItkTransform("CompositeTransform_double_3_3", np.zeros(0), np.zeros(0))]
    for i in range(1, 12):
        params = np.array([1, 0, 0, 0, 1, 0, 0, 0, 1, i / 4, -i / 8, 0.0])
        rows.append(ItkTransform("AffineTransform_double_3_3", params, np.zeros(3)))
    lx.transforms.write(path, rows)


@case("py.transforms.composite_order", covers=("lx.transforms.load_itk_composite", "lx.transforms.load_transforms"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """A composite of 11 transforms read in numeric order (default) and in nitransforms' name
    order (PIPE-04 reproduced)."""
    path = ctx.out("long.h5")
    _write_long_composite(Path(path))
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        fixed = lx.transforms.load_itk_composite(path)
        named = lx.transforms.load_transforms([path], upstream_defects=REPRODUCE)
    return {
        "fix": np.stack([s.matrix for s in fixed]),
        "reproduce": np.stack([s.matrix for s in named.steps()]),
    }


def _h5_structure(path: str) -> tuple[str, np.ndarray]:
    """What larmorx reads back from an HDF5 file: every group and dataset (name, datatype,
    shape, and the strings), and the floating-point values in file order. ITK's ``/OSVersion``
    string, which larmorx's writer fills with larmorx's version by default, is recorded as
    ``<version>``: the same checksum at every release."""
    lines, values = [], []
    for name, kind, shape, value in _core.hdf5_datasets(path):
        text = f"{name} {kind} {list(shape)}"
        if kind == "string":
            if name.rsplit("/", 1)[-1] == "OSVersion" and value == [_core.__version__.encode()]:
                value = [b"<version>"]
            text += " " + repr(value)
        elif kind.startswith("float"):
            values.append(np.asarray(value, np.float64).ravel())
        lines.append(text)
    return "\n".join(lines), np.concatenate(values) if values else np.zeros(0)


@case("py.transforms.write_h5", covers=("lx.transforms.write", "lx.transforms.read"))
def _(ctx: Context) -> dict[str, Any]:
    """ITK's HDF5 layout written in Rust: a composite of an affine and a displacement field
    of 32³ vectors (deflate-compressed chunks: the whole file's bytes check that zlib-rs
    compresses alike on every platform), the same uncompressed, and 11 affines (a dense
    group: a fractal heap and a v2 B-tree). Each file is also fingerprinted by what is read
    back (groups, datasets, types, shapes, strings, values)."""
    n = 32**3
    field = ItkTransform(
        "DisplacementFieldTransform_double_3_3",
        ints(41, (3 * n,), -48, 49) / 16,
        np.array(
            [32, 32, 32, -31.0, -30.0, -29.0, 2.0, 2.0, 2.0, 1, 0, 0, 0, 1, 0, 0, 0, 1], float
        ),
    )
    composite = ItkTransform("CompositeTransform_double_3_3", np.zeros(0), np.zeros(0))
    options = lx.transforms.Hdf5WriteOptions(os_version="golden")
    comp, plain, dense = ctx.out("comp.h5"), ctx.out("plain.h5"), ctx.out("dense.h5")
    lx.transforms.write(comp, [composite, AFFINE_XFM, field], hdf5=options)
    lx.transforms.write(
        plain,
        [composite, AFFINE_XFM, field],
        hdf5=lx.transforms.Hdf5WriteOptions(compression=False, os_version="golden"),
    )
    rows = [composite]
    for i in range(1, 12):
        params = np.array([1, 0, 0, 0, 1, 0, 0, 0, 1, i / 4, -i / 8, 0.0])
        rows.append(ItkTransform("AffineTransform_double_3_3", params, np.zeros(3)))
    lx.transforms.write(dense, rows, hdf5=options)
    out: dict[str, Any] = {}
    for key, path in (("comp", comp), ("plain", plain), ("dense", dense)):
        structure, values = _h5_structure(path)
        out[f"{key}.file"] = File(path)
        out[f"{key}.structure"] = structure
        out[f"{key}.values"] = values
    out["read"] = np.concatenate([t.parameters for t in lx.transforms.read(comp)[1:]])
    return out


#: The HDF5 fixtures (``scripts/make_hdf5_fixtures.py``; ``docs/validation/golden.md``).
HDF5_FIXTURES = Path(__file__).with_name("hdf5")


def _h5_read_back(path: str) -> tuple[str, np.ndarray, bytes]:
    """Every group and dataset larmorx reads in an HDF5 file: names, datatypes, shapes and
    strings; the floating-point values (in float64) in file order; the integers' stored bytes
    (filters undone)."""
    lines, values, raw = [], [], []
    for name, kind, shape, value in _core.hdf5_datasets(path):
        text = f"{name} {kind} {list(shape)}"
        if kind == "string":
            text += " " + repr(value)
        elif kind.startswith("float"):
            values.append(np.asarray(value, np.float64).ravel())
        elif kind.startswith("integer"):
            raw.append(bytes(value))
        lines.append(text)
    floats = np.concatenate(values) if values else np.zeros(0)
    return "\n".join(lines), floats, b"".join(raw)


@case("hdf5.fixtures", covers=("lx.transforms.read",))
def _(ctx: Context) -> dict[str, Any]:
    """larmorx's HDF5 reader on the committed fixtures, which only the HDF5 C library writes:
    superblocks 0, 1 and 3, version-1 object headers with a continuation, symbol-table groups,
    every chunk index of file format 1.10 (single, implicit, fixed and extensible arrays,
    paged or not, version-2 B-trees), the shuffle, Fletcher-32, n-bit and scale-offset
    filters, half, x87 extended and quadruple floats, big-endian data, fixed-length strings,
    dense groups with indirect blocks, huge objects and filtered heaps, creation-order
    indexes, shared-message heaps (a list and a B-tree index), soft links and committed
    datatypes. Each file is fingerprinted by what larmorx reads back; the soft links are
    followed through ``hdf5_group_members``; the shared-message file is read as ITK reads
    transforms."""
    out: dict[str, Any] = {}
    paths = {}
    for fixture in sorted(HDF5_FIXTURES.glob("*.h5.gz")):
        name = fixture.name.removesuffix(".h5.gz")
        paths[name] = ctx.out(f"{name}.h5")
        Path(paths[name]).write_bytes(gzip.decompress(fixture.read_bytes()))
        structure, floats, integers = _h5_read_back(paths[name])
        out[f"{name}.structure"] = structure
        out[f"{name}.floats"] = floats
        out[f"{name}.integers"] = integers
    for name, group in (("sb0", "/"), ("sb3-datasets", "/"), ("sb3-groups", "/plain")):
        lines, values = [], []
        for member, datasets in _core.hdf5_group_members(paths[name], group):
            lines.append(f"{member} {sorted(datasets)}")
            for key in sorted(datasets):
                value = datasets[key]
                if not isinstance(value, list):
                    values.append(np.asarray(value, np.float64).ravel())
        out[f"{name}.members"] = "\n".join(lines)
        out[f"{name}.member_values"] = np.concatenate(values) if values else np.zeros(0)
    xfms = lx.transforms.read(paths["sohm"])
    out["sohm.transforms"] = "\n".join(t.name for t in xfms)
    out["sohm.parameters"] = np.concatenate(
        [np.asarray(t.parameters, np.float64) for t in xfms]
        + [np.asarray(t.fixed_parameters, np.float64) for t in xfms]
    )
    return out


@case("py.transforms.ensure_positive_cosines", covers=("lx.transforms.ensure_positive_cosines",))
def _(ctx: Context) -> dict[str, Any]:
    """Two axes against their world axes: the new affine's translation sums two rounded
    products (``matmul4``), and the axes come from ``io_orientation``'s SVD (vnl's)."""
    flip = anat().affine.copy()
    flip[:3, 0] = -flip[:3, 0]
    flip[:3, 2] = -flip[:3, 2]
    data, aff, codes = lx.transforms.ensure_positive_cosines(anat().data, flip)
    return {
        "data": np.ascontiguousarray(data),
        "affine": aff,
        "axcodes": "".join(str(c) for c in codes),
    }


@case("py.transforms.resample_series", covers=("lx.transforms.resample_series",))
def _(ctx: Context) -> dict[str, Any]:
    """fMRIPrep's one-shot resampler: per-volume head motion and a coregistration onto an
    oblique grid (the 4×4 products and inverses: ``larmorx_transform::openblas``), and onto a
    single voxel (numpy's single-point ``dgemv`` order at every product)."""
    shape = (14, 12, 10)
    target = (np.array(shape), affine(shape, (2.5, 3.0, 3.5), (0.5, -0.75, 1.0)))
    files = [ctx.file("hmc.txt"), ctx.file("coreg.txt")]
    img = lx.transforms.resample_series(bold(), target, files, n_threads=2)
    # float64 output keeps the last bits that float32 (fMRIPrep's) would round away, so a
    # platform difference in the numpy matrices shows here.
    exact = lx.transforms.resample_series(bold(), target, files, output_dtype="float64")
    one = ((1, 1, 1), affine((1, 1, 1), (2.5, 3.0, 3.5), (0.5, -0.75, 1.0)))
    voxel = lx.transforms.resample_series(
        bold(), one, files, jacobian=False, output_dtype="float64"
    )
    return {
        **image_outputs("out", img, header=True),
        "out.float64": exact.data,
        "one_voxel": voxel.data,
    }


@case("py.transforms.resample_series.sdc", covers=("lx.transforms.resample_series",))
def _(ctx: Context) -> dict[str, Any]:
    """Susceptibility distortion correction: a field map in Hz on the target grid, the
    Jacobian, and the source reoriented to positive cosines."""
    shape = (12, 10, 9)
    target_affine = affine(shape, (3.0, 3.0, 3.0), oblique=False)
    fieldmap = ints(40, shape, -64, 65) / 4
    src = bold()
    flipped = src.affine.copy()
    flipped[:3, 1] = -flipped[:3, 1]
    source = lx.Image(src.data, flipped, src.header)
    img = lx.transforms.resample_series(
        source,
        (np.array(shape), target_affine),
        fieldmap=fieldmap,
        pe_dir="j-",
        ro_time=0.05,
        order=1,
        mode="nearest",
        output_dtype="float64",
    )
    return image_outputs("out", img)  # fmt: skip


@case("py.transforms.resample_series.reproduce", covers=("lx.transforms.resample_series",))
def _(ctx: Context) -> dict[str, Any]:
    """``py.transforms.resample_series.sdc`` with fMRIPrep's Jacobian axis (PIPE-03
    reproduced)."""
    shape = (12, 10, 9)
    target_affine = affine(shape, (3.0, 3.0, 3.0), oblique=False)
    fieldmap = ints(40, shape, -64, 65) / 4
    src = bold()
    flipped = src.affine.copy()
    flipped[:3, 1] = -flipped[:3, 1]
    source = lx.Image(src.data, flipped, src.header)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        img = lx.transforms.resample_series(
            source,
            (np.array(shape), target_affine),
            fieldmap=fieldmap,
            pe_dir="j-",
            ro_time=0.05,
            order=1,
            mode="nearest",
            output_dtype="float64",
            upstream_defects=REPRODUCE,
        )
    return image_outputs("out", img)


# --- ndimage ------------------------------------------------------------------------------------


@functools.cache
def _ndimage_input() -> np.ndarray:
    return ints(50, (12, 10, 8), 0, 2000) / 7


@case("py.ndimage.map_coordinates", covers=("lx.ndimage.map_coordinates",))
def _(ctx: Context) -> dict[str, Any]:
    """Every spline order (0-5) and every boundary mode once, coordinates inside and outside
    the array."""
    data = _ndimage_input()
    coords = np.stack(
        [ints(51 + d, (300,), -48, 16 * n + 48) / 16 for d, n in enumerate(data.shape)]
    )
    out: dict[str, Any] = {}
    for order in range(6):
        out[f"order{order}"] = lx.ndimage.map_coordinates(data, coords, order=order, mode="mirror")
    for mode in lx.ndimage.MODES:
        if mode != "mirror":
            out[f"mode.{mode}"] = lx.ndimage.map_coordinates(
                data, coords, order=3, mode=mode, cval=-5.0
            )
    out["int16_float32"] = lx.ndimage.map_coordinates(
        data.astype(np.int16), coords, output=np.float32, order=2, prefilter=False
    )
    return out


@case("py.ndimage.reproduce", covers=("lx.ndimage.map_coordinates", "lx.ndimage.spline_filter", "lx.ndimage.spline_filter1d"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """The reflect modes with ``upstream_defects="reproduce"`` (SciPy 1.18.1's reflect boundary,
    which fixed SCI-03: the same values as the default since 2026-10-29) of
    ``py.ndimage.map_coordinates`` and ``py.ndimage.spline_filter``."""
    data = _ndimage_input()
    coords = np.stack(
        [ints(51 + d, (300,), -48, 16 * n + 48) / 16 for d, n in enumerate(data.shape)]
    )
    rep = {"upstream_defects": REPRODUCE}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        return {
            "mode.reflect": lx.ndimage.map_coordinates(data, coords, order=3, mode="reflect", cval=-5.0, **rep),
            "mode.grid-mirror": lx.ndimage.map_coordinates(data, coords, order=3, mode="grid-mirror", cval=-5.0, **rep),
            "spline_filter": lx.ndimage.spline_filter(data, order=4, mode="reflect", **rep),
            "spline_filter1d": lx.ndimage.spline_filter1d(data, order=5, axis=1, mode="reflect", **rep),
        }  # fmt: skip


@case("py.ndimage.spline_filter", covers=("lx.ndimage.spline_filter", "lx.ndimage.spline_filter1d"))
def _(ctx: Context) -> dict[str, Any]:
    data = _ndimage_input()
    return {
        "spline_filter": lx.ndimage.spline_filter(data, order=4, mode="reflect"),
        "spline_filter1d": lx.ndimage.spline_filter1d(data, order=5, axis=1, mode="grid-wrap"),
    }


def _ball(r: int) -> np.ndarray:
    """scikit-image's ``ball(r)`` from integer arithmetic."""
    g = np.arange(-r, r + 1)
    z, y, x = np.meshgrid(g, g, g, indexing="ij")
    return (x * x + y * y + z * z <= r * r).astype(np.uint8)


@case("py.ndimage.filters", covers=("lx.ndimage.minimum_filter", "lx.ndimage.maximum_filter", "lx.ndimage.minimum_filter1d", "lx.ndimage.maximum_filter1d", "lx.ndimage.rank_filter", "lx.ndimage.median_filter", "lx.ndimage.percentile_filter"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """The minimum, maximum and rank filters: a non-flat footprint (every mode), a full box
    (separable), the 1-D filters, a ball median, a percentile, a 1-D rank filter (the running
    rank), integer and boolean inputs, an output type, origins, NaN and signed zeros."""
    data = (ints(51, (14, 11, 9), -500, 500) / 8).astype(np.float32)
    data[3, 4, 5] = np.nan
    data[5, 5, 5] = -0.0
    fp = ints(52, (3, 2, 3), 0, 2).astype(bool)
    fp[1, 0, 1] = True
    out: dict[str, Any] = {}
    for mode in ("reflect", "constant", "nearest", "mirror", "wrap"):
        out[f"min.{mode}"] = lx.ndimage.minimum_filter(data, footprint=fp, mode=mode, cval=1.5)
    out["max.origin"] = lx.ndimage.maximum_filter(data, footprint=fp, origin=(1, 0, -1))
    out["max.size"] = lx.ndimage.maximum_filter(data, size=(3, 1, 4), mode="nearest")
    out["min1d"] = lx.ndimage.minimum_filter1d(data, 4, axis=1, mode="constant", cval=-2.0)
    out["max1d"] = lx.ndimage.maximum_filter1d(data, 5, axis=0, origin=-1)
    out["median.ball"] = lx.ndimage.median_filter(data, footprint=_ball(2))
    out["rank"] = lx.ndimage.rank_filter(data, -3, footprint=fp, mode="mirror")
    out["percentile"] = lx.ndimage.percentile_filter(data, 30.0, size=3, mode="wrap")
    u8 = ints(53, (12, 10), 0, 256).astype(np.uint8)
    out["median.uint8"] = lx.ndimage.median_filter(u8, size=3)
    out["max.bool"] = lx.ndimage.maximum_filter(u8 > 128, footprint=fp[:, 0, :])
    out["min.output"] = lx.ndimage.minimum_filter(u8, size=2, output=np.float64)
    line = (ints(54, (31,), -40, 40) / 4).astype(np.float64)
    out["rank1d"] = lx.ndimage.rank_filter(line, 2, size=5, mode="reflect")
    out["median1d.int16"] = lx.ndimage.median_filter(line.astype(np.int16), size=4)
    return out


@case("py.ndimage.gaussian", covers=("lx.ndimage.correlate1d", "lx.ndimage.gaussian_filter1d", "lx.ndimage.gaussian_filter"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """correlate1d with a symmetric, an anti-symmetric and an asymmetric kernel (modes, an
    origin, an output type), the Gaussian filters (sigmas per axis with a zero, truncate, a
    radius, axes, an integer input and output); Gaussian derivatives (orders 2, 3 and 5: numpy's
    dot through every dgemv_t kernel and tail; radius 0: a dot product); complex inputs and
    weights (complex64 and 128, a real input with complex weights, a complex cval)."""
    data = (ints(55, (14, 11, 9), -500, 500) / 8).astype(np.float64)
    out: dict[str, Any] = {}
    for name, w in (
        ("sym", [0.25, 0.5, 0.25]),
        ("anti", [-0.5, 0.0, 0.5]),
        ("asym", [0.75, -0.125, 0.5, 0.25]),
    ):
        for mode in ("reflect", "constant", "nearest", "mirror", "wrap"):
            out[f"corr.{name}.{mode}"] = lx.ndimage.correlate1d(
                data, w, axis=1, mode=mode, cval=2.5
            )
    out["corr.origin"] = lx.ndimage.correlate1d(data, [0.5, 0.25, 0.125], axis=0, origin=-1)
    out["corr.int16"] = lx.ndimage.correlate1d(data.astype(np.int16), [1.5, -0.5], output=np.int16)
    out["g1d"] = lx.ndimage.gaussian_filter1d(data, 1.25, axis=2)
    out["g"] = lx.ndimage.gaussian_filter(data, (0.75, 0.0, 1.5), mode="nearest", truncate=3.0)
    out["g.radius.axes"] = lx.ndimage.gaussian_filter(data, (1.0, 2.0), axes=(0, 2), radius=(2, 3))
    out["g.uint8"] = lx.ndimage.gaussian_filter(ints(56, (12, 10), 0, 256).astype(np.uint8), 0.8)
    out["g.zero"] = lx.ndimage.gaussian_filter(data, 0.0, output=np.float32)
    out["g1d.order2"] = lx.ndimage.gaussian_filter1d(data, 1.25, axis=2, order=2)
    out["g1d.order5"] = lx.ndimage.gaussian_filter1d(data, 0.8, axis=0, order=5, mode="wrap")
    out["g1d.order2.radius0"] = lx.ndimage.gaussian_filter1d(data, 1.0, order=2, radius=0)
    out["g.orders"] = lx.ndimage.gaussian_filter(data, (0.75, 1.0, 1.5), (1, 0, 3), mode="nearest")
    cdata = data + 1j * (ints(57, data.shape, -300, 300) / 16)
    out["corr.complex"] = lx.ndimage.correlate1d(
        cdata, [0.5 + 0.25j, 1 - 1j, 0.125j], axis=1, mode="constant", cval=1 - 2j
    )
    out["corr.real.cweights"] = lx.ndimage.correlate1d(
        data.astype(np.float32), [0.25j, 0.5, -0.75 + 0.5j, 0.125], axis=0, origin=1
    )
    out["g.complex64"] = lx.ndimage.gaussian_filter(cdata.astype(np.complex64), 1.1, (0, 1, 0))
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # numpy's long double is wider than float64 here
        # a long-double sigma: the float64 kernel on every platform (relay 21)
        out["g.longdouble"] = lx.ndimage.gaussian_filter(data, np.longdouble(1.3), (0, 2, 1))
    return out


@case("py.ndimage.rank1d", covers=("lx.ndimage.rank_filter", "lx.ndimage.median_filter", "lx.ndimage.percentile_filter"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """SciPy's running rank of a 1-D input with its own type dispatch (relay 21): float16
    through float32, an int8 input through int64, and SciPy's defects corrected: a float64
    input into a float32 and a big-endian output (SCI-21, the values cast), big-endian float
    and longlong inputs (SCI-22, filtered), a strided output of the input's type (SCI-23)."""
    line = (ints(61, (37,), -60, 60) / 4).astype(np.float64)
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # the SCI-21 and SCI-22 notices
        out["median.float16"] = lx.ndimage.median_filter(line.astype(np.float16), 5)
        out["rank.int8"] = lx.ndimage.rank_filter(
            line.astype(np.int8), 2, 4, mode="constant", cval=3
        )
        out["median.into.float32"] = lx.ndimage.median_filter(line, 3, output=np.float32)
        out["percentile.into.>f8"] = lx.ndimage.percentile_filter(line.astype(np.float32), 50, 5, output=np.dtype(">f8"))  # fmt: skip
        out["median.>f8"] = lx.ndimage.median_filter(line.astype(">f8"), 3, mode="nearest")
        out["rank.longlong"] = lx.ndimage.rank_filter(line.astype(np.longlong), -2, 5, mode="wrap")
        strided = np.zeros((37, 2))[:, 0]
        lx.ndimage.median_filter(line, 7, output=strided, mode="mirror")
        out["median.strided"] = strided.copy()
    return out


@case("py.niworkflows.regrid", covers=("lx.niworkflows.regrid_to_zooms", "lx.niworkflows.resample_by_spacing"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """niworkflows' RegridToZooms: an int16 image on an oblique grid (a 3-4-5 rotation) regridded
    to coarser and finer voxels, with smooth=True and a sigma, order 1 without clipping, and a
    float32 image whose header has no x-form codes. With them SciPy 1.18's inverse, which
    nilearn's resample_img (resample_img_nearest) takes: an image whose affine is symmetric (an
    axis swap with a zero origin: Bunch-Kaufman) resampled, and the inverse with its rcond on
    every path (Cholesky, Bunch-Kaufman with 2 x 2 pivots, general, triangular, ill-conditioned,
    rescaled by dlatrs), from matrices made with plain arithmetic."""
    aff = np.array([[0.96 * 1.5, -0.28 * 1.25, 0.0, -20.0], [0.28 * 1.5, 0.96 * 1.25, 0.0, 12.0],
                    [0.0, 0.0, 2.0, 7.5], [0.0, 0.0, 0.0, 1.0]])  # fmt: skip
    src = ctx.out("regrid_in.nii.gz")
    lx.io.save_nibabel(lx.Image(ints(57, (20, 18, 12), -300, 900).astype(np.int16), aff, None), src)
    out: dict[str, Any] = {}
    for tag, zooms, kw in (
        ("coarse", (3.0, 3.0, 3.0), {}),
        ("fine", (1.0, 1.0, 1.0), {"smooth": True}),
        ("sigma", (2.0, 2.0, 2.0), {"smooth": 0.8}),
        ("order1", (2.5, 1.5, 2.0), {"order": 1, "clip": False}),
    ):
        out[tag] = Nifti(
            lx.niworkflows.regrid_to_zooms(src, zooms, out_dir=ctx.out(tag), **kw).out_file
        )
    img = lx.io.load_nibabel(src)
    assert img.header is not None
    hdr = img.header.replace(qform_code=0, sform_code=0)
    flt = lx.Image(np.asarray(img.data).astype(np.float32) / 4, img.affine, hdr)
    res = lx.niworkflows.resample_by_spacing(flt, (2.0, 2.0, 2.0))
    out["image"] = np.asarray(res.data)
    out["image.affine"] = np.asarray(res.affine)
    swap = np.array([[0.0, 2.0, 0.0, 0.0], [2.0, 0.0, 0.0, 0.0], [0.0, 0.0, 2.5, 0.0],
                     [0.0, 0.0, 0.0, 1.0]])  # fmt: skip
    sw = lx.Image(ints(58, (10, 9, 8), -50, 200).astype(np.int16), swap, None)
    out["resample.symmetric"] = np.asarray(lx.niworkflows.resample_img_nearest(sw, aff, (12, 10, 8)).data)  # fmt: skip
    r = ints(60, (4, 4), -9, 10) / 8
    sym = np.triu(r) + np.triu(r, 1).T
    near = np.eye(4)
    near[:2, :2] = ((1.0, 1.0), (1.0, 1.0 + 2.0**-51))
    tiny = np.triu(r)
    np.fill_diagonal(tiny, (2.0**-60, 1.0, -0.5, 2.0))
    ill = near.copy()
    ill[3, 2] = 1.0
    mats = {
        "cholesky": sym + 8 * np.eye(4),
        "bunch_kaufman": sym - np.diag(np.diag(sym)),
        "general": r,
        "ill_cholesky": near,
        "ill_general": ill,
        "ill_upper": tiny,
        "rescaled": r * 2.0**1000 + np.diag((1.0, 1.0, 1.0, 1.0)),
    }
    for tag, m in mats.items():
        _, status, inv, _, rcond = _core.linalg_scipy_inv4(np.ascontiguousarray(m), "1.18.1")
        out[f"scipy_inv.{tag}"] = np.asarray(inv)
        out[f"scipy_inv.{tag}.rcond"] = np.asarray([rcond, status == "ill_conditioned"])
    return out


@case("py.ndimage.grey", covers=("lx.ndimage.grey_erosion", "lx.ndimage.grey_dilation", "lx.ndimage.grey_opening", "lx.ndimage.grey_closing"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """Grey morphology with a footprint, a size and a non-flat structure (brain_masker's
    ``grey_closing`` with ``ball(1)``), float32 and uint8 (the structure added in the type)."""
    data = (ints(55, (13, 12, 10), 0, 2000) / 1999).astype(np.float32)
    st = ints(56, (3, 3, 3), -2, 3) / 2
    u8 = ints(57, (16, 15), 0, 256).astype(np.uint8)
    return {
        "closing.ball1": lx.ndimage.grey_closing(data, structure=_ball(1)),
        "opening.structure": lx.ndimage.grey_opening(
            data, structure=st, mode="constant", cval=0.25
        ),
        "erosion.footprint": lx.ndimage.grey_erosion(data, footprint=_ball(1)),
        "dilation.size": lx.ndimage.grey_dilation(data, size=(2, 3, 2), mode="mirror"),
        "dilation.uint8": lx.ndimage.grey_dilation(u8, structure=st[1, :, :2], origin=(0, -1)),
    }


@case("py.ndimage.binary", covers=("lx.ndimage.binary_erosion", "lx.ndimage.binary_dilation", "lx.ndimage.binary_opening", "lx.ndimage.binary_closing", "lx.ndimage.binary_propagation", "lx.ndimage.binary_fill_holes", "lx.ndimage.binary_hit_or_miss", "lx.ndimage.generate_binary_structure", "lx.ndimage.iterate_structure"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """Binary morphology: one pass, iterations (both strategies), until nothing changes, a
    mask (its first pass and its int8 propagation), the border value, origins, the balls of
    brain_masker, propagation, hole filling, hit-or-miss, the structures."""
    g = np.indices((20, 18, 16)).sum(axis=0)
    blob = ints(58, (20, 18, 16), 0, 100) < 55 + (g < 25) * 30
    mask = ints(59, (20, 18, 16), 0, 4) / 2
    st = lx.ndimage.generate_binary_structure(3, 2)
    return {
        "erosion": lx.ndimage.binary_erosion(blob, st, border_value=1),
        "erosion.iter3": lx.ndimage.binary_erosion(blob, iterations=3),
        "erosion.iter3.brute": lx.ndimage.binary_erosion(blob, iterations=3, brute_force=True),
        "dilation.mask": lx.ndimage.binary_dilation(blob, iterations=2, mask=mask),
        "dilation.until": lx.ndimage.binary_dilation(blob, st, iterations=0, mask=mask > 0.5),
        "dilation.origin": lx.ndimage.binary_dilation(blob, _ball(1), origin=(1, 0, -1)),
        "opening.ball3": lx.ndimage.binary_opening(blob.astype(np.float32), _ball(3)),
        "closing.ball5": lx.ndimage.binary_closing(blob, _ball(5)).astype(np.uint8),
        "propagation": lx.ndimage.binary_propagation(blob & (g < 12), mask=blob),
        "fill_holes": lx.ndimage.binary_fill_holes(~blob),
        "hit_or_miss": lx.ndimage.binary_hit_or_miss(blob, structure1=st),
        "structure": lx.ndimage.generate_binary_structure(4, 2),
        "iterate": lx.ndimage.iterate_structure(st, 3),
        **_binary_float_outputs(blob, mask > 0.5),
    }


def _binary_float_outputs(blob: np.ndarray, mask: np.ndarray) -> dict[str, Any]:
    """Relay 22: an iterated erosion with a mask into a float32 output array, corrected (the
    elements outside the mask kept) and as SciPy computes it (SCI-25: its later passes erode
    them); a longlong input and a 0-d one."""
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # the SCI-25 notices
        for mode in ("fix", "reproduce"):
            o = np.zeros(blob.shape, np.float32)
            lx.ndimage.binary_erosion(
                blob, iterations=3, mask=mask, output=o, upstream_defects=mode
            )
            out[f"erosion.mask.float32.{mode}"] = o
    out["erosion.longlong"] = lx.ndimage.binary_erosion(blob.astype(np.longlong), iterations=2)
    out["dilation.0d"] = lx.ndimage.binary_dilation(np.array(True), iterations=2)
    return out


@case("py.ndimage.binary.int8_mask", covers=("lx.ndimage.binary_erosion", "lx.ndimage.binary_closing"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """Relay 28: an iterated erosion and closing with an ``int8`` mask, corrected (the caller's
    mask left as it is) and as SciPy computes them (SCI-31: the later passes write into the
    caller's mask, and the closing's erosion reads what its dilation wrote there): the outputs
    and the masks afterwards."""
    g = np.indices((20, 18, 16)).sum(axis=0)
    blob = ints(58, (20, 18, 16), 0, 100) < 55 + (g < 25) * 30
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # the SCI-31 notices
        for mode in ("fix", "reproduce"):
            m = (ints(62, (20, 18, 16), 0, 4) > 0).astype(np.int8)
            out[f"erosion.{mode}"] = lx.ndimage.binary_erosion(
                blob, iterations=3, mask=m, upstream_defects=mode
            )
            out[f"erosion.{mode}.mask"] = m
            m = (ints(63, (20, 18, 16), 0, 4) > 0).astype(np.int8)
            out[f"closing.{mode}"] = lx.ndimage.binary_closing(
                blob, iterations=2, mask=m, upstream_defects=mode
            )
            out[f"closing.{mode}.mask"] = m
    return out


@case("py.ndimage.label", covers=("lx.ndimage.label", "lx.ndimage.sum_labels", "lx.ndimage.sum"))
def _(ctx: Context) -> dict[str, Any]:
    """Labelling (6- and 26-connectivity, a Fortran-ordered input) and the sums per label
    (brain_masker's largest component)."""
    blob = ints(60, (17, 15, 13), 0, 100) < 45
    lab, n = lx.ndimage.label(blob)
    lab26, n26 = lx.ndimage.label(
        np.asfortranarray(blob), lx.ndimage.generate_binary_structure(3, 3)
    )
    w = (ints(61, (17, 15, 13), -50, 50) / 4).astype(np.float32)
    return {
        "label": lab,
        "count": np.asarray([n, n26]),
        "label26": lab26,
        "sizes": lx.ndimage.sum(blob.astype(np.uint8), lab, range(n + 1)),
        "sums": lx.ndimage.sum_labels(w, lab, np.arange(-1, n + 2)),
        "sum.scalar": np.asarray(lx.ndimage.sum_labels(w, lab, 3)),
        **_labels_into_outputs(blob, lab, w),
    }


def _labels_into_outputs(blob: np.ndarray, lab: np.ndarray, w: np.ndarray) -> dict[str, Any]:
    """Relay 22: labels into a Fortran-ordered output (numbered along its axis of the smallest
    stride, as SciPy's ``_ni_label``) and into a big-endian one (SCI-27, labelled as the native
    copy); sums per label with uint64 labels (``unique``'s path: an index compared by value)."""
    of = np.zeros(blob.shape, np.int32, order="F")
    n_f = lx.ndimage.label(blob, output=of)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # the SCI-27 notice
        ob, _ = lx.ndimage.label(blob, output=">i4")
    idx = np.array([0.0, 1.0, 1.5, 3.0, 2.0**40])
    return {
        "label.F": of,
        "label.F.count": np.asarray([n_f]),
        "label.>i4": ob,
        "sums.uint64": lx.ndimage.sum_labels(w, lab.astype(np.uint64), idx),
    }


@case("py.ndimage.watershed_ift", covers=("lx.ndimage.watershed_ift",))
def _(ctx: Context) -> dict[str, Any]:
    """The watershed from markers: a uint8 image with object and background markers (both
    modes: SciPy's neighbours across the edges, corrected by default), uint16 with the full
    structure and an int8 output array, a 1-D image whose queue keeps an element alone in it
    (SciPy leaves one element unlabelled; corrected), and int64 markers beyond 32 bits."""
    img = ints(213, (16, 14, 12), 0, 200).astype(np.uint8)
    markers = np.zeros((16, 14, 12), np.int64)
    markers[8, 7, 6] = 2
    markers[3, 10, 2] = 1
    markers[0, 0, -1] = -1
    markers[15, 0, 11] = -3
    u16 = (ints(214, (13, 11, 9), 0, 1001) * 3).astype(np.uint16)
    full = lx.ndimage.generate_binary_structure(3, 3)
    out8 = np.zeros((13, 11, 9), np.int8)
    line = np.array([1, 0, 0, 1, 1, 2], np.uint8)
    lmark = np.array([-1, 0, -1, 0, 0, 0], np.int64)
    flat = np.zeros((2, 2), np.uint8)
    big = np.array([[2**32 + 5, 0], [0, 2**31]], np.int64)
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for mode in ("fix", "reproduce"):
            out[f"uint8.{mode}"] = lx.ndimage.watershed_ift(img, markers, upstream_defects=mode)
            out[f"uint16.int8.{mode}"] = lx.ndimage.watershed_ift(
                u16, markers[:13, :11, :9].astype(np.int32) * 100, full, out8.copy(),
                upstream_defects=mode,
            )  # fmt: skip
            out[f"queue.{mode}"] = lx.ndimage.watershed_ift(line, lmark, upstream_defects=mode)
            out[f"wide.{mode}"] = lx.ndimage.watershed_ift(flat, big, upstream_defects=mode)
    return out


@case("py.ndimage.center_of_mass", covers=("lx.ndimage.center_of_mass",))
def _(ctx: Context) -> dict[str, Any]:
    """Centres of mass: float32 in C and Fortran order with numpy 2.5's, 2.3's and 2.2's sums,
    float64, labels with no index, a scalar index and a sequence of indexes, integers."""
    # 26,970 elements: numpy 2.2 sums them in chunks of 8192, 2.3 onwards pairwise
    w = (ints(215, (30, 31, 29), 0, 4000) / 7).astype(np.float32)
    lab = ints(216, (30, 31, 29), 0, 4).astype(np.int32)
    out: dict[str, Any] = {}
    for ver in ("2.5.4", "2.3.5", "2.2.6"):
        out[f"float32.C.{ver}"] = np.asarray(
            lx.ndimage.center_of_mass(np.ascontiguousarray(w), numpy_version=ver)
        )
        out[f"float32.F.{ver}"] = np.asarray(lx.ndimage.center_of_mass(w, numpy_version=ver))
    out["float64.labels"] = np.asarray(lx.ndimage.center_of_mass(w.astype(np.float64) / 3, lab))
    out["index.scalar"] = np.asarray(lx.ndimage.center_of_mass(w, lab, 2))
    out["index.list"] = np.asarray(lx.ndimage.center_of_mass(w, lab, [0, 1, 3]))
    out["int16"] = np.asarray(lx.ndimage.center_of_mass((w - 500).astype(np.int16)))
    return out


# --- FSL ----------------------------------------------------------------------------------------


@case("py.fsl.read_vtk", covers=("lx.fsl.read_vtk",))
def _(ctx: Context) -> dict[str, Any]:
    """A VTK mesh as FSL writes it (fixed notation, 6 decimals), read back."""
    v = ints(71, (40, 3), -90000, 90000) / 1000
    t = ints(72, (60, 3), 0, 40)
    lines = ["# vtk DataFile Version 3.0", "surface file", "ASCII", "DATASET POLYDATA"]
    lines.append(f"POINTS {len(v)}  float")
    lines += [" ".join(f"{c:.6f}" for c in row) for row in v]
    lines.append(f"POLYGONS {len(t)} {4 * len(t)}")
    lines += [f"3 {a} {b} {c} " for a, b, c in t]
    path = ctx.out("mesh.vtk")
    Path(path).write_text("\n".join(lines) + "\n", encoding="utf-8")
    s = lx.fsl.read_vtk(path)
    return {"vertices": s.vertices, "triangles": s.triangles}


def _fsl(ctx: Context, *argv: str, upstream_defects: str = "fix") -> str:
    """``larmorx fsl <argv...>`` (the clean-room original) with ``FSLOUTPUTTYPE=NIFTI_GZ`` and
    no FSL program on the ``PATH`` (``bet -Z`` looks for ``imglob`` there); its standard
    output."""
    saved = {k: os.environ.get(k) for k in ("FSLOUTPUTTYPE", "PATH", "FSL_LOAD_NIFTI_EXTENSIONS")}
    os.environ["FSLOUTPUTTYPE"] = "NIFTI_GZ"
    os.environ["PATH"] = os.fspath(ctx.dir)
    os.environ.pop("FSL_LOAD_NIFTI_EXTENSIONS", None)
    try:
        return cli("fsl", *argv, upstream_defects=upstream_defects)
    finally:
        for k, v in saved.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v


def _bet_files(out: str, suffixes: tuple[str, ...]) -> dict[str, Any]:
    return {f"out{s}": Nifti(f"{out}{s}.nii.gz") for s in suffixes}


@case("cli.fsl.bet2", covers=("cli:fsl bet2",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl bet2`` (the clean-room original of BET, ``specs/bet.md`` §4) on an oblique
    image stored with a positive determinant (x reversed in memory): every output, verbose."""
    out = ctx.out("out")
    stdout = _fsl(ctx, "bet2", ctx.file("anat.nii"), out, "-o", "-m", "-s", "-e", "-v")
    return {
        **_bet_files(out, ("", "_mask", "_overlay", "_skull")),
        "mesh": File(f"{out}_mesh.vtk"),
        "stdout": stdout,
    }


@case("cli.fsl.bet2.options")
def _(ctx: Context) -> dict[str, Any]:
    """bet2's numeric options (``-f -g -w -r -c``, the hidden search depths) and ``-t``; the CT
    conversion with ``--binaryMask`` (the surface found on a mask, the outputs from the input)."""
    out, ct = ctx.out("out"), ctx.out("ct")
    _fsl(ctx, "bet2", ctx.file("anat.nii"), out, "-f", "0.3", "-g", "0.2", "-w", "1.5", "-r", "30", "-c", "12", "10", "8", "-t", "-m", "--parameter_d1=6", "--parameter_d2=2")  # fmt: skip
    _fsl(ctx, "bet2", ctx.file("anat.nii"), ct, "--ct", f"--binaryMask={ctx.file('mask.nii')}", "-m", "-t")  # fmt: skip
    return {**_bet_files(out, ("", "_mask")), "ct": Nifti(f"{ct}.nii.gz"), "ct_mask": Nifti(f"{ct}_mask.nii.gz")}  # fmt: skip


@case("cli.fsl.bet2.tanh")
def _(ctx: Context) -> dict[str, Any]:
    """bet2 with larmorx's own ``--tanh=correctly-rounded`` (the surface's smoothness weight with
    CORE-MATH's correctly rounded ``tanh`` instead of glibc's bits; GLIBC-06, the user's
    decision of 2026-10-31), and ``bet`` passing ``--tanh correctly-rounded`` on."""
    out, b = ctx.out("out"), ctx.out("b")
    _fsl(ctx, "bet2", ctx.file("anat.nii"), out, "--tanh=correctly-rounded", "-m", "-e")
    _fsl(ctx, "bet", ctx.file("anat.nii"), b, "--tanh", "correctly-rounded", "-m")
    return {
        "mask": Nifti(f"{out}_mask.nii.gz"),
        "mesh": File(f"{out}_mesh.vtk"),
        "bet_mask": Nifti(f"{b}_mask.nii.gz"),
    }


@case("cli.fsl.bet2.reproduce")
def _(ctx: Context) -> dict[str, Any]:
    """bet2 with FSL's defects reproduced: a single slice, whose mask's fill starts outside the
    image and reaches places by their linear index (FSL-43), and an output name holding
    ``.hdr`` (FSL-40); the default on the same calls."""
    rep, fix = ctx.out("a.hdrb"), ctx.out("b.hdrb")
    _fsl(ctx, "bet2", ctx.file("plane.nii"), rep, "-m", upstream_defects=REPRODUCE)
    _fsl(ctx, "bet2", ctx.file("plane.nii"), fix, "-m")
    return {
        "reproduce": Nifti(ctx.out("ab.nii.gz")),
        "reproduce_mask": Nifti(ctx.out("ab_mask.nii.gz")),
        "fix_mask": Nifti(f"{fix}_mask.nii.gz"),
        "files": files_under(str(ctx.dir)),
    }


@case("cli.fsl.bet", covers=("cli:fsl bet",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl bet``: the script's default (bet2 with its options), verbose."""
    out = ctx.out("out")
    anat_nii = ctx.file("anat.nii")
    stdout = _fsl(ctx, "bet", anat_nii, out, "-m", "-f", "0.4", "-v")
    # the script prints the names it was given (specs/bet.md §5): the temporary folders, with
    # the separator after them (Windows': `\`), replaced so that every platform prints the same
    for folder, mark in ((os.path.dirname(anat_nii), "<in>"), (os.fspath(ctx.dir), "<dir>")):
        stdout = stdout.replace(folder + os.sep, mark + "/").replace(folder, mark)
    return {**_bet_files(out, ("", "_mask")), "stdout": stdout}


@case("cli.fsl.bet.variations")
def _(ctx: Context) -> dict[str, Any]:
    """bet's variations: ``-R`` (bet2 again from the brain's centre; reproduced, the script's
    echo drops a leading ``-e``: FSL-63), ``-F`` (4D: the first volume's mask dilated on every
    volume) and ``-Z`` (padded to 100 mm in z and cropped back; reproduced, FSL's outputs stay
    padded: FSL-45)."""
    r, rr = ctx.out("r"), ctx.out("rr")
    f, z, zr = ctx.out("f"), ctx.out("z"), ctx.out("zr")
    _fsl(ctx, "bet", ctx.file("anat.nii"), r, "-R", "-e", "-m")
    _fsl(ctx, "bet", ctx.file("anat.nii"), rr, "-R", "-e", "-m", upstream_defects=REPRODUCE)
    _fsl(ctx, "bet", ctx.file("bold.nii"), f, "-F")
    _fsl(ctx, "bet", ctx.file("anat.nii"), z, "-Z", "-m")
    _fsl(ctx, "bet", ctx.file("anat.nii"), zr, "-Z", "-m", upstream_defects=REPRODUCE)
    return {
        "robust": Nifti(f"{r}_mask.nii.gz"),
        "robust_mesh": File(f"{r}_mesh.vtk"),
        "robust_reproduce": Nifti(f"{rr}_mask.nii.gz"),
        "fmri": Nifti(f"{f}.nii.gz"),
        "fmri_mask": Nifti(f"{f}_mask.nii.gz"),
        "small_fov": Nifti(f"{z}_mask.nii.gz"),
        "small_fov_reproduce": Nifti(f"{zr}_mask.nii.gz"),
        "files": files_under(str(ctx.dir)),
    }


def _fsl_data(ctx: Context) -> str:
    """A directory laid out as FSL's ``data`` with stand-ins for FSL's three standard images
    (``specs/bet.md`` §5.4: FSL's data, which larmorx never ships): ``anat2`` as
    ``MNI152_T1_2mm``, an ellipsoid within its head as the dilated brain mask, two boxes in
    front as the eyes (integer arithmetic only)."""
    d = ctx.dir / "fsl-data"
    std = d / "standard"
    std.mkdir(parents=True, exist_ok=True)
    lx.save(anat2(), std / "MNI152_T1_2mm.nii.gz")
    brain = ellipsoid(SHAPE3, 8, 10, shift=1).astype(np.uint8)
    lx.save(anat2().with_data(brain), std / "MNI152_T1_2mm_brain_mask_dil.nii.gz")
    eyes = np.zeros(SHAPE3, np.uint8)
    eyes[7:10, 15:18, 5:8] = 1
    eyes[14:17, 15:18, 5:8] = 1
    lx.save(anat2().with_data(eyes), std / "MNI152_T1_2mm_eye_mask.nii.gz")
    return os.fspath(d)


def _bet_with_data(ctx: Context, *argv: str) -> str:
    """``_fsl(ctx, "bet", ...)`` with ``LARMORX_FSL_DATA`` naming the stand-in standard images
    (the only place searched), the run's folders replaced in what it prints."""
    data = _fsl_data(ctx)
    saved = os.environ.get("LARMORX_FSL_DATA")
    os.environ["LARMORX_FSL_DATA"] = data
    try:
        stdout = _fsl(ctx, "bet", *argv)
    finally:
        if saved is None:
            os.environ.pop("LARMORX_FSL_DATA", None)
        else:
            os.environ["LARMORX_FSL_DATA"] = saved
    for folder, mark in ((os.path.dirname(ctx.file("anat.nii")), "<in>"), (os.fspath(ctx.dir), "<dir>")):  # fmt: skip
        stdout = stdout.replace(folder + os.sep, mark + "/").replace(folder, mark)
    return stdout


@case("cli.fsl.bet.cleanup")
def _(ctx: Context) -> dict[str, Any]:
    """bet's ``-S`` (bet2, the input registered to the standard image by FLIRT, the eyes'
    mask brought back and thresholded with dc's arithmetic, bet2 again: FSL-216's threshold
    corrected) and ``-B`` (standard_space_roi ``-b``, FAST's bias field, the robust run of
    bet2) with FSL's standard images found in the named directory (``specs/bet.md`` §5.3,
    §5.4); verbose."""
    s, b = ctx.out("s"), ctx.out("b")
    stdout = _bet_with_data(ctx, ctx.file("anat.nii"), s, "-S", "-m", "-s", "-v")
    _bet_with_data(ctx, ctx.file("anat.nii"), b, "-B", "-m")
    return {
        **{f"eyes{n}": Nifti(f"{s}{n}.nii.gz") for n in ("", "_mask", "_skull")},
        **{f"neck{n}": Nifti(f"{b}{n}.nii.gz") for n in ("", "_mask")},
        "eyes:stdout": stdout,
        "files": files_under(str(ctx.dir)),
    }


@case("cli.fsl.bet.surfaces")
def _(ctx: Context) -> dict[str, Any]:
    """bet's ``-A`` (bet2's mesh, the input registered to the standard image, betsurf from the
    T1 alone) and ``-A2`` (the T2 registered to the T1 by FLIRT first, betsurf with both) with
    FSL's standard images in the named directory (``specs/bet.md`` §5.3, §5.4)."""
    a, a2 = ctx.out("a"), ctx.out("a2")
    _bet_with_data(ctx, ctx.file("anat.nii"), a, "-A")
    _bet_with_data(ctx, ctx.file("anat.nii"), a2, "-A2", ctx.file("anat2.nii"))
    out: dict[str, Any] = {}
    for tag, o in (("t1", a), ("t2", a2)):
        out[f"{tag}:brain"] = Nifti(f"{o}.nii.gz")
        out[f"{tag}:skull_mask"] = Nifti(f"{o}_skull_mask.nii.gz")
        for surface in ("inskull", "outskull", "outskin"):
            out[f"{tag}:{surface}_mask"] = Nifti(f"{o}_{surface}_mask.nii.gz")
            out[f"{tag}:{surface}_mesh"] = File(f"{o}_{surface}_mesh.vtk")
            out[f"{tag}:{surface}_mesh_image"] = Nifti(f"{o}_{surface}_mesh.nii.gz")
    return {**out, "files": files_under(str(ctx.dir))}


#: A matrix to MNI152 for betsurf's golden cases (it only decides which profiles cross the eyes).
_BETSURF_MATRIX = "1 0 0 -8\n0 1 0 4\n0 0 1 -12\n0 0 0 1\n"


def _brain_mesh(ctx: Context) -> str:
    """bet2's mesh of ``anat.nii`` (the clean-room original), betsurf's brain surface."""
    out = ctx.out("brain")
    _fsl(ctx, "bet2", ctx.file("anat.nii"), out, "-e", "-n")
    return f"{out}_mesh.vtk"


def _betsurf_files(out: str, names: tuple[str, ...]) -> dict[str, Any]:
    files: dict[str, Any] = {f"{n}.vtk": File(f"{out}_{n}_mesh.vtk") for n in ("inskull", "outskull", "outskin")}  # fmt: skip
    files.update({n: Nifti(f"{out}_{n}.nii.gz") for n in names})
    return files


@case("cli.fsl.betsurf", covers=("cli:fsl betsurf",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl betsurf`` (the clean-room original, ``specs/bet.md`` §6) with a T2 on the
    T1's grid: the three surfaces, their outlines and masks and the skull mask, verbose."""
    mat = ctx.out("t1_to_std.mat")
    Path(mat).write_text(_BETSURF_MATRIX, encoding="utf-8")
    out = ctx.out("out")
    stdout = _fsl(ctx, "betsurf", "-v", "-o", "-m", "-s", ctx.file("anat.nii"), ctx.file("anat2.nii"), _brain_mesh(ctx), mat, out)  # fmt: skip
    names = ("inskull_mesh", "outskull_mesh", "outskin_mesh", "inskull_mask", "outskull_mask", "outskin_mask", "skull_mask")  # fmt: skip
    return {**_betsurf_files(out, names), "stdout": stdout}


@case("cli.fsl.betsurf.t1only")
def _(ctx: Context) -> dict[str, Any]:
    """betsurf from the T1 alone (``--t1only``), its surfaces retessellated once (``-p 1``),
    with the masks; and with FSL's defects reproduced (the scalp mask filled from the outer
    skull's centre in the padded grid: FSL-47)."""
    mat = ctx.out("t1_to_std.mat")
    Path(mat).write_text(_BETSURF_MATRIX, encoding="utf-8")
    mesh = _brain_mesh(ctx)
    out, rep = ctx.out("out"), ctx.out("rep")
    _fsl(ctx, "betsurf", "--t1only", "-m", "-s", "-p", "1", ctx.file("anat.nii"), mesh, mat, out)  # fmt: skip
    _fsl(ctx, "betsurf", "-1", "-m", ctx.file("anat.nii"), mesh, mat, rep, upstream_defects=REPRODUCE)  # fmt: skip
    return {
        **_betsurf_files(out, ("inskull_mask", "outskull_mask", "outskin_mask", "skull_mask")),
        "reproduce_outskin_mask": Nifti(f"{rep}_outskin_mask.nii.gz"),
    }


@case("py.fsl.betsurf", covers=("lx.fsl.betsurf",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.betsurf`` with the clean-room original on in-memory images and bet's mesh: the
    surfaces, masks, skull mask and outlines."""
    brain = lx.fsl.bet(anat(), mesh=True, brain=False, implementation="clean-room")
    assert brain.mesh is not None
    m = np.array([[1.0, 0, 0, -8], [0, 1, 0, 4], [0, 0, 1, -12], [0, 0, 0, 1]])
    s = lx.fsl.betsurf(anat(), brain.mesh, m, t2=anat2(), skull_mask=True, outlines=True, implementation="clean-room")  # fmt: skip
    out: dict[str, Any] = {}
    for name in ("inskull", "outskull", "outskin"):
        surface = getattr(s, name)
        out[f"{name}.vertices"] = surface.vertices
        out[f"{name}.triangles"] = surface.triangles
        out[f"{name}.mask"] = getattr(s, f"{name}_mask").data
        out[f"{name}.outline"] = getattr(s, f"{name}_outline").data
    out["skull_mask"] = s.skull_mask.data
    return out


#: A FLIRT schedule using most of its commands on small images (the clean-room original).
_FLIRT_SCHEDULE = """# every command, small
setscale 8
setoption smoothing 8
setrow UA 1 0 0 0  0 1 0 0  0 0 1 0  0 0 0 1
setrowparams UA 0.02 -0.01 0.03 1 -1 0.5 1 1 1 0 0 0
clear U
measurecost 6 UA 0 0 0 0 0 0 rel
gridmeasurecost 6 UA:1 -1 1 1  0 0 0 abs
sort U
print U:1-2
printparams U:1
copy U UB
dualsort U UB
setscale 4
setoption smoothing 4
setoption boundguess 3 1
setoption tolerance 0.01 0.01 0.01 0.4 0.4 0.4 0.01 0.01 0.01 0.01 0.01 0.01
clear U
optimise 6 UB:1 0 0 0 0 0 0 rel 2
aligncog UA:1
setoption optimisationtype powell
optimise 6 UA:2 1 0 0 0 0 0 rel 2
setoption paramsubset 3  0 0 1 0 0 0 0 0 0 0 0 0  0 0 0 1 0 0 0 0 0 0 0 0  0 0 0 0 1 0 0 0 0 0 0 0
optimise 12 UA:1 0 0 0 0 0 0 rel 2
setoption nosubset 1
if MAXDOF > 7
 print UA
sort U
save U rows.txt
saveparams U params.txt
read UC rows.txt
readparams UD params.txt
print UC:1
frob
"""


def _flirt(ctx: Context, *argv: str, upstream_defects: str = "fix") -> str:
    """``larmorx fsl flirt <argv...>`` (the clean-room original)."""
    return _fsl(ctx, "flirt", *argv, upstream_defects=upstream_defects)


def _status_outputs(name: str, status: tuple[int, str, str]) -> dict[str, Any]:
    """A call's exit status and streams as three outputs (``<name>:status``, ``:stdout``,
    ``:stderr``)."""
    code, out, err = status
    return {f"{name}:status": code, f"{name}:stdout": out, f"{name}:stderr": err}


def _fsl_status(ctx: Context, *argv: str, upstream_defects: str = "fix") -> tuple[int, str, str]:
    """``larmorx fsl <argv...>`` (the clean-room original) that may fail: its exit status and
    streams, the run directory's name replaced."""
    saved = dict(os.environ)
    os.environ["FSLOUTPUTTYPE"] = "NIFTI_GZ"
    os.environ["PATH"] = os.fspath(ctx.dir)
    os.environ["LARMORX_UPSTREAM_DEFECTS"] = upstream_defects
    try:
        code, out, err = _core.cli_main(["larmorx", "fsl", *argv], [], "clean-room")
    finally:
        os.environ.clear()
        os.environ.update(saved)
    d = os.fspath(ctx.dir)
    return code, out.replace(d, "<dir>"), err.replace(d, "<dir>")


@case("cli.fsl.flirt", covers=("cli:fsl flirt",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl flirt`` (the clean-room original, ``specs/flirt.md``): the default schedule
    (search, 12 dof, corratio) between two small images, ``-omat`` and ``-out``, verbose."""
    out = ctx.out("out")
    stdout = _flirt(ctx, "-in", ctx.file("anat2.nii"), "-ref", ctx.file("anat.nii"), "-omat", f"{out}.mat", "-out", out, "-v")  # fmt: skip
    return {"matrix": File(f"{out}.mat"), "image": Nifti(f"{out}.nii.gz"), "stdout": stdout}


@case("cli.fsl.flirt.reproduce")
def _(ctx: Context) -> dict[str, Any]:
    """FLIRT with ``reproduce``: glibc 2.35's ``sinf``, ``cosf``, ``atan2f``, ``exp`` and
    ``logf`` (``specs/flirt.md`` §3, §5, §9.2, §12; GLIBC-07), whose last bits move the
    registration: 6 dof with corratio and with mutual information (a narrow search), the
    default schedule's 12 dof."""
    narrow = ("-searchrx", "-10", "10", "-searchry", "-10", "10", "-searchrz", "-10", "10")
    out: dict[str, Any] = {}
    for name, extra in (
        ("corratio6", ("-dof", "6")),
        ("mutualinfo6", ("-dof", "6", "-cost", "mutualinfo", "-searchcost", "mutualinfo", *narrow)),
        ("default12", ()),
    ):
        m = ctx.out(f"{name}.mat")
        _flirt(ctx, "-in", ctx.file("anat2.nii"), "-ref", ctx.file("anat.nii"), "-omat", m, *extra, upstream_defects=REPRODUCE)  # fmt: skip
        out[name] = File(m)
    return out


@case("cli.fsl.flirt.costs")
def _(ctx: Context) -> dict[str, Any]:
    """Every cost function once (6 dof, a narrow search), weights, ``-2D`` on a plane, and the
    results printed without ``-omat``."""
    out: dict[str, Any] = {}
    for cost in ("mutualinfo", "normmi", "normcorr", "leastsq", "labeldiff", "woods"):
        m = ctx.out(f"{cost}.mat")
        _flirt(ctx, "-in", ctx.file("anat2.nii"), "-ref", ctx.file("anat.nii"), "-omat", m, "-dof", "6", "-cost", cost, "-searchcost", cost, "-searchrx", "-10", "10", "-searchry", "-10", "10", "-searchrz", "-10", "10")  # fmt: skip
        out[cost] = File(m)
    w = ctx.out("w.mat")
    _flirt(ctx, "-in", ctx.file("anat2.nii"), "-ref", ctx.file("anat.nii"), "-omat", w, "-dof", "7", "-refweight", ctx.file("mask.nii"), "-nosearch")  # fmt: skip
    out["weights"] = File(w)
    out["2d"] = _flirt(ctx, "-in", ctx.file("plane2.nii"), "-ref", ctx.file("plane.nii"), "-2D")
    return out


@case("cli.fsl.flirt.bbr")
def _(ctx: Context) -> dict[str, Any]:
    """The boundary-based cost (``-cost bbr``, a white-matter mask) with a short schedule of
    measurements and an optimisation, and the coordinate form (``-wmcoords``, ``-wmnorms``)."""
    sch = ctx.dir / "bbr.sch"
    sch.write_text(
        "setscale 1 force\nsetoption costfunction bbr\nsetoption bbrstep 2\nclear U\n"
        "setrow UA 1 0 0 0  0 1 0 0  0 0 1 0  0 0 0 1\nmeasurecost 6 UA 0 0 0 0 0 0 rel\n"
        "optimise 6 UA:1 0 0 0 0 0 0 rel 2\nsort U\nprint U:1\n"
    )
    coords, norms = ctx.dir / "c.txt", ctx.dir / "n.txt"
    coords.write_text("10 12 14\n20 18 16\n30 20 22\n14 30 9\n")
    norms.write_text("1 0 0\n0 1 0\n0 0 1\n0.6 0.8 0\n")
    a, b = ctx.out("a.mat"), ctx.out("b.mat")
    sa = _flirt(ctx, "-in", ctx.file("anat2.nii"), "-ref", ctx.file("anat.nii"), "-omat", a, "-wmseg", ctx.file("mask.nii"), "-schedule", str(sch), "-dof", "6", "-bbrtype", "local_abs")  # fmt: skip
    sb = _flirt(ctx, "-in", ctx.file("anat2.nii"), "-ref", ctx.file("anat.nii"), "-omat", b, "-wmcoords", str(coords), "-wmnorms", str(norms), "-schedule", str(sch), "-dof", "6")  # fmt: skip
    return {"seg": File(a), "coords": File(b), "seg_stdout": sa, "coords_stdout": sb}


@case("cli.fsl.flirt.schedule")
def _(ctx: Context) -> dict[str, Any]:
    """A schedule using most commands of FLIRT's schedule language (``specs/flirt.md`` §7):
    its printed rows, the files it saves, and an unknown command's message."""
    sch = ctx.dir / "all.sch"
    sch.write_text(_FLIRT_SCHEDULE)
    m = ctx.out("out.mat")
    # the schedule's files are named relative to the working directory, as FLIRT names them
    cwd = os.getcwd()
    os.chdir(ctx.dir)
    try:
        stdout = _flirt(ctx, "-in", ctx.file("anat2.nii"), "-ref", ctx.file("anat.nii"), "-omat", m, "-schedule", str(sch), "-dof", "6")  # fmt: skip
    finally:
        os.chdir(cwd)
    return {
        "stdout": stdout,
        "rows": File(str(ctx.dir / "rows.txt")),
        "params": File(str(ctx.dir / "params.txt")),
        "matrix": File(m),
    }


@case("cli.fsl.flirt.applyxfm")
def _(ctx: Context) -> dict[str, Any]:
    """``-applyxfm`` with each interpolation (sinc's window and width, the spline), a data type,
    ``-paddingsize`` and ``-setbackground``, and ``-applyisoxfm``."""
    init = ctx.dir / "init.mat"
    init.write_text("0.99 0.05 0 1.5\n-0.05 0.99 0.02 -2\n0 -0.02 1.01 0.5\n0 0 0 1\n")
    out: dict[str, Any] = {}
    for name, extra in (
        ("trilinear", ("-paddingsize", "1.5")),
        ("nearestneighbour", ("-datatype", "short")),
        ("sinc", ("-sincwidth", "5", "-sincwindow", "blackman")),
        ("spline", ("-setbackground", "3")),
    ):
        o = ctx.out(name)
        _flirt(ctx, "-in", ctx.file("anat2.nii"), "-ref", ctx.file("anat.nii"), "-init", str(init), "-applyxfm", "-interp", name, "-out", o, *extra)  # fmt: skip
        out[name] = Nifti(f"{o}.nii.gz")
    iso = ctx.out("iso")
    _flirt(ctx, "-in", ctx.file("anat2.nii"), "-ref", ctx.file("anat.nii"), "-init", str(init), "-applyisoxfm", "4", "-out", iso)  # fmt: skip
    out["iso"] = Nifti(f"{iso}.nii.gz")
    return out


@case("cli.fsl.flirt.errors")
def _(ctx: Context) -> dict[str, Any]:
    """The command line's messages and exit statuses (§2.1), FSL's error after the scan in both
    modes (FSL-68: exit 1 by default, 0 with ``reproduce``), and a refusal (FSL-21)."""
    a2, a = ctx.file("anat2.nii"), ctx.file("anat.nii")
    calls: list[tuple[str, tuple[str, ...]]] = [
        ("usage", ()),
        ("help", ("-bins", "64", "-help")),
        ("not-option", ("anat",)),
        ("lacking", ("-in", a, "-ref")),
        ("bad-cost", ("-in", "a", "-ref", "b", "-cost", "nope")),
        ("no-ref", ("-in", a)),
        ("missing-init", ("-in", a2, "-ref", a, "-init", "none.mat", "-omat", ctx.out("x.mat"))),
        ("bins", ("-in", a2, "-ref", a, "-bins", "4", "-omat", ctx.out("y.mat"))),
    ]
    out: dict[str, Any] = {}
    for name, argv in calls:
        out.update(_status_outputs(name, _fsl_status(ctx, "flirt", *argv)))
    rep = ("-in", a2, "-ref", a, "-init", "none.mat", "-omat", ctx.out("z.mat"))
    out.update(_status_outputs("reproduce", _fsl_status(ctx, "flirt", *rep, upstream_defects=REPRODUCE)))  # fmt: skip
    return out


@case("cli.fsl.convert_xfm", covers=("cli:fsl convert_xfm",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl convert_xfm`` (the clean-room original, ``specs/flirt.md`` §10):
    ``-fixscaleskew``, ``-concat`` and ``-inverse`` with ``-v``, the usage."""
    a, b = ctx.dir / "a.mat", ctx.dir / "b.mat"
    a.write_text("1.05 0.02 -0.03 2\n-0.01 0.97 0.04 -3\n0.02 -0.05 1.1 1.5\n0 0 0 1\n")
    b.write_text("0.99 0.1 0 1\n-0.1 0.99 0.05 2\n0 -0.05 1.2 -3\n0 0 0 1\n")
    o = ctx.out("o.mat")
    stdout = _fsl(ctx, "convert_xfm", "-v", "-omat", o, "-fixscaleskew", str(b), "-concat", str(b), "-inverse", str(a))  # fmt: skip
    return {"matrix": File(o), "stdout": stdout, **_status_outputs("usage", _fsl_status(ctx, "convert_xfm"))}  # fmt: skip


@case("py.fsl.flirt", covers=("lx.fsl.flirt",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.flirt`` with the clean-room original on in-memory images: a 6-dof registration
    with its image, and ``apply_xfm``."""
    r = lx.fsl.flirt(anat2(), anat(), dof=6, implementation="clean-room")
    a = lx.fsl.flirt(anat2(), anat(), init=r.matrix, apply_xfm=True, interp="sinc", implementation="clean-room")  # fmt: skip
    assert r.image is not None and a.image is not None
    return {"matrix": r.matrix, "image": r.image.data, "applied": a.image.data}


@case("py.fsl.convert_xfm", covers=("lx.fsl.convert_xfm",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.convert_xfm`` with the clean-room original: the inverse of a concatenation."""
    a = np.array([[1.05, 0.02, -0.03, 2], [-0.01, 0.97, 0.04, -3], [0.02, -0.05, 1.1, 1.5], [0, 0, 0, 1]])  # fmt: skip
    b = np.array([[0.99, 0.1, 0, 1], [-0.1, 0.99, 0.05, 2], [0, -0.05, 1.2, -3], [0, 0, 0, 1]])
    return {"matrix": lx.fsl.convert_xfm(a, concat=b, inverse=True, implementation="clean-room")}


_AFFINE = "1.05 0.02 -0.03 2\n-0.01 0.97 0.04 -3\n0.02 -0.05 1.1 1.5\n0 0 0 1\n"
_REFLECTION = "-1.1 0.1 0 3\n0.05 0.9 0.2 -1\n0 -0.1 1.2 2\n0 0 0 1\n"
_COORDS = "10 20 30\n0 0 0\n-5.5 3.25 7\n"


def _mat(text: str) -> np.ndarray:
    """A matrix written as text, as an array."""
    return np.array([[float(v) for v in line.split()] for line in text.splitlines()])


def _flirt_files(ctx: Context) -> tuple[str, str, str]:
    """An affine matrix, a reflection and three coordinates, in the case's directory."""
    a, f, c = ctx.dir / "a.mat", ctx.dir / "f.mat", ctx.dir / "coords.txt"
    a.write_text(_AFFINE)
    f.write_text(_REFLECTION)
    c.write_text(_COORDS)
    return str(a), str(f), str(c)


@case("cli.fsl.avscale", covers=("cli:fsl avscale",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl avscale`` (the clean-room original, ``specs/flirt.md`` §15.1):
    ``--allparams`` about a volume's centre of gravity, ``--inverteddies`` of a reflection (its
    half transforms of the matrix made proper), the usage."""
    a, f, _ = _flirt_files(ctx)
    return {
        "allparams": _fsl(ctx, "avscale", "--allparams", a, ctx.file("anat.nii")),
        "eddies": _fsl(ctx, "avscale", "--inverteddies", f),
        **_status_outputs("usage", _fsl_status(ctx, "avscale")),
    }


@case("cli.fsl.img2imgcoord", covers=("cli:fsl img2imgcoord",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl img2imgcoord`` (§15.2) between an oblique image stored with a positive
    determinant (x reversed in memory) and another: voxels, and millimetres verbose (the sizes
    and the matrix, then fixed notation)."""
    a, _, c = _flirt_files(ctx)
    src, dest = ctx.file("anat.nii"), ctx.file("anat2.nii")
    return {
        "vox": _fsl(ctx, "img2imgcoord", "-src", src, "-dest", dest, "-xfm", a, c),
        "mm": _fsl(ctx, "img2imgcoord", "-src", src, "-dest", dest, "-xfm", a, "-mm", "-v", c),
    }


@case("cli.fsl.std2imgcoord", covers=("cli:fsl std2imgcoord",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl std2imgcoord`` (§15.2): millimetres verbose (the matrix's inverse as the
    linear-algebra library prints it), voxels, and without a standard image (its warning)."""
    a, _, c = _flirt_files(ctx)
    img, std = ctx.file("anat.nii"), ctx.file("anat2.nii")
    return {
        "mm": _fsl(ctx, "std2imgcoord", "-img", img, "-std", std, "-xfm", a, "-verbose", c),
        "vox": _fsl(ctx, "std2imgcoord", "-img", img, "-std", std, "-xfm", a, "-vox", c),
        **_status_outputs("nostd", _fsl_status(ctx, "std2imgcoord", "-img", img, c)),
    }


@case("cli.fsl.img2stdcoord", covers=("cli:fsl img2stdcoord",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl img2stdcoord`` (§15.2): voxels, millimetres verbose, and an unknown
    option's message."""
    a, _, c = _flirt_files(ctx)
    img, std = ctx.file("anat.nii"), ctx.file("anat2.nii")
    return {
        "vox": _fsl(ctx, "img2stdcoord", "-img", img, "-std", std, "-xfm", a, c),
        "mm": _fsl(ctx, "img2stdcoord", "-img", img, "-std", std, "-xfm", a, "-mm", "-verbose", c),
        **_status_outputs(
            "unknown", _fsl_status(ctx, "img2stdcoord", "-img", img, "-frob", "x", c)
        ),
    }


@case("cli.fsl.rmsdiff", covers=("cli:fsl rmsdiff",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl rmsdiff`` (§15.3): the RMS deviation over 80 mm about a volume's centre of
    gravity, the largest and RMS displacement over a mask, a matrix of low determinant."""
    a, f, _ = _flirt_files(ctx)
    small = ctx.dir / "small.mat"
    small.write_text("0.1 0 0 0\n0 0.5 0 0\n0 0 1 0\n0 0 0 1\n")
    vol = ctx.file("anat.nii")
    return {
        "rms": _fsl(ctx, "rmsdiff", a, f, vol),
        "mask": _fsl(ctx, "rmsdiff", a, f, vol, ctx.file("mask.nii")),
        **_status_outputs("low", _fsl_status(ctx, "rmsdiff", str(small), a, vol)),
    }


@case("cli.fsl.makerot", covers=("cli:fsl makerot",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl makerot`` (§15.4): an axis not of unit length through a centre (FSL-76:
    corrected by default, FSL's matrix with ``reproduce``), written with ``-o``; an axis of one
    value (FSL-77: refused by default)."""
    o = ctx.out("rot.mat")
    args = ("-t", "30", "-a", "1,2,3", "-c", "4,5,6")
    fix = _fsl(ctx, "makerot", *args)
    _fsl(ctx, "makerot", *args, "-o", o, upstream_defects=REPRODUCE)
    return {
        "fix": fix,
        "reproduce": File(o),
        **_status_outputs("short", _fsl_status(ctx, "makerot", "-t", "30", "-a", "5")),
    }


_POINTS = "10 20 30\n-12 5 40\n33 -7 12\n0 0 0\n25 25 -10\n-8 -30 22\n"
#: A schedule of FLIRT's language in the stand-in ``$FSLDIR`` (FAST's case needs the variable set;
#: pairreg no longer reads it: the original carries FSL's three schedules).
_PAIRREG_SCHEDULE = (
    "setscale 2 force\nsetrow UA 1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\n"
    "optimise 6 UA:1 0.0 0.0 0.0 0.0 0.0 0.0 0.0 rel 2\nsort U\n"
)


def _fsldir(ctx: Context) -> str:
    """A directory standing for ``$FSLDIR`` (with three schedule files, as before)."""
    d = ctx.dir / "fsl" / "etc" / "flirtsch"
    d.mkdir(parents=True, exist_ok=True)
    for k in (1, 2, 3):
        (d / f"pairreg{k}.sch").write_text(_PAIRREG_SCHEDULE)
    return os.fspath(ctx.dir / "fsl")


def _points(ctx: Context) -> tuple[str, str]:
    """Six points and their images under ``_AFFINE`` (plain arithmetic), as pointflirt reads
    them."""
    m = _mat(_AFFINE)
    rows = [[float(v) for v in line.split()] for line in _POINTS.splitlines()]
    mapped = [
        [m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3] for i in range(3)] for p in rows
    ]
    a, b = ctx.dir / "in.txt", ctx.dir / "ref.txt"
    a.write_text(_POINTS)
    b.write_text("".join(" ".join(repr(float(v)) for v in r) + "\n" for r in mapped))
    return str(a), str(b)


#: An affine matrix whose avscale report glibc's ``atan2f``, ``sinf`` and ``cosf`` change in a
#: printed digit (found by runs of both modes).
_AVSCALE_GLIBC = (
    "0.715118 -0.076689 -0.281790 -6.231573\n-0.226265 1.280289 0.094656 3.611639\n"
    "-0.043068 0.014244 1.223686 7.347375\n0.000000 0.000000 0.000000 1.000000\n"
)


@case("cli.fsl.makerot.reproduce")
def _(ctx: Context) -> dict[str, Any]:
    """makerot and avscale with ``reproduce``: glibc 2.35's ``cosf``, ``sinf`` and ``atan2f``
    (``specs/flirt.md`` §12, §15.1, §15.4; GLIBC-07) where they and the correctly rounded
    functions print other digits: a rotation about a unit axis (makerot), a matrix's
    parameters (avscale); the default names GLIBC-07 exactly there."""
    m = ctx.dir / "glibc.mat"
    m.write_text(_AVSCALE_GLIBC)
    rot = ("-t", "20.7", "-a", "0,0,1", "-c", "4,5,6")
    return {
        "makerot": _fsl(ctx, "makerot", *rot, upstream_defects=REPRODUCE),
        "avscale": _fsl(ctx, "avscale", "--allparams", str(m), upstream_defects=REPRODUCE),
        **_status_outputs("makerot_fix", _fsl_status(ctx, "makerot", *rot)),
        **_status_outputs("avscale_fix", _fsl_status(ctx, "avscale", "--allparams", str(m))),
    }


@case("cli.fsl.midtrans", covers=("cli:fsl midtrans",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl midtrans`` (§15.5): three transforms about a template's centre of gravity,
    verbose (every stage), written with ``-o`` and ``--separate``; a non-square matrix (FSL-78:
    exit status 1 by default)."""
    a, f, _ = _flirt_files(ctx)
    b = ctx.dir / "b.mat"
    b.write_text("1.1 0.01 0.03 0.5\n0.02 0.92 -0.05 1\n-0.01 0.04 1.03 2.5\n0 0 0 1\n")
    r = ctx.dir / "r.mat"
    r.write_text("1 0 0 1\n0 1 0 2\n0 0 1 3\n")
    o, sep = ctx.out("mid.mat"), ctx.out("sep")
    stdout = _fsl(ctx, "midtrans", "-v", f"--template={ctx.file('anat.nii')}", f"--separate={sep}", "-o", o, a, f, str(b))  # fmt: skip
    return {
        "stdout": stdout,
        "mid": File(o),
        "sep1": File(f"{sep}0001.mat"),
        "sep3": File(f"{sep}0003.mat"),
        **_status_outputs("square", _fsl_status(ctx, "midtrans", a, str(r))),
    }


@case("cli.fsl.pointflirt", covers=("cli:fsl pointflirt",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl pointflirt`` (§15.6): six point pairs, verbose; in voxels of two images
    (``--vox``), written with ``-o``; different numbers of points (exit status 255)."""
    i, r = _points(ctx)
    o = ctx.out("aff.mat")
    _fsl(ctx, "pointflirt", "-i", i, "-r", r, "--vox", f"--invol={ctx.file('anat.nii')}", f"--refvol={ctx.file('anat2.nii')}", "-o", o)  # fmt: skip
    few = ctx.dir / "few.txt"
    few.write_text("1 2 3\n4 5 6\n7 8 10\n2 3 4\n")
    return {
        "verbose": _fsl(ctx, "pointflirt", "-v", "-i", i, "-r", r),
        "vox": File(o),
        **_status_outputs("count", _fsl_status(ctx, "pointflirt", "-i", i, "-r", str(few))),
    }


@case("cli.fsl.applyxfm4D", covers=("cli:fsl applyxfm4D",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl applyxfm4D`` (§15.7): a 4D series onto another grid with a matrix per
    volume (``MAT_0000n``, sinc), and one volume with ``-3D`` and the spline."""
    mats = ctx.dir / "mats"
    mats.mkdir(exist_ok=True)
    for k, text in enumerate((_AFFINE, _REFLECTION, _AFFINE, _REFLECTION)):
        (mats / f"MAT_0{k:04d}").write_text(text)
    a, _, _ = _flirt_files(ctx)
    o4, o3 = ctx.out("out4"), ctx.out("out3")
    stdout = _fsl(ctx, "applyxfm4D", ctx.file("bold.nii"), ctx.file("anat.nii"), o4, str(mats))
    _fsl(ctx, "applyxfm4D", ctx.file("anat2.nii"), ctx.file("anat.nii"), o3, a, "-3D", "-interp", "spline")  # fmt: skip
    return {
        "series": Nifti(f"{o4}.nii.gz"),
        # the matrix names as printed: Windows joins the directory with "\\", the program adds "/"
        "names": stdout.replace(os.fspath(ctx.dir), "<dir>").replace("\\", "/"),
        "volume": Nifti(f"{o3}.nii.gz"),
    }


@case("cli.fsl.pairreg", covers=("cli:fsl pairreg",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl pairreg`` (§15.8): three FLIRT runs and one ``convert_xfm -fixscaleskew``
    with FSL's three schedules, which the original carries (no ``$FSLDIR``); its usage."""
    o = ctx.out("pair.mat")
    b1, b2 = ctx.file("anat.nii"), ctx.file("anat2.nii")
    _fsl(ctx, "pairreg", b1, b2, b1, b2, o, "-dof 6")
    return {"matrix": File(o), **_status_outputs("usage", _fsl_status(ctx, "pairreg", "a"))}


@case("cli.fsl.fslroi", covers=("cli:fsl fslroi",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl fslroi`` (``specs/standard_space_roi.md`` §3): a box reaching outside an
    oblique image (zeros there, the transforms moved to its corner), volumes of the scaled
    int16 series (float32), all ten numbers on the BOLD series; an invalid region (FSL-215:
    exit 1) and the usage."""
    a, series_in, b = ctx.file("anat.nii"), ctx.file("series.nii"), ctx.file("bold.nii")
    o1, o2, o3 = ctx.out("box"), ctx.out("volumes"), ctx.out("both")
    _fsl(ctx, "fslroi", a, o1, "-2", "10", "3", "-1", "0", "5")
    _fsl(ctx, "fslroi", series_in, o2, "1", "2")
    _fsl(ctx, "fslroi", b, o3, "1", "5", "0", "4", "1", "-1", "2", "-1")
    return {
        "box": Nifti(f"{o1}.nii.gz"),
        "volumes": Nifti(f"{o2}.nii.gz"),
        "both": Nifti(f"{o3}.nii.gz"),
        **_status_outputs("invalid", _fsl_status(ctx, "fslroi", a, ctx.out("bad"), "0", "0")),
        **_status_outputs("usage", _fsl_status(ctx, "fslroi", a)),
    }


@case("cli.fsl.standard_space_roi", covers=("cli:fsl standard_space_roi",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl standard_space_roi`` (``specs/standard_space_roi.md`` §2): one image
    registered to the other as its reference (``-ssref``, FLIRT's ``-dof 6``), the field of
    view's mask and cut with ``-d``'s files; ``-b`` refused when FSL's standard images are found
    nowhere (``LARMORX_FSL_DATA`` an empty directory, the only place searched); the usage (which
    names ``$FSLDIR``'s standard image: ``FSLDIR`` and ``LARMORX_NC_BIN`` are unset for the case, as
    in CI)."""
    hidden = {k: os.environ.pop(k) for k in ("FSLDIR", "LARMORX_NC_BIN") if k in os.environ}
    try:
        return _standard_space_roi_case(ctx)
    finally:
        os.environ.update(hidden)


def _standard_space_roi_case(ctx: Context) -> dict[str, Any]:
    a, a2 = ctx.file("anat.nii"), ctx.file("anat2.nii")
    out = ctx.out("roi")
    _fsl(ctx, "standard_space_roi", a2, out, "-ssref", a, "-d", "-dof", "6")
    empty = ctx.dir / "no-fsl-data"
    empty.mkdir(exist_ok=True)
    saved = os.environ.get("LARMORX_FSL_DATA")
    os.environ["LARMORX_FSL_DATA"] = os.fspath(empty)
    try:
        refused = _fsl_status(ctx, "standard_space_roi", a2, ctx.out("b"), "-b")
    finally:
        if saved is None:
            os.environ.pop("LARMORX_FSL_DATA", None)
        else:
            os.environ["LARMORX_FSL_DATA"] = saved
    names = ("", "_tmp_to_std", "_tmp_standard_mask", "_tmp_standard_mask_to_in", "_tmp_masked")
    # a temporary directory with a blank adds FSL-211's notice (the script would split the
    # names into words): left out, so the case holds wherever the run's directory is
    notice = "larmorx: upstream defect FSL-211 (standard_space_roi) "
    stderr = "".join(
        line for line in refused[2].splitlines(keepends=True) if not line.startswith(notice)
    )
    return {
        **{f"roi{n}": Nifti(f"{out}{n}.nii.gz") for n in names},
        "matrix": File(f"{out}_tmp_to_std.mat"),
        "inverse": File(f"{out}_tmp_to_std_inv.mat"),
        **_status_outputs("no-data", (refused[0], refused[1], stderr.replace("\\", "/"))),
        **_status_outputs("usage", _fsl_status(ctx, "standard_space_roi", a)),
    }


@case("cli.fetch")
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fetch`` (the files from outside, ``docs/api/fetch.md``) without a network
    (``LARMORX_OFFLINE``): ``fsl-standard <package>`` with a file that is not FSL's package,
    refused by its size before anything is kept; the list of what there is; a family that cannot be
    had without a network; the check; a word that names nothing; the usage."""
    bad = ctx.dir / "not-the-package.tar.bz2"
    bad.write_bytes(b"not FSL's package")
    d = os.fspath(ctx.dir)

    def run(*args: str) -> tuple[int, str, str]:
        code, *texts = _core.cli_main(["larmorx", "fetch", *args], [], "clean-room")
        out, err = (t.replace(d, "<dir>").replace("\\", "/") for t in texts)
        return code, out, err

    with _offline_cache(ctx):
        return {
            **_status_outputs("refused", run("fsl-standard", os.fspath(bad))),
            **_status_outputs("list", run()),
            **_status_outputs("offline", run("freesurfer")),
            **_status_outputs("check", run("--check", "surface")),
            **_status_outputs("unknown", run("nosuch")),
            **_status_outputs("usage", run("--help")),
            "files": files_under(d),
        }


@contextlib.contextmanager
def _offline_cache(ctx: Context) -> Iterator[Path]:
    """An empty data cache, no installed original, and no downloads."""
    saved = dict(os.environ)
    for name in ("FREESURFER_HOME", "FSLDIR", "TEMPLATEFLOW_HOME", "LARMORX_FSL_DATA_PACKAGE"):
        os.environ.pop(name, None)
    os.environ["LARMORX_DATA_DIR"] = os.fspath(ctx.dir / "cache")
    os.environ["LARMORX_OFFLINE"] = "1"
    try:
        yield ctx.dir / "cache"
    finally:
        os.environ.clear()
        os.environ.update(saved)


@case("py.assets", covers=("lx.assets", "lx.fetch"))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.assets`` in an empty data cache, and ``lx.fetch`` of FSL's images from a file that is not
    FSL's package."""
    bad = ctx.dir / "not-the-package"
    bad.write_bytes(b"not FSL's package")
    with _offline_cache(ctx) as cache:
        sets = [
            (
                *(a.name, a.family, a.description, a.owner, a.licence, a.files, a.size, a.download),
                *(a.present, a.folder.relative_to(cache).as_posix(), a.installed),
            )
            for a in lx.assets()
        ]
        try:
            refused = str(lx.fetch("fsl", fsl_package=bad, quiet=True))
        except lx.FetchError as e:
            refused = str(e).replace(os.fspath(bad), "<package>")
    return {"sets": repr(sets), "refused": refused}


@case("cli.fsl.extracttxt", covers=("cli:fsl extracttxt",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl extracttxt`` (§15.8): two lines from two after the first match of a regular
    expression; signed words read by dc; a range starting before line 1 (sed's option error)."""
    t = ctx.dir / "t.txt"
    # "\n" on every platform: extracttxt passes a line through whole, "\r" included
    t.write_text(
        "".join(f"line {k} value {k * 3}\n" for k in range(1, 13)), encoding="utf-8", newline="\n"
    )
    return {
        "lines": _fsl(ctx, "extracttxt", "^line.[5-6]", str(t), "2", "2"),
        **_status_outputs("signed", _fsl_status(ctx, "extracttxt", "e.4", str(t), "-0", "+2")),
        **_status_outputs("sed", _fsl_status(ctx, "extracttxt", "e.2", str(t), "3", "-4")),
    }


@case("cli.fsl.aff2rigid", covers=("cli:fsl aff2rigid",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl aff2rigid`` (§15.8): the rigid matrix of an affine one (FSL-81's
    correction, by default); FSL 6.0.7.23's traceback with ``reproduce``."""
    a, _, _ = _flirt_files(ctx)
    o = ctx.out("rigid.mat")
    _fsl(ctx, "aff2rigid", a, o)
    return {
        "matrix": File(o),
        **_status_outputs(
            "reproduce", _fsl_status(ctx, "aff2rigid", a, o + "2", upstream_defects=REPRODUCE)
        ),
    }


@case("py.fsl.avscale", covers=("lx.fsl.avscale",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.avscale`` with the clean-room original: every parameter about a volume's centre."""
    m = _mat(_AFFINE)
    r = lx.fsl.avscale(m, anat(), all_params=True, implementation="clean-room")
    return {
        "rt": r.rotation_translation,
        "params": np.r_[r.rotations, r.translations, r.scales, r.skews],
        "forward": r.forward_half,
        "backward": r.backward_half,
    }


@case("py.fsl.img2imgcoord", covers=("lx.fsl.img2imgcoord",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.img2imgcoord`` with the clean-room original, in voxels."""
    m = _mat(_AFFINE)
    pts = [[10, 20, 30], [0, 0, 0], [-5.5, 3.25, 7]]
    return {"coords": lx.fsl.img2imgcoord(pts, anat(), anat2(), xfm=m, implementation="clean-room")}


@case("py.fsl.std2imgcoord", covers=("lx.fsl.std2imgcoord",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.std2imgcoord`` with the clean-room original, in millimetres."""
    m = _mat(_AFFINE)
    pts = [[10, 20, 30], [0, 0, 0], [-5.5, 3.25, 7]]
    return {"coords": lx.fsl.std2imgcoord(pts, anat(), anat2(), xfm=m, implementation="clean-room")}


@case("py.fsl.img2stdcoord", covers=("lx.fsl.img2stdcoord",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.img2stdcoord`` with the clean-room original, from millimetres."""
    m = _mat(_AFFINE)
    pts = [[10, 20, 30], [0, 0, 0], [-5.5, 3.25, 7]]
    return {
        "coords": lx.fsl.img2stdcoord(
            pts, anat(), anat2(), xfm=m, mm=True, implementation="clean-room"
        )
    }


@case("py.fsl.rmsdiff", covers=("lx.fsl.rmsdiff",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.rmsdiff`` with the clean-room original: about a volume's centre, over a mask."""
    a = _mat(_AFFINE)
    b = _mat(_REFLECTION)
    return {
        "rms": lx.fsl.rmsdiff(a, b, anat(), implementation="clean-room"),
        "mask": np.array(lx.fsl.rmsdiff(a, b, anat(), mask(), implementation="clean-room")),
    }


@case("py.fsl.makerot", covers=("lx.fsl.makerot",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.makerot`` with the clean-room original: about an axis through a centre (the axis
    divided by its length, FSL-76's correction, named in a warning)."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        m = lx.fsl.makerot(30, axis=(1, 2, 3), centre=(4, 5, 6), implementation="clean-room")
    return {"matrix": m}


@case("py.fsl.midtrans", covers=("lx.fsl.midtrans",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.midtrans`` with the clean-room original: two transforms about the MNI origin."""
    m = lx.fsl.midtrans([_mat(_AFFINE), _mat(_REFLECTION)], implementation="clean-room")
    return {"matrix": m}


@case("py.fsl.pointflirt", covers=("lx.fsl.pointflirt",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.pointflirt`` with the clean-room original: six point pairs in millimetres."""
    i, r = _points(ctx)
    return {"matrix": lx.fsl.pointflirt(i, r, implementation="clean-room")}


@case("py.fsl.applyxfm4d", covers=("lx.fsl.applyxfm4d",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.applyxfm4d`` with the clean-room original: a series through one matrix,
    trilinear."""
    a, _, _ = _flirt_files(ctx)
    out = lx.fsl.applyxfm4d(ctx.file("bold.nii"), ctx.file("anat.nii"), ctx.out("o.nii.gz"), a, single_matrix=True, interp="trilinear", implementation="clean-room")  # fmt: skip
    return {"series": Nifti(out)}


@case("py.fsl.pairreg", covers=("lx.fsl.pairreg",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.pairreg`` with the clean-room original and FSL's schedules it carries."""
    b1, b2 = ctx.file("anat.nii"), ctx.file("anat2.nii")
    m = lx.fsl.pairreg(b1, b2, b1, b2, flirt_args=["-dof", "6"], implementation="clean-room")
    return {"matrix": m}


@case("py.fsl.fslroi", covers=("lx.fsl.fslroi",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.fslroi`` with the clean-room original: a box of an in-memory image (an axis not
    given whole) and two volumes of the BOLD series."""
    box = lx.fsl.fslroi(anat(), x=(2, 10), z=(1, -1), implementation="clean-room")
    vols = lx.fsl.fslroi(ctx.file("bold.nii"), t=(1, 2), implementation="clean-room")
    return {"box": box.data, "box_affine": box.affine, "volumes": vols.data}


@case("py.fsl.standard_space_roi", covers=("lx.fsl.standard_space_roi",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.standard_space_roi`` with the clean-room original: an image registered to
    another as its reference (FLIRT's ``-dof 6``), masked and cut by the field of view."""
    r = lx.fsl.standard_space_roi(
        anat2(), reference=anat(), flirt_args=["-dof", "6"], implementation="clean-room"
    )
    return {"image": r.image.data, "to_standard": r.to_standard, "from_standard": r.from_standard}


@case("py.fsl.extracttxt", covers=("lx.fsl.extracttxt",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.extracttxt`` with the clean-room original: three lines from the first match."""
    t = ctx.dir / "t.txt"
    # "\n" on every platform: extracttxt passes a line through whole, "\r" included
    t.write_text(
        "".join(f"line {k} value {k * 3}\n" for k in range(1, 13)), encoding="utf-8", newline="\n"
    )
    return {"lines": lx.fsl.extracttxt("e.4", t, 3, implementation="clean-room")}


@case("py.fsl.aff2rigid", covers=("lx.fsl.aff2rigid",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.aff2rigid`` with the clean-room original (FSL-81's correction, named in a
    warning)."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        m = lx.fsl.aff2rigid(_mat(_AFFINE), implementation="clean-room")
    return {"matrix": m}


@case("py.fsl.bet", covers=("lx.fsl.bet",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.bet`` with the clean-room original on an in-memory image: every output, and the
    robust variation."""
    r = lx.fsl.bet(anat(), mask=True, outline=True, skull=True, mesh=True, frac=0.4, implementation="clean-room")  # fmt: skip
    rob = lx.fsl.bet(anat(), variation="robust", mask=True, implementation="clean-room")
    assert r.mesh is not None
    return {
        "brain": r.brain.data,
        "mask": r.mask.data,
        "outline": r.outline.data,
        "skull": r.skull.data,
        "vertices": r.mesh.vertices,
        "triangles": r.mesh.triangles,
        "robust_mask": rob.mask.data,
    }


def _fast(ctx: Context, *argv: str, upstream_defects: str = "fix") -> str:
    """``larmorx fsl fast <argv...>`` (the clean-room original, ``specs/fast.md``); its standard
    output with the case's directory replaced."""
    return _fsl(ctx, "fast", *argv, upstream_defects=upstream_defects).replace(
        os.fspath(ctx.dir), "<dir>"
    )


def _fast_outputs(ctx: Context, base: str) -> dict[str, Any]:
    """Every image FAST wrote under ``<dir>/<base>`` (their names are the keys, so the set of
    files written is checked too)."""
    return {p.name: Nifti(os.fspath(p)) for p in sorted(ctx.dir.glob(f"{base}_*.nii.gz"))}


def _fast_input(ctx: Context, name: str, to: str) -> str:
    """An input copied into the case's directory (FAST writes its outputs beside its input)."""
    dst = ctx.dir / to
    shutil.copy(ctx.file(name), dst)
    return os.fspath(dst)


@case("cli.fsl.fast", covers=("cli:fsl fast",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl fast``: fMRIPrep's call (``-I 0 -N -p -g -S 1``: no bias field, the member
    probabilities, one binary image per class) on a three-tissue brain, every output named after
    the input; the partial volumes' likelihoods go through the batched ``exp``
    (``larmorx_core::math::exp_in_place``: AVX2 and FMA on Linux x64, the baseline path on
    aarch64); the usage text and exit status without arguments."""
    t1 = _fast_input(ctx, "tissue_brain.nii", "t1.nii")
    _fast(ctx, "-I", "0", "-N", "-p", "-g", "-S", "1", t1)
    return {**_fast_outputs(ctx, "t1"), **_status_outputs("usage", _fsl_status(ctx, "fast"))}


@case("cli.fsl.fast.bias")
def _(ctx: Context) -> dict[str, Any]:
    """The default segmentation (the bias field's iterations, the MRF's random restarts) with
    the restored image, the bias field, ``-o`` and the verbose messages."""
    t1 = _fast_input(ctx, "tissue_brain.nii", "t1.nii")
    stdout = _fast(ctx, "-t", "1", "-n", "3", "-B", "-b", "-v", "-o", ctx.out("seg"), t1)
    return {**_fast_outputs(ctx, "seg"), "stdout": stdout}


@case("cli.fsl.fast.multi")
def _(ctx: Context) -> dict[str, Any]:
    """Two channels (``-S 2``, channel 1 last): the multi-channel segmentation with its
    covariances, bias fields, member probabilities and partial volumes (the batched ``exp``)."""
    t2 = _fast_input(ctx, "tissue_brain2.nii", "t2.nii")
    t1 = _fast_input(ctx, "tissue_brain.nii", "t1.nii")
    _fast(ctx, "-S", "2", "-B", "-b", "-p", "-o", ctx.out("seg"), t2, t1)
    return _fast_outputs(ctx, "seg")


@case("cli.fsl.fast.priors")
def _(ctx: Context) -> dict[str, Any]:
    """Priors: three named with ``-A``, registered by FLIRT's clean-room original in the same
    process with ``-a``'s matrix (the identity), used throughout with ``-P``; the registered
    priors written as ``<out>_{csf,gm,wm}_stdspace``."""
    t1 = _fast_input(ctx, "tissue_brain.nii", "t1.nii")
    priors = [ctx.file(f"tissue_prior0{c}.nii") for c in (1, 2, 3)]
    _fast(ctx, "-a", ctx.file("identity.mat"), "-A", *priors, "-P", "-o", ctx.out("seg"), t1)
    return _fast_outputs(ctx, "seg")


@case("cli.fsl.fast.reproduce")
def _(ctx: Context) -> dict[str, Any]:
    """FSL's defects reproduced: a maximum of 2^24 left out of the mask (FSL-103), against the
    default, which keeps it and names the correction; the default's refusal of a NaN
    smoothness (FSL-99)."""
    t1 = _fast_input(ctx, "tissue_brain_bright.nii", "t1.nii")
    # FSLDIR unset (CI's runners) is FSL-100: FAST reproduced aborts, the default names its
    # correction; a stand-in keeps the case about FSL-103 and FSL-99 on every machine
    saved = os.environ.get("FSLDIR")
    os.environ["FSLDIR"] = _fsldir(ctx)
    try:
        _fast(ctx, "-N", "--nopve", "-o", ctx.out("rep"), t1, upstream_defects=REPRODUCE)
        fix = _fsl_status(ctx, "fast", "-N", "--nopve", "-o", ctx.out("fix"), t1)
        nan = _fsl_status(ctx, "fast", "-H", "nan", "-o", ctx.out("nan"), t1)
    finally:
        if saved is None:
            os.environ.pop("FSLDIR", None)
        else:
            os.environ["FSLDIR"] = saved
    return {
        **_fast_outputs(ctx, "rep"),
        **_fast_outputs(ctx, "fix"),
        **_status_outputs("fix", fix),
        **_status_outputs("nan", nan),
    }


@case("py.fsl.fast", covers=("lx.fsl.fast",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.fast`` with the clean-room original on in-memory images: every output of one
    channel; a single slice (the 2D neighbourhood and kernels)."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # FSL-96's correction (-p's maps outside the mask: 0)
        r = lx.fsl.fast(tissue_brain(), segments=True, probabilities=True, restored=True, bias_field=True, implementation="clean-room")  # fmt: skip
    flat = lx.fsl.fast(plane(), n_classes=2, implementation="clean-room")
    assert r.segments and r.probabilities and r.partial_volumes and r.restored and r.bias_fields
    assert flat.partial_volumes is not None
    return {
        "seg": r.segmentation.data,
        **{f"seg_{i}": im.data for i, im in enumerate(r.segments)},
        **{f"prob_{i}": im.data for i, im in enumerate(r.probabilities)},
        **{f"pve_{i}": im.data for i, im in enumerate(r.partial_volumes)},
        "restore": r.restored[0].data,
        "bias": r.bias_fields[0].data,
        "plane_seg": flat.segmentation.data,
        **{f"plane_pve_{i}": im.data for i, im in enumerate(flat.partial_volumes)},
    }


#: topup's quick estimation: two levels (Levenberg-Marquardt with the movements, then the scaled
#: conjugate gradients), bending energy, cubic splines, the images scaled.
_TOPUP_CONFIG = (
    "# two quick levels\n--warpres=20,16\n--subsamp=2,1\n--fwhm=8,4\n--miter=3,2\n"
    "--lambda=0.005,0.0005\n--ssqlambda=1\n--regmod=bending_energy\n--estmov=1,0\n--minmet=0,1\n"
    "--splineorder=3\n--numprec=double\n--interp=spline\n--scale=1\n"
)
#: The pair's phase encodings (+y, -y) and read-out times.
_TOPUP_ACQ = "0 1 0 0.05\n0 -1 0 0.05\n"


def _topup_files(ctx: Context) -> None:
    """topup's and applytopup's inputs in the case's directory, by their bare names (topup's
    log records its options as given, so the calls name them relative to the directory)."""
    for name in ("blip_pair.nii", "blip_up.nii", "blip_down.nii", "blip_series.nii"):
        shutil.copy(ctx.file(name), ctx.dir / name)
    (ctx.dir / "acq.txt").write_text(_TOPUP_ACQ, encoding="utf-8", newline="\n")
    (ctx.dir / "quick.cnf").write_text(_TOPUP_CONFIG, encoding="utf-8", newline="\n")


def _in_dir(ctx: Context, call: Callable[[], Any]) -> Any:
    """``call()`` with the case's directory as the working directory."""
    here = os.getcwd()
    os.chdir(ctx.dir)
    try:
        return call()
    finally:
        os.chdir(here)


def _topup(ctx: Context, tool: str, *argv: str, upstream_defects: str = "fix") -> str:
    """``larmorx fsl <tool> <argv...>`` (topup's or applytopup's clean-room original) in the
    case's directory; its standard output."""
    return _in_dir(ctx, lambda: _fsl(ctx, tool, *argv, upstream_defects=upstream_defects))


def _written(ctx: Context, *bases: str) -> dict[str, Any]:
    """Every file written under the names ``<base>*`` (NIfTI images by header and data, the
    others by bytes; the names are the keys, so the set of files written is checked too)."""
    out: dict[str, Any] = {}
    for base in bases:
        for p in sorted(ctx.dir.glob(f"{base}*")):
            out[p.name] = Nifti(os.fspath(p)) if ".nii" in p.name else File(os.fspath(p))
    return out


@case("cli.fsl.topup", covers=("cli:fsl topup",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl topup`` as fMRIPrep calls it (a configuration file and every output:
    ``--iout``, ``--fout``, ``--jacout``, ``--logout``, ``--rbmout``, ``--dfout``) with two quick
    levels: the subsampled level's Levenberg-Marquardt with the movements, the full level's
    scaled conjugate gradients, the refit between them; the usage text and exit status without
    arguments."""
    _topup_files(ctx)
    _topup(ctx, "topup", "--imain=blip_pair.nii", "--datain=acq.txt", "--config=quick.cnf", "--out=tu", "--iout=corrected", "--fout=field", "--jacout=jac", "--logout=tu.log", "--rbmout=xfm", "--dfout=warpfield")  # fmt: skip
    usage = _in_dir(ctx, lambda: _fsl_status(ctx, "topup"))
    return {
        **_written(ctx, "tu", "corrected", "field", "jac", "xfm", "warpfield"),
        **_status_outputs("usage", usage),
    }


@case("cli.fsl.topup.options")
def _(ctx: Context) -> dict[str, Any]:
    """topup's other paths: the membrane energy, quadratic splines, single precision, trilinear
    interpolation, no regridding, ``--acqp``, ``--featout`` and ``-v``'s costs; reproduced
    (FSL-117: Levenberg-Marquardt's Hessian of the membrane energy in FSL's units) and by default
    (the corrected Hessian, named on standard error)."""
    _topup_files(ctx)
    words = ["--imain=blip_pair.nii", "--acqp=acq.txt", "--warpres=16", "--fwhm=4", "--miter=2",
             "--lambda=0.01", "--ssqlambda=0", "--regmod=membrane_energy", "--splineorder=2",
             "--numprec=float", "--interp=linear", "--regrid=0", "--scale=0", "-v"]  # fmt: skip
    rep = _topup(ctx, "topup", *words, "--out=rep", "--featout=repfeat", "--fout=repfield", upstream_defects=REPRODUCE)  # fmt: skip
    fix = _in_dir(ctx, lambda: _fsl_status(ctx, "topup", *words, "--out=fix", "--fout=fixfield"))
    return {
        **_written(ctx, "rep", "fix"),
        "reproduce:stdout": rep,
        **_status_outputs("fix", fix),
    }


@case("cli.fsl.topup.own-settings")
def _(ctx: Context) -> dict[str, Any]:
    """larmorx's own settings of FSL's six configurations (clean-room, ``specs/topup.md`` §2.5),
    found by name with no FSL installation (``FSLDIR`` a folder without them): each one's log of
    the settings in force (``--debug=9`` stops the run after the log is written), and the full
    estimation of ``test_acqp``, with the field and corrected images its settings name."""
    _topup_files(ctx)
    saved = dict(os.environ)
    os.environ["FSLDIR"] = os.fspath(ctx.dir)
    out: dict[str, Any] = {}
    try:
        for name in ("b02b0", "b02b0_1", "b02b0_2", "b02b0_4", "b02b0_7T", "test_acqp"):
            status = _in_dir(ctx, lambda n=name: _fsl_status(ctx, "topup", "--imain=blip_pair.nii", "--datain=acq.txt", f"--config={n}", f"--out={n}", f"--logout={n}.log", "--debug=9"))  # fmt: skip
            out[f"{name}:status"] = status[0]
            out[f"{name}.log"] = File(os.fspath(ctx.dir / f"{name}.log"))
        _topup(ctx, "topup", "--imain=blip_pair.nii", "--datain=acq.txt", "--config=test_acqp.cnf", "--out=ta")  # fmt: skip
    finally:
        os.environ.clear()
        os.environ.update(saved)
    return {**out, **_written(ctx, "ta", "field_test", "iout_test")}


def _topup_quick(ctx: Context) -> None:
    """A one-level topup of the pair (``tu_fieldcoef``, ``tu_movpar.txt``) for applytopup."""
    _topup_files(ctx)
    _topup(ctx, "topup", "--imain=blip_pair.nii", "--datain=acq.txt", "--out=tu", "--warpres=20", "--subsamp=2", "--fwhm=8", "--miter=3", "--lambda=0.005")  # fmt: skip


@case("cli.fsl.applytopup", covers=("cli:fsl applytopup",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl applytopup``: the least-squares restoration of the pair (the default
    method, long names), the Jacobian modulation of one image with trilinear interpolation into
    shorts (short names), and of a 4D series with splines, reproduced (FSL-132: FSL's first
    volume trilinear) and by default; the usage text and exit status without arguments."""
    _topup_quick(ctx)
    at = ("--datain=acq.txt", "--topup=tu")
    _topup(ctx, "applytopup", "--imain=blip_up.nii,blip_down.nii", "--inindex=1,2", *at, "--out=lsr")  # fmt: skip
    _topup(ctx, "applytopup", "-i", "blip_up.nii", "-x", "1", "-a", "acq.txt", "-t", "tu", "-o", "jac", "-m", "jac", "-n", "trilinear", "-d", "short", "-v")  # fmt: skip
    _topup(ctx, "applytopup", "--imain=blip_series.nii", "--inindex=1", *at, "--method=jac", "--out=rep", upstream_defects=REPRODUCE)  # fmt: skip
    fix = _in_dir(ctx, lambda: _fsl_status(ctx, "applytopup", "--imain=blip_series.nii", "--inindex=1", *at, "--method=jac", "--out=fix"))  # fmt: skip
    usage = _in_dir(ctx, lambda: _fsl_status(ctx, "applytopup"))
    return {
        **_written(ctx, "lsr", "jac", "rep", "fix"),
        **_status_outputs("fix", fix),
        **_status_outputs("usage", usage),
    }


@case("cli.fsl.applytopup.vb")
def _(ctx: Context) -> dict[str, Any]:
    """applytopup's variational-Bayes restorations of the pair: across each slice (``vb2D``),
    the volume (``vb3D``) and every volume (``vb4D``), their iterations on standard output."""
    _topup_quick(ctx)
    out: dict[str, Any] = {}
    for method in ("vb2D", "vb3D", "vb4D"):
        o = method.lower()
        out[f"{o}:stdout"] = _topup(ctx, "applytopup", "--imain=blip_up.nii,blip_down.nii", "--inindex=1,2", "--datain=acq.txt", "--topup=tu", f"--method={method}", f"--out={o}")  # fmt: skip
        out.update(_written(ctx, o))
    return out


@case("py.fsl.topup", covers=("lx.fsl.topup",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.topup`` with the clean-room original on an in-memory pair: one quick level, the
    field, the corrected images and their mean, the Jacobians and the matrices."""
    acq = [[0, 1, 0, 0.05], [0, -1, 0, 0.05]]
    r = lx.fsl.topup(blip_pair(), acq, warpres=20, subsamp=2, fwhm=8, miter=3, lambda_=0.005, corrected=True, jacobians=True, rigid_body_matrices=True, implementation="clean-room")  # fmt: skip
    assert r.field and r.corrected and r.corrected_mean and r.jacobians and r.rigid_body_matrices
    return {
        "coefficients": r.coefficients.data,
        "movement_parameters": r.movement_parameters,
        "field": r.field.data,
        "corrected": r.corrected.data,
        "corrected_mean": r.corrected_mean.data,
        **{f"jac_{i}": im.data for i, im in enumerate(r.jacobians)},
        **{f"matrix_{i}": m for i, m in enumerate(r.rigid_body_matrices)},
        "stdout": r.stdout,
    }


@case("py.fsl.applytopup", covers=("lx.fsl.applytopup",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.applytopup`` with the clean-room original: the pair restored by least squares
    with ``lx.fsl.topup``'s result, and one image by Jacobian modulation."""
    acq = [[0, 1, 0, 0.05], [0, -1, 0, 0.05]]
    r = lx.fsl.topup(blip_pair(), acq, warpres=20, subsamp=2, fwhm=8, miter=3, lambda_=0.005, implementation="clean-room")  # fmt: skip
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # FSL-132's correction (the first volume's splines)
        lsr = lx.fsl.applytopup([blip("up"), blip("down")], acq, [1, 2], r, implementation="clean-room")  # fmt: skip
        jac = lx.fsl.applytopup(blip("up"), acq, [1], r, method="jac", implementation="clean-room")
    return {"lsr": lsr.corrected.data, "jac": jac.corrected.data}


@case("cli.fsl.flirt.analyze")
def _(ctx: Context) -> dict[str, Any]:
    """The ANALYZE reader shared by BET's, FLIRT's and FAST's originals (``bet::image``): a
    big-endian pair whose scale field FSL does not apply and whose voxel sizes' negative product
    FSL reads radiologically, through FLIRT's ``-applyxfm`` with the identity."""
    a = ctx.file("analyze_scaled.hdr")
    out = ctx.out("out")
    _flirt(ctx, "-in", a, "-ref", a, "-applyxfm", "-init", ctx.file("identity.mat"), "-out", out)
    return {"image": Nifti(f"{out}.nii.gz")}


# --- fslmaths and fslstats (the clean-room originals) ------------------------------------------


def _maths_files(ctx: Context) -> None:
    """fslmaths' and fslstats' inputs in the case's directory, by their bare names."""
    for name in ("anat.nii", "anat2.nii", "signed.nii", "mask.nii", "labels.nii", "bold.nii",
                 "anat_nan.nii", "bold_nan.nii", "tensor6.nii"):  # fmt: skip
        shutil.copy(ctx.file(name), ctx.dir / name)


def _maths(ctx: Context, *argv: str, upstream_defects: str = "fix") -> str:
    """``larmorx fsl fslmaths <argv...>`` (the clean-room original) in the case's directory, on
    one thread; its standard output."""
    return _in_dir(ctx, lambda: _fsl(ctx, "fslmaths", *argv, upstream_defects=upstream_defects))


def _maths_status(ctx: Context, tool: str, *argv: str, upstream_defects: str = "fix"):
    return _in_dir(ctx, lambda: _fsl_status(ctx, tool, *argv, upstream_defects=upstream_defects))


@case("cli.fsl.fslmaths", covers=("cli:fsl fslmaths",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl fslmaths``: fMRIPrep's mask product; the voxelwise functions whose NaN
    and infinities come from numbers (the square root and logarithm of negative values, 0 / 0
    and x / 0, inf - inf and 0 * inf) in single and double precision; thresholds by value
    and robust range, the binarisations, the hole filling and the index; the computing and
    output types (``-dt``, ``-odt`` char, short, int), ``-seed`` with ``-rand`` and ``-randn``,
    ``-grid``, ``-save`` and ``-restart``; FSL-151's conversion of values beyond char (the
    infinities, the NaN) reproduced and corrected; the usage text and an unknown operation."""
    _maths_files(ctx)
    m = _maths
    m(ctx, "mask.nii", "-mul", "mask.nii", "mul")
    m(ctx, "signed.nii", "-sqrt", "sqrt")
    m(ctx, "signed.nii", "-log", "log")
    m(ctx, "signed.nii", "-div", "0", "div0")
    # NaN made from numbers: inf - inf, 0 * inf (x86-64's default NaN on every platform)
    m(ctx, "anat_nan.nii", "-sub", "anat_nan.nii", "nan_sub")
    m(ctx, "anat_nan.nii", "-mul", "0", "nan_mul")
    m(ctx, "-dt", "double", "anat_nan.nii", "-mul", "0", "nan_dbl", "-odt", "double")
    m(ctx, "-dt", "double", "signed.nii", "-mul", "0.5", "-exp", "-sqrt", "-mul", "anat_nan.nii", "dbl", "-odt", "double")  # fmt: skip
    m(ctx, "anat.nii", "-thr", "100", "-uthr", "400", "-bin", "-fillh", "-mas", "mask.nii", "thr", "-odt", "char")  # fmt: skip
    m(ctx, "anat.nii", "-thrp", "20", "-uthrP", "90", "-binv", "-index", "idx", "-odt", "int")
    m(ctx, "signed.nii", "-recip", "-abs", "-nan", "-sqr", "-div", "anat2.nii", "rec", "-odt", "short")  # fmt: skip
    m(ctx, "anat.nii", "-seed", "7", "-rand", "-save", "rand", "-restart", "anat.nii", "-seed", "9", "-randn", "-grid", "50", "4", "randn")  # fmt: skip
    m(ctx, "anat_nan.nii", "-nanm", "-add", "anat_nan.nii", "-sub", "1", "-rem", "7", "-max", "signed.nii", "-min", "300", "-range", "rng")  # fmt: skip
    rep = _maths_status(ctx, "fslmaths", "anat_nan.nii", "-mul", "1000", "conv_rep", "-odt", "char", upstream_defects=REPRODUCE)  # fmt: skip
    fix = _maths_status(ctx, "fslmaths", "anat_nan.nii", "-mul", "1000", "conv_fix", "-odt", "char")  # fmt: skip
    usage = _maths_status(ctx, "fslmaths")
    unknown = _maths_status(ctx, "fslmaths", "anat.nii", "-nonsense", "x")
    return {
        **_written(
            ctx,
            "mul",
            "sqrt",
            "log",
            "div0",
            "dbl",
            "thr",
            "idx",
            "rec",
            "rand",
            "randn",
            "rng",
            "conv_",
            "nan_",
        ),
        **_status_outputs("reproduce", rep),
        **_status_outputs("fix", fix),
        **_status_outputs("usage", usage),
        **_status_outputs("unknown", unknown),
    }


@case("cli.fsl.fslmaths.reproduce")
def _(ctx: Context) -> dict[str, Any]:
    """fslmaths with ``reproduce``: glibc 2.35's functions where ``specs/fslmaths.md`` names
    them (§7, §19, GLIBC-07; the default's are correctly rounded), on values where the two give
    other results: the double-precision ``-sin``, ``-cos``, ``-exp``, ``-log`` and ``-pow``,
    ``-s``'s single-precision Gaussian taps (``expf``) and ``-bptf``'s weights (``exp``); the
    default's notice, named exactly for a voxelwise function."""
    _maths_files(ctx)

    def m(*argv: str) -> None:
        _maths(ctx, *argv, upstream_defects=REPRODUCE)

    m("-dt", "double", "signed.nii", "-mul", "0.0371", "-sin", "g_sin", "-odt", "double")
    m("-dt", "double", "signed.nii", "-mul", "0.0731", "-cos", "g_cos", "-odt", "double")
    m("-dt", "double", "signed.nii", "-div", "11", "-exp", "g_exp", "-odt", "double")
    m("-dt", "double", "anat.nii", "-mul", "anat2.nii", "-add", "1", "-log", "g_log", "-odt", "double")  # fmt: skip
    m("-dt", "double", "anat.nii", "-div", "13", "-pow", "2.3", "g_pow", "-odt", "double")
    m("anat.nii", "-s", "3.95", "g_s")
    m("-dt", "double", "bold.nii", "-bptf", "1.73", "-1", "g_bptf", "-odt", "double")
    fix = _maths_status(ctx, "fslmaths", "-dt", "double", "signed.nii", "-mul", "0.0371", "-sin", "f_sin", "-odt", "double")  # fmt: skip
    return {**_written(ctx, "g_"), **_status_outputs("fix", fix)}


@case("cli.fsl.fslmaths.filters")
def _(ctx: Context) -> dict[str, Any]:
    """fslmaths' kernels and filters on an image holding NaN and infinities (their fast paths
    recompute NaN voxels by x86-64's rules): the separable Gaussian (``-s``) and box (``-fmean``
    after ``-kernel boxv``), the direct sums of a sphere (``-fmean``, ``-fmeanu``), the
    morphology (``-dilM``, ``-dilD``, ``-dilF``, ``-ero``, ``-eroF``, ``-dilall``, ``-fmedian``),
    a kernel image, the subsamplings, ``-edge``, ``-dog_edge``, ``-inm`` and ``-ing``, and an
    even kernel's off-centre warning."""
    _maths_files(ctx)
    m = _maths
    m(ctx, "anat_nan.nii", "-s", "2", "s2")
    m(ctx, "anat_nan.nii", "-kernel", "boxv", "3", "-fmean", "boxv")
    m(ctx, "anat_nan.nii", "-kernel", "sphere", "4", "-fmean", "sph_fmean")
    m(ctx, "anat_nan.nii", "-kernel", "sphere", "4", "-fmeanu", "sph_fmeanu")
    m(ctx, "anat.nii", "-kernel", "box", "5", "-dilM", "-dilD", "-dilF", "morph1")
    m(ctx, "anat_nan.nii", "-kernel", "3D", "-ero", "-eroF", "-fmedian", "morph2")
    m(ctx, "anat.nii", "-mas", "mask.nii", "-dilall", "dilall")
    m(ctx, "anat.nii", "-kernel", "gauss", "1.5", "-fmean", "gauss")
    m(ctx, "tensor6.nii", "-Tmean", "kern")
    m(ctx, "anat.nii", "-kernel", "file", "kern.nii.gz", "-fmeanu", "kfile")
    m(ctx, "anat_nan.nii", "-subsamp2", "sub")
    m(ctx, "anat.nii", "-subsamp2offc", "suboffc")
    m(ctx, "anat_nan.nii", "-edge", "edge")
    m(ctx, "anat.nii", "-dog_edge", "1", "2", "dog")
    m(ctx, "bold.nii", "-inm", "1000", "inm")
    m(ctx, "bold.nii", "-ing", "1000", "ing")
    even = _maths_status(ctx, "fslmaths", "anat.nii", "-kernel", "boxv3", "4", "3", "3", "-dilM", "even")  # fmt: skip
    return {
        **_written(
            ctx,
            "s2",
            "boxv",
            "sph_",
            "morph",
            "dilall",
            "gauss",
            "kern",
            "kfile",
            "sub",
            "edge",
            "dog",
            "inm",
            "ing",
            "even",
        ),
        **_status_outputs("even", even),
    }


@case("cli.fsl.fslmaths.series")
def _(ctx: Context) -> dict[str, Any]:
    """fslmaths on a series holding NaN and +inf: the reductions along T (``-Tmean``,
    ``-Tstd``, ``-Tmedian``, ``-Tperc``, ``-Tar1``, ``-Tmaxn``, ``-Tmax``, ``-Tmin``) and along X,
    Y, Z; ``-bptf`` (its blocks of voxels recompute NaN by x86-64's rules); ``-roi``; the
    statistical transforms (``-ztop`` of the infinities, ``-ptoz``, ``-rank``, ``-ranknorm``,
    ``-pval``, ``-pval0``, ``-cpval``); TFCE (``-tfce``, ``-tfceS``, ``-tfce_minT``,
    ``-tfce_delta``); ``-roc`` (its curve and printed line); ``-tensor_decomp`` (nine images)."""
    _maths_files(ctx)
    m = _maths
    for stat in ("mean", "std", "median", "ar1", "maxn", "max", "min"):
        m(ctx, "bold_nan.nii", f"-T{stat}", f"rt_{stat}")
    m(ctx, "bold_nan.nii", "-Tperc", "30", "rt_perc")
    m(ctx, "anat_nan.nii", "-Xmax", "-Ymean", "-Zstd", "xyz")
    m(ctx, "bold_nan.nii", "-bptf", "2", "1", "bptf")
    m(ctx, "bold.nii", "-roi", "1", "10", "2", "8", "0", "-1", "1", "2", "roi")
    m(ctx, "anat_nan.nii", "-div", "100", "-ztop", "ztop")
    m(ctx, "anat.nii", "-div", "1000", "-ptoz", "ptoz")
    m(ctx, "bold.nii", "-rank", "rank")
    m(ctx, "bold.nii", "-ranknorm", "ranknorm")
    for p in ("-pval", "-pval0", "-cpval"):
        m(ctx, "bold.nii", p, f"pv_{p[1:]}")
    m(ctx, "signed.nii", "-tfce", "2", "0.5", "6", "tfce")
    m(ctx, "signed.nii", "-tfce_minT", "5", "-tfce_delta", "3", "-tfce", "2", "1", "26", "tfce2")
    m(ctx, "signed.nii", "-tfceS", "2", "0.5", "18", "12", "10", "8", "200", "tfces")
    roc = m(ctx, "signed.nii", "-div", "10", "-roc", "-0.05", "roc.txt", "mask.nii", "roc")
    m(ctx, "tensor6.nii", "-tensor_decomp", "dti")
    return {
        **_written(
            ctx, "rt_", "xyz", "bptf", "roi", "ztop", "ptoz", "rank", "pv_", "tfce", "roc", "dti"
        ),
        "roc:stdout": roc,
    }


@case("cli.fsl.fslstats", covers=("cli:fsl fslstats",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl fslstats``: every statistic on an image holding NaN and infinities (``-r``,
    ``-R``, ``-m``, ``-M``, ``-s``, ``-S``, ``-v``, ``-V``, ``-x``, ``-X``, ``-c``, ``-C``,
    ``-w``, ``-e``, ``-E``, ``-p``, ``-P``, ``-h``, ``-H``, ``-a``, ``-n``, the hidden ``-D``)
    and with thresholds, a mask and a difference image; fMRIPrep's (``-M``, ``-S``) and BET's
    (``-l 0.001 -C``) forms; ``-t`` on a series, ``-K`` with labels, ``-json``; the usage text
    and an unknown option."""
    _maths_files(ctx)
    calls = {
        "all": (
            "anat_nan.nii",
            "-r",
            "-R",
            "-m",
            "-M",
            "-s",
            "-S",
            "-v",
            "-V",
            "-x",
            "-X",
            "-c",
            "-C",
            "-w",
            "-e",
            "-E",
            "-p",
            "50",
            "-P",
            "90",
            "-D",
        ),
        "finite": (
            "anat_nan.nii",
            "-n",
            "-a",
            "-m",
            "-s",
            "-h",
            "8",
            "-H",
            "5",
            "0",
            "500",
            "-l",
            "10",
            "-u",
            "400",
            "-M",
            "-S",
            "-k",
            "mask.nii",
            "-M",
            "-S",
            "-d",
            "anat2.nii",
            "-m",
        ),
        "bet": ("anat.nii", "-l", "0.001", "-C"),
        "series": ("-t", "bold_nan.nii", "-M", "-S", "-r"),
        "labels": ("-K", "labels.nii", "anat.nii", "-M", "-V"),
        "json": ("-json", "-t", "bold.nii", "-M", "-p", "25", "-w"),
        "usage": (),
        "unknown": ("anat.nii", "-Q"),
    }
    out: dict[str, Any] = {}
    for name, argv in calls.items():
        out.update(_status_outputs(name, _maths_status(ctx, "fslstats", *argv)))
    return out


def _orig(fn: Callable[..., Any], *args: Any, **kw: Any) -> Any:
    """A fslmaths or fslstats function through the clean-room original, on one thread, the
    D13 notices it warns of silenced."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        return fn(*args, implementation="clean-room", **kw)


@case("py.fsl.maths.voxelwise", covers=("lx.fsl.fslmaths", "lx.fsl.arithmetic", "lx.fsl.apply_mask", "lx.fsl.threshold", "lx.fsl.unary", "lx.fsl.binarise", "lx.fsl.add_noise", "lx.fsl.grid"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """fslmaths' generic function and its voxelwise wrappers through the original, on images in
    memory: NaN and infinities from numbers (``sqrt``, ``log``, 0 / 0), image operands, the
    robust-range thresholds, the inverted binarisation, seeded noise, the grid."""
    f = lx.fsl
    return {
        "fslmaths": _orig(f.fslmaths, anat_nan(), "-sqrt", "-mul", 2).data,
        "nan_mul": _orig(f.arithmetic, anat_nan(), "multiply", 0).data,
        "nan_sub": _orig(f.arithmetic, anat_nan(), "subtract", anat_nan()).data,
        "divide0": _orig(f.arithmetic, signed(), "divide", 0).data,
        "multiply": _orig(f.arithmetic, anat(), "multiply", anat2(), odt="double").data,
        "apply_mask": _orig(f.apply_mask, anat(), mask()).data,
        "threshold": _orig(f.threshold, anat(), 100, 400).data,
        "threshold_robust": _orig(f.threshold, anat(), 20, 80, of="robust_range").data,
        "log": _orig(f.unary, signed(), "log").data,
        "binv": _orig(f.binarise, anat(), invert=True).data,
        "noise": _orig(f.add_noise, anat(), "gaussian", seed=3).data,
        "grid": _orig(f.grid, anat(), 5, 4).data,
    }


@case("py.fsl.maths.filters", covers=("lx.fsl.smooth", "lx.fsl.spatial_filter", "lx.fsl.dog_edge", "lx.fsl.subsample2", "lx.fsl.normalise_intensity"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """The filter wrappers through the original: the Gaussian and a sphere's direct sum on an
    image holding NaN and infinities, a box's mode, the difference of Gaussians, the centred
    subsampling (its geometry) and the per-volume intensity normalisation."""
    f = lx.fsl
    sub = _orig(f.subsample2, anat(), centred=True)
    return {
        "smooth": _orig(f.smooth, anat_nan(), 2.0).data,
        "fmeanu": _orig(f.spatial_filter, anat_nan(), "fmeanu", kernel=("sphere", 4)).data,
        "dilD": _orig(f.spatial_filter, anat(), "dilD", kernel=("box", 5)).data,
        "dog_edge": _orig(f.dog_edge, anat(), 1, 2).data,
        **image_outputs("subsample2", sub, geometry=True),
        "normalise": _orig(f.normalise_intensity, bold(), 1000, per_volume=True).data,
    }


@case("py.fsl.maths.series", covers=("lx.fsl.collapse", "lx.fsl.bandpass_temporal_filter", "lx.fsl.roi", "lx.fsl.statistical"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """The series wrappers through the original on a series holding NaN and +inf: the standard
    deviation along T, a percentile, a maximum along X, the temporal band-pass filter, a region,
    ``ztop`` of infinities and ``ranknorm``."""
    f = lx.fsl
    return {
        "std": _orig(f.collapse, bold_nan(), "std").data,
        "perc": _orig(f.collapse, bold(), "perc", percentile=30).data,
        "xmax": _orig(f.collapse, anat_nan(), "max", axis="X").data,
        "bptf": _orig(f.bandpass_temporal_filter, bold_nan(), 2, 1).data,
        "roi": _orig(f.roi, bold(), x=(1, 10), y=(2, 8), t=(1, 2)).data,
        "ztop": _orig(f.statistical, anat_nan(), "ztop").data,
        "ranknorm": _orig(f.statistical, bold(), "ranknorm").data,
    }


@case("py.fsl.maths.special", covers=("lx.fsl.tfce", "lx.fsl.tfce_support", "lx.fsl.roc", "lx.fsl.tensor_decomp"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """TFCE and its support area, ``-roc``'s area, quartiles and curve, and the tensor's
    decomposition (its nine images) through the original."""
    f = lx.fsl
    roc = _orig(f.roc, signed().with_data(signed().data / 10), mask(), 0.05)
    t = _orig(f.tensor_decomp, tensor6())
    return {
        "tfce": _orig(f.tfce, signed(), 2.0, 0.5, 6).data,
        "tfce_nan": _orig(f.tfce, anat_nan(), 2.0, 0.5, 6).data,
        "tfce_support": _orig(f.tfce_support, signed(), (12, 10, 8), 200.0, 2.0, 0.5, 18).data,
        "roc_aroc": roc.aroc,
        "roc_quartiles": roc.aroc_quartiles,
        "roc_curve": roc.curve,
        **{k: getattr(t, k).data for k in ("l1", "l2", "l3", "fa", "md", "mo", "v1", "v2", "v3")},
    }


@case("py.fsl.stats", covers=("lx.fsl.fslstats", "lx.fsl.image_mean", "lx.fsl.image_std", "lx.fsl.image_percentile", "lx.fsl.image_range", "lx.fsl.image_entropy", "lx.fsl.image_volume", "lx.fsl.centre_of_gravity", "lx.fsl.extremum_position", "lx.fsl.bounding_roi", "lx.fsl.image_histogram"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """fslstats' generic function and its typed wrappers through the original: the JSON of an
    image holding NaN and infinities, masked and per-volume means, the nonzero voxels' standard
    deviation, a percentile, the robust range, the entropy, a mask's volume, the centre of
    gravity, the maximum's position, the bounding box and a histogram with limits."""
    f = lx.fsl
    return {
        "fslstats": _orig(f.fslstats, anat_nan(), "-r", "-R", "-m", "-s", "-x", json=True),
        "mean_masked": _orig(f.image_mean, anat(), mask=mask()),
        "mean_volumes": _orig(f.image_mean, bold_nan(), per_volume=True),
        "std_nonzero": _orig(f.image_std, anat(), nonzero=True),
        "percentile": _orig(f.image_percentile, anat(), 90),
        "robust_range": _orig(f.image_range, anat(), robust=True),
        "entropy": _orig(f.image_entropy, anat()),
        "volume": _orig(f.image_volume, mask()),
        "cog": _orig(f.centre_of_gravity, anat()),
        "max_at": _orig(f.extremum_position, anat()),
        "bounding": _orig(f.bounding_roi, mask()),
        "histogram": _orig(f.image_histogram, anat(), 10, limits=(0, 500)),
    }


# --- PRELUDE (FSL's phase unwrapping, the clean-room original) -------------------------------


def _prelude_phase(shape: tuple[int, ...], seed: int, scale: float = 1.0) -> np.ndarray:
    """A wrapped phase (radians, float32): a quadratic with a ramp and seeded noise, wrapped by
    numpy's remainder (plain arithmetic)."""
    i, j, k = np.meshgrid(*(np.arange(n, dtype=np.float64) for n in shape[:3]), indexing="ij")
    c = [(n - 1) / 2 for n in shape[:3]]
    q = scale * (0.06 * (i - c[0]) ** 2 + 0.04 * (j - c[1]) ** 2 + 0.5 * i - 0.3 * k)
    q = q + (ints(seed, shape[:3], 0, 41) - 20) / 200.0
    return np.asfortranarray(np.remainder(q + np.pi, 2 * np.pi) - np.pi).astype(np.float32)


def _prelude_inputs(ctx: Context) -> dict[str, str]:
    """PRELUDE's golden inputs in the case's directory: a phase and magnitude on SHAPE3, a
    two-volume series with a mask series, a wide image (automatic 2D labels), a phase whose
    range is above 3 pi."""
    aff = affine(SHAPE3, (2.0, 2.0, 2.5), (0.5, -1.0, 0.25))
    mag = (phantom(SHAPE3, 21) * 10 + 5).astype(np.float32)
    head = ellipsoid(SHAPE3, 9, 10) > 0
    files = {
        "ph": _prelude_phase(SHAPE3, 22),
        "mag": mag,
        "ph2": np.stack([_prelude_phase(SHAPE3, 23), _prelude_phase(SHAPE3, 24, 1.3)], -1),
        "mag2": np.stack([mag, mag], -1),
        "mask2": np.stack([head, head & (np.arange(SHAPE3[2]) < 10)], -1).astype(np.float32),
        "big": _prelude_phase(SHAPE3, 26) * np.float32(2),
    }
    wide = (66, 4, 2)
    files["phwide"] = _prelude_phase(wide, 25)
    files["magwide"] = np.full(wide, 100, np.float32)
    out = {}
    for name, data in files.items():
        a = affine(data.shape[:3], (2.0, 2.0, 2.5)) if name.endswith("wide") else aff
        path = os.path.join(ctx.dir, f"{name}.nii")
        lx.save((np.asfortranarray(data), a), path)
        out[name] = path
    return out


@case("cli.fsl.prelude", covers=("cli:fsl prelude",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl prelude`` (the clean-room original, ``specs/prelude.md``): 3D with every
    output and ``-v``; the slices mode with the ramps; the 2D labels asked for with three
    intervals and a threshold; an image wider than 64 voxels (automatic 2D labels); a series
    with a mask series from the second volume; the range error (exit 255) and the usage."""
    f = _prelude_inputs(ctx)
    d = ctx.out
    v1 = _fsl(ctx, "prelude", "-p", f["ph"], "-a", f["mag"], "-o", d("o"), "-v",
              f"--savemask={d('m')}", "-l", d("l"), "-r", d("r"))  # fmt: skip
    v2 = _fsl(ctx, "prelude", "-p", f["ph"], "-a", f["mag"], "-o", d("s"), "-s", "--removeramps",
              "-v", "-l", d("sl"), "-r", d("sr"))  # fmt: skip
    _fsl(ctx, "prelude", "-p", f["ph"], "-a", f["mag"], "-o", d("ls"), "--labelslices", "-n", "3",
         "-t", "200")  # fmt: skip
    _fsl(ctx, "prelude", "-p", f["phwide"], "-a", f["magwide"], "-o", d("w"), "-l", d("wl"))
    _fsl(ctx, "prelude", "-p", f["ph2"], "-a", f["mag2"], "-m", f["mask2"], "-o", d("ser"),
         "--start=1", f"--savemask={d('serm')}")  # fmt: skip
    names = ("o", "m", "l", "r", "s", "sl", "sr", "ls", "w", "wl", "ser", "serm")
    return {
        **{k: Nifti(f"{d(k)}.nii.gz") for k in names},
        "verbose": v1.replace(os.fspath(ctx.dir), "<dir>"),
        "verbose_slices": v2.replace(os.fspath(ctx.dir), "<dir>"),
        **_status_outputs(
            "range", _fsl_status(ctx, "prelude", "-p", f["big"], "-a", f["mag"], "-o", d("x"))
        ),
        **_status_outputs("usage", _fsl_status(ctx, "prelude", "-p", f["ph"])),
    }


@case("cli.fsl.prelude.reproduce", covers=())
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx fsl prelude`` with ``reproduce`` (D13): FSL-261's ramp domain in the slices
    mode, FSL-262's last-volume mask and labels of a two-volume series."""
    f = _prelude_inputs(ctx)
    d = ctx.out
    _fsl(ctx, "prelude", "-p", f["ph"], "-a", f["mag"], "-o", d("s"), "-s", "--removeramps",
         "-r", d("sr"), upstream_defects="reproduce")  # fmt: skip
    _fsl(ctx, "prelude", "-p", f["ph2"], "-a", f["mag2"], "-o", d("ser"), f"--savemask={d('m')}",
         "-l", d("l"), upstream_defects="reproduce")  # fmt: skip
    return {k: Nifti(f"{d(k)}.nii.gz") for k in ("s", "sr", "ser", "m", "l")}


@case("py.fsl.prelude", covers=("lx.fsl.prelude",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.fsl.prelude`` with the clean-room original: a phase and magnitude with every output,
    and an in-memory complex image (complex64: the phase by the correctly rounded arctangent,
    the same on every platform)."""
    f = _prelude_inputs(ctx)
    r = lx.fsl.prelude(f["ph"], f["mag"], save_mask=True, save_labels=True, save_raw_phase=True,
                       verbose=True, implementation="clean-room")  # fmt: skip
    i, j, k = np.meshgrid(*(np.arange(n, dtype=np.float32) for n in SHAPE3), indexing="ij")
    head = (ellipsoid(SHAPE3, 9, 10) > 0).astype(np.float32)
    z = ((i - 11.5) * head + 0.25 + 1j * ((j - 9.5) * head - 0.5 * k)).astype(np.complex64)
    c = lx.fsl.prelude(complex_image=(np.asfortranarray(z), np.eye(4)), save_labels=True,
                       implementation="clean-room")  # fmt: skip
    return {
        "unwrapped": r.unwrapped.data,
        "mask": r.mask.data,
        "labels": r.labels.data,
        "raw_phase": r.raw_phase.data,
        "stdout": r.stdout,
        "complex_unwrapped": c.unwrapped.data,
        "complex_labels": c.labels.data,
    }


# --- sdcflows' field-map estimation (lx.sdcflows, crates/larmorx-sdcflows) -------------------

#: The field-map grid of the ``lx.sdcflows`` cases (axis-aligned, 3 × 3 × 3.5 mm).
SHAPE_FMAP = (20, 18, 12)
#: fMRIPrep's control-point spacing (sdcflows' ``DEFAULT_HF_ZOOMS_MM``).
SDC_HF = (16.0, 16.0, 10.0)


def _sdc_affine(
    shape: tuple[int, ...] = SHAPE_FMAP,
    las: bool = False,
    centre: tuple[float, float, float] = (0.5, -1.0, 2.0),
) -> np.ndarray:
    a = affine(shape, (3.0, 3.0, 3.5), centre, oblique=False)
    if las:
        a[0, :] = -a[0, :]
    return a


def _sdc_values(shape: tuple[int, ...], seed: int) -> np.ndarray:
    """A smooth field in Hz (a product, a square and a ramp of the centred indices) with seeded
    noise in quarter steps (float32, exact)."""
    c = _centred(shape)
    v = c[0] * c[1] * 0.25 - c[2] * c[2] * 0.5 + c[0] * 3.0 + ints(seed, shape, 0, 17) * 0.25
    return np.asfortranarray(v.astype(np.float32))


@functools.cache
def sdc_field() -> lx.Image:
    """The field map (float32, Hz) on ``SHAPE_FMAP``."""
    return _frozen(lx.Image(_sdc_values(SHAPE_FMAP, 31), _sdc_affine()))


@functools.cache
def sdc_coeffs() -> lx.Image:
    """B-spline coefficients on the field map's control grid (fMRIPrep's spacing)."""
    g = lx.sdcflows.bspline_grid(sdc_field(), SDC_HF)
    data = ((ints(32, tuple(g.shape), 0, 81) - 40) * 1.5).astype(np.float32)
    return _frozen(lx.Image(np.asfortranarray(data), np.asarray(g.affine)))


def _sdc_files(ctx: Context) -> dict[str, str]:
    """The cases' inputs as files: the field map, its mask (uint8), the coefficients, a 4D
    series (float32) and a 3D int16 image with scaling on the field map's grid, and a LAS
    float32 series."""
    head = ellipsoid(SHAPE_FMAP, 9, 10)
    brain = phantom(SHAPE_FMAP, 33).astype(np.float32)
    series = np.stack([brain, brain * np.float32(1.25), brain + np.float32(7)], -1)
    files = {
        "fmap.nii.gz": (sdc_field().data, sdc_field().affine),
        "mask.nii.gz": (head.astype(np.uint8), _sdc_affine()),
        "coeff.nii.gz": (sdc_coeffs().data, sdc_coeffs().affine),
        "bold.nii.gz": (np.asfortranarray(series), _sdc_affine()),
        "bold_las.nii.gz": (np.asfortranarray(series), _sdc_affine(las=True)),
    }
    out = {}
    for name, (data, aff) in files.items():
        path = ctx.out(name)
        lx.save((data, aff), path)
        out[name.split(".")[0]] = path
    i16 = np.asfortranarray((phantom(SHAPE_FMAP, 34) * 3).astype(np.int16))
    fields = header_for(i16, _sdc_affine()).replace(scl_slope=0.5, scl_inter=-2.0).to_dict()
    out["i16"] = ctx.out("i16.nii")
    _core.nifti_write(out["i16"], i16, fields, 2, 1)
    return out


def _sdc_xfm(path: str) -> str:
    """An ITK affine text file (a rotation with rational cosines and a shift), as ANTs writes
    one, for ``transform_coefficients`` and ``apply_coeffs_field``."""
    r = _mat3(
        [[12 / 13, -5 / 13, 0.0], [5 / 13, 12 / 13, 0.0], [0.0, 0.0, 1.0]], np.eye(3).tolist()
    )
    params = " ".join(repr(float(v)) for v in [*(x for row in r for x in row), 1.5, -2.0, 0.75])
    Path(path).write_text(
        "#Insight Transform File V1.0\n#Transform 0\nTransform: AffineTransform_float_3_3\n"
        f"Parameters: {params}\nFixedParameters: 0 0 0\n",
        encoding="utf-8",
    )
    return path


def _sdc_warned(fn: Callable[[], Any]) -> tuple[Any, str]:
    """``fn()`` and the warnings it gave (larmorx's notices by their entry), one per line."""
    with warnings.catch_warnings(record=True) as w:
        warnings.simplefilter("always")
        out = fn()
    return out, "\n".join(
        getattr(x.message, "entry", None) or f"{x.category.__name__}: {x.message}" for x in w
    )


def _sdc_error(fn: Callable[[], Any]) -> str:
    try:
        fn()
    except Exception as e:  # the message is the output
        return f"{type(e).__name__}: {e}"
    return "no error"


def _csr_outputs(name: str, m: Any) -> dict[str, Any]:
    return {
        f"{name}.data": m.data,
        f"{name}.indices": m.indices,
        f"{name}.indptr": m.indptr,
        f"{name}.shape": np.array(m.shape),
    }


@case(
    "py.sdcflows.weights",
    covers=(
        "lx.sdcflows.bspline_grid",
        "lx.sdcflows.grid_bspline_weights",
        "lx.sdcflows.collocation_matrix",
        "lx.sdcflows.CsrMatrix.toarray",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' control grid and B-spline weights: the grid of fMRIPrep's spacing and the
    default one (a 4D header of one volume: its first three zooms, SDC-06), the weights in
    float32 and float64, a LAS target, two levels side by side, and the corrected weights of a
    target beyond the control grid (SDC-01) and of a rotated one (SDC-02); a small matrix
    dense."""
    fmap = sdc_field()
    g = lx.sdcflows.bspline_grid(fmap, SDC_HF)
    g2 = lx.sdcflows.bspline_grid(fmap)
    four, notices4 = _sdc_warned(
        lambda: lx.sdcflows.bspline_grid((fmap.data[..., None], fmap.affine), SDC_HF)
    )
    levels = [(g.shape, g.affine), (g2.shape, g2.affine)]
    las = (np.zeros(SHAPE_FMAP, np.float32), _sdc_affine(las=True))
    larger = (np.zeros((26, 22, 16), np.float32), _sdc_affine((26, 22, 16)))
    rotated = (np.zeros((14, 12, 8), np.float32), affine((14, 12, 8), (3.0, 3.0, 3.5)))
    beyond, n1 = _sdc_warned(lambda: lx.sdcflows.grid_bspline_weights(larger, g, n_threads=2))
    exact, n2 = _sdc_warned(lambda: lx.sdcflows.grid_bspline_weights(rotated, g, n_threads=2))
    small = lx.sdcflows.collocation_matrix((np.zeros((5, 4, 3), np.float32), _sdc_affine((5, 4, 3))),
                                           [(g.shape, g.affine)])  # fmt: skip
    return {
        **image_outputs("grid", g, geometry=True),
        **image_outputs("grid_default", g2, geometry=True),
        "grid_4d.affine": np.asarray(four.affine),
        "grid_4d.shape": np.array(four.shape),
        "notices": f"{notices4}\n{n1}\n{n2}",
        **_csr_outputs("weights", lx.sdcflows.grid_bspline_weights(fmap, g, n_threads=2)),
        **_csr_outputs("weights64", lx.sdcflows.grid_bspline_weights(fmap, g, "float64")),
        **_csr_outputs("las", lx.sdcflows.grid_bspline_weights(las, g)),
        **_csr_outputs("levels", lx.sdcflows.collocation_matrix(fmap, levels, n_threads=3)),
        **_csr_outputs("beyond", beyond),
        **_csr_outputs("rotated", exact),
        "dense": small.toarray(),
    }


@case("py.sdcflows.weights.reproduce", covers=())
def _(ctx: Context) -> dict[str, Any]:
    """The weights with ``reproduce`` (D13): beyond the control grid, sdcflows' extrapolated
    polynomial pieces (SDC-01); a rotated target, sdcflows' separable product with its
    warning (SDC-02)."""
    g = lx.sdcflows.bspline_grid(sdc_field(), SDC_HF)
    larger = (np.zeros((26, 22, 16), np.float32), _sdc_affine((26, 22, 16)))
    rotated = (np.zeros((14, 12, 8), np.float32), affine((14, 12, 8), (3.0, 3.0, 3.5)))
    beyond, n1 = _sdc_warned(
        lambda: lx.sdcflows.grid_bspline_weights(larger, g, upstream_defects=REPRODUCE)
    )
    product, n2 = _sdc_warned(
        lambda: lx.sdcflows.grid_bspline_weights(rotated, g, upstream_defects=REPRODUCE)
    )
    return {**_csr_outputs("beyond", beyond), **_csr_outputs("rotated", product),
            "notices": f"{n1}\n{n2}"}  # fmt: skip


@case("py.sdcflows.csr_scipy", covers=("lx.sdcflows.CsrMatrix.to_scipy",))
def _(ctx: Context) -> dict[str, Any]:
    """The weights as a SciPy CSR array (needs SciPy): only the arrays larmorx gives it."""
    import pytest

    pytest.importorskip("scipy")
    g = lx.sdcflows.bspline_grid(sdc_field(), SDC_HF)
    return _csr_outputs("scipy", lx.sdcflows.grid_bspline_weights(sdc_field(), g).to_scipy())


@case("py.sdcflows.ridge", covers=("lx.sdcflows.ridge_sparse_cg",))
def _(ctx: Context) -> dict[str, Any]:
    """scikit-learn's ``Ridge(fit_intercept=False)`` with its sparse_cg solver: the normal
    equations of the field map's collocation matrix, a limit on the iterations, alpha 0, and
    the kernel system of a matrix wider than tall; the messages of a negative alpha and of a
    length mismatch."""
    g = lx.sdcflows.bspline_grid(sdc_field(), SDC_HF)
    x = lx.sdcflows.collocation_matrix(sdc_field(), [(g.shape, g.affine)])
    y = np.ascontiguousarray(sdc_field().data).reshape(-1)
    wide = lx.sdcflows.collocation_matrix((np.zeros((3, 3, 2), np.float32), _sdc_affine((3, 3, 2))),
                                          [(g.shape, g.affine)])  # fmt: skip
    out: dict[str, Any] = {}
    for name, m, yy, kw in [
        ("normal", x, y, {"alpha": 1e-4}),
        ("max_iter", x, y, {"alpha": 1e-4, "max_iter": 3}),
        ("alpha0", x, y, {"alpha": 0.0}),
        ("kernel", wide, np.arange(18, dtype=np.float32) - 8.5, {"alpha": 1e-2}),
    ]:
        r = lx.sdcflows.ridge_sparse_cg(m, yy, **kw, n_threads=2)
        out[f"{name}.coef"] = r.coef
        out[f"{name}.state"] = f"{r.intercept} {r.info} {r.n_iter} {r.system}"
    out["errors"] = "\n".join(
        [
            _sdc_error(lambda: lx.sdcflows.ridge_sparse_cg(x, y, alpha=-1.0)),
            _sdc_error(lambda: lx.sdcflows.ridge_sparse_cg(x, y[:-1])),
        ]
    )
    return out


def _approx_outputs(name: str, r: Any, files: bool) -> dict[str, Any]:
    out: dict[str, Any] = {f"{name}.state": f"{r.center!r} {r.n_inside} {r.n_iter} {r.intercept}"}
    if files:
        out[f"{name}.field"] = Nifti(os.fspath(r.out_field))
        out[f"{name}.error"] = Nifti(os.fspath(r.out_error))
        for i, c in enumerate(r.out_coeff):
            out[f"{name}.coeff{i}"] = Nifti(os.fspath(c))
        if r.out_extrapolated is not None:
            out[f"{name}.extra"] = Nifti(os.fspath(r.out_extrapolated))
    else:
        out[f"{name}.field"] = r.field.data
        out[f"{name}.error"] = r.error.data
        for i, c in enumerate(r.coefficients):
            out[f"{name}.coeff{i}"] = c.data
        out[f"{name}.extra"] = "none" if r.extrapolated is None else r.extrapolated.data
    return out


@case("py.sdcflows.bspline_approx", covers=("lx.sdcflows.bspline_approx",))
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' ``BSplineApprox``: fMRIPrep's call (median, a mask, extrapolation) with its
    files; the mean and two control grids without extrapolation in memory; the mode of a
    quantised field without a mask; no recentring with a resize (``zooms_min``); an int16 field
    map (its error map scaled into int16, as nibabel writes it); a failed fit's message."""
    f = _sdc_files(ctx)
    a = lx.sdcflows.bspline_approx(f["fmap"], f["mask"], out_dir=ctx.out("a"), n_threads=2)
    b = lx.sdcflows.bspline_approx(f["fmap"], f["mask"], [(40.0, 40.0, 20.0), (30.0, 30.0, 20.0)],
                                   recenter="mean", extrapolate=False)  # fmt: skip
    q = (np.round(sdc_field().data * np.float32(0.25)) * np.float32(4)).astype(np.float32)
    c = lx.sdcflows.bspline_approx((np.asfortranarray(q), sdc_field().affine), recenter="mode")
    d = lx.sdcflows.bspline_approx(f["fmap"], f["mask"], recenter=False, zooms_min=4.0)
    e = lx.sdcflows.bspline_approx(f["i16"], f["mask"], out_dir=ctx.out("e"))
    huge = (np.asfortranarray(sdc_field().data * np.float32(1e5)), sdc_field().affine)
    return {
        **_approx_outputs("default", a, True),
        **_approx_outputs("mean_two_levels", b, False),
        **_approx_outputs("mode_no_mask", c, False),
        **_approx_outputs("resized", d, False),
        **_approx_outputs("int16", e, True),
        "failed": _sdc_error(lambda: lx.sdcflows.bspline_approx(huge, name="huge.nii.gz")),
    }


@case(
    "py.sdcflows.tools",
    covers=(
        "lx.sdcflows.resample_to_zooms",
        "lx.sdcflows.rescale_affine",
        "lx.sdcflows.deoblique_and_zooms",
        "lx.sdcflows.reorient_pedir",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' tools: ``resample_to_zooms`` (cubic, a LAS series' first volume, an int16
    image with scaling, linear without prefilter), nibabel's ``rescale_affine`` of an oblique
    affine, ``deoblique_and_zooms`` of the control grid around an oblique target, and
    ``reorient_pedir`` between orientations."""
    f = _sdc_files(ctx)
    r1 = lx.sdcflows.resample_to_zooms(f["fmap"], 2.0, n_threads=2)
    r2 = lx.sdcflows.resample_to_zooms(f["i16"], (4.0, 2.5, 3.0))
    r3 = lx.sdcflows.resample_to_zooms(f["fmap"], 5.0, order=1, prefilter=False)
    oblique = affine((14, 12, 8), (3.0, 3.0, 3.5))
    ra = lx.sdcflows.rescale_affine(oblique, (14, 12, 8), (2.0, 2.0, 2.0), (21, 18, 14))
    target = (np.zeros((14, 12, 8), np.float32), oblique)
    dz = lx.sdcflows.deoblique_and_zooms(sdc_coeffs(), target)
    dz2 = lx.sdcflows.deoblique_and_zooms(sdc_coeffs(), target, factor=2, padding=3)
    ras = np.array([[0, 1], [1, 1], [2, 1]], dtype=np.float64)
    psl = np.array([[1, -1], [2, -1], [0, -1]], dtype=np.float64)
    pes = [lx.sdcflows.reorient_pedir(p, psl) for p in ("i", "j-", "k", "x", "y-")]
    pes += [lx.sdcflows.reorient_pedir(p, ras, psl) for p in ("i-", "j", "z-")]
    return {
        **image_outputs("cubic", r1, geometry=True, header=True),
        **image_outputs("int16", r2, geometry=True, header=True),
        **image_outputs("linear", r3, geometry=True),
        "rescaled": ra,
        **image_outputs("deoblique", dz, geometry=True),
        "deoblique2.affine": np.asarray(dz2.affine),
        "deoblique2.shape": np.array(dz2.shape),
        "pe_dirs": " ".join(pes),
    }


@case(
    "py.sdcflows.b0field",
    covers=(
        "lx.sdcflows.B0FieldTransform.fit",
        "lx.sdcflows.B0FieldTransform.apply",
        "lx.sdcflows.B0FieldTransform.to_displacements",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' ``B0FieldTransform``: the field on its own grid and on a LAS series (two
    control grids), the series unwarped along ``j`` with the Jacobian, an int16 image along
    ``i-`` without it (linear, nearest, its stored type), a rotating transform with the
    approximation (SDC-10 corrected) and without (SDC-02 corrected), and the displacement
    field of the field."""
    f = _sdc_files(ctx)
    coarse = lx.sdcflows.bspline_grid(sdc_field())
    c2 = lx.Image(np.asfortranarray(((ints(35, tuple(coarse.shape), 0, 41) - 20) * 2.0)
                                    .astype(np.float32)), np.asarray(coarse.affine))  # fmt: skip
    t = lx.sdcflows.B0FieldTransform(coeffs=[sdc_coeffs()])
    t.fit(f["fmap"], n_threads=2)
    own = t.mapped
    t2 = lx.sdcflows.B0FieldTransform(coeffs=[c2, sdc_coeffs()])
    unwarped, w1 = _sdc_warned(lambda: t2.apply(f["bold_las"], "j", 0.05, n_threads=2))
    t3 = lx.sdcflows.B0FieldTransform(coeffs=sdc_coeffs())
    i16 = t3.apply(f["i16"], "i-", 0.04, jacobian=False, order=1, mode="nearest")
    rot = np.eye(4)
    rot[:3, :3] = np.array([[12 / 13, -5 / 13, 0.0], [5 / 13, 12 / 13, 0.0], [0.0, 0.0, 1.0]])
    rot[:3, 3] = (1.5, -2.0, 0.75)
    oblique = (np.zeros((14, 12, 8), np.float32), affine((14, 12, 8), (3.0, 3.0, 3.5)))
    t4 = lx.sdcflows.B0FieldTransform(coeffs=[sdc_coeffs()])
    _, w4 = _sdc_warned(lambda: t4.fit(oblique, xfm_data2fmap=rot, n_threads=2))
    t5 = lx.sdcflows.B0FieldTransform(coeffs=[sdc_coeffs()])
    _, w5 = _sdc_warned(lambda: t5.fit(f["bold"], xfm_data2fmap=rot, approx=False))
    return {
        **image_outputs("own", own, geometry=True, header=True),
        **image_outputs("unwarped", unwarped, geometry=True, header=True),
        "unwarped.field": t2.mapped.data,
        **image_outputs("int16", i16, header=True),
        "approx": t4.mapped.data,
        "direct": t5.mapped.data,
        "notices": f"{w1}\n{w4}\n{w5}",
        **image_outputs(
            "displacements", t.to_displacements(0.05, "j-"), geometry=True, header=True
        ),
        "displacements_ras": t.to_displacements(0.03, "i", itk_format=False).data,
    }


@case("py.sdcflows.b0field.reproduce", covers=())
def _(ctx: Context) -> dict[str, Any]:
    """``B0FieldTransform`` with ``reproduce`` (D13): the rotating transform's approximation
    built and sampled where sdcflows does (SDC-10), the direct evaluation's separable product
    (SDC-02), and an integer readout time's TypeError (SDC-05)."""
    f = _sdc_files(ctx)
    rot = np.eye(4)
    rot[:3, :3] = np.array([[12 / 13, -5 / 13, 0.0], [5 / 13, 12 / 13, 0.0], [0.0, 0.0, 1.0]])
    rot[:3, 3] = (1.5, -2.0, 0.75)
    oblique = (np.zeros((14, 12, 8), np.float32), affine((14, 12, 8), (3.0, 3.0, 3.5)))
    t1 = lx.sdcflows.B0FieldTransform(coeffs=[sdc_coeffs()])
    _, w1 = _sdc_warned(lambda: t1.fit(oblique, rot, upstream_defects=REPRODUCE))
    t2 = lx.sdcflows.B0FieldTransform(coeffs=[sdc_coeffs()])
    _, w2 = _sdc_warned(lambda: t2.fit(f["bold"], rot, approx=False, upstream_defects=REPRODUCE))
    t3 = lx.sdcflows.B0FieldTransform(coeffs=[sdc_coeffs()])
    return {
        "approx": t1.mapped.data,
        "direct": t2.mapped.data,
        "notices": f"{w1}\n{w2}",
        "int_readout": _sdc_error(lambda: t3.apply(f["bold"], "j", 1, upstream_defects=REPRODUCE)),
    }


@case(
    "py.sdcflows.coeffs",
    covers=(
        "lx.sdcflows.topup_coeff_reorient",
        "lx.sdcflows.transform_coefficients",
        "lx.sdcflows.apply_coeffs_field",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """TOPUP's coefficients placed on a LAS reference (FSL's ``y`` and BIDS' ``i``: SDC-07
    corrected, the sign kept) with their files, a shape that is not TOPUP's; the coefficients
    moved by an ITK transform (``TransformCoefficients``); ``ApplyCoeffsField`` with the
    transform in both directions and its files."""
    f = _sdc_files(ctx)
    topup = np.asfortranarray(((ints(36, (8, 7, 6), 0, 61) - 30) * 0.5).astype(np.float32))
    tpath = ctx.out("topup_fieldcoef.nii.gz")
    lx.save((topup, np.diag([4.0, 4.0, 4.0, 1.0])), tpath)
    wrong = ctx.out("wrong_fieldcoef.nii.gz")
    lx.save((topup[:-1], np.diag([4.0, 4.0, 4.0, 1.0])), wrong)
    r1 = lx.sdcflows.topup_coeff_reorient(tpath, f["bold_las"], "y", out_dir=ctx.out("t1"))
    r2, w2 = _sdc_warned(lambda: lx.sdcflows.topup_coeff_reorient(tpath, f["bold_las"], "i"))
    xfm = _sdc_xfm(ctx.out("xfm.txt"))
    moved = lx.sdcflows.transform_coefficients(f["coeff"], f["fmap"], xfm, out_dir=ctx.out("m"))
    a1 = lx.sdcflows.apply_coeffs_field(f["bold"], [f["coeff"]], [0.05], ["j"],
                                        fmap2data_xfm=xfm, out_dir=ctx.out("a1"))  # fmt: skip
    a2 = lx.sdcflows.apply_coeffs_field(f["i16"], f["coeff"], 0.04, "k-", data2fmap_xfm=[xfm],
                                        jacobian=True, n_threads=2)  # fmt: skip
    return {
        "topup_y": Nifti(os.fspath(r1.out_coeff[0])),
        **image_outputs("topup_i", r2.coefficients[0], geometry=True),
        "notices": w2,
        "wrong": _sdc_error(lambda: lx.sdcflows.topup_coeff_reorient(wrong, f["bold"], "j")),
        "moved": Nifti(os.fspath(moved.out_coeff[0])),
        "applied": Nifti(os.fspath(a1.out_corrected)),
        "applied.field": Nifti(os.fspath(a1.out_field)),
        **image_outputs("applied2", a2.corrected, header=True),
    }


@case("py.sdcflows.coeffs.reproduce", covers=())
def _(ctx: Context) -> dict[str, Any]:
    """``topup_coeff_reorient`` with ``reproduce`` (D13): BIDS' ``i`` negates TOPUP's field as
    sdcflows does (SDC-07)."""
    f = _sdc_files(ctx)
    topup = np.asfortranarray(((ints(36, (8, 7, 6), 0, 61) - 30) * 0.5).astype(np.float32))
    tpath = ctx.out("topup_fieldcoef.nii.gz")
    lx.save((topup, np.diag([4.0, 4.0, 4.0, 1.0])), tpath)
    r, w = _sdc_warned(lambda: lx.sdcflows.topup_coeff_reorient(
        tpath, f["bold_las"], "i-", upstream_defects=REPRODUCE))  # fmt: skip
    return {**image_outputs("topup_i", r.coefficients[0], geometry=True), "notices": w}


@case(
    "py.sdcflows.displacements",
    covers=(
        "lx.sdcflows.fmap_to_disp",
        "lx.sdcflows.disp_to_fmap",
        "lx.sdcflows.displacements_field_to_fieldmap",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """A field map to an ITK displacement field and back (LAS, ``j-``), RAS+ displacements
    (``i``), and ``DisplacementsField2Fieldmap`` from the file, its median subtracted."""
    f = _sdc_files(ctx)
    las = (sdc_field().data, _sdc_affine(las=True))
    d = lx.sdcflows.fmap_to_disp(las, 0.05, "j-")
    back = lx.sdcflows.disp_to_fmap(d, las, 0.05, "j-")
    ras = lx.sdcflows.fmap_to_disp(f["fmap"], 0.03, "i", itk_format=False)
    path = ctx.out("sub-01_xfm.nii.gz")
    lx.save(d, path)
    r = lx.sdcflows.displacements_field_to_fieldmap(path, f["bold_las"], 0.05, "j-", demean=True,
                                                    out_dir=ctx.out("d"))  # fmt: skip
    return {
        **image_outputs("disp", d, geometry=True, header=True),
        **image_outputs("back", back, header=True),
        "ras": ras.data,
        "fieldmap": Nifti(os.fspath(r.out_file)),
    }


def _sdc_phase_files(ctx: Context) -> dict[str, str]:
    """Phase maps in scanner units (int16, 0 to 4095: the phase difference and the two phases
    of a phase1/phase2 acquisition), a magnitude, a mask and a field map in rad/s."""
    aff = _sdc_affine()
    c = _centred(SHAPE_FMAP)
    base = (c[0] * c[0] * 4 + c[1] * 3 + c[2] * 40 + 2048) % 4096
    files = {
        "phasediff": base,
        "phase1": (base * 3 + ints(37, SHAPE_FMAP, 0, 9)) % 4096,
        "phase2": (base * 5 + ints(38, SHAPE_FMAP, 0, 9)) % 4096,
    }
    out = {}
    for name, data in files.items():
        out[name] = ctx.out(f"sub-01_{name}.nii.gz")
        lx.save((np.asfortranarray(data.astype(np.int16)), aff), out[name])
    out["mag"] = ctx.out("sub-01_magnitude1.nii.gz")
    lx.save((np.asfortranarray((phantom(SHAPE_FMAP, 39) * 2 + 10).astype(np.float32)), aff),
            out["mag"])  # fmt: skip
    out["mask"] = ctx.out("mask.nii.gz")
    lx.save((ellipsoid(SHAPE_FMAP, 8, 10).astype(np.uint8), aff), out["mask"])
    out["rads"] = ctx.out("sub-01_fieldmap.nii.gz")
    lx.save((np.asfortranarray(sdc_field().data * np.float32(6)), aff), out["rads"])
    out["shifted"] = ctx.out("sub-01_fieldmap2.nii.gz")
    lx.save((sdc_field().data, _sdc_affine(centre=(0.5, -1.0, 2.5))), out["shifted"])
    return out


@case(
    "py.sdcflows.phase",
    covers=(
        "lx.sdcflows.au2rads",
        "lx.sdcflows.subtract_phases",
        "lx.sdcflows.delta_te",
        "lx.sdcflows.phdiff2fmap",
        "lx.sdcflows.check_b0_units",
        "lx.sdcflows.check_register",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """The phase-difference preparation: phase maps to radians, a phase difference passed
    through and two phases subtracted (the metadata merged), echo-time differences and their
    messages, radians to Hz, a field map in rad/s and one in Hz, ``CheckRegister``'s copied
    affine and its shape mismatch, a constant phase map (SDC-04 corrected) and missing echo
    times (SDC-09 corrected)."""
    p = _sdc_phase_files(ctx)
    rads = [lx.sdcflows.au2rads(p[k], out_dir=ctx.out("r")) for k in ("phasediff", "phase1",
                                                                      "phase2")]  # fmt: skip
    one = lx.sdcflows.subtract_phases([rads[0].out_file], [{"EchoTime1": 0.00492,
                                                            "EchoTime2": 0.00738}])  # fmt: skip
    meta = [{"EchoTime": 0.00738, "Units": "rad"}, {"EchoTime": 0.00492, "Other": 1}]
    two = lx.sdcflows.subtract_phases([rads[1].out_file, rads[2].out_file], meta,
                                      out_dir=ctx.out("s"))  # fmt: skip
    tes = [
        lx.sdcflows.delta_te(m)
        for m in (
            {"EchoTime1": 0.00492, "EchoTime2": 0.00738},
            {"EchoTime1": "0.004", "EchoTime2": 0.0065},
            {"EchoTimeDifference": -0.00246},
        )
    ]
    msgs = [_sdc_error(lambda m=m: lx.sdcflows.delta_te(m))
            for m in ({}, {"EchoTimeDifference": "abc"}, {"EchoTime1": 0, "EchoTime2": 0.007})]  # fmt: skip
    hz = lx.sdcflows.phdiff2fmap(two.out_file, metadata=two.metadata, out_dir=ctx.out("h"))
    hz2 = lx.sdcflows.phdiff2fmap(rads[0].image, 0.00246)
    b0 = lx.sdcflows.check_b0_units(p["rads"], "rad/s", out_dir=ctx.out("b"))
    same = lx.sdcflows.check_b0_units(p["rads"], "Hz")
    reg = lx.sdcflows.check_register([p["mag"]], [p["shifted"]], out_dir=ctx.out("c"))
    const = ctx.out("const.nii.gz")
    lx.save((np.full(SHAPE_FMAP, 7, np.int16), _sdc_affine()), const)
    small = ctx.out("small.nii.gz")
    lx.save((np.zeros((4, 4, 4), np.float32), _sdc_affine((4, 4, 4))), small)
    return {
        **{f"rads{i}": Nifti(os.fspath(r.out_file)) for i, r in enumerate(rads)},
        "one": f"{Path(one.out_file).name} {sorted(one.metadata.items())}",
        "two": Nifti(os.fspath(two.out_file)),
        "two.metadata": repr(sorted(two.metadata.items())),
        "delta_te": np.array(tes),
        "messages": "\n".join(msgs),
        "hz": Nifti(os.fspath(hz.out_file)),
        "hz2": hz2.image.data,
        "b0": Nifti(os.fspath(b0.out_file)),
        "b0_hz": Path(same.out_file).name,
        "register": "\n".join(Path(x).name for x in (*reg.mag_files, *reg.fmap_files)),
        "register.fmap": Nifti(os.fspath(reg.fmap_files[0])),
        "mismatch": _sdc_error(lambda: lx.sdcflows.check_register([p["mag"]], [small]))
        .replace(p["mag"], "<mag>")
        .replace(small, "<small>"),
        "constant": _sdc_error(lambda: lx.sdcflows.au2rads(const)),
        "no_echo_time": _sdc_error(
            lambda: lx.sdcflows.subtract_phases([rads[1].out_file, rads[2].out_file], [{}, {}])
        ),
    }


@case("py.sdcflows.phase.reproduce", covers=())
def _(ctx: Context) -> dict[str, Any]:
    """The phase preparation with ``reproduce`` (D13): a constant phase map gives sdcflows'
    NaN map (SDC-04: only where the NaNs are is hashed, their bits differ between processors)
    and missing echo times sdcflows' TypeError (SDC-09)."""
    p = _sdc_phase_files(ctx)
    const = ctx.out("const.nii.gz")
    lx.save((np.full(SHAPE_FMAP, 7, np.int16), _sdc_affine()), const)
    r, w = _sdc_warned(lambda: lx.sdcflows.au2rads(const, upstream_defects=REPRODUCE))
    rads = [lx.sdcflows.au2rads(p[k]) for k in ("phase1", "phase2")]
    return {
        "constant_nan": np.isnan(r.image.data),
        "notices": w,
        "no_echo_time": _sdc_error(
            lambda: lx.sdcflows.subtract_phases(
                [x.image for x in rads], [{}, {}], upstream_defects=REPRODUCE
            )
        ),
    }


@case("py.sdcflows.phdiff_workflow", covers=("lx.sdcflows.phdiff_workflow",))
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' ``init_phdiff_wf`` with PRELUDE's clean-room original: two phases of a
    phase1/phase2 acquisition to a field map in Hz, every step's file."""
    p = _sdc_phase_files(ctx)
    meta = [{"EchoTime": 0.00492}, {"EchoTime": 0.00738}]
    r = lx.sdcflows.phdiff_workflow(p["mag"], [p["phase1"], p["phase2"]], meta, p["mask"],
                                    out_dir=ctx.out("w"), prelude_implementation="clean-room")  # fmt: skip
    return {
        "phase_diff": Nifti(os.fspath(r.phase_diff.out_file)),
        "unwrapped": r.unwrapped.data,
        "fieldmap": Nifti(os.fspath(r.fieldmap.out_file)),
        "metadata": repr(sorted(r.fieldmap.metadata.items())),
    }


# --- sdcflows' masks, scikit-image and niworkflows (field maps part B) -------------------------

#: The synthetic head of the masks' cases: a bright ellipsoid in dim noise (within 32³).
SHAPE_HEAD = (30, 28, 26)


def _head_file(ctx: Context) -> str:
    """The head as an int16 NIfTI file (2 x 2 x 2.5 mm, axis-aligned)."""
    brain = ellipsoid(SHAPE_HEAD, 4, 5)
    data = np.where(brain, 120 + ints(70, SHAPE_HEAD, 0, 60), ints(71, SHAPE_HEAD, 0, 6))
    path = ctx.out("head.nii.gz")
    lx.save((data.astype(np.int16), affine(SHAPE_HEAD, (2.0, 2.0, 2.5), oblique=False)), path)
    return path


@case(
    "py.skimage",
    covers=("lx.skimage.ball", "lx.skimage.threshold_otsu", "lx.skimage.random_walker"),
)
def _(ctx: Context) -> dict[str, Any]:
    """scikit-image's ball, Otsu threshold (float, integer, histogram) and random walker (a 3-D
    float32 system with float32 zooms in both SciPy orders, a 2-D float64 one with labels out,
    a masked one with SKI-01 corrected and reproduced)."""
    shape = (14, 12, 10)
    data = (ints(80, shape, 0, 1000) / 4000).astype(np.float32)
    data[3:10, 3:9, 2:8] += 1
    labels = np.zeros(shape, np.int8)
    labels[0] = 2
    labels[-1] = 2
    labels[6, 6, 5] = 1
    zooms = np.array([2.0, 2.0, 2.5], np.float32)
    prob = {
        sp: lx.skimage.random_walker(
            data, labels, spacing=zooms, return_full_prob=True, scipy_version=sp
        )
        for sp in ("1.15.3", "1.18.1")
    }
    d2 = (ints(81, (16, 15), 0, 1000) / 1000).astype(np.float64)
    l2 = np.zeros((16, 15), np.int32)
    l2[1, 1] = 1
    l2[12, 11] = 3
    masked = labels.astype(np.int32)
    masked[:, :2, :] = -1
    masked[4, 0, 4] = 1
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        fix = lx.skimage.random_walker(data, masked, spacing=zooms, return_full_prob=True)
        rep = lx.skimage.random_walker(
            data, masked, spacing=zooms, return_full_prob=True, upstream_defects=REPRODUCE
        )
    img = ints(82, (20, 20), 0, 200)
    return {
        "ball3": lx.skimage.ball(3),
        "ball2.5": lx.skimage.ball(2.5, strict_radius=False),
        "otsu.f32": np.asarray(lx.skimage.threshold_otsu(data)),
        "otsu.int": np.asarray(lx.skimage.threshold_otsu(img)),
        "otsu.hist": np.asarray(lx.skimage.threshold_otsu(hist=np.bincount(img.ravel()))),
        "rw.115": prob["1.15.3"],
        "rw.118": prob["1.18.1"],
        "rw.2d": lx.skimage.random_walker(d2, l2, mode="cg_j"),
        "rw.mask.fix": fix,
        "rw.mask.reproduce": rep,
    }


@case("py.skimage.random_walker.nan", covers=("lx.skimage.random_walker",))
def _(ctx: Context) -> dict[str, Any]:
    """Relay 28: the random walker of an image with NaNs (sdcflows' ``brain_masker`` of an image
    whose grey closing is 0 everywhere divides 0 by 0): every weight is a NaN, the conjugate
    gradients' vectors turn NaN and never change again, SciPy runs them to ``maxiter`` and
    larmorx stops there with the same result. A float32 system (float32 zooms) and a float64
    one, both solvers; the NaN is x86-64's default NaN, given by its bits."""
    shape = (12, 10, 9)
    nan = np.array([0xFFC00000], np.uint32).view(np.float32)[0]
    data = (ints(84, shape, 0, 1000) / 1000).astype(np.float32)
    data[2:9, 3:8, 2:7] = nan
    labels = np.zeros(shape, np.int8)
    labels[0] = 2
    labels[-1] = 2
    labels[6, 5, 4] = 1
    zooms = np.array([2.0, 2.0, 2.5], np.float32)
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # convergence not achieved
        for mode in ("cg", "cg_j"):
            out[f"f32.{mode}"] = lx.skimage.random_walker(
                data, labels, spacing=zooms, mode=mode, return_full_prob=True
            )
            out[f"f32.{mode}.labels"] = lx.skimage.random_walker(
                data, labels, spacing=zooms, mode=mode
            )
        out["f64.cg_j"] = lx.skimage.random_walker(
            data.astype(np.float64), labels, mode="cg_j", return_full_prob=True
        )
    return out


@case(
    "py.sdcflows.masks",
    covers=(
        "lx.sdcflows.brain_masker",
        "lx.sdcflows.brain_extraction",
        "lx.sdcflows.binary_dilation",
        "lx.sdcflows.union",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' brain_masker (numpy 2.2's and 2.5's arithmetic, SciPy 1.15's and 1.18's) on
    the synthetic head, BrainExtraction's files, BinaryDilation and Union of its mask."""
    head = _head_file(ctx)
    old = lx.sdcflows.brain_masker(
        head, ctx.out("old_mask.nii.gz"), numpy_version="2.2.6", scipy_version="1.15.2"
    )
    new = lx.sdcflows.brain_extraction(head, out_dir=ctx.out("be"))
    _, dil_path = lx.sdcflows.binary_dilation(new.out_mask, 3, out_dir=ctx.out("dil"))
    _, uni_path = lx.sdcflows.union(new.out_mask, dil_path, out_dir=ctx.out("uni"))
    return {
        "old.probseg": Nifti(old.out_probseg),
        "old.mask": Nifti(old.out_mask),
        "brain": Nifti(new.out_brain),
        "probseg": Nifti(new.out_probseg),
        "mask": Nifti(new.out_mask),
        "dilated": Nifti(dil_path),
        "union": Nifti(uni_path),
    }


@case("py.sdcflows.brain_masker.no_padding", covers=("lx.sdcflows.brain_masker",))
def _(ctx: Context) -> dict[str, Any]:
    """Relay 28: sdcflows' brain_masker with ``padding=0``, corrected (the probabilities of the
    whole grid) and as sdcflows writes it (SDC-46: ``[..., 0:-0, ...]`` is empty, so the mask
    and the probabilities are empty images and the brain is not masked)."""
    head = _head_file(ctx)
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # the SDC-46 notices
        for mode in ("fix", "reproduce"):
            r = lx.sdcflows.brain_masker(
                head, ctx.out(f"{mode}_mask.nii.gz"), 0, upstream_defects=mode
            )
            out[f"{mode}.mask"] = Nifti(r.out_mask)
            out[f"{mode}.probseg"] = Nifti(r.out_probseg)
            out[f"{mode}.brain"] = Nifti(r.out_brain)
    return out


def _magnitude_files(
    ctx: Context,
    oblique: bool = False,
    prefix: str = "",
    zooms: tuple[float, float, float] = (2.0, 2.0, 2.5),
) -> list[str]:
    """Two int16 magnitudes of the synthetic head (the second dimmer and noisier), as a field
    map's magnitude1 and magnitude2."""
    brain = ellipsoid(SHAPE_HEAD, 4, 5)
    aff = affine(SHAPE_HEAD, zooms, oblique=oblique)
    out = []
    for i, (lo, seed) in enumerate(((120, 90), (80, 92))):
        data = np.where(brain, lo + ints(seed, SHAPE_HEAD, 0, 60), ints(seed + 1, SHAPE_HEAD, 0, 9))
        path = ctx.out(f"{prefix}sub-01_magnitude{i + 1}.nii.gz")
        lx.save((data.astype(np.int16), aff), path)
        out.append(path)
    return out


@case(
    "py.niworkflows.intra_modal_merge",
    covers=(
        "lx.niworkflows.intra_modal_merge",
        "lx.niworkflows.as_closest_canonical",
        "lx.niworkflows.reorient",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """niworkflows' IntraModalMerge: sdcflows' magnitude merge (two int16 files, no head
    motion, not reoriented), a field map's (not zero-based), the RAS reorientation of an oblique
    pair, head-motion correction (mcflirt's clean-room original), grand-mean scaling (PIPE-18
    corrected) and one 3D file (passed through)."""
    mags = _magnitude_files(ctx)
    obl = _magnitude_files(ctx, oblique=True, prefix="obl-")
    out: dict[str, Any] = {}
    runs = {
        "magmrg": (mags, {"hmc": False, "to_ras": False}),
        "fmapmrg": (mags, {"hmc": False, "to_ras": False, "zero_based_avg": False}),
        "ras": (obl, {"hmc": False, "to_ras": True}),
        "hmc": (mags, {"hmc": True, "to_ras": False, "hmc_implementation": "clean-room"}),
        "one": (mags[:1], {"hmc": False, "to_ras": False}),
    }
    for name, (files, kw) in runs.items():
        r = lx.niworkflows.intra_modal_merge(files, out_dir=ctx.out(name), **kw)
        out[f"{name}.merged"] = Nifti(r.out_file)
        out[f"{name}.avg"] = Nifti(r.out_avg)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        g = lx.niworkflows.intra_modal_merge(
            mags, hmc=False, to_ras=False, grand_mean_scaling=True, out_dir=ctx.out("gms")
        )
    out["gms.avg"] = Nifti(g.out_avg)
    can = lx.niworkflows.as_closest_canonical(lx.io.load_nibabel(obl[0]))
    out["canonical.data"] = np.asarray(can.data)
    out["canonical.affine"] = np.asarray(can.affine)
    os.makedirs(ctx.out("reor"), exist_ok=True)
    out["reorient"] = Nifti(lx.niworkflows.reorient(obl[1], newpath=ctx.out("reor")))
    return out


@case("py.niworkflows.intra_modal_merge.ras_mask", covers=("lx.niworkflows.intra_modal_merge",))
def _(ctx: Context) -> dict[str, Any]:
    """Relay 28: IntraModalMerge of an oblique pair reoriented to RAS with grand-mean scaling
    inside a mask in the files' own orientation, corrected (PIPE-40: the mask reoriented with
    the series; PIPE-18: the scaling indexed as intended) and as niworkflows computes it (the
    mask not reoriented, numpy's IndexError of niworkflows' own indexing: its message)."""
    obl = _magnitude_files(ctx, oblique=True, prefix="p40-")
    mask = ctx.out("p40-mask.nii.gz")
    brain = ellipsoid(SHAPE_HEAD, 3, 5, shift=3)
    lx.save((brain.astype(np.uint8), affine(SHAPE_HEAD, (2.0, 2.0, 2.5), oblique=True)), mask)
    kw: dict[str, Any] = {"hmc": False, "to_ras": True, "grand_mean_scaling": True}
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # the PIPE-18 and PIPE-40 notices
        r = lx.niworkflows.intra_modal_merge(obl, mask, **kw, out_dir=ctx.out("p40-fix"))
        out["fix.merged"] = Nifti(r.out_file)
        out["fix.avg"] = Nifti(r.out_avg)
        try:
            lx.niworkflows.intra_modal_merge(
                obl, mask, **kw, upstream_defects=REPRODUCE, out_dir=ctx.out("p40-reproduce")
            )
            out["reproduce.error"] = ""
        except IndexError as e:
            out["reproduce.error"] = str(e)
    return out


@case(
    "py.sdcflows.workflows",
    covers=(
        "lx.sdcflows.brainextraction_workflow",
        "lx.sdcflows.magnitude_workflow",
        "lx.sdcflows.fmap_workflow",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' brain-extraction, magnitude and field-map workflows on the synthetic head:
    the brain extraction of one magnitude, the magnitude workflow of two, and the field-map
    workflow from a phase difference (PRELUDE's clean-room original) and from a field map in
    rad/s (smooth fields; 1 mm voxels: a small control grid, so the fits are quick)."""
    mags = _magnitude_files(ctx, zooms=(1.0, 1.0, 1.0))
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        bx = lx.sdcflows.brainextraction_workflow(mags[0], out_dir=ctx.out("bx"))
    for k in ("out_file", "out_mask", "out_probseg", "out_brain"):
        out[f"bx.{k}"] = Nifti(getattr(bx, k))
    out["bx.n4"] = Nifti(bx.n4_file)
    mw = lx.sdcflows.magnitude_workflow(mags, out_dir=ctx.out("mag"))
    out["mag.ref"] = Nifti(mw.fmap_ref)
    out["mag.mask"] = Nifti(mw.fmap_mask)
    brain = ellipsoid(SHAPE_HEAD, 4, 5)
    aff = affine(SHAPE_HEAD, (1.0, 1.0, 1.0), oblique=False)
    # smooth fields (plain arithmetic) inside the head, so the fits converge quickly
    i, j, k = np.indices(SHAPE_HEAD)
    phase = np.where(brain, 1800 + 6 * i - 4 * j + 3 * k, ints(95, SHAPE_HEAD, 0, 4096))
    pd = ctx.out("sub-01_phasediff.nii.gz")
    lx.save((phase.astype(np.int16), aff), pd)
    hz = ctx.out("sub-01_fieldmap.nii.gz")
    field = ((5 * i - 3 * j + 2 * k) - 40).astype(np.float32) / np.float32(4.0)
    lx.save((field, aff), hz)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        fw = lx.sdcflows.fmap_workflow(
            mags,
            [(pd, {"EchoTime1": 0.00492, "EchoTime2": 0.00738})],
            out_dir=ctx.out("fmap-phasediff"),
            prelude_implementation="clean-room",
        )
        mapped = lx.sdcflows.fmap_workflow(
            mags[:1], [(hz, {"Units": "rad/s"})], "mapped", out_dir=ctx.out("fmap-mapped")
        )
    for name, r in (("phasediff", fw), ("mapped", mapped)):
        out[f"fmap.{name}.fmap"] = Nifti(r.fmap)
        out[f"fmap.{name}.coeff"] = Nifti(r.fmap_coeff[0])
        out[f"fmap.{name}.mask"] = Nifti(r.fmap_mask)
    return out


def _epi_pair(ctx: Context, volumes: int = 2) -> list[str]:
    """Two int16 EPI series of the synthetic head (1 mm voxels), the brain shifted one voxel
    each way along the first axis (the phase encoding: ``i`` and ``i-``), with a little noise
    and a dimmer second volume."""
    aff = affine(SHAPE_HEAD, (1.0, 1.0, 1.0), oblique=False)
    out = []
    for name, shift, seed in (("dir-RL", 1, 110), ("dir-LR", -1, 120)):
        brain = ellipsoid(SHAPE_HEAD, 4, 5, shift=shift)
        vols = [
            np.where(
                brain,
                140 - 10 * v + ints(seed + v, SHAPE_HEAD, 0, 30),
                ints(seed + 9, SHAPE_HEAD, 0, 5),
            )
            for v in range(volumes)
        ]
        path = ctx.out(f"sub-01_{name}_epi.nii.gz")
        lx.save((np.stack(vols, axis=-1).astype(np.int16), aff), path)
        out.append(path)
    return out


@case(
    "py.niworkflows.robust_average",
    covers=(
        "lx.niworkflows.robust_average",
        "lx.niworkflows.merge_series",
        "lx.niworkflows.reorient_file",
        "lx.niworkflows.reorient_image",
        "lx.niworkflows.as_reoriented",
        "lx.niworkflows.axcodes2ornt",
        "lx.niworkflows.aff2axcodes",
        "lx.niworkflows.ornt_transform",
        "lx.niworkflows.squeeze_image",
        "lx.niworkflows.four_to_three",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """niworkflows' RobustAverage (3dvolreg's replica; numpy 2.2's and 2.5's arithmetic; without
    registration, selected volumes, without the positive clip), MergeSeries (with a tolerance)
    and ReorientImage; nibabel's orientation helpers."""
    epis = _epi_pair(ctx, volumes=3)
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for name, kw in (
            ("afni", {}),
            ("afni.np22", {"numpy_version": "2.2.6"}),
            ("none", {"mc_method": None, "nonnegative": False}),
            ("mask", {"t_mask": [True, False, True], "two_pass": False}),
        ):
            r = lx.niworkflows.robust_average(epis[0], out_dir=ctx.out(f"ravg-{name}"), **kw)
            out[f"ravg.{name}.average"] = Nifti(r.out_file)
            out[f"ravg.{name}.sliced"] = Nifti(r.out_volumes)
            out[f"ravg.{name}.drift"] = np.asarray(r.out_drift)
    merged = lx.niworkflows.merge_series(epis, affine_tolerance=1e-4, out_dir=ctx.out("merge"))
    out["merged"] = Nifti(merged)
    out["reoriented"] = Nifti(
        lx.niworkflows.reorient_file(merged, target_ornt="PIL", newpath=ctx.out("reor"))
    )
    img = lx.io.load_nibabel(epis[1])
    vols = lx.niworkflows.four_to_three(lx.niworkflows.squeeze_image(img))
    out["volume1"] = np.asarray(vols[1].data)
    ras = lx.niworkflows.reorient_image(vols[0], "LPS")
    out["lps.data"] = np.asarray(ras.data)
    out["lps.affine"] = np.asarray(ras.affine)
    xfm = lx.niworkflows.ornt_transform(
        lx.niworkflows.axcodes2ornt(lx.niworkflows.aff2axcodes(img.affine)),
        lx.niworkflows.axcodes2ornt(("A", "I", "L")),
    )
    out["air"] = np.asarray(lx.niworkflows.as_reoriented(vols[0], xfm).data)
    return out


@case(
    "py.sdcflows.pepolar",
    covers=(
        "lx.sdcflows.get_trt",
        "lx.sdcflows.get_readout_time",
        "lx.sdcflows.select_pe_volumes",
        "lx.sdcflows.sort_pe_blips",
        "lx.sdcflows.uniform_grid",
        "lx.sdcflows.pad_slices",
        "lx.sdcflows.reorient_image_and_metadata",
        "lx.sdcflows.select_topup_config",
        "lx.sdcflows.topup_config_file",
        "lx.sdcflows.topup_node",
        "lx.sdcflows.topup_mats_to_world",
        "lx.sdcflows.topup_workflow",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' PEPOLAR estimation on a synthetic pair: init_topup_wf in 2.15's wiring (sdcflows'
    quick configuration) and 2.17.1's (a given configuration; debug: ApplyCoeffsField with
    TOPUP's matrices), topup's clean-room original; the steps on their own (a resampled grid, an
    odd slice count, LAS, the readout times)."""
    epis = _epi_pair(ctx)
    metas = [
        {"PhaseEncodingDirection": "i", "TotalReadoutTime": 0.05},
        {"PhaseEncodingDirection": "i-", "EffectiveEchoSpacing": 0.0005},
    ]
    out: dict[str, Any] = {}
    cfg = lx.sdcflows.topup_config_file("b02b0_2_quick.cnf")
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        w15 = lx.sdcflows.topup_workflow(
            epis, metas, wiring="2.15", sloppy=True, out_dir=ctx.out("w15"),
            topup_implementation="clean-room",
        )  # fmt: skip
        w17 = lx.sdcflows.topup_workflow(
            epis, metas, wiring="2.17", topup_config=cfg, debug=True, max_vols_per_pe=1,
            out_dir=ctx.out("w17"), topup_implementation="clean-room",
        )  # fmt: skip
    for name, w in (("w15", w15), ("w17", w17)):
        out[f"{name}.fmap"] = Nifti(w.fmap)
        out[f"{name}.coeff"] = Nifti(w.fmap_coeff[0])
        out[f"{name}.ref"] = Nifti(w.fmap_ref)
        out[f"{name}.mask"] = Nifti(w.fmap_mask)
    out["w17.xfms"] = np.asarray(w17.nodes["convert_xfms"])
    out["trt"] = np.asarray([lx.sdcflows.get_readout_time(m, epis[0]).readout_time for m in metas])
    sel = lx.sdcflows.select_pe_volumes(epis, ["x", "x-"], [0.05, 0.05], 1, out_dir=ctx.out("sel"))
    srt = lx.sdcflows.sort_pe_blips(sel.out_data, ["x-", "x"], [0.04, 0.05])
    out["sorted"] = np.asarray(
        [os.path.basename(p) == os.path.basename(sel.out_data[1]) for p in srt.out_data]
    )
    small = ctx.out("small.nii.gz")
    aff = affine((16, 15, 13), (1.6, 1.7, 1.9), oblique=True)
    lx.save((ints(130, (16, 15, 13), 0, 900).astype(np.int16), aff), small)
    grid = lx.sdcflows.uniform_grid([sel.out_data[0], small], out_dir=ctx.out("grid"))
    out["regrid"] = Nifti(grid.out_data[1])
    padded, _ = lx.sdcflows.pad_slices(small, out_dir=ctx.out("pad"))
    out["padded"] = Nifti(padded)
    las, pe = lx.sdcflows.reorient_image_and_metadata(small, "las", ["j-"], out_dir=ctx.out("las"))
    out["las"] = Nifti(las)
    out["las.pe"] = np.asarray(["ijk".index(pe[0][0])])
    out["mats"] = np.asarray(lx.sdcflows.topup_mats_to_world(w15.xfms, w15.nodes["to_las"][0]))
    out["tier"] = np.asarray(
        [int(os.path.basename(lx.sdcflows.select_topup_config(small, True))[6])]
    )
    out["topup.cmd"] = np.asarray([len(w15.nodes["topup"].cmdline)])
    return out


@case("py.niworkflows.intensity_clip", covers=("lx.niworkflows.intensity_clip",))
def _(ctx: Context) -> dict[str, Any]:
    """niworkflows' IntensityClip: the defaults (int16), uint8 inverted, float32 without the
    positive-only percentiles, with numpy 2.2's and 2.5's percentile arithmetic."""
    head = _head_file(ctx)
    out = {}
    for name, kw in (
        ("int16", {}),
        ("uint8", {"dtype": "uint8", "invert": True, "p_min": 10.0, "p_max": 99.9}),
        ("float32", {"dtype": "float32", "nonnegative": False}),
    ):
        for npv in ("2.2.6", "2.5.4"):
            r = lx.niworkflows.intensity_clip(
                head, out_dir=ctx.out(f"{name}-{npv}"), numpy_version=npv, **kw
            )
            out[f"{name}.{npv}"] = Nifti(r.out_file)
    return out


@case(
    "py.niworkflows.skullstrip",
    covers=(
        "lx.niworkflows.skullstrip_bold_workflow",
        "lx.niworkflows.apply_mask",
        "lx.niworkflows.copy_xform",
        "lx.niworkflows.copy_header",
        "lx.niworkflows.key_select",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """niworkflows' init_skullstrip_bold_wf on the synthetic head (BET's and fslmaths' clean-room
    originals: the replicas are not installed everywhere; 3dAutomask's replica), ApplyMask with a
    4D image, _copyxform onto an oblique image, CopyHeader, KeySelect."""
    head = _head_file(ctx)
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        ss = lx.niworkflows.skullstrip_bold_workflow(
            head,
            out_dir=ctx.out("ss"),
            bet_implementation="clean-room",
            maths_implementation="clean-room",
        )
    for name in ("bet_brain", "bet_mask", "automask_mask", "automask_brain", "mask_file"):
        out[f"ss.{name}"] = Nifti(getattr(ss, name))
    out["ss.masked"] = Nifti(ss.skull_stripped_file)
    epi = _epi_pair(ctx)[0]
    mask4 = ctx.out("mask4.nii.gz")
    lx.save(
        (
            ellipsoid(SHAPE_HEAD, 3, 5).astype(np.uint8),
            affine(SHAPE_HEAD, (1.0, 1.0, 1.0), oblique=False),
        ),
        mask4,
    )
    out["masked4d"] = Nifti(lx.niworkflows.apply_mask(epi, mask4, out_dir=ctx.out("am4")))
    obl = ctx.out("oblique.nii.gz")
    lx.save(
        (
            ints(91, (12, 11, 10), 0, 50).astype(np.float32),
            affine((12, 11, 10), (1.5, 1.6, 2.0), oblique=True),
        ),
        obl,
    )
    fixed = ctx.out("fixed.nii.gz")
    lx.save(
        (ints(92, (12, 11, 10), 0, 50).astype(np.int16), affine((12, 11, 10), (1.0, 1.0, 1.0))),
        fixed,
    )
    out["copyxform"] = Nifti(lx.niworkflows.copy_xform(obl, fixed, message="golden"))
    out["copyheader"] = Nifti(lx.niworkflows.copy_header(obl, mask4, out_dir=ctx.out("ch")))
    sel = lx.niworkflows.key_select(["a", "b", "c"], "b", fmap=[1, 2, 3], ref=["x", "y", "z"])
    out["keyselect"] = np.asarray([sel["fmap"], ord(sel["ref"]), ord(sel["key"])])
    return out


@case(
    "py.sdcflows.coeff2epi",
    covers=("lx.sdcflows.coeff2epi_workflow", "lx.sdcflows.registration_settings"),
)
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' init_coeff2epi_wf on the synthetic EPI pair (the field map's reference the
    first, the target the second, their brains as masks), sdcflows' sloppy settings, with debug's
    warped images (their x-forms copied) and an ANTs seed."""
    epis = _epi_pair(ctx, volumes=1)
    masks = []
    for i, shift in enumerate((1, -1)):
        m = ctx.out(f"mask{i}.nii.gz")
        lx.save(
            (
                ellipsoid(SHAPE_HEAD, 4, 5, shift=shift).astype(np.uint8),
                affine(SHAPE_HEAD, (1.0, 1.0, 1.0), oblique=False),
            ),
            m,
        )
        masks.append(m)
    refs = []
    for i, e in enumerate(epis):
        img = lx.io.load_nibabel(e)
        r = ctx.out(f"ref{i}.nii.gz")
        lx.io.save_nibabel(lx.Image(np.asarray(img.data)[..., 0], img.affine, None), r)
        refs.append(r)
    res = lx.sdcflows.coeff2epi_workflow(
        refs[1], masks[1], refs[0], masks[0], sloppy=True, debug=True,
        ants_random_seed=42, out_dir=ctx.out("c2e"),
    )  # fmt: skip
    out: dict[str, Any] = {
        "xfm": lx.transforms.read(res.target2fmap_xfm[0])[0].parameters,
        "warped": Nifti(res.target_ref),
        "dil": Nifti(res.dilate_fmap_mask),
        "settings": np.asarray(
            [len(lx.sdcflows.registration_settings("sd_syn.json").read_bytes())]
        ),
    }
    return out


# --- fMRIPrep's field-map steps of the BOLD workflows --------------------------------------------


def _coeff_grid(ctx: Context) -> tuple[str, str, str, str]:
    """A B-spline coefficient grid (LAS, 12 mm knots), its field map's reference (LAS, 3 mm,
    inside the grid), a LAS target (2.5 mm) and an ITK transform with a small shear (not aligned
    with the grid: fMRIPrep's resampled path)."""
    las = np.diag([-12.0, 12.0, 12.0, 1.0])
    las[:3, 3] = (48.0, -54.0, -42.0)
    coeff = ctx.out("fmap_coeff.nii.gz")
    lx.io.save_nibabel(
        lx.Image((ints(140, (9, 10, 8), -64, 65) / 2).astype(np.float32), las, None), coeff
    )
    ref_aff = np.diag([-3.0, 3.0, 3.0, 1.0])
    ref_aff[:3, 3] = (36.0, -42.0, -30.0)
    fref = ctx.out("fmap_ref.nii.gz")
    lx.io.save_nibabel(
        lx.Image(ints(141, (24, 26, 20), 0, 100).astype(np.int16), ref_aff, None), fref
    )
    t_aff = np.diag([-2.5, 2.5, 3.0, 1.0])
    t_aff[:3, 3] = (30.0, -35.0, -24.0)
    target = ctx.out("boldref.nii.gz")
    lx.io.save_nibabel(
        lx.Image(ints(142, (24, 28, 16), 0, 200).astype(np.int16), t_aff, None), target
    )
    xfm = ctx.out("boldref2fmap.txt")
    lx.transforms.write(
        xfm,
        ItkTransform(
            "AffineTransform_double_3_3",
            np.array([1.0, 0.03, 0.0, -0.02, 1.0, 0.01, 0.0, 0.0, 1.0, 1.25, -0.5, 0.75]),
            np.array([0.5, -1.0, 2.0]),
        ),
    )
    return coeff, fref, target, xfm


@case(
    "py.transforms.reconstruct_fieldmap",
    covers=(
        "lx.transforms.reconstruct_fieldmap",
        "lx.transforms.reconstruct_fieldmap_node",
        "lx.transforms.aligned",
        "lx.transforms.as_affine",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """fMRIPrep's ReconstructFieldmap: the resampled path (a sheared transform, inverted: the
    field on the reference's positive grid, then nitransforms' cubic resampling onto the LAS
    target) and the direct path (the identity: the B-spline sum on the projected target), with
    PIPE-21 corrected (the target's grid) and reproduced (mirrored along x, fMRIPrep's)."""
    coeff, fref, target, xfm = _coeff_grid(ctx)
    res = lx.transforms.reconstruct_fieldmap_node(
        [coeff], target, fref, [xfm], [True], out_dir=ctx.out("rec")
    )
    out: dict[str, Any] = {"resampled": Nifti(str(res.out_file))}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for mode in ("fix", "reproduce"):
            img = lx.transforms.reconstruct_fieldmap(
                coeff, fref, target, None, upstream_defects=mode, n_threads=2
            )
            out[f"direct.{mode}"] = np.ascontiguousarray(img.data)
            out[f"direct.{mode}.affine"] = img.affine
    chain = lx.transforms.load_transforms([xfm, xfm], [True, False])
    combined = lx.transforms.as_affine(chain)
    out["as_affine"] = combined.matrix
    out["aligned"] = np.asarray(
        [
            lx.transforms.aligned(combined.matrix, np.eye(4)),
            lx.transforms.aligned(np.eye(4), np.diag([-2.0, 3.0, 1.0, 1.0])),
        ]
    )
    return out


@case("py.transforms.distortion_parameters", covers=("lx.transforms.distortion_parameters",))
def _(ctx: Context) -> dict[str, Any]:
    """fMRIPrep's DistortionParameters: the readout time from the echo spacing and the number of
    phase-encoding steps, the estimated one, a fallback, and no readout time (PIPE-20: None)."""
    epi = ctx.out("epi.nii.gz")
    lx.io.save_nibabel(lx.Image(np.zeros((8, 10, 6), np.float32), np.eye(4), None), epi)
    base = {"PhaseEncodingDirection": "j-"}
    rows = []
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for meta, fb in (
            ({"EffectiveEchoSpacing": 0.000625, **base}, None),
            ({"EstimatedEffectiveEchoSpacing": 0.00075, **base}, "estimated"),
            (dict(base), 0.0375),
            (dict(base), None),
        ):
            r = lx.transforms.distortion_parameters(meta, epi, fb)
            rows.append(
                [
                    np.nan if r.readout_time is None else r.readout_time,
                    -1.0 if r.pe_direction is None else float(len(r.pe_direction)),
                ]
            )
    return {"params": np.asarray(rows, dtype=np.float64)}


@case("py.niworkflows.concatenate_xfms", covers=("lx.niworkflows.concatenate_xfms",))
def _(ctx: Context) -> dict[str, Any]:
    """niworkflows' ConcatenateXFMs: an ITK text and a MATLAB file combined (numpy's products),
    written with nitransforms' "%g" (six digits, the centre folded in), with the inverse."""
    txt, mat = ctx.out("a.txt"), ctx.out("b.mat")
    lx.transforms.write(txt, AFFINE_XFM)
    lx.transforms.write(
        mat,
        ItkTransform(
            "AffineTransform_double_3_3",
            np.array([0.99, 0.02, -0.01, -0.03, 1.01, 0.02, 0.01, -0.02, 0.98, -0.75, 1.5, 2.25]),
            np.array([1.0, -2.0, 0.5]),
        ),
    )
    res = lx.niworkflows.concatenate_xfms([txt, mat], inverse=True, out_dir=ctx.out("cat"))
    return {
        "affine": res.affine,
        "text": res.text,
        "inverse_text": res.inverse_text,
    }


# --- larmorprepx: fMRIPrep's field-map nodes of a BOLD run ----------------------------------


@case(
    "py.larmorprepx.fieldmaps",
    covers=(
        "lx.pipelines.larmorprepx.fieldmaps.bold_fit_fieldmap",
        "lx.pipelines.larmorprepx.fieldmaps.resampling_fieldmap",
        "lx.pipelines.larmorprepx.fieldmaps.select_ref",
        "lx.pipelines.larmorprepx.fieldmaps.gen_inverses",
        "lx.pipelines.larmorprepx.fieldmaps.fieldmap_jacobian",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """fMRIPrep's field-map nodes of a BOLD fit on the synthetic EPI pair (the field map's
    reference the first, the BOLD the second; 8 mm B-spline knots; a single-band reference
    chosen; sloppy registration with a seed; BET's and fslmaths' clean-room originals) with a
    sink copying the derivatives, the same with the transform given, a resampling workflow's
    nodes onto a 2 mm grid through one more affine, and PIPE-20 (no readout time) reproduced."""
    from larmorx.pipelines.larmorprepx import fieldmaps as fm

    epis = _epi_pair(ctx, volumes=1)
    masks, refs = [], []
    for i, (e, shift) in enumerate(zip(epis, (1, -1), strict=True)):
        m = ctx.out(f"fmask{i}.nii.gz")
        lx.save(
            (
                ellipsoid(SHAPE_HEAD, 4, 5, shift=shift).astype(np.uint8),
                affine(SHAPE_HEAD, (1.0, 1.0, 1.0), oblique=False),
            ),
            m,
        )
        masks.append(m)
        img = lx.io.load_nibabel(e)
        r = ctx.out(f"fref{i}.nii.gz")
        lx.io.save_nibabel(lx.Image(np.asarray(img.data)[..., 0], img.affine, None), r)
        refs.append(r)
    coeff = ctx.out("sub-01_fmapid-auto00000_desc-coeff_fieldmap.nii.gz")
    lx.io.save_nibabel(
        lx.Image(
            (ints(150, (6, 6, 6), -40, 41) / 4).astype(np.float32),
            affine((6, 6, 6), (8.0, 8.0, 8.0), oblique=False),
            None,
        ),
        coeff,
    )
    estimates = fm.FieldmapEstimates(
        fmap_id=["auto_00000", "auto_00001"],
        fmap_ref=[refs[0], refs[1]],
        fmap_coeff=[[coeff], [coeff]],
        fmap_mask=[masks[0], masks[1]],
        sdc_method=["PEB/PEPOLAR (phase-encoding based / PE-POLARity)", "FMB"],
    )
    meta = {"PhaseEncodingDirection": "i", "EffectiveEchoSpacing": 0.0005}

    def sink(req: Any) -> str:
        folder = Path(ctx.out("derivatives"))
        folder.mkdir(exist_ok=True)
        dst = folder / f"{req.role}{''.join(Path(req.in_file).suffixes)}"
        shutil.copyfile(req.in_file, dst)
        return str(dst)

    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        fit = fm.bold_fit_fieldmap(
            epis[1], meta, "auto_00000", estimates, refs[1], refs[1], masks[1],
            out_dir=ctx.out("fit"), sbref_files=[refs[1]], jacobian=True, sloppy=True,
            ants_random_seed=42, sink=sink, fsl_implementation="clean-room", n_threads=2,
        )  # fmt: skip
        pre = fm.bold_fit_fieldmap(
            epis[1], meta, "auto_00000", estimates, refs[1], refs[1], masks[1],
            out_dir=ctx.out("pre"), boldref2fmap_xfm=fit.boldref2fmap_xfm,
            fsl_implementation="clean-room",
        )  # fmt: skip
        target = ctx.out("t1w_ref.nii.gz")
        lx.save(
            (
                np.zeros((16, 15, 14), np.int16),
                affine((16, 15, 14), (2.0, 2.0, 2.0), oblique=False),
            ),
            target,
        )
        to_anat = ctx.out("boldref2anat.txt")
        lx.transforms.write(to_anat, AFFINE_XFM)
        rs = fm.resampling_fieldmap(
            "auto_00000", estimates, target, fit.boldref2fmap_xfm, meta, epis[1], [to_anat],
            out_dir=ctx.out("rs"),
        )  # fmt: skip
        p20 = fm.bold_fit_fieldmap(
            epis[1], {"PhaseEncodingDirection": "i"}, "auto_00000", estimates, refs[1], refs[1],
            masks[1], out_dir=ctx.out("p20"), boldref2fmap_xfm=fit.boldref2fmap_xfm,
            fsl_implementation="clean-room", upstream_defects="reproduce",
        )  # fmt: skip
    out["fit.xfm"] = Path(fit.boldref2fmap_xfm).read_text(encoding="utf-8")
    for name in ("fieldmap", "unwarped_boldref", "coreg_boldref", "bold_mask"):
        out[f"fit.{name}"] = Nifti(getattr(fit, name))
        out[f"pre.{name}"] = Nifti(getattr(pre, name))
    out["fit.params"] = np.asarray([fit.readout_time, float(len(fit.pe_direction))])
    out["rs.fieldmap"] = Nifti(rs.out_file)
    out["rs.inverse"] = np.asarray(rs.inverse)
    out["p20.unwarped"] = Nifti(p20.unwarped_boldref)
    out["helpers"] = np.asarray(
        [
            fit.sdc_boldref == refs[1],
            fm.select_ref([], [refs[0]]) == refs[0],
            fm.gen_inverses(None) == [True],
            fm.fieldmap_jacobian("PEPOLAR"),
            fm.fieldmap_jacobian("PHASEDIFF"),
            fm.fieldmap_jacobian("MAPPED", force=["fmap-jacobian"]),
            p20.readout_time is None,
        ]
    )
    try:
        fm.bold_fit_fieldmap(
            epis[1], {"PhaseEncodingDirection": "i"}, "auto_00000", estimates, refs[1],
            refs[1], masks[1], out_dir=ctx.out("err"), boldref2fmap_xfm=fit.boldref2fmap_xfm,
        )  # fmt: skip
        out["pipe20.error"] = ""
    except fm.FieldmapMetadataError as err:
        out["pipe20.error"] = str(err).split(" (")[0]
    return out


# --- SciPy's affine_transform; sdcflows' SyN preprocessing and niworkflows' EPI reference ----


@case("py.ndimage.affine_transform", covers=("lx.ndimage.affine_transform",))
def _(ctx: Context) -> dict[str, Any]:
    """A general matrix (SciPy 1.16's and 1.15's order of its sums), a diagonal given as a
    vector (``zoom_shift``) and a homogeneous 4 x 4 matrix, at orders 0, 1 and 3, an integer
    output and two boundary modes."""
    data = _ndimage_input()
    m = np.array([[0.75, 0.125, 0.0], [-0.0625, 0.875, 0.25], [0.03125, 0.0, 1.125]])
    off = np.array([0.5, -1.25, 0.75])
    out: dict[str, Any] = {}
    for order in (0, 1, 3):
        for spv in ("1.15.3", "1.18.1"):
            out[f"matrix.{order}.{spv}"] = lx.ndimage.affine_transform(
                data, m, off, output_shape=(13, 9, 8), order=order, scipy_version=spv
            )
        out[f"zoom.{order}"] = lx.ndimage.affine_transform(
            data, np.array([1 / 3, 0.5, 1.25]), off, output_shape=(20, 18, 6), order=order,
            mode="nearest",
        )  # fmt: skip
    h = np.eye(4)
    h[:3, :3] = m
    h[:3, 3] = off
    out["homogeneous.int16"] = lx.ndimage.affine_transform(
        data.astype(np.int16), h, output=np.int16, order=0, mode="grid-constant", cval=-3.0
    )
    return out


def _syn_inputs(ctx: Context) -> dict[str, Any]:
    """A 4-volume oblique EPI series (beyond 28.6 degrees: sdcflows makes it plumb), a T1w-like
    head (1.5 mm, axis-aligned), its brain mask, an MNI-to-T1w affine and a coarse prior on the
    atlas's grid."""
    shape = SHAPE_HEAD
    brain = ellipsoid(shape, 4, 5)
    vols = [
        np.where(brain, 220 - (40 if v == 0 else 0) + ints(200 + v, shape, 0, 25), ints(209, shape, 0, 6))
        for v in range(4)
    ]  # fmt: skip
    epi = ctx.out("sub-01_task-rest_bold.nii.gz")
    lx.save((np.stack(vols, axis=-1).astype(np.int16), affine(shape, (2.5, 2.5, 2.75))), epi)
    ashape = (32, 30, 28)
    anat = ctx.out("sub-01_desc-preproc_T1w.nii.gz")
    aff = affine(ashape, (2.25, 2.25, 2.5), oblique=False)
    lx.save((phantom(ashape, 210).astype(np.int16), aff), anat)
    mask = ctx.out("sub-01_desc-brain_mask.nii.gz")
    lx.save((ellipsoid(ashape, 7, 10).astype(np.uint8), aff), mask)
    xfm = ctx.out("from-MNI_to-T1w.txt")
    lx.transforms.write(
        xfm,
        ItkTransform(
            "AffineTransform_double_3_3",
            np.array([1.0, 0.02, 0.0, -0.01, 1.0, 0.0, 0.0, 0.0, 1.0, 1.5, -2.0, 0.5]),
            np.array([0.0, 0.0, 0.0]),
        ),
    )
    prior = ctx.out("prior.nii.gz")
    paff = np.diag([8.0, 8.0, 8.0, 1.0])
    paff[:3, 3] = (1.0, 1.0, 1.0)
    lx.save(((ints(211, (32, 32, 32), 0, 8)).astype(np.float32), paff), prior)
    return {"epi": epi, "anat": anat, "mask": mask, "xfm": xfm, "prior": prior}


@case(
    "py.sdcflows.syn_preprocessing",
    covers=(
        "lx.sdcflows.syn_preprocessing_workflow",
        "lx.sdcflows.deoblique",
        "lx.sdcflows.reoblique",
        "lx.sdcflows.set_dtype",
        "lx.sdcflows.merge_meta",
        "lx.sdcflows.obliquity",
        "lx.sdcflows.fmap_atlas",
        "lx.sdcflows.fmap_atlas_affine",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' init_syn_preprocessing_wf as fMRIPrep calls it (non-steady states detected, the
    prior: a synthetic one through sdcflows' atlas affine), Reoblique of its plumb reference, and
    the atlas's checksum refusing another file."""
    inp = _syn_inputs(ctx)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        res = lx.sdcflows.syn_preprocessing_workflow(
            [inp["epi"]], [{"PhaseEncodingDirection": "j-"}], inp["anat"], inp["mask"], inp["xfm"],
            out_dir=ctx.out("syn"), auto_bold_nss=True, prior_file=inp["prior"],
            ants_random_seed=7,
        )  # fmt: skip
    out: dict[str, Any] = {
        name: Nifti(getattr(res, name))
        for name in ("deob_epi", "sampling_ref", "epi_mask", "anat_ref", "anat_mask", "sd_prior")
    }
    out["epi_ref"] = Nifti(res.epi_ref[0])
    out["xfm"] = lx.transforms.read(res.epi2anat_xfm[0])[0].parameters
    out["meta"] = np.asarray([ord(c) for c in res.epi_ref[1]["PhaseEncodingDirection"]])
    out["plumb"] = np.asarray(
        [lx.sdcflows.obliquity(lx.io.load_nibabel(p).affine).max() > 0.5 for p in (inp["epi"], res.deob_epi)]
    )  # fmt: skip
    field = ctx.out("field.nii.gz")
    lx.io.save_nibabel(
        lx.Image(ints(212, SHAPE_HEAD, -40, 40).astype(np.float32), lx.io.load_nibabel(res.deob_epi).affine, None),
        field,
    )  # fmt: skip
    epi3 = ctx.out("epi3.nii.gz")
    img = lx.io.load_nibabel(inp["epi"])
    lx.io.save_nibabel(lx.Image(np.asarray(img.data)[..., 0], img.affine, img.header), epi3)
    r = lx.sdcflows.reoblique(epi3, res.deob_epi, field, res.epi_mask, out_dir=ctx.out("reob"))
    out["reob.epi"] = Nifti(r[0])
    out["reob.field"] = Nifti(r[1])
    out["reob.mask"] = Nifti(r[2])
    out["int16"] = np.asarray([lx.sdcflows.set_dtype(epi3) == epi3])
    out["atlas_affine"] = File(lx.sdcflows.fmap_atlas_affine())
    old = os.environ.get("LARMORX_SDCFLOWS_ATLAS")
    os.environ["LARMORX_SDCFLOWS_ATLAS"] = inp["prior"]
    try:
        lx.sdcflows.fmap_atlas()
        refused = False
    except ValueError:
        refused = True
    finally:
        if old is None:
            os.environ.pop("LARMORX_SDCFLOWS_ATLAS", None)
        else:
            os.environ["LARMORX_SDCFLOWS_ATLAS"] = old
    out["atlas_refused"] = np.asarray([refused])
    return out


@case(
    "py.sdcflows.syn_sdc",
    covers=(
        "lx.sdcflows.syn_sdc_workflow",
        "lx.sdcflows.warp_dir",
        "lx.sdcflows.mm2vox",
        "lx.sdcflows.adjust_zooms",
        "lx.sdcflows.norm_lap",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' init_syn_sdc_wf on init_syn_preprocessing_wf's outputs of the synthetic head
    (the registration seeded; the sloppy settings, the B-spline fit at 4 mm, debug's warped
    images and interval volumes, Laplacian weights clipped to 0.5: fMRIPrep's call differs only
    by its settings file), its helpers' values, _warp_dir on a fixed grid in S, R, A order
    (SDC-16) and _norm_lap's constant image (SDC-14), each fixed and reproduced."""
    inp = _syn_inputs(ctx)
    meta = {"PhaseEncodingDirection": "j-", "TotalReadoutTime": 0.0315}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        pre = lx.sdcflows.syn_preprocessing_workflow(
            [inp["epi"]], [meta], inp["anat"], inp["mask"], inp["xfm"], out_dir=ctx.out("pre"),
            auto_bold_nss=True, prior_file=inp["prior"], ants_random_seed=7,
        )  # fmt: skip
        res = lx.sdcflows.syn_sdc_workflow(
            pre.epi_ref, pre.epi_mask, pre.anat_ref, pre.anat_mask, pre.sd_prior,
            out_dir=ctx.out("syn"), name="wf_auto_00000", sloppy=True, debug=True,
            laplacian_weight=(0.3, 0.7), ants_random_seed=7,
        )  # fmt: skip
    out: dict[str, Any] = {
        name: Nifti(getattr(res, name)) for name in ("fmap", "fmap_ref", "fmap_mask")
    }
    out["fmap_coeff"] = Nifti(res.fmap_coeff[0])
    out["warped"] = Nifti(res.files["syn_warped_image"])
    for name in ("lap_anat_norm", "lap_epi_norm", "epi_umask", "extract_field", "zooms_field"):
        out[name] = Nifti(res.files[name])
    out["ro"] = np.asarray([res.readout_time])
    out["warp_dir"] = np.asarray(
        lx.sdcflows.warp_dir(res.files["clip_epi"], pre.anat_ref, "j-", nlevels=3)
    )
    sra = ctx.out("sra.nii.gz")
    perm = np.zeros((4, 4))
    perm[2, 0] = perm[0, 1] = perm[1, 2] = 2.0
    perm[3, 3] = 1.0
    lx.save((np.zeros((5, 6, 7), np.float32), perm), sra)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        out["sdc16"] = np.asarray(
            [lx.sdcflows.warp_dir(res.files["clip_epi"], sra, "j-", 1, upstream_defects=m)[0] for m in ("fix", "reproduce")]
        )  # fmt: skip
    cfg = json.loads(lx.sdcflows.registration_settings("sd_syn_sloppy.json").read_text())
    out["mm2vox"] = np.asarray(
        lx.sdcflows.mm2vox(res.files["clip_epi"], pre.anat_ref, "i", cfg), dtype=np.float64
    )
    out["zooms"] = np.asarray(
        [*lx.sdcflows.adjust_zooms(pre.anat_ref, pre.epi_ref[0]), *res.zooms], dtype=np.float64
    )
    flat = ctx.out("flat.nii.gz")
    lx.save((np.full((6, 5, 4), 3.0, dtype=np.float32), np.eye(4)), flat)
    errors = []
    for mode in ("fix", "reproduce"):
        try:
            lx.sdcflows.norm_lap(flat, out_dir=ctx.out("flat"), upstream_defects=mode)
            errors.append(0)
        except ValueError:
            errors.append(1)
        except IndexError:
            errors.append(2)
    out["sdc14"] = np.asarray(errors)
    return out


@case(
    "py.niworkflows.epi_reference",
    covers=(
        "lx.niworkflows.epi_reference_workflow",
        "lx.niworkflows.validate_image",
        "lx.niworkflows.nonsteady_states_detector",
        "lx.niworkflows.is_outlier",
        "lx.niworkflows.binarize",
        "lx.niworkflows.generate_sampling_reference",
        "lx.niworkflows.resample_img_nearest",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """niworkflows' ValidateImage (a valid header, a missing sform, no x-form at all),
    NonsteadyStatesDetector and nipype's is_outlier (PIPE-23 fixed and reproduced), Binarize,
    GenerateSamplingReference (nilearn 0.14 and 0.11, a field-of-view mask, a target resolution,
    xform code 4), nilearn 0.11's whole-voxel copy, and init_epi_reference_wf (one input; two
    need mri_robust_template)."""
    inp = _syn_inputs(ctx)
    out: dict[str, Any] = {}
    img = lx.io.load_nibabel(inp["epi"])
    hdr = img.header
    assert hdr is not None
    for name, fields in (
        ("valid", {}),
        ("sform0", {"sform_code": 0}),
        ("none", {"sform_code": 0, "qform_code": 0}),
    ):
        p = ctx.out(f"val_{name}.nii.gz")
        lx.io.save_nibabel(lx.Image(img.data, img.affine, hdr.replace(**fields)), p)
        v = lx.niworkflows.validate_image(p, out_dir=ctx.out(f"v_{name}"))
        out[f"validate.{name}"] = Nifti(v.out_file)
        out[f"validate.{name}.report"] = File(v.out_report)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        nss = lx.niworkflows.nonsteady_states_detector(inp["epi"], n_volumes=10)
        out["nss"] = np.asarray([*nss.t_mask, nss.n_dummy])
        flat = np.asarray([5.0, 5.0, 5.0, 9.0, 5.0], dtype=np.float32)
        out["is_outlier"] = np.asarray(
            [
                lx.niworkflows.is_outlier(np.asarray([9.0, 8.5, 1.0, 1.2, 0.9, 1.1, 1.0])),
                lx.niworkflows.is_outlier(flat),
                lx.niworkflows.is_outlier(flat, upstream_defects="reproduce"),
            ]
        )
        b = lx.niworkflows.binarize(inp["prior"], 3.0, out_dir=ctx.out("bin"))
        out["binarize.masked"] = Nifti(b.out_file)
        out["binarize.mask"] = Nifti(b.out_mask)
        for tag, kw in (
            ("0.14", {}),
            ("0.11", {"nilearn_version": "0.11.1", "scipy_version": "1.15.3"}),
            ("fov", {"fov_mask": None}),
            ("res", {"target_resolution": (2.0, 2.5, 3.0), "xform_code": 4}),
        ):
            if "fov_mask" in kw:
                fm = ctx.out("fov_mask.nii.gz")
                lx.save((ellipsoid(SHAPE_HEAD, 1, 2).astype(np.uint8), img.affine), fm)
                kw = {"fov_mask": fm}
            ref3 = ctx.out(f"epi3_{tag}.nii.gz")
            lx.io.save_nibabel(lx.Image(np.asarray(img.data)[..., 0], img.affine, hdr), ref3)
            out[f"sampling.{tag}"] = Nifti(
                lx.niworkflows.generate_sampling_reference(ref3, inp["anat"], out_dir=ctx.out(f"s_{tag}"), **kw)
            )  # fmt: skip
        anat = lx.io.load_nibabel(inp["anat"])
        shifted = np.array(anat.affine, copy=True)
        shifted[:3, 3] += (3.0, -1.5, 4.5)
        copy = lx.niworkflows.resample_img_nearest(
            anat, shifted, (30, 30, 24), nilearn_version="0.11.1"
        )
        out["copy011"] = np.asarray(copy.data)
        ref = lx.niworkflows.epi_reference_workflow(
            inp["epi"], auto_bold_nss=True, out_dir=ctx.out("ref")
        )
        out["ref"] = Nifti(ref.epi_ref_file)
        out["ref.n4"] = Nifti(ref.per_run_ref_files[0])
        out["ref.drift"] = np.asarray(ref.drift_factors[0])
        try:
            lx.niworkflows.epi_reference_workflow(
                [inp["epi"], inp["epi"]], t_masks=[None, None], out_dir=ctx.out("ref2")
            )
            two = False
        except NotImplementedError:
            two = True
    out["two_inputs_refused"] = np.asarray([two])
    return out


def _bids_tree(root: Path) -> Path:
    """A small BIDS dataset (files of zero bytes, one real header for a readout time from the
    echo spacing): two sessions, an EPI pair, a phase difference, a single-direction EPI with its
    targets, a direct field map with B0FieldIdentifier, inheritance, an ignored folder."""

    def put(rel: str, meta: dict[str, Any] | None = None) -> None:
        f = root / rel
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_bytes(b"")
        if meta is not None:
            f.with_name(f.name.split(".")[0] + ".json").write_text(
                json.dumps(meta), encoding="utf-8"
            )

    root.mkdir(parents=True)
    (root / "dataset_description.json").write_text(
        '{"Name": "g", "BIDSVersion": "1.8.0"}', encoding="utf-8"
    )
    (root / "task-rest_bold.json").write_text(
        '{"RepetitionTime": 2, "PhaseEncodingDirection": "j"}', encoding="utf-8"
    )
    put("code/sub-01_T1w.nii.gz")
    for ses in ("a", "b"):
        p = f"sub-01/ses-{ses}/"
        put(p + f"anat/sub-01_ses-{ses}_T1w.nii.gz")
        for run in ("1", "02"):
            put(
                p + f"func/sub-01_ses-{ses}_task-rest_run-{run}_bold.nii.gz",
                {"TotalReadoutTime": 0.05, "Zeta": [1, 2.5]},
            )
        put(p + f"func/sub-01_ses-{ses}_task-rest_run-02_sbref.nii.gz", {"TotalReadoutTime": 0.04})
    put(
        "sub-01/ses-a/fmap/sub-01_ses-a_phasediff.nii.gz",
        {
            "EchoTime1": 0.004,
            "EchoTime2": 0.006,
            "IntendedFor": "bids::sub-01/ses-a/func/sub-01_ses-a_task-rest_run-1_bold.nii.gz",
        },
    )
    put("sub-01/ses-a/fmap/sub-01_ses-a_magnitude1.nii.gz")
    put("sub-01/ses-a/fmap/sub-01_ses-a_magnitude2.nii.gz")
    for d, pe in (("AP", "j-"), ("PA", "j")):
        put(
            f"sub-01/ses-b/fmap/sub-01_ses-b_dir-{d}_epi.nii.gz",
            {
                "PhaseEncodingDirection": pe,
                "TotalReadoutTime": 0.05,
                "IntendedFor": ["ses-b/func/sub-01_ses-b_task-rest_run-1_bold.nii.gz"],
            },
        )
    put(
        "sub-01/ses-b/fmap/sub-01_ses-b_acq-one_epi.nii.gz",
        {
            "PhaseEncodingDirection": "j-",
            "TotalReadoutTime": 0.05,
            "IntendedFor": [
                "ses-b/func/sub-01_ses-b_task-rest_run-02_sbref.nii.gz",
                "ses-b/func/sub-01_ses-b_task-rest_run-02_bold.nii.gz",
            ],
        },
    )
    put(
        "sub-01/ses-a/fmap/sub-01_ses-a_acq-map_fieldmap.nii.gz",
        {"Units": "Hz", "B0FieldIdentifier": ["map", "x"]},
    )
    put("sub-01/ses-a/fmap/sub-01_ses-a_acq-map_magnitude.nii.gz", {"B0FieldIdentifier": "map"})
    lx.save(
        (np.arange(10 * 12 * 3, dtype=np.int16).reshape(10, 12, 3), np.eye(4)),
        str(root / "sub-01/ses-b/fmap/sub-01_ses-b_acq-ees_dir-AP_epi.nii.gz"),
    )
    (root / "sub-01/ses-b/fmap/sub-01_ses-b_acq-ees_dir-AP_epi.json").write_text(
        '{"PhaseEncodingDirection": "j", "EffectiveEchoSpacing": 0.0005}', encoding="utf-8"
    )
    return root


def _portable(obj: Any, root: Path) -> Any:
    """Values as JSON text with the dataset's root and the platform's separator removed."""

    def walk(v: Any) -> Any:
        if isinstance(v, dict):
            return [[walk(k), walk(x)] for k, x in v.items()]
        if isinstance(v, (list, tuple)):
            return [walk(x) for x in v]
        if isinstance(v, (set, frozenset)):
            return sorted(json.dumps(walk(x)) for x in v)
        if isinstance(v, (bool, int, float)) or v is None:
            return [type(v).__name__, repr(v)]
        if hasattr(v, "relpath"):
            return ["file", type(v).__name__, Path(v.path).relative_to(root).as_posix()]
        if hasattr(v, "bids_id") and hasattr(v, "sources"):
            return [
                "estimation",
                v.method.name,
                v.bids_id,
                v.sanitized_id,
                walk(v.sources),
                repr(v),
            ]
        if hasattr(v, "suffix") and hasattr(v, "find_meta"):
            return ["fieldmapfile", walk(v.path), v.suffix, walk(v.entities), walk(v.metadata)]
        text = str(v).replace(str(root), "<root>").replace("\\", "/")
        # a path as "Path": its class is PosixPath or WindowsPath by platform
        return ["Path" if isinstance(v, PurePath) else type(v).__name__, text]

    return np.frombuffer(json.dumps(walk(obj)).encode(), dtype=np.uint8).copy()


@case(
    "py.bids.layout",
    covers=(
        "lx.bids.BIDSLayout.get",
        "lx.bids.BIDSLayout.get_entities",
        "lx.bids.BIDSLayout.get_file",
        "lx.bids.BIDSLayout.get_files",
        "lx.bids.BIDSLayout.get_metadata",
        "lx.bids.BIDSLayout.parse_file_entities",
        "lx.bids.BIDSLayout.add_derivatives",
        "lx.bids.BIDSFile.get_entities",
        "lx.bids.BIDSFile.get_metadata",
        "lx.bids.BIDSJSONFile.get_dict",
        "lx.bids.BIDSJSONFile.get_json",
        "lx.bids.Entity.match_file",
        "lx.bids.Config.load",
        "lx.bids.parse_file_entities",
        "lx.bids.listify",
        "lx.bids.natural_sort",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """pybids 0.22.0's index of a small dataset (both pybids versions' entity order): files,
    entities, inherited metadata, the get_<entity>s values, queries with lists, None, Query's
    values, regular expressions, integer entities, return types, a derivatives dataset."""
    root = _bids_tree(Path(ctx.out("ds")))
    deriv = root / "derivatives" / "pipe"
    deriv.mkdir(parents=True)
    (deriv / "dataset_description.json").write_text(
        '{"Name": "p", "BIDSVersion": "1.8.0", "DatasetType": "derivative", "GeneratedBy": [{"Name": "pipe"}]}',
        encoding="utf-8",
    )
    (deriv / "sub-01" / "fmap").mkdir(parents=True)
    (
        deriv / "sub-01" / "fmap" / "sub-01_fmapid-auto00000_desc-preproc_fieldmap.nii.gz"
    ).write_bytes(b"")
    Q = lx.bids.Query
    out: dict[str, Any] = {}
    for version in lx.bids.PYBIDS_VERSIONS:
        lay = lx.bids.BIDSLayout(root, validate=False, pybids_version=version)
        files = lay.get()
        out[f"files_{version}"] = _portable(
            [[f, f.entities, f.get_entities(), f.get_entities(metadata=True), f.get_metadata(), lay.get_metadata(f.path, include_entities=True)] for f in files],
            root,
        )  # fmt: skip
    lay = lx.bids.BIDSLayout(root, validate=False, derivatives=True)
    lay2 = lx.bids.BIDSLayout(root, validate=False)
    lay2.add_derivatives(deriv)
    queries = [
        dict(suffix="bold", extension="nii.gz"), dict(run=1), dict(run=["02", 1]), dict(session=None),
        dict(session=Q.REQUIRED, suffix="epi"), dict(IntendedFor=Q.REQUIRED), dict(acquisition=[None, "one"]),
        dict(B0FieldIdentifier='"MAP"', regex_search=True), dict(suffix="fieldmap", scope="derivatives"),
        dict(return_type="id", target="run"), dict(return_type="id", target="B0FieldIdentifier"),
        dict(return_type="dir", target="session"), dict(return_type="filename", suffix="T1w"),
    ]  # fmt: skip
    out["queries"] = _portable([lay.get(**q) for q in queries], root)
    out["derivatives"] = _portable(
        [lay2.get(desc="preproc"), sorted(lay2.derivatives), lay2.get_files(scope="derivatives")],
        root,
    )
    out["targets"] = _portable(
        [
            lay.get_subjects(),
            lay.get_sessions(),
            lay.get_runs(),
            lay.get_directions(),
            lay.get_B0FieldIdentifiers(),
            sorted(lay.get_entities()),
        ],
        root,
    )
    errors = []
    for call in (
        lambda: lay.get(subjekt="01"),
        lambda: lay.get(return_type="id"),
        lambda: lay.get_unknowns(),
        lambda: lx.bids.BIDSLayout(root / "sub-01"),
    ):
        try:
            call()
        except Exception as err:
            errors.append([type(err).__name__, str(err)])
    out["errors"] = _portable(errors, root)
    bold = lay.get_file("sub-01/ses-a/func/sub-01_ses-a_task-rest_run-1_bold.nii.gz")
    js = lay.get(suffix="bold", extension=".json")[0]
    ents = lx.bids.Config.load("bids").entities
    out["misc"] = _portable([
        lay.parse_file_entities("/" + bold.relpath), lx.bids.parse_file_entities("sub-01_ses-x_desc-y_bold.nii.gz"),
        js.get_dict(), js.get_json(), ents["run"].match_file(bold.path), lx.bids.listify("a"), lx.bids.listify(None),
        lx.bids.natural_sort(["a10", "a9", "B1"]), lay2.get_file("nothing"),
    ], root)  # fmt: skip
    return out


@case(
    "py.sdcflows.estimators",
    covers=(
        "lx.sdcflows.find_estimators",
        "lx.sdcflows.find_anatomical_estimators",
        "lx.sdcflows.get_identifier",
        "lx.sdcflows.clear_registry",
        "lx.sdcflows.relative_to_root",
        "lx.sdcflows.FieldmapEstimation.paths",
        "lx.sdcflows.FieldmapRegistry.clear",
        "lx.sdcflows.bidict.add",
        "lx.sdcflows.bidict.clear",
        "lx.sdcflows.EstimatorRegistry.get_key",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' estimators of the small dataset, fixed (2.15.2's search) and reproduced
    (2.17.1's), with filters, sessions and fieldmap-less estimators; the registries; the
    FieldmapFile and FieldmapEstimation errors; bidict's automatic names (SDC-18)."""
    root = _bids_tree(Path(ctx.out("ds")))
    lay = lx.bids.BIDSLayout(root, validate=False)
    out: dict[str, Any] = {}
    cases = [{}, {"force_fmapless": True}, {"fmapless": False}, {"bids_filters": {"session": "b"}, "force_fmapless": True},
             {"bids_filters": {"acquisition": "one"}, "force_fmapless": True}, {"bids_filters": {"datatype": "fmap"}, "force_fmapless": True},
             {"sessions": ["a"], "anat_suffix": ["T1w", "T2w"]}]  # fmt: skip
    for mode in ("fix", "reproduce"):
        results = []
        for kw in cases:
            if (
                mode == "reproduce"
                and kw.get("force_fmapless")
                and "datatype" not in kw.get("bids_filters", {})
            ):
                # SDC-45: sdcflows' fieldmap-less search takes entities from the folders above the
                # dataset, so its reproduced result depends on the temporary folder's name
                continue
            reg = lx.sdcflows.FieldmapRegistry()
            with warnings.catch_warnings():
                warnings.simplefilter("ignore")
                found = lx.sdcflows.find_estimators(
                    layout=lay, subject="01", registry=reg, upstream_defects=mode, **kw
                )
            # reproduced, the files' entities hold the folders above the dataset (SDC-45)
            shown = found if mode == "fix" else [(e.method.name, e.bids_id) for e in found]
            results.append([shown, [e.paths() for e in found], sorted(reg.estimators.items()), sorted((k, sorted(v)) for k, v in reg.intents.items()),
                            lx.sdcflows.get_identifier("ses-b/func/sub-01_ses-b_task-rest_run-1_bold.nii.gz", registry=reg)])  # fmt: skip
        out[f"wrangler_{mode}"] = _portable(results, root)
    t1 = lay.get(suffix="T1w", extension=".nii.gz")[0]
    specs = lx.sdcflows.find_anatomical_estimators(
        anat_file=t1,
        layout=lay,
        subject="01",
        sessions=["b"],
        base_entities={"subject": "01", "extension": [".nii", ".nii.gz"]},
        suffixes=["bold"],
    )
    out["anat"] = _portable(specs, root)
    # SDC-45, PIPE-37: below a folder whose name holds pybids' den- and sub- patterns, the same
    deep = _bids_tree(Path(ctx.out("golden-x")) / "sub-pilot" / "ds")
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        lay2 = lx.bids.BIDSLayout(deep, validate=False)
        again = lx.sdcflows.find_estimators(
            layout=lay2, subject="01", registry=lx.sdcflows.FieldmapRegistry(), force_fmapless=True
        )
        first = lx.sdcflows.find_estimators(
            layout=lay, subject="01", registry=lx.sdcflows.FieldmapRegistry(), force_fmapless=True
        )
    out["below_entity_folders"] = _portable(again, deep)
    if not np.array_equal(out["below_entity_folders"], _portable(first, root)):
        raise AssertionError("SDC-45, PIPE-37: other estimators below golden-x/sub-pilot/")
    errors = []
    reg = lx.sdcflows.FieldmapRegistry()
    fmap = root / "sub-01/ses-b/fmap"
    for srcs in ([fmap / "sub-01_ses-b_dir-AP_epi.nii.gz"], [fmap / "sub-01_ses-b_dir-AP_epi.nii.gz", fmap / "sub-01_ses-b_acq-one_epi.nii.gz"],
                 [fmap / "nothing_epi.nii.gz"], [fmap / "sub-01_ses-b_dir-AP_epi.json"], [root / "sub-01/ses-a/anat/sub-01_ses-a_T1w.nii.gz"]):  # fmt: skip
        try:
            lx.sdcflows.FieldmapEstimation(srcs, registry=reg)
            errors.append("built")
        except Exception as err:
            errors.append([type(err).__name__, str(err)])
    for mode in ("fix", "reproduce"):
        try:
            lx.sdcflows.get_identifier("x", "bogus", upstream_defects=mode)
        except KeyError as err:
            errors.append(str(err))
    out["errors"] = _portable(errors, root)
    d = lx.sdcflows.bidict()
    d["auto_00001"] = "a"
    keys = [d.add("b")]
    d["auto_00005"] = "c"
    keys += [d.add("e"), d.add("f")]
    er = lx.sdcflows.EstimatorRegistry()
    er.add(("f3", "f4"))
    er.add(("f1", "f2"))
    keys += [er.get_key("f3"), er.get_key("zz"), er.sources]
    d.clear()
    reg.clear()
    lx.sdcflows.clear_registry(lx.sdcflows.FieldmapRegistry())
    keys += [
        dict(d),
        dict(reg.estimators),
        lx.sdcflows.relative_to_root("/x/sub-01/ses-a/anat/sub-01_T1w.nii.gz"),
    ]
    out["bidict"] = _portable(keys, root)
    return out


@case(
    "py.larmorprepx.estimators",
    covers=(
        "lx.pipelines.larmorprepx.estimators.fmriprep_layout",
        "lx.pipelines.larmorprepx.estimators.map_fieldmap_estimation",
        "lx.pipelines.larmorprepx.estimators.get_estimator",
        "lx.pipelines.larmorprepx.estimators.collect_fieldmaps",
        "lx.pipelines.larmorprepx.estimators.split_precomputed",
        "lx.pipelines.larmorprepx.estimators.setting_up_message",
        "lx.pipelines.larmorprepx.estimators.check_pepolar_scheme",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """fMRIPrep's estimator selection on the small dataset for each combination of
    --use-syn-sdc, --force syn-sdc and --ignore fieldmaps; its log lines; precomputed field
    maps from a derivatives folder; the PEPOLAR scheme check."""
    le = lx.pipelines.larmorprepx.estimators
    root = _bids_tree(Path(ctx.out("ds")))
    lay = le.fmriprep_layout(root, ["01"])
    bold = [[f.path] for f in lay.get(suffix="bold", extension=".nii.gz")]
    import logging

    class Lines(logging.Handler):
        def __init__(self) -> None:
            super().__init__()
            self.lines: list[str] = []

        def emit(self, record: logging.LogRecord) -> None:
            self.lines.append(f"{record.levelname} {record.getMessage()}")

    logger = logging.getLogger("golden.larmorprepx")
    logger.propagate = False
    logger.setLevel(logging.DEBUG)
    cap = Lines()
    logger.handlers[:] = [cap]
    results = []
    for ign in (False, True):
        for syn in (False, "error"):
            for force in (False, True):
                reg = lx.sdcflows.FieldmapRegistry()
                with warnings.catch_warnings():
                    warnings.simplefilter("ignore")
                    try:
                        ests, emap = le.map_fieldmap_estimation(
                            lay,
                            "01",
                            None,
                            bold,
                            ign,
                            syn,
                            force,
                            None,
                            logger=logger,
                            registry=reg,
                        )
                        res: Any = [
                            ests,
                            {Path(k).relative_to(root).as_posix(): v for k, v in emap.items()},
                            [le.setting_up_message(e) for e in ests],
                        ]
                        for e in ests:
                            le.check_pepolar_scheme(e)
                        res.append([le.get_estimator(lay, b[0], registry=reg) for b in bold])
                    except Exception as err:
                        res = [type(err).__name__, str(err)]
                results.append(res)
    out: dict[str, Any] = {"select": _portable(results, root), "log": _portable(cap.lines, root)}
    deriv = Path(ctx.out("deriv"))
    (deriv / "sub-01" / "fmap").mkdir(parents=True)
    (deriv / "dataset_description.json").write_text(
        '{"Name": "d", "BIDSVersion": "1.8.0", "DatasetType": "derivative", "GeneratedBy": [{"Name": "sdcflows"}]}',
        encoding="utf-8",
    )
    for desc in ("preproc", "coeff", "magnitude"):
        (
            deriv / "sub-01" / "fmap" / f"sub-01_fmapid-auto00000_desc-{desc}_fieldmap.nii.gz"
        ).write_bytes(b"")
    cache = le.collect_fieldmaps(deriv, {"subject": "01"})
    reg = lx.sdcflows.FieldmapRegistry()
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        ests = lx.sdcflows.find_estimators(layout=lay, subject="01", registry=reg)
    cap.lines.clear()
    todo, pared = le.split_precomputed(ests, cache, logger=logger)
    rel = {
        k: {kk: Path(vv).relative_to(deriv).as_posix() for kk, vv in v.items()}
        for k, v in cache.items()
    }
    out["precomputed"] = _portable([rel, [e.bids_id for e in todo], list(pared), cap.lines], root)
    two = lx.sdcflows.FieldmapEstimation(
        [root / "sub-01/ses-b/fmap/sub-01_ses-b_dir-AP_epi.nii.gz", root / "sub-01/ses-b/fmap/sub-01_ses-b_acq-ees_dir-AP_epi.nii.gz",
         lx.sdcflows.FieldmapFile(root / "sub-01/ses-b/func/sub-01_ses-b_task-rest_run-1_bold.nii.gz",
                                  metadata=lay.get_metadata(str(root / "sub-01/ses-b/func/sub-01_ses-b_task-rest_run-1_bold.nii.gz")))],
        registry=lx.sdcflows.FieldmapRegistry(),
    )  # fmt: skip
    try:
        le.check_pepolar_scheme(two)
        refused = "accepted"
    except NotImplementedError as err:
        refused = str(err)
    out["sophisticated"] = _portable(refused, root)
    return out


def _text(path: str, root: Path) -> np.ndarray:
    """A text file's bytes with the folder ``root`` and the platform's separator removed."""
    text = Path(path).read_text(encoding="utf-8")
    text = text.replace(json.dumps(str(root))[1:-1], "<root>").replace(str(root), "<root>")
    text = text.replace("\\\\", "/")
    return np.frombuffer(text.encode(), dtype=np.uint8).copy()


@case(
    "py.niworkflows.derivatives_data_sink",
    covers=(
        "lx.niworkflows.derivatives_data_sink",
        "lx.niworkflows.copy_any",
        "lx.niworkflows.get_tf_resolution",
        "lx.bids.build_path",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """niworkflows' DerivativesDataSink on small files: a copy with compression, a header fix
    (xform codes 0, time units), a float mask coerced to uint8, a non-NIfTI file, two files
    named by a list-valued custom entity, the sidecar's metadata (meta_dict, constructor and
    input metadata), a template's resolution; pybids' build_path on its own examples."""
    brain = ellipsoid(SHAPE_HEAD, 4, 5)
    aff = affine(SHAPE_HEAD, (2.0, 2.0, 2.5), oblique=True)
    field = (ints(130, SHAPE_HEAD, 0, 2000).astype(np.float32) - np.float32(1000)) / np.float32(8)
    plain = ctx.out("in_plain.nii")
    lx.save((field, aff), plain)
    series = ctx.out("in_series.nii.gz")
    lx.save((np.stack([field, field * np.float32(2)], axis=-1), aff), series)
    hdr = lx.io.load(series).header.replace(qform_code=0, sform_code=0, xyzt_units=10)
    lx.save(lx.io.load(series).replace(header=hdr), series)
    mask = ctx.out("in_mask.nii.gz")
    lx.save((brain.astype(np.float32), aff), mask)
    other = ctx.out("in_other.json")
    Path(other).write_text('{"a": 1}', encoding="utf-8")
    base = Path(ctx.out("deriv"))
    src = "/bids/sub-01/ses-a/fmap/sub-01_ses-a_acq-x_run-02_fieldmap.nii.gz"
    fm = {"suffix": "fieldmap", "datatype": "fmap", "desc": "preproc", "fmapid": "auto00000"}
    tpl = {"res": {"02": {"zooms": [2.0, 2.0, 2.0]}}}
    out: dict[str, Any] = {}
    calls = {
        "copy": dict(in_file=plain, compress=True, entities=fm, metadata={"Units": "Hz"}),
        "fix": dict(in_file=series, compress=True, entities=fm, meta_dict={"B": 1, "C": 2},
                    init_metadata={"C": 3}, metadata={"RepetitionTime": 2.0}),
        "mask": dict(in_file=mask, compress=True, dismiss_entities=("run",),
                     entities={"suffix": "mask", "datatype": "fmap", "desc": "brain"}),
        "other": dict(in_file=other, entities={"suffix": "fieldmap", "datatype": "fmap"}),
        "two": dict(in_file=[plain, mask], compress=[True], allowed_entities=("custom",),
                    entities={**fm, "custom": ["a", "b"]}),
        "template": dict(in_file=plain, entities={"suffix": "bold", "datatype": "func", "desc": "preproc", "space": "MNI152NLin2009cAsym", "resolution": "2"},
                         template_metadata={"MNI152NLin2009cAsym": tpl}, templateflow_version="25.1.2"),
    }  # fmt: skip
    for name, kw in calls.items():
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            res = lx.niworkflows.derivatives_data_sink(
                source_file=src, base_directory=base / name, **kw
            )
        rel = [Path(f).relative_to(base / name).as_posix() for f in res.out_file]
        out[f"{name}.names"] = np.frombuffer(json.dumps([rel, res.compression, res.fixed_hdr]).encode(), dtype=np.uint8).copy()  # fmt: skip
        for i, f in enumerate(res.out_file):
            out[f"{name}.file{i}"] = Nifti(f) if ".nii" in f else File(f)
        if res.out_meta:
            out[f"{name}.json"] = _text(res.out_meta, base)
    copied = ctx.out("copied.nii.gz")
    lx.niworkflows.copy_any(plain, copied)
    out["copy_any"] = Nifti(copied)
    out["tf"] = np.frombuffer(
        json.dumps([lx.niworkflows.get_tf_resolution("X", r, tpl, "1") for r in ("2", "02", "3")]).encode(),
        dtype=np.uint8,
    ).copy()  # fmt: skip
    pats = [
        "sub-{subject}[/ses-{session}]/anat/sub-{subject}[_ses-{session}][_acq-{acquisition}]_{suffix<T[12]w|inplaneT[12]>}{extension<.nii|.nii.gz|.json>|.nii.gz}",
        "sub-{subject}[/ses-{session}]/anat/sub-{subject}[_space-{space}][_desc-{desc}]_{suffix<T1w|T2w|inplaneT[12]>}{extension<.nii|.nii.gz|.json>|.nii.gz}",
        "sub-{subject}[/ses-{session}]/{datatype|dwi}/sub-{subject}_{suffix|dwi}{extension<.bval|.bvec|.json|.nii.gz|.nii>|.nii.gz}",
    ]  # fmt: skip
    ents = [
        ({"extension": ".nii", "space": "MNI", "subject": "001", "suffix": "inplaneT2"}, False),
        ({"extension": ".nii", "space": "MNI", "subject": "001", "suffix": "inplaneT2"}, True),
        ({"extension": "", "subject": "001", "suffix": "inplaneT2", "space": None}, True),
        ({"extension": ".bvec", "subject": ["01", "02", "03"]}, True),
        ({"extension": ".nii", "subject": "001", "suffix": "bold"}, False),
        ({"extension": ".nii", "subject": "001", "suffix": "T1w", "datatype": "anat"}, True),
    ]
    out["build_path"] = np.frombuffer(
        json.dumps([lx.bids.build_path(e, pats, strict=s) for e, s in ents]).encode(),
        dtype=np.uint8,
    ).copy()
    return out


def _fmap_bids(ctx: Context, name: str = "bids") -> Path:
    """A small BIDS dataset: a direct field map (Hz) with its magnitude, an EPI pair (AP, PA)
    and the BOLD run both are intended for."""
    root = Path(ctx.out(name))
    (root / "sub-01" / "fmap").mkdir(parents=True)
    (root / "sub-01" / "func").mkdir(parents=True)
    (root / "dataset_description.json").write_text(
        '{"Name": "golden", "BIDSVersion": "1.8.0"}', encoding="utf-8"
    )
    mags = _magnitude_files(ctx, zooms=(1.0, 1.0, 1.0))
    aff = affine(SHAPE_HEAD, (1.0, 1.0, 1.0), oblique=False)
    i, j, k = np.indices(SHAPE_HEAD)
    field = ((5 * i - 3 * j + 2 * k) - 40).astype(np.float32) / np.float32(4.0)
    fmap = root / "sub-01" / "fmap"
    lx.save((field, aff), str(fmap / "sub-01_fieldmap.nii.gz"))
    shutil.copyfile(mags[0], fmap / "sub-01_magnitude.nii.gz")
    intent = '"IntendedFor": ["func/sub-01_task-rest_bold.nii.gz"]'
    (fmap / "sub-01_fieldmap.json").write_text(f'{{"Units": "Hz", {intent}}}', encoding="utf-8")
    (fmap / "sub-01_magnitude.json").write_text("{}", encoding="utf-8")
    for d, pe in (("AP", "j-"), ("PA", "j")):
        shutil.copyfile(mags[1], fmap / f"sub-01_dir-{d}_epi.nii.gz")
        (fmap / f"sub-01_dir-{d}_epi.json").write_text(
            f'{{"PhaseEncodingDirection": "{pe}", "TotalReadoutTime": 0.05, {intent}}}',
            encoding="utf-8",
        )
    lx.save((np.stack([field] * 2, axis=-1), aff), str(root / "sub-01" / "func" / "sub-01_task-rest_bold.nii.gz"))  # fmt: skip
    (root / "sub-01" / "func" / "sub-01_task-rest_bold.json").write_text(
        '{"PhaseEncodingDirection": "j", "TotalReadoutTime": 0.05, "RepetitionTime": 2.0}',
        encoding="utf-8",
    )
    return root


@case(
    "py.sdcflows.fmap_preproc",
    covers=(
        "lx.sdcflows.fmap_preproc_workflow",
        "lx.sdcflows.estimator_workflow",
        "lx.sdcflows.check_readout",
        "lx.sdcflows.workflow_options",
        "lx.sdcflows.fmap_derivatives_workflow",
        "lx.sdcflows.gendesc",
        "lx.sdcflows.getname",
        "lx.sdcflows.getsourcetype",
        "lx.sdcflows.selectintent",
        "lx.sdcflows.FieldmapEstimation.get_workflow",
        "lx.sdcflows.EstimatorWorkflow.run",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' init_fmap_preproc_wf on a small BIDS dataset: a direct field map (Hz) with its
    magnitude estimated and written as derivatives (field, reference, mask, coefficients,
    sidecar); a PEPOLAR estimator's workflow built (inputs, readout check) and the helpers."""
    root = _fmap_bids(ctx)
    registry = lx.sdcflows.FieldmapRegistry()
    lay = lx.bids.BIDSLayout(root, validate=False)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        ests = lx.sdcflows.find_estimators(
            layout=lay, subject="01", fmapless=False, registry=registry
        )
    out: dict[str, Any] = {}
    out["estimators"] = _portable([(e.method.name, e.bids_id, e.sources) for e in ests], root)
    mapped = [e for e in ests if e.method == lx.sdcflows.EstimatorType.MAPPED]
    pepolar = [e for e in ests if e.method == lx.sdcflows.EstimatorType.PEPOLAR]
    wf = pepolar[0].get_workflow(sloppy=True, topup_config="b02b0.cnf")
    lx.sdcflows.check_readout(pepolar[0])
    out["pepolar.workflow"] = _portable(
        [wf.name, wf.function, sorted(wf.options.items()), wf.inputs, wf.input_fields,
         lx.sdcflows.estimator_workflow(pepolar[0]) is wf], root,
    )  # fmt: skip
    out["options"] = _portable(
        {k: sorted(v) for k, v in lx.sdcflows.workflow_options().items()}, root
    )
    deriv = Path(ctx.out("deriv"))
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        res = lx.sdcflows.fmap_preproc_workflow(
            mapped, omp_nthreads=1, output_dir=deriv, subject="01", work_dir=ctx.out("work")
        )
    out["outputs"] = _portable(
        [[Path(f).relative_to(deriv).as_posix() for f in res.fmap + res.fmap_ref + res.fmap_mask],
         [[Path(c).relative_to(deriv).as_posix() for c in cs] for cs in res.fmap_coeff],
         res.fmap_id, res.method], root,
    )  # fmt: skip
    for f in sorted(deriv.rglob("*")):
        if f.is_file():
            rel = f.relative_to(deriv).as_posix()
            out[f"deriv.{rel}"] = _text(str(f), root) if f.suffix == ".json" else Nifti(str(f))
    run = res.estimators[0].workflow.run(ctx.out("rerun"))
    out["rerun.fmap"] = Nifti(str(run.fmap))
    out["helpers"] = _portable(
        [lx.sdcflows.gendesc("a"), lx.sdcflows.gendesc(["a", "b"]), lx.sdcflows.getname(["x/a.nii", "b"]),
         lx.sdcflows.getsourcetype(["p/sub-01_epi.nii"]), lx.sdcflows.getsourcetype(["p/m.nii.gz"]),
         lx.sdcflows.selectintent([{"IntendedFor": ["b", "a"]}, {"IntendedFor": "a"}, {}])], root,
    )  # fmt: skip
    return out


@case(
    "cli.sdcflows.sdcflows",
    covers=(
        "cli:sdcflows sdcflows",
        "lx.sdcflows.run_app",
        "lx.sdcflows.sdcflows_workflow",
        "lx.sdcflows.SdcflowsWorkflow.run",
        "lx.niworkflows.collect_participants",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' BIDS app (``larmorx sdcflows sdcflows``) on a small dataset: the dry run's
    listing of a direct field map and an EPI pair (the command line's route), the direct field
    map estimated end to end and written as derivatives, ``init_sdcflows_wf`` built in Python."""
    import contextlib
    import io

    from larmorx.cli import run

    root = _fmap_bids(ctx)
    env = {"OMP_NUM_THREADS": "1"}
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf), warnings.catch_warnings():
        warnings.simplefilter("ignore")
        code = run(["larmorx", "sdcflows", "sdcflows", str(root), ctx.out("dry"), "participant",
                    "-w", ctx.out("dry-work"), "-n"])  # fmt: skip
    text = buf.getvalue().replace(str(root), "<root>").replace("\\", "/")
    out: dict[str, Any] = {
        "dry.code": np.array([code]),
        "dry.listing": np.frombuffer(text.encode(), np.uint8).copy(),
    }
    # the direct field map alone, estimated through the command line
    mapped = _fmap_bids(ctx, "bids-mapped")
    for f in (mapped / "sub-01" / "fmap").glob("*_epi.*"):
        f.unlink()
    deriv = Path(ctx.out("deriv"))
    with contextlib.redirect_stdout(io.StringIO()):
        code = lx.sdcflows.run_app(
            [str(mapped), str(deriv), "participant", "-w", ctx.out("work"), "--no-fmapless",
             "--nprocs", "1", "--omp-nthreads", "1", "--notrack"],
            upstream_defects="fix", env=env,
        )  # fmt: skip
    out["run.code"] = np.array([code])
    for f in sorted(deriv.rglob("*")):
        if f.is_file():
            rel = f.relative_to(deriv).as_posix()
            out[f"run.{rel}"] = _text(str(f), mapped) if f.suffix == ".json" else Nifti(str(f))
    lay = lx.bids.BIDSLayout(str(root), validate=False)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        wf = lx.sdcflows.sdcflows_workflow(lay, output_dir=ctx.out("py"), fmapless=False)
    out["py.workflow"] = _portable(
        [wf.subjects, [(e.method.name, e.bids_id, e.sources) for e in wf.all_estimators],
         [(w.name, w.function, sorted(w.options.items())) for w in wf.workflows],
         lx.niworkflows.collect_participants(lay)], root,
    )  # fmt: skip
    return out


@case(
    "cli.nipype.run",
    covers=(
        "cli:nipype run",
        "lx.nipype.run",
        "lx.nipype.list_interfaces",
        "lx.nipype.ported_interfaces",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """nipype's interface runner (``larmorx nipype run``, nipype's ``nipypecli run``) on the
    confounds' 4-volume series: a module's listing, an interface's help at 80 columns, nipype's
    ``ComputeDVARS`` with every file, ``ACompCor`` with a number of components (PIPE-81's
    correction: nipype's command line reads it as text) and fMRIPrep's ``aCompCorMasks`` with
    its zooms (PIPE-82's: a tuple's text), each one's printed inputs and outputs and files; the
    corrections' refusals under ``reproduce``; the listing and the ported interfaces in Python."""
    import contextlib
    import io

    from larmorx.cli import run

    inputs = Path(ctx.file("conf_bold.nii.gz")).parent
    bold, mask = ctx.file("conf_bold.nii.gz"), ctx.file("conf_bold_mask.nii.gz")
    tpms = [ctx.file("conf_gm.nii.gz"), ctx.file("conf_wm.nii.gz"), ctx.file("conf_csf.nii.gz")]
    calls = {
        "list": ["--list", "fmriprep.interfaces.confounds"],
        "help": ["nipype.algorithms.confounds", "ComputeDVARS"],
        "dvars": ["nipype.algorithms.confounds", "ComputeDVARS", bold, mask, "--save_all",
                  "--save_nstd", "--save_vxstd"],
        "acompcor": ["nipype.algorithms.confounds", "ACompCor", bold, "--mask_files", mask,
                     "--num_components", "2", "--pre_filter", "cosine", "--repetition_time", "2"],
        "masks": ["fmriprep.interfaces.confounds", "aCompCorMasks", "2,2,2.5", "--in_vfs", *tpms],
    }  # fmt: skip
    out: dict[str, Any] = {}
    columns = os.environ.get("COLUMNS")
    os.environ["COLUMNS"] = "80"
    try:
        for mode in ("fix", REPRODUCE):
            for name, args in calls.items():
                folder = Path(ctx.out(f"{mode}/{name}"))
                folder.mkdir(parents=True)
                stdout, stderr = io.StringIO(), io.StringIO()
                with (
                    contextlib.chdir(folder),
                    contextlib.redirect_stdout(stdout),
                    contextlib.redirect_stderr(stderr),
                    warnings.catch_warnings(record=True) as caught,
                ):
                    warnings.simplefilter("always")
                    here = os.getcwd()  # the folder as the interfaces see it (Windows' long form)
                    code = run(["larmorx", "--upstream-defects", mode, "--n-threads", "1",
                                "nipype", "run", *args])  # fmt: skip

                def text(t: str, folder: Path = folder, here: str = here) -> str:
                    # each folder as the run prints it: as given, resolved (nipype resolves
                    # some inputs: macOS' /private/var, Windows' long names) and inside a
                    # printed list, whose repr doubles a Windows backslash; then the
                    # platform's separators (a list's doubled one first)
                    for d, name in (
                        (here, "<cwd>"),
                        (str(folder), "<cwd>"),
                        (os.path.realpath(folder), "<cwd>"),
                        (str(inputs), "<inputs>"),
                        (os.path.realpath(inputs), "<inputs>"),
                    ):
                        t = t.replace(d.replace("\\", "\\\\"), name).replace(d, name)
                    return t.replace("\\\\", "/").replace("\\", "/")

                key = f"{mode}.{name}"
                out[f"{key}.code"] = np.array([code])
                out[f"{key}.stdout"] = text(stdout.getvalue())
                out[f"{key}.stderr"] = text(stderr.getvalue())
                out[f"{key}.notices"] = _conf_notices(caught)
                for f in sorted(folder.rglob("*")):
                    rel = f.relative_to(folder).as_posix()
                    out[f"{key}.{rel}"] = (
                        Nifti(str(f)) if ".nii" in f.name else _text(str(f), folder)
                    )
    finally:
        if columns is None:
            os.environ.pop("COLUMNS", None)
        else:
            os.environ["COLUMNS"] = columns
    out["list_interfaces"] = "\n".join(lx.nipype.list_interfaces("niworkflows.interfaces.nibabel"))
    out["ported"] = json.dumps(lx.nipype.ported_interfaces(), sort_keys=True)
    return out


@case(
    "py.larmorprepx.fmap_estimation",
    covers=(
        "lx.pipelines.larmorprepx.estimators.precomputed_fieldmaps",
        "lx.pipelines.larmorprepx.estimators.plan_fieldmap_estimation",
        "lx.pipelines.larmorprepx.estimators.FieldmapEstimationPlan.run",
        "lx.pipelines.larmorprepx.estimators.estimate_fieldmaps",
        "lx.pipelines.larmorprepx.estimators.merge_buffers",
        "lx.sdcflows.build_workflows",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """fMRIPrep's field-map estimation stage on a small BIDS dataset: the PEPOLAR estimator's
    field map precomputed in a derivatives folder, the direct field map estimated (its
    derivatives written as fMRIPrep writes them, out_path_base ''), the buffers merged; the plan
    with both estimated (the PEPOLAR inputs set, not run) and its boilerplate."""
    root = _fmap_bids(ctx, "bids-est")
    lay = lx.bids.BIDSLayout(root, validate=False)
    le = lx.pipelines.larmorprepx.estimators
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        ests = lx.sdcflows.find_estimators(
            layout=lay, subject="01", fmapless=False, registry=lx.sdcflows.FieldmapRegistry()
        )
    pepolar = next(e for e in ests if e.method == lx.sdcflows.EstimatorType.PEPOLAR)
    fid = re.sub(r"[^a-zA-Z0-9]", "", pepolar.bids_id)
    pre = Path(ctx.out("precomputed"))
    (pre / "sub-01" / "fmap").mkdir(parents=True)
    (pre / "dataset_description.json").write_text(
        '{"Name": "pre", "BIDSVersion": "1.8.0", "DatasetType": "derivative"}', encoding="utf-8"
    )
    aff = affine(SHAPE_FMAP, (2.0, 2.0, 2.5), oblique=False)
    for desc in ("preproc", "coeff", "epi"):
        lx.save((ints(140, SHAPE_FMAP, 0, 50).astype(np.float32), aff),
                str(pre / "sub-01" / "fmap" / f"sub-01_fmapid-{fid}_desc-{desc}_fieldmap.nii.gz"))  # fmt: skip
    out: dict[str, Any] = {}
    cache = le.precomputed_fieldmaps({"pre": pre}, "01")
    out["cache"] = _portable(cache, pre)
    planned = le.plan_fieldmap_estimation(
        ests, output_dir="/out", subject="01", omp_nthreads=2, fallback_total_readout_time=0.05
    )
    built = lx.sdcflows.build_workflows([pepolar], omp_nthreads=2, fallback_total_readout_time=0.05)
    out["plan.all"] = _portable(
        [[e.bids_id for e in planned.estimators], sorted((k, v.name) for k, v in planned.estimator_types.items()),
         sorted(planned.preproc_options.items()), planned.inputs, planned.desc, planned.needs_anat,
         [w.name for w in planned.workflows], [w.name for w in built]], root,
    )  # fmt: skip
    deriv = Path(ctx.out("deriv-est"))
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        res = le.estimate_fieldmaps(
            ests, cache, output_dir=deriv, subject="01", work_dir=ctx.out("work-est")
        )
    est = res.estimates

    def rel(v: Any) -> Any:
        if isinstance(v, (list, tuple)):
            return [rel(x) for x in v]
        if v == "MISSING":
            return v
        return Path(v).relative_to(deriv if str(v).startswith(str(deriv)) else pre).as_posix()

    out["buffers"] = _portable(
        [rel(list(est.fmap)), rel(list(est.fmap_ref)), rel(list(est.fmap_coeff)),
         rel(list(est.fmap_mask)), list(est.fmap_id), list(est.sdc_method), res.std2anat_xfm,
         sorted(res.syn_preprocessing)], root,
    )  # fmt: skip
    for f in sorted(deriv.rglob("*")):
        if f.is_file():
            r = f.relative_to(deriv).as_posix()
            out[f"deriv.{r}"] = _text(str(f), root) if f.suffix == ".json" else Nifti(str(f))
    merged = le.merge_buffers({}, res.preproc)
    out["merge_buffers"] = _portable([rel(list(merged.fmap_coeff)), list(merged.fmap_id)], root)
    return out


@case(
    "py.sdcflows.qwarp",
    covers=(
        "lx.sdcflows.flatten",
        "lx.sdcflows.sorted_pe",
        "lx.sdcflows.qwarp2ants",
        "lx.sdcflows.qwarp_workflow",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """The Python steps of sdcflows' 3dQwarp estimation: a scaled int16 series and a 3D file
    flattened (max_trs 3), the phase-encoding order of three files, a float32 warp
    (X x Y x Z x 1 x 3) converted for ANTs, a one-slice warp as sdcflows writes it and corrected
    (SDC-24), the workflow's NotImplementedError."""
    aff = affine(SHAPE_FMAP, (2.0, 2.0, 2.5), oblique=True)
    series = ctx.out("sub-01_dir-PA_epi.nii.gz")
    lx.save((ints(150, (*SHAPE_FMAP, 4), -300, 900).astype(np.int16), aff), series)
    hdr = lx.io.load(series).header.replace(scl_slope=0.25, scl_inter=3.0)
    lx.save(lx.io.load(series, scaled=False).replace(header=hdr), series)
    vol = ctx.out("sub-01_dir-AP_epi.nii.gz")
    lx.save((ints(151, SHAPE_FMAP, 0, 500).astype(np.int16), aff), vol)
    out: dict[str, Any] = {}
    meta = [{"PhaseEncodingDirection": "j-"}, {"PhaseEncodingDirection": "j"}]
    res = lx.sdcflows.flatten([vol, series], meta, 3, out_dir=ctx.out("flatten"))
    names = [Path(f).name for f in res.out_data]
    out["flatten"] = np.frombuffer(json.dumps([names, list(res.out_meta)]).encode(), dtype=np.uint8).copy()  # fmt: skip
    for f in res.out_data[1:]:
        out[f"flatten.{Path(f).name}"] = Nifti(f)
    order = lx.sdcflows.sorted_pe([(vol, meta[0]), (series, meta[1]), ("x.nii.gz", meta[0])])
    out["sorted_pe"] = np.frombuffer(
        json.dumps([[[Path(f).name for f in fs] for fs in order[0]], order[1]]).encode(), dtype=np.uint8
    ).copy()  # fmt: skip
    i, j, k = np.indices(SHAPE_FMAP)
    disp = np.stack([(i - 9) / 7, (j - 8) / 5, (k - 5) / 3], axis=-1).astype(np.float32)
    warp = ctx.out("w_WARP.nii.gz")
    lx.save((disp[:, :, :, np.newaxis, :], aff), warp)
    out["qwarp2ants"] = Nifti(lx.sdcflows.qwarp2ants(warp, out_dir=ctx.out("q")))
    slab = ctx.out("slab_WARP.nii.gz")
    lx.save((np.ascontiguousarray(disp[:, :, :1, np.newaxis, :]), aff), slab)
    for mode in ("fix", "reproduce"):
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            f = lx.sdcflows.qwarp2ants(slab, out_dir=ctx.out(f"q-{mode}"), upstream_defects=mode)
        out[f"qwarp2ants.slab.{mode}"] = Nifti(f)
    try:
        lx.sdcflows.qwarp_workflow([vol, series], meta)
        out["qwarp_workflow"] = np.frombuffer(b"built", dtype=np.uint8).copy()
    except NotImplementedError as err:
        out["qwarp_workflow"] = np.frombuffer(str(err).encode(), dtype=np.uint8).copy()
    return out


@case(
    "py.sdcflows.unwarp",
    covers=("lx.sdcflows.unwarp_workflow", "lx.sdcflows.unwarp_num_threads"),
)
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' ``init_unwarp_wf`` on a synthetic two-volume int16 EPI (LAS) with coefficients
    on its control grid: the series with an ITK transform (``data2fmap_xfm``) and head-motion
    matrices (ignored), its first volume without the Jacobian and with a fallback readout time,
    both transforms with ``reproduce`` (SDC-26: ``data2fmap_xfm`` used) and refused by default,
    the thread settings."""
    shape = (24, 22, 16)
    aff = affine(shape, (3.0, 3.0, 3.5), oblique=False)
    aff[0, :] = -aff[0, :]
    head = ellipsoid(shape, 9, 10)
    vol = np.where(head, 300 + ints(160, shape, 0, 50), ints(161, shape, 0, 7))
    series = ctx.out("sub-01_task-x_bold.nii.gz")
    lx.save((np.stack([vol, vol + 4], -1).astype(np.int16), aff), series)
    first = ctx.out("sub-01_task-x_boldref.nii.gz")
    lx.save((vol.astype(np.int16), aff), first)
    grid = lx.sdcflows.bspline_grid(lx.Image(vol.astype(np.float32), aff), SDC_HF)
    coeff = ctx.out("coeff.nii.gz")
    lx.save((((ints(162, tuple(grid.shape), 0, 9) - 4) * 1.5).astype(np.float32), np.asarray(grid.affine)), coeff)  # fmt: skip
    xfm = _sdc_xfm(ctx.out("xfm.txt"))
    meta = {"PhaseEncodingDirection": "j-", "TotalReadoutTime": 0.05}
    hmc = [np.eye(4).tolist(), np.eye(4).tolist()]
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        a = lx.sdcflows.unwarp_workflow(series, meta, [coeff], data2fmap_xfm=xfm, hmc_xforms=hmc,
                                        out_dir=ctx.out("a"))  # fmt: skip
        b = lx.sdcflows.unwarp_workflow(first, {"PhaseEncodingDirection": "i"}, coeff,
                                        jacobian=False, fallback_total_readout_time=0.04,
                                        out_dir=ctx.out("b"))  # fmt: skip
        c = lx.sdcflows.unwarp_workflow(first, meta, coeff, data2fmap_xfm=xfm, fmap2data_xfm=xfm,
                                        out_dir=ctx.out("c"), upstream_defects="reproduce")  # fmt: skip
    for name, r in (("a", a), ("b", b), ("c", c)):
        for k in ("fieldmap", "corrected", "corrected_ref", "corrected_mask"):
            out[f"{name}.{k}"] = Nifti(getattr(r, k))
    out["c.both_refused"] = np.frombuffer(
        _sdc_error(lambda: lx.sdcflows.unwarp_workflow(first, meta, coeff, data2fmap_xfm=xfm,
                                                       fmap2data_xfm=xfm)).encode(),
        dtype=np.uint8,
    ).copy()  # fmt: skip
    out["num_threads"] = np.array(
        [a.num_threads, b.num_threads]
        + [lx.sdcflows.unwarp_num_threads(o, f, d) for o in (1, 8) for f in (None, 0.5, 12.5)
           for d in (False, True)],
        dtype=np.int64,
    )  # fmt: skip
    return out


@case(
    "py.sdcflows.match_histogram",
    covers=("lx.sdcflows.match_histogram", "lx.skimage.match_histograms"),
)
def _(ctx: Context) -> dict[str, Any]:
    """Histogram matching (sdcflows' ``match_histogram`` over scikit-image's
    ``match_histograms``): a scaled int16 image onto a float32 reference with masks (float64
    values), uint8 onto uint8 (``bincount``), uint16 onto float32 (SKI-02: corrected, and
    scikit-image's error with ``reproduce``), int16 onto a wider range (SDC-27: clamped), and
    arrays with channels on the first axis and float16."""
    shape = (14, 12, 10)
    aff = affine(shape, (2.0, 2.0, 2.5), oblique=False)
    base = ints(170, shape, 0, 211).astype(np.float64)
    files = {}
    for name, data in (
        ("ref_f", (base * 1.75 - 20).astype(np.float32)),
        ("ref_wide", (base * 400 - 9000).astype(np.float32)),
        ("ref_u8", ((base * 3) % 251).astype(np.uint8)),
        ("img_i16", ((base * 13) % 997 - 300).astype(np.int16)),
        ("img_u8", ((base * 5) % 199).astype(np.uint8)),
        ("img_u16", ((base * 31) % 4001).astype(np.uint16)),
        ("mask", (ints(171, shape, 0, 3) != 0).astype(np.uint8)),
    ):
        files[name] = ctx.out(f"{name}.nii.gz")
        lx.save((data, aff), files[name])
    scaled = ctx.out("img_scaled.nii.gz")
    lx.save((((base * 7) % 401).astype(np.int16), aff), scaled)
    hdr = lx.io.load(scaled).header.replace(scl_slope=0.5, scl_inter=3.0)
    lx.save(lx.io.load(scaled, scaled=False).replace(header=hdr), scaled)
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for label, args in (
            ("scaled", (files["ref_f"], scaled, files["mask"], files["mask"])),
            ("u8", (files["ref_u8"], files["img_u8"])),
            ("u16_float", (files["ref_f"], files["img_u16"])),
            ("wide", (files["ref_wide"], files["img_i16"])),
        ):
            out[label] = Nifti(lx.sdcflows.match_histogram(*args, out_dir=ctx.out(label)))
        # scikit-image's error (its type: numpy's message names the platform's intp)
        err = _sdc_error(lambda: lx.sdcflows.match_histogram(
            files["ref_f"], files["img_u16"], out_dir=ctx.out("r"), upstream_defects="reproduce"))  # fmt: skip
        out["u16_float.reproduce"] = np.frombuffer(
            err.split(":")[0].encode(), dtype=np.uint8
        ).copy()
    g = np.indices((6, 5, 4)).sum(0)
    rgb = np.stack([g * 3 % 17, g * 5 % 23, g * 7 % 29], 0).astype(np.float32)
    ref = np.stack([g * 2 % 19, g * 3 % 13, g % 7], 0).astype(np.float64) * 1.5
    out["arrays.channels"] = lx.skimage.match_histograms(rgb, ref, channel_axis=0)
    out["arrays.float16"] = lx.skimage.match_histograms((g / 3).astype(np.float16), ref[0])
    return out


@case("py.sdcflows.epi_mask", covers=("lx.sdcflows.epi_mask",))
def _(ctx: Context) -> dict[str, Any]:
    """sdcflows' quick EPI mask: a noisy float32 head image (grey opening and closing with
    balls, the percentile window, the centre of mass, the watershed) in both modes (SciPy's
    watershed across the edges and its queue change 7 voxels; corrected by default) and with
    numpy 2.3's arithmetic, a scaled int16 image whose object touches the edges, and the mask's
    file."""
    shape = (26, 28, 20)
    aff = affine(shape, (3.0, 3.0, 3.5), oblique=False)
    i, j, k = np.indices(shape)
    r2 = ((i - 13) / 9.0) ** 2 + ((j - 14) / 11.0) ** 2 + ((k - 10) / 7.0) ** 2
    noise = ints(252, shape, 0, 400)
    head = np.where(r2 < 1, 600 + noise, noise // 3) + 25 * ((i + 2 * j + k) % 3)
    edge = np.where(((i - 2) / 12.0) ** 2 + ((j - 14) / 16.0) ** 2 < 1, 800, 30) + (k % 4) * 9
    f32 = ctx.out("head.nii.gz")
    lx.save(((head / 7).astype(np.float32), aff), f32)
    i16 = ctx.out("edge.nii.gz")
    lx.save(((edge // 2).astype(np.int16), aff), i16)
    hdr = lx.io.load(i16).header.replace(scl_slope=2.0, scl_inter=3.0)
    lx.save(lx.io.load(i16, scaled=False).replace(header=hdr), i16)
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for label, path, ver, mode in (
            ("head", f32, "2.5.4", "fix"),
            ("head.reproduce", f32, "2.5.4", "reproduce"),
            ("head.2.3", f32, "2.3.5", "fix"),
            ("edge", i16, "2.5.4", "fix"),
        ):
            res = lx.sdcflows.epi_mask(
                path, ctx.out(f"{label}_mask.nii.gz"), numpy_version=ver, upstream_defects=mode
            )
            out[label] = Nifti(res.out_file)
            out[f"{label}.centre"] = np.asarray(res.centre, dtype=np.int64)
    return out


# ------------------------------------------------------------------------------------------------
# tedana's t2smap: the clean-room original (``crates/larmorx-tedana``, ``specs/t2smap.md`` §17.4)
#
# Through its own binding (``_core.tedana_t2smap_cleanroom``: t2smap's arguments, an environment
# table, the directory), and since 2026-11-12, when it was wired into the shared implementation
# choice, through the public entry points too: the command line (``cli.tedana.t2smap``: larmorx's
# options before the family) and ``lx.tedana.t2smap`` (``py.tedana.t2smap``). Every file the run
# writes is an output (NIfTI images by header and data), with its exit status and both streams;
# standard error with the case directory's name replaced, ``dataset_description.json`` without
# the host's ``Node`` and with larmorx's version replaced (the same checksum on every machine and
# at every release).

T2SMAP_SHAPE = (12, 10, 8, 4)
T2SMAP_TES_MS = (12, 28, 44)
T2SMAP_TES = ("-e", "0.012", "0.028", "0.044")
T2SMAP_ZOOMS = (3.0, 3.0, 3.5)


@functools.cache
def _t2smap_echoes() -> tuple[np.ndarray, ...]:
    """Three echoes (12 × 10 × 8 × 4, float64): S0 times the decay as a product of
    per-millisecond factors (1 − 1/T2*)^TE, with seeded multiplicative noise of ±2 %; a head and
    a brain over a dim background, a dropout band (x ≤ 2: the last echo at a tenth), rising
    voxels (y = 0: the last echo above the second, whose log-linear T2* is negative) and one
    noiseless voxel decaying with a T2* of 2 s (above ten times the cap: TED-05)."""
    shape = T2SMAP_SHAPE[:3]
    head = ellipsoid(shape, 9, 10)
    brain = ellipsoid(shape, 7, 10)
    i, j, k = np.indices(shape, dtype=np.int64)
    s0 = ints(301, shape, 10, 40) + 500 * head + 700 * brain + 9 * i * head
    t2 = np.where(brain, 24 + 2 * j + k, np.where(head, 14 + j, 6))
    t2[7, 6, 4] = 2000
    factor = 1.0 - 1.0 / t2
    decays = []
    for te in T2SMAP_TES_MS:
        decay = np.ones(shape)
        for _ in range(te):
            decay = decay * factor
        decays.append(s0 * decay)
    decays[2] = np.where(head & (i <= 2), decays[2] / 10, decays[2])
    decays[2] = np.where(head & (j == 0), decays[1] * 1.2, decays[2])
    noise = [ints(310 + e, T2SMAP_SHAPE, -100, 101) for e in range(len(decays))]
    for n in noise:
        n[7, 6, 4, :] = 0
    return tuple(d[..., np.newaxis] * (1.0 + n / 5000) for d, n in zip(decays, noise, strict=True))


def _t2smap_affine() -> np.ndarray:
    return affine(T2SMAP_SHAPE[:3], T2SMAP_ZOOMS, (1.5, -4.0, 6.0), oblique=False)


def _t2smap_header(data: np.ndarray, aff: np.ndarray, **fields: Any) -> NiftiHeader:
    zooms = (1.0, *T2SMAP_ZOOMS, 2.0, 1.0, 1.0, 1.0)
    return header_for(data, aff, pixdim=zooms, xyzt_units=10, **fields)


def _t2smap_mask() -> np.ndarray:
    return np.asfortranarray(ellipsoid(T2SMAP_SHAPE[:3], 8, 10).astype(np.uint8))


def _t2smap_nifti(ctx: Context, *, ext: str = ".nii.gz", version: int | None = None) -> list[str]:
    """The echoes as float32 NIfTI files ``e1<ext>``... and the mask ``mask<ext>`` in the case's
    directory; ``-d`` with the echoes' names."""
    aff = _t2smap_affine()
    names = []
    for e, echo in enumerate(_t2smap_echoes(), 1):
        data = np.asfortranarray(echo.astype(np.float32))
        lx.save(lx.Image(data, aff, _t2smap_header(data, aff)), ctx.out(f"e{e}{ext}"), version=version)  # fmt: skip
        names.append(f"e{e}{ext}")
    mask = _t2smap_mask()
    lx.save(lx.Image(mask, aff, header_for(mask, aff)), ctx.out(f"mask{ext}"), version=version)
    return ["-d", *names]


def _t2smap_zcat(ctx: Context) -> list[str]:
    """The three echoes stacked along z in one int16 file with ``scl_slope`` 0.5 and
    ``scl_inter`` 3 (the deprecated z-concatenated form, 12 × 10 × 24 × 4)."""
    stacked = np.concatenate(_t2smap_echoes(), axis=2)
    raw = np.asfortranarray(np.round((stacked - 3.0) / 0.5).astype(np.int16))
    aff = affine(raw.shape[:3], T2SMAP_ZOOMS, (1.5, -4.0, 6.0), oblique=False)
    hdr = _t2smap_header(raw, aff, scl_slope=0.5, scl_inter=3.0)
    _core.nifti_write(ctx.out("zcat.nii.gz"), raw, hdr.to_dict(), 2, 1)
    return ["-d", "zcat.nii.gz"]


def _analyze_header(shape: tuple[int, ...], datatype: int, bitpix: int) -> bytearray:
    """A little-endian ANALYZE 7.5 header read as SPM2's (nibabel): voxel sizes 3, 3, 3.5 and a
    2 s TR, the origin at voxel (6, 5, 4) (1-based, ``originator``), no scaling."""
    import struct

    h = bytearray(348)
    struct.pack_into("<i", h, 0, 348)
    struct.pack_into("<i", h, 32, 16384)
    h[38] = ord("r")
    dims = (*shape, *([1] * (7 - len(shape))))
    struct.pack_into("<8h", h, 40, len(shape), *dims)
    struct.pack_into("<2h", h, 70, datatype, bitpix)
    struct.pack_into("<8f", h, 76, 0.0, *T2SMAP_ZOOMS, 2.0, 0.0, 0.0, 0.0)
    struct.pack_into("<3h", h, 253, 6, 5, 4)
    return h


def _t2smap_analyze(ctx: Context) -> list[str]:
    """The echoes as int16 ANALYZE 7.5 pairs with SPM2's scaling (``funused1`` 0.5 and
    ``funused2`` 3: nibabel applies it in float64) and origin, and a uint8 ANALYZE mask."""
    import struct

    names = []
    for e, echo in enumerate(_t2smap_echoes(), 1):
        h = _analyze_header(T2SMAP_SHAPE, 4, 16)
        struct.pack_into("<2f", h, 112, 0.5, 3.0)
        (ctx.dir / f"a{e}.hdr").write_bytes(bytes(h))
        raw = np.round((echo - 3.0) / 0.5).astype("<i2")
        (ctx.dir / f"a{e}.img").write_bytes(raw.tobytes(order="F"))
        names.append(f"a{e}.img")
    (ctx.dir / "amask.hdr").write_bytes(bytes(_analyze_header(T2SMAP_SHAPE[:3], 2, 8)))
    (ctx.dir / "amask.img").write_bytes(_t2smap_mask().tobytes(order="F"))
    return ["-d", *names, "--mask", "amask.hdr"]


def _mgh(path: Path, data: np.ndarray, kind: int, dtype: str, tr: float) -> None:
    """An MGH image (big-endian; ``.mgz`` gzip-compressed): the grid of ``ROTATION`` times the
    voxel sizes, its centre at (2, −3, 5) mm, and the footer's repetition time ``tr`` (ms)."""
    import struct

    shape = (*data.shape, *([1] * (4 - data.ndim)))
    h = bytearray(284)
    struct.pack_into(">i4iii", h, 0, 1, *shape, kind, 0)
    struct.pack_into(">h", h, 28, 1)
    columns = [[ROTATION[r][c] for r in range(3)] for c in range(3)]
    struct.pack_into(">3f9f3f", h, 30, *T2SMAP_ZOOMS, *columns[0], *columns[1], *columns[2], 2.0, -3.0, 5.0)  # fmt: skip
    body = bytes(h) + data.astype(dtype).tobytes(order="F") + struct.pack(">5f", tr, 0, 0, 0, 0)
    path.write_bytes(gzip.compress(body, mtime=0) if path.suffix == ".mgz" else body)


def _t2smap_mgh(ctx: Context) -> list[str]:
    """The echoes as float32 ``.mgz`` files on an oblique grid (a 2000 ms TR in the footer) and
    a uint8 ``.mgh`` mask of the same grid."""
    names = []
    for e, echo in enumerate(_t2smap_echoes(), 1):
        _mgh(ctx.dir / f"m{e}.mgz", echo, 3, ">f4", 2000.0)
        names.append(f"m{e}.mgz")
    _mgh(ctx.dir / "mmask.mgh", _t2smap_mask(), 0, ">u1", 0.0)
    return ["-d", *names, "--mask", "mmask.mgh"]


def _t2smap_text(text: str, where: Path) -> str:
    """``text`` with the case directory's name as ``<dir>`` and ``/`` for the separators of the
    paths after it (standard error names the output directory as an absolute path)."""
    lines = []
    for line in text.replace(os.fspath(where), "<dir>").split("\n"):
        lines.append(line.replace("\\", "/") if "<dir>" in line else line)
    return "\n".join(lines)


def _t2smap_paths(text: str, where: Path) -> str:
    """``text`` with the case directory's name as ``<dir>``, ``lx.tedana.t2smap``'s temporary
    directory as ``<tmp>``, and ``/`` for the separators of the paths after them (in Python's
    lists the backslashes doubled)."""
    text = text.replace(os.fspath(where), "<dir>")
    text = re.sub(r"[^\s'\"\[]*larmorx-t2smap-[A-Za-z0-9_]+", "<tmp>", text)
    lines = []
    for line in text.split("\n"):
        if "<dir>" in line or "<tmp>" in line:
            line = line.replace("\\\\", "/").replace("\\", "/")
        lines.append(line)
    return "\n".join(lines)


def _t2smap_run(
    ctx: Context, name: str, *argv: str, mode: str = "fix", env: tuple = ()
) -> dict[str, Any]:
    """``t2smap <argv> --out-dir <name>`` by the clean-room original in the case's directory
    (``COLUMNS=80``, ``LARMORX_UPSTREAM_DEFECTS=<mode>``): its exit status and streams, and every
    file it wrote under ``<name>``."""
    variables = [("COLUMNS", "80"), ("LARMORX_UPSTREAM_DEFECTS", mode), *env]
    code, out, err = _core.tedana_t2smap_cleanroom(
        [*argv, "--out-dir", name], variables, os.fspath(ctx.dir)
    )
    return _t2smap_outputs(ctx, name, (code, out, err))


def _t2smap_outputs(ctx: Context, name: str, status: tuple[int, str, str]) -> dict[str, Any]:
    """A t2smap run's exit status and streams (the case directory's name replaced in standard
    error), and every file it wrote under ``<name>``."""
    code, out, err = status
    outputs: dict[str, Any] = _status_outputs(name, (code, out, _t2smap_text(err, ctx.dir)))
    for p in sorted((ctx.dir / name).rglob("*")):
        key = f"{name}/{p.relative_to(ctx.dir / name).as_posix()}"
        if not p.is_file():
            continue
        if p.name.endswith("dataset_description.json"):
            text = p.read_text(encoding="utf-8").replace(_core.__version__, "<version>")
            outputs[key] = re.sub(r'"Node": \{[^}]*\}', '"Node": {}', text)
        elif ".nii" in p.name:
            outputs[key] = Nifti(os.fspath(p))
        else:
            outputs[key] = File(os.fspath(p))
    return outputs


@case("cli.tedana.t2smap", covers=("cli:tedana t2smap",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx --n-threads 2 --upstream-defects reproduce --implementation clean-room tedana
    t2smap ...`` (the command line's dispatch to the clean-room original, in this process):
    larmorx's options before the family reach it (D13's mode; the thread count, t2smap's own
    ``--n-threads`` not given), relative names in the working directory; the log-linear fit with
    both mask methods, tedana's names (``--convention orig``)."""
    d = _t2smap_nifti(ctx)
    argv = [*d, *T2SMAP_TES, "--mask", "mask.nii.gz", "--masktype", "dropout", "decay",
            "--convention", "orig", "--out-dir", "out"]  # fmt: skip
    globals_ = ["--n-threads", "2", "--upstream-defects", "reproduce", "--implementation", "clean-room"]  # fmt: skip
    saved_dir, saved_env = os.getcwd(), dict(os.environ)
    for name in ("COLUMNS", "OMP_NUM_THREADS", "LARMORX_TEDANA_LIBRARIES"):
        os.environ.pop(name, None)
    os.environ["COLUMNS"] = "80"
    os.chdir(ctx.dir)
    try:
        seen = os.getcwd()  # the directory as the process names it (t2smap's log names it so)
        code, out, err = _core.cli_main(["larmorx", *globals_, "tedana", "t2smap", *argv], [], None)  # fmt: skip
    finally:
        os.chdir(saved_dir)
        os.environ.clear()
        os.environ.update(saved_env)
    return _t2smap_outputs(ctx, "out", (code, out, err.replace(seen, os.fspath(ctx.dir))))


@case("py.tedana.t2smap", covers=("lx.tedana.t2smap",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.tedana.t2smap(..., implementation="clean-room")`` in this process: in-memory float32
    echoes (written as NIfTI-1 by the wrapper) and a mask file, the curve fit with ``verbose``
    (every image of :class:`T2smapResult` read back, the failures and variance maps too), the
    table's columns, the registry, the description (its host and larmorx's version replaced),
    tedana's log (the temporary directory replaced) and the notices as warnings."""
    _t2smap_nifti(ctx)
    aff = _t2smap_affine()
    echoes = [(np.asfortranarray(e.astype(np.float32)), aff) for e in _t2smap_echoes()]
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        r = lx.tedana.t2smap(echoes, [0.012, 0.028, 0.044], mask=ctx.out("mask.nii.gz"),
                             fittype="curvefit", verbose=True, implementation="clean-room",
                             n_threads=2)  # fmt: skip
    out: dict[str, Any] = {}
    for name in ("t2star", "s0", "t2star_limited", "s0_limited", "optcom", "adaptive_mask",
                 "rmse", "fit_failures", "t2star_variance", "s0_variance",
                 "t2star_s0_covariance"):  # fmt: skip
        img = getattr(r, name)
        out[name] = img.data
        out[f"{name}.affine"] = img.affine
    for column, values in r.confounds.items():
        out[f"confounds.{column}"] = values
    out["files"] = json.dumps(r.files, sort_keys=True)
    generated = dict(r.dataset_description["GeneratedBy"][0])
    generated["Node"] = {}
    generated["Command"] = _t2smap_paths(generated["Command"], ctx.dir)
    generated["Python"] = generated["Python"].replace(_core.__version__, "<version>")
    description = {**r.dataset_description, "GeneratedBy": [generated]}
    out["dataset_description"] = json.dumps(description, sort_keys=True)
    out["log"] = _t2smap_paths(r.log, ctx.dir)
    out["implementation"] = f"{r.implementation.kind} {r.implementation.package}"
    notices = [w for w in caught if isinstance(w.message, lx.UpstreamDefectWarning)]
    out["warnings"] = "\n".join(f"{type(w.message).__name__}: {w.message}" for w in notices)
    return out


@case("tedana.t2smap.cleanroom.loglin")
def _(ctx: Context) -> dict[str, Any]:
    """The defaults (``loglin``, ``all``, ``t2s``, ``bids``, the dropout method) on float32
    echoes with a mask: the adaptive mask, the log-linear fit (the rising voxels' negative T2*),
    the floors and the cap, the RMSE, the table, the combination, the JSON files; two threads."""
    d = _t2smap_nifti(ctx)
    return _t2smap_run(ctx, "out", *d, *T2SMAP_TES, "--mask", "mask.nii.gz", "--n-threads", "2")


@case("tedana.t2smap.cleanroom.curvefit")
def _(ctx: Context) -> dict[str, Any]:
    """``--fittype curvefit --verbose --debug``: the trust-region fit of every voxel from the
    log-linear start, its failures (uint8), the variance and covariance maps, the DEBUG lines."""
    d = _t2smap_nifti(ctx)
    return _t2smap_run(ctx, "out", *d, *T2SMAP_TES, "--mask", "mask.nii.gz", "--fittype", "curvefit", "--verbose", "--debug", "--n-threads", "3")  # fmt: skip


@case("tedana.t2smap.cleanroom.ts")
def _(ctx: Context) -> dict[str, Any]:
    """``--fitmode ts --combmode paid``: a log-linear fit per voxel and volume (4D maps) and
    PAID's weights from each volume's means."""
    d = _t2smap_nifti(ctx)
    return _t2smap_run(ctx, "out", *d, *T2SMAP_TES, "--mask", "mask.nii.gz", "--fitmode", "ts", "--combmode", "paid")  # fmt: skip


@case("tedana.t2smap.cleanroom.curvefit-ts")
def _(ctx: Context) -> dict[str, Any]:
    """``--fittype curvefit --fitmode ts``: the curve fit per voxel and volume (its failures
    image 4D)."""
    d = _t2smap_nifti(ctx)
    return _t2smap_run(ctx, "out", *d, *T2SMAP_TES, "--mask", "mask.nii.gz", "--fittype", "curvefit", "--fitmode", "ts", "--n-threads", "2")  # fmt: skip


@case("tedana.t2smap.cleanroom.computed-mask")
def _(ctx: Context) -> dict[str, Any]:
    """No mask (nilearn's ``compute_epi_mask`` of the first echo), the decay method,
    ``--convention orig`` with a prefix, echo times in milliseconds (the deprecation warning),
    NIfTI-2 echoes (so NIfTI-2 outputs)."""
    d = _t2smap_nifti(ctx, ext=".nii", version=2)
    return _t2smap_run(ctx, "out", *d, "-e", "12", "28", "44", "--masktype", "decay", "--convention", "orig", "--prefix", "sub-01")  # fmt: skip


@case("tedana.t2smap.cleanroom.volumes")
def _(ctx: Context) -> dict[str, Any]:
    """``--masktype none`` with a dummy scan and an excluded volume: the mask and the fit from
    two of the three volumes left, the RMSE, the table and the combination of all three."""
    d = _t2smap_nifti(ctx)
    return _t2smap_run(ctx, "out", *d, *T2SMAP_TES, "--mask", "mask.nii.gz", "--masktype", "none", "--dummy-scans", "1", "--exclude", "3")  # fmt: skip


@case("tedana.t2smap.cleanroom.zcat-int16")
def _(ctx: Context) -> dict[str, Any]:
    """A z-concatenated int16 file with a scale and an intercept, both mask methods, no mask
    given (computed from the first echo's part), ``--n-independent-echos 2`` (its warnings)."""
    d = _t2smap_zcat(ctx)
    return _t2smap_run(ctx, "out", *d, *T2SMAP_TES, "--masktype", "dropout", "decay", "--n-independent-echos", "2")  # fmt: skip


@case("tedana.t2smap.cleanroom.reproduce")
def _(ctx: Context) -> dict[str, Any]:
    """tedana's defects reproduced (D13: ``LARMORX_UPSTREAM_DEFECTS=reproduce``) with the
    curve fit and numpy 2.3.5's results (``LARMORX_TEDANA_LIBRARIES=shared``): the cap of the
    limited maps only, glibc's exponentials, the notices' ``reproduced`` texts."""
    d = _t2smap_nifti(ctx)
    env = (("LARMORX_TEDANA_LIBRARIES", "shared"),)
    return _t2smap_run(ctx, "out", *d, *T2SMAP_TES, "--mask", "mask.nii.gz", "--fittype", "curvefit", mode=REPRODUCE, env=env)  # fmt: skip


@case("tedana.t2smap.cleanroom.failures")
def _(ctx: Context) -> dict[str, Any]:
    """Refusals: a parser error (exit 2, the usage), echo times in mixed units (``ValueError``
    after the call file), a mask of another grid (tedana's error chained to nilearn's) and an
    open-ended ``--exclude`` range (the output directory left empty), each exit 1."""
    d = _t2smap_nifti(ctx)
    other = np.zeros((6, 5, 4), np.uint8)
    other[1:5, 1:4, 1:3] = 1
    lx.save(lx.Image(other, _t2smap_affine(), header_for(other, _t2smap_affine())), ctx.out("other.nii.gz"))  # fmt: skip
    return {
        **_t2smap_run(ctx, "parser", *d, "-e", "--fittype", "loglin"),
        **_t2smap_run(ctx, "units", *d, "-e", "0.012", "28", "44"),
        **_t2smap_run(ctx, "grid", *d, *T2SMAP_TES, "--mask", "other.nii.gz"),
        **_t2smap_run(ctx, "exclude", *d, *T2SMAP_TES, "--exclude", "1:"),
    }


@case("tedana.t2smap.cleanroom.analyze")
def _(ctx: Context) -> dict[str, Any]:
    """ANALYZE 7.5 echoes and mask as nibabel loads them (SPM2's float64 scaling, its origin):
    tedana's in-memory NIfTI-1 images, so NIfTI-1 outputs on the origin's grid."""
    return _t2smap_run(ctx, "out", *_t2smap_analyze(ctx), *T2SMAP_TES)


@case("tedana.t2smap.cleanroom.mgh")
def _(ctx: Context) -> dict[str, Any]:
    """MGH echoes (``.mgz``, float32, oblique, the TR from the footer) and an ``.mgh`` mask."""
    return _t2smap_run(ctx, "out", *_t2smap_mgh(ctx), *T2SMAP_TES)


@case("tedana.t2smap.cleanroom.ted46")
def _(ctx: Context) -> dict[str, Any]:
    """TED-46 (relay C4, 2026-11-12): a block of 18 head voxels saturated at 255 in every echo
    and volume. ``reproduce`` solves their group as tedana's batch with the exact port of
    numpy's ``lstsq`` (their slope tedana's rounding noise); the default's curve fit takes the
    exact solution there (S0 255, T2* +inf, variances 0), and with two echoes per volume
    (``--fitmode ts``) their covariance +inf with SciPy's warning."""
    aff = _t2smap_affine()
    names = []
    for e, echo in enumerate(_t2smap_echoes(), 1):
        sat = echo.copy()
        sat[4:7, 3:6, 3:5, :] = 255.0
        data = np.asfortranarray(sat.astype(np.float32))
        lx.save(lx.Image(data, aff, _t2smap_header(data, aff)), ctx.out(f"s{e}.nii.gz"))
        names.append(f"s{e}.nii.gz")
    mask = _t2smap_mask()
    lx.save(lx.Image(mask, aff, header_for(mask, aff)), ctx.out("mask.nii.gz"))
    m = ("--mask", "mask.nii.gz")
    curve = ("--fittype", "curvefit", "--verbose")
    two = ("-d", *names[:2], "-e", "0.012", "0.028", *m, *curve, "--fitmode", "ts")
    return {
        **_t2smap_run(ctx, "noise", "-d", *names, *T2SMAP_TES, *m, mode=REPRODUCE),
        **_t2smap_run(ctx, "exact", "-d", *names, *T2SMAP_TES, *m, *curve, "--debug"),
        **_t2smap_run(ctx, "two", *two),
    }


# ================================================================================================
# fMRIPrep's confound estimation (the confounds' part, relay 2h-ii, 2026-11-12): nipype's,
# niworkflows' and fMRIPrep's steps (lx.confounds, lx.niworkflows) and larmorprepx's workflow
# ================================================================================================

#: The thread count of the confounds' cases (their results do not depend on it: each case was
#: run at 1, 2 and 4 threads when it was added).
CONFOUNDS_THREADS = 2

#: The T1w grid of the confounds' anatomy: 32 x 30 x 28 voxels of 1.5 mm (axis-aligned).
CONF_T1 = (32, 30, 28)


def _conf_t1_affine() -> np.ndarray:
    return affine(CONF_T1, (1.5, 1.5, 1.5), (0.5, -0.75, 1.0), oblique=False)


@functools.cache
def conf_tissues() -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """FAST-like partial-volume maps on ``CONF_T1`` (float32): grey matter in a shell near the
    brain's edge (a half-volume ring on each side, values 0-0.04 inside the white matter, under
    fMRIPrep's 0.05), white matter inside it, CSF in the centre and in the outer ring; and the
    brain mask (uint8)."""
    e = {k: ellipsoid(CONF_T1, k, 20) for k in (7, 16, 17, 18, 19)}
    inner = e[16] & ~e[7]
    ring = e[17] & ~e[16]
    outer = e[19] & ~e[18]
    gm = 1.0 * (e[18] & ~e[17]) + 0.5 * ring + 0.5 * outer + ints(70, CONF_T1, 0, 5) / 100 * inner
    wm = 1.0 * inner + 0.5 * ring
    csf = 1.0 * e[7] + 0.5 * outer
    return (
        gm.astype(np.float32),
        wm.astype(np.float32),
        csf.astype(np.float32),
        e[19].astype(np.uint8),
    )


@functools.cache
def conf_bold_mask() -> np.ndarray:
    """The BOLD mask on ``bold()``'s grid (uint8)."""
    return ellipsoid(SHAPE4[:3], 8, 10).astype(np.uint8)


def _conf_union_odd() -> np.ndarray:
    """A float32 mask for ``_binary_union``: 0.5 (truncated to 0: outside) in an ellipsoid,
    +inf, 1e19 and NaN in three corners, outside the BOLD mask (PIPE-74)."""
    v = np.where(ellipsoid(SHAPE4[:3], 6, 10), np.float32(0.5), np.float32(0))
    v[:2, :2, :2] = np.inf
    v[-2:, :2, :2] = 1e19
    v[:2, -2:, -2:] = np.nan
    return v.astype(np.float32)


def _conf_labels() -> np.ndarray:
    """A label image on the BOLD grid (int16): 1, 2, 3 and 4 in nested and shifted ellipsoids."""
    shape = SHAPE4[:3]
    v = ellipsoid(shape, 8, 10).astype(np.int16) + ellipsoid(shape, 5, 10, shift=2)
    return v + 2 * ellipsoid(shape, 3, 10, shift=-3)


def _write_float_hmc(path: Path) -> None:
    """``HMC_PARAMS`` as single-precision ITK affine transforms (``AffineTransform_float_3_3``)."""
    text = itk_text(HMC_PARAMS).replace("MatrixOffsetTransformBase_double", "AffineTransform_float")
    path.write_bytes(text.encode())


def _write_int16_bold(path: Path) -> None:
    """``bold()`` stored as int16 (its values rounded, ``scl_slope`` 0.5): TSNR's PIPE-51."""
    img = bold()
    data = np.asfortranarray(np.floor(img.data.astype(np.float64) * 2 + 0.5).astype(np.int16))
    fields = img.header.replace(datatype=4, bitpix=16, scl_slope=0.5, scl_inter=0.0).to_dict()
    _core.nifti_write(os.fspath(path), data, fields, 2, 1)


_WRITERS.update(
    {
        "conf_bold.nii.gz": lambda p: lx.save(bold(), p),
        "conf_bold_i16.nii": _write_int16_bold,
        "conf_bold_mask.nii.gz": lambda p: lx.save((conf_bold_mask(), bold().affine), p),
        "conf_boldref.nii.gz": lambda p: lx.save(
            lx.Image(np.asfortranarray(bold().data[..., 0]), bold().affine), p
        ),
        "conf_boldref.nii": lambda p: lx.save(
            lx.Image(np.asfortranarray(bold().data[..., 0]), bold().affine), p
        ),
        "conf_gm.nii.gz": lambda p: lx.save((conf_tissues()[0], _conf_t1_affine()), p),
        "conf_wm.nii.gz": lambda p: lx.save((conf_tissues()[1], _conf_t1_affine()), p),
        "conf_csf.nii.gz": lambda p: lx.save((conf_tissues()[2], _conf_t1_affine()), p),
        "conf_t1w_mask.nii.gz": lambda p: lx.save((conf_tissues()[3], _conf_t1_affine()), p),
        "conf_roi1.nii.gz": lambda p: lx.save(
            (ellipsoid(SHAPE4[:3], 5, 10, shift=2).astype(np.uint8), bold().affine), p
        ),
        "conf_roi2.nii.gz": lambda p: lx.save(
            (ellipsoid(SHAPE4[:3], 5, 10, shift=-2).astype(np.uint8), bold().affine), p
        ),
        "conf_empty.nii.gz": lambda p: lx.save((np.zeros(SHAPE4[:3], np.uint8), bold().affine), p),
        "conf_nss.nii.gz": lambda p: lx.save(
            bold().with_data(np.asfortranarray(bold().data * np.array([3, 1, 1, 1], np.float32))), p
        ),
        "conf_const.nii": lambda p: lx.save(
            lx.Image(np.full((6, 5, 4, 4), 7.0, np.float32), affine((6, 5, 4), (3.0, 3.0, 3.0))), p
        ),
        "conf_hmc_one.txt": lambda p: p.write_bytes(itk_text(HMC_PARAMS[1:2]).encode()),
        "conf_union_odd.nii": lambda p: lx.save((_conf_union_odd(), bold().affine), p),
        "conf_labels.nii.gz": lambda p: lx.save((_conf_labels(), bold().affine), p),
        "conf_hmc_float.txt": _write_float_hmc,
    }
)


def _conf_dir(ctx: Context, name: str) -> str:
    """A node's folder in the case's directory (nipype's working directory)."""
    os.makedirs(ctx.out(name), exist_ok=True)
    return ctx.out(name)


def _conf_text(path: str) -> bytes:
    """A table's text (a gzipped one decompressed: its header holds the time of writing)."""
    return _raw(path)


def _conf_notices(caught: list[Any]) -> str:
    """The notices raised, in order: each defect's ID, program and mode."""
    return "\n".join(
        f"{w.message.entry} {w.message.tool} {w.message.mode}"
        for w in caught
        if isinstance(w.message, lx.UpstreamDefectWarning)
    )


def _conf_nan(name: str, a: Any) -> dict[str, Any]:
    """An array output with its NaNs apart (numpy's NaNs carry the processor's sign: where they
    are, and the array with 0 there)."""
    a = np.asarray(a)
    if a.dtype.kind != "f" or not np.isnan(a).any():
        return {name: a}
    nan = np.isnan(a)
    return {name: np.where(nan, 0, a), f"{name}.nan": nan}


def _conf_files(root: str, where: Path) -> dict[str, Any]:
    """Every file under ``root``: NIfTI files by header and data, tables and JSON by their
    (decompressed) text, and the list of names."""
    out: dict[str, Any] = {"files": files_under(root)}
    for p in sorted(Path(root).rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(root).as_posix()
        if rel.endswith((".nii", ".nii.gz")) and not rel.endswith(".tsv.nii.gz"):
            out[rel] = Nifti(os.fspath(p))
        else:
            out[rel] = _conf_text(os.fspath(p)).replace(os.fspath(where).encode(), b"<dir>")
    return out


def _conf_cell(v: Any) -> str:
    """A value as pandas' ``to_csv`` writes it: ``n/a``, an integer, a float's ``repr``."""
    if v is None:
        return "n/a"
    if isinstance(v, (int, np.integer)) and not isinstance(v, bool):
        return str(int(v))
    return repr(float(v))


def _conf_series_table(path: str, columns: dict[str, list[Any]]) -> str:
    """A tab-separated table (pandas' text: ``n/a`` for missing values, Python's ``repr``)."""
    names = list(columns)
    rows = ["\t".join(names)]
    for i in range(len(columns[names[0]])):
        rows.append("\t".join(_conf_cell(columns[n][i]) for n in names))
    Path(path).write_text("\n".join(rows) + "\n", encoding="utf-8")
    return path


#: Six volumes of FSL-ordered motion parameters (rotations in radians, then translations in mm):
#: multiples of 1/1000 and 1/100.
CONF_FSL_PARAMS = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.002, -0.001, 0.003, 0.12, -0.05, 0.31],
    [0.004, 0.0, -0.002, 0.25, 0.08, -0.4],
    [-0.003, 0.005, 0.001, -0.6, 0.9, 0.05],
    [0.001, -0.004, 0.006, 0.02, -0.33, 0.17],
    [0.0, 0.002, -0.005, 0.71, 0.04, -0.28],
]


def _conf_params_text(rows: list[list[float]], index: bool = False) -> str:
    lines = []
    for i, row in enumerate(rows):
        values = [repr(float(v)) for v in row]
        lines.append("  ".join([str(i), *values] if index else values))
    return "\n".join(lines) + "\n"


def _conf_confounds_table(path: str) -> str:
    """fMRIPrep's ``concat`` table on six volumes: the signals, DVARS, FD, RMSD, CompCor and
    cosine columns, a non-steady-state outlier, the motion parameters (the first row's DVARS, FD
    and RMSD ``n/a``)."""
    n = 6
    v = ints(71, (n, 12), 0, 1000)
    cols: dict[str, list[Any]] = {
        "global_signal": [600 + v[i, 0] / 8 for i in range(n)],
        "csf": [700 + v[i, 1] / 16 for i in range(n)],
        "white_matter": [500 + v[i, 2] / 32 for i in range(n)],
        "csf_wm": [550 + v[i, 3] / 64 for i in range(n)],
        "tcompcor": [800 + v[i, 4] / 4 for i in range(n)],
        "std_dvars": [None, 1.25, 1.75, 0.5, 2.5, 0.75],
        "dvars": [None] + [20 + v[i, 5] / 50 for i in range(1, n)],
        "framewise_displacement": [None, 0.25, 0.75, 0.125, 0.5, 1.5],
        "rmsd": [None] + [v[i, 6] / 1000 for i in range(1, n)],
        "t_comp_cor_00": [(v[i, 7] - 500) / 1000 for i in range(n)],
        "a_comp_cor_00": [(v[i, 8] - 500) / 1000 for i in range(n)],
        "a_comp_cor_01": [(v[i, 9] - 500) / 1000 for i in range(n)],
        "cosine00": [(v[i, 10] - 500) / 2000 for i in range(n)],
        "non_steady_state_outlier00": [1.0] + [0.0] * (n - 1),
    }
    for k, name in enumerate(("rot_x", "rot_y", "rot_z", "trans_x", "trans_y", "trans_z")):
        cols[name] = [CONF_FSL_PARAMS[i][k] for i in range(n)]
    return _conf_series_table(path, cols)


# --- nipype's DVARS ---------------------------------------------------------------------------


@case(
    "py.confounds.dvars",
    covers=(
        "lx.confounds.compute_dvars",
        "lx.confounds.DvarsResult.as_tuple",
        "lx.confounds.compute_dvars_node",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """nipype's DVARS on the 4-volume series: ``compute_dvars`` of the files (newest libraries:
    numpy 2.5.4's percentiles, SciPy 1.18.1's ducc0 FFTs for nitime's AR(1)) and of the images in
    memory with fMRIPrep 25.2.6's libraries (numpy 2.2.6, SciPy 1.15.2's pocketfft), without the
    intensity normalisation, the zero-variance voxels removed; ``ComputeDVARS``' four files
    (``save_all``) with ``reproduce``."""
    t = CONFOUNDS_THREADS
    series, mask = ctx.file("conf_bold.nii.gz"), ctx.file("conf_bold_mask.nii.gz")
    out: dict[str, Any] = {}
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        r = lx.confounds.compute_dvars(series, mask, n_threads=t)
        for k, a in zip(("std", "nstd", "vxstd"), r.as_tuple(), strict=True):
            out.update(_conf_nan(f"newest.{k}", a))
        img = lx.Image(bold().data, bold().affine)
        old = lx.confounds.compute_dvars(
            img, lx.Image(conf_bold_mask(), bold().affine), remove_zerovariance=True,
            intensity_normalization=0, variance_tol=1e-7, numpy_version="2.2.6",
            scipy_version="1.15.2", n_threads=t,
        )  # fmt: skip
        for k in ("std", "nstd", "vxstd", "voxels", "ar1"):
            out.update(_conf_nan(f"2526.{k}", getattr(old, k)))
        node = lx.confounds.compute_dvars_node(
            series, mask, save_nstd=True, save_vxstd=True, save_all=True, out_dir=_conf_dir(ctx, "node"),
            upstream_defects=REPRODUCE, n_threads=t,
        )  # fmt: skip
    for k in ("out_std", "out_nstd", "out_vxstd", "out_all"):
        out[f"node.{k}"] = _conf_text(getattr(node, k))
    out["node.avg"] = [node.avg_std, node.avg_nstd, node.avg_vxstd]
    out["notices"] = _conf_notices(caught)
    return out


# --- nipype's CompCor -------------------------------------------------------------------------


def _conf_compcor(prefix: str, r: Any) -> dict[str, Any]:
    """A ``CompCorResult``'s files (masks by header and data) and arrays."""
    out: dict[str, Any] = {}
    for k in ("components_file", "pre_filter_file", "metadata_file"):
        if getattr(r, k) is not None:
            out[f"{prefix}.{k}"] = _conf_text(getattr(r, k))
    for i, m in enumerate(r.high_variance_masks or ()):
        out[f"{prefix}.mask{i}"] = Nifti(m)
    out.update(_conf_nan(f"{prefix}.components", r.components))
    if r.basis is not None:
        out.update(_conf_nan(f"{prefix}.basis", r.basis))
    return out


@case(
    "py.confounds.compcor",
    covers=(
        "lx.confounds.compcor",
        "lx.confounds.acompcor",
        "lx.confounds.tcompcor",
        "lx.niworkflows.robust_acompcor",
        "lx.niworkflows.robust_tcompcor",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """nipype's CompCor interfaces on the 4-volume series: ``ACompCor`` over the union of two
    masks with the Legendre pre-filter of degree 1, two components, the first volume ignored
    (three left: a degree 2 would fit them exactly), every file saved; ``TCompCor`` with the cosine pre-filter (the repetition time given), its
    high-variance mask at the 10 % threshold and 70 % of the variance; ``CompCor`` without a
    pre-filter over the intersection, every component, the repetition time from the header;
    each mask apart (``"none"``) with an empty third (PIPE-44 and PIPE-55 with
    ``failure_mode="NaN"``, both modes); niworkflows' ``RobustACompCor`` and ``RobustTCompCor``
    as fMRIPrep sets them (``reproduce``: glibc's ``cos``)."""
    t = CONFOUNDS_THREADS
    series = ctx.file("conf_bold.nii.gz")
    rois = [ctx.file("conf_roi1.nii.gz"), ctx.file("conf_roi2.nii.gz")]
    empty = ctx.file("conf_empty.nii.gz")
    out: dict[str, Any] = {}
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        a = lx.confounds.acompcor(
            series, rois, merge_method="union", num_components=2, regress_poly_degree=1,
            ignore_initial_volumes=1, save_pre_filter=True, save_metadata="meta.tsv",
            components_file="a.tsv", out_dir=_conf_dir(ctx, "acompcor"), n_threads=t,
        )  # fmt: skip
        out.update(_conf_compcor("acompcor", a))
        tc = lx.confounds.tcompcor(
            series, ctx.file("conf_bold_mask.nii.gz"), percentile_threshold=0.1,
            variance_threshold=0.7, pre_filter="cosine", repetition_time=2.0, high_pass_cutoff=8,
            save_pre_filter=True,
            save_metadata=True, mask_names=["brain"], out_dir=_conf_dir(ctx, "tcompcor"),
            n_threads=t,
        )  # fmt: skip
        out.update(_conf_compcor("tcompcor", tc))
        c = lx.confounds.compcor(
            series, rois, merge_method="intersect", num_components="all", pre_filter=False,
            header_prefix="cc_", save_metadata=True, out_dir=_conf_dir(ctx, "compcor"), n_threads=t,
        )  # fmt: skip
        out.update(_conf_compcor("compcor", c))
        for mode in ("fix", REPRODUCE):
            n = lx.confounds.acompcor(
                series, [rois[0], empty, rois[1], empty], merge_method="none",
                num_components="all", pre_filter="cosine", high_pass_cutoff=8,
                mask_names=["a", "empty", "b", "empty2"], save_pre_filter=True,
                save_metadata=True, failure_mode="NaN", out_dir=_conf_dir(ctx, f"none-{mode}"),
                upstream_defects=mode, n_threads=t,
            )  # fmt: skip
            out.update(_conf_compcor(f"none.{mode}", n))
        ra = lx.niworkflows.robust_acompcor(
            series, rois, components_file="acompcor.tsv", header_prefix="a_comp_cor_",
            pre_filter="cosine", save_pre_filter=True, save_metadata=True, mask_names=["CSF", "WM"],
            merge_method="none", failure_mode="NaN", variance_threshold=0.5,
            out_dir=_conf_dir(ctx, "robust_acompcor"), upstream_defects=REPRODUCE, n_threads=t,
        )  # fmt: skip
        out.update(_conf_compcor("robust_acompcor", ra))
        rt = lx.niworkflows.robust_tcompcor(
            series, ctx.file("conf_bold_mask.nii.gz"), components_file="tcompcor.tsv",
            header_prefix="t_comp_cor_", pre_filter="cosine", save_pre_filter=True,
            save_metadata=True, percentile_threshold=0.02, failure_mode="NaN",
            variance_threshold=0.5, out_dir=_conf_dir(ctx, "robust_tcompcor"),
            upstream_defects=REPRODUCE, n_threads=t,
        )  # fmt: skip
        out.update(_conf_compcor("robust_tcompcor", rt))
    out["notices"] = _conf_notices(caught)
    return out


@case(
    "py.confounds.noise",
    covers=(
        "lx.confounds.compute_noise_components",
        "lx.confounds.regress_poly",
        "lx.confounds.cosine_filter",
        "lx.confounds.cosine_drift",
        "lx.confounds.full_rank",
        "lx.confounds.compute_tstd",
        "lx.confounds.fallback_svd",
        "lx.confounds.combine_mask_files",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """The functions under CompCor: ``compute_noise_components`` on the series in memory (the
    cosine filter, a variance criterion, two masks; the Legendre filter of degree 2 with a count;
    no filter with ``"all"``); numpy's thin SVD (``fallback_svd``) on its four ``DGESDD`` paths
    above LAPACK's blocking size (130 and 200 or 250 rows and columns: OpenBLAS's blocked QR, LQ
    and bidiagonal reduction, the divide-and-conquer SVD) with numpy 2.5.4's and 2.3.5's LAPACK;
    ``regress_poly`` of degree 3 with numpy 2.5.4's and 2.2.6's Legendre values, with and
    without the mean; ``cosine_filter`` of 100 volumes (three cosines) and ``cosine_drift`` of
    50 cosines in both modes (GLIBC-07: glibc's ``cos`` under ``reproduce``); ``full_rank`` of a rank-deficient design (regularized) and of a full
    one; ``compute_tstd`` with zero and NaN deviations; ``combine_mask_files`` by index, union,
    intersection and none."""
    t = CONFOUNDS_THREADS
    rois = [ctx.file("conf_roi1.nii.gz"), ctx.file("conf_roi2.nii.gz")]
    data = np.asarray(bold().data)
    out: dict[str, Any] = {}
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        for tag, kw in (
            ("cosine", {"components_criterion": 0.6, "filter_type": "cosine", "period_cut": 8,
                        "repetition_time": 2.0}),
            ("poly", {"components_criterion": 2, "filter_type": "polynomial", "degree": 2}),
            ("none", {"components_criterion": "all", "filter_type": False}),
        ):  # fmt: skip
            comps, basis, meta = lx.confounds.compute_noise_components(
                data, rois, mask_names=["a", "b"], n_threads=t, **kw
            )
            out.update(_conf_nan(f"cnc.{tag}.components", comps))
            out.update(_conf_nan(f"cnc.{tag}.basis", basis))
            out[f"cnc.{tag}.metadata"] = json.dumps(
                {k: [repr(x) for x in np.asarray(v).tolist()] for k, v in meta.items()}
            )
        for shape in ((130, 250), (130, 200), (250, 130), (200, 130)):
            m, n = shape
            a = (ints(72 + m + n, shape, -500, 501) / 64).astype(np.float64)
            for nv in ("2.5.4", "2.3.5"):
                u, sv, vt = lx.confounds.fallback_svd(a, full_matrices=False, numpy_version=nv, n_threads=t)  # fmt: skip
                out[f"svd.{m}x{n}.{nv}.u"] = u
                out[f"svd.{m}x{n}.{nv}.s"] = sv
                out[f"svd.{m}x{n}.{nv}.vt"] = vt
        series = (ints(73, (40, 12), 0, 2000) / 16).astype(np.float64)
        for nv in ("2.5.4", "2.2.6"):
            for rm in (True, False):
                res, x = lx.confounds.regress_poly(3, series, remove_mean=rm, numpy_version=nv, n_threads=t)  # fmt: skip
                out[f"regress_poly.{nv}.{rm}.residuals"] = res
                out[f"regress_poly.{nv}.{rm}.regressors"] = x
        long = (ints(74, (200, 100), 0, 4000) / 32).astype(np.float64)
        filtered, drift = lx.confounds.cosine_filter(long, 2.0, 128, n_threads=t)
        out["cosine_filter.residuals"] = filtered
        out["cosine_filter.basis"] = drift
        frametimes = np.arange(100, dtype=np.float64) * 2.0
        for mode in ("fix", REPRODUCE):
            out[f"cosine_drift.{mode}"] = lx.confounds.cosine_drift(8, frametimes, upstream_defects=mode)  # fmt: skip
        design = np.stack([np.ones(30), np.arange(30.0), 2 * np.arange(30.0) + 1], axis=1)
        reg_x, cond = lx.confounds.full_rank(design, n_threads=t)
        out["full_rank.deficient"] = reg_x
        out["full_rank.deficient.c"] = [cond]
        full_x, full_c = lx.confounds.full_rank(long[:6].T.copy(), n_threads=t)
        out["full_rank.full"] = full_x
        out["full_rank.full.c"] = [full_c]
        tstd = (ints(75, (5, 8), 0, 50) / 4).astype(np.float64)
        tstd[:, 2] = 3.0
        tstd[1, 5] = np.nan
        out["compute_tstd"] = lx.confounds.compute_tstd(tstd, 1.0)
        out["compute_tstd.axis1"] = lx.confounds.compute_tstd(tstd, 2.0, axis=-1)
        for tag, kw in (("index", {"mask_index": 1}), ("union", {"mask_method": "union"}),
                        ("intersect", {"mask_method": "intersect"}), ("none", {"mask_method": "none"})):  # fmt: skip
            for i, img in enumerate(lx.confounds.combine_mask_files(rois, **kw)):
                out[f"combine.{tag}.{i}"] = np.asarray(img.data)
                out[f"combine.{tag}.{i}.affine"] = img.affine
    out["notices"] = _conf_notices(caught)
    return out


# --- nipype's TSNR, NonSteadyStateDetector and FramewiseDisplacement ---------------------------


@case("py.confounds.tsnr", covers=("lx.confounds.tsnr",))
def _(ctx: Context) -> dict[str, Any]:
    """nipype's ``TSNR``: the 4-volume float32 series alone; the series and a 3-D volume after it
    (five volumes) with the Legendre polynomials of degree 1 and 2 removed (the detrended
    series); the int16 series (``scl_slope`` 0.5) in both modes (PIPE-51: float32 maps by
    default, int16 with nibabel's scaling under ``reproduce``)."""
    t = CONFOUNDS_THREADS
    out: dict[str, Any] = {}
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        runs = {
            "plain": (ctx.file("conf_bold.nii.gz"), None, "fix"),
            "poly2": ([ctx.file("conf_bold.nii.gz"), ctx.file("conf_boldref.nii")], 2, "fix"),
            "i16.fix": (ctx.file("conf_bold_i16.nii"), None, "fix"),
            "i16.reproduce": (ctx.file("conf_bold_i16.nii"), 1, REPRODUCE),
        }
        for tag, (src, degree, mode) in runs.items():
            r = lx.confounds.tsnr(
                src, degree, out_dir=_conf_dir(ctx, tag), upstream_defects=mode, n_threads=t
            )
            for k in ("tsnr_file", "mean_file", "stddev_file", "detrended_file"):
                if getattr(r, k) is not None:
                    out[f"{tag}.{k}"] = Nifti(getattr(r, k))
    out["notices"] = _conf_notices(caught)
    return out


@case("py.confounds.nonsteady", covers=("lx.confounds.nonsteady_state_detector",))
def _(ctx: Context) -> dict[str, Any]:
    """nipype's ``NonSteadyStateDetector``: the float32 series (its means in float32), the series
    with a bright first volume (one volume to discard), the int16 series with a scale (its means
    in float64) and a constant series in both modes (PIPE-23: a median absolute deviation of 0)."""
    t = CONFOUNDS_THREADS
    out: dict[str, Any] = {}
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        for tag, name, mode in (
            ("f32", "conf_bold.nii.gz", "fix"),
            ("bright", "conf_nss.nii.gz", "fix"),
            ("i16", "conf_bold_i16.nii", "fix"),
            ("const.fix", "conf_const.nii", "fix"),
            ("const.reproduce", "conf_const.nii", REPRODUCE),
        ):
            r = lx.confounds.nonsteady_state_detector(
                ctx.file(name), upstream_defects=mode, n_threads=t
            )
            out[f"{tag}.n"] = [r.n_volumes_to_discard]
            out[f"{tag}.global_signal"] = r.global_signal
    out["notices"] = _conf_notices(caught)
    return out


@case(
    "py.confounds.framewise",
    covers=("lx.confounds.framewise_displacement", "lx.confounds.normalize_mc_params"),
)
def _(ctx: Context) -> dict[str, Any]:
    """nipype's ``FramewiseDisplacement`` from six volumes' parameters of every source: FSL's,
    SPM's (the same numbers), AFNI's with an index column and FS-FAST's (degrees), nipy's affine
    parameters in both modes (6 values; 12 with log-scales and a second rotation: glibc's or the
    correctly rounded ``sin``, ``cos`` and ``exp``, GLIBC-07) with a radius of 40 mm; and
    ``normalize_mc_params`` of single rows, an int8 rotation vector whose squares wrap
    (PIPE-60)."""
    out: dict[str, Any] = {}
    fsl = CONF_FSL_PARAMS
    afni = [[r[5] * 100, r[3] * 100, r[4] * 100, r[0] * 50, r[1] * 50, r[2] * 50] for r in fsl]
    nipy6 = [[r[3], r[4], r[5], r[0], r[1], r[2]] for r in fsl]
    nipy12 = [
        [*r, (k - 2) / 100, k / 200, -k / 400, r[3] / 2, -r[5] / 4, r[4]]
        for k, r in enumerate(nipy6)
    ]
    tables = {
        "fsl": ("FSL", _conf_params_text(fsl), "fix"),
        "spm": ("SPM", _conf_params_text(nipy6), "fix"),
        "afni": ("AFNI", _conf_params_text(afni, index=True), "fix"),
        "fsfast": ("FSFAST", _conf_params_text(afni), "fix"),
        "nipy6": ("NIPY", _conf_params_text(nipy6), "fix"),
        "nipy12.fix": ("NIPY", _conf_params_text(nipy12), "fix"),
        "nipy12.reproduce": ("NIPY", _conf_params_text(nipy12), REPRODUCE),
    }
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        for tag, (source, text, mode) in tables.items():
            path = ctx.out(f"{tag}.par")
            Path(path).write_text(text)
            r = lx.confounds.framewise_displacement(
                path, source, radius=40.0, out_file=f"fd_{tag}.txt", out_dir=ctx.dir,
                upstream_defects=mode,
            )  # fmt: skip
            out[f"{tag}.file"] = _conf_text(r.out_file)
            out[f"{tag}.fd"] = r.fd
            out[f"{tag}.average"] = [r.fd_average]
        rows = {
            "fsl": (np.array(fsl[3]), "fsl", "fix"),
            "afni7": (np.array([4.0, *afni[2]]), "AFNI", "fix"),
            "nipy7": (np.array([*nipy6[4], 1.25]), "NIPY", "fix"),
            "nipy12.2526": (np.array(nipy12[5]), "NIPY", REPRODUCE),
            "nipy.int8": (np.array([1, 2, 3, 12, 0, 0], np.int8), "NIPY", "fix"),
        }
        for tag, (row, source, mode) in rows.items():
            nv = "2.2.6" if tag.endswith("2526") else "2.5.4"
            out[f"normalize.{tag}"] = lx.confounds.normalize_mc_params(
                row, source, numpy_version=nv, upstream_defects=mode
            )
    out["notices"] = _conf_notices(caught)
    return out


# --- fMRIPrep's table steps, motion parameters and masks ----------------------------------------


def _conf_metadata_table(path: str) -> str:
    """aCompCor's ``component_metadata.tsv``: CSF, WM and combined components, some dropped; two
    values with 11 decimals whose 10-decimal JSON values ujson rounds otherwise (PD-02)."""
    rows = [
        ("a_comp_cor_00", "CSF", 10.5, 0.6, 0.6, True),
        ("a_comp_cor_01", "CSF", 6.25, 0.3, 0.9, True),
        ("dropped_0", "CSF", 2.125, 0.1, 1.0, False),
        ("a_comp_cor_02", "WM", 8.123456789, "0.50000000025", 0.75, True),
        ("dropped_1", "WM", 4.5, "0.50000000095", 1.0, False),
        ("a_comp_cor_03", "combined", 12.75, 0.55, 0.55, True),
        ("a_comp_cor_04", "combined", 7.5, 0.3, 0.85, True),
    ]
    head = "component\tmask\tsingular_value\tvariance_explained\tcumulative_variance_explained\tretained"  # fmt: skip
    lines = [head] + ["\t".join(f"{v:.10f}" if isinstance(v, float) else str(v) for v in r) for r in rows]  # fmt: skip
    Path(path).write_text("\n".join(lines) + "\n", encoding="utf-8")
    return path


@case(
    "py.confounds.tables",
    covers=(
        "lx.confounds.fmriprep_framewise_displacement",
        "lx.confounds.filter_dropped",
        "lx.confounds.rename_acompcor",
        "lx.confounds.gather_confounds",
        "lx.niworkflows.framewise_displacement",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """fMRIPrep's table steps on pandas' reading and writing (pandas 3.0.6 and 2.2.3, both
    modes: PD-01's correctly rounded reading by default): ``FramewiseDisplacement`` of a motion
    table and of a gzipped one (niworkflows' copy too), ``FilterDropped`` and
    ``RenameACompCor`` of aCompCor's metadata, ``GatherConfounds`` of every input (the shorter
    DVARS tables aligned at the end) and without the signals (PIPE-63: the rows in volume order,
    fMRIPrep's order under ``reproduce``)."""
    out: dict[str, Any] = {}
    cols = {
        n: [CONF_FSL_PARAMS[i][k] for i in range(6)]
        for k, n in enumerate(("rot_x", "rot_y", "rot_z", "trans_x", "trans_y", "trans_z"))
    }
    motion = _conf_series_table(ctx.out("motion.tsv"), cols)
    Path(ctx.out("motion.tsv.gz")).write_bytes(gzip.compress(Path(motion).read_bytes(), mtime=0))
    meta = _conf_metadata_table(ctx.out("component_metadata.tsv"))
    v = ints(76, (6, 5), 0, 1000)
    comps = _conf_series_table(
        ctx.out("acompcor.tsv"),
        {f"a_comp_cor_{k:02d}": [(v[i, k] - 500) / 997 for i in range(6)] for k in range(5)},
    )
    signals = _conf_series_table(
        ctx.out("signals.tsv"),
        {"GlobalSignal": [600 + v[i, 0] / 3 for i in range(6)],
         "CSF": [700 + v[i, 1] / 7 for i in range(6)], "white matter": [500.5] * 6},
    )  # fmt: skip
    dvars = ctx.out("dvars.tsv")
    Path(dvars).write_text(
        "dvars\n" + "".join(f"{_conf_cell(20 + v[i, 2] / 9)}\n" for i in range(5))
    )
    std_dvars = ctx.out("std_dvars.tsv")
    Path(std_dvars).write_text(
        "std_dvars\n" + "".join(f"{_conf_cell(v[i, 3] / 333)}\n" for i in range(5))
    )
    cos = _conf_series_table(ctx.out("cos.tsv"), {"Cosine00": [(v[i, 4] - 500) / 101 for i in range(6)]})  # fmt: skip
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        for pv in ("3.0.6", "2.2.3"):
            for mode in ("fix", REPRODUCE):
                tag = f"{pv}.{mode}"
                d = _conf_dir(ctx, tag)
                kw = {"out_dir": d, "pandas_version": pv, "upstream_defects": mode}
                fd = lx.confounds.fmriprep_framewise_displacement(motion, **kw)
                out[f"{tag}.fd"] = _conf_text(fd)
                fdz = lx.confounds.fmriprep_framewise_displacement(motion + ".gz", radius=40, **kw)
                out[f"{tag}.fd.gz"] = _conf_text(fdz)
                out[f"{tag}.fd.name"] = Path(fdz).name
                filt = lx.confounds.filter_dropped(meta, **kw)
                out[f"{tag}.filtered"] = _conf_text(filt)
                ren = lx.confounds.rename_acompcor(comps, meta, **kw)
                out[f"{tag}.renamed.components"] = _conf_text(ren.components_file)
                out[f"{tag}.renamed.metadata"] = _conf_text(ren.metadata_file)
                g = lx.confounds.gather_confounds(
                    signals=signals, dvars=dvars, std_dvars=std_dvars, fd=fd, acompcor=ren.components_file,
                    cos_basis=cos, motion=motion, **kw,
                )  # fmt: skip
                out[f"{tag}.gathered"] = _conf_text(g.confounds_file)
                out[f"{tag}.gathered.list"] = "\n".join(g.confounds_list)
                d63 = _conf_dir(ctx, f"{tag}.pipe63")
                g63 = lx.confounds.gather_confounds(
                    dvars=dvars, fd=fd, motion=motion, out_dir=d63, pandas_version=pv,
                    upstream_defects=mode,
                )  # fmt: skip
                out[f"{tag}.pipe63"] = _conf_text(g63.confounds_file)
        nw = lx.niworkflows.framewise_displacement(motion, out_dir=_conf_dir(ctx, "niworkflows"))
        out["niworkflows.fd"] = _conf_text(nw)
    out["notices"] = _conf_notices(caught)
    return out


@case(
    "py.confounds.motion",
    covers=(
        "lx.confounds.fsl_motion_params",
        "lx.confounds.fsl_rms_deviation",
        "lx.niworkflows.fsl_motion_params",
        "lx.niworkflows.fsl_rms_deviation",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """fMRIPrep's ``FSLMotionParams`` and ``FSLRMSDeviation`` of the four head-motion transforms
    (ITK text, double precision) against the series' first volume: fMRIPrep 25.2.7's form
    (newest numpy) with a gzipped table for a ``.nii.gz`` reference, 25.2.6's form with numpy
    2.2.6 in both modes (PIPE-73: the transforms read in single precision under
    ``reproduce``), the single-precision transforms, one transform alone (PIPE-71); niworkflows'
    copies (1.15.4: 25.2.7's form, 1.15.2: 25.2.6's)."""
    t = CONFOUNDS_THREADS
    hmc, ref, refgz = ctx.file("hmc.txt"), ctx.file("conf_boldref.nii"), ctx.file("conf_boldref.nii.gz")  # fmt: skip
    out: dict[str, Any] = {}
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        runs = {
            "2527": (hmc, refgz, "25.2.7", "2.5.4", "fix"),
            "2526.fix": (hmc, ref, "25.2.6", "2.2.6", "fix"),
            "2526.reproduce": (hmc, ref, "25.2.6", "2.2.6", REPRODUCE),
            "float": (ctx.file("conf_hmc_float.txt"), ref, "25.2.7", "2.5.4", "fix"),
            "one": (ctx.file("conf_hmc_one.txt"), ref, "25.2.7", "2.5.4", "fix"),
        }
        for tag, (x, r, fv, nv, mode) in runs.items():
            d = _conf_dir(ctx, tag)
            mp = lx.confounds.fsl_motion_params(
                x, r, out_dir=d, fmriprep_version=fv, numpy_version=nv, upstream_defects=mode,
                n_threads=t,
            )  # fmt: skip
            out[f"{tag}.motion"] = _conf_text(mp.out_file)
            out[f"{tag}.motion.name"] = Path(mp.out_file).name
            out[f"{tag}.params"] = mp.params
            rd = lx.confounds.fsl_rms_deviation(x, r, out_dir=d, upstream_defects=mode)
            out[f"{tag}.rmsd"] = _conf_text(rd.out_file)
            out.update(_conf_nan(f"{tag}.rmsd.values", rd.rmsd))
        for nv in ("1.15.4", "1.15.2"):
            d = _conf_dir(ctx, f"niworkflows-{nv}")
            mp = lx.niworkflows.fsl_motion_params(hmc, ref, out_dir=d, niworkflows_version=nv, n_threads=t)  # fmt: skip
            out[f"niworkflows.{nv}.motion"] = _conf_text(mp.out_file)
        rd = lx.niworkflows.fsl_rms_deviation(hmc, ref, out_dir=_conf_dir(ctx, "niworkflows-rmsd"))
        out["niworkflows.rmsd"] = _conf_text(rd.out_file)
    out["notices"] = _conf_notices(caught)
    return out


@case(
    "py.confounds.masks",
    covers=(
        "lx.confounds.binary_union",
        "lx.confounds.acompcor_masks",
        "lx.confounds.acompcor_masks_node",
        "lx.confounds.mask2vf",
        "lx.confounds.get_zooms",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """fMRIPrep's masks: the union of two masks, and of the BOLD mask with a float32 one holding
    0.5 (truncated: outside) and +inf in both modes (PIPE-74); the aCompCor masks from the
    partial-volume maps and through the segmentation path (``mask2vf``'s Gaussian with the BOLD
    voxel sizes; ``aCompCorMasks`` too); ``mask2vf`` to an array and to a file; ``_get_zooms``
    of the series and of a 3-D image."""
    t = CONFOUNDS_THREADS
    tpms = [ctx.file("conf_gm.nii.gz"), ctx.file("conf_wm.nii.gz"), ctx.file("conf_csf.nii.gz")]
    zooms = lx.confounds.get_zooms(ctx.file("conf_bold.nii.gz"))
    out: dict[str, Any] = {
        "zooms.bold": list(zooms),
        "zooms.t1": list(lx.confounds.get_zooms(tpms[0])),
    }
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        u = lx.confounds.binary_union(
            ctx.file("conf_roi1.nii.gz"), ctx.file("conf_roi2.nii.gz"),
            out_dir=_conf_dir(ctx, "union"), n_threads=t,
        )  # fmt: skip
        out["union"] = Nifti(u)
        for mode in ("fix", REPRODUCE):
            u = lx.confounds.binary_union(
                ctx.file("conf_bold_mask.nii.gz"), ctx.file("conf_union_odd.nii"),
                out_dir=_conf_dir(ctx, f"union-{mode}"), n_threads=t, upstream_defects=mode,
            )  # fmt: skip
            out[f"union.{mode}"] = Nifti(u)
        for aseg in (False, True):
            masks = lx.confounds.acompcor_masks(
                tpms, aseg, zooms if aseg else None, out_dir=_conf_dir(ctx, f"acc-{aseg}"),
                n_threads=t,
            )  # fmt: skip
            for i, m in enumerate(masks):
                out[f"acc.{aseg}.{i}"] = Nifti(m)
                out[f"acc.{aseg}.{i}.name"] = Path(m).name
        node = lx.confounds.acompcor_masks_node(
            tpms, zooms, is_aseg=True, out_dir=_conf_dir(ctx, "node"), n_threads=t
        )
        for i, m in enumerate(node.out_masks):
            out[f"node.{i}"] = Nifti(m)
        out["mask2vf.array"] = lx.confounds.mask2vf(tpms[2], [3.0, 3.0, 3.25], n_threads=t)
        f = lx.confounds.mask2vf(tpms[1], out_file=ctx.out("wm_vf.nii.gz"), n_threads=t)
        out["mask2vf.file"] = Nifti(f)
    out["notices"] = _conf_notices(caught)
    return out


# --- niworkflows' confound model, table and morphology steps -------------------------------------


@case(
    "py.niworkflows.confounds",
    covers=(
        "lx.niworkflows.expand_model",
        "lx.niworkflows.parse_formula",
        "lx.niworkflows.temporal_derivatives",
        "lx.niworkflows.exponential_terms",
        "lx.niworkflows.ConfoundTable.as_dict",
        "lx.niworkflows.spike_regressors",
        "lx.niworkflows.spike_regressors_node",
        "lx.niworkflows.normalize_motion_params",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """niworkflows' confound model on a six-volume ``concat`` table: ``ExpandModel`` with
    fMRIPrep's formula (pandas 3.0.6 and 2.2.3) and with derivatives 1 and 2, cubes (glibc's or
    the correctly rounded ``pow``: GLIBC-07) and the shorthands ``acc``, ``tcc``, ``nss``,
    ``dvall`` (PIPE-64: niworkflows' ``KeyError: 'std_dvarsall'`` under ``reproduce``); ``parse_formula``, ``temporal_derivatives`` and
    ``exponential_terms`` on the table in memory (an int64 column too); ``SpikeRegressors`` with
    fMRIPrep's thresholds and with lags 0 to 2 and a minimum run of 2 in both modes, and
    ``spike_regressors`` of a spike with lags 1 and 2 and a minimum run of 4 in both modes
    (PIPE-67, PIPE-68), and a mask of two criteria without concatenating; ``NormalizeMotionParams``
    of FSL's and AFNI's parameters (with the index column) and of one row in both modes
    (PIPE-70)."""
    table = _conf_confounds_table(ctx.out("confounds.tsv"))
    out: dict[str, Any] = {}

    def frame(prefix: str, ct: Any) -> None:
        out[f"{prefix}.names"] = "\n".join(ct.names)
        for name, col in ct.as_dict().items():
            out.update(_conf_nan(f"{prefix}.{name}", np.asarray(col)))

    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        for pv in ("3.0.6", "2.2.3"):
            e = lx.niworkflows.expand_model(table, out_dir=_conf_dir(ctx, f"expand-{pv}"), pandas_version=pv)  # fmt: skip
            out[f"expand.{pv}"] = _conf_text(e)
        formula = "d1-2(rps + wm)^3 + (acc + tcc)^^2 + nss + dvall"
        for mode in ("fix", REPRODUCE):
            try:
                e = lx.niworkflows.expand_model(
                    table, formula, output_file="model.tsv", out_dir=_conf_dir(ctx, f"model-{mode}"),
                    upstream_defects=mode,
                )  # fmt: skip
                out[f"model.{mode}"] = _conf_text(e)
            except KeyError as error:  # PIPE-64 reproduced: `dvall` read as `std_dvarsall`
                out[f"model.{mode}"] = f"{type(error).__name__}: {error}"
            s = lx.niworkflows.spike_regressors_node(
                table, lags=(0, 1, 2), minimum_contiguous=2, out_dir=_conf_dir(ctx, f"spikes-{mode}"),
                upstream_defects=mode,
            )  # fmt: skip
            out[f"spikes.{mode}"] = _conf_text(s)
        s = lx.niworkflows.spike_regressors_node(table, out_dir=_conf_dir(ctx, "spikes"))
        out["spikes.fmriprep"] = _conf_text(s)
        data = {
            "a": np.array([1.5, 2.25, -0.75, 4.0, 0.125, -3.5, 2.0, 0.5]),
            "b": np.array([3, -1, 4, 1, -5, 9, 2, -6], np.int64),
            "framewise_displacement": np.array([np.nan, 0.75, *[0.25] * 6]),
            "std_dvars": np.array([np.nan, *[1.25] * 7]),
        }
        variables, parsed = lx.niworkflows.parse_formula("dd1(a + b)^^2 + others", data)
        out["parse.variables"] = "\n".join(variables)
        frame("parse", parsed)
        frame("derivatives", lx.niworkflows.temporal_derivatives([1, 2], ["a", "b"], data).data)
        frame("powers", lx.niworkflows.exponential_terms([2, 3], ["a", "b"], data).data)
        for mode in ("fix", REPRODUCE):
            frame(
                f"spike_regressors.{mode}",
                lx.niworkflows.spike_regressors(
                    data, lags=[1, 2], minimum_contiguous=4, upstream_defects=mode
                ),
            )
        frame(
            "spike_regressors.mask",
            lx.niworkflows.spike_regressors(
                data, {"a": ("<", 0.0), "b": (">", 3.5)}, header_prefix="spike", concatenate=False,
                output="mask",
            ),
        )  # fmt: skip
        fsl = Path(ctx.out("fsl.par"))
        fsl.write_text(_conf_params_text(CONF_FSL_PARAMS))
        afni = Path(ctx.out("afni.1D"))
        afni.write_text(_conf_params_text([[100 * v for v in r] for r in CONF_FSL_PARAMS], index=True))  # fmt: skip
        one = Path(ctx.out("one.par"))
        one.write_text(_conf_params_text(CONF_FSL_PARAMS[2:3]))
        for tag, path, fmt, mode in (("fsl", fsl, "FSL", "fix"), ("afni", afni, "AFNI", "fix"),
                                     ("one", one, "FSL", "fix")):  # fmt: skip
            n = lx.niworkflows.normalize_motion_params(
                path, format=fmt, out_dir=_conf_dir(ctx, f"normalize-{tag}"), upstream_defects=mode
            )
            out[f"normalize.{tag}"] = _conf_text(n)
    out["notices"] = _conf_notices(caught)
    return out


@case(
    "py.niworkflows.utility",
    covers=(
        "lx.niworkflows.add_tsv_header",
        "lx.niworkflows.dict_merge",
        "lx.niworkflows.tsv2json",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """niworkflows' utilities: ``AddTSVHeader`` of DVARS-like tables (several rows; one row in
    both modes: PIPE-61), ``DictMerge`` (later values win), ``TSV2JSON`` of aCompCor's metadata
    as fMRIPrep formats it (the mask column dropped, ``Method`` added, snake and camel case) to a
    dictionary and to a file with pandas 3.0.6 and 2.2.3 in both modes (PD-01, PD-02)."""
    v = ints(77, (5, 3), 0, 10000)
    many = Path(ctx.out("dvars_nstd.tsv"))
    many.write_text("".join(f"{v[i, 0] / 7:0.6f}\t{v[i, 1] / 9:0.6f}\n" for i in range(5)))
    row = Path(ctx.out("dvars_one.tsv"))
    row.write_text(f"{v[0, 2] / 11:0.6f}\t{v[1, 2] / 13:0.6f}\t{v[2, 2] / 3:0.6f}\n")
    meta = _conf_metadata_table(ctx.out("component_metadata.tsv"))
    out: dict[str, Any] = {}
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        h = lx.niworkflows.add_tsv_header(many, ["dvars", "std"], out_dir=_conf_dir(ctx, "many"))
        out["header.many"] = _conf_text(h)
        for mode in ("fix", REPRODUCE):
            h = lx.niworkflows.add_tsv_header(
                row, ["a", "b", "c"] if mode == "fix" else ["a"], out_dir=_conf_dir(ctx, f"one-{mode}"),
                upstream_defects=mode,
            )  # fmt: skip
            out[f"header.one.{mode}"] = _conf_text(h)
        merged = lx.niworkflows.dict_merge(
            [{"a": 1, "b": {"x": 2}}, {"c": [3.5]}, {"a": "later", "d": None}]
        )
        out["dict_merge"] = json.dumps(merged)
        for pv in ("3.0.6", "2.2.3"):
            for mode in ("fix", REPRODUCE):
                kw = {"pandas_version": pv, "upstream_defects": mode}
                d = lx.niworkflows.tsv2json(
                    meta, "component", output=None, drop_columns=["mask"],
                    additional_metadata={"Method": "tCompCor"}, enforce_case=True, **kw,
                )  # fmt: skip
                out[f"tsv2json.{pv}.{mode}"] = json.dumps(d)
                f = lx.niworkflows.tsv2json(
                    meta, "component", additional_metadata={"Method": "aCompCor"},
                    out_dir=_conf_dir(ctx, f"json-{pv}-{mode}"), **kw,
                )  # fmt: skip
                out[f"tsv2json.{pv}.{mode}.file"] = _conf_text(f)
    out["notices"] = _conf_notices(caught)
    return out


@case(
    "py.niworkflows.morphology",
    covers=(
        "lx.niworkflows.binary_dilation",
        "lx.niworkflows.binary_subtraction",
        "lx.niworkflows.image_binary_dilation",
        "lx.niworkflows.signal_extraction",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """niworkflows' morphology and signals: ``BinaryDilation`` of the BOLD mask by ``ball(2)``,
    ``BinarySubtraction`` (the crown), ``image_binary_dilation`` by ``ball(1.5)`` and by
    ``ball(-2)`` under ``reproduce`` (PIPE-77: scikit-image's footprint of a negative radius);
    ``SignalExtraction`` of the series in three probability maps and the tCompCor-like mask
    (numpy 2.5.4's and 2.2.6's summation) and in a label image (its values in ascending order)."""
    t = CONFOUNDS_THREADS
    mask = ctx.file("conf_bold_mask.nii.gz")
    out: dict[str, Any] = {}
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        dilated = lx.niworkflows.binary_dilation(
            mask, out_dir=_conf_dir(ctx, "dilated"), n_threads=t
        )
        out["dilated"] = Nifti(dilated)
        crown = lx.niworkflows.binary_subtraction(dilated, mask, out_dir=_conf_dir(ctx, "crown"), n_threads=t)  # fmt: skip
        out["crown"] = Nifti(crown)
        roi = ellipsoid(SHAPE4[:3], 6, 10, shift=1)
        out["dilate.1.5"] = lx.niworkflows.image_binary_dilation(roi, 1.5, n_threads=t)
        out["dilate.-2"] = lx.niworkflows.image_binary_dilation(roi, -2, n_threads=t, upstream_defects=REPRODUCE)  # fmt: skip
        maps = [mask, ctx.file("conf_roi1.nii.gz"), ctx.file("conf_roi2.nii.gz"), ctx.file("conf_empty.nii.gz")]  # fmt: skip
        labels = ["global_signal", "csf", "white_matter", "nothing"]
        for nv in ("2.5.4", "2.2.6"):
            s = lx.niworkflows.signal_extraction(
                ctx.file("conf_bold.nii.gz"), maps, labels, out_file=f"signals-{nv}.tsv",
                out_dir=_conf_dir(ctx, "signals"), numpy_version=nv, n_threads=t,
            )  # fmt: skip
            out[f"signals.{nv}"] = _conf_text(s)
        s = lx.niworkflows.signal_extraction(
            ctx.file("conf_bold.nii.gz"), ctx.file("conf_labels.nii.gz"), ["one", "two", "three", "four"],
            out_dir=_conf_dir(ctx, "labels"), n_threads=t,
        )  # fmt: skip
        out["signals.labels"] = _conf_text(s)
    out["notices"] = _conf_notices(caught)
    return out


@case("py.skimage.ball.negative", covers=("lx.skimage.ball",))
def _(ctx: Context) -> dict[str, Any]:
    """scikit-image's ``ball`` of negative radii (numpy's ``mgrid`` with a complex step of
    ``int(abs(step))`` points: -1 one false element, -2 the cross of radius 1, -3 the ball of
    radius 2; the confounds' part, 2026-11-12), strict and not."""
    return {
        "ball-1": lx.skimage.ball(-1),
        "ball-2": lx.skimage.ball(-2),
        "ball-3": lx.skimage.ball(-3),
        "ball-2.5": lx.skimage.ball(-2.5, strict_radius=False),
    }


# --- larmorprepx: fMRIPrep's confounds workflow of a BOLD run ---------------------------------


def _conf_workflow(ctx: Context, mode: str, **kw: Any) -> dict[str, Any]:
    """``bold_confounds`` on the 4-volume series (``bold()``, its first volume the head-motion
    reference, ``HMC_PARAMS``' transforms, ``COREG_PARAMS``' coregistration) with the T1w mask
    and maps of ``conf_tissues``, ``ds_confounds`` into a derivatives folder: every node's file
    (the workflow's folder), the derivatives, the metadata, the description and the
    reportlets' inputs (paths by name)."""
    tpms = [ctx.file("conf_gm.nii.gz"), ctx.file("conf_wm.nii.gz"), ctx.file("conf_csf.nii.gz")]
    pc = lx.pipelines.larmorprepx.confounds
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        r = pc.bold_confounds(
            ctx.file("conf_bold.nii.gz"), ctx.file("conf_bold_mask.nii.gz"),
            ctx.file("conf_boldref.nii.gz"), ctx.file("hmc.txt"), 0, ctx.file("conf_t1w_mask.nii.gz"),
            tpms, ctx.file("coreg.txt"), out_dir=ctx.out("wf"), fmriprep_dir=ctx.out("derivatives"),
            source_file="sub-01/func/sub-01_task-rest_echo-1_bold.nii.gz", n_threads=CONFOUNDS_THREADS,
            upstream_defects=mode, **kw,
        )  # fmt: skip
    out = _conf_files(ctx.out("wf"), ctx.dir)
    out.update(
        {f"derivatives/{k}": v for k, v in _conf_files(ctx.out("derivatives"), ctx.dir).items()}
    )
    out["metadata"] = json.dumps(r.confounds_metadata)
    out["description"] = r.description

    def name(v: Any) -> Any:
        """A path by its name in the case's folder (an input file by its own name)."""
        if isinstance(v, tuple):
            return [name(x) for x in v]
        if not (isinstance(v, str) and os.path.isabs(v)):
            return v
        p = Path(v)
        return p.relative_to(ctx.dir).as_posix() if p.is_relative_to(ctx.dir) else p.name

    report = {k: name(v) for k, v in vars(r.report_inputs).items()}
    out["report_inputs"] = json.dumps(report, sort_keys=True)
    out["result.files"] = "\n".join(
        name(p) for p in (r.confounds_file, *r.acompcor_masks, r.tcompcor_mask, r.crown_mask)
    )
    out["nodes"] = "\n".join(r.nodes)
    out["notices"] = _conf_notices(caught)
    return out


@case(
    "py.larmorprepx.confounds",
    covers=(
        "lx.pipelines.larmorprepx.confounds.bold_confounds",
        "lx.pipelines.larmorprepx.confounds.ds_confounds",
        "lx.pipelines.larmorprepx.confounds.select_cols",
        "lx.pipelines.larmorprepx.confounds.bold_confounds_description",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """fMRIPrep's confounds workflow (``init_bold_confs_wf`` with ``ds_confounds``) with the
    newest libraries and larmorx's corrections (PIPE-41: the tissue signals' metadata kept), the
    BIDS ``RepetitionTime`` given, the echo entity dismissed; ``select_cols`` of the gathered
    table and fMRIPrep's description with FreeSurfer."""
    out = _conf_workflow(ctx, "fix", metadata={"RepetitionTime": 2.0})
    pc = lx.pipelines.larmorprepx.confounds
    out["select_cols"] = "\n".join(pc.select_cols(ctx.out("wf/concat/confounds.tsv")))
    out["description.freesurfer"] = pc.bold_confounds_description(0.9, 2.0, freesurfer=True)
    return out


@case(
    "py.larmorprepx.confounds.reproduce",
    covers=("lx.pipelines.larmorprepx.confounds.bold_confounds",),
)
def _(ctx: Context) -> dict[str, Any]:
    """The workflow as fMRIPrep 25.2.6's image runs it (fMRIPrep 25.2.6, niworkflows 1.15.2, numpy
    2.2.6, SciPy 1.15.2, pandas 2.2.3) with ``upstream_defects="reproduce"``: the repetition
    time from the series' header, every component kept (``--return-all-components``),
    FreeSurfer's aseg path for the aCompCor masks (PIPE-79), other spike thresholds, the echo
    entity kept (``--echo-idx 1``)."""
    return _conf_workflow(
        ctx, REPRODUCE, metadata={}, regressors_all_comps=True, regressors_dvars_th=1.0,
        regressors_fd_th=0.2, freesurfer=True, echo_idx=1, fmriprep_version="25.2.6",
        niworkflows_version="1.15.2", numpy_version="2.2.6", scipy_version="1.15.2",
        pandas_version="2.2.3",
    )  # fmt: skip


# ------------------------------------------------------------------------------------------------
# FreeSurfer's talairach_avi: the clean room (``crates/larmorx-fs-classic``,
# ``specs/freesurfer-talairach.md``)
#
# FreeSurfer's atlas (two files of 67 MB, fetched at the first use) is never used here: a synthetic
# one of 32³ voxels of 8 mm stands for it (``--atlas small``), with its mask, as 4dfp images whose
# headers give their grid. The head is the atlas made larger and moved. The transform, the voxel
# map, the LTA, the messages and the whole log (every number the six stages print) are hashed, the
# case's directory, the dates and the machine's lines replaced.

_TAL_MASK = "711-2B_as_mni_average_305_mask"
#: The conformed axes (left, inferior, anterior), 8 mm.
_TAL_AFFINE = np.array([[-8.0, 0, 0, 132], [0, 0, 8, -131], [0, -8, 0, 130.5], [0, 0, 0, 1]])


def _tal_brightness(scale: float, shift: tuple[int, int, int]) -> np.ndarray:
    """The synthetic atlas (``scale`` 1, no ``shift``), or that image made ``scale`` times larger
    and moved by ``shift`` mm, on 32³ voxels of 8 mm of the registration's frame."""
    i, j, k = np.indices((32, 32, 32), dtype=np.float64)
    frame = (8.0 * (16 - i), 8.0 * (16 - j), 8.0 * (k - 15))
    x, y, z = ((v - s) / scale for v, s in zip(frame, shift, strict=True))

    def bump(cx: float, cy: float, cz: float, r: float) -> np.ndarray:
        dx, dy, dz = x - cx, y - cy, z - cz
        d = (dx * dx + dy * dy + dz * dz) / (r * r)
        return np.where(d < 1, (1 - d) * (1 - d), 0.0)

    v = 3000 * bump(0, 0, 0, 100) + 900 * bump(30, 20, 25, 45) + 700 * bump(-35, -20, 10, 40)
    return v - 600 * bump(10, 5, -30, 30)


def _tal_atlas(folder: Path) -> None:
    """The synthetic atlas ``small`` and its mask (a ball of 75 mm) as 4dfp images."""
    folder.mkdir(parents=True)
    i, j, k = (8 * (v - c) for v, c in zip(np.indices((32, 32, 32)), (16, 16, 15), strict=True))
    ball = np.where(i * i + j * j + k * k < 75 * 75, 15, 0)
    for name, data in (("small", _tal_brightness(1.0, (0, 0, 0))), (_TAL_MASK, ball)):
        (folder / f"{name}.4dfp.img").write_bytes(data.astype("<f4").tobytes(order="F"))
        header = "INTERFILE\t:=\nnumber format\t:= float\nimagedata byte order\t:= littleendian\n"
        for a in (1, 2, 3):
            header += f"matrix size [{a}]\t:= 32\nscaling factor (mm/pixel) [{a}]\t:= 8.000000\n"
        (folder / f"{name}.4dfp.ifh").write_bytes(header.encode())


def _tal_head() -> np.ndarray:
    return (_tal_brightness(1.1, (4, -6, 8)) / 20).clip(0, 255).astype(np.uint8)


def _tal_mgh(path: Path, data: np.ndarray) -> None:
    """``data`` (bytes) as an MGH file with :data:`_TAL_AFFINE`'s geometry (centre 4, -3, 2.5)."""
    head = struct.pack(">7ih", 1, *data.shape, 1, 0, 0, 1)
    head += struct.pack(">15f", 8, 8, 8, -1, 0, 0, 0, 0, -1, 0, 1, 0, 4, -3, 2.5)
    path.write_bytes(head.ljust(284, b"\0") + data.tobytes(order="F"))


def _tal_text(text: str, *folders: str | os.PathLike[str]) -> str:
    """``text`` without what the run's place and time write into it: the folders as ``<dir>``
    (with ``/`` for the separators after them), the dates, the version of a log's fifth line."""
    for f in folders:
        text = text.replace(os.fspath(f), "<dir>")
    text = "\n".join(s.replace("\\", "/") if "<dir>" in s else s for s in text.split("\n"))
    return re.sub(r"\w{3} \w{3} [ \d]\d \d\d:\d\d:\d\d .* \d{4}$", "<date>", text, flags=re.M)


def _tal_log(text: str, *folders: str | os.PathLike[str]) -> str:
    """A log without its first lines that name the folder, the program and the machine."""
    lines = text.split("\n")
    return _tal_text("\n".join([*lines[2:4], *lines[5:]]), *folders)


@case("cli.freesurfer.talairach_avi", covers=("cli:freesurfer talairach_avi",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx --n-threads 2 --upstream-defects reproduce freesurfer talairach_avi ...`` as
    recon-all calls it, FreeSurfer's home a folder with the synthetic atlas: FS-1736 reproduced
    (the atlas's 8 mm voxels taken as MNI305's), every file it writes; then the version, the
    messages of a wrong command line and of an image of zeros, and ``--implementation replica``."""
    _tal_atlas(ctx.dir / "home" / "average")
    _tal_mgh(ctx.dir / "head.mgh", _tal_head())
    _tal_mgh(ctx.dir / "zeros.mgh", np.zeros((32, 32, 32), np.uint8))
    call = ["--xfm", "transforms/t.xfm", "--atlas", "small"]
    saved_dir, saved_env = os.getcwd(), dict(os.environ)
    os.environ.pop("OMP_NUM_THREADS", None)
    os.environ["FREESURFER_HOME"] = os.fspath(ctx.dir / "home")
    os.chdir(ctx.dir)
    out: dict[str, Any] = {}
    try:
        folders = (os.getcwd(), ctx.dir)
        for name, globals_, argv in (
            ("run", ["--n-threads", "2", "--upstream-defects", "reproduce"], ["--i", "head.mgh", *call]),
            ("version", [], ["--version"]),
            ("no-xfm", [], ["--i", "head.mgh"]),
            ("unknown", [], ["--i", "head.mgh", "--frobnicate"]),
            ("absent", [], ["--i", "absent.mgz", *call]),
            ("zeros", [], ["--i", "zeros.mgh", "--log", "zeros.log", *call]),
            ("replica", ["--implementation", "replica"], ["--version"]),
        ):  # fmt: skip
            status = _core.cli_main(["larmorx", *globals_, "freesurfer", "talairach_avi", *argv], [], None)  # fmt: skip
            code, *streams = status
            texts = (_tal_text(t, *folders) for t in streams)
            out.update(_status_outputs(name, (code, *texts)))
    finally:
        os.chdir(saved_dir)
        os.environ.clear()
        os.environ.update(saved_env)
    t = ctx.dir / "transforms"
    out["files"] = files_under(os.fspath(t))
    out["xfm"] = File(os.fspath(t / "t.xfm"))
    out["lta"] = _tal_text((t / "t.xfm.lta").read_text(encoding="utf-8"), *folders)
    out["voxel_map"] = _tal_text(
        (t / "talsrcimg_to_small_t4_vox2vox.txt").read_text(encoding="utf-8"), *folders
    )
    out["log"] = _tal_log((t / "talairach_avi.log").read_text(encoding="utf-8"), *folders)
    out["zeros.log"] = _tal_log((ctx.dir / "zeros.log").read_text(encoding="utf-8"), *folders)
    return out


@case("py.freesurfer.talairach_avi", covers=("lx.freesurfer.talairach_avi",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.talairach_avi`` of the head in memory, stored in RAS order as 16-bit
    integers (FS-1730 corrected: taken in the conformed order), with the atlas's own grid (FS-1736
    corrected), on three threads: every field of the result and the warnings."""
    _tal_atlas(ctx.dir / "atlas")
    ras = _tal_head()[::-1, ::-1, :].transpose(0, 2, 1).astype(np.int16)
    affine = np.array([[8.0, 0, 0, -116], [0, 8, 0, -131], [0, 0, 8, -117.5], [0, 0, 0, 1]])
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        r = lx.freesurfer.talairach_avi((ras, affine), atlas="small", atlas_dir=ctx.dir / "atlas",
                                        n_threads=3)  # fmt: skip
    notices = [w.message for w in caught if isinstance(w.message, lx.UpstreamDefectWarning)]
    folder = re.search(r"--i (.*)[/\\]input\.mgh --xfm", r.log)  # (the call's temporary folder)
    folders = (ctx.dir / "atlas", folder.group(1) if folder else ctx.dir)
    return {
        "xfm": r.xfm,
        "voxel_map": r.voxel_map,
        "quality": json.dumps([r.eta, *r.curvatures, r.etiv]),
        "log": _tal_log(r.log, *folders),
        "implementation": f"{r.implementation.kind} {r.implementation.package}",
        "warnings": "\n".join(f"{m.entry} {m.mode}" for m in notices),
    }


# FreeSurfer's mri_ca_register: the clean room (``crates/larmorx-fs-atlas``,
# ``specs/freesurfer-mri-ca-register.md``)
#
# A synthetic atlas of 4³ nodes and 8³ prior points (written in the .gca layout of the spec's §3.3)
# and a head of 16³ voxels of 1 mm, both of plain arithmetic: the crate's own golden test's.


def _car_atlas(path: Path) -> None:
    """The atlas: four structures, their means and variances a little different at each node, their
    priors by the prior point's second coordinate, background outside a cube."""
    out = struct.pack(">3f8i", 5, 2, 4, 8, 8, 8, 4, 4, 4, 1, 1)
    for x, y, z in np.ndindex(4, 4, 4):
        out += struct.pack(">2i", 4, 40)
        for label, mean in ((0, 2), (2, 105), (3, 62), (17, 76)):
            out += struct.pack(">i2f", label, mean + (x + 2 * y + 3 * z) % 5, 20 + x + y + z)
    rows = {2: ((17, 0.7), (2, 0.2), (3, 0.1)), 3: ((2, 0.8), (17, 0.1), (3, 0.1))}
    rows[4] = rows[3]
    for p in np.ndindex(8, 8, 8):
        inside = all(1 <= v < 7 for v in p)
        priors = rows.get(p[1], ((3, 0.6), (2, 0.3), (0, 0.1))) if inside else ((0, 0.9), (3, 0.1))
        out += struct.pack(">2i", len(priors), 30)
        for label, prior in priors:
            out += struct.pack(">if", label, prior)
    out += struct.pack(">5i", 0xAB2C, 2, 1, 0, 3)
    out += struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    out += struct.pack(">3i3f", 16, 16, 16, 1, 1, 1)
    path.write_bytes(out)


def _car_head() -> tuple[np.ndarray, np.ndarray]:
    """The head and its mask: a cube of three layers."""
    x, y, z = np.indices((16, 16, 16))
    inside = np.ones((16, 16, 16), bool)
    for v in (x, y, z):
        inside &= (v >= 2) & (v < 14)
    low = 70 + (x * 7 + z * 3) % 9
    middle = 100 + (x * 5 + y + z * 11) % 13
    high = 55 + (x * 3 + y * 13 + z * 7) % 11
    v = np.where((y >= 4) & (y < 7), low, np.where((y >= 7) & (y < 10), middle, high))
    return np.where(inside, v, 0).astype(np.uint8), np.where(inside, 80, 0).astype(np.uint8)


def _car_ventricles(folder: Path) -> None:
    """An atlas with ventricles in the middle and caudates beside them, and a head whose ventricles are two voxels
    larger on every side."""
    folder.mkdir()
    out = struct.pack(">3f8i", 5, 2, 4, 8, 8, 8, 4, 4, 4, 1, 1)
    for x, y, z in np.ndindex(4, 4, 4):
        out += struct.pack(">2i", 6, 40)
        for label, mean in ((0, 2), (2, 105), (4, 30), (11, 70), (43, 30), (50, 70)):
            out += struct.pack(">i2f", label, mean + (x + 2 * y + 3 * z) % 5, 20 + x + y + z)
    for x, y, z in np.ndindex(8, 8, 8):
        left = x >= 4
        if x in (3, 4) and 2 <= y < 6 and z in (3, 4):
            priors = ((4 if left else 43, 0.8), (2, 0.2))
        elif all(2 <= v < 6 for v in (x, y, z)):
            priors = ((2, 0.1), (11 if left else 50, 0.9))
        else:
            inside = all(1 <= v < 7 for v in (x, y, z))
            priors = ((0, 0.1), (2, 0.9)) if inside else ((0, 0.9), (2, 0.1))
        out += struct.pack(">2i", 2, 30)
        for label, prior in priors:
            out += struct.pack(">if", label, prior)
    out += struct.pack(">5i", 0xAB2C, 2, 1, 0, 3)
    out += struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    out += struct.pack(">3i3f", 16, 16, 16, 1, 1, 1)
    (folder / "atlas.gca").write_bytes(out)
    x, y, z = np.indices((16, 16, 16))
    held = (x >= 4) & (x < 12) & (y >= 2) & (y < 14) & (z >= 4) & (z < 12)
    beside = (x >= 3) & (x < 13) & (y >= 3) & (y < 13)
    v = np.where(beside, 68 + (x + z * 5) % 6, 100 + (x * 5 + y + z * 11) % 13)
    v = np.where(held, 28 + (x * 7 + y * 5 + z * 3) % 5, v)
    _car_mgh(folder / "norm.mgh", np.where(_car_head()[1] > 0, v, 0).astype(np.uint8))


#: The head's geometry: the conformed axes, 1 mm, its centre at (0.5, -0.25, 0).
_CAR_AFFINE = np.array([[-1.0, 0, 0, 8.5], [0, 0, 1, -8.25], [0, -1, 0, 8], [0, 0, 0, 1]])


def _car_mgh(path: Path, data: np.ndarray) -> None:
    head = struct.pack(">7ih", 1, *data.shape, 1, 0, 0, 1)
    head += struct.pack(">15f", 1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0.5, -0.25, 0)
    path.write_bytes(head.ljust(284, b"\0") + data.tobytes(order="F"))


def _car_text(text: str, *folders: str | os.PathLike[str]) -> str:
    """The program's output without its times, its memory and the machine's lines."""
    skip = re.compile(r"tsec| min|took|^#VMPC#|^FSRUNTIME@|^Calls to")
    return _tal_text("\n".join(s for s in text.split("\n") if not skip.search(s)), *folders)


@case("cli.freesurfer.mri_ca_register", covers=("cli:freesurfer mri_ca_register",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx --n-threads 2 freesurfer mri_ca_register`` as recon-all calls it (two levels, no
    linear transform), by default and with ``--upstream-defects reproduce``: the morph, the label
    intensities, the messages; the options recon-all does not use with ``reproduce``; the morph's inverse; the messages of wrong command
    lines and of a missing head; ``--implementation replica``."""
    _car_atlas(ctx.dir / "atlas.gca")
    for name, data in zip(("norm.mgh", "brainmask.mgh"), _car_head(), strict=True):
        _car_mgh(ctx.dir / name, data)
    recon = ["-nobigventricles", "-align-after", "-levels", "2", "-mask", "brainmask.mgh"]
    others = [
        "-levels",
        "1",
        "-N",
        "3",
        "-A",
        "4",
        "-RH",
        "-B",
        "0.7",
        "-NONEG",
        "0",
        "-VF",
        "vf.txt",
    ]
    saved_dir, saved_env = os.getcwd(), dict(os.environ)
    os.environ.pop("OMP_NUM_THREADS", None)
    os.chdir(ctx.dir)
    out: dict[str, Any] = {}
    try:
        folders = (os.getcwd(), ctx.dir)
        for name, globals_, argv in (
            ("recon-all", ["--n-threads", "2"], [*recon, "norm.mgh", "atlas.gca", "out.m3d"]),
            # (FreeSurfer's own arithmetic; the default goes a quicker way)
            ("exact", ["--n-threads", "2", "--upstream-defects", "reproduce"],
             [*recon, "norm.mgh", "atlas.gca", "exact.m3d"]),
            ("others", ["--n-threads", "3", "--upstream-defects", "reproduce"],
             [*others, "norm.mgh", "atlas.gca", "others.m3d"]),
            ("inverse", ["--n-threads", "2"], ["-invert-and-save", "out.m3d", "inverse.m3d"]),
            ("absent", ["--n-threads", "2"], ["absent.mgh", "atlas.gca", "x.m3z"]),
            ("unknown", [], ["-qqq", "norm.mgh", "atlas.gca", "x.m3z"]),
            ("needs-more", [], ["-levels"]),
            ("no-argument", [], []),
            ("replica", ["--implementation", "replica"], ["-version"]),
        ):  # fmt: skip
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", "mri_ca_register", *argv], [], None)  # fmt: skip
            texts = (_car_text(t, *folders) for t in streams)
            out.update(_status_outputs(name, (code, *texts)))
    finally:
        os.chdir(saved_dir)
        os.environ.clear()
        os.environ.update(saved_env)
    for name in ("out.m3d", "exact.m3d", "others.m3d", "inverse.m3d", "out.label_intensities.txt", "vf.txt"):  # fmt: skip
        out[name] = hashlib.sha256((ctx.dir / name).read_bytes()).hexdigest()
    return out


@case("cli.freesurfer.mri_ca_register.options", covers=("cli:freesurfer mri_ca_register",))
def _(ctx: Context) -> dict[str, Any]:
    """The options recon-all does not use: the other terms with the labels taken anew; an earlier morph, its compressed
    nodes freed, written as a volume; the atlas matched before the registration, twice, each structure by its own
    transform; once, the nodes drawn to those; the ventricles registered first; by tissues, with a structure put in and the white matter registered first; two images; an atlas of T1 and
    PD brought to a FLASH image behind a T2 mask; what is refused."""
    _car_atlas(ctx.dir / "atlas.gca")
    _car_mgh(ctx.dir / "norm.mgh", _car_head()[0])
    _car_ventricles(ctx.dir / "large")
    small = ctx.dir / "two"
    small.mkdir()
    _emr_files(small)
    (small / "two.gca").write_bytes(_emr_atlas(0))
    (small / "tissue.gca").write_bytes(_emr_atlas(2))
    (small / "flash.mgh").write_bytes(
        (small / "head.mgh").read_bytes() + struct.pack(">4f", 18, 0.5, 4, 0)
    )
    one, few = ["norm.mgh", "atlas.gca"], ["-levels", "1", "-N", "2"]
    terms = [
        "-MAP",
        "0.5",
        "-DIST",
        "1",
        "-area",
        "1",
        "-LIKELIHOOD",
        "0.3",
        "-RELABEL",
        "1",
        "-VF",
        "field.txt",
    ]
    earlier = ["-L", "terms.m3d", "identity.nofile", "-FIXED", "-A", "4", "-uncompress"]
    aligned = ["-align", "-no-re-init", "-secondpassrenorm", "-GSMOOTH", "2", "-write_gca", "matched.gca"]  # fmt: skip
    tissues = ["-cross-sequence-new", "-INSERT", "17", "80", "8", "8", "8", "1", "-WM"]
    saved_dir, saved_env = os.getcwd(), dict(os.environ)
    os.environ.pop("OMP_NUM_THREADS", None)
    os.chdir(ctx.dir)
    out: dict[str, Any] = {}
    try:
        folders = (os.getcwd(), ctx.dir)
        for name, globals_, argv in (
            ("terms", ["--n-threads", "3"], [*few, *terms, *one, "terms.m3d"]),
            ("earlier", ["--n-threads", "2"], [*few, *earlier, *one, "earlier.mgh"]),
            ("aligned", ["--n-threads", "2"], [*few, *aligned, *one, "aligned.m3d"]),
            ("tissues", ["--n-threads", "3"], [*few, *tissues, *one, "tissues.m3d"]),
            ("two", ["--n-threads", "2"], [*few, "-align-after", "two/head.mgh", "two/mask.mgh", "two/two.gca", "two.m3d"]),
            ("flash", ["--n-threads", "2"], [*few, "-FLASH", "-T2MASK", "two/head.mgh", "110", "two/flash.mgh", "two/tissue.gca", "flash.m3d"]),
            ("start", ["--n-threads", "2"], [*few, "-align", *one, "start.m3d"]),
            ("ventricles", ["--n-threads", "2"], [*few, "-bigventricles", "large/norm.mgh", "large/atlas.gca", "ventricles.m3d"]),
            ("ending", ["--n-threads", "1"], [*one, "x.txt"]),
        ):  # fmt: skip
            code, *streams = _core.cli_main(["larmorx", "--implementation", "clean-room", *globals_, "freesurfer", "mri_ca_register", *argv], [], None)  # fmt: skip
            texts = (_car_text(t, *folders) for t in streams)
            out.update(_status_outputs(name, (code, *texts)))
    finally:
        os.chdir(saved_dir)
        os.environ.clear()
        os.environ.update(saved_env)
    for path in sorted(p for p in ctx.dir.iterdir() if p.is_file()):
        if path.name not in ("atlas.gca", "norm.mgh"):
            data = path.read_bytes()
            data = gzip.decompress(data) if data[:2] == b"\x1f\x8b" else data
            # (the transforms' file says who wrote it and when)
            data = re.sub(rb"(?m)^# created by .*$", b"", data)
            out[path.name] = hashlib.sha256(data).hexdigest()
    return out


@case("py.freesurfer.mri_ca_register", covers=("lx.freesurfer.mri_ca_register",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_ca_register`` of the head and its mask in memory, recon-all's settings on
    two levels, on three threads: every field of the result."""
    _car_atlas(ctx.dir / "atlas.gca")
    head, mask = _car_head()
    r = lx.freesurfer.mri_ca_register(
        (head.astype(np.int16), _CAR_AFFINE),
        ctx.dir / "atlas.gca",
        mask=(mask, _CAR_AFFINE),
        align_after=True,
        levels=2,
        n_threads=3,
    )
    return {
        "positions": r.positions,
        "original": r.original,
        "labels": r.labels,
        "spacing": r.spacing,
        "label_intensities": json.dumps(
            {k: [v.name, v.scale, v.offset, v.peak] for k, v in r.label_intensities.items()}
        ),
        "log": len(r.log.splitlines()) > 100,
        "implementation": f"{r.implementation.kind} {r.implementation.package}",
    }


# FreeSurfer's mri_em_register: the clean room (``crates/larmorx-fs-atlas``, ``src/em``,
# ``specs/freesurfer-mri-em-register.md``)
#
# A synthetic atlas of 8³ nodes and 16³ prior points and a head of 32³ voxels of 1 mm, of plain
# arithmetic: shells of whole-number radii.


def _emr_label(p: np.ndarray) -> np.ndarray:
    """The structure at points given in whole atlas voxels (the last axis x, y, z)."""
    q = p - 16
    r = (q**2).sum(-1)
    left = q[..., 0] > 0
    out = np.where(r < 200, 24, 0)
    out = np.where(r < 150, np.where(left, 3, 42), out)
    out = np.where(r < 80, np.where(left, 2, 41), out)
    return np.where((q[..., 0] ** 2 + 4 * q[..., 1] ** 2 + q[..., 2] ** 2) < 20, 4, out)


_EMR_MEANS = {0: 6, 2: 107, 41: 106, 3: 64, 42: 65, 4: 24, 24: 38}


def _emr_files(folder: Path) -> tuple[np.ndarray, np.ndarray]:
    """``atlas.gca``, ``head.mgh`` and ``mask.mgh`` in the folder; the head and the mask."""
    out = struct.pack(">3f8i", 5, 2, 4, 16, 16, 16, 8, 8, 8, 1, 1)
    for x, y, z in np.ndindex(8, 8, 8):
        out += struct.pack(">2i", len(_EMR_MEANS), 60 + (x * 5 + y * 3 + z) % 17)
        for label, mean in _EMR_MEANS.items():
            out += struct.pack(">i2f", label, mean + (x + 2 * y + 3 * z) % 5, 40 + (x + y * z) % 7)
    grid = np.stack(np.indices((16, 16, 16)), axis=-1) * 2
    for i, label in enumerate(_emr_label(grid).ravel()):
        out += struct.pack(">2iif", 1, 20 + i % 11, label, 1.0)
    out += struct.pack(">5i", 0xAB2C, 2, 1, 0, 3)
    out += struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    (folder / "atlas.gca").write_bytes(out + struct.pack(">3i3f", 32, 32, 32, 1, 1, 1))
    x, y, z = np.indices((32, 32, 32))
    label = _emr_label(np.stack([x + 2, y - 1, z + 1], axis=-1))
    v = (x * 7 + y * 3 + z * 5) % 7 - 3
    for k, mean in _EMR_MEANS.items():
        v = v + np.where(label == k, mean, 0)
    bright = np.isin(label, (2, 41)) & ((x * 5 + y * 11 + z * 3) % 13 == 0)
    v = v + np.where(bright, 20 + (x * 3 + y * 7 + z * 13) % 100, 0)
    head = np.where(label == 0, (x + y + z) % 3, np.clip(v, 0, 255)).astype(np.uint8)
    mask = np.where(label != 0, 80, 0).astype(np.uint8)
    _car_mgh(folder / "head.mgh", head)
    _car_mgh(folder / "mask.mgh", mask)
    return head, mask


@case("cli.freesurfer.mri_em_register", covers=("cli:freesurfer mri_em_register",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx --n-threads 2 freesurfer mri_em_register`` in recon-all's two forms with a small search
    (the transform, the log, the messages); rigid, one variance for all and a starting transform; a
    missing head and a wrong command line; ``--implementation replica``."""
    _emr_files(ctx.dir)
    small = ["-steps", "2", "-nscales", "2", "-spacing", "4"]
    tail = ["head.mgh", "atlas.gca"]
    saved_dir, saved_env = os.getcwd(), dict(os.environ)
    os.environ.pop("OMP_NUM_THREADS", None)
    os.chdir(ctx.dir)
    folders = {str(ctx.dir), os.getcwd()}
    out: dict[str, Any] = {}
    try:
        for name, globals_, argv in (
            ("skull", ["--n-threads", "2"], ["-skull", *small, *tail, "skull.lta"]),
            ("brain", ["--n-threads", "3"], ["-uns", "3", "-mask", "mask.mgh", *small, *tail, "brain.lta"]),
            ("others", ["--n-threads", "2"], [*small, "-rigid", "-novar", "-t", "skull.lta", "-scales", "2", *tail, "others.lta"]),
            ("absent", ["--n-threads", "2"], ["absent.mgh", "atlas.gca", "x.lta"]),
            ("unknown", [], ["-qqq"]),
            ("no-argument", [], []),
            ("replica", ["--implementation", "replica"], ["-version"]),
        ):  # fmt: skip
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", "mri_em_register", *argv], [], None)  # fmt: skip
            texts = (_car_text(t, *folders) for t in streams)
            out.update(_status_outputs(name, (code, *texts)))
    finally:
        os.chdir(saved_dir)
        os.environ.clear()
        os.environ.update(saved_env)
    for name in ("skull", "brain", "others"):
        text = (ctx.dir / f"{name}.lta").read_text()
        kept = "\n".join(s for s in text.split("\n") if not s.startswith("# created by"))
        out[f"{name}.lta"] = hashlib.sha256(kept.encode()).hexdigest()
        out[f"{name}.log"] = hashlib.sha256((ctx.dir / f"{name}.log").read_bytes()).hexdigest()
    return out


def _emr_atlas(kind: int) -> bytes:
    """The atlas of ``_emr_files`` with two numbers a class: two images' (``kind`` 0), or T1 and PD (2)."""
    out = struct.pack(">3f8i", 5, 2, 4, 16, 16, 16, 8, 8, 8, 2, 1)
    for x, y, z in np.ndindex(8, 8, 8):
        out += struct.pack(">2i", len(_EMR_MEANS), 60 + (x * 5 + y * 3 + z) % 17)
        for label, mean in _EMR_MEANS.items():
            by = (x + 2 * y + 3 * z) % 5
            if kind == 2:
                values = (2600 - 17 * mean + 9 * by, 900 + mean + 5 * by, 8000, 500, 3600)
            else:
                values = (mean + by, 130 - mean + by, 40 + (x + y * z) % 7, 3, 35)
            out += struct.pack(">i5f", label, *values)
    grid = np.stack(np.indices((16, 16, 16)), axis=-1) * 2
    for i, label in enumerate(_emr_label(grid).ravel()):
        out += struct.pack(">2iif", 1, 20 + i % 11, label, 1.0)
    out += struct.pack(">5i", 0xAB2C, 2, 1, kind, 3)
    out += struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    return out + struct.pack(">3i3f", 32, 32, 32, 1, 1, 1)


@case("cli.freesurfer.mri_em_register.options", covers=("cli:freesurfer mri_em_register",))
def _(ctx: Context) -> dict[str, Any]:
    """The options recon-all does not use: another criterion with the input moved and every extra file; the
    atlas changed by hand, a MINC transform; two inputs; an atlas of T1 and PD brought to a FLASH image; the
    ex vivo criterion with a T2 mask; the snapshots and their TIFF views."""
    _emr_files(ctx.dir)
    (ctx.dir / "two.gca").write_bytes(_emr_atlas(0))
    (ctx.dir / "tissue.gca").write_bytes(_emr_atlas(2))
    (ctx.dir / "flash.mgh").write_bytes(
        (ctx.dir / "head.mgh").read_bytes() + struct.pack(">4f", 18, 0.5, 4, 0)
    )
    x, y, z = np.indices((32, 32, 32))
    label = _emr_label(np.stack([x + 2, y - 1, z + 1], axis=-1))
    _car_mgh(ctx.dir / "seg.mgh", label.astype(np.uint8))
    t2 = np.where(label == 0, 5 + 180 * ((x * 5 + y * 3 + z) % 17 == 0), 130)
    _car_mgh(ctx.dir / "t2.mgh", t2.astype(np.uint8))
    (ctx.dir / "r.txt").write_text("# label, intensity\n2 112\n3 60\n24 40\n")
    small = ["-steps", "2", "-nscales", "2", "-spacing", "4"]
    moved = ["-d", "1", "0.5", "-1", "-r", "3", "0", "-2"]
    files = ["-fsamples", "f.mgh", "-samples", "s.mgh", "-nsamples", "ns.mgh", "-norm", "n.mgh", "-write_mean", "m.mgh"]  # fmt: skip
    changed = ["-baby", "-renorm", "r.txt", "-example", "head.mgh", "seg.mgh", "-lh", "-insert", "77", "140", "16", "16", "16", "1"]  # fmt: skip
    saved_dir, saved_env = os.getcwd(), dict(os.environ)
    os.environ.pop("OMP_NUM_THREADS", None)
    os.environ["IMAGE_SIZE"] = "48"
    os.chdir(ctx.dir)
    folders = {str(ctx.dir), os.getcwd()}
    given = {f.name for f in ctx.dir.iterdir()}
    out: dict[str, Any] = {}
    try:
        for name, argv in (
            ("files", ["-robust", "-vent_spacing", "3", *moved, *files, *small, "head.mgh", "atlas.gca", "files.lta"]),
            ("atlas", [*changed, "-debug_voxel", "3", "4", "3", *small, "head.mgh", "atlas.gca", "atlas.xfm"]),
            ("two", ["-rigid", "-clamp", "9", *small, "head.mgh", "mask.mgh", "two.gca", "two.lta"]),
            ("variance", ["-var", *small, "head.mgh", "atlas.gca", "variance.lta"]),
            ("tissue", [*small, "flash.mgh", "tissue.gca", "tissue.lta"]),
            ("exvivo", ["-exvivo", "-amask", "seg.mgh", "t2.mgh", "100", *small, "head.mgh", "atlas.gca", "exvivo.lta"]),
            ("snapshots", ["-w", "1", "-steps", "2", "-nscales", "1", "-spacing", "4", "head.mgh", "atlas.gca", "shots.lta"]),
        ):  # fmt: skip
            code, *streams = _core.cli_main(["larmorx", "--n-threads", "2", "freesurfer", "mri_em_register", *argv], [], None)  # fmt: skip
            texts = (_car_text(t, *folders) for t in streams)
            out.update(_status_outputs(name, (code, *texts)))
    finally:
        os.chdir(saved_dir)
        os.environ.clear()
        os.environ.update(saved_env)
    snapshots = hashlib.sha256()
    for f in sorted(ctx.dir.iterdir()):
        if f.name in given:
            continue
        data = f.read_bytes()
        if f.suffix == ".mgz":
            data = gzip.decompress(data)
        elif f.suffix in (".lta", ".xfm"):
            data = b"\n".join(s for s in data.split(b"\n") if b"reated by" not in s)
        if "shots" in f.name:  # (some fifty files: one sum)
            snapshots.update(f.name.encode() + b"\0" + data)
        else:
            out[f.name] = hashlib.sha256(data).hexdigest()
    out["snapshots"] = snapshots.hexdigest()
    return out


@case("py.freesurfer.mri_em_register", covers=("lx.freesurfer.mri_em_register",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_em_register`` of a head of real numbers and its mask in memory, on three
    threads: every field of the result."""
    head, mask = _emr_files(ctx.dir)
    r = lx.freesurfer.mri_em_register(
        (head.astype(np.float32), _CAR_AFFINE),
        ctx.dir / "atlas.gca",
        mask=(mask, _CAR_AFFINE),
        unknown_spacing=3,
        angle_steps=2,
        scale_steps=2,
        spacing=4,
        n_threads=3,
    )
    return {
        "matrix": r.matrix,
        "numbers": json.dumps([r.log_probability, r.intensity_scale, r.samples]),
        "log": len(r.log.splitlines()) > 50,
        "implementation": f"{r.implementation.kind} {r.implementation.package}",
    }


# FreeSurfer's mri_ca_label: the clean room (``crates/larmorx-fs-atlas``, ``src/ca``,
# ``specs/mri_ca_label.md``)
#
# An atlas of 8³ nodes and 16³ prior points with the labels beside each class, counted over four heads
# of 32³ voxels, and a head and a morph of whole numbers.

_CAL_MEANS = {0: 6, 2: 107, 41: 106, 3: 64, 42: 65, 4: 24, 43: 25, 17: 72, 53: 73, 77: 78}


def _cal_label(p: np.ndarray) -> np.ndarray:
    """The structure at points given in whole tenths of an atlas voxel (the last axis x, y, z)."""
    q = p - 160
    r = (q**2).sum(-1)
    left, side = q[..., 0] > 0, np.abs(q[..., 0])
    y, z = q[..., 1], q[..., 2]
    out = np.where(r < 19000, np.where(left, 3, 42), 0)
    out = np.where(r < 10500, np.where(left, 2, 41), out)
    out = np.where((side - 24) ** 2 + (y + 30) ** 2 + z**2 // 4 < 500, np.where(left, 4, 43), out)
    return np.where((side - 60) ** 2 + (y - 45) ** 2 + z**2 // 5 < 520, np.where(left, 17, 53), out)


def _cal_files(folder: Path) -> tuple[np.ndarray, np.ndarray]:
    """``atlas.gca``, ``head.mgh`` and ``head.m3z`` in the folder; the head and a mask."""
    grid = np.stack(np.indices((32, 32, 32)), axis=-1) * 10
    x, y, z = np.indices((32, 32, 32))
    heads = []
    for k, by in enumerate(((0, 0, 0), (7, -4, 5), (-6, 8, -3), (4, 5, -8))):
        label = _cal_label(grid + np.array(by))
        spots = (x * 7 + y * 13 + z * 5 + k * 3) % 41 == 0
        heads.append(np.where(np.isin(label, (2, 41)) & spots, 77, label))
    padded = [np.pad(h, 1, mode="edge") for h in heads]
    steps = ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))

    def shares(labels: np.ndarray) -> bytes:
        seen, n = np.unique(labels, return_counts=True)
        rows = b"".join(
            struct.pack(">if", int(k), c / labels.size) for k, c in zip(seen, n, strict=True)
        )
        return struct.pack(">i", len(seen)) + rows

    out = struct.pack(">3f8i", 5, 2, 4, 16, 16, 16, 8, 8, 8, 1, 0)
    for i, j, k in np.ndindex(8, 8, 8):
        o = np.array([i, j, k]) * 4 + 1
        blocks = [
            np.stack([p[tuple(slice(a + d, a + d + 4) for a, d in zip(o, s, strict=True))] for p in padded])
            for s in ((0, 0, 0), *steps)
        ]  # fmt: skip
        labels = np.unique(blocks[0])
        out += struct.pack(">2i", len(labels), blocks[0].size)
        for label in labels.tolist():
            mean = _CAL_MEANS[label] + (i + 2 * j + 3 * k) % 5 / 2
            out += struct.pack(">i2f", label, mean, 40 + (i + j * k) % 7)
            here = blocks[0] == label
            out += b"".join(shares(b[here]) for b in blocks[1:])
    for i, j, k in np.ndindex(16, 16, 16):
        block = np.stack(
            [h[2 * i : 2 * i + 2, 2 * j : 2 * j + 2, 2 * k : 2 * k + 2] for h in heads]
        )
        listed = shares(block)
        out += listed[:4] + struct.pack(">i", block.size) + listed[4:]
    out += struct.pack(">5i", 0xAB2C, 2, 1, 0, 3)
    out += struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    (folder / "atlas.gca").write_bytes(out + struct.pack(">3i3f", 32, 32, 32, 1, 1, 1))

    away = np.array([11, -7, 4])
    label = _cal_label(grid + away)
    noise = (x * 7 + y * 3 + z * 5) % 13 + (x * 5 + y * 11 + z * 3) % 11 - 11
    head = np.zeros((32, 32, 32), np.int64)
    for k, mean in _CAL_MEANS.items():
        head = np.where(label == k, mean * 19 // 20 + noise, head)
    head = np.where(label == 0, 0, np.clip(head, 1, 255)).astype(np.uint8)
    _car_mgh(folder / "head.mgh", head)
    nodes = np.zeros((16, 16, 16), [("p", ">f4", 6), ("node", ">i4", 3)])
    i, j, k = np.indices((16, 16, 16))
    place = np.stack([i, j, k], axis=-1)
    pulled = np.stack([(i * 3 + j) % 7, (j * 5 + k) % 7, (k * 3 + i) % 7], axis=-1) - 3
    nodes["p"][..., :3] = place * 2
    nodes["p"][..., 3:] = ((place * 20 - away + pulled) / 10).astype(np.float32)
    nodes["node"] = place
    geometry = struct.pack(">4i3f", 1, 32, 32, 32, 1, 1, 1)
    geometry += struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    tags = struct.pack(">i", 10) + 2 * (geometry + b"atlas.gca".ljust(512, b"\0"))
    morph = struct.pack(">f4if", 1, 16, 16, 16, 2, 0) + nodes.tobytes() + tags
    (folder / "head.m3z").write_bytes(gzip.compress(morph, 6, mtime=0))
    return head, np.where(head > 40, 1, 0).astype(np.uint8)


@case("cli.freesurfer.mri_ca_label", covers=("cli:freesurfer mri_ca_label",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx --n-threads 2 freesurfer mri_ca_label`` in recon-all's form with the labels after each
    step; a removal, a smaller window, another set of rules and no morph; labels given; the options
    that change a file; a missing head and a wrong command line; ``--implementation replica``."""
    _cal_files(ctx.dir)
    call = ["-relabel_unlikely", "9", ".3", "-prior", "0.5", "-align"]
    tail = ["head.mgh", "head.m3z", "atlas.gca"]
    saved_dir, saved_env = os.getcwd(), dict(os.environ)
    for name in ("OMP_NUM_THREADS", "SUBJECTS_DIR", "FREESURFER_HOME"):
        os.environ.pop(name, None)
    os.chdir(ctx.dir)
    folders = {str(ctx.dir), os.getcwd()}
    out: dict[str, Any] = {}
    try:
        for name, globals_, argv in (
            ("recon-all", ["--n-threads", "2"], ["-w", "1", "step", *call, *tail, "a.mgh"]),
            ("others", ["--n-threads", "3"], ["-lh", "-nowmsa", "-relabel_unlikely", "5", ".2", "-novar", "-a", "1", *tail, "b.mgh"]),
            ("alone", ["--n-threads", "2"], ["-nogibbs", "-nohippo", "-lscale", "3", "1.03", "head.mgh", "none", "atlas.gca", "c.mgh"]),
            ("given", ["--n-threads", "2"], ["-r", "c.mgh", *tail, "d.mgh"]),
            ("inserted", ["--n-threads", "2"], ["-sa-insert-from-seg", "a.mgh", "17", "53", "c.mgh", "e.mgh"]),
            ("absent", ["--n-threads", "2"], ["absent.mgh", *tail[1:], "x.mgh"]),
            ("unknown", ["--n-threads", "2"], ["-qqq"]),
            ("no-argument", ["--n-threads", "2"], []),
            ("replica", ["--implementation", "replica"], ["-version"]),
        ):  # fmt: skip
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", "mri_ca_label", *argv], [], None)  # fmt: skip
            texts = [_car_text(t, *folders) for t in streams]
            texts[0] = "\n".join(
                s for s in texts[0].split("\n")
                if not s.startswith(("hostname ", "sysname ", "machine ", "mri_ca_label ru_", "mri_ca_label utimesec", "mri_ca_label stimesec", "mri_ca_label took"))
            )  # fmt: skip
            out.update(_status_outputs(name, (code, *texts)))
    finally:
        os.chdir(saved_dir)
        os.environ.clear()
        os.environ.update(saved_env)
    for path in sorted(ctx.dir.glob("*.mg[hz]")):
        if path.name != "head.mgh":
            data = path.read_bytes()
            data = gzip.decompress(data) if path.suffix == ".mgz" else data
            out[path.name] = hashlib.sha256(data[: 284 + 4 * 32**3]).hexdigest()
    text = (ctx.dir / "a.label_intensities.txt").read_bytes()
    out["label_intensities"] = hashlib.sha256(text).hexdigest()
    return out


def _cal_runs(
    ctx: Context,
    runs: Sequence[tuple[str, list[str]]],
    tool: str = "mri_ca_label",
    env: dict[str, str] | None = None,
) -> dict[str, Any]:
    """Runs of the command line in the case's folder: their statuses and texts, and the files they wrote."""
    given = {f.name for f in ctx.dir.iterdir()}
    saved_dir, saved_env = os.getcwd(), dict(os.environ)
    for name in ("OMP_NUM_THREADS", "SUBJECTS_DIR", "FREESURFER_HOME"):
        os.environ.pop(name, None)
    os.environ.update(env or {})
    os.chdir(ctx.dir)
    folders = {str(ctx.dir), os.getcwd()}
    out: dict[str, Any] = {}
    try:
        for name, argv in runs:
            code, *streams = _core.cli_main(["larmorx", "--n-threads", "2", "freesurfer", tool, *argv], [], None)  # fmt: skip
            texts = [_car_text(t, *folders) for t in streams]
            texts[0] = "\n".join(
                s for s in texts[0].split("\n")
                if not s.startswith(("hostname ", "sysname ", "machine ", "mri_ca_label ru_", "mri_ca_label utimesec", "mri_ca_label stimesec", "mri_ca_label took", "normalization took", "classification took"))
            )  # fmt: skip
            out.update(_status_outputs(name, (code, *texts)))
    finally:
        os.chdir(saved_dir)
        os.environ.clear()
        os.environ.update(saved_env)
    for path in sorted(ctx.dir.iterdir()):
        if path.name in given:
            continue
        data = path.read_bytes()
        data = gzip.decompress(data) if path.suffix == ".mgz" else data
        if path.suffix in (".mgh", ".mgz"):  # (the command line and the time follow the voxels)
            *extent, kind = struct.unpack(">5i", data[4:24])
            data = data[: 284 + (1 if kind == 0 else 4) * int(np.prod(extent))]
        out[path.name] = hashlib.sha256(data).hexdigest()
    return out


@case("cli.freesurfer.mri_ca_label.options", covers=("cli:freesurfer mri_ca_label",))
def _(ctx: Context) -> dict[str, Any]:
    """Options recon-all does not use: the images of how likely the labels are, with the ventricles grown;
    another segmentation's white matter kept and the atlas's brightness from a labelled head; a list of
    brightnesses, the input scaled and its histogram matched; the likeliest image; an atlas of T1 and PD."""
    _cal_files(ctx.dir)
    (ctx.dir / "tissue.gca").write_bytes(_emr_atlas(2))
    head = (ctx.dir / "head.mgh").read_bytes()
    (ctx.dir / "flash.mgh").write_bytes(head + struct.pack(">4f", 18, 0.5, 4, 0))
    x, y, z = np.indices((32, 32, 32))
    label = _cal_label(np.stack([x, y, z], axis=-1) * 10 + np.array([11, -7, 4]))
    _car_mgh(ctx.dir / "seg.mgh", label.astype(np.uint8))
    near = np.isin(label, (3, 42)) & ((x * 5 + y * 3 + z) % 7 == 0)
    _car_mgh(
        ctx.dir / "white.mgh", np.where(np.isin(label, (2, 41)) | near, 110, 0).astype(np.uint8)
    )
    other = np.clip((x * 11 + y * 7 + z * 13) % 151 + 20, 0, 255) * (label > 0)
    _car_mgh(ctx.dir / "other.mgh", other.astype(np.uint8))
    (ctx.dir / "r.txt").write_text("# label, intensity\n2 112\n3 60\n43 29.5\n")
    tail = ["head.mgh", "head.m3z", "atlas.gca"]
    call = ["-relabel_unlikely", "5", ".3", "-prior", "0.5", "-align"]
    images = ["-write_probs", "p", "-write_likelihood", "l.mgz", "-wmsa_probs", "w", "-expand"]
    white = ["-fwm", "white.mgh", "-example", "head.mgh", "seg.mgh", "-write_renorm", "white.gca"]
    runs = [
        ("images", [*images, *tail, "a.mgh"]),
        ("white", [*white, *call, *tail, "b.mgh"]),
        ("matched", ["-renormalize", "r.txt", "-h", "-heq", "other.mgh", *tail, "c.mgh"]),
        ("likeliest", ["-mri", "m.mgh", *tail, "d.mgh"]),
        ("tissue", ["flash.mgh", "none", "tissue.gca", "e.mgh"]),
    ]
    return _cal_runs(ctx, runs)


def _cal_two(atlas: bytes) -> bytes:
    """The atlas of :func:`_cal_files` for two images: the second one's means go down as the first one's go up."""
    out, o = [atlas[:36], struct.pack(">i", 2), atlas[40:44]], 44
    for _ in range(8**3):
        out.append(atlas[o : o + 8])
        (count,) = struct.unpack_from(">i", atlas, o)
        o += 8
        for _ in range(count):
            label, mean, var = struct.unpack_from(">i2f", atlas, o)
            o += 12
            of = (mean, 230 - 1.5 * mean, var, -0.25 * var, 1.5 * var)
            out.append(struct.pack(">i5f", label, *of))
            for _ in range(6):
                end = o + 4 + 8 * struct.unpack_from(">i", atlas, o)[0]
                out.append(atlas[o:end])
                o = end
    return b"".join([*out, atlas[o:]])


@case("cli.freesurfer.mri_ca_label.several", covers=("cli:freesurfer mri_ca_label",))
def _(ctx: Context) -> dict[str, Any]:
    """An atlas of two images: its means fitted to both through a morph, the second image scaled; the same with an
    affine; one image too few."""
    head, _ = _cal_files(ctx.dir)
    (ctx.dir / "two.gca").write_bytes(_cal_two((ctx.dir / "atlas.gca").read_bytes()))
    x, y, z = np.indices((32, 32, 32))
    other = np.where(head > 0, np.clip(230 - head.astype(int) * 3 // 2 + (x + 2 * y + z) % 7, 0, 255), 0)  # fmt: skip
    _car_mgh(ctx.dir / "other.mgh", other.astype(np.uint8))
    lta = "type = 0\nnxforms = 1\nmean = 0 0 0\nsigma = 1\n1 4 4\n1 0 0 1\n0 1 0 -1\n0 0 1 0\n0 0 0 1\n"
    (ctx.dir / "head.lta").write_bytes(lta.encode())
    call = ["-relabel_unlikely", "5", ".3", "-prior", "0.5", "-align"]
    runs = [
        ("morph", ["-normpd", "-write_likelihood", "l.mgz", *call, "head.mgh", "other.mgh", "head.m3z", "two.gca", "a.mgh"]),
        ("affine", [*call, "head.mgh", "other.mgh", "head.lta", "two.gca", "b.mgh"]),
        ("one", ["head.mgh", "head.m3z", "two.gca", "c.mgh"]),
    ]  # fmt: skip
    return _cal_runs(ctx, runs)


@case("cli.freesurfer.mri_ca_label.more", covers=("cli:freesurfer mri_ca_label",))
def _(ctx: Context) -> dict[str, Any]:
    """More of its options: the cortex's edges and the ventricles' with the atlas smoothed; the brightness by
    structures moved with an affine, by the head's own histograms and by a list of other subjects'; the
    hypointensities found once more, on an atlas that knows their side; the input weighted by its second
    derivative; the aqueduct in labels of a brain stem; cortex well inside a surface; the temporal lobe's own
    atlas."""
    head, _ = _cal_files(ctx.dir)
    # the affine: the head's voxels to the atlas's, moved by whole voxels
    lta = "type = 0\nnxforms = 1\nmean = 0 0 0\nsigma = 1\n1 4 4\n1 0 0 1\n0 1 0 -1\n0 0 1 0\n0 0 0 1\n"
    (ctx.dir / "head.lta").write_bytes(lta.encode())
    # the atlas with the hypointensities by their side and a caudate (its classes by their place, x first)
    atlas = bytearray((ctx.dir / "atlas.gca").read_bytes())
    o = 44
    for n in range(8**3 + 16**3):
        node = n < 8**3
        side = n // 64 >= 4 if node else (n - 8**3) // 256 >= 8
        rename = {77: 78 if side else 79, 17: 11, 53: 50}
        o += 8
        for _ in range(struct.unpack_from(">i", atlas, o - 8)[0]):
            old = struct.unpack_from(">i", atlas, o)[0]
            struct.pack_into(">i", atlas, o, rename.get(old, old))
            o += 12 if node else 8
            for _ in range(6 if node else 0):
                o += 4 + 8 * struct.unpack_from(">i", atlas, o)[0]
    (ctx.dir / "sides.gca").write_bytes(atlas)
    x, y, z = np.indices((32, 32, 32))
    dark = np.where((head > 95) & ((x // 4 + y // 3 + z // 5) % 5 == 0), 78 + (x + y + z) % 5, head)
    _car_mgh(ctx.dir / "dark.mgh", dark.astype(np.uint8))
    # other subjects' histograms: hills of whole numbers
    bins = np.arange(256)
    rows = ["nsubjects = 3", "ntypes = 2", "nlabels = 3", "2 3 42"]
    for k in range(3):
        rows += [f"subject = s{k} type = {k // 2}", "#label = all"]
        rows.append(" ".join(map(str, (bins * (7 + k)) % 23 + 5)))
        for name, middle in ((2, 104), (3, 60), (42, 63)):
            hill = np.maximum(0, 400 - (bins - middle - 3 * k) ** 2)
            rows += [f"label = {name}", " ".join(map(str, hill))]
    (ctx.dir / "label_scales.dat").write_bytes(("\n".join(rows) + "\n").encode())
    # a brain stem, the fourth ventricle behind it with a canal through it, the third above
    stem = np.where((x - 16) ** 2 + (y - 18) ** 2 // 4 + (z - 14) ** 2 < 26, 16, 0)
    stem = np.where((x - 16) ** 2 + (y - 23) ** 2 + (z - 9) ** 2 < 14, 15, stem)
    stem = np.where((abs(x - 16) + abs(z - 13) < 2) & (y > 14) & (y < 24), 15, stem)
    stem = np.where((x - 16) ** 2 * 3 + (y - 9) ** 2 + (z - 15) ** 2 < 9, 14, stem)
    _car_mgh(ctx.dir / "stem.mgh", stem.astype(np.uint8))
    _car_mgh(ctx.dir / "light.mgh", np.where((x + 2 * y + z) % 3 == 0, 1, 40).astype(np.uint8))
    # a surface around each half of the head
    for side, middle in (("lh", 23), ("rh", 9)):
        at, faces = _fs_octahedron(6, middle)
        # (in the volume's own millimetres: x against the columns, y along the slices, z against the rows)
        place = np.stack([at[:, 0] * 1.3 + 16 - middle, at[:, 1] * 2, at[:, 2] * 2], axis=1)
        body = np.array([len(at), len(faces)], ">i4").tobytes() + place.astype(">f4").tobytes()
        (ctx.dir / f"{side}.in").write_bytes(b"\xff\xff\xfecreated by larmorx\n\n" + body + faces.astype(">i4").tobytes())  # fmt: skip
    call = ["-relabel_unlikely", "5", ".3", "-prior", "0.5", "-align"]
    edges = [
        "-e",
        "1",
        "-bigventricles",
        "-vent-fix",
        "2",
        "100",
        "2",
        "-n",
        "1",
        "-gsmooth",
        "1.5",
    ]
    tail = ["head.mgh", "head.m3z", "atlas.gca"]
    runs = [
        ("edges", [*edges, "-write_likelihood", "l.mgh", *tail, "a.mgh"]),
        ("moved", [*call, "head.mgh", "head.lta", "atlas.gca", "b.mgh"]),
        ("iterated", ["-renormalize_iter", "5", "1", "-save_gca", "i.gca", *tail, "c.mgh"]),
        ("tissues", ["-histo-norm", "-cross-sequence-new", "-save_gca", "t.gca", *tail, "d.mgh"]),
        ("dark", ["-wmsa", "dark.mgh", "head.m3z", "sides.gca", "e.mgh"]),
        ("weighted", ["-f", *tail, "none.mgh"]),
        ("aqueduct", ["-sa-aqueduct", "stem.mgh", "light.mgh", "f.mgh"]),
        ("surfaces", ["-wmsa", "-surf", ".", "in", "dark.mgh", "head.m3z", "sides.gca", "g.mgh"]),
        ("lobe", ["-tl", "atlas.gca", *tail, "h.mgh"]),
    ]  # fmt: skip
    return _cal_runs(ctx, runs)


_CAN_MEANS = {0: 4, 2: 108, 41: 106, 3: 66, 42: 65, 7: 99, 46: 98, 16: 94}


def _can_label(p: np.ndarray) -> np.ndarray:
    """The structure at a voxel (the last axis x, y, z): white matter with a shell of cortex, the cerebellum's below, the
    brain stem between."""
    q = p - 16
    r = (q**2).sum(-1)
    left = q[..., 0] > 0
    out = np.where(r < 250, np.where(left, 3, 42), 0)
    out = np.where(r < 200, np.where(left, 2, 41), out)
    out = np.where((r < 200) & (q[..., 1] > 5), np.where(left, 7, 46), out)
    return np.where((r < 200) & (q[..., 1] > 3) & (np.abs(q[..., 0]) < 4), 16, out)


def _can_files(folder: Path) -> None:
    """``atlas.gca`` (8³ nodes, 16³ prior points), an uneven head, its mask and segmentation, the same with an odd
    extent, a linear transform and a morph."""
    _cal_files(folder)  # (the morph, about a voxel's move)
    grid = np.stack(np.indices((32, 32, 32)), axis=-1)
    label = _can_label(grid)

    def cubes(size: int) -> Iterator[tuple[np.ndarray, np.ndarray]]:
        for i, j, k in np.ndindex(*(32 // size,) * 3):
            o = [slice(size * v, size * (v + 1)) for v in (i, j, k)]
            yield np.unique(label[tuple(o)], return_counts=True)

    out = struct.pack(">3f8i", 5, 2, 4, 16, 16, 16, 8, 8, 8, 1, 1)
    for n, (labels, _) in enumerate(cubes(4)):
        out += struct.pack(">2i", len(labels), 64)
        for one in labels.tolist():
            out += struct.pack(">i2f", one, _CAN_MEANS[one] + n % 5 / 2, 28 + n % 7)
    for labels, counts in cubes(2):
        out += struct.pack(">2i", len(labels), 8)
        for one, c in zip(labels.tolist(), counts.tolist(), strict=True):
            out += struct.pack(">if", one, c / 8)
    out += struct.pack(">5i", 0xAB2C, 2, 1, 0, 3)
    out += struct.pack(">12f3i3f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0, 32, 32, 32, 1, 1, 1)
    (folder / "atlas.gca").write_bytes(out)
    lta = "type = 0\nnxforms = 1\nmean = 0 0 0\nsigma = 1\n1 4 4\n1 0.0078125 0 1\n0 1 0 -1\n0 0 1 0\n0 0 0 1\n"
    (folder / "head.lta").write_bytes(lta.encode())
    here = _can_label(grid + np.array([1, -1, 0]))
    means = np.vectorize(_CAN_MEANS.get)(here)
    x, y, z = np.moveaxis(grid, -1, 0)
    noise = (x * 7 + y * 13 + z * 5) % 4
    vessels = (x * 11 + y * 3 + z * 17) % 97 == 0
    # (brighter towards one side)
    head = np.where(here == 0, 3, np.where(vessels, 170, means * (236 + 2 * x) // 256 + noise))
    head = head.astype(np.uint8)
    brain = np.where(here > 0, 110, 0).astype(np.uint8)
    for name, data in (("head", head), ("brain", brain), ("seg", here.astype(np.uint8))):
        _car_mgh(folder / f"{name}.mgh", data)
        _car_mgh(folder / f"{name}-odd.mgh", data[:31, :, :31])


@case("cli.freesurfer.mri_ca_normalize", covers=("cli:freesurfer mri_ca_normalize",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx --n-threads 2 freesurfer mri_ca_normalize`` (``crates/larmorx-fs-atlas``, ``src/canorm``) in
    recon-all's form with the control points written; through a morph with the samples written; from a
    segmentation, alone and before the atlas; an odd extent; a missing atlas, an option without its value, the
    help and no arguments."""
    _can_files(ctx.dir)
    tail = ["atlas.gca", "head.lta"]
    runs = [
        ("recon-all", ["-c", "c.mgh", "-mask", "brain.mgh", "head.mgh", *tail, "a.mgh"]),
        ("morph", ["-n", "2", "-prior", ".4", "-fsamples", "f.mgh", "head.mgh", "atlas.gca", "head.m3z", "b.mgh"]),
        ("segmentation", ["-seg", "seg.mgh", "head.mgh", "none", "none", "d.mgh"]),
        ("both", ["-aseg", "seg.mgh", ".5", "-novar", "-extra_norm", ".1", "-n", "1", "head.mgh", *tail, "e.mgh"]),
        ("odd", ["-n", "1", "-mask", "brain-odd.mgh", "head-odd.mgh", *tail, "g.mgh"]),
        ("absent", ["head.mgh", "absent.gca", "head.lta", "x.mgh"]),
        ("no-value", ["-mask"]),
        ("help", ["-u"]),
        ("no-argument", []),
    ]  # fmt: skip
    return _cal_runs(ctx, runs, "mri_ca_normalize")


def _cor_icosahedron(times: int) -> tuple[np.ndarray, np.ndarray]:
    """An icosahedron's vertices on the unit sphere, its faces cut in four ``times`` times."""
    g = (1.0 + math.sqrt(5.0)) / 2.0
    at = [(-1, g, 0), (1, g, 0), (-1, -g, 0), (1, -g, 0), (0, -1, g), (0, 1, g),
          (0, -1, -g), (0, 1, -g), (g, 0, -1), (g, 0, 1), (-g, 0, -1), (-g, 0, 1)]  # fmt: skip
    faces = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6),
             (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10),
             (8, 6, 7), (9, 8, 1)]  # fmt: skip

    def unit(p: Sequence[float]) -> tuple[float, ...]:
        far = math.sqrt(p[0] * p[0] + p[1] * p[1] + p[2] * p[2])
        return tuple(v / far for v in p)

    at = [unit(p) for p in at]
    for _ in range(times):
        middle: dict[tuple[int, int], int] = {}
        cut = []
        for f in faces:
            m = []
            for a, b in ((f[0], f[1]), (f[1], f[2]), (f[2], f[0])):
                key = (min(a, b), max(a, b))
                if key not in middle:
                    middle[key] = len(at)
                    at.append(unit([(x + y) / 2.0 for x, y in zip(at[a], at[b], strict=True)]))
                m.append(middle[key])
            cut += [(f[0], m[0], m[2]), (f[1], m[1], m[0]), (f[2], m[2], m[1]), tuple(m)]
        faces = cut
    return np.array(at), np.array(faces, np.int32)


#: The regions of the small surface atlas: their names and colours.
_COR_REGIONS = {"unknown": (25, 5, 25), "corpuscallosum": (120, 70, 50), "red": (200, 20, 20), "green": (20, 200, 20),
                "blue": (20, 20, 200), "teal": (20, 120, 130)}  # fmt: skip


def _cor_files(folder: Path) -> None:
    """A subject's left hemisphere (an octahedron's sphere with bumps), its cortex, the structures around the
    midline, a surface atlas of two inputs, and FreeSurfer's icosahedra."""
    for f in ("home/lib/bem", "s/surf", "s/label", "s/mri"):
        (folder / f).mkdir(parents=True)
    for k in range(3):
        at, faces = _cor_icosahedron(k)
        rows = [f"{i + 1} {p[0]:.6f} {p[1]:.6f} {p[2]:.6f}" for i, p in enumerate(at)]
        rows += [str(len(faces)), *(f"{i + 1} {a + 1} {b + 1} {c + 1}" for i, (a, b, c) in enumerate(faces))]  # fmt: skip
        (folder / f"home/lib/bem/ic{k}.tri").write_bytes(("\n".join([str(len(at)), *rows]) + "\n").encode())  # fmt: skip
    rng = np.random.default_rng(45)
    at, faces = _fs_octahedron(11, 45)
    p = at / np.sqrt((at**2).sum(1))[:, None]
    bumps = (
        40 + 6 * p[:, 0] * p[:, 1] + 5 * p[:, 2] ** 2 * p[:, 0] + rng.integers(0, 100, len(p)) / 80
    )
    counts = np.array([len(p), len(faces)], ">i4").tobytes()
    for name, v in (("smoothwm", p * bumps[:, None]), ("sphere.reg", p * 100)):
        head = b"\xff\xff\xfecreated by larmorx\n\n" + counts
        (folder / f"s/surf/lh.{name}").write_bytes(head + v.astype(">f4").tobytes() + faces.astype(">i4").tobytes())  # fmt: skip
    sulc = p[:, 0] * p[:, 2] + 0.3 * p[:, 1] + rng.integers(0, 30, len(p)) / 100
    (folder / "s/surf/lh.sulc").write_bytes(b"\xff\xff\xff" + counts + b"\0\0\0\1" + sulc.astype(">f4").tobytes())  # fmt: skip
    inside = np.flatnonzero(p[:, 2] > -0.7)
    lines = ["#!ascii label  , from subject s vox2ras=TkReg", str(len(inside)), *(f"{v} 0 0 0 0" for v in inside)]  # fmt: skip
    (folder / "s/label/lh.cortex.label").write_bytes(("\n".join(lines) + "\n").encode())
    aseg = np.zeros((32, 32, 32), np.uint8)  # (z, y, x: four millimetres a voxel)
    aseg[:, 16:, :7] = 4
    aseg[:15, :, 23:] = 253
    axes = [4, 4, 4, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0]
    head = struct.pack(">7ih15f", 1, 32, 32, 32, 1, 0, 0, 1, *axes)
    (folder / "s/mri/aseg.mgh").write_bytes(head.ljust(284, b"\0") + aseg.tobytes())

    colours = [r + (g << 8) + (b << 16) for r, g, b in _COR_REGIONS.values()]

    def regions(q: np.ndarray) -> list[int]:
        x, y, z = q
        first = 0 if z < -0.8 else (2 if y > 0 else 3) if x > 0.3 else (4 if z > 0.1 else 5) if x < -0.4 else 1  # fmt: skip
        return [first, (first + 1) % 6, (first + 3) % 6]

    out = struct.pack(">4I", 0xABABCDCD, 2, 1, 2)
    for k, (name, averages) in enumerate(((b"mean_curvature\0", 2), (b"sulc\0", 0))):
        out += struct.pack(">2i", k, len(name)) + name + struct.pack(">2i", averages, k)
    for k, q in enumerate(_cor_icosahedron(1)[0]):
        out += struct.pack(">2i", 3, 60)
        for rank, r in enumerate(regions(q)):
            m = rng.integers(-20, 20, 2) / 100
            s, t = 0.02 + rng.integers(0, 20) / 1000, 0.2 + rng.integers(0, 20) / 100
            out += struct.pack(">2i", colours[r], 2 if k % 9 == 4 and rank == 1 else 30)
            out += f"1 2 1\n{m[0] + 0.05 * r:+f}  \n{3 * m[1]:+f}  \n1 2 2\n{s:+f}  +0.010000  \n+0.010000  {t:+f}  \n".encode()  # fmt: skip
    for q in _cor_icosahedron(2)[0]:
        of = regions(q)
        out += struct.pack(">2i", 3, 40)
        for r, prior in zip(of, (0.625, 0.25, 0.125), strict=True):
            out += struct.pack(">if", colours[r], prior)
            for d in range(4):
                near = of if d % 2 == 0 else []
                out += struct.pack(">2i", 6 * len(near), len(near))
                for k, o in enumerate(near):
                    out += struct.pack(">if", colours[o], (0.5 if o == r else 0.125) + 0.0625 * ((k + d) % 3))  # fmt: skip
    out += struct.pack(">4i", 1, -2, len(colours), 5) + b"made\0" + struct.pack(">i", len(colours))
    for k, (name, c) in enumerate(_COR_REGIONS.items()):
        out += struct.pack(">2i", k, len(name) + 1) + name.encode() + b"\0" + struct.pack(">4i", *c, 0)  # fmt: skip
    (folder / "atlas.gcs").write_bytes(out)
    (folder / "cut.gcs").write_bytes(out[: len(out) // 2])


@case("cli.freesurfer.mris_ca_label", covers=("cli:freesurfer mris_ca_label",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx --n-threads 2 freesurfer mris_ca_label`` (``crates/larmorx-fs-atlas``, ``src/cortex``) in recon-all's
    form with the probabilities written; without the aseg and the cortex, other islands and neighbours; an annotation read
    and refined, written as GIFTI's labels are named; the likeliest regions of an icosahedron; an atlas cut short, a missing one, an option
    without its value, the help."""
    _cor_files(ctx.dir)
    end = ["s", "lh", "lh.sphere.reg", "./atlas.gcs"]
    runs = [
        ("recon-all", ["-l", "s/label/lh.cortex.label", "-aseg", "s/mri/aseg.mgh", "-seed", "1234", "-p", "./p.mgh", *end, "./a.annot"]),
        ("others", ["-seed", "7", "-minarea", "0.4", "-nbrs", "1", "-f", "2", "-novar", *end, "./b.annot"]),
        ("refined", ["-seed", "3", "-r", "./b.annot", "-long", "-nbrs", "3", *end, "./c.annot"]),
        ("cut", ["-seed", "1", *end[:3], "./cut.gcs", "./x.annot"]),
        ("absent", [*end[:3], "./absent.gcs", "./x.annot"]),
        ("no-value", ["-orig"]),
        ("help", ["-u"]),
    ]  # fmt: skip
    env = {"FREESURFER_HOME": str(ctx.dir / "home"), "SUBJECTS_DIR": "./."}
    return _cal_runs(ctx, runs, "mris_ca_label", env)


@case("py.freesurfer.mri_ca_normalize", covers=("lx.freesurfer.mri_ca_normalize",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_ca_normalize`` with a mask and its control points in memory, and from a segmentation's
    file and the atlas to a file."""
    _can_files(ctx.dir)
    at = [ctx.dir / n for n in ("head.mgh", "atlas.gca", "head.lta")]
    room: dict[str, Any] = {"implementation": "clean-room", "n_threads": 2}
    memory = lx.freesurfer.mri_ca_normalize(
        *at, mask=ctx.dir / "brain.mgh", control_points=True, **room
    )
    lx.freesurfer.mri_ca_normalize(
        *at, ctx.dir / "out.mgh", aseg=(ctx.dir / "seg.mgh", 0.5), regions=1, **room
    )
    return {"output": memory.output.data, "control_points": memory.control_points.data, "again": np.frombuffer((ctx.dir / "out.mgh").read_bytes()[284:284 + 32**3], np.uint8)}  # fmt: skip


@case("py.freesurfer.mris_ca_label", covers=("lx.freesurfer.mris_ca_label",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_ca_label`` as recon-all calls it, its regions and how likely they are in memory; the regions
    read again and refined, to a file."""
    _cor_files(ctx.dir)
    call = ("s", "lh", ctx.dir / "s/surf/lh.sphere.reg", ctx.dir / "atlas.gcs")
    room: dict[str, Any] = {"implementation": "clean-room", "subjects_dir": ctx.dir}
    with mock.patch.dict(os.environ, {"FREESURFER_HOME": str(ctx.dir / "home")}):
        memory = lx.freesurfer.mris_ca_label(
            *call, cortex=ctx.dir / "s/label/lh.cortex.label", aseg=ctx.dir / "s/mri/aseg.mgh",
            seed=1234, probability=True, n_threads=2, **room,
        )  # fmt: skip
        again = lx.freesurfer.mris_ca_label(
            *call, ctx.dir / "again.annot", start=memory.output, refine=True, seed=5, minarea=0.3, n_threads=3, **room
        )  # fmt: skip
    data = Path(again.output).read_bytes()
    return {
        "regions": memory.output.regions,
        "names": "\n".join(memory.output.names.values()).encode(),
        "probabilities": memory.probability.data,
        "again": np.frombuffer(data[: 4 + 8 * 486], np.uint8),
    }


@case("py.freesurfer.mri_ca_label", covers=("lx.freesurfer.mri_ca_label",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_ca_label`` of a head of real numbers in memory with a mask, on three threads:
    every field of the result."""
    head, mask = _cal_files(ctx.dir)
    r = lx.freesurfer.mri_ca_label(
        (head.astype(np.float32) + np.where(head > 0, 0.25, 0).astype(np.float32), _CAR_AFFINE),
        ctx.dir / "head.m3z",
        ctx.dir / "atlas.gca",
        align=True,
        prior=0.5,
        relabel_unlikely=(9, 0.3),
        mask=(mask, _CAR_AFFINE),
        n_threads=3,
    )
    return {
        "labels": np.asarray(r.labels.data).astype(np.int32),
        "intensities": json.dumps(
            {k: [v.name, v.scale, v.offset, v.peak] for k, v in r.label_intensities.items()}
        ),
        "log": len(r.log.splitlines()) > 50,
        "implementation": f"{r.implementation.kind} {r.implementation.package}",
    }


# ------------------------------------------------------------------------------------------------
# FreeSurfer's fs_temp_file and getfullpath: the clean rooms (``crates/larmorx-fs-volumes``). The
# case's folder is written ``<dir>``, a temporary file's six characters ``XXXXXX``. Names with a
# shell's marks are left out: their notices are a Unix shell's only.

_FS_TEMP_VARIABLES = ("FS_TMPDIR", "TMPDIR", "TMP", "TEMP", "TEMPDIR")


@contextlib.contextmanager
def _fs_files(ctx: Context) -> Iterator[Callable[[str], str]]:
    """The case's folder as the current one, with two folders and a file, no temporary folder's
    variable set; gives the function that masks a text."""
    for d in ("one/two", "tmp"):
        (ctx.dir / d).mkdir(parents=True, exist_ok=True)
    (ctx.dir / "file").write_bytes(b"")
    saved_dir, saved_env = os.getcwd(), dict(os.environ)
    for name in _FS_TEMP_VARIABLES:
        os.environ.pop(name, None)
    # (nothing is fetched, and the data cache that a message names is no folder of this machine)
    os.environ |= {"LARMORX_OFFLINE": "1", "LARMORX_DATA_DIR": "cache"}
    os.chdir(ctx.dir)
    try:
        yield lambda text: re.sub(r"tmp\.\w{6}", "tmp.XXXXXX", text).replace(
            ctx.dir.resolve().as_posix(), "<dir>"
        )
    finally:
        os.chdir(saved_dir)
        os.environ.clear()
        os.environ.update(saved_env)


@case("cli.freesurfer.getfullpath", covers=("cli:freesurfer getfullpath",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer getfullpath``: names that exist or not, with final and double
    separators and ``..``, no name, a folder that does not exist, a file as a folder."""
    out: dict[str, Any] = {}
    names = (
        "file",
        "one/two/new.mgz",
        "one//two//",
        "one/two/../x",
        "one/..",
        ".",
        "nosuch/x",
        "file/x",
    )
    with _fs_files(ctx) as masked:
        for k, argv in enumerate(([], *([n] for n in names), ["one", "two"])):
            code, *streams = _core.cli_main(
                ["larmorx", "freesurfer", "getfullpath", *argv], [], None
            )
            out.update(_status_outputs(f"{k}", (code, *map(masked, streams))))
    return out


@case("py.freesurfer.getfullpath", covers=("lx.freesurfer.getfullpath",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.getfullpath`` of a text and of a path."""
    with _fs_files(ctx) as masked:
        names = ("one/two/new.mgz", Path("one") / "two")
        return {"names": "\n".join(masked(lx.freesurfer.getfullpath(n)) for n in names)}


@case("cli.freesurfer.fs_temp_file", covers=("cli:freesurfer fs_temp_file",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer fs_temp_file``: the folder of each option and variable, a suffix, the
    help and the version, wrong command lines, a base that does not exist in both modes (FS-1171);
    the files made."""
    out: dict[str, Any] = {}
    reproduce = ["--upstream-defects", "reproduce"]
    with _fs_files(ctx) as masked:
        os.environ["TMPDIR"] = "tmp"
        for k, (globals_, argv) in enumerate((
            ([], []), ([], ["-s", ".mgz", "--base", "one"]), ([], ["--help"]), ([], ["--version"]),
            ([], ["-s"]), ([], ["--foo"]), ([], ["-b", "one", "x"]), ([], ["-s", "-b", "one"]),
            ([], ["-s", "a/b"]), ([], ["-b", "nosuch"]), (reproduce, ["-b", "nosuch"]),
        )):  # fmt: skip
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", "fs_temp_file", *argv], [], None)  # fmt: skip
            out.update(_status_outputs(f"{k}", (code, *map(masked, streams))))
        made = [p.relative_to(".").as_posix() for d in ("one", "tmp") for p in Path(d).iterdir()]
    out["files"] = "\n".join(sorted(map(masked, made)))
    return out


@case("py.freesurfer.fs_temp_file", covers=("lx.freesurfer.fs_temp_file",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.fs_temp_file`` with a suffix in a folder given, and in ``FS_TMPDIR``'s."""
    with _fs_files(ctx) as masked:
        os.environ["FS_TMPDIR"] = "tmp"
        names = (lx.freesurfer.fs_temp_file(".lta", base="one"), lx.freesurfer.fs_temp_file(scratch=True))  # fmt: skip
        return {"names": "\n".join(f"{masked(n)} {os.path.getsize(n)}" for n in names)}


@case(
    "py.freesurfer.formats",
    covers=(
        "lx.freesurfer.read_stats",
        "lx.freesurfer.read_surface",
        "lx.freesurfer.read_values",
        "lx.freesurfer.write_surface",
        "lx.freesurfer.write_values",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """A surface and one value a vertex written and read again, and a table of statistics."""
    fs = lx.freesurfer
    rng = np.random.default_rng(83)
    vertices = (rng.integers(-720, 720, (40, 3)) / 8).astype(np.float32)
    faces = rng.integers(0, 40, (76, 3)).astype(np.int32)
    fs.write_surface(
        fs.Surface(vertices, faces, None, "created by a test", b"\0\1\2"), ctx.dir / "rh.s"
    )
    fs.write_values(vertices[:, 0], ctx.dir / "rh.v", faces=76)
    again = fs.read_surface(ctx.dir / "rh.s")
    (ctx.dir / "t.stats").write_text(
        "# Measure Cortex, NumVert, Number of Vertices, 40, unitless\n"
        "# ColHeaders StructName NumVert ThickAvg\nbankssts 10 2.500\ncuneus 30 1.750\n",
        encoding="utf-8",
    )
    table = fs.read_stats(ctx.dir / "t.stats")
    return {
        "surface": np.frombuffer((ctx.dir / "rh.s").read_bytes(), np.uint8),
        "values": np.frombuffer((ctx.dir / "rh.v").read_bytes(), np.uint8),
        "vertices": again.vertices,
        "faces": again.faces,
        "read values": fs.read_values(ctx.dir / "rh.v"),
        "text": f"{again.hemisphere} {again.created} {again.tags!r} {table.rows} {table.measures}",
    }


@case(
    "py.freesurfer.labels",
    covers=(
        "lx.freesurfer.read_annotation",
        "lx.freesurfer.read_label",
        "lx.freesurfer.write_annotation",
        "lx.freesurfer.write_label",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """A label and an annotation written and read again."""
    fs = lx.freesurfer
    rng = np.random.default_rng(84)
    label = fs.Label(rng.permutation(200)[:30], rng.integers(-720, 720, (30, 3)) / 8, rng.integers(0, 9, 30) / 8)  # fmt: skip
    fs.write_label(label, ctx.dir / "rh.l.label")
    colors = {k: (int(k) * 7, 200 - k, 25 * (k % 3), 0) for k in (0, 1, 2, 5)}
    regions = rng.choice([-1, *colors], 200)
    fs.write_annotation(
        fs.Annotation(regions, {k: f"region {k}" for k in colors}, colors), ctx.dir / "rh.a.annot"
    )
    a, b = fs.read_label(ctx.dir / "rh.l.label"), fs.read_annotation(ctx.dir / "rh.a.annot")
    return {
        "label": np.frombuffer((ctx.dir / "rh.l.label").read_bytes(), np.uint8),
        "annotation": np.frombuffer((ctx.dir / "rh.a.annot").read_bytes(), np.uint8),
        "vertices": a.vertices,
        "positions": a.positions,
        "values": a.values,
        "regions": b.regions,
        "text": f"{a.head} {b.names} {b.colors}",
    }


@case("py.io.mgh")
def _(ctx: Context) -> dict[str, Any]:
    """``lx.save`` and ``lx.load`` of FreeSurfer's volumes, each type and several frames."""
    rng = np.random.default_rng(85)
    out: dict[str, Any] = {}
    affine = [[-1.5, 0, 0.25, 10], [0, 0.5, 2, -7], [0.25, -1, 0.5, 3], [0, 0, 0, 1]]
    for kind in ("uint8", "int16", "uint16", "int32", "float32", "float64"):
        data = rng.integers(0, 250, (7, 6, 5, 2)).astype(kind)
        lx.save((data, np.array(affine, dtype=float)), ctx.dir / f"{kind}.mgh")
        img = lx.load(ctx.dir / f"{kind}.mgh")
        out[kind] = np.frombuffer((ctx.dir / f"{kind}.mgh").read_bytes(), np.uint8)
        out[f"{kind} read"], out[f"{kind} affine"] = img.data, img.affine
    return out


# ---- ``mri_info``'s clean room (``specs/mri_info.md``)


def _fs_volume(path: Path, data: np.ndarray, kind: int, *, tags: bytes = b"") -> None:
    """``data`` as an MGH file of oblique slices, compressed for ``.mgz``: FreeSurfer's public
    description of the format, the tags after the scan parameters."""
    head = struct.pack(
        ">7ih", 1, *data.shape[:3], data.shape[3] if data.ndim > 3 else 1, kind, 3, 1
    )
    cosines = (-0.75, 0.5, 0.25, 0.25, -0.125, -0.875, 0, 0.9375, -0.25)
    head += struct.pack(">15f", 1.5, 1, 0.75, *cosines, 3.25, -7.5, 11)
    big = data.astype(data.dtype.newbyteorder(">")).tobytes(order="F")
    content = head.ljust(284, b"\0") + big + struct.pack(">5f", 2300, 0.125, 2.5, 900, 0) + tags
    path.write_bytes(gzip.compress(content, 1, mtime=0) if path.suffix == ".mgz" else content)


def _fs_volumes(folder: Path) -> None:
    """``a.mgz`` (floats, two frames, one of them with a voxel that is no number, tags) and
    ``b.mgh`` (16-bit integers)."""
    rng = np.random.default_rng(7)
    data = (rng.integers(-3000, 3000, (5, 4, 3, 2)) / 16).astype(np.float32)
    data[1, 2, 0, 1] = np.nan
    matrix = b"Matrix" + b"".join(b" %10.6f" % (v / 8) for v in range(16))
    tags = b"".join(struct.pack(">iq", t, len(b)) + b for t, b in (
        (31, b"transforms/none.xfm\0"), (33, matrix.ljust(1600, b"\0")), (41, b"COL\0"),
        (43, struct.pack("<f", 3)), (3, b"mri_convert a b \0"), (3, b"mri_mask c \0"),
    ))  # fmt: skip
    _fs_volume(folder / "a.mgz", data, 3, tags=tags)
    _fs_volume(folder / "b.mgh", rng.integers(-99, 99, (3, 4, 5)).astype(np.int16), 4)


@case("cli.freesurfer.mri_info", covers=("cli:freesurfer mri_info",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_info``: the report, every answer, the voxels' ones, the usage, the
    help, wrong lines, ``--o``'s file, ``--ysize`` in both modes (FS-1146)."""
    out: dict[str, Any] = {}
    reproduce = ["--upstream-defects", "reproduce"]
    answers = [
        "--dump", "--tr", "--is-1mm-iso", "--conformed", "--conformed-to-min", "--type", "--ti",
        "--pedir", "--cres", "--rres", "--sres", "--voxvol", "--dim", "--res", "--min-res",
        "--dof", "--nframes", "--mid-frame", "--cdc", "--rdc", "--sdc", "--cras", "--center",
        "--p0", "--det", "--vox2ras", "--ras_good", "--ras2vox", "--vox2ras-tkr",
        "--ras2vox-tkr", "--tkr2scanner", "--scanner2tkr", "--vox2ras-fsl", "--ori",
        "--slicedirection", "--autoalign", "--orig_ras2vox", "--ctab", "--voxvolsum",
        "--entropy", "--stats", "--cmds", "--format",
    ]  # fmt: skip
    with _fs_files(ctx):
        _fs_volumes(ctx.dir)
        lines = [
            ([], ["a.mgz", "b.mgh"]), ([], []), ([], ["--help"]), ([], ["--Version"]), ([], ["--dim"]),
            ([], ["file"]), ([], ["b.mgh", "--voxel", "1", "2", "3"]), ([], ["--voxel", "1"]),
            ([], ["a.mgz", "--zero-cras", "--o", "out"]), ([], ["a.mgz", "--dim", "--o", "no/such"]),
            ([], ["a.mgz", "--ysize"]), (reproduce, ["a.mgz", "--ysize"]),
        ]  # fmt: skip
        for k, (globals_, argv) in enumerate(
            [*lines, *(([], ["a.mgz", "b.mgh", a]) for a in answers)]
        ):
            code, text, err = _core.cli_main(["larmorx", *globals_, "freesurfer", "mri_info", *argv], [], None)  # fmt: skip
            out.update(_status_outputs(f"{k}", (code, text, err)))
        out["file"] = Path("out").read_text()
    return out


@case("py.freesurfer.mri_info", covers=("lx.freesurfer.mri_info",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_info`` of a file and of an image in memory: the numbers."""
    _fs_volumes(ctx.dir)
    grid = np.arange(24, dtype=np.uint8).reshape(2, 3, 4)
    affine = np.array([[0, 0, 2.0, -5], [-1.0, 0, 0, 4], [0, 1.5, 0, 0], [0, 0, 0, 1]])
    out: dict[str, Any] = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for name, image in (("file", ctx.dir / "a.mgz"), ("memory", (grid, affine))):
            info = lx.freesurfer.mri_info(image)
            for key in ("vox2ras", "vox2ras_tkr"):
                out[f"{name}.{key}"] = getattr(info, key)
            texts = {
                k: v for k, v in vars(info).items() if k not in ("vox2ras", "vox2ras_tkr", "report")
            }
            out[f"{name}.text"] = json.dumps(texts, sort_keys=True)
    return out


# ---------------------------------------------------------------- FreeSurfer's programs that write
# (the clean rooms of ``crates/larmorx-fs-volumes``; ``specs/lta_convert.md``, ``mri_mask.md``, ...)

_FS_XFM = "MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n0.875 0.125 -0.0625 4.5\n-0.125 0.9375 0.25 -7.25\n0.0625 -0.25 1.125 3;\n"  # fmt: skip


def _fs_inputs(folder: Path) -> None:
    """Two volumes, a mask, a segmentation, and the same transform as four programs write it."""
    rng = np.random.default_rng(34)
    shape = (14, 12, 10)
    far = sum((np.arange(n).reshape(-1, *[1] * (2 - k)) - n // 2) ** 2 for k, n in enumerate(shape))
    noise = rng.integers(-8, 9, shape)
    _fs_volume(folder / "float.mgh", (160 - 2 * far + noise).astype(np.float32) * 0.75, 3)
    frames = np.stack([noise * 100, far * 7], axis=-1).astype(np.int16)
    _fs_volume(folder / "frames.mgz", frames, 4)
    _fs_volume(folder / "mask.mgz", np.where(far < 18, far % 5, 0).astype(np.uint8), 0)
    labels = rng.choice([0, 2, 3, 7, 24, 41, 42, 46, 258], shape).astype(np.int32)
    _fs_volume(folder / "seg.mgh", labels, 1)
    _fs_volume(folder / "other.mgh", (far[:9, :11, :8] < 20).astype(np.uint8), 0)
    rows = _FS_XFM.split("=\n")[1].rstrip(";\n")
    (folder / "t.xfm").write_text(_FS_XFM)
    (folder / "t.mat").write_text(f"{rows}\n0 0 0 1\n")
    itk = "Parameters: 1 0.125 0 0 1 0.25 0 0 1 4 5 6\nFixedParameters: 1 2 3\n"
    (folder / "t.txt").write_text(f"#Insight Transform File V1.0\n#Transform 0\n{itk}")
    names = {0: "Unknown", 2: "White", 3: "Cortex", 7: "Cerebellum", 24: "CSF", 99: "Not-there"}
    table = "".join(f"{k} {name} {k} {2 * k} 9 0\n" for k, name in names.items())
    (folder / "lut.txt").write_text(table)
    subject = folder / "subjects" / "s"
    for name in ("mri/transforms", "surf"):
        (subject / name).mkdir(parents=True, exist_ok=True)
    (subject / "mri/transforms/talairach.xfm").write_text(_FS_XFM)
    corners = [(x, y, z) for x in (-9.0, 9.0) for y in (-7.0, 7.0) for z in (-5.0, 5.0)]
    sides = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    for hemi, lost in (("lh", 0), ("rh", 1)):
        faces = [f for a, b, c, d in sides[lost:] for f in ((a, b, c), (a, c, d))]
        content = b"\xff\xff\xfemade here\n\n" + struct.pack(">2i", 8, len(faces))
        content += np.array(corners, ">f4").tobytes() + np.array(faces, ">i4").tobytes()
        (subject / f"surf/{hemi}.orig.nofix").write_bytes(content)


def _unpadded(content: bytes) -> bytes:
    """A NIfTI file whose extension keeps a command line, without what follows from that text's length (the
    names of the user and the machine are in it): the place of the voxels, the extension's size and the zeros
    that fill it up to 16 bytes. Any other content as it is."""
    if len(content) < 352 or content[:4] != struct.pack("<i", 348) or not content[348]:
        return content
    start = int(struct.unpack("<f", content[108:112])[0])
    if b"ProgramName: " not in content[352:start]:
        return content
    extension = content[356:start].rstrip(b"\0")
    return content[:108] + bytes(4) + content[112:352] + extension + content[start:]


def _fs_lines(ctx: Context, tool: str, lines: Sequence[str], hide: str = "", temporary: str = "") -> dict[str, Any]:  # fmt: skip
    """The answers of ``larmorx freesurfer <tool>`` to the lines in the folder of
    :func:`_fs_inputs`, with every file ``out*`` a line writes; ``!`` before a line: the defects
    reproduced. ``hide``: what a line begins with whose rest is the machine's or the hour's. ``temporary``:
    the folder for a program's temporary files (without it FreeSurfer's ``/tmp``, which a Windows drive need not have)."""
    out: dict[str, Any] = {}
    # the files name the volumes by the folder's whole name, as the system writes it
    here = {os.fspath(p) for d in (ctx.dir, ctx.dir.resolve()) for p in (d, d.as_posix())}

    def masked(b: bytes) -> bytes:
        for name in sorted(here, key=len, reverse=True):
            b = b.replace(name.encode() + os.sep.encode(), b"<dir>/").replace(
                name.encode(), b"<dir>"
            )
        b = re.sub(rf"(?m)^({hide}).*$".encode(), rb"\1 *", b) if hide else b
        # (`uname`'s line begins with the system's name)
        b = re.sub(rb"(?m)^(Linux|Darwin|Windows_NT)  \*$", b"<system> *", b)
        # (and `date`'s with the day of the week)
        return re.sub(rb"(?m)^(Mon|Tue|Wed|Thu|Fri|Sat|Sun)  \*$", b"<day> *", b)

    with _fs_files(ctx):
        _fs_inputs(ctx.dir)
        (ctx.dir / "cor").mkdir(exist_ok=True)
        os.environ["FSLOUTPUTTYPE"] = "NIFTI_GZ"
        if temporary:
            os.environ["TMPDIR"] = temporary
        for k, line in enumerate(lines):
            globals_ = ["--upstream-defects", "reproduce"] if line.startswith("!") else []
            words = shlex.split(line.lstrip("!"))
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", tool, *words], [], None)  # fmt: skip
            streams = [
                re.sub(r"took .* (seconds|minutes)", "took", masked(s.encode()).decode())
                for s in streams
            ]
            # (a line of FreeSurfer's library that begins with the process' name)
            unseeded = r"(?m)^.*supposed to be reproducible but seed not set\n"
            streams = [re.sub(unseeded, "", s) for s in streams]
            out.update(_status_outputs(f"{k}", (code, *streams)))
            for path in sorted([*ctx.dir.glob("out*"), *ctx.dir.glob("cor/*")]):
                content = path.read_bytes()
                if content[:2] == b"\x1f\x8b":
                    content = gzip.decompress(content)
                # a command line kept in a volume's tags names the user, the machine and the time
                line = rb"\0\0\0\x03.{8}ProgramName: .*?CompilerVersion: [^\0]*"
                content = _unpadded(content)
                content = re.sub(line, b"<command line>", content, flags=re.DOTALL)
                out[f"{k}:{path.name}"] = np.frombuffer(masked(content), np.uint8)
                path.unlink()
    return out


@case("cli.freesurfer.lta_convert", covers=("cli:freesurfer lta_convert",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer lta_convert``: every input and output format, the grids, the inverse,
    messages, ITK's text at its end in both modes (FS-1161)."""
    ends = "--src float.mgh --trg other.mgh"
    every = "--outlta out.lta --outfsl out.mat --outmni out.xfm --outreg out.dat --outniftyreg out.nr --outitk out.txt --outvox out.vox"  # fmt: skip
    return _fs_lines(ctx, "lta_convert", [
        f"--inxfm t.xfm {ends} {every}", f"--infsl t.mat {ends} {every} --subject bert", f"--initk t.txt {ends} --outlta out.lta", f"!--initk t.txt {ends} --outlta out.lta",
        f"--inniftyreg t.mat {ends} --outlta out.lta --ltavox2vox", f"--invox t.mat {ends} --outlta out.lta --ltatkreg", f"--inlta t.xfm {ends} --invert --outitk out.txt --sqrt",
        f"--inlta identity.nofile {ends} --srcconform-dc --trgconform-min --outlta out.lta", f"--regheader {ends} --srcupsample 2 --trgdownsample 1 --outlta out.lta --trgconform-size 0.5",
        "", "--help", "--foo", "--inlta none.lta", "--inlta", f"--inlta t.xfm {ends} --srcdownsample 3",
    ])  # fmt: skip


@case("py.freesurfer.lta_convert", covers=("lx.freesurfer.lta_convert",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.lta_convert`` of a file and of a matrix, between images in memory."""
    _fs_inputs(ctx.dir)
    affine = np.array([[-1.5, 0, 0, 9], [0, 0, 1.25, -8], [0, -1, 0, 7], [0, 0, 0, 1]])
    ends = {"src": (np.zeros((5, 6, 7), np.uint8), affine), "trg": (np.zeros((8, 8, 9), np.uint8), np.diag([1.0, 2, 1, 1]))}  # fmt: skip
    files = {"itk": ctx.dir / "o.txt", "vox": ctx.dir / "o.vox"}
    read = lx.freesurfer.lta_convert(ctx.dir / "t.xfm", files, kind="mni", **ends)
    turned = lx.freesurfer.lta_convert(read.matrix, invert=True, **ends)
    texts = {name: path.read_text() for name, path in read.outputs.items()}
    return {"matrix": read.matrix, "inverse": turned.matrix, **texts}


@case("cli.freesurfer.mri_nu_correct.mni", covers=("cli:freesurfer mri_nu_correct.mni",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_nu_correct.mni`` with ANTs' N4: recon-all's options on a small volume with its log, a mask
    (FS-2233), FreeSurfer's end without its folder (FS-2023), zeros replaced, MNI's program that is not there, messages."""
    # (no program of the system's is found: neither bc's name nor another one's answer may differ)
    os.environ["PATH"] = os.fspath(ctx.dir / "one")
    hide = r"(?:# )?(?:sysname|hostname|machine|user|cmdline) |#VMPC# |(?=(?:Linux|Darwin|Windows_NT) )|(?:Iteration \d+ )?(?=(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun) \w\w\w [ \d]\d )"
    call = "--o out.mgh --ants-n4 --cm --tmp work --cleanup --log out.log"
    return _fs_lines(ctx, "mri_nu_correct.mni", [
        f"--i float.mgh {call} --uchar t.xfm --n 2", f"--i float.mgh {call} --mask mask.mgz --mask-dilate 1 --no-rescale", f"!--i float.mgh {call} --mask mask.mgz", f"--i float.mgh {call} --ants-n4-replace-zeros --ants-no-char",
        "--i float.mgh --o out.mgh --tmp work --cleanup --log out.log", f"--i none.mgh {call}", "--foo", "--i", "--version", "",
    ], hide)  # fmt: skip


@case("py.freesurfer.mri_nu_correct_mni", covers=("lx.freesurfer.mri_nu_correct_mni",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_nu_correct_mni`` of a file with a mask on three threads, and of an image in memory as bytes."""
    _fs_inputs(ctx.dir)
    (ctx.dir / "work").mkdir()
    out: dict[str, Any] = {"log": ctx.dir / "work" / "said.log", "cm": True, "ants_n4": True, "implementation": "clean-room"}  # fmt: skip
    file = lx.freesurfer.mri_nu_correct_mni(ctx.dir / "float.mgh", mask=ctx.dir / "mask.mgz", ants_no_char=True, n_threads=3, **out)  # fmt: skip
    given = lx.freesurfer.mri_nu_correct_mni((file.output.data, file.output.affine), uchar=ctx.dir / "t.xfm", **out)  # fmt: skip
    return {"file": file.output.data, "given": given.output.data}


@case("cli.freesurfer.mri_add_xform_to_header", covers=("cli:freesurfer mri_add_xform_to_header",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_add_xform_to_header``: the transform read and only named, a file, a
    folder's ``COR-.info`` in both modes (FS-1157, FS-1158), messages."""
    return _fs_lines(ctx, "mri_add_xform_to_header", [
        "t.xfm float.mgh out.mgh", "-c later.xfm frames.mgz out.mgz", "-v -c later.xfm float.mgh cor", "!-c later.xfm float.mgh cor", "t.xfm float.mgh out.nii",
        "t.mat float.mgh out.mgh", "", "-x", "t.xfm", "t.xfm none.mgz", "t.xfm t.xfm", "t.xfm float.mgh no/out.mgz",
    ])  # fmt: skip


@case("py.freesurfer.mri_add_xform_to_header", covers=("lx.freesurfer.mri_add_xform_to_header",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_add_xform_to_header`` in place."""
    _fs_inputs(ctx.dir)
    name = ctx.dir / "float.mgh"
    lx.freesurfer.mri_add_xform_to_header("later.xfm", name, name_only=True)
    return {"file": np.frombuffer(name.read_bytes(), np.uint8)}


@case("cli.freesurfer.mri_make_uchar", covers=("cli:freesurfer mri_make_uchar",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_make_uchar``: floats and frames of integers, the ball, the
    histogram, a flat volume in both modes (FS-1131), messages."""
    return _fs_lines(ctx, "mri_make_uchar", [
        "-r 20 -h out.hist -v out.ball.mgh float.mgh t.xfm out.mgh", "-r 22.5 -f 0.05 -w 0.8 frames.mgz t.xfm out.mgz", "-r 0 float.mgh t.xfm out.mgh", "!-r 0 float.mgh t.xfm out.mgh",
        "", "-u", "-x", "float.mgh t.xfm", "none.mgh t.xfm out.mgh", "float.mgh none.xfm out.mgh",
    ])  # fmt: skip


@case("py.freesurfer.mri_make_uchar", covers=("lx.freesurfer.mri_make_uchar",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_make_uchar`` of a file and of an image in memory."""
    _fs_inputs(ctx.dir)
    grid = np.arange(8 * 9 * 10, dtype=np.int16).reshape(8, 9, 10)
    affine = np.array([[-2.0, 0, 0, 9], [0, 0, 2, -8], [0, -2, 0, 7], [0, 0, 0, 1]])
    xfm = ctx.dir / "t.xfm"
    file = lx.freesurfer.mri_make_uchar(ctx.dir / "float.mgh", xfm, radius=20)
    memory = lx.freesurfer.mri_make_uchar((grid, affine), xfm, radius=8, wm_percentile=0.7)
    return {"file": file.data, "memory": memory.data, "affine": memory.affine}


@case("cli.freesurfer.mri_mask", covers=("cli:freesurfer mri_mask",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_mask``: the thresholds, the inverse, the hemispheres, the crops
    (FS-269), dilation and erosion, a mask of another grid and one moved by a transform, the
    values, the noise, messages."""
    f, g = "float.mgh mask.mgz out.mgh", "frames.mgz mask.mgz out.mgz"
    ends = "-lta_src other.mgh -lta_dst float.mgh"
    return _fs_lines(ctx, "mri_mask", [
        f, g, f"-T 1.5 -oval -2.5 {f}", f"-invert {g}", f"-transfer 2 {f}", f"-keep_mask_deletion_edits {g}", f"-bgnoise 5 1 {f}", f"-dilate 1 -erode 2 {f}",
        *(f"{b} {f}" for b in ("-BB 0", "-BB 2", "-BBM 1 0 2", "-BBMM 0 1 2 1 0 3", "-BBEQ 1", "-T 0.5 -crop-to-fov 5 4 3", "-crop-to-fov-mm 6 6 6")), "-lh float.mgh seg.mgh out.mgh",
        "-rh -no_cerebellum float.mgh seg.mgh out.mgh", "-samseg frames.mgz seg.mgh out.mgh", "float.mgh other.mgh out.mgh", "-no-allow-diff-geom float.mgh other.mgh out.mgh",
        f"-xform t.xfm {ends} float.mgh other.mgh out.mgh", "-xform t.xfm float.mgh other.mgh out.mgh", "", "--help", "-foo", "-dilate", "!-dilate", "float.mgh none.mgh out.mgh",
    ])  # fmt: skip


@case("py.freesurfer.mri_mask", covers=("lx.freesurfer.mri_mask",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_mask`` of files and of images in memory."""
    _fs_inputs(ctx.dir)
    grid = np.arange(8 * 9 * 10, dtype=np.float32).reshape(8, 9, 10)
    affine = np.array([[-2.0, 0, 0, 9], [0, 0, 1.5, -8], [0, -1, 0, 7], [0, 0, 0, 1]])
    files = lx.freesurfer.mri_mask(ctx.dir / "frames.mgz", ctx.dir / "mask.mgz", threshold=1.5)
    box = lx.freesurfer.mri_mask((grid, affine), (grid % 7 == 0, affine), value=-1, bounding_box=(1, 0, 1), dilate=1)  # fmt: skip
    return {"files": files.data, "box": box.data, "affine": box.affine}


@case(
    "cli.freesurfer.AntsN4BiasFieldCorrectionFs",
    covers=("cli:freesurfer AntsN4BiasFieldCorrectionFs",),
)
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer AntsN4BiasFieldCorrectionFs``: the three types, both modes (FS-1335),
    a mask, the zeros replaced, the rescale (FS-1329), threads, ITK's refusals (FS-1330), messages."""
    f = "-i float.mgh -o out.mgh"
    return _fs_lines(ctx, "AntsN4BiasFieldCorrectionFs", [
        f"{f} -s 2 -t 3 2", f"!{f} -s 2 -t 3 2 -d uchar", f"{f} -s 1 -t 2 -d INT -m mask.mgz", f"{f} -s 2 -t 2 -r 50 10 1", f"{f} -s 2 -t 2 -r 50 10 0 -c 110 seg.mgh 2 41",
        f"{f} --rescale-only -c 110 seg.mgh 2 41 -m mask.mgz", f"!{f} --rescale-only -c 110 seg.mgh 2 41 -m mask.mgz", f"{f} -s 3 -t 4 -e 2", f"{f} -s 9", f"!{f} -s 9", f"{f} -m other.mgh -t 1",
        "", "--help", f"{f} -s x", f"{f} -r 1 2", f"{f} -t -1", "-i frames.mgz -o out.mgh", "-i none.mgh -o out.mgh",
    ])  # fmt: skip


@case(
    "py.freesurfer.ants_n4_bias_field_correction_fs",
    covers=("lx.freesurfer.ants_n4_bias_field_correction_fs",),
)
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.ants_n4_bias_field_correction_fs`` of a file and of an image in memory."""
    _fs_inputs(ctx.dir)
    n4 = lx.freesurfer.ants_n4_bias_field_correction_fs
    grid = 50 + np.arange(8 * 9 * 10, dtype=np.float32).reshape(8, 9, 10) % 89
    affine = np.array([[-2.0, 0, 0, 9], [0, 0, 1.5, -8], [0, -1, 0, 7], [0, 0, 0, 1]])
    file = n4(ctx.dir / "float.mgh", shrink=2, iterations=[2, 2], mask=ctx.dir / "mask.mgz")
    memory = n4((grid, affine), shrink=1, iterations=[3], dtype="uchar", rescale=(110, (grid % 2, affine), [1]), n_threads=2)  # fmt: skip
    return {"file": file.data, "memory": memory.data, "affine": memory.affine}


@case("cli.freesurfer.AntsDenoiseImageFs", covers=("cli:freesurfer AntsDenoiseImageFs",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer AntsDenoiseImageFs``: both noise models and modes, frames, bytes, an
    output that cannot be written (FS-1334), messages."""
    return _fs_lines(ctx, "AntsDenoiseImageFs", [
        "-i float.mgh -o out.mgh", "!-i float.mgh -o out.mgh --rician", "-i float.mgh -o out.mgh --rician", "-i frames.mgz -o out.mgz", "-i mask.mgz -o out.mgh",
        "", "-h", "-i float.mgh -o out.mgh x", "-i none.mgh -o out.mgh", "-i mask.mgz -o no/out.mgh",
    ])  # fmt: skip


@case("py.freesurfer.ants_denoise_image_fs", covers=("lx.freesurfer.ants_denoise_image_fs",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.ants_denoise_image_fs`` of a file and of an image in memory."""
    _fs_inputs(ctx.dir)
    grid = 100 + np.arange(8 * 9 * 10, dtype=np.float32).reshape(8, 9, 10) % 13
    affine = np.array([[-2.0, 0, 0, 9], [0, 0, 1.5, -8], [0, -1, 0, 7], [0, 0, 0, 1]])
    file = lx.freesurfer.ants_denoise_image_fs(ctx.dir / "float.mgh")
    memory = lx.freesurfer.ants_denoise_image_fs((grid, affine), rician=True, n_threads=2)
    return {"file": file.data, "memory": memory.data, "affine": memory.affine}


def _fs_edit_inputs(folder: Path) -> None:
    """A small head for ``mri_edit_wm_with_aseg``: two hemispheres of boxes with the structures of the
    medial temporal lobe, a white matter with holes, intensities, entorhinal labels, lesions."""
    rng = np.random.default_rng(8)
    shape = (30, 26, 24)
    left = np.zeros((15, *shape[1:]), int)  # columns from the middle outwards
    for label, x, y, z in [
        (3, (0, 14), (1, 25), (1, 23)), (2, (1, 12), (3, 22), (3, 21)), (7, (0, 9), (21, 25), (1, 8)), (4, (1, 4), (4, 9), (5, 17)), (31, (2, 4), (8, 10), (6, 9)), (10, (0, 4), (10, 12), (4, 14)),
        (12, (5, 9), (5, 10), (8, 18)), (28, (0, 3), (12, 14), (6, 12)), (78, (9, 11), (4, 7), (4, 8)), (0, (2, 13), (16, 20), (2, 20)), (3, (4, 9), (16, 19), (3, 13)), (17, (3, 8), (13, 16), (4, 15)),
        (5, (7, 9), (12, 15), (4, 14)), (18, (3, 9), (12, 16), (14, 19)),
    ]:  # fmt: skip
        left[slice(*x), slice(*y), slice(*z)] = label
    pair = {0: 0, 2: 41, 3: 42, 4: 43, 5: 44, 7: 46, 10: 49, 12: 51, 17: 53, 18: 54, 28: 60, 31: 63, 78: 79}  # fmt: skip
    right = np.vectorize(pair.get)(np.roll(left, 1, 2))[::-1]
    labels = np.concatenate([right, left])
    labels = np.where(rng.random(shape) < 0.01, 0, labels)
    white = np.isin(labels, (2, 41, 28, 60, 7, 46)) & (rng.random(shape) < 0.8)
    wm = np.where(white | (rng.random(shape) < 0.05), 110, 0)
    wm = np.where(rng.random(shape) < 0.02, rng.choice([255, 1], shape), wm)
    t1 = np.where(white, 110, 60) + rng.integers(-30, 31, shape)
    names = rng.choice([0, 0, 3006, 3201, 4006, 4201, 77, 99], shape)
    for name, v, kind, dtype in [
        ("aseg.mgh", labels, 1, np.int32), ("aseg8.mgh", labels, 0, np.uint8), ("wm.mgh", wm, 0, np.uint8), ("t1.mgh", t1, 0, np.uint8), ("ento.mgh", names, 1, np.int32),
    ]:  # fmt: skip
        _fs_volume(folder / name, v.astype(dtype), kind)


@case("cli.freesurfer.mri_edit_wm_with_aseg", covers=("cli:freesurfer mri_edit_wm_with_aseg",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_edit_wm_with_aseg``: recon-all's calls and every option, the labels as
    ``int`` and as bytes, both modes (FS-1237 to FS-1240), messages."""
    _fs_edit_inputs(ctx.dir)
    v = "wm.mgh t1.mgh aseg.mgh out.mgh"
    return _fs_lines(ctx, "mri_edit_wm_with_aseg", [
        f"-keep-in {v}", f"!{v}", "wm.mgh t1.mgh aseg8.mgh out.mgh", f"-keep-in -fix-ento-wm ento.mgh 3 255 127 -fix-acj aseg.mgh 200 100 -fill-seg-wm -fix-scm-ha 1 {v}", f"-lh -fcd -fillven 0 -wmsa ento.mgh {v}",
        f"-keep-hailvcp 90 80 {v}", "-label-acj aseg.mgh out.mgh", "-fix-scm-ha-only aseg.mgh wm.mgh 1 out.mgh", "-sa-fix-ento-wm ento.mgh 2 255 255 t1.mgh out.mgh", "-sa-fix-acj aseg8.mgh 255 255 t1.mgh out.mgh",
        "", "-foo", "-fix-acj aseg.mgh 1", "!-fillven", "wm.mgh t1.mgh aseg.mgh no/out.mgh", "aseg.mgh t1.mgh aseg.mgh out.mgh",
    ])  # fmt: skip


@case(
    "py.freesurfer.mri_edit_wm_with_aseg",
    covers=(
        "lx.freesurfer.mri_edit_wm_with_aseg",
        "lx.freesurfer.mri_fix_amygdala_junction",
        "lx.freesurfer.mri_fix_entorhinal_wm",
    ),
)
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_edit_wm_with_aseg`` of files and of an image in memory, and two edits alone."""
    _fs_edit_inputs(ctx.dir)
    wm, t1, aseg, ento = (ctx.dir / f"{n}.mgh" for n in ("wm", "t1", "aseg", "ento"))
    files = lx.freesurfer.mri_edit_wm_with_aseg(wm, t1, aseg, keep_edits="input")
    every = lx.freesurfer.mri_edit_wm_with_aseg(
        (files.data, files.affine), t1, ctx.dir / "aseg8.mgh", fill_ventricles=False,
        keep_dysplasia=True, fill_white_matter=True, hemisphere="right", subcortical_dilations=2,
        entorhinal=(ento, 1, 20, 30), amygdala_junction=(aseg, 40, 50), medial_structures=(60, 70), lesions=ento,
    )  # fmt: skip
    junction = lx.freesurfer.mri_fix_amygdala_junction(t1, aseg, 255, 254)
    entorhinal = lx.freesurfer.mri_fix_entorhinal_wm(t1, ento, 3, 255, 254)
    return {"files": files.data, "every": every.data, "junction": junction.data, "entorhinal": entorhinal.data}  # fmt: skip


@case("cli.freesurfer.mris_calc", covers=("cli:freesurfer mris_calc",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_calc``: the arithmetic, the C library's functions in both modes
    (GLIBC-07), values that are no numbers, statistics, a label, text, messages and FS-1120 to FS-1125."""
    rng = np.random.default_rng(6)
    odd = [0x7FC00000, 0xFFA00000, 0x7F800000, 0xFF800000, 0x80000000, 1, 0x4F000000]
    for name in ("a", "b"):
        v = (rng.integers(-900, 900, 60) / 64).astype(np.float32).view(np.uint32)
        v = np.where(rng.random(60) < 0.3, rng.choice(odd, 60), v).astype(">u4")
        head = b"\xff\xff\xff" + struct.pack(">3i", 60, 5, 1)
        (ctx.dir / f"{name}.crv").write_bytes(head + v.tobytes())
    (ctx.dir / "l.label").write_text(
        "#!ascii label  , from subject\n3\n4 0 0 0 0\n9 0 0 0 0\n2 0 0 0 0\n"
    )
    (ctx.dir / "far.label").write_text("#!ascii label  , from subject\n1\n400 0 0 0 0\n")
    two = ("div", "mod", "sub0", "sratio", "pctdiff", "atan2", "bcor", "mag", "masked", "andbw")
    out = _fs_lines(ctx, "mris_calc", [
        *(f"-o out.crv a.crv {a} b.crv" for a in two), "-o out.crv a.crv log10", "!-o out.crv a.crv pow b.crv", "-o out.mgh float.mgh mul seg.mgh", "-o out.mgh frames.mgz add 2.5", "!-o out.mgh float.mgh pow 0.3", "-o out.mgh float.mgh pow 0.3",
        "-o out.mgh float.mgh norm", "-l l.label -o out.crv a.crv sqr", "-l l.label -o out.txt a.crv ascii", "-l far.label a.crv sum", "!-l far.label a.crv sum", "frames.mgz stats", "a.crv stats", "", "-x", "-o", "a.crv mul", "a.crv add float.mgh", "a.crv foo",
        "-o no/out.crv a.crv sqr", "!-o no/out.crv a.crv sqr", "--verbosity 1 -o out.crv a.crv abs",
    ])  # fmt: skip
    # (the peak memory of the process)
    return {k: _without_peak(v) for k, v in out.items()}


def _without_peak(v: Any) -> Any:
    if isinstance(v, np.ndarray) and v.dtype == np.uint8:
        return np.frombuffer(re.sub(rb"VmPeak  -?\d+", b"VmPeak  *", v.tobytes()), np.uint8)
    return re.sub(r"VmPeak  -?\d+", "VmPeak  *", v) if isinstance(v, str) else v


@case(
    "py.freesurfer.mris_calc",
    covers=("lx.freesurfer.mris_calc", "lx.freesurfer.mris_calc_stats"),
)
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_calc`` of files, images in memory and the values of vertices."""
    _fs_inputs(ctx.dir)
    a, b = ctx.dir / "float.mgh", ctx.dir / "seg.mgh"
    ratio = lx.freesurfer.mris_calc(a, "sratio", b, n_threads=2)
    scaled = lx.freesurfer.mris_calc((ratio.data, ratio.affine), "mul", 1.5)
    area = np.arange(40, dtype=np.float32) / 7
    middle = lx.freesurfer.mris_calc(area, "add", area[::-1].copy())
    said = lx.freesurfer.mris_calc_stats(middle)
    numbers = np.array([float(v) for v in dataclasses.astuple(said)])
    return {"ratio": ratio.data, "scaled": scaled.data, "middle": middle, "said": numbers}


@case("cli.freesurfer.mri_concat", covers=("cli:freesurfer mri_concat",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_concat``: every reduction once, a matrix, pairs, weights' errors, types kept,
    the defects FS-480, FS-1241 and FS-1742, messages."""
    three = "float.mgh seg.mgh frames.mgz"
    work = ["--mean", "--median", "--std --mul 2", "--max-index --max-index-add 3", "--vote --keep-datatype", "--fnorm", "--tar1 1", "--conjunct --add -1.5", "--first-non-zero --mask mask.mgz", "--cumsum --prune", "--norm-mean --max-bonfcor", "--paired-diff-norm", "--asl --min", "--gmean 2 --rep 2", "--sort --w none.txt", "--combine --paired-sum", "--pca"]  # fmt: skip
    return _fs_lines(ctx, "mri_concat", [
        *(f"{three} {w} --o out.mgh" for w in work), "!seg.mgh frames.mgz --vote-ex0 --o out.mgh", "!frames.mgz --combine --paired-diff --o out.mgh", "seg.mgh other.mgh --o out.mgh", "seg.mgh frames.mgz --no-check --o out.mgh", "--zconcat seg.mgh float.mgh 1 out.mgh",
        "frames.mgz --rms --o out.nii.gz", "", "--foo --o out.mgh", "seg.mgh --o", "seg.mgh --mean --std --o out.mgh", "seg.mgh --ctab lut.txt --keep-datatype --o out.mgh",
    ])  # fmt: skip


@case("py.freesurfer.mri_concat", covers=("lx.freesurfer.mri_concat",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_concat`` of files and of images in memory, more voxels than a block."""
    _fs_inputs(ctx.dir)
    files = [ctx.dir / "float.mgh", ctx.dir / "seg.mgh"]
    contrast = lx.freesurfer.mri_concat(files, pairs="difference-over-mean", multiply=100)
    rng = np.random.default_rng(6)
    series = rng.integers(-900, 900, (31, 29, 9, 5)).astype(np.float32) / 7
    given = (series, np.eye(4))
    var = lx.freesurfer.mri_concat(given, reduction="var", n_threads=2)
    weights = [0.5, 1, -1, 2, 0.1]
    product = lx.freesurfer.mri_concat(given, matrix=[[1, 0, -1, 0, 0], [0.2] * 5], weights=weights)
    return {"contrast": contrast.data, "var": var.data, "product": product.data}


def _parcelled(folder: Path) -> None:
    """A subject with a white surface, a parcellation of three regions on it and a label."""
    for f in ("surf", "label"):
        (folder / "s" / f).mkdir(parents=True)
    at, faces = _fs_octahedron(8, 21)
    counts = struct.pack(">2i", len(at), len(faces))
    corners = faces.astype(">i4").tobytes()
    surface = b"\xff\xff\xfemade\n\n" + counts + at.astype(">f4").tobytes() + corners
    (folder / "s/surf/lh.white").write_bytes(surface)
    colours = {"unknown": (25, 5, 25), "one": (100, 60, 20), "two": (7, 200, 90)}
    number = [r + (g << 8) + (b << 16) for r, g, b in colours.values()]
    pairs = [q for v, x in enumerate(at) for q in (v, number[0 if x[2] > 5 else 1 + (x[0] > 0)])]
    annot = struct.pack(f">{len(pairs) + 1}i", len(at), *pairs) + struct.pack(">3i", 1, -2, 3)
    annot += struct.pack(">i5si", 5, b"made", 3)
    for k, (name, rgb) in enumerate(colours.items()):
        word = name.encode() + b"\0"
        annot += struct.pack(f">2i{len(word)}s4i", k, len(word), word, *rgb, 0)
    (folder / "s/label/lh.made.annot").write_bytes(annot)
    rows = [f"{v} 0 0 0 0" for v in np.flatnonzero(at[:, 1] > 2)]
    text = "\n".join(["#!ascii label", str(len(rows)), *rows]) + "\n"
    (folder / "s/label/lh.top.label").write_text(text, newline="\n")


@case("cli.freesurfer.mri_segstats", covers=("cli:freesurfer mri_segstats",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_segstats``: volumes, statistics and waveforms of labels, the partial
    volumes of bytes and of ``float`` intensities, the mask, replacements and erosion, a registration in
    both modes (FS-1741), a subject's volumes and holes, a surface's areas, the defects, messages."""
    # (the last: a temporary colour table's name)
    hide = (
        r"(?:# )?(?:sysname|hostname|machine|user|cmdline) |# +\w+TimeStamp "
        r"|# ColorTable (?=.*tmp\.\w{6}\.ctab)"
    )
    os.environ["SUBJECTS_DIR"] = "subjects"
    _parcelled(ctx.dir / "parcelled")
    areas = "--sd parcelled --sum out.txt --annot s lh made"
    label = "--sd parcelled --sum out.txt --slabel s lh parcelled/s/label/lh.top.label"
    return _fs_lines(ctx, "mri_segstats", [
        "--seg seg.mgh --sum out.txt --in float.mgh --snr --ctab lut.txt --empty --ctab-out out.ctab", "--seg seg.mgh --sum out.txt --in frames.mgz --frame 1 --avgwf out.dat --sfavg out.sf --avgwfvol out.mgh --excludeid 0 2", "--seg seg.mgh --sum out.txt --in float.mgh --robust 10 --mul 0.3",
        "--seg seg.mgh --sum out.txt --pv mask.mgz", "--seg seg.mgh --sum out.txt --pv float.mgh --excludeid 0", "--seg mask.mgz --sum out.txt --pv float.mgh --in float.mgh --sqrt", "--seg seg.mgh --sum out.txt --mask mask.mgz --maskerode 1 --maskinvert --in float.mgh", "!--seg seg.mgh --sum out.txt --mask mask.mgz --maskinvert",
        "--seg seg.mgh --sum out.txt --replace 2 3 --gtm-default-seg-merge-choroid", "--seg mask.mgz --sum out.txt --seg-erode 1", "--seg mask.mgz --sum out.txt --in float.mgh --regheader", "!--seg mask.mgz --sum out.txt --in float.mgh --regheader", "--seg seg.mgh --sum out.txt --subject s --etiv --euler --stiv 9.5", "--seg-from-input --in float.mgh --sum out.txt --avgwf out.dat --no-newprint",
        "", "--foo", "--seg seg.mgh", "--seg seg.mgh --sum out.txt --in other.mgh", "--seg seg.mgh --sum out.txt --ctab lut.txt --id 2 500", "!--seg seg.mgh --sum out.txt --ctab lut.txt --id 2 500", "--seg none.mgh --sum out.txt", "--rescale-by-seg float.mgh seg.mgh 50 out.mgh 2 3", "--xfm2etiv t.xfm out.txt", "--annot s lh aparc --sum out.txt",
        areas, f"{areas} --segbase 1000 --excludeid 1000", label, f"!{label}",
    ], hide, "tmp")  # fmt: skip


@case("cli.freesurfer.mri_segstats_brain", covers=("cli:freesurfer mri_segstats",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_segstats``: a subject's brain volumes worked out from its surfaces and its
    segmentation, the file that keeps them, without it (FS-312 in both modes), a surface missing."""
    s = ctx.dir / "subjects/s"
    for f in ("surf", "mri", "stats"):
        (s / f).mkdir(parents=True)
    for k, name in enumerate(("lh.white", "rh.white", "lh.pial", "rh.pial")):
        at, faces = _fs_octahedron(8 + k // 2, 30 + k)
        head = b"\xff\xff\xfemade\n\n" + struct.pack(">2i", len(at), len(faces))
        body = at.astype(">f4").tobytes() + faces.astype(">i4").tobytes()
        (s / "surf" / name).write_bytes(head + body)
    rng = np.random.default_rng(17)
    kinds = [0, 2, 3, 41, 42, 4, 10, 15, 16, 24, 30, 47, 62, 77, 79, 85, 251]
    labels = rng.choice(kinds, (14, 13, 12))
    ribbon = np.where(np.isin(labels, (2, 3, 41, 42)), labels, rng.choice([0, 0, 2, 42], labels.shape))  # fmt: skip
    _fs_volume(s / "mri/aseg.presurf.mgz", labels.astype(np.int32), 1)
    _fs_volume(s / "mri/ribbon.mgz", ribbon.astype(np.uint8), 0)
    _fs_volume(s / "mri/brainmask.mgz", rng.integers(0, 3, labels.shape).astype(np.uint8), 0)
    os.environ["SUBJECTS_DIR"] = "subjects"
    hide = r"(?:# )?(?:sysname|hostname|machine|user|cmdline) |# +\w+TimeStamp |# created by |# generating"
    seg = "--seg subjects/s/mri/aseg.presurf.mgz --sum out.txt --subject s"
    whole = (
        "--surf-wm-vol --surf-ctx-vol --brain-vol-from-seg --supratent --subcortgray --totalgray"
    )
    out = _fs_lines(ctx, "mri_segstats", [f"{seg} {whole} --no-cached", f"!{seg} {whole} --no-cached", f"{seg} {whole}"], hide, "tmp")  # fmt: skip
    kept = [line for line in (s / "stats/brainvol.stats").read_text().splitlines() if line.startswith("# Measure")]  # fmt: skip
    out["brainvol.stats"] = np.frombuffer("\n".join(kept).encode(), np.uint8)
    (s / "surf/rh.pial").unlink()
    return out | {f"without {k}": v for k, v in _fs_lines(ctx, "mri_segstats", [f"{seg} {whole} --no-cached"], hide, "tmp").items()}  # fmt: skip


@case("py.freesurfer.mri_segstats", covers=("lx.freesurfer.mri_segstats",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_segstats`` of files and of images in memory, on two threads, blocks of voxels
    past the first one."""
    _fs_inputs(ctx.dir)
    table = ctx.dir / "lut.txt"
    seg, image = ctx.dir / "seg.mgh", ctx.dir / "frames.mgz"
    files = lx.freesurfer.mri_segstats(seg, image, colour_table=table, waveforms=True, n_threads=2)
    rng = np.random.default_rng(8)
    labels = rng.integers(0, 6, (32, 8, 8)).repeat(2, 0).repeat(5, 1).repeat(5, 2).astype(np.int32)
    norm = rng.integers(0, 200, labels.shape).astype(np.uint8)
    given = {"partial_volume": (norm, np.eye(4)), "exclude": [0], "n_threads": 2}
    memory = lx.freesurfer.mri_segstats((labels, np.eye(4)), (norm, np.eye(4)), **given)

    def rows(s: Any) -> np.ndarray:
        return np.array([dataclasses.astuple(r)[2:] for r in s.rows], float)

    names = " ".join(r.name for r in files.rows).encode()
    return {"files": rows(files), "waves": files.waveforms, "names": np.frombuffer(names, np.uint8), "memory": rows(memory)}  # fmt: skip


def _brain(folder: Path) -> None:
    """A small head as ``mri_normalize`` and ``mri_segment`` take it (``brain.mgh``: white matter around 100, brighter
    to one side, grey matter, fluid, a strand of white matter through the grey), the same in a tall volume of
    bytes (``tall.mgh``), its labels (``aseg.mgh``) and four points (``points.dat``)."""
    rng = np.random.default_rng(12)

    def head(shape: tuple[int, int, int]) -> tuple[np.ndarray, np.ndarray]:
        square = [((2 * np.arange(n) - n + 1) * 32 // n) ** 2 for n in shape]
        far = square[0][:, None, None] + square[1][None, :, None] + square[2][None, None, :]
        labels = np.where(far < 330, 2, np.where(far < 620, 3, np.where(far < 900, 24, 0)))
        labels[shape[0] // 2 :, shape[1] // 2, shape[2] // 2 - 1 : shape[2] // 2 + 1] = 2
        labels[: shape[0] // 2] += np.where(np.isin(labels[: shape[0] // 2], (2, 3)), 39, 0)
        level = np.select(
            [np.isin(labels, (2, 41)), np.isin(labels, (3, 42)), labels == 24], [100, 66, 25], 2
        )
        slope = (np.arange(shape[1]) - shape[1] // 2)[None, :, None] * 12 // shape[1]
        return level + slope + rng.integers(-3, 4, shape), labels

    brain, labels = head((30, 32, 28))
    _fs_volume(folder / "brain.mgh", brain.astype(np.float32) * 1.0625, 3)
    _fs_volume(folder / "bytes.mgh", np.clip(brain + 8, 0, 255).astype(np.uint8), 0)
    _fs_volume(folder / "aseg.mgh", labels.astype(np.int32), 1)
    _fs_volume(folder / "inside.mgh", (labels > 0).astype(np.uint8), 0)
    # (white matter from top to bottom, for the slabs of the one-dimensional step)
    x, z = np.meshgrid(np.arange(16), np.arange(16), indexing="ij")
    far = np.maximum(abs(2 * x - 15), abs(2 * z - 15))[:, None, :]
    level = np.where(far < 10, 100, np.where(far < 13, 64, 20)) + rng.integers(-2, 3, (16, 128, 16))
    level[:, :6] = 0
    level[0, 6:, 0] = 150  # (the histograms go on past the white matter)
    tall = level * (64 + np.arange(128) // 8)[None, :, None] // 72
    _fs_volume(folder / "tall.mgh", tall.astype(np.uint8), 0)
    text = "1 2 1\n-2 0 3\n0 -3 -2\n3 1 0\ninfo\nnumpoints 4\nuseRealRAS 0\n"
    (folder / "points.dat").write_text(text)
    # two surfaces of the white matter that meet, and a transform that moves one
    for side, name in ((-3, "lh.in"), (4, "rh.in")):
        at, faces = _fs_octahedron(8, 8 + side)
        head_ = b"\xff\xff\xfemade\n\n" + struct.pack(">2i", len(at), len(faces))
        rows = (at + np.array([side, 0.5, 0], np.float32)).astype(">f4").tobytes()
        (folder / name).write_bytes(head_ + rows + faces.astype(">i4").tobytes())
    grid = "valid = 1\nfilename = x.mgz\nvolume = 30 32 28\nvoxelsize = 1 1 1\nxras   = -1 0 0\nyras   = 0 0 -1\nzras   = 0 1 0\ncras   = 0 0 0\n"
    rows = "1 0.03125 0 1.5\n-0.03125 1 0.0625 -2\n0 -0.0625 1 1\n0 0 0 1\n"
    text = "type      = 1\nnxforms   = 1\nmean      = 0 0 0\nsigma     = 1\n1 4 4\n" + rows
    text += "".join(f"{end} volume info\n{grid}" for end in ("src", "dst"))
    (folder / "moved.lta").write_text(text, newline="\n")


@case("cli.freesurfer.mri_normalize", covers=("cli:freesurfer mri_normalize",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_normalize``: recon-all's two calls, each other way to the first division, control
    points, the bias field written, a pruning, the options that are programs of their own, messages."""
    _brain(ctx.dir)
    return _fs_lines(ctx, "mri_normalize", [
        "-g 1 -seed 1234 -mprage tall.mgh out.mgh", "-seed 1234 -mprage -aseg aseg.mgh -mask inside.mgh bytes.mgh out.mgh", "-no1d brain.mgh out.mgh", "-no1d -gentle -n 1 bytes.mgh out.mgh", "-no1d -f points.dat -w out.c.mgh out.b.mgh -n 1 brain.mgh out.mgh", "-fonly points.dat brain.mgh out.mgh",
        "-no1d -p 1 -n 1 brain.mgh out.mgh", "-no1d -sigma 2.5 -a 20 -b 14 brain.mgh out.mgh", "-aseg aseg.mgh -c out.c.mgh -n 0 brain.mgh out.mgh", "-renorm bytes.mgh brain.mgh out.mgh", "-r inside.mgh bytes.mgh brain.mgh out.mgh", "-l inside.mgh bytes.mgh -n 0 brain.mgh out.mgh",
        "", "-foo", "-sigma", "!-sigma", "none.mgh out.mgh", "-aseg none.mgh brain.mgh out.mgh", "-surface s identity.nofile brain.mgh out.mgh",
        "-seed 1234 -sigma 0.5 -nonmax_suppress 0 -min_dist 1 -aseg aseg.mgh -surface lh.in identity.nofile -surface rh.in identity.nofile brain.mgh out.mgh", "-sigma 1 -min_dist 0.5 -T2 -surface lh.in moved.lta brain.mgh out.mgh", "-no1d -n 0 -interior lh.in rh.in bytes.mgh out.mgh",
    ], hide="#VMPC# mri_normalize VmPeak ")  # fmt: skip


@case("py.freesurfer.mri_normalize", covers=("lx.freesurfer.mri_normalize",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_normalize`` of files and of images in memory, on one thread and on three."""
    _brain(ctx.dir)
    file = lx.freesurfer.mri_normalize(ctx.dir / "bytes.mgh", scan="mprage", segmentation=ctx.dir / "aseg.mgh", mask=ctx.dir / "inside.mgh", n_threads=3)  # fmt: skip
    given = lx.freesurfer.mri_normalize((file.data, file.affine), one_dimensional=False, passes=1)
    return {"file": file.data, "given": given.data, "affine": given.affine}


@case("cli.freesurfer.mri_segment", covers=("cli:freesurfer mri_segment",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_segment``: recon-all's call, the statistics off, a segmentation's labels, every
    step's option once, the defects FS-1219, FS-1220 and FS-1227, messages."""
    _brain(ctx.dir)
    (ctx.dir / "aseg.presurf.mgz").write_bytes((ctx.dir / "aseg.mgh").read_bytes())
    log = "-dat out.dat"
    return _fs_lines(ctx, "mri_segment", [
        f"-wsizemm 13 -mprage {log} bytes.mgh out.mgh", "-noauto brain.mgh out.mgh", f"-seg aseg.mgh 3 3 2 2 {log} bytes.mgh out.mgh", f"-w 7 -n 2 -polvlen 2 -polvwsize 3 {log} bytes.mgh out.mgh", f"-thicken 0 -no1d_remove -b 0.6 {log} bytes.mgh out.mgh", f"!-thicken 0 -b 0.6 {log} bytes.mgh out.mgh",
        f"-fillbg -fillv -ghi 90 -wm_low_factor .4 {log} bytes.mgh out.mgh", f"!-fillv {log} bytes.mgh out.mgh", "-thickenonly bytes.mgh out.mgh", f"-t 2 -nseg 3 {log} bytes.mgh out.mgh",
        "", "-foo", "-nseg", "!-nseg", "-x q", "none.mgh out.mgh", "a b c", f"{log} -polvlen 30 bytes.mgh out.mgh",
    ])  # fmt: skip


@case("py.freesurfer.mri_segment", covers=("lx.freesurfer.mri_segment",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_segment`` of a file and of an image in memory, on one thread and on three."""
    _brain(ctx.dir)
    log = ctx.dir / "said.dat"
    file = lx.freesurfer.mri_segment(ctx.dir / "bytes.mgh", scan="mprage", window_mm=13, statistics_file=log, n_threads=3)  # fmt: skip
    given = lx.freesurfer.mri_segment((file.data, file.affine), automatic=False, thicken=False)
    said = np.frombuffer(log.read_bytes(), np.uint8)
    return {"file": file.data, "given": given.data, "said": said}


def _cortex(folder: Path) -> None:
    """A subject ``s`` of two octahedra with thickness, cortex labels, regions and an anatomical volume, and a functional volume
    around them (``mov.mgh``), a shift map (``map.mgh``) and a registration to begin with (``start.dat``)."""
    rng = np.random.default_rng(77)
    n = 9
    for d in ("surf", "label", "mri"):
        (folder / "s" / d).mkdir(parents=True, exist_ok=True)
    for hemi, away in (("lh", -14), ("rh", 14)):
        number: dict[tuple[int, int, int], int] = {}
        faces = []
        for side in itertools.product((1, -1), repeat=3):
            of = lambda i, j, s=side, number=number: number.setdefault((s[0] * i, s[1] * j, s[2] * (n - i - j)), len(number))  # noqa: E731  # fmt: skip
            for i, j in itertools.product(range(n), repeat=2):
                if i + j < n:
                    new = [(of(i, j), of(i + 1, j), of(i, j + 1))]
                    new += [(of(i + 1, j), of(i + 1, j + 1), of(i, j + 1))] if i + j < n - 1 else []
                    faces += [(a, c, b) if side[0] * side[1] * side[2] < 0 else (a, b, c) for a, b, c in new]  # fmt: skip
        at = np.array(list(number)) + (away, 0, 0) + rng.integers(-2, 3, (len(number), 3)) / 8
        count = struct.pack(">2i", len(at), len(faces))
        surface = b"\xff\xff\xfemade\n\n" + count + at.astype(">f4").tobytes()
        (folder / f"s/surf/{hemi}.white").write_bytes(surface + np.array(faces, ">i4").tobytes())
        thick = (rng.integers(32, 65, len(at)) / 16).astype(">f4").tobytes()
        values = b"\xff\xff\xff" + count + struct.pack(">i", 1) + thick
        (folder / f"s/surf/{hemi}.thickness").write_bytes(values)
        kept = [v for v in range(len(at)) if v % 9 != 4]
        text = f"#!ascii label , from subject s\n{len(kept)}\n" + "".join(f"{v} 0 0 0 0\n" for v in kept)  # fmt: skip
        (folder / f"s/label/{hemi}.cortex.label").write_bytes(text.encode())
        colours = {"cuneus": (220, 20, 100), "fusiform": (180, 220, 140)}
        code = [r + (g << 8) + (b << 16) for r, g, b in colours.values()]
        table = (
            struct.pack(">3i", 1, -2, 2) + struct.pack(">i", 5) + b"made\0" + struct.pack(">i", 2)
        )
        for k, (name, rgb) in enumerate(colours.items()):
            table += struct.pack(">2i", k, len(name) + 1) + name.encode() + b"\0" + struct.pack(">4i", *rgb, 0)  # fmt: skip
        entries = np.array([(v, code[v % 3 == 0]) for v in range(len(at))], ">i4").tobytes()
        (folder / f"s/label/{hemi}.aparc.annot").write_bytes(struct.pack(">i", len(at)) + entries + table)  # fmt: skip
    _fs_grid(folder / "s/mri/orig.mgz", np.zeros((24, 24, 24), np.float32), 3, 2.0)
    raw = folder / "s/mri/orig.mgz"
    raw.write_bytes(gzip.compress(raw.read_bytes(), mtime=0))
    shape = (22, 12, 12)
    # (twice the places in mm, so that they are whole)
    x, y, z = np.meshgrid(*[3 * (2 * np.arange(k) - k) for k in shape], indexing="ij")
    far = np.minimum(abs(-x + 28), abs(-x - 28)) + abs(z) + abs(-y)
    tissue = np.select([far < 18, far < 24, far < 36], [80, 100, 125], 0)
    noise = np.where(tissue, rng.integers(-24, 25, shape), 0) / 8
    _fs_grid(folder / "mov.mgh", (tissue + noise).astype(np.float32), 3, 3.0)
    _fs_grid(folder / "map.mgh", (rng.integers(-3, 9, shape) / 8).astype(np.float32), 3, 3.0)
    start = "s\n3\n3\n0.15\n1 0 0 1.25\n0 1 0 -0.5\n0 0 1 0.75\n0 0 0 1\nround\n"
    (folder / "start.dat").write_bytes(start.encode())


@case("cli.freesurfer.mri_segreg", covers=("cli:freesurfer mri_segreg",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_segreg``: bbregister's kind of call, a transform file (FS-2024), a mask, the other ways to read
    the volume, a shift map, twelve parameters, the values per vertex, messages."""
    _cortex(ctx.dir)
    given = "--sd . --mov mov.mgh --out-reg out.dat"
    short = "--nmax 1 --tol1d 1e-2"
    hide = "cd |sysname|hostname|machine|user|SynthSeed|OptimizationTime|Search time|# created by"
    return _fs_lines(ctx, "mri_segreg", [
        f"{given} --init-reg start.dat --brute -2 2 2 --subsamp-brute 5 --tol 1e-4 --tol1d 1e-3 --mincost out.min --param out.par --rms out.rms --cur-reg out.cur",
        f"--sd . --mov mov.mgh --out-reg out.lta --regheader s {short} --surf-con out.con --o out.moved.mgh", f"!{given} --regheader s --mask --interp nearest {short} --dof 12",
        f"{given} --regheader s --interp cubic --nsub 20 {short}", f"{given} --regheader s --interp sinc --nsub 40 {short} --rh-only", f"{given} --regheader s --vsm map.mgh -2 {short} --lh-only",
        "", "--version", "--mov", "--foo", f"{given}", f"{given} --regheader none", f"{given} --regheader s --nsub 0",
    ], hide)  # fmt: skip


#: What the lines of FreeSurfer's scripts begin with whose rest is the machine's, the folder's or the hour's.
_CORTEX_HIDDEN = (
    "cd |cwd |sysname|hostname|machine|user|SynthSeed|OptimizationTime|Search time|# created by|(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun) |Started at|Ended   at|"
    "BBR-Run-Time-Sec|Linux |Darwin |Windows_NT |FREESURFER_HOME "
)


@case("cli.freesurfer.bbregister", covers=("cli:freesurfer bbregister",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer bbregister``: the scanner's coordinates and a registration given, both passes, an array of the result, smoothing,
    the displacement, a cost too high, messages."""
    _cortex(ctx.dir)
    for hemi in ("lh", "rh"):
        (ctx.dir / f"s/surf/{hemi}.sphere.reg").write_bytes(
            (ctx.dir / f"s/surf/{hemi}.white").read_bytes()
        )
    given = "--sd . --s s --mov mov.mgh --bold --reg out.dat --tmp here --nmax 1 --tol 1e-3 --tol1d 1e-2"
    try:
        return _fs_lines(ctx, "bbregister", [
            f"{given} --init-header --lta out.lta --rms out.rms --initcost out.cost --init-reg-out out.first --subsamp1 3 --brute1max 2 --brute1delta 2", f"{given} --init-reg start.dat --no-pass1 --9 --fwhm 4 --lh-only --cost-fail 0.01 --abs",
            "", "--version", "--help", "--mov", "--foo", "--sd . --s s --mov mov.mgh", "--sd . --s none --mov mov.mgh --t2 --reg out.dat", f"{given} --init-spm", f"!{given}",
        ], _CORTEX_HIDDEN)  # fmt: skip
    finally:
        shutil.rmtree(ctx.dir / "here", ignore_errors=True)


@case("cli.freesurfer.tkregister2_cmdl", covers=("cli:freesurfer tkregister2_cmdl",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer tkregister2_cmdl``: a registration from headers, a file of the old kind, FSL's matrix, voxels, a third volume, an
    MNI transform, in every form; turned and shifted; the talairach mode; messages."""
    _cortex(ctx.dir)
    rows = "0.99 0.125 -0.02 3.5\n0.015 -0.0625 0.998 -2.25\n0.1 -0.994 -0.0625 1.75\n0 0 0 1\n"
    (ctx.dir / "old.dat").write_bytes(f"s\n3\n3\n0.15\n{rows}tkregister\n".encode())
    (ctx.dir / "matrix").write_bytes(rows.encode())
    (ctx.dir / "s/mri/transforms").mkdir()
    linear = "MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n1.05 0.02 -0.01 2.5\n0.03 0.98 0.1 -7.25\n-0.02 -0.11 1.02 4.125;\n"
    (ctx.dir / "s/mri/transforms/talairach.xfm").write_bytes(linear.encode())
    (ctx.dir / "to.xfm").write_bytes(linear.encode())
    given = "--sd . --s s --mov mov.mgh"
    every = "--reg out.dat --fslregout out.mat --freeview out.fv --ltaout out.lta --xfmout out.xfm --det out.det"
    return _fs_lines(ctx, "tkregister2_cmdl", [
        f"{given} --regheader {every}", f"{given} --reg old.dat --ltaout out.lta --ltaout-inv", f"!{given} --fsl matrix {every} --mov-orientation LAS", f"{given} --vox2vox matrix {every}", f"{given} --int map.mgh start.dat {every}", f"{given} --ixfm to.xfm {every} --rot 3 -2 1 --trans 1 2 3",
        f"{given} --identity --reg out.xfm --targ mov.mgh", "", "--sd . --version", "--sd . --mov", "--sd . --foo", f"{given}", f"{given} --regheader --reg out.dat --s none",
    ], _CORTEX_HIDDEN)  # fmt: skip


@case("cli.freesurfer.mri_vol2surf", covers=("cli:freesurfer mri_vol2surf",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_vol2surf``: fMRIPrep's kind of call on a series onto another subject's vertices, every way of reading, the shift
    map, noise, smoothing on the surface, a label, a paint file, `--projopt`, the programs of their own, messages."""
    _cortex(ctx.dir)
    for d in ("surf", "label"):
        (ctx.dir / "t" / d).mkdir(parents=True)
    # (the left sphere: the left surface; the other subject's: the right one moved onto it)
    left, right = ((ctx.dir / f"s/surf/{h}.white").read_bytes() for h in ("lh", "rh"))
    (ctx.dir / "s/surf/lh.sphere.reg").write_bytes(left)
    (ctx.dir / "t/surf/lh.white").write_bytes(right)
    begin = right.index(b"\n\n") + 2
    count = struct.unpack(">i", right[begin : begin + 4])[0]
    at = np.frombuffer(right, ">f4", 3 * count, begin + 8).reshape(-1, 3) - (28, 0, 0)
    moved = right[: begin + 8] + at.astype(">f4").tobytes() + right[begin + 8 + 12 * count :]
    (ctx.dir / "t/surf/lh.sphere.reg").write_bytes(moved)
    one = (ctx.dir / "mov.mgh").read_bytes()
    voxels = np.frombuffer(one, ">f4", int(np.prod(struct.unpack(">3i", one[4:16]))), 284)
    series = np.concatenate([np.roll(voxels, 7 * f) - 3 * f for f in range(18)]).astype(">f4")
    (ctx.dir / "series.mgh").write_bytes(one[:16] + struct.pack(">i", 18) + one[20:284] + series.tobytes() + one[284 + voxels.nbytes :])  # fmt: skip
    parts = {"gm": voxels >= 110, "wm": (voxels >= 10) & (voxels < 110), "csf": voxels < 10}
    for name, part in parts.items():
        some = (0.5 * part + (np.arange(len(voxels)) * 7 % 4) / 8).astype(">f4").tobytes()
        (ctx.dir / f"p.{name}.mgz").write_bytes(one[:284] + some + one[284 + voxels.nbytes :])
    given = "--sd . --hemi lh --ref orig.mgh"
    still, whole = (f"{given} --reg start.dat --mov {v}.mgh" for v in ("mov", "series"))
    return _fs_lines(ctx, "mri_vol2surf", [
        f"{whole} --interp trilinear --projfrac-avg 0 1 0.2 --trgsubject t --srcsubject s --o out.mgh", f"!{whole} --projfrac-max 0 1 0.25 --use-new --o out.mgh --srchit out.h.mgh --nvox out.n", f"{whole} --interp cubic --projdist 0.5 --frame 3 --o out.mgh", f"{still} --interp sinc --float2int floor --o out.mgh",
        f"{still} --vsm map.mgh -2 --interp trilinear --surf-fwhm 5 --cortex --scale 0.7 --o out.mgh", f"{still} --srcsynth 5 --rot 1 2 -3 --trans 1 0 -0.5 --out_type w --o out", f"{whole} --projopt p --reshape --rf 2 --o out.mgh", f"{still} --trgsubject t --mapmethod nnf --nohash --srchits out.hits --o out.mgh",
        "--profile s/surf/lh.white mov.mgh 1 0.5 1 trilinear out.mgh", "--v2slabel mov.mgh s/surf/lh.white 1 1.5 0.5 s/surf/lh.thickness out.mgh out.p.mgh", "--norm-pointset s/surf/lh.white 7 1 0.25 out.set", "--closest-vertex -20 3.5 4 2 nofile s/surf/lh.white out.closest",
        "", "--version", "--mov", "--foo", given, f"{given} --mov none.mgh --reg start.dat --o out.mgh", f"{still} --o out.mgh --trgsubject none", f"!{still} --o out.mgh --trgsubject t --trghits out.hits",
    ])  # fmt: skip


@case("cli.freesurfer.mri_surf2surf", covers=("cli:freesurfer mri_surf2surf",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_surf2surf``: values on another subject's vertices both ways and by the nearest alone, shared out, smoothed within
    a label and by a Gaussian on the sphere, a surface moved by a registration, areas, normals, an annotation, a patch, a selective
    average, noise, messages."""
    _cortex(ctx.dir)
    for d in ("surf", "label"):
        (ctx.dir / "t" / d).mkdir(parents=True)
    left, right = ((ctx.dir / f"s/surf/{h}.white").read_bytes() for h in ("lh", "rh"))
    begin = right.index(b"\n\n") + 2
    count = struct.unpack(">i", right[begin : begin + 4])[0]

    def moved(surface: bytes, by: tuple[int, int, int], times: int) -> bytes:
        at = np.frombuffer(surface, ">f4", 3 * count, begin + 8).reshape(-1, 3)
        to = (times * (at - by)).astype(">f4").tobytes()
        return surface[: begin + 8] + to + surface[begin + 8 + 12 * count :]

    # (the two sides around the middle, as spheres)
    (ctx.dir / "s/surf/lh.sphere.reg").write_bytes(moved(left, (-14, 0, 0), 4))
    (ctx.dir / "t/surf/lh.sphere.reg").write_bytes(moved(right, (14, 1, 0), 4))
    for name in ("s/surf/lh.orig", "t/surf/lh.orig", "t/surf/lh.white"):
        (ctx.dir / name).write_bytes(left if name[0] == "s" else right)
    (ctx.dir / "t/label/lh.cortex.label").write_bytes((ctx.dir / "s/label/lh.cortex.label").read_bytes())  # fmt: skip
    values = (np.arange(18 * count) * 7919 % 1601 / 16 - 40).astype(np.float32)
    values[4::9] = 0
    for name, v in (("v", values), ("avg", np.abs(values[: 4 * count]))):
        axes = (1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
        head = struct.pack(">7ih15f", 1, count, 1, 1, len(v) // count, 3, 0, 1, *axes)
        (ctx.dir / f"{name}.mgh").write_bytes(head.ljust(284, b"\0") + v.astype(">f4").tobytes() + bytes(20))  # fmt: skip
    rows = "TR 2\nTimeWindow 20\nTPreStim 4\nnCond 2\nNh 1\nversion 2\nTER 2\nDOF 100\nNPerCond 10 12\nnruns 1\nntp 90\nnrows 1\nncols 9\nnskip 0\n"
    rows += "DTOrder 0\nRescaleFactor 1\nHanningRadius 0\nnNoiseAC 0\nBrainAirSeg 0\nGammaFit 0\nNullCondId 0\nSumXtX\n5\nhCovMtx\n0.25\nCondIdMap 0 1\n"
    (ctx.dir / "avg.dat").write_text(rows)
    at = np.frombuffer(left, ">f4", 3 * count, begin + 8).reshape(-1, 3)
    kept = np.flatnonzero(at[:, 2] > 3)
    points = b"".join(struct.pack(">i", v + 1) + at[v].tobytes() for v in kept)
    (ctx.dir / "s/surf/lh.up.patch").write_bytes(struct.pack(">2i", -1, len(kept)) + points)
    regions = b"".join(struct.pack(">2i", v, (v // 40 % 3 + 1) * 65793) for v in range(count))
    names = b"".join(struct.pack(">2i", k, 2) + b"r\0" + struct.pack(">4i", k, k, k, 0) for k in range(4))  # fmt: skip
    table = struct.pack(">4i", 1, -2, 4, 2) + b"c\0" + struct.pack(">i", 4) + names
    (ctx.dir / "s/label/lh.regions.annot").write_bytes(struct.pack(">i", count) + regions + table)
    given = "--sd . --hemi lh"
    across, own = f"{given} --srcsubject s --trgsubject t", f"{given} --s s"
    v = "--sval v.mgh --tval out.mgh"
    with mock.patch.dict(os.environ, {"FREESURFER_HOME": ".", "SUBJECTS_DIR": "."}):
        return _fs_lines(ctx, "mri_surf2surf", [
        f"{across} {v} --srchits out.h --srcdist out.d --trghits out.i --trgdist out.e.mgh --vtxmap out.m", f"{across} {v} --new --mapmethod nnf --nsmooth 2", f"!{across} {v} --jac --mul 1.5 --trgdist out.e.mgh", f"{own} {v} --fwhm-src 9 --cortex --reshape-factor 5", f"!{across} {v} --prune --nsmooth-in 2 --nsmooth-out 2 --label-src lh.cortex",
        f"{own} {v} --conv --fwhm 20", f"{across} --sval-xyz white --reg start.dat --tval-xyz s/mri/orig.mgz --tval ./out.asc", f"{own} --projfrac white 0.5 --tval ./out.asc", f"{across} --sval-area white --tval out.mgh --fwhm 6 --norm-var", f"{own} --sval-nxyz white --tval out --tfmt w --frame 2", f"{across} --sval avg.mgh --tval out.mgh --nsmooth 1 --split",
        f"{across} --sval-annot regions.annot --tval ./out.annot", f"{across} --patch up.patch white 1 --tval ./out.patch", f"{own} --sval-xyz white --reg start.dat --rms out.r", f"{own} {v} --synth --seed 11", "--proj-norm s/surf/lh.white 1.5 ./out.asc",
        "", "--version", "--sval", "--foo", given, f"{own} --sval none.mgh --tval out.mgh", f"!{own} --sval avg.dat --sfmt w --tval out.mgh", f"{own} {v} --trgsurfreg none", f"!{own} --sval v.mgh --tval out --tfmt w --frame 40",
    ], _CORTEX_HIDDEN)  # fmt: skip


def _cortex_group(folder: Path) -> None:
    """Beside :func:`_cortex`'s subject ``s``: ``u`` with its vertices and another measure, ``fsaverage`` on the right side's vertices, ``s`` mirrored
    (``s/xhemi``), the spheres of all, intracranial volumes, maps made before (``surf/lh.made.mgh``), lists of subjects, a folder of the user's own."""
    left, right = ((folder / f"s/surf/{h}.white").read_bytes() for h in ("lh", "rh"))
    begin = right.index(b"\n\n") + 2
    count = struct.unpack(">i", right[begin : begin + 4])[0]

    def sphere(surface: bytes, by: tuple[int, int, int], turn: bool = False) -> bytes:
        at = 4 * (np.frombuffer(surface, ">f4", 3 * count, begin + 8).reshape(-1, 3) - by)
        to = (at[:, [0, 2, 1]] * (1, 1, -1) if turn else at).astype(">f4").tobytes()
        return surface[: begin + 8] + to + surface[begin + 8 + 12 * count :]

    label = (folder / "s/label/lh.cortex.label").read_bytes()
    thick = (folder / "s/surf/lh.thickness").read_bytes()
    spheres = {"s": sphere(left, (-14, 0, 0)), "u": sphere(left, (-14, 1, 0), True), "s/xhemi": sphere(left, (-14, 0, 1), True), "fsaverage": sphere(right, (14, 0, 1))}  # fmt: skip
    for k, (name, own) in enumerate(spheres.items()):
        for d in ("surf", "label", "stats"):
            (folder / name / d).mkdir(parents=True, exist_ok=True)
        white = right if name == "fsaverage" else left
        files = {"surf/lh.sphere.reg": own, "surf/lh.white": white, "surf/lh.orig": white, "label/lh.cortex.label": label}  # fmt: skip
        measure = np.roll(np.frombuffer(thick, ">f4", count, 15), 5 * k).tobytes()
        files |= {f"surf/lh.{m}": thick[:15] + measure for m in ("thickness", "area")}
        values = (np.arange(count) * (7919 + k) % 1601 / 16 - 40).astype(np.float32)
        values[k::9] = 0
        head = struct.pack(">7ih15f", 1, count, 1, 1, 1, 3, 0, 1, 1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)  # fmt: skip
        files["surf/lh.made.mgh"] = head.ljust(284, b"\0") + values.astype(">f4").tobytes()
        files["label/lh.codes.mgh"] = head.ljust(284, b"\0") + (np.arange(count) // 40 % 5).astype(">f4").tobytes()  # fmt: skip
        volume = f"Estimated Total Intracranial Volume, {1500 + k}.5, mm^3"
        files["stats/aseg.stats"] = f"# Measure EstimatedTotalIntraCranialVol, eTIV, {volume}\n".encode()  # fmt: skip
        for f, content in files.items():
            (folder / name / f).write_bytes(content)
    start = (folder / "start.dat").read_bytes()
    texts = {"u.dat": b"u" + start[start.index(b"\n") :], "list": b"s u\n\n  s\n", "group": b"Class Main\nInput s Main 30\nInput u Main 40\n", "table": b"fsid age\n# t 3\rs 30\r"}  # fmt: skip
    for name, content in texts.items():
        (folder / name).write_bytes(content)
    for name in ("own/mine", "h/sources.csh"):
        (folder / name).parent.mkdir()
        (folder / name).write_bytes(b"mine")


@case("cli.freesurfer.mris_preproc", covers=("cli:freesurfer mris_preproc",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_preproc``: a group's measures, codes, areas, volumes, files and maps made before on a common surface, mirrored subjects,
    means, spreads and pairs, smoothing, maps kept, the lists of subjects, a folder of the user's own, messages."""
    _cortex(ctx.dir)
    _cortex_group(ctx.dir)
    group = "--s s --s u --hemi lh"
    to = "--o out.mgh --tmpdir w --nolog"
    own = {"FREESURFER_HOME": "h", "SUBJECTS_DIR": ".", "TZ": "UTC"}
    with mock.patch.dict(os.environ, own):
        found = _fs_lines(ctx, "mris_preproc", [
        f"{group} --meas thickness --o out.mgh --tmpdir w --log out.log", f"{group} --meas area --etiv --mean --fwhm 9 {to}", "--f list --hemi lh --area white --std --no-cortex-only --o out.nii --tmpdir w --nolog", f"!--fsgd group --hemi lh --label codes.mgh --paired-diff-norm1 {to}",
        f"--qdec table --hemi lh --meas thickness --xhemi --paired-diff --niters 2 {to}", f"--iv mov.mgh start.dat --iv mov.mgh u.dat --hemi lh --projfrac-avg 0 1 0.5 --fwhm-src 6 {to}", f"!--iv mov.mgh start.dat --hemi lh --projfrac 0.5 --no-mask-non-cortex {to}", f"{group} --cache-in made --paired-diff-norm --no-prune {to}",
        f"{group} --is s/surf/lh.made.mgh --is v.none --hemi lh {to}", f"{group} --is s/surf/lh.made.mgh --is u/surf/lh.made.mgh --trghemi lh --surfreg white --o out.mgh --tmpdir own --nolog", f"{group} --meas area --dontrun --cache-out k --cache-out-only w --mgz --nolog",
        "", "--version", "--s", "--foo", "--hemi lh", group, f"{group} {to}", f"{group} --meas none {to}", f"{group} --meas area --mean --std {to}", f"{group} --meas thickness --surfreg none {to}", f"!{group} --tal-xyz white {to}",
    ], f"{_CORTEX_HIDDEN}|#@#|-r|setenv ")  # fmt: skip
    assert [p.name for p in (ctx.dir / "own").iterdir()] == ["mine"]  # (FS-2396: the user's own)
    return found


def _cortex_labels(folder: Path) -> None:
    """Beside :func:`_cortex`'s subject: two labels, one with places of no vertex, regions one of which no vertex has, a segmentation of
    the head (``h/seg.mgh``; ``h/odd.mgh`` with a label the colour table lacks), the ribbon, defects, a colour table."""
    (folder / "h").mkdir()
    white = (folder / "s/surf/lh.white").read_bytes()
    begin = white.index(b"\n\n") + 2
    count = struct.unpack(">i", white[begin : begin + 4])[0]
    at = np.frombuffer(white, ">f4", 3 * count, begin + 8).reshape(-1, 3)

    def label(name: str, vertex: np.ndarray, place: np.ndarray, space: str = "TkReg") -> None:
        rows = [f"{v} {x:g} {y:g} {z:g} {k % 5}\n" for k, (v, (x, y, z)) in enumerate(zip(vertex, place, strict=True))]  # fmt: skip
        text = f"#!ascii label , from subject s vox2ras={space}\n{len(rows)}\n{''.join(rows)}"
        (folder / name).write_bytes(text.encode())

    up, front = np.flatnonzero(at[:, 2] > 2), np.flatnonzero(at[:, 1] > 1)
    label("h/up.label", up, at[up])
    label("h/front.label", front, at[front])
    label("h/scanner.label", up, at[up], "scanner")
    places = np.arange(900).reshape(-1, 3) * 7919 % 353 / 8 - 22
    label("h/places.label", np.full(300, -1), places)
    names = b"".join(struct.pack(">2i", k, 2) + b"r\0" + struct.pack(">4i", k, 9, k, 0) for k in range(4))  # fmt: skip
    regions = b"".join(struct.pack(">2i", v, (3 if at[v, 2] > 0 else 1) * 65537 + 9 * 256) for v in range(count))  # fmt: skip
    table = struct.pack(">4i", 1, -2, 4, 2) + b"c\0" + struct.pack(">i", 4) + names
    (folder / "s/label/lh.gaps.annot").write_bytes(struct.pack(">i", count) + regions + table)

    def head(n: int, size: int, parts: tuple[int, ...]) -> np.ndarray:
        # (twice the places in mm, so that they are whole)
        x, y, z = np.meshgrid(*[size * (2 * np.arange(n) - n)] * 3, indexing="ij")
        far = [abs(-x + away) + abs(y) + abs(z) for away in (28, -28)]
        side = [np.select([f < 6, f < 18, f < 28], parts[k::2], 0) for k, f in enumerate(far)]
        return np.where(far[0] < far[1], side[0], side[1]).astype(np.int32)

    _fs_grid(folder / "h/seg.mgh", head(20, 3, (4, 77, 2, 41, 3, 42)), 1, 3.0)
    _fs_grid(folder / "h/odd.mgh", head(20, 3, (4, 99, 2, 41, 3, 42)), 1, 3.0)
    _fs_grid(folder / "h/coarse.mgh", np.zeros((6, 6, 6), np.int32), 1, 11.0)
    _fs_grid(folder / "s/mri/ribbon.mgz", head(24, 2, (2, 41, 2, 41, 3, 42)), 1, 2.0)
    ribbon = folder / "s/mri/ribbon.mgz"
    ribbon.write_bytes(gzip.compress(ribbon.read_bytes(), mtime=0))
    numbers = np.where(np.arange(count) % 61 < 7, np.arange(count) // 61 % 4, 0)
    _fs_grid(folder / "h/d.mgh", numbers.astype(np.int32)[:, None, None], 1, 1.0)
    kinds = {0: "Unknown", 2: "Left-WM", 3: "Left-Cortex", 4: "Left-Ventricle", 41: "Right-WM", 42: "Right-Cortex", 77: "WM-hypo"}  # fmt: skip
    rows = "".join(f"{k} {name} {k} {255 - k} 9 0\n" for k, name in kinds.items())
    (folder / "h/FreeSurferColorLUT.txt").write_bytes(rows.encode())


@case("cli.freesurfer.mri_label2vol", covers=("cli:freesurfer mri_label2vol",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_label2vol``: labels by their places and along the normals, thresholds, counts and parts, other coordinates, an
    annotation, a segmentation by the most voxels, finer, by tissue and by its parts, the ribbon filled, defects, messages."""
    _cortex(ctx.dir)
    _cortex_labels(ctx.dir)
    to = "--temp mov.mgh --o out.mgh"
    side, seg = "--subject s --hemi lh", f"--seg h/seg.mgh {to} --regheader h/seg.mgh"
    both, every = (
        "--label h/up.label --label h/front.label",
        "--hits out.h.mgh --label-stat out.s.mgh",
    )
    fill = f"--fill-ribbon --identity --o out.mgz {side}"
    own = {"FREESURFER_HOME": "h", "SUBJECTS_DIR": ".", "FREESURFER_SEED": "7"}
    with mock.patch.dict(os.environ, own):
        return _fs_lines(ctx, "mri_label2vol", [
        f"{both} {to} --identity {every} --offset 7", f"--label h/places.label {to} --reg start.dat --fillthresh 0.05 --labvoxvol 0.7 --stat-thresh 1 {every}", f"{both} {to} --reg start.dat {side} --proj frac 0 1 0.1 --fillthresh 0.2 --pvf out.p.mgh", f"!--label h/up.label {to} --identity --invertmtx {side} --proj abs -1 2 0.75 --pvf out.p.mgh",
        f"--label h/scanner.label --tkr-template s/mri/orig.mgz {to} --regheader s/mri/orig.mgz", f"--annot s/label/lh.gaps.annot {to} --reg start.dat {side} --proj frac 0 1 0.25 --hits out.h.mgh", f"{seg} --hits out.h.mgh --pvf out.p.mgh", f"{seg} --upsample 2 --fillthresh 0.6 --ttype",
        "--seg h/seg.mgh --temp s/mri/orig.mgz --o out.mgh --reg start.dat", f"--new-aseg2vol {seg} --resmm 1", f"--new-aseg2vol {seg} --resmm 0.9 --ttype+head", f"!--new-aseg2vol {seg} --resmm -0.4 --ttype", f"{both} {fill} --label-stat out.s.mgh", f"--annot s/label/lh.gaps.annot {fill}", f"!--annot s/label/lh.gaps.annot {fill}",
        "--defects s/surf/lh.white h/d.mgh s/mri/orig.mgz 1000 0 out.mgh", "!--defects s/surf/lh.white h/d.mgh h/seg.mgh 60 1 out.mgh h/up.label", "", "--version", "--label", "--foo", to, f"--label none.label {to} --identity", f"--label h/places.label {to} --identity {side} --proj abs 0 1 1",
        "--new-aseg2vol --seg h/odd.mgh --temp h/coarse.mgh --reg start.dat --o out.mgh --resmm 1 --ttype", f"--label h/up.label {to} --identity --offset 2147483647",
    ], r"MRIseg2SegPVF\(\): (?:Initilizing|done)")  # fmt: skip


def _cortex_clusters(folder: Path) -> None:
    """Beside :func:`_cortex`'s subject: its transform to Talairach space, maps of hills and hollows (``map.mgh``, two frames), of many small
    clusters (``many.mgh``) and of one vertex (``lone.mgh``), a mask, a map of the smoothness, files of simulations."""
    white = (folder / "s/surf/lh.white").read_bytes()
    begin = white.index(b"\n\n") + 2
    count = struct.unpack(">i", white[begin : begin + 4])[0]
    at = np.frombuffer(white, ">f4", 3 * count, begin + 8).reshape(-1, 3).astype(np.float32)
    v = np.arange(count)

    def save(name: str, *frames: np.ndarray) -> None:
        axes = (1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
        head = struct.pack(">7ih15f", 1, count, 1, 1, len(frames), 3, 0, 1, *axes)
        body = b"".join(np.asarray(f, ">f4").tobytes() for f in frames)
        (folder / name).write_bytes(head.ljust(284, b"\0") + body + bytes(20))

    hills = v * 7919 % 5 / 16
    for x, y, z, top in ((-14, 0, 8, 5), (-20, 2, 0, -4), (-8, -3, 0, 3.5), (-14, -7, -2, -2.75)):
        far = np.maximum(abs(top) - np.abs(at - (x, y, z)).sum(1) / 2, 0)
        hills = hills + np.sign(top) * far
    save("map.mgh", hills, hills[::-1])
    save("many.mgh", v * 7919 % 97 / 16 - 3)
    save("lone.mgh", np.where(v == 40, 3, 0))
    save("mask.mgh", np.where(at[:, 1] > 0, 1, -0.75))
    save("wide.mgh", v * 31 % 7 + 2)
    (folder / "s/mri/transforms").mkdir()
    rows = "1.125 0 0 2\n0 0.875 0.0625 -5\n0 0 1.25 3.5;\n"
    (folder / "s/mri/transforms/talairach.xfm").write_bytes(f"MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n{rows}".encode())  # fmt: skip
    for name, seed, n, sign in (("a", 7, 40, 0), ("b", 8, 25, 0), ("neg", 9, 30, -1), ("small", 10, 20, 0)):  # fmt: skip
        k = np.arange(n) * 7919 * seed
        sizes = k % 353 / 128 if name == "small" else k % 4099 / 8
        text = f"# simtype null-z\n# anattype surface  s lh\n# contrast    osgm\n# seed        {seed}\n# thresh      1.5\n# threshsign  {sign}\n# searchspace 1868.25\n# nullfwhm    5\n# varfwhm     0\n# nrepetitions {n}\n# nreps       -1\n"
        text += "".join(f"{i} {i % 9} {a} {(-1) ** i * (b % 64 + 16) / 16} 3.5\n" for i, (a, b) in enumerate(zip(sizes, k // 7, strict=True)))  # fmt: skip
        (folder / f"{name}.csd").write_bytes(text.encode())


def _smooth_series(folder: Path) -> None:
    """A series of ten small volumes (``f.mgh``, whole numbers over eight; ``b.mgh``, bytes), a frame of it, one with values that are no
    numbers, masks of two voxel sizes and of two frames, regressors."""
    rng = np.random.default_rng(29)
    v = rng.integers(0, 64, (9, 8, 7, 10)).astype(np.float32)
    for axis in range(3):
        v = v + np.roll(v, 1, axis)
    x, y, z = np.meshgrid(np.arange(9), np.arange(8), np.arange(7), indexing="ij")
    block = (x > 0) & (y > 0) & (z > 0) & (x < 8) & (y < 7) & (z < 6)
    f = (
        v / 8
        + np.where(block, 100, 5)[..., None]
        + block[..., None] * np.arange(10, dtype=np.float32)
    )

    def save(
        name: str, data: np.ndarray, kind: int, sizes: tuple[float, ...] = (3, 2.5, 4)
    ) -> None:
        frames = data.shape[3] if data.ndim > 3 else 1
        head = struct.pack(">7ih15f", 1, *data.shape[:3], frames, kind, 0, 1, *sizes, -1, 0, 0, 0, 1, 0, 0, 0, 1, 1, 2, 3)  # fmt: skip
        big = data.astype({0: ">u1", 3: ">f4"}[kind]).tobytes(order="F")
        end = struct.pack(">5f", 2000, 0, 0, 0, 0)
        (folder / name).write_bytes(head.ljust(284, b"\0") + big + end)

    save("f.mgh", f, 3)
    save("b.mgh", f, 0)
    save("one.mgh", f[..., 0], 3)
    odd = f.copy()
    odd[4, 4, 4, 0], odd[5, 2, 3, 1], odd[5, 5, 2, 2] = np.inf, np.nan, -np.inf
    save("odd.mgh", odd, 3)
    mask = (x > 0) & (y > 0) & (rng.integers(0, 40, x.shape) > 0)
    save("m.mgh", mask, 0)
    save("m2.mgh", mask, 0, (2, 2, 2))
    save("two.mgh", np.stack([mask, block], -1), 3)
    t = np.arange(10) - 4.5
    head = struct.pack("<5i", 0, 10, 3, 0, 2)
    (folder / "x.mat").write_bytes(head + b"X\0" + np.stack([t * 0 + 1, t, t * t]).astype("<f8").tobytes())  # fmt: skip


@case("cli.freesurfer.mri_fwhm", covers=("cli:freesurfer mri_fwhm",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_fwhm``: a series measured with every map and report, its trend and regressors, smoothed within masks, along an axis,
    by two Gaussians, over the frames, to a width, the median by both its ways, the motion blurs, noise, the soap bubble, messages."""
    _smooth_series(ctx.dir)
    m, to = "--i f.mgh --mask m.mgh", "--o out.mgh"
    maps = "--ar1 out.a.mgh --ar1red out.r.mgh --fwhmvol out.v.mgh --fwhmvolmn out.vm --fwhmdat out.fd --dat out.d --sum out.s"
    return _fs_lines(ctx, "mri_fwhm", [
        f"{m} --detrend 2 {maps} --ar2 --arN 2 out.n.mgh", f"--i f.mgh --X x.mat --fwhm 4 --save-detrended --sum out.s {to}", f"--i b.mgh --auto-mask 0.5 --nerode 1 --out-mask out.m.mgh --fwhmc 3 --fwhms 5 --g2c 0.5 6 --sum out.s {to}",
        f"{m} --to-fwhm 9 --to-fwhm-tol 0.25 --to-fwhm-file out.t --save-unmasked --sum out.s {to}", f"--i b.mgh --so --median 3 {to}", f"!--i b.mgh --so --median 3 {to}", f"--i one.mgh --so --median 7 {to}", f"!--i one.mgh --so --median 2 {to}",
        f"--i one.mgh --so --mb-rad 3 20 --mb-tan 2 5 --inorm {to}", f"!--i one.mgh --so --mb-rad 5 -40 --mb-tan 2 5 {to}", f"{m} --mb-tan 3 2 --dat out.d {to}", f"!{m} --mb-tan 3 2 --dat out.d {to}", "--i f.mgh --fwhmf 3000 --tr 1500 --sqr --sum2 out.q",
        f"--i f.mgh --synth --seed 5 --fwhm 4 --sum out.s {to}", "!--i f.mgh --synth --seed 5 --dat out.d", f"--i odd.mgh --mask two.mgh --fwhm 4 {maps} {to}", f"!--i odd.mgh --mask two.mgh --fwhm 4 --arN 3 out.n.mgh --sum out.s {to}", f"--i f.mgh --mask m2.mgh --gstd 2 --mask-inv {to}",
        f"!--i f.mgh --mask m2.mgh --gstd 2 --mask-inv {to}", "--soap one.mgh m.mgh 5 out.mgh", "--i one.mgh --so --ar2", "!--i f.mgh --fwhm 3 --fwhmdat none/x",
        "", "--version", "--sum", "--foo", "--i none.mgh", "--i one.mgh", "--g2 2 3", "--detrend 3", f"{m} --to-fwhm 2", "--i one.mgh --so --fwhm 4", f"--i one.mgh --so --median 4 {to}", f"{m} --auto-mask 1", "--i f.mgh --dat none/x",
    ], "FREESURFER_HOME |cwd |cmdline |timestamp |sysname |hostname |machine |user ")  # fmt: skip


@case("cli.freesurfer.mri_surfcluster", covers=("cli:freesurfer mri_surfcluster",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_surfcluster``: clusters by a threshold and by a false discovery rate, of either sign, within a label or a mask, with
    the probabilities of simulations and of random fields, corrected and pruned, a surface of its own, every map, label and annotation, messages."""
    _cortex(ctx.dir)
    _cortex_clusters(ctx.dir)
    on, to = "--in map.mgh --subject s --hemi lh", "--sum out.sum"
    maps = "--o out.o.mgh --ocn out.n.mgh --cwsig out.p.mgh --olab ./out --oannot ./out.annot --pointset out.s"
    own = {"FREESURFER_HOME": ".", "SUBJECTS_DIR": ".", "FREESURFER_SEED": "7"}
    with mock.patch.dict(os.environ, own):
        return _fs_lines(ctx, "mri_surfcluster", [
        f"{on} --thmin 1.5 {to} --annot aparc --maxareafile out.a", f"{on} --csd a.csd {to} {maps} --maxcwpval out.c", f"!{on} --csd a.csd --csd b.csd --csd-out out.c --csdpdf out.d --bonferroni 2 --cwpvalthresh 0.98 --vwsig out.v.mgh --vwsigmax out.w {to} {maps}",
        f"{on} --csd neg.csd --frame 1 --csdpdf out.d --vwsig out.v.mgh --centroid {to}", f"{on} --thmin 1 --fwhm 6 --mask mask.mgh --mask-thresh 0.9 --mask-inv {to} --o out.o.w --ocn out.n.w", f"--in many.mgh --subject s --hemi lh --thmin 2 --fwhm 2 --fwhm-map wide.mgh {to} --ocn out.n.mgh",
        f"!--in many.mgh --subject s --hemi lh --thmin 2 --fwhm 2 --fwhm-map wide.mgh --cwpvalthresh 0.9 {to} --ocn out.n.mgh", f"{on} --fdr 0.1 --sign neg --minarea 10 --nofixmni --sig2p-max --bonferroni-max 3 {to}", f"{on} --thmin 0.5 --thmax 3 --nclusters-max 2 --cortex --clabelinv {to} --ocn out.n.mgh",
        f"{on} --thmin 1.5 --no-fix-vertex-area --use-avg-vertex-area {to}", f"--in map.mgh --surfpath s/surf/lh.white --thmin 1.5 {to}", f"!--in map.mgh --surfpath s/surf/lh.white --thmin 1.5 {to} --olab ./out --ocn out.n.mgh", f"{on} --csd small.csd {to}", f"!{on} --csd small.csd {to}",
        f"--in lone.mgh --subject s --hemi lh --csd a.csd --maxcwpval out.c {to}", f"--in s/surf/lh.thickness --subject s --hemi lh --thmin 3 --mask mask.mgh --mask-sign neg {to}",
        "", "--version", "--sum", "--foo", "--in x", on, f"{on} --thmin 1 --cwsig out.p.mgh", f"{on} --thmin 0.2 --fwhm 6", "--csd a.csd --csd neg.csd", f"{on} --thmin 1 --clabel none", f"{on} --thmin 1 --o none/x.mgh", f"{on} --csd a.csd --pointset none/x", f"!{on} --csd a.csd --maxcwpval none/x",
    ], "# (?:CreationTime|cmdline|cwd|sysname |hostname |machine )")  # fmt: skip


@case(
    "py.freesurfer.cortex",
    covers=(
        "lx.freesurfer.mri_segreg", "lx.freesurfer.bbregister", "lx.freesurfer.tkregister2_cmdl", "lx.freesurfer.mri_vol2surf",
        "lx.freesurfer.mri_surf2surf", "lx.freesurfer.mri_label2vol", "lx.freesurfer.mris_preproc",
        "lx.freesurfer.mri_surfcluster", "lx.freesurfer.mri_fwhm",
    ),
)  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer``'s functions that register a volume to the cortex: a volume in memory, on two threads, the registrations."""
    _cortex(ctx.dir)
    mov = (ctx.dir / "mov.mgh").read_bytes()
    shape = struct.unpack(">3i", mov[4:16])
    data = np.frombuffer(mov, ">f4", int(np.prod(shape)), 284).reshape(shape, order="F")
    affine = np.diag([-3.0, 3, 3, 1])
    affine[:3, 3] = -affine[:3, :3] @ (np.array(shape) / 2)
    volume = (np.asarray(data, np.float32), affine)
    quick: dict[str, Any] = {"nmax": 1, "tol": 1e-3, "tol1d": 1e-2}
    more: dict[str, Any] = {"subjects_dir": ctx.dir, "n_threads": 2, "implementation": "clean-room"}
    one = lx.freesurfer.mri_segreg(volume, regheader="s", brute=(-1, 1, 1), **quick, **more)
    whole = lx.freesurfer.bbregister(volume, "s", t2=True, init_header=True, **quick, **more)
    turned = lx.freesurfer.tkregister2_cmdl(
        volume, subject="s", regheader=True, rotate=(1, 2, 3), fsl_matrix=True, **more
    )
    values = lx.freesurfer.mri_vol2surf(
        volume,
        "lh",
        regheader="s",
        interp="trilinear",
        projfrac_avg=(0, 1, 0.25),
        cortex=True,
        **more,
    )
    white = (ctx.dir / "s/surf/lh.white").read_bytes()
    (ctx.dir / "s/surf/lh.sphere.reg").write_bytes(white)
    smooth = lx.freesurfer.mri_surf2surf(
        subject="s", hemisphere="lh", sval=values.output, nsmooth_out=2, cortex=True, **more
    )
    label = ctx.dir / "s/label/lh.cortex.label"
    filled = lx.freesurfer.mri_label2vol(
        volume,
        labels=[label],
        regheader=[ctx.dir / "s/mri/orig.mgz"],
        proj=("frac", 0, 1, 0.25),
        fillthresh=0.1,
        subject="s",
        hemisphere="lh",
        hits=True,
        **more,
    )
    _cortex_group(ctx.dir)
    group = lx.freesurfer.mris_preproc(
        ["s", "u"], hemisphere="lh", meas="thickness", fwhm=5, **more
    )
    _cortex_clusters(ctx.dir)
    clusters = lx.freesurfer.mri_surfcluster(
        values.output, subject="s", hemisphere="lh", thmin=100, ocn=True, **more
    )
    rows = [r.split() for r in clusters.output.splitlines() if not r.startswith("#")]
    _smooth_series(ctx.dir)
    measured = lx.freesurfer.mri_fwhm(
        ctx.dir / "f.mgh", mask=ctx.dir / "m.mgh", fwhm=4, detrend=1, dat=True, ar1=True, output=True, n_threads=2, implementation="clean-room"
    )  # fmt: skip
    return {
        "mri_fwhm": measured.output.data,
        "mri_fwhm width": np.array(measured.dat.split(), float),
        "mri_fwhm ar1": measured.ar1.data,
        "mri_surfcluster": np.array(rows, float),
        "mri_surfcluster numbers": clusters.ocn,
        "mris_preproc": group.output,
        "mri_label2vol": filled.output.data,
        "mri_label2vol hits": filled.hits.data,
        "mri_surf2surf": smooth.output,
        "mri_vol2surf": values.output,
        "mri_segreg": one.output.matrix,
        "bbregister": whole.output.matrix,
        "tkregister2_cmdl": turned.output.matrix,
        "fsl": turned.fsl_matrix,
    }


def _fs_grid(path: Path, data: np.ndarray, kind: int, size: float) -> None:
    """``data`` as an MGH file of coronal slices around the origin, voxels of ``size`` mm."""
    head = struct.pack(">7ih15f", 1, *data.shape, 1, kind, 0, 1, *(size,) * 3, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)  # fmt: skip
    big = data.astype(data.dtype.newbyteorder(">")).tobytes(order="F")
    path.write_bytes(head.ljust(284, b"\0") + big)


def _halves(folder: Path) -> None:
    """White matter of two halves joined by a bridge, a brainstem below (``wm.mgh``, 2 mm), its labels
    (``aseg.mgh``), the same edited by hand (``edited.mgh``), a transform (``t.lta``), a colour table and points."""
    rng = np.random.default_rng(31)
    x, y, z = np.meshgrid(*[np.arange(32)] * 3, indexing="ij")
    inside = lambda *ends: np.logical_and.reduce([(v >= a) & (v < b) for v, (a, b) in zip((x, y, z), ends, strict=True)])  # noqa: E731  # fmt: skip
    halves = inside((3, 13), (4, 22), (5, 27)) | inside((19, 29), (4, 22), (5, 27))
    bridge = inside((13, 19), (8, 13), (7, 25))
    stem = inside((13, 19), (17, 30), (12, 22)) | inside((11, 21), (23, 30), (12, 22))
    shell = inside((2, 14), (3, 23), (4, 28)) | inside((18, 30), (3, 23), (4, 28))
    labels = np.where(shell, np.where(x < 16, 42, 3), 0)
    labels = np.where(stem, 16, labels)
    labels = np.where(halves | bridge, np.where(x < 16, 41, 2), labels)
    labels = np.where(bridge & (abs(2 * x - 31) < 6), 251 + z // 7, labels)
    draw = rng.integers(0, 400, x.shape)
    for k, label in enumerate((4, 43, 77, 25, 24, 0)):
        labels = np.where((labels > 0) & (draw == k), label, labels)
    white = np.where(halves | bridge | stem, rng.integers(90, 125, x.shape), 0)
    draw = rng.integers(0, 300, x.shape)
    for k, value in enumerate((0, 0, 255, 1, 230, 210, 215, 3)):
        white = np.where((white > 0) & (draw == k), value, white)
    _fs_grid(folder / "wm.mgh", white.astype(np.uint8), 0, 2)
    _fs_grid(folder / "edited.mgh", np.where(draw == 20, 9, white).astype(np.uint8), 0, 2)
    _fs_grid(folder / "aseg.mgh", labels.astype(np.int32), 1, 2)
    # (two halves, and a loop above one that meets it again by a corner alone: FS-1297)
    touch = inside((4, 15), (6, 16), (6, 26)) | inside((17, 28), (6, 16), (6, 26)) | inside((13, 19), (9, 12), (8, 24)) | inside((12, 20), (14, 28), (12, 20))  # fmt: skip
    touch |= inside((28, 29), (16, 17), (26, 28)) | inside((28, 29), (14, 16), (27, 28)) | inside((27, 28), (14, 15), (26, 28))  # fmt: skip
    _fs_grid(folder / "touch.mgh", (110 * touch).astype(np.uint8), 0, 2)
    grid = "valid = 1\nfilename = x.mgz\nvolume = 32 32 32\nvoxelsize = 2 2 2\nxras   = -1 0 0\nyras   = 0 0 -1\nzras   = 0 1 0\ncras   = 0 0 0\n"
    rows = "1 0.03125 0 1.5\n-0.03125 1 0.0625 -2\n0 -0.0625 1 1\n0 0 0 1\n"
    head = "type      = 1\nnxforms   = 1\nmean      = 0 0 0\nsigma     = 1\n1 4 4\n"
    text = head + rows + "".join(f"{end} volume info\n{grid}" for end in ("src", "dst"))
    (folder / "t.lta").write_text(text, newline="\n")
    (folder / "colours.txt").write_text("0 Unknown 0 0 0 0\n127 Right 0 225 0 0\n255 Left 245 245 245 0\n", newline="\n")  # fmt: skip
    (folder / "points.dat").write_text("1 2 1\n-2 10 3\n0 -3 -2\ninfo\nnumpoints 3\nuseRealRAS 0\n", newline="\n")  # fmt: skip


def _convert_inputs(folder: Path) -> None:
    """Of the volume ``float.mgh``: a turned and sheared transform between scanner coordinates, a morph that
    moves its corners, and a list of frames."""
    grid = "valid = 1\nfilename = x.mgz\nvolume = 14 12 10\nvoxelsize = 1 1.5 2\nxras   = -1 0 0\nyras   = 0 0 -1\nzras   = 0 1 0\ncras   = 1 -2 3\n"
    rows = "1 0.125 0 1.5\n-0.125 1 0.0625 -2\n0 -0.0625 1 1\n0 0 0 1\n"
    head = "type      = 1\nnxforms   = 1\nmean      = 0 0 0\nsigma     = 1\n1 4 4\n"
    ends = "".join(f"{end} volume info\n{grid}" for end in ("src", "dst"))
    (folder / "t.lta").write_text(head + rows + ends, newline="\n")
    nodes = np.zeros((7, 6, 5), [("p", ">f4", 6), ("node", ">i4", 3)])
    i, j, k = np.indices((7, 6, 5))
    place = np.stack([i, j, k], axis=-1)
    pulled = np.stack([(i * 3 + j) % 7, (j * 5 + k) % 7, (k * 3 + i) % 7], axis=-1) - 3
    nodes["p"][..., :3] = place * 2
    nodes["p"][..., 3:] = place * 2 + pulled / 8
    nodes["node"] = place
    geometry = struct.pack(">4i3f", 1, 14, 12, 10, 1, 1.5, 2)
    geometry += struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 1, -2, 3)
    tags = struct.pack(">i", 10) + 2 * (geometry + b"float.mgh".ljust(512, b"\0"))
    morph = struct.pack(">f4if", 1, 7, 6, 5, 2, 0) + nodes.tobytes() + tags
    (folder / "t.m3z").write_bytes(gzip.compress(morph, 6, mtime=0))


@case("cli.freesurfer.mri_convert", covers=("cli:freesurfer mri_convert",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_convert``: the grids (recon-all's conform, another volume's, sizes and
    orientations given), transforms of each kind and a morph by every interpolation, types with and without
    scaling, frames chosen, averaged and split, the filters, what is written, the reports, the defects
    FS-1743 to FS-1745, messages."""
    _convert_inputs(ctx.dir)
    return _fs_lines(ctx, "mri_convert", [
        "float.mgh --conform_size 6 out.mgh", "frames.mgz -cm out.mgz", "float.mgh out.nii.gz", "frames.mgz out.img", "seg.mgh out.mgh -odt uchar", "float.mgh out.mgh -odt short --no_scale 1", "float.mgh out.mgh -odt uchar --out_data_type int",
        "float.mgh out.mgh --like other.mgh -rt cubic", "frames.mgz out.mgh --like other.mgh", "!frames.mgz out.mgh --like other.mgh", "seg.mgh out.mgh --like other.mgh -rt nearest -odt int", "seg.mgh out.mgh -rl other.mgh -rt vote", "float.mgh out.mgh -rl other.mgh -rt weighted", "float.mgh out.mgh --like other.mgh -ic 4 0 0", "!float.mgh out.mgh --like other.mgh -ic 4 0 0",
        "float.mgh out.mgh -at t.lta", "float.mgh out.mgh -ait t.lta -rt nearest", "float.mgh out.mgh -at t.xfm -rt cubic", "float.mgh out.mgh -at t.m3z", "seg.mgh out.mgh -at t.m3z -rt nearest", "float.mgh out.mgh -at t.lta --like other.mgh -odt float",
        "float.mgh out.mgh --out_orientation RAS", "float.mgh out.mgh -oni 9 -onj 8 -onk 7 -oc 1 2 3 -vs 2 2 2", "float.mgh out.mgh -ds 2 2 2", "!float.mgh out.mgh -ds 3 5 3", "float.mgh out.mgh --upsample 2", "float.mgh out.mgh --crop 6 5 4 --cropsize 7 6 5", "float.mgh out.mgh --slice-crop 2 7", "float.mgh out.mgh --slice-reverse", "float.mgh out.mgh --left-right-mirror lh",
        "frames.mgz out.mgh -f 1", "frames.mgz out.mgh --mid-frame", "frames.mgz out.mgh -zgez", "frames.mgz out.mgh --fsubsample 0 1 -1", "frames.mgz --split out.mgh", "float.mgh out.mgh --fwhm 3", "mask.mgz out.mgh --fwhm 2", "seg.mgh out.mgh --dil-seg 1", "seg.mgh out.mgh --erode-seg 1", "float.mgh out.mgh --reduce 1", "float.mgh out.mgh -sc 2 -osc 0.5", "float.mgh out.mgh -ut 40",
        "float.mgh out.txt --ascii", "float.mgh out.txt --ascii+crsf", "frames.mgz out.txt --ascii-fcol", "float.mgh -ro", "float.mgh -oi", "float.mgh -it mgh -is -oi out.mgh", "float.mgh -it mgh -ot nii out.nii", "", "--foo", "float.mgh", "none.mgh out.mgh", "float.mgh out.mgh -rt foo", "float.mgh out.mgh --like none.mgh", "float.mgh no/out.mgh", "float.mgh out.mgh -odt",
    ])  # fmt: skip


@case("py.freesurfer.mri_convert", covers=("lx.freesurfer.mri_convert",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_convert`` of files (through a transform, on another volume's grid) and of an image in
    memory (larger voxels, another type)."""
    _fs_inputs(ctx.dir)
    _convert_inputs(ctx.dir)
    grid = np.arange(8 * 9 * 10, dtype=np.float32).reshape(8, 9, 10) % 89
    affine = np.array([[-2.0, 0, 0, 9], [0, 0, 1.5, -8], [0, -1, 0, 7], [0, 0, 0, 1]])
    moved = lx.freesurfer.mri_convert(ctx.dir / "float.mgh", apply_transform=ctx.dir / "t.lta", n_threads=2)  # fmt: skip
    labels = lx.freesurfer.mri_convert(ctx.dir / "seg.mgh", reslice_like=ctx.dir / "other.mgh", resample_type="nearest")  # fmt: skip
    memory = lx.freesurfer.mri_convert((grid, affine), voxsize=(3, 2, 2.5), out_data_type="short", no_scale=1)  # fmt: skip
    images = {"moved": moved.output, "labels": labels.output, "memory": memory.output}
    return {
        f"{k} {what}": getattr(v, what) for k, v in images.items() for what in ("data", "affine")
    }


@case("cli.freesurfer.mri_fill", covers=("cli:freesurfer mri_fill",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_fill``: recon-all's call, one side alone, the edits made again; without a
    segmentation, the planes searched and given; one side's fill, the points' lines, messages."""
    _halves(ctx.dir)
    seg = "-segmentation aseg.mgh"
    return _fs_lines(ctx, "mri_fill", [
        f"-a out.log -L out.txt -xform t.lta {seg} -ctab colours.txt wm.mgh out.mgh", f"{seg} -lhonly wm.mgh out.mgh", f"!{seg} -rhonly -rval 90 wm.mgh out.mgh", f"{seg} -auto-man wm.mgh edited.mgh out.edits wm.mgh out.mgh",
        "wm.mgh out.mgh", "-C 0 0 12 -P 0 0 -20 -T 2 -rval 100 wm.mgh out.mgh", "-xform t.lta -ccmask wm.mgh out.mgh", "-lhonly wm.mgh out.mgh", "-C 0 0 11 -P 0 0 -20 touch.mgh out.mgh", "!-C 0 0 11 -P 0 0 -20 touch.mgh out.mgh", "!-lhonly wm.mgh out.mgh", "-fillonly -rhv 8 12 16 wm.mgh out.mgh", "-findrhv -fillonly wm.mgh out.mgh", "-pointset wm.mgh out.mgh points.dat", f"{seg} -topofix wm.mgh wm.mgh out.mgh",
        "", "-foo", "-T", "!-T", "none.mgh out.mgh", f"{seg} -CV 40 1 1 wm.mgh out.mgh", f"{seg} wm.mgh no/out.mgh", f"!{seg} wm.mgh no/out.mgh",
    ])  # fmt: skip


@case("py.freesurfer.mri_fill", covers=("lx.freesurfer.mri_fill",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_fill`` of files and of images in memory, on one thread and on three."""
    _halves(ctx.dir)
    log = ctx.dir / "said.log"
    file = lx.freesurfer.mri_fill(ctx.dir / "wm.mgh", segmentation=ctx.dir / "aseg.mgh", transform=ctx.dir / "t.lta", planes_file=log, n_threads=3)  # fmt: skip
    given = lx.freesurfer.mri_fill((np.where(file.data > 0, 100, 0).astype(np.uint8), file.affine), corpus_callosum=(0, 0, 12), pons=(0, 0, -20), left_value=200)  # fmt: skip
    said = np.frombuffer(log.read_bytes().replace(b"\r\n", b"\n"), np.uint8)
    return {"file": file.data, "given": given.data, "said": said}


def _midline(folder: Path) -> None:
    """A subject ``s`` of two hemispheres with a callosum and a fornix between them: its segmentation, its
    intensities, its white matter and a transform. (Larger than the other cases' volumes, 140 columns: FreeSurfer
    puts the callosum at voxel 128.)"""
    size = (140, 136, 138)
    x, y, z = np.meshgrid(*[np.arange(n) for n in size], indexing="ij", sparse=True)
    x, y, z = x - 70, y - 70 + (x // 16), z - 69
    mix = (x * 7 + y * 5 + z * 3) % 11
    brain = (abs(x) < 22) & (4 * y**2 + 3 * z**2 < 4096)
    white = (abs(x) >= 3) & (abs(x) < 18) & (4 * y**2 + 3 * z**2 < 2700)
    top = z**2 // 60 - 8
    callosum = (abs(x) < 8) & (y >= top) & (y < top + 8) & (abs(z) < 23)
    fornix = (abs(x) < 3) & (abs(z + 2) < 3) & (y > -4) & (y < 13)
    inside = white | callosum | fornix
    left = x + np.where(callosum | fornix, mix % 3 - 1, 0) > 0
    labels = np.where(inside, np.where(left, 2, 41), np.where(brain, np.where(left, 3, 42), 0))
    labels = np.where(inside & (mix + z == 9), 4, labels)
    norm = np.where(inside, 100 + mix, np.where(brain, 60 + mix, mix))
    norm = np.where((x * 3 + y * 11 + z * 17) % 97 == 5, 30, norm)
    mri = folder / "s" / "mri"
    (mri / "transforms").mkdir(parents=True, exist_ok=True)
    _fs_grid(mri / "aseg.mgz", labels.astype(np.uint8), 0, 1)
    _fs_grid(mri / "norm.mgz", norm.astype(np.uint8), 0, 1)
    head = bytearray(352)
    struct.pack_into("<i", head, 0, 348)
    struct.pack_into("<8h", head, 40, 3, *size, 1, 1, 1, 1)
    struct.pack_into("<3h8f3f", head, 70, 2, 8, 0, 1, 1, 1, 1, 0, 0, 0, 0, 352, 1, 0)
    rows = (-1, 0, 0, 70, 0, 0, 1, -69, 0, -1, 0, 68)
    struct.pack_into("<h", head, 254, 1)
    struct.pack_into("<12f16s4s", head, 280, *rows, b"", b"n+1")
    wm = np.where(inside, 100 + mix, 0).astype(np.uint8)
    (mri / "wm").write_bytes(bytes(head) + wm.tobytes(order="F"))
    rows_of = "1 0.015625 0 1\n-0.015625 1 0.03125 -16\n0 -0.03125 1 10;\n"
    text = f"MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n{rows_of}"
    (mri / "transforms" / "talairach.xfm").write_text(text, newline="\n")


@case("cli.freesurfer.mri_cc", covers=("cli:freesurfer mri_cc",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_cc``: by the segmentation (with the fornix, the transform, another number of
    parts) and by the white matter, one hemisphere, messages."""
    _midline(ctx.dir)
    hide = r"corpus callosum segmentation took|#VMPC#|# created by"
    out: dict[str, Any] = {}
    here = "-sdir ."
    with mock.patch.dict(os.environ, {}):
        os.environ.pop("SUBJECTS_DIR", None)
        out = _fs_lines(ctx, "mri_cc", [
            f"{here} -m 1 -f -o ../../out.mgh -lta out.lta s", f"!{here} -m 0.5 -d 7 -t 1 -s 1 -o ../../out.mgh s", f"{here} -a 0 s", f"{here} -lh -o ../../out.mgh s",
            "", "-foo", f"{here} -d", f"!{here} -d", f"{here} -d 51 s", "s", f"{here} none", f"{here} -aseg norm.mgz -m 0 s", f"{here} -m 0 -o no/out.mgh s",
        ], hide)  # fmt: skip
        whole = ctx.dir / "s" / "mri" / "cc_org.mgz"
        out["by the white matter"] = np.frombuffer(gzip.decompress(whole.read_bytes())[284:284 + 140 * 136 * 138], np.uint8)  # fmt: skip
    return out


@case("py.freesurfer.mri_cc", covers=("lx.freesurfer.mri_cc",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_cc`` of files, on three threads."""
    _midline(ctx.dir)
    mri = ctx.dir / "s" / "mri"
    made = lx.freesurfer.mri_cc(mri / "aseg.mgz", mri / "norm.mgz", ctx.dir / "out.mgz", transform=ctx.dir / "up.lta", divisions=3, max_rotation=0.5, n_threads=3)  # fmt: skip
    said = (ctx.dir / "up.lta").read_text().split("filename")[0]
    return {"labels": made.data, "affine": made.affine, "transform": said.split("\n", 2)[2]}


def _morph(path: Path, image: bytes, atlas: bytes, size: Sequence[int], moved: np.ndarray) -> None:
    """A morph's file: each voxel of the atlas and its place in the image, then the two grids."""
    at = np.stack(np.meshgrid(*[np.arange(n) for n in size], indexing="ij"), -1).reshape(-1, 3)
    nodes = np.zeros(len(at), dtype=[("place", ">f4", 6), ("own", ">i4", 3)])
    nodes["place"] = np.concatenate([at, moved], 1)
    nodes["own"] = at
    head = struct.pack(">f4if", 1, *size, 1, 20)
    path.write_bytes(head + nodes.tobytes() + struct.pack(">i", 10) + image + atlas + struct.pack(">2i", 11, 2))  # fmt: skip


def _atlas(path: Path) -> None:
    """A small atlas of 32 mm: two labels a side in the middle, none at the rim."""
    fine, coarse = 16, 8

    def labels(at: tuple[int, ...], step: int) -> tuple[int, ...]:
        far = max(abs(2 * step * k - 32) for k in at)
        return (0,) if far > 24 else ((2, 3) if at[0] * step >= 16 else (41, 42))

    out = struct.pack(">3f6i2i", 5, 2, 4, *(fine,) * 3, *(coarse,) * 3, 1, 1)
    for at in np.ndindex(*(coarse,) * 3):
        here = labels(at, 4)
        out += struct.pack(">2i", len(here), 10) + b"".join(struct.pack(">i2f", n, 50 + n, 25) for n in here)  # fmt: skip
    for at in np.ndindex(*(fine,) * 3):
        here = labels(at, 2)
        out += struct.pack(">2i", len(here), 10) + b"".join(struct.pack(">if", n, 1 / len(here)) for n in here)  # fmt: skip
    cosines = (-1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    out += struct.pack(">2i12f3i3f", 0xAB2C, 3, *cosines, 32, 32, 32, 1, 1, 1)
    path.write_bytes(out)


@case("cli.freesurfer.volumes_morphs_atlases", covers=("cli:freesurfer mri_mask", "cli:freesurfer mri_info", "cli:freesurfer mri_binarize", "cli:freesurfer mri_segstats", "cli:freesurfer mri_normalize"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """The volume programs on a morph (a mask moved onto a volume and back, its report), on an atlas (its
    labels as colours, control points only in its brain) and on a surface (a mask made one sphere, its
    surface; a surface's values as a volume)."""
    _brain(ctx.dir)
    size = (12, 11, 10)
    x, y, z = np.meshgrid(*[np.arange(n) for n in size], indexing="ij")
    grid = struct.pack(">4i15f", 1, *size, 1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0) + bytes(
        512
    )
    at = np.stack([x, y, z], -1).reshape(-1, 3)
    moved = at + np.stack([(at[:, 1] % 3) / 4, -(at[:, 2] % 4) / 8, (at[:, 0] % 5) / 8], -1)
    _morph(ctx.dir / "m.m3d", grid, grid, size, moved)
    far = struct.pack(">4i15f", 1, *size, 1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 4, 0, 0) + bytes(
        512
    )
    _morph(ctx.dir / "far.m3d", far, grid, size, moved)
    ball = ((2 * x - 11) ** 2 + (2 * y - 10) ** 2 + (2 * z - 9) ** 2 < 50).astype(np.uint8)
    ball[5, 5, 4] = ball[8, 4, 4] = 0
    _fs_grid(ctx.dir / "ball.mgh", ball, 0, 1)
    _fs_grid(ctx.dir / "grey.mgh", (x * 7 + y * 3 + z).astype(np.float32), 3, 1)
    _fs_grid(ctx.dir / "cube.mgh", ((x > 3) & (x < 8) & (y > 2) & (y < 7) & (z > 3)).astype(np.uint8), 0, 1)  # fmt: skip
    _atlas(ctx.dir / "small.gca")
    unit = "1 4 4\n" + "".join(
        " ".join(str(int(i == j)) for j in range(4)) + "\n" for i in range(4)
    )
    (ctx.dir / "unit.lta").write_text(f"type      = 0\nnxforms   = 1\nmean      = 0 0 0\nsigma     = 1\n{unit}", newline="\n")  # fmt: skip
    (ctx.dir / "FreeSurferColorLUT.txt").write_text("".join(f"{n} L{n} {n} 1 2 0\n" for n in (0, 2, 3, 41, 42)), newline="\n")  # fmt: skip
    values = (np.arange(60) % 7).astype(">f4").tobytes()
    (ctx.dir / "lh.area").write_bytes(b"\xff\xff\xff" + struct.pack(">3i", 60, 116, 1) + values)
    hide = r"(?:# )?(?:sysname|hostname|machine|user|cmdline|cwd) |# +\w+TimeStamp "
    out: dict[str, Any] = {}
    for tool, lines in {
        "mri_mask": ["-xform m.m3d grey.mgh ball.mgh out.mgh", "-xform m.m3d -BB 1 grey.mgh ball.mgh out.mgh", "-xform far.m3d grey.mgh ball.mgh out.mgh"],
        "mri_info": ["m.m3d", "far.m3d", "lh.area"],
        "mri_binarize": ["--noverbose --i ball.mgh --match 1 --fix-vol-topo --o out.mgh", "!--noverbose --i ball.mgh --match 1 --fix-vol-topo --o out.mgh", "--noverbose --i cube.mgh --match 1 --reverse --surf out.surf", "--noverbose --i lh.area --min 3 --o out.mgh"],
        "mri_segstats": ["--seg aseg.mgh --in brain.mgh --ctab-gca small.gca --sum out.txt"],
        "mri_normalize": ["-atlas small.gca unit.lta 2 -no1d -n 0 brain.mgh out.mgh"],
    }.items():  # fmt: skip
        with mock.patch.dict(os.environ, {"FREESURFER_HOME": "."}):
            out |= {f"{tool} {k}": v for k, v in _fs_lines(ctx, tool, lines, hide).items()}
    for name in [k for k in out if k.endswith(":out.surf")]:
        # (the file's first line names the user and the hour)
        text = re.sub(rb"created by .* on .*\n", b"created\n", out[name].tobytes())
        out[name] = np.frombuffer(text, np.uint8)
    return out


def _fs_rare(folder: Path) -> None:
    """A small volume as AFNI's, NRRD's, GDF's and GE's files hold it."""
    v = np.random.default_rng(15).integers(-300, 900, (7, 6, 4)).astype("<i2")
    raw = v.tobytes(order="F")
    head = "NRRD0004\ntype: short\ndimension: 3\nspace: left-posterior-superior\nsizes: 7 6 4\nspace directions: (1.5,0,0) (0,1.25,0.5) (0,-0.5,2)\nspace origin: (10.5,-20,30.25)\nendian: little\nencoding: raw\n\n"
    (folder / "a.nrrd").write_bytes(head.encode() + raw)
    parts = {
        ("integer", "DATASET_RANK"): "3 1 0 0 0 0 0 0", ("integer", "DATASET_DIMENSIONS"): "7 6 4 0 0", ("integer", "SCENE_DATA"): "0 2 0 -999 -999", ("integer", "ORIENT_SPECIFIC"): "0 3 4", ("float", "ORIGIN"): "-10.5 -12.25 -8",
        ("float", "DELTA"): "3 2.5 2", ("float", "BRICK_STATS"): "-300 900", ("integer", "BRICK_TYPES"): "1", ("float", "BRICK_FLOAT_FACS"): "0.5",
    }  # fmt: skip
    text = "".join(f"\ntype  = {kind}-attribute\nname  = {name}\ncount = {len(row.split())}\n {row}\n" for (kind, name), row in parts.items())  # fmt: skip
    for name, row in (("TYPESTRING", "3DIM_HEAD_ANAT"), ("IDCODE_STRING", "XYZ_a"), ("BYTEORDER_STRING", "LSB_FIRST")):  # fmt: skip
        text += f"\ntype  = string-attribute\nname  = {name}\ncount = {len(row) + 1}\n'{row}~\n"
    (folder / "a.HEAD").write_text(text, newline="\n")
    (folder / "a.BRIK").write_bytes(raw)


@case("cli.freesurfer.volumes_rare_formats", covers=("cli:freesurfer mri_convert", "cli:freesurfer mri_binarize"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """The volume programs' files of GIFTI, MINC 1, AFNI, NRRD and GDF, written and read again, a morph with
    half its nodes, and surfaces as text."""
    _fs_rare(ctx.dir)
    _convert_inputs(ctx.dir)
    hide = r"         <Value><!\[CDATA\["  # (a GIFTI file's user and hour)
    out = _fs_lines(ctx, "mri_convert", [
        "a.nrrd out.mgh", "a.BRIK out.mgh", "float.mgh out.gii", "float.mgh out.mnc", "float.mgh out.gdf -gis out", "float.mgh made.gii", "made.gii out.mgh", "float.mgh made.mnc", "made.mnc out.mgh", "float.mgh made.gdf -gis made", "made.gdf out.mgh", "t.m3z out.m3d -ds2", "a.nrrd#1 out.mgh", "cor out.mgh",
    ], hide, "tmp")  # fmt: skip
    ball = [f"--noverbose --i mask.mgz --min 1 --surf out.{end}" for end in ("tri", "ico", "asc", "geo", "vtk", "stl")]  # fmt: skip
    return out | {f"surface {k}": v for k, v in _fs_lines(ctx, "mri_binarize", ball).items()}


@case("py.freesurfer.mri_vol2vol", covers=("lx.freesurfer.mri_vol2vol",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_vol2vol`` of files (through a registration, labels by the headers) and of images in memory
    (the other way round, another type)."""
    _fs_inputs(ctx.dir)
    _convert_inputs(ctx.dir)
    room: dict[str, Any] = {"n_threads": 2, "implementation": "clean-room"}
    grid = np.arange(8 * 9 * 10, dtype=np.float32).reshape(8, 9, 10) % 89
    here = np.array([[-2.0, 0, 0, 9], [0, 0, 1.5, -8], [0, -1, 0, 7], [0, 0, 0, 1]])
    there = np.array([[-1.5, 0, 0, 7], [0, 0, 1.5, -7], [0, -1.5, 0, 6], [0, 0, 0, 1]])
    other = ctx.dir / "other.mgh"
    moved = lx.freesurfer.mri_vol2vol(ctx.dir / "float.mgh", other, lta=ctx.dir / "t.lta", **room)  # fmt: skip
    labels = lx.freesurfer.mri_vol2vol(ctx.dir / "seg.mgh", other, regheader=True, interp="nearest", keep_precision=True, **room)  # fmt: skip
    memory = lx.freesurfer.mri_vol2vol((grid, here), (np.zeros((7, 8, 9), np.uint8), there), regheader=True, precision="short", **room)  # fmt: skip
    images = {"moved": moved.output, "labels": labels.output, "memory": memory.output}
    return {
        f"{k} {what}": getattr(v, what) for k, v in images.items() for what in ("data", "affine")
    }


@case("cli.freesurfer.mri_vol2vol", covers=("cli:freesurfer mri_vol2vol",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_vol2vol``: every way to register, to sample and to fill, the header alone
    changed, the crop, what follows the resampling, a morph and its inverse, a chain, a warp, a point, the
    defects FS-1177, FS-1181 and FS-1747, messages."""
    _convert_inputs(ctx.dir)
    hide = r"# created by|#VMPC# mri_vol2vol VmPeak|SynthSeed|MRIvol2volGCAM: t="
    ends = "--mov float.mgh --targ other.mgh"
    lines = [
        f"{ends} --regheader --o out.mgh", "--mov seg.mgh --targ other.mgh --lta t.lta --interp nearest --o out.nii.gz", f"{ends} --lta-inv t.lta --cubic --o out.mgh --save-reg", f"{ends} --reg t.lta --inv --precision short --o out.mgh", "--mov frames.mgz --lta t.lta --keep-precision --o out.mgh --reg-final out.dat",
        f"{ends} --xfm t.xfm --rot 3 4 5 --trans 1 0 2 --shear 0.125 0 0 --o out.mgh", f"{ends} --fsl t.mat --o out.mgh --mul 2 --slice-crop 1 5", f"{ends} --regheader --interp sinc 2 --o out.mgh", f"{ends} --regheader --kernel --o out.mgh", f"{ends} --regheader --delta --o out.mgh", f"{ends} --regheader --disp out.mgh",
        f"{ends} --regheader --fill-average --o out.mgh", "--mov frames.mgz --downsample 2 3 1 --o out.mgh", f"{ends} --regheader --fill-conserve --fill-upsample 1 --o out.mgh", f"{ends} --regheader --vsm float.mgh 1 --o out.mgh", f"{ends} --lta t.lta --no-resample --slice-reverse --slice-bias 0.5 --o out.mgh",
        "--mov mask.mgz --crop 2 --lta t.lta --o out.mgh", "!--mov mask.mgz --crop 2 --lta t.lta --o out.mgh", "--mov mask.mgz --crop 1.5 --o out.mgh", "!--mov mask.mgz --crop 1.5 --o out.mgh", "--mov mask.mgz --crop 1 --disp out.mgh", "!--mov mask.mgz --crop 1 --disp out.mgh",
        f"{ends} --regheader --soap mask.mgz 3 --o out.mgh", f"{ends} --regheader --seed 5 --o out.mgh", "--mov seg.mgh --targ float.mgh --m3z t.m3z --noDefM3zPath --nearest --filter --o out.mgh", "--mov float.mgh --targ seg.mgh --m3z t.m3z --noDefM3zPath --inv-morph --nearest --o out.mgh",
        "--vg-thresh 99 --gcam frames.mgz t.lta t.m3z 0 0 1 out.mgh", "--vg-thresh 99 --gcam float.mgh 0 0 t.lta 0 0 out.mgh", "--vsm-pedir 1 --gcam float.mgh 0 t.m3z 0 float.mgh 1 out.mgh", "--spm-warp float.mgh 0 float.mgh 1 out.mgh", "--map-point 1 2 3 1 t.lta 3 out.txt", "--map-point-inv-lta 1 2 3 2 t.lta 2 nofile",
        "", "--foo", "--mov", f"{ends} --o out.mgh", "--mov none.mgh --targ other.mgh --regheader --o out.mgh", f"{ends} --lta none.lta --o out.mgh", f"{ends} --regheader --o no/no/out.mgh",
    ]  # fmt: skip
    with mock.patch.dict(os.environ, {"FREESURFER_HOME": ".", "SUBJECTS_DIR": "."}):
        return _fs_lines(ctx, "mri_vol2vol", lines, hide)


@case("cli.freesurfer.mri_coreg", covers=("cli:freesurfer mri_coreg",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_coreg``: registrations with every set of parameters, with and without the
    dithers, the smoothing and the brute force, masks, first registrations, the files written, the options
    that are programs of their own, the defects FS-1320, FS-1327 and FS-1749, messages."""
    _convert_inputs(ctx.dir)
    (ctx.dir / "FreeSurferColorLUT.txt").write_text(
        "0 Unknown 0 0 0 0\n2 WM 9 9 9 0\n", newline="\n"
    )
    pairs = "\n".join(
        f"{k} {k % 3} {k % 2} {k} {k} {k % 3 + 1} {k % 2} {k - 2}.5" for k in range(6)
    )
    (ctx.dir / "p.txt").write_text(pairs + "\n", newline="\n")
    hide = r"cwd|cmdline|sysname|hostname|machine|user|OptTimeSec|OptTimeMin|mri_coreg RunTimeSec|# created by"  # fmt: skip
    ends = "--mov float.mgh --ref other.mgh --lta out.lta --threads 1 --sep 2"
    quick = f"{ends} --nitersmax 1 --linmintol 0.1 --bf-nsamp 2 --bf-lim 3 --sat 95"
    lines = [
        quick, f"!{quick}", f"{quick} --dof 12 --regdat out.dat --params out.txt --final-cost out2.txt --log-cost out3.txt", f"{quick} --ras2ras --no-bf", f"!{quick} --ras2ras --no-bf", f"{quick} --2dz --no-dither", f"{quick} --xytrans+zrot+xyscale+xyshear --no-smooth", f"{quick} --zscale --mov-oob --seed 7",
        f"{ends} --init-cost-only out.txt", f"!{ends} --init-cost-only out.txt", f"{quick} --no-bf --ref-mask mask.mgz --mov-mask mask.mgz --movout out.mgh", f"{quick} --no-bf --init-reg t.lta --init-reg-save out2.lta", f"{quick} --init-cost-only out.txt --centroid --ref-fwhm 3", f"{ends} --init-reg-save-only out.lta --rot 3 4 5 --scale 1 1.125 1 --shear 0.125 0 0",
        "--mat2par t.lta", "--mat2par-vox t.lta", "--mat2rot t.lta out.lta", "--par2mat 1 2 3 4 5 6 1 1 1 0 0 0 float.mgh other.mgh out.lta", "--lrrev t.lta out.lta", "--rms 50 out.txt t.lta t.lta", "--landmarks p.txt stvp RAS float.mgh other.mgh out.lta out.json", "--landmarks-2d p.txt stvp TKR float.mgh other.mgh out.lta", "!--landmarks t.lta stvp VOX float.mgh other.mgh out.lta",
        "", "--help", "--foo", "--mov", "--mov float.mgh --lta out.lta", f"{ends} --checkopts --debug --sep 3", f"{ends} --trans 900 0 0", f"{ends} --sep 0",
    ]  # fmt: skip
    with mock.patch.dict(os.environ, {"FREESURFER_HOME": ".", "SUBJECTS_DIR": "."}):
        return _fs_lines(ctx, "mri_coreg", lines, hide)


@case("py.freesurfer.mri_vol2vol.more", covers=("lx.freesurfer.mri_vol2vol",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_vol2vol``: labels by a transform's inverse, an image in memory turned and filled."""
    _convert_inputs(ctx.dir)
    _fs_inputs(ctx.dir)
    grid = np.arange(8 * 9 * 10, dtype=np.float32).reshape(8, 9, 10) % 89
    affine = np.array([[-2.0, 0, 0, 9], [0, 0, 1.5, -8], [0, -1, 0, 7], [0, 0, 0, 1]])
    ends = (ctx.dir / "seg.mgh", ctx.dir / "other.mgh")
    labels = lx.freesurfer.mri_vol2vol(*ends, lta=ctx.dir / "t.lta", interp="nearest")
    turned = lx.freesurfer.mri_vol2vol((grid, affine), ctx.dir / "float.mgh", regheader=True, rot=(3, 4, 5), n_threads=2)  # fmt: skip
    filled = lx.freesurfer.mri_vol2vol((grid, affine), downsample=(2, 3, 1))
    return {"labels": labels.output.data, "turned": turned.output.data, "filled": filled.output.data, "affine": filled.output.affine}  # fmt: skip


@case("py.freesurfer.mri_coreg", covers=("lx.freesurfer.mri_coreg",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_coreg``: an image in memory, moved by two voxels, back onto a file's volume, on two
    threads."""
    _fs_inputs(ctx.dir)
    x, y, z = np.indices((20, 18, 16))
    far = (2 * x - 19) ** 2 + (2 * y - 17) ** 2 + (2 * z - 15) ** 2
    ball = np.where(far < 200, 220 - far // 2, 0) + (x * 7 + y * 5 + z * 3) % 11 * (far < 200)
    affine = np.array([[-2.0, 0, 0, 20], [0, 0, 2, -18], [0, -2, 0, 16], [0, 0, 0, 1]])
    settings = dict(dof=6, separations=[4], nitersmax=1, linmintol=0.125, bf_nsamp=4, bf_lim=6.0, sat=99.0, n_threads=2)  # fmt: skip
    moved = np.roll(ball, 2, axis=0).astype(np.float32)
    memory = lx.freesurfer.mri_coreg((moved, affine), (ball.astype(np.uint8), affine), params=True, final_cost=True, **settings)  # fmt: skip
    file = lx.freesurfer.mri_coreg(ctx.dir / "float.mgh", ctx.dir / "other.mgh", bf=False, **settings)  # fmt: skip
    return {"memory": memory.output.matrix, "params": memory.params, "file": file.output.matrix}


def _robust_inputs(folder: Path) -> None:
    """A made-up head of ellipsoids at three places, as numbers, bytes and frames, its masks, two planes and
    its transforms."""
    _convert_inputs(folder)

    def volume(path: Path, data: np.ndarray, kind: int) -> None:
        # (voxels of 2 mm on axes at right angles, as a rotation between two scans needs them)
        frames = data.shape[3] if data.ndim > 3 else 1
        head = struct.pack(">7ih", 1, *data.shape[:3], frames, kind, 0, 1)
        head += struct.pack(">15f", 2, 2, 2, -1, 0, 0, 0, 0, -1, 0, 1, 0, 1, -2, 1.5)
        big = data.astype(data.dtype.newbyteorder(">")).tobytes(order="F")
        path.write_bytes(head.ljust(284, b"\0") + big)

    rng = np.random.default_rng(16)
    shape = (24, 26, 22)

    def head(shift: tuple[int, int, int], noise: int = 3) -> np.ndarray:
        x, y, z = (
            2 * i - n + 1 - s for i, n, s in zip(np.indices(shape), shape, shift, strict=True)
        )
        inside = lambda a, b, c, r: 9 * x**2 // a + 9 * y**2 // b + 9 * z**2 // c < r  # noqa: E731
        v = (
            60 * inside(9, 10, 8, 380)
            + 45 * inside(8, 9, 9, 230)
            + ((x + 9) ** 2 + (y - 6) ** 2 + z**2 < 60) * 70
        )
        v = v - ((x - 7) ** 2 + (y + 5) ** 2 + (z - 4) ** 2 < 50) * 40
        return v + (v > 0) * rng.integers(-noise, noise + 1, shape)

    heads = [head(s) for s in ((0, 0, 0), (3, -2, 1), (-2, 1, 2))]
    for k, v in enumerate(heads, 1):
        volume(folder / f"h{k}.mgh", v.astype(np.float32) * (1 + k / 16), 3)
        volume(folder / f"b{k}.mgh", v.clip(0, 255).astype(np.uint8), 0)
    volume(folder / "m.mgh", (heads[0] > 30).astype(np.uint8), 0)
    volume(folder / "n.mgh", np.pad(heads[1] > 30, 1).astype(np.uint8), 0)
    (folder / "i.txt").write_text("1.125", newline="\n")
    volume(folder / "four.mgh", np.stack(heads, axis=-1).astype(np.int16), 4)
    for k, v in enumerate(heads[:2], 1):
        plane = np.repeat(np.repeat(v[:, :, 11:12], 2, axis=0), 2, axis=1)[:40, :40]
        volume(folder / f"p{k}.mgh", plane.astype(np.float32), 3)


@case("cli.freesurfer.mri_robust_register", covers=("cli:freesurfer mri_robust_register",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_robust_register``: every model, the intensity's factor, the saturation
    found, least squares, no half-way space, first transforms and turns, planes, masks, edges, every output,
    each other measure, the entropy, the test mode, the defects FS-1073, FS-1076 and FS-1843, messages."""
    _robust_inputs(ctx.dir)
    pair = "--mov h2.mgh --dst h1.mgh --lta out.lta"
    quick = f"{pair} --sat 6 --maxit 2"
    ends = "--mapmov out.mgz --mapmovhdr outh.mgz --weights outw.mgz --halfmov outm.mgz --halfdst outd.mgz --halfweights outhw.mgz --halfmovlta outm.lta --halfdstlta outd.lta --iscaleout out.txt"
    lines = [
        f"{pair} --satit --iscale {ends}", f"{quick} --affine --iscale --floattype --oneminusw --vox2vox {ends}", f"{quick} --transonly --nosym --doubleprec", f"{quick} --leastsquares --subsample 15", f"{quick} --nomulti --initorient", f"{quick} --noinit --ixform t.lta", f"{quick} --iscaleonly", f"{quick} --sobel --uchar",
        "--mov b2.mgh --dst b1.mgh --lta out.lta --sat 6 --whitebgmov --whitebgdst --mapmov out.mgz", "!--mov b2.mgh --dst b1.mgh --lta out.lta --sat 6 --whitebgmov --whitebgdst --mapmov out.mgz", f"{quick} --maskmov m.mgh --maskdst m.mgh --highit 1", "--mov p2.mgh --dst p1.mgh --lta out.lta --satit --iscale", "--mov p2.mgh --dst p1.mgh --lta out.lta --sat 6 --isoscale",
        *(f"{quick} --cost {c} --highit 1 --powelltol 0.01" for c in ("NMI --nosym", "MI --transonly", "ECC --transonly", "NCC --transonly", "SCR --transonly", "LNCC --transonly", "TB --transonly", "SAD --transonly", "SB --transonly", "ROBENT --entradius 1 --entmov outem.mgz --entdst outed.mgz", "XYZ")),
        "--test 3 h1.mgh", "!--test 3 h1.mgh", "", "--help", "--foo", "--mov", "--mov h1.mgh --dst none.mgh --lta out.lta --sat 6", pair, f"{pair} --satit --wlimit -1",
    ]  # fmt: skip
    with mock.patch.dict(os.environ, {"FREESURFER_HOME": ".", "SUBJECTS_DIR": "."}):
        return _fs_lines(ctx, "mri_robust_register", lines, "# created by")


@case("cli.freesurfer.mri_robust_template", covers=("cli:freesurfer mri_robust_template",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_robust_template``: a fixed and a mean space (rigid and affine), the rounds over
    all inputs, a drawn first target, every average, transforms and factors given, a volume of frames, masks,
    every output, the defects FS-1840, FS-1841, FS-1844 and FS-1845, messages."""
    _robust_inputs(ctx.dir)
    two = "--mov h1.mgh h2.mgh --template out.mgz --sat 6"
    three = "--mov h1.mgh h2.mgh h3.mgh --template out.mgz"
    ends = "--lta out1.lta out2.lta out3.lta --mapmov outm1.mgz outm2.mgz outm3.mgz --mapmovhdr outh1.mgz outh2.mgz outh3.mgz --iscaleout out1.txt out2.txt out3.txt --weights outw1.mgz outw2.mgz outw3.mgz"
    given = "--ixforms t.lta t.lta t.lta --noit"
    lines = [
        f"{three} --satit --inittp 1 --iscale --fixtp --noit --subsample 200 {ends}", f"{three} --satit --inittp 1 --iscale --maxit 2 {ends}", f"{two} --average 1", f"{two} --inittp 2 --affine --lta out1.lta out2.lta", f"{three} --sat 6 --inittp 0 --maxit 0", f"!{three} --sat 6 --inittp 0 --maxit 0",
        f"{two} --inittp 1 --leastsquares --cras --vox2vox --lta out1.lta out2.lta", f"!{two} --inittp 1 --leastsquares --cras --vox2vox --lta out1.lta out2.lta", f"{three} --sat 6 --inittp 1 --iscaleonly --maxit 1", f"{two} --inittp 1 --fixtp --masks m.mgh n.mgh", f"{two} --inittp 1 --transonly --finalnearest --average 0 --doubleprec",
        f"{three} {given} --average 0 --iscale --iscalein i.txt i.txt i.txt", *(f"{three} {given} --average {k}" for k in (0, 1, 7)), "--mov float.mgh float.mgh --template out.mgz --ixforms identity.nofile t.lta --noit --average 3", "!--mov float.mgh float.mgh --template out.mgz --ixforms identity.nofile t.lta --noit --average 3",
        "--mov four.mgh --template out.mgz --sat 6 --inittp 1 --noit --mapmov outm.mgz", "!--mov four.mgh --template out.mgz --sat 6 --inittp 1 --noit --mapmov outm.mgz", "", "--foo", "--mov", "--mov h1.mgh h2.mgh --template out.mgz", f"{two} --inittp 5", f"{two} --lta out1.lta", "--mov h1.mgh float.mgh --template out.mgz --sat 6 --inittp 1",
    ]  # fmt: skip
    with mock.patch.dict(os.environ, {"FREESURFER_HOME": ".", "SUBJECTS_DIR": "."}):
        return _fs_lines(ctx, "mri_robust_template", lines, "# created by")


@case("py.freesurfer.mri_robust_register", covers=("lx.freesurfer.mri_robust_register",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_robust_register``: an image in memory onto another one, on two threads."""
    x, y, z = np.indices((24, 26, 22))
    ball = 170 - (x - 13) ** 2 - (y - 12) ** 2 - (z - 11) ** 2
    moving = ((ball.clip(0) + (ball > 0) * ((x * 7 + y * 5 + z * 3) % 11)).astype(np.float32), np.diag([2.0, 2, 2, 1]))  # fmt: skip
    still = (np.roll(moving[0], 2, axis=1) * 1.125, moving[1])
    r = lx.freesurfer.mri_robust_register(moving, still, satit=True, iscale=True, mapmov=True, n_threads=2)  # fmt: skip
    return {"matrix": r.output.matrix, "mapped": r.mapmov.data}


@case("py.freesurfer.mri_robust_template", covers=("lx.freesurfer.mri_robust_template",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_robust_template``: three files' template on two threads."""
    _robust_inputs(ctx.dir)
    heads = [ctx.dir / f"h{k}.mgh" for k in (1, 2, 3)]
    r = lx.freesurfer.mri_robust_template(heads, satit=True, inittp=1, maxit=1, n_threads=2)
    return {"template": r.output.data, "affine": r.output.affine}


def _watershed_inputs(folder: Path) -> None:
    """A made-up head in 32 voxels of 6 mm a side (whole numbers alone), a small atlas of its halves and its cerebellum
    with the way there, and what ``mri_watershed`` reads of FreeSurfer: two spheres and a template of six maps."""
    i, j, k = (2 * v - 31 for v in np.indices((32, 32, 32)))
    j = j + 3
    r = 100 * i**2 // 115 + 100 * j**2 // 95 + 100 * k**2 // 150
    v = np.zeros(r.shape, np.int64)
    for size, value in ((620, 95), (500, 12), (420, 25), (360, 64), (280, 110)):
        v = np.where(r < size, value, v)
    v = v + (v > 0) * ((i * 7 + j * 5 + k * 3) % 5)
    head = struct.pack(">7ih", 1, 32, 32, 32, 1, 0, 0, 1)
    head += struct.pack(">15f", 6, 6, 6, -1, 0, 0, 0, 0, -1, 0, 1, 0, 2, -3, 1.5)
    (folder / "head.mgh").write_bytes(
        head.ljust(284, b"\0") + v.astype(np.uint8).tobytes(order="F")
    )
    # the atlas: prior points every 16 mm, nodes every 32
    out = struct.pack(">3f8i", 5, 16, 32, 16, 16, 16, 8, 8, 8, 1, 1)
    labels = (0, 2, 41, 7, 46)
    for _ in range(8**3):
        out += struct.pack(">2i", len(labels), 40)
        for label in labels:
            out += struct.pack(">i2f", label, 110 if label else 5, 25)
    for x, y, z in np.ndindex(16, 16, 16):
        near = (2 * x - 15) ** 2 + (2 * y - 14) ** 2 + (2 * z - 15) ** 2
        one = (7 if x > 7 else 46) if y > 9 else 2 if x > 7 else 41
        priors = (
            ((one, 1.0),) if near < 40 else ((0, 0.75), (one, 0.25)) if near < 75 else ((0, 1.0),)
        )
        out += struct.pack(">2i", len(priors), 30)
        for label, prior in priors:
            out += struct.pack(">if", label, prior)
    out += struct.pack(">5i", 0xAB2C, 2, 1, 0, 3)
    out += struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    (folder / "a.gca").write_bytes(out + struct.pack(">3i3f", 256, 256, 256, 1, 1, 1))
    rows = "6 0 0 35 \n0 6 0 32 \n0 0 6 36 \n0 0 0 1 \n"
    (folder / "t.lta").write_text(
        f"type      = 0\nnxforms   = 1\nmean      = 0 0 0\nsigma     = 1\n1 4 4\n{rows}",
        newline="\n",
    )
    # the spheres and the template
    (folder / "lib/bem").mkdir(parents=True)
    (folder / "average").mkdir()
    for times in (4, 5):
        at, faces = _cor_icosahedron(times)
        text = [f"{len(at)}"] + [
            f"{n + 1} {p[0]:.6f} {p[1]:.6f} {p[2]:.6f}" for n, p in enumerate(at)
        ]
        text += [f"{len(faces)}"] + [
            f"{n + 1} {f[0] + 1} {f[2] + 1} {f[1] + 1}" for n, f in enumerate(faces)
        ]
        (folder / f"lib/bem/ic{times}.tri").write_text("\n".join(text) + "\n", newline="\n")
    y, x = np.indices((64, 32))
    wave = ((x * 3 + y * 2) % 16 - 8) / 16
    pages = np.stack([wave, 1 + wave * 0, wave, -wave, 1.5 + wave, wave]).astype(np.float32)
    (folder / "average/rigidly_aligned_brain_template.tif").write_bytes(_tiff_maps(pages))


@case("cli.freesurfer.mri_watershed", covers=("cli:freesurfer mri_watershed",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_watershed``: a head that is conformed, stripped to the surfaces and the tissues' labels
    with the atlas's weighting, seeds and regions; messages."""
    _watershed_inputs(ctx.dir)
    lines = [
        "-less -dark 2 -LABEL -surf out -brain_atlas a.gca t.lta head.mgh out.mgz",
        "", "-zz head.mgh out.mgz", "-man 3", "-c 1 2 3", "-b 0.3 head.mgh out.mgz", "-brain_atlas none.gca t.lta head.mgh out.mgz",
    ]  # fmt: skip
    with mock.patch.dict(os.environ, {"FREESURFER_HOME": ".", "SUBJECTS_DIR": ".", "OMP_NUM_THREADS": "2"}):  # fmt: skip
        out = _fs_lines(ctx, "mri_watershed", lines, "# created by")
    for name in [k for k in out if k.endswith("_surface")]:
        # (the file's first line names the user and the hour)
        text = re.sub(rb"created by .* on .*\n", b"created\n", out[name].tobytes())
        out[name] = np.frombuffer(text, np.uint8)
    return out


@case("py.freesurfer.mri_watershed", covers=("lx.freesurfer.mri_watershed",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_watershed``: the watershed alone, with a seed and a threshold, on two threads."""
    _watershed_inputs(ctx.dir)
    r = lx.freesurfer.mri_watershed(ctx.dir / "head.mgh", wat=True, seed_points=[(128, 120, 128)], xthresh=100, n_threads=2)  # fmt: skip
    return {"brain": r.output.data, "affine": r.output.affine}


@case("cli.freesurfer.mri_pretess", covers=("cli:freesurfer mri_pretess",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_pretess``: white matter and a label, the corners left, the edits, the
    test edge, a label out of range (FS-1282), an output that cannot be written (FS-1285), messages."""
    return _fs_lines(ctx, "mri_pretess", [
        "seg.mgh wm float.mgh out.mgh", "seg.mgh 24 float.mgh out.mgh", "-nocorners seg.mgh wm float.mgh out.mgh", "-test mask.mgz wm float.mgh out.mgh", "mask.mgz 1 float.mgh out.mgh",
        "", "-foo", "-debug_voxel 1", "seg.mgh 300 float.mgh out.mgh", "!seg.mgh 300 float.mgh out.mgh", "seg.mgh wm other.mgh out.mgh", "mask.mgz 9 float.mgh no/out.mgh", "-keep mask.mgz 9 float.mgh none.mgh",
    ])  # fmt: skip


@case("py.freesurfer.mri_pretess", covers=("lx.freesurfer.mri_pretess",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_pretess`` of files and of images in memory, a row of more than 64 voxels."""
    _fs_inputs(ctx.dir)
    rng = np.random.default_rng(5)
    affine = np.array([[-1.0, 0, 0, 9], [0, 0, 1, -8], [0, -1, 0, 7], [0, 0, 0, 1]])
    seg = (rng.integers(0, 5, (31, 30, 29)) < 2).astype(np.uint8) * 110
    norm = rng.integers(0, 200, seg.shape).astype(np.float32)
    files = lx.freesurfer.mri_pretess(ctx.dir / "seg.mgh", "wm", ctx.dir / "float.mgh")
    memory = lx.freesurfer.mri_pretess((seg, affine), 110, (norm, affine), corners=False)
    return {"files": files.data, "memory": memory.data, "affine": memory.affine}


def _fs_octahedron(n: int, seed: int) -> tuple[np.ndarray, np.ndarray]:
    """A closed surface of whole numbers and eighths: an octahedron of side ``n`` cut into triangles,
    ``4 n n + 2`` vertices, each moved a little."""
    number: dict[tuple[int, int, int], int] = {}
    faces = []
    for side in itertools.product((1, -1), repeat=3):

        def of(i: int, j: int, s: tuple[int, ...] = side) -> int:
            p = (s[0] * i, s[1] * j, s[2] * (n - i - j))
            return number.setdefault(p, len(number))

        turned = side[0] * side[1] * side[2] < 0
        for i, j in itertools.product(range(n), repeat=2):
            if i + j < n:
                new = [(of(i, j), of(i + 1, j), of(i, j + 1))]
                if i + j < n - 1:
                    new.append((of(i + 1, j), of(i + 1, j + 1), of(i, j + 1)))
                faces += [(a, c, b) if turned else (a, b, c) for a, b, c in new]
    moved = np.random.default_rng(seed).integers(-3, 4, (len(number), 3))
    return ((8 * np.array(list(number)) + moved) / 8).astype(np.float32), np.array(faces, np.int32)


@case("cli.freesurfer.mris_inflate", covers=("cli:freesurfer mris_inflate",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_inflate``: recon-all's calls on one patch of vertices and on two, the
    springs, the curvature and the sphere, line minimization, the tear (FS-1307, FS-1308), messages."""
    out: dict[str, Any] = {}
    lines = [
        "lh.a lh.out", "-no-save-sulc -n 1 lh.b lh.out", "-n 2 -a 3 -spring 0.2 -nspring 0.1 -tspring 0.3 -curv 0.2 -nbrs 3 -avgs 1 -mm lh.a lh.out", "-n 1 -a 2 -lm lh.a lh.out",
        "-n 2 -a 2 -sphere 0.3 -scale 0 lh.a lh.out", "-explode 9 lh.a lh.out", "!-explode 9 lh.a lh.out", "", "-zzz", "-n", "lh.none lh.out",
    ]  # fmt: skip
    with _fs_files(ctx):
        for name, n in (("lh.a", 6), ("lh.b", 33)):
            at, faces = _fs_octahedron(n, n)
            head = b"\xff\xff\xfecreated by larmorx\n\n" + np.array([len(at), len(faces)], ">i4").tobytes()  # fmt: skip
            (ctx.dir / name).write_bytes(head + at.astype(">f4").tobytes() + faces.astype(">i4").tobytes())  # fmt: skip
        for k, line in enumerate(lines):
            globals_ = ["--n-threads", "2", *(["--upstream-defects", "reproduce"] if line[:1] == "!" else [])]  # fmt: skip
            words = line.lstrip("!").split()
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", "mris_inflate", *words], [], None)  # fmt: skip
            streams = [re.sub(r"(?m)^mris_inflate \w+ .*\n|took .*", "", s) for s in streams]
            out.update(_status_outputs(f"{k}", (code, *streams)))
            for f in ("lh.out", "lh.sulc"):
                path = ctx.dir / f
                if path.is_file():
                    b = path.read_bytes()
                    # (the creator's line names the user and the hour, the last tag the machine)
                    at = b.index(b"\n\n") + 2 if f == "lh.out" else 0
                    many = 8 + 12 * sum(np.frombuffer(b, ">i4", 2, at)) if at else len(b)
                    out[f"{k}:{f}"] = np.frombuffer(b[at : at + int(many)], np.uint8)
                    path.unlink()
    return out

    return out


#: The intensities' statistics as FreeSurfer's file names them (40 lines, read by their place).
_PLACE_STATS = [
    ("hemicode", 1), ("white_border_hi", 114.446144), ("white_border_low", 62), ("white_outside_low", 50.176704), ("white_inside_hi", 120), ("white_outside_hi", 114.446144),
    ("pial_border_hi", 50.176704), ("pial_border_low", 26.530113), ("pial_outside_low", 10), ("pial_inside_hi", 95.553856), ("pial_outside_hi", 44.265057), ("use_mode", 1),
    ("variablesigma", 3), ("std_scale", 1), ("adWHITE_MATTER_MEAN", 110), ("MAX_WHITE", 120), ("MIN_BORDER_WHITE", 85), ("MAX_BORDER_WHITE", 105), ("MAX_GRAY", 95), ("MID_GRAY", 61.5),
    ("MIN_GRAY_AT_CSF_BORDER", 40), ("MAX_GRAY_AT_CSF_BORDER", 75), ("MIN_CSF", 10), ("adMAX_CSF", 40), ("white_mean", 105), ("white_mode", 105), ("white_std", 9.446143), ("gray_mean", 62),
    ("gray_mode", 62), ("gray_std", 11.823296), ("min_border_white", 62), ("max_border_white", 114.446144), ("min_gray_at_white_border", 50.176704), ("max_gray", 95.553856),
    ("min_gray_at_csf_border", 26.530113), ("max_gray_at_csf_border", 50.176704), ("min_csf", 10), ("max_csf", 38.353409), ("max_gray_scale", 0), ("max_scale_down", 0.2),
]  # fmt: skip


def _place_head(where: Path) -> None:
    """A head of 32 voxels a side in whole numbers for ``mris_place_surface``: white matter where the
    coordinates' sizes add up to less than 10 mm, gray to 13, fluid to 15; labels; two surfaces."""
    n = 32
    half = n // 2
    x, z, y = np.meshgrid(*[np.arange(n)] * 3, indexing="ij")
    x, y, z = half - x, y - half, half - z
    far = abs(x) + abs(y) + abs(z)
    noise = np.random.default_rng(5).integers(-4, 5, far.shape)
    levels = [(far <= 9, 106), (far <= 10, 90), (far <= 12, 66), (far <= 13, 45), (far <= 15, 22)]
    brain = np.select(*zip(*levels, strict=True), default=3)
    brain[(z == 12) & (abs(x) < 2) & (abs(y) < 3)] = 190
    brain = np.clip(brain + noise, 0, 255)
    seg = np.select([x > 9, (x > 6) & (y > 0), (far <= 9) & (y > 5), (far <= 9) & (z < -7), z > 9, far <= 9, far <= 12], [42, 4, 12, 77, 247, 2, 3], default=0)  # fmt: skip
    head = np.array([1, n, n, n, 1], ">i4").tobytes()
    geometry = np.array([0], ">i4").tobytes() + b"\0\1" + np.array([1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0], ">f4").tobytes()  # fmt: skip
    for name, data, kind, stored in (("brain", brain, 0, ">u1"), ("wm", np.where(far < 10, 110, 0), 0, ">u1"), ("aseg", seg, 1, ">i4"), ("t2", np.where(far > 0, 250 - 2 * brain.clip(20, 110), 0), 4, ">i2")):  # fmt: skip
        voxels = data.astype(stored).tobytes(order="F")
        (where / f"{name}.mgh").write_bytes((head + np.array([kind], ">i4").tobytes() + geometry).ljust(284, b"\0") + voxels)  # fmt: skip
    at, faces = _fs_octahedron(9, 3)
    volume = ["valid = 1", "filename = brain.mgh", "volume = 32 32 32", "voxelsize = 1 1 1", "xras   = -1 0 0", "yras   = 0 0 -1", "zras   = 0 1 0", "cras   = 0 0 0", ""]  # fmt: skip
    tag = np.array([2, 0, 20], ">i4").tobytes() + "\n".join(volume).encode()
    for name, scale in (("lh.orig", 1.03125), ("lh.outer", 1.1875)):
        moved = (at * scale).astype(">f4")
        counts = np.array([len(at), len(faces)], ">i4").tobytes()
        (where / name).write_bytes(b"\xff\xff\xfecreated by larmorx\n\n" + counts + moved.tobytes() + faces.astype(">i4").tobytes() + tag)  # fmt: skip
    inside = np.flatnonzero(at[:, 0] < 6)
    (where / "lh.cortex.label").write_bytes("\n".join(["#!ascii label", str(len(inside)), *(f"{v}  0.0  0.0  0.0 0.0" for v in inside), ""]).encode())  # fmt: skip
    (where / "stats.dat").write_bytes("".join(f"{a} {b}\n" for a, b in _PLACE_STATS).encode())


@case("cli.freesurfer.mris_place_surface", covers=("cli:freesurfer mris_place_surface",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_place_surface``: the white surface, the pial one, their vertices that stay and
    their targets, the pial one on a T2 volume and on two at once, the first fall of the intensities, the edges' forces, large
    triangles, points, a segmentation to lie around, the darkest places, a subject's files; the maps; messages."""
    out: dict[str, Any] = {}
    same = "--adgws-in stats.dat --lh --invol brain.mgh --wm wm.mgh --seg aseg.mgh --o lh.out"
    pial = f"{same} --i lh.outer --pial --repulse-surf lh.outer --white-surf lh.outer --rip-label lh.cortex.label --pin-medial-wall lh.cortex.label"
    lines = [
        f"{same} --i lh.orig --white --nsmooth 5 --ripflag-out out.mgh", f"{pial} --local-max out.mgh", f"{same} --i lh.orig --white --no-rip --n_averages 1 --curv 0.5 --outvol out.mgh",
        "--curv-map lh.orig 2 3 lh.out", "--area-map lh.orig lh.out", "--thickness lh.orig lh.outer 4 2 lh.out", "--zzz", "--white --i lh.orig", "--nsmooth",
        f"{pial} --mmvol t2.mgh T2 --mm_max_inside 130 --local-max out.mgh", f"{same} --i lh.orig --white --n_averages 1 --first-peak-d1 --first-peak-d2 --hinge 50 --spring_nzr 20 --stopmask wm.mgh --local-max out.mgh",
        "--fit lh.orig brain.mgh lh.outer 0.3 100 50 1 1 lh.out",
        f"{pial} --white-surf lh.orig --mm-refine 2 T1 brain.mgh T2 t2.mgh --n_averages 2 --target out.mgh", f"{same} --i lh.orig --white --n_averages 1 --shrink 0.4 --tps 0.6 points.json 2 1 1 70 1 0.2 --tps-mask out.mgh", f"{pial} --cover-seg aseg.mgh --n_averages 2", f"{same} --i lh.orig --white --cbv-zero --n_averages 1",
        "--s head lh orig x --white --n_averages 1 --involname brain.mgh --segvolname aseg.mgh --adgws-out out.mgh",
    ]  # fmt: skip
    own = r"(?m)^(cd |setenv |mris_place_surface --).*\n|(VMPeak|VmPeak|host=|finished in|positioning took|#ET#|vno start| t=|\bt = ).*"
    with _fs_files(ctx):
        _place_head(ctx.dir)
        # points the surface shall pass through, and the head as a subject's folder
        near = [{"coordinates": {"x": 6, "y": 4 + k % 3, "z": k - 2}} for k in range(5)]
        (ctx.dir / "points.json").write_bytes(json.dumps({"points": near, "vox2ras": "tkreg"}).encode())  # fmt: skip
        for folder, name, of in (("surf", "lh.orig", "lh.orig"), ("mri", "brain.mgh", "brain.mgh"), ("mri", "aseg.mgh", "aseg.mgh"), ("mri", "brain.finalsurfs.mgz", "brain.mgh"), ("mri", "wm.mgz", "wm.mgh")):  # fmt: skip
            to = ctx.dir / "head" / folder / name
            to.parent.mkdir(parents=True, exist_ok=True)
            b = (ctx.dir / of).read_bytes()
            to.write_bytes(gzip.compress(b, mtime=0) if name.endswith("gz") else b)
        os.environ["SUBJECTS_DIR"] = "."
        for k, line in enumerate(lines):
            code, *streams = _core.cli_main(["larmorx", "--n-threads", "2", "freesurfer", "mris_place_surface", *line.split()], [], None)  # fmt: skip
            out.update(_status_outputs(f"{k}", (code, *(re.sub(own, r"\2", s) for s in streams))))
            for f in ("lh.out", "out.mgh", "head/surf/lh.x"):
                path = ctx.dir / f
                if path.is_file():
                    b = path.read_bytes()
                    # (a surface's first line names the user and the hour, its tags the machine; a volume's tags the call)
                    if b[:3] == b"\xff\xff\xfe" and (k < 3 or k > 8):
                        at = b.index(b"\n\n") + 2
                        b = b[at : at + 8 + 12 * int(np.frombuffer(b, ">i4", 2, at).sum())]
                    out[f"{k}:{f}"] = np.frombuffer(b, np.uint8)
                    path.unlink()
    return out


@case("cli.freesurfer.mris_autodet_gwstats", covers=("cli:freesurfer mris_autodet_gwstats",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_autodet_gwstats``: the intensities around one surface and around two, limits given, messages."""
    out: dict[str, Any] = {}
    same = "--o stats.out --i brain.mgh --wm wm.mgh"
    lines = [f"{same} --surf lh.orig", f"{same} --surfs lh.orig lh.outer -wlo 75 --max_csf 5", f"{same} --surf none", "--zzz", "--o x --i brain.mgh"]  # fmt: skip
    own = r"(?m)^(cd |setenv |mris_autodet_gwstats --).*\n|(VmPeak).*"
    with _fs_files(ctx):
        _place_head(ctx.dir)
        for k, line in enumerate(lines):
            code, *streams = _core.cli_main(["larmorx", "--n-threads", "2", "freesurfer", "mris_autodet_gwstats", *line.split()], [], None)  # fmt: skip
            out.update(_status_outputs(f"{k}", (code, *(re.sub(own, r"\2", s) for s in streams))))
            path = ctx.dir / "stats.out"
            if path.is_file():
                out[f"{k}:stats.out"] = np.frombuffer(path.read_bytes(), np.uint8)
                path.unlink()
    return out


@case("cli.freesurfer.mris_curvature", covers=("cli:freesurfer mris_curvature",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_curvature``: recon-all's two calls, every other map, the median, a volume, neighbours by the
    distance on a sphere, messages (FS-1608, FS-2261), a patch (FS-986), the surface as a polyhedron (FS-1609), a map on the sphere (FS-1622)."""
    out: dict[str, Any] = {}
    lines = [
        "-w lh.a", "-seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 lh.a", "-diff -ratio -contrast -neg -max -min -stretch -suffix .s -nbrs 3 lh.a", "-distance 9.5 -w -n -median lh.a",
        "-mgz -thresh 0.8 -w lh.a", "-distance 3 -w lh.alone", "-a", "-w lh.none", "-zzz lh.a", "-seed 7 -distances 100 2 lh.a",
        "-p -w -neg lh.part", "-p -seed 5 -distances 4 3 -stretch lh.part", "-curvs lh.a 2 out", "-k1k2 lh.a x out", "-nparam -n#1 -param map.mgh lh.sphere", "-param none.tif lh.a",
    ]  # fmt: skip
    with _fs_files(ctx):
        at, faces = _fs_octahedron(9, 5)
        for name, x in (("lh.a", at), ("lh.alone", at), ("lh.smoothwm", at * np.float32(0.875)), ("lh.sphere", _fs_octahedron(9, 6)[0] * 2)):  # fmt: skip
            if name == "lh.sphere":
                (ctx.dir / "other").mkdir()
            head = b"\xff\xff\xfecreated by larmorx\n\n" + np.array([len(x), len(faces)], ">i4").tobytes()  # fmt: skip
            (ctx.dir / name).write_bytes(head + x.astype(">f4").tobytes() + faces.astype(">i4").tobytes())  # fmt: skip
        (ctx.dir / "lh.alone").rename(ctx.dir / "other" / "lh.alone")
        shutil.copyfile(ctx.dir / "lh.a", ctx.dir / "lh.orig")
        kept = [v for v in range(len(at)) if at[v][2] > 0.5]
        (ctx.dir / "lh.part").write_bytes(struct.pack(">2i", -1, len(kept)) + b"".join(struct.pack(">i3f", v + 1, *at[v]) for v in kept))  # fmt: skip
        (ctx.dir / "map.mgh").write_bytes(struct.pack(">7i", 1, 8, 16, 3, 1, 3, 0) + bytes(256) + ((np.arange(384) * 37 % 101 + 1) / 8).astype(">f4").tobytes())  # fmt: skip
        given = {p.name for p in ctx.dir.iterdir()}
        for k, line in enumerate(lines):
            words = line.replace("lh.alone", "other/lh.alone").split()
            code, *streams = _core.cli_main(["larmorx", "--n-threads", "3", "freesurfer", "mris_curvature", *words], [], None)  # fmt: skip
            out.update(_status_outputs(f"{k}", (code, *streams)))
            for path in sorted(p for p in ctx.dir.iterdir() if p.name not in given):
                b = path.read_bytes()
                # (a volume's tags hold the call and the machine's name)
                b = gzip.decompress(b)[: 284 + 4 * len(at)] if path.suffix == ".mgz" else b
                out[f"{k}:{path.name}"] = np.frombuffer(b, np.uint8)
                path.unlink()
    return out


def _expand_head(where: Path) -> tuple[np.ndarray, np.ndarray]:
    """A surface for ``mris_expand`` with what its folder needs: the one outside it (at one place along a cap), the sphere it was unfolded
    on, the thickness; a map of shares, a label, a volume bright inside. Whole numbers, quotients and roots only."""
    at, faces = _fs_octahedron(6, 5)
    counts = np.array([len(at), len(faces)], ">i4").tobytes()
    geometry = ["valid = 1", "filename = t1.mgh", "volume = 24 24 24", "voxelsize = 1 1 1", "xras   = -1 0 0", "yras   = 0 0 -1", "zras   = 0 1 0", "cras   = 0 0 0", ""]  # fmt: skip
    tag = np.array([2, 0, 20], ">i4").tobytes() + "\n".join(geometry).encode()
    far = np.where(at[:, 1] > 4, np.float32(0), np.float32(0.25))
    turned = at + at[:, [2, 0, 1]] * np.array([1, -1, 1], np.float32) / 16
    sphere = turned / np.sqrt((turned * turned).sum(1))[:, None] * np.float32(100)
    for name, x in (("lh.a", at), ("lh.pial", at + at * far[:, None]), ("lh.sphere", sphere)):
        (where / name).write_bytes(b"\xff\xff\xfecreated by larmorx\n\n" + counts + x.astype(">f4").tobytes() + faces.astype(">i4").tobytes() + tag)  # fmt: skip
    (where / "lh.thickness").write_bytes(b"\xff\xff\xff" + counts + np.array([1], ">i4").tobytes() + (far * 6).astype(">f4").tobytes())  # fmt: skip
    way = b"\0\1" + np.array([1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0], ">f4").tobytes()
    square = sum(c * c for c in np.meshgrid(*[np.arange(24) - 12] * 3, indexing="ij"))
    for name, size, kind, x in (("map.mgh", (len(at), 1, 1), 3, (np.arange(len(at)) % 5 / 8 + 0.25).astype(">f4")), ("t1.mgh", (24, 24, 24), 0, np.clip(170 - 3 * square, 0, 150).astype(np.uint8))):  # fmt: skip
        (where / name).write_bytes((np.array([1, *size, 1, kind, 0], ">i4").tobytes() + way).ljust(284, b"\0") + x.tobytes(order="F"))  # fmt: skip
    inside = np.flatnonzero(at[:, 0] > -2)
    (where / "part.label").write_bytes("\n".join(["#!ascii label", str(len(inside)), *(f"{v}  0.0  0.0  0.0 0.0" for v in inside), ""]).encode())  # fmt: skip
    return at, faces


@case("cli.freesurfer.mris_expand", covers=("cli:freesurfer mris_expand",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_expand``: sMRIPrep's call, each vertex's own share with two surfaces on the way, every weight at once, a
    label (FS-2059), the intensity a vertex stops at, the shares behind ``-thickness``, no averages (FS-2060), a surface without a sphere (FS-2380),
    messages (FS-2062, FS-2063), the snapshots and the log of ``-w``."""
    out: dict[str, Any] = {}
    lines = [
        "-thickness lh.a 0.5 lh.out", "-tmap map.mgh -navgs 1 0 -n 2 -a 1 lh.a 0.5 lh.part", "-navgs 4 1 -s 0.2 -curv 0.3 -nspring 0.1 -tspring 0.1 -spring_norm 0.1 -angle 0.05 -convex 0.1 -norm 0.2 -max_spring 0.05 lh.a 1 lh.out",
        "-thickness -navgs 1 0 -label part.label lh.a 1 lh.out", "-thickness -navgs 1 1 -s 0.1 -intensity 60 t1.mgh lh.a 1 lh.out", "-tmap map.mgh -thickness -navgs 1 0 -t 0.5 lh.a -0.5 lh.out", "-navgs 0 0 lh.a 0.5 lh.out", "-w 9 -v 3 -navgs 1 0 lh.a 0.3 lh.out",
        "-thickness other/lh.a 0.5 lh.out", "-n 0 lh.a 1 lh.out", "-navgs 3", "-zz lh.a 1 lh.out", "", "-w 30 -thickness -navgs 1 0 lh.a 0.5 lh.out",
    ]  # fmt: skip
    with _fs_files(ctx):
        at, _faces = _expand_head(ctx.dir)
        (ctx.dir / "other").mkdir()
        for name in ("lh.a", "lh.pial", "lh.thickness"):
            shutil.copyfile(ctx.dir / name, ctx.dir / "other" / name)
        given = {p.name for p in ctx.dir.iterdir()}
        for k, line in enumerate(lines):
            code, *streams = _core.cli_main(["larmorx", "--n-threads", "3", "freesurfer", "mris_expand", *line.split()], [], None)  # fmt: skip
            # (the time it took and its peak memory)
            streams = [re.sub(r"VmPeak \d+|took .*", "*", s) for s in streams]
            out.update(_status_outputs(f"{k}", (code, *streams)))
            for path in sorted(p for p in ctx.dir.iterdir() if p.name not in given):
                b = path.read_bytes()
                if path.suffix == ".log" or path.name == "lh..out":
                    out[f"{k}:{path.name}"] = b
                    path.unlink()
                    continue
                if path.suffix == ".mgz":
                    b = gzip.decompress(b)[284 : 284 + 4 * len(at)]
                else:
                    # (the first line names the user and the hour, the tags the machine)
                    at_ = b.index(b"\n\n") + 10
                    b = b[at_ : at_ + 12 * len(at)]
                out[f"{k}:{path.name}"] = np.frombuffer(b, np.uint8)
                path.unlink()
    return out


def _anatomical_subject(where: Path) -> None:
    """A subject ``s`` for ``mris_anatomical_stats``: two hemispheres of whole numbers and eighths, their thickness, an annotation of four
    regions, a label of the cortex, the brain's volumes and the transform to the atlas."""
    big = lambda *v: np.array(v, ">i4").tobytes()  # noqa: E731
    word = lambda t: big(len(t) + 1) + t.encode() + b"\0"  # noqa: E731
    for d in ("surf", "label", "stats", "mri/transforms"):
        (where / "s" / d).mkdir(parents=True)
    for seed, side in enumerate(("lh", "rh"), 3):
        at, faces = _fs_octahedron(7, seed)
        for name, by in (("white", 3), ("pial", 3.75)):
            body = (at * by).astype(">f4").tobytes() + faces.astype(">i4").tobytes()
            (where / f"s/surf/{side}.{name}").write_bytes(b"\xff\xff\xfecreated by larmorx\n\n" + big(len(at), len(faces)) + body)  # fmt: skip
        thick = (np.random.default_rng(seed).integers(4, 40, len(at)) / 8).astype(">f4")
        (where / f"s/surf/{side}.thickness").write_bytes(b"\xff\xff\xff" + big(len(at), len(faces), 1) + thick.tobytes())  # fmt: skip
        colours = {"unknown": (25, 5, 25), "one": (10, 200, 30), "corpuscallosum": (120, 70, 50), "two": (200, 20, 60)}  # fmt: skip
        number = [r | g << 8 | b << 16 for r, g, b in colours.values()]
        of = np.array(number)[(at[:, 0] > 0) * 1 + (at[:, 1] > 2) * 2]
        table = big(1, -2, 4) + word("made.ctab") + big(4) + b"".join(big(k) + word(n) + big(*c, 0) for k, (n, c) in enumerate(colours.items()))  # fmt: skip
        body = np.stack([np.arange(len(at)), of], 1).astype(">i4").tobytes()
        (where / f"s/label/{side}.regions.annot").write_bytes(big(len(at)) + body + table)
        kept = np.flatnonzero(at[:, 2] > -3)
        (where / f"s/label/{side}.cortex.label").write_text(f"#!ascii label  , from subject s vox2ras=TkReg\n{len(kept)}\n" + "".join(f"{v}  0  0  0 0\n" for v in kept))  # fmt: skip
    names = ("BrainSeg, BrainSegVol", "BrainSegNotVent, BrainSegVolNotVent", "SupraTentorial, SupraTentorialVol", "SupraTentorialNotVent, SupraTentorialVolNotVent", "SubCortGray, SubCortGrayVol", "lhCortex, lhCortexVol", "rhCortex, rhCortexVol", "Cortex, CortexVol", "TotalGray, TotalGrayVol",
             "lhCerebralWhiteMatter, lhCerebralWhiteMatterVol", "rhCerebralWhiteMatter, rhCerebralWhiteMatterVol", "CerebralWhiteMatter, CerebralWhiteMatterVol", "Mask, MaskVol", "SupraTentorialNotVentVox, SupraTentorialVolNotVentVox", "BrainSegNotVentSurf, BrainSegVolNotVentSurf", "VentricleChoroidVol, VentricleChoroidVol")  # fmt: skip
    (where / "s/stats/brainvol.stats").write_text("".join(f"# Measure {n}, a volume, {1000 * k}.500000, mm^3\n" for k, n in enumerate(names, 1)))  # fmt: skip
    (where / "s/mri/transforms/talairach.xfm").write_text("MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n 1.25 0 0 1\n 0 1.125 0 -2\n 0 0 1.25 3;\n")  # fmt: skip


def _anatomical_lines(text: str) -> str:
    """What ``mris_anatomical_stats`` writes without its times, the machine and the folder."""
    own = ("Time ", "exec_time_sec", "# CreationTime", "# sysname", "# hostname", "# machine", "# user", "# AnnotationFileTimeStamp", "# SUBJECTS_DIR", "# cmdline")  # fmt: skip
    return "".join(x for x in text.splitlines(True) if not x.startswith(own))


@case("cli.freesurfer.mris_anatomical_stats", covers=("cli:freesurfer mris_anatomical_stats",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_anatomical_stats``: recon-all's call, each vertex's own volume, a smoothed thickness in a range, a label
    with its log, the whole hemisphere, messages (FS-1635, FS-1636, FS-1638)."""
    out: dict[str, Any] = {}
    lines = [
        "-no-th3 -mgz -cortex s/label/lh.cortex.label -f t.txt -b -a s/label/lh.regions.annot -c c.txt s lh white", "-b -a regions -nsmooth 2 -i 1 3 -f t.txt -noglobal s rh pial",
        "-l s/label/lh.cortex.label -log l.txt -crosscheck -cortex s/label/lh.cortex.label -f t.txt s lh", "s rh pial", "-t none s lh", "-nsmooth", "s", "-l none s lh",
    ]  # fmt: skip
    with _fs_files(ctx):
        _anatomical_subject(ctx.dir)
        os.environ["SUBJECTS_DIR"] = "."
        given = {p.name for p in ctx.dir.iterdir()}
        for k, line in enumerate(lines):
            code, said, err = _core.cli_main(["larmorx", "--n-threads", "3", "freesurfer", "mris_anatomical_stats", *line.split()], [], None)  # fmt: skip
            out.update(_status_outputs(f"{k}", (code, _anatomical_lines(said), err)))
            for path in sorted(p for p in ctx.dir.iterdir() if p.name not in given):
                out[f"{k}:{path.name}"] = _anatomical_lines(path.read_text()).encode()
                path.unlink()
    return out


@case("cli.freesurfer.mris_remesh", covers=("cli:freesurfer mris_remesh",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_remesh``: recon-all's call, an edge length, a count of vertices and one that is not reached (FS-1520), a
    mean area, an open surface (FS-535), messages (FS-1521, FS-1522)."""
    out: dict[str, Any] = {}
    lines = [
        "--remesh --iters 3 -i lh.a -o lh.out", "--edge-len 2 --iters 2 -i lh.a -o lh.out", "--nvert 60 --iters 2 -i lh.a -o lh.out", "--nvert 40 --iters 0 -i lh.a -o lh.out", "--desired-face-area 9 -i lh.a -o lh.out",
        "--remesh --iters 1 -i lh.open -o lh.out", "--desired-face-area 0 -i lh.a -o lh.out", "--remesh --iters 1 -i lh.a -o no/lh.out", "--remesh -i lh.none -o lh.out", "-i lh.a -o lh.out", "--remesh", "--nvert x -i lh.a -o lh.out",
    ]  # fmt: skip
    with _fs_files(ctx):
        at, faces = _fs_octahedron(6, 5)
        for name, kept in (("lh.a", faces), ("lh.open", faces[2:])):
            head = b"\xff\xff\xfecreated by larmorx\n\n" + np.array([len(at), len(kept)], ">i4").tobytes()  # fmt: skip
            (ctx.dir / name).write_bytes(head + at.astype(">f4").tobytes() + kept.astype(">i4").tobytes())  # fmt: skip
        for k, line in enumerate(lines):
            r = _core.cli_main(["larmorx", "--n-threads", "3", "freesurfer", "mris_remesh", *line.split()], [], None)  # fmt: skip
            out.update(_status_outputs(f"{k}", r))
            made = ctx.dir / "lh.out"
            if made.is_file():
                b = made.read_bytes()
                # (its first line names who made it)
                out[f"{k}:lh.out"] = b[b.index(b"\n\n") :]
                made.unlink()
    return out


@case("cli.freesurfer.mris_smooth", covers=("cli:freesurfer mris_smooth",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_smooth``: recon-all's two calls, the maps and their names, the rescaling, the vertices that bend most
    alone (``-gt``) and drawn to their neighbours (``-g``), messages (FS-1137, FS-1138)."""
    out: dict[str, Any] = {}
    lines = [
        "-nw -seed 1234 lh.a lh.out", "-n 3 -nw -seed 1234 lh.a lh.out", "-n 2 -a 3 -normalize -r -c bend -b size lh.a lh.out", "-gt 0.8 -p 2 -d 1 lh.a lh.out",
        "-g 5 4 -m 0.5 -n 1 -nw lh.a lh.out", "-g 5 3 -n 1 -nw lh.a lh.out", "-n 1 -nbrs 1 lh.a lh.out", "-n 3 lh.a", "-n", "-nw lh.none lh.out", "-zzz lh.a lh.out",
    ]  # fmt: skip
    with _fs_files(ctx):
        at, faces = _fs_octahedron(9, 5)
        head = b"\xff\xff\xfecreated by larmorx\n\n" + np.array([len(at), len(faces)], ">i4").tobytes()  # fmt: skip
        (ctx.dir / "lh.a").write_bytes(head + at.astype(">f4").tobytes() + faces.astype(">i4").tobytes())  # fmt: skip
        given = {p.name for p in ctx.dir.iterdir()}
        for k, line in enumerate(lines):
            code, *streams = _core.cli_main(["larmorx", "--n-threads", "3", "freesurfer", "mris_smooth", *line.split()], [], None)  # fmt: skip
            out.update(_status_outputs(f"{k}", (code, *streams)))
            for path in sorted(p for p in ctx.dir.iterdir() if p.name not in given):
                b = path.read_bytes()
                if path.name == "lh.out":
                    # (the creator's line names the user and the hour, the tags the machine)
                    at_ = b.index(b"\n\n") + 2
                    b = b[at_ : at_ + 8 + 12 * int(sum(np.frombuffer(b, ">i4", 2, at_)))]
                out[f"{k}:{path.name}"] = np.frombuffer(b, np.uint8)
                path.unlink()
    return out


@case("py.freesurfer.mris_anatomical_stats", covers=("lx.freesurfer.mris_anatomical_stats",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_anatomical_stats`` of an annotation's regions: the table's columns, the brain's measures, the colours."""
    _anatomical_subject(ctx.dir)
    room: dict[str, Any] = {"subjects_dir": ctx.dir, "n_threads": 2, "implementation": "clean-room"}
    r = lx.freesurfer.mris_anatomical_stats("s", "lh", surface="white", annotation=ctx.dir / "s/label/lh.regions.annot", cortex=ctx.dir / "s/label/lh.cortex.label", color_table=True, th3=False, **room)  # fmt: skip
    names = " ".join(str(n) for n in r.table.columns["StructName"])
    out: dict[str, Any] = {"names": names.encode(), "colours": str(r.color_table).encode()}
    out |= {k: np.asarray(v) for k, v in r.table.columns.items() if k != "StructName"}
    measures = {k: float(m.value) for k, m in r.table.measures.items()}
    return out | {"measures": np.array([measures[k] for k in sorted(measures)])}


@case("py.freesurfer.mris_autodet_gwstats", covers=("lx.freesurfer.mris_autodet_gwstats",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_autodet_gwstats``: the limits around one surface in memory, and around two files' to a file."""
    _place_head(ctx.dir)
    room: dict[str, Any] = {
        "wm": ctx.dir / "wm.mgh",
        "implementation": "clean-room",
        "n_threads": 2,
    }
    one = lx.freesurfer.mris_autodet_gwstats(ctx.dir / "brain.mgh", surf=lx.freesurfer.read_surface(ctx.dir / "lh.orig"), **room)  # fmt: skip
    two = lx.freesurfer.mris_autodet_gwstats(ctx.dir / "brain.mgh", ctx.dir / "two.dat", surfs=(ctx.dir / "lh.orig", ctx.dir / "lh.outer"), max_csf=5, **room)  # fmt: skip
    return {"one": str(one.output).encode(), "two": Path(two.output).read_bytes()}


@case("py.freesurfer.mris_curvature", covers=("lx.freesurfer.mris_curvature",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_curvature`` of a surface in memory: both curvatures and every other map; recon-all's second call; a map on
    the sphere read at a surface's vertices; a patch."""
    at, faces = _fs_octahedron(9, 5)
    given = lx.freesurfer.Surface(at, faces, "lh")
    room: dict[str, Any] = {"implementation": "clean-room", "n_threads": 2}
    r = lx.freesurfer.mris_curvature(given, write=True, larger=True, smaller=True, between=True, quotient=True, by_sum=True, **room)  # fmt: skip
    drawn = lx.freesurfer.mris_curvature(given, write=True, normalize=True, averages=5, thresh=0.999, distances=(10, 10), seed=1234, **room)  # fmt: skip
    (ctx.dir / "map.mgh").write_bytes(struct.pack(">7i", 1, 8, 16, 3, 1, 3, 0) + bytes(256) + ((np.arange(384) * 37 % 101 + 1) / 8).astype(">f4").tobytes())  # fmt: skip
    ball = lx.freesurfer.Surface(_fs_octahedron(9, 6)[0] * 2, faces, "lh")
    mapped = lx.freesurfer.mris_curvature(ball, map=ctx.dir / "map.mgh", **room)
    lx.freesurfer.write_surface(given, ctx.dir / "lh.orig")
    kept = [v for v in range(len(at)) if at[v][2] > 0.5]
    (ctx.dir / "lh.part").write_bytes(struct.pack(">2i", -1, len(kept)) + b"".join(struct.pack(">i3f", v + 1, *at[v]) for v in kept))  # fmt: skip
    part = lx.freesurfer.mris_curvature(ctx.dir / "lh.part", patch=True, write=True, **room)  # fmt: skip
    names = ("mean", "gaussian", "maximum", "minimum", "difference", "ratio", "contrast")
    drawn_out = {"drawn mean": drawn.mean, "drawn gaussian": drawn.gaussian}
    return {k: getattr(r, k) for k in names} | drawn_out | {"mapped": mapped.parameterized, "patch mean": Path(part.mean).read_bytes()}  # fmt: skip


@case("py.freesurfer.mris_expand", covers=("lx.freesurfer.mris_expand",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_expand``: half the thickness of a subject's surface, as fMRIPrep has it; a surface in memory by a distance."""
    at, faces = _expand_head(ctx.dir)
    room: dict[str, Any] = {"implementation": "clean-room", "n_threads": 2}
    middle = lx.freesurfer.mris_expand(ctx.dir / "lh.a", 0.5, thickness=True, averages=(2, 0), **room)  # fmt: skip
    moved = lx.freesurfer.mris_expand(lx.freesurfer.Surface(at, faces, "lh"), 0.75, spring=0.2, averages=(2, 1), **room)  # fmt: skip
    return {"middle": middle.output.vertices, "moved": moved.output.vertices}


@case("py.freesurfer.mris_remesh", covers=("lx.freesurfer.mris_remesh",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_remesh`` of a surface in memory: even triangles, then fewer of them."""
    at, faces = _fs_octahedron(6, 5)
    given = lx.freesurfer.Surface(at, faces, "lh")
    room: dict[str, Any] = {"implementation": "clean-room", "n_threads": 2}
    even = lx.freesurfer.mris_remesh(given, remesh=True, iters=3, **room).output
    fewer = lx.freesurfer.mris_remesh(even, nvert=60, iters=2, **room).output
    return {"vertices": even.vertices, "faces": even.faces, "fewer": fewer.vertices, "fewer_faces": fewer.faces}  # fmt: skip


@case("py.freesurfer.mris_smooth", covers=("lx.freesurfer.mris_smooth",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_smooth`` of a surface in memory with its maps; the vertices that bend most drawn to their neighbours."""
    at, faces = _fs_octahedron(9, 5)
    given = lx.freesurfer.Surface(at, faces, "lh")
    room: dict[str, Any] = {"implementation": "clean-room", "n_threads": 2}
    r = lx.freesurfer.mris_smooth(given, iterations=3, averages=2, **room)
    drawn = lx.freesurfer.mris_smooth(given, iterations=1, gaussian_norm=(5, 4), momentum=0.5, surface_alone=True, **room)  # fmt: skip
    return {"vertices": r.output.vertices, "curvature": r.curvature, "area": r.area, "drawn": drawn.output.vertices}  # fmt: skip


@case("py.freesurfer.mris_place_surface", covers=("lx.freesurfer.mris_place_surface",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_place_surface``: the white surface from files, the pial one from that surface in memory,
    with where the image changes most along each normal."""
    _place_head(ctx.dir)
    head = {k: ctx.dir / v for k, v in (("invol", "brain.mgh"), ("wm", "wm.mgh"), ("seg", "aseg.mgh"), ("adgws_in", "stats.dat"))}  # fmt: skip
    room: dict[str, Any] = {"lh": True, "subjects_dir": ctx.dir, "n_threads": 2, "implementation": "clean-room"}  # fmt: skip
    white = lx.freesurfer.mris_place_surface(ctx.dir / "lh.orig", white=True, nsmooth=5, n_averages=1, **head, **room)  # fmt: skip
    outer = lx.freesurfer.mris_place_surface(white.output, pial=True, repulse_surf=white.output, white_surf=white.output, local_max=True, **head, **room)  # fmt: skip
    return {"white": white.output.vertices, "faces": white.output.faces, "pial": outer.output.vertices, "local_max": np.asarray(outer.local_max)}  # fmt: skip


@case("cli.freesurfer.mris_sphere", covers=("cli:freesurfer mris_sphere",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_sphere``: recon-all's two calls, the same operation by operation (every energy told), other steps and
    terms, a mirror and a radius, messages, recon-all's calls with ``reproduce``."""
    out: dict[str, Any] = {}
    energies = "FREESURFER_logSSE"
    lines = [
        "-seed 1234 lh.a lh.out", "-q -p 6 -a 128 -seed 1234 lh.a lh.out", "+-seed 1 -a 4 lh.b lh.out", "+-q -seed 1 -a 4 -in 20 lh.b lh.out", "-seed 1 -lm -n 2 -a 1 lh.b lh.out", "-seed 1 -m 0.5 -n 2 -a 1 -curv 0.2 -parea 0.1 -angle 0.1 lh.b lh.out",
        "-seed 1 -n 1 -a 0 -left-right-reverse -radius 60 -no-vol-geom lh.b lh.out", "-seed 1 -a 0 -n 1 -nldist 0.5 lh.b lh.out", "", "-zzz", "-a", "!-a", "-w 3 -seed 1 -q -in 4 -n 1 -a 0 lh.b lh.out", "lh.none lh.out",
        "!-seed 1234 -a 16 lh.a lh.out", "!-q -p 6 -a 16 -seed 1234 lh.a lh.out",
        "-debug -v 20 -seed 1 -a 0 -n 1 lh.b lh.out", "-expand 0.3 -q -seed 1 -in 2 -n 1 -a 0 lh.b lh.out",
    ]  # fmt: skip
    with _fs_files(ctx):
        for seed, name in enumerate(("lh.a", "lh.b", "lh.smoothwm"), 2):
            at, faces = _fs_octahedron(6, seed)
            head = b"\xff\xff\xfecreated by larmorx\n\n" + np.array([len(at), len(faces)], ">i4").tobytes()  # fmt: skip
            (ctx.dir / name).write_bytes(head + at.astype(">f4").tobytes() + faces.astype(">i4").tobytes())  # fmt: skip
        for k, line in enumerate(lines):
            globals_ = ["--n-threads", "2", *(["--upstream-defects", "reproduce"] if line[:1] == "!" else [])]  # fmt: skip
            words = line.lstrip("!+").split()
            os.environ.pop(energies, None)
            if line[:1] == "+":
                os.environ[energies] = "1"
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", "mris_sphere", *words], [], None)  # fmt: skip
            hidden = r"VmPeak +\d+|took .*|FSRUNTIME@.*"
            streams = [re.sub(hidden, "", s) for s in streams]
            out.update(_status_outputs(f"{k}", (code, *streams)))
            path = ctx.dir / "lh.out"
            if path.is_file():
                b = path.read_bytes()
                at = b.index(b"\n\n") + 2
                many = 8 + 12 * sum(np.frombuffer(b, ">i4", 2, at))
                out[f"{k}:sphere"] = np.frombuffer(b[at : at + int(many)], np.uint8)
                path.unlink()
            log = ctx.dir / "lh.out.out"
            if log.is_file():
                out[f"{k}:log"] = np.frombuffer(re.sub(r"took .*", "", log.read_text()).encode(), np.uint8)  # fmt: skip
                log.unlink()
    return out


def _fs_registration(where: Path, n: int, cols: int) -> None:
    """What ``mris_register`` reads: a sphere of ``4 n n + 2`` vertices, its folded surface, its depth and a curvature, a map of ``cols``
    columns for three features; whole numbers and square roots only."""
    at, faces = _fs_octahedron(n, 1)
    wave = lambda x, every: np.abs(4 * ((x % every) / every) - 2) - 1  # noqa: E731
    size = np.sqrt((at.astype(np.float64) ** 2).sum(1, keepdims=True))
    folds = wave(np.rint(2 * at[:, 0] + 3 * at[:, 1] - at[:, 2]), 2 * n)
    head = b"\xff\xff\xfecreated by larmorx\n\n" + np.array([len(at), len(faces)], ">i4").tobytes()  # fmt: skip
    for name, r in (("lh.sphere", 100), ("lh.smoothwm", (40 + 8 * folds)[:, None])):
        (where / name).write_bytes(head + (at / size * r).astype(">f4").tobytes() + faces.astype(">i4").tobytes())  # fmt: skip
    for name, v in (("lh.sulc", 3 * folds + 0.25), ("lh.inflated.H", 0.1 * wave(np.rint(at[:, 1] * 3), 9))):  # fmt: skip
        head = b"\xff\xff\xff" + np.array([len(at), len(faces), 1], ">i4").tobytes()
        (where / name).write_bytes(head + v.astype(">f4").tobytes())
    v, u = np.meshgrid(np.arange(2 * cols), np.arange(cols), indexing="ij")
    every = cols // 2
    maps = []
    for k in range(0, 9, 3):
        mean = wave(2 * u + 3 * v + 5 * k, 4 * every) + 0.5 * wave(v - 3 * u, 2 * every)
        maps += [mean, 0.6 + 0.4 * wave(u + v + k, every), np.full_like(mean, 40)]
    size = np.array([1, cols, 2 * cols, 9, 1, 3, 0], ">i4").tobytes().ljust(284, b"\0")
    (where / "map.mgh").write_bytes(size + np.stack(maps).astype(">f4").tobytes())
    # (a quarter of a turn, with a shift and a scale)
    rows = "0 -1.25 0 3\n1.25 0 0 -4\n0 0 1.25 5\n0 0 0 1\n"
    ends = "".join(f"{w} volume info\nvalid = 1  # volume info valid\nfilename = {w}.mgz\nvolume = 64 64 64\nvoxelsize = 1 1 1\nxras   = -1 0 0\nyras   = 0 0 -1\nzras   = 0 1 0\ncras   = {c} 2 3\n" for w, c in (("src", 1), ("dst", 4)))  # fmt: skip
    (where / "turn.lta").write_text(f"type      = 1\nnxforms   = 1\nmean      = 0 0 0\nsigma     = 10000\n1 4 4\n{rows}{ends}subject none\n", newline="\n")  # fmt: skip


@case("cli.freesurfer.mris_register", covers=("cli:freesurfer mris_register",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_register``: recon-all's call on a map of the atlas's size, and operation by operation on a small one (every
    energy told), other features, steps and searches, a jacobian, messages; the same with ``reproduce``."""
    out: dict[str, Any] = {}
    energies = "FREESURFER_logSSE"
    files, small = "lh.sphere large/map.mgh lh.out", "lh.sphere map.mgh lh.out"
    lines = [
        f"-curv {files}", f"-n 3 -a 64 -norot -nocurv {files}", f"+-n 2 -a 4 {small}", f"!+-n 1 -a 16 -median -norot {small}", f"+-n 1 -a 256 -inflated -jacobian lh.jac {small}", f"-n 1 -a 4 -search -reverse -nocurv {small}",
        f"-n 1 -a 4 -m 0.5 -spring 0.2 -corr 2 -sigma 2 -nosulc -norot {small}", "", "-zzz", "-a", "!-a", "-vector", f"-overlay x 1 {small}", f"-curv1 none {small}", f"!-curv1 none {small}", f"-sreg none {small}", f"lh.none {small}",
        f"-n 1 -a 1 -norot -reg turn.lta {small}", f"+-n 1 -a 1 -norot -addframe 1 2 1 0 -addframe 2 0 1 0 {small}", f"!-n 1 -a 1 -dist 0 -addframe 1 1 1 0 {small}", f"+-n 1 -a 1 -dist 0 -sigma 2 -init -nangles 2 -min_degrees 8 -addframe 1 1 1 0.2 {small}",
    ]  # fmt: skip
    with _fs_files(ctx):
        (ctx.dir / "large").mkdir()
        _fs_registration(ctx.dir / "large", 6, 256)
        _fs_registration(ctx.dir, 5, 32)
        for k, line in enumerate(lines):
            globals_ = ["--n-threads", "2", *(["--upstream-defects", "reproduce"] if line[:1] == "!" else [])]  # fmt: skip
            words = line.lstrip("!+").split()
            os.environ.pop(energies, None)
            if "+" in line[:2]:
                os.environ[energies] = "1"
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", "mris_register", *words], [], None)  # fmt: skip
            hidden = r"(?m)VmPeak +\d+|took .*|FSRUNTIME@.*|^cwd .*$|starting=.*|done +[\d.]+ min"
            streams = [re.sub(hidden, "", s) for s in streams]
            out.update(_status_outputs(f"{k}", (code, *streams)))
            for name in ("lh.out", "lh.jac"):
                path = ctx.dir / name
                if path.is_file():
                    b = path.read_bytes()
                    at = b.index(b"\n\n") + 2 if name == "lh.out" else 0
                    many = 8 + 12 * sum(np.frombuffer(b, ">i4", 2, at)) if at else len(b)
                    out[f"{k}:{name}"] = np.frombuffer(b[at : at + int(many)], np.uint8)
                    path.unlink()
    return out


#: The lines of a script's log that are the moment's or the machine's.
_SCRIPT_HIDDEN = (
    r"(?m)^(cd|cwd|pid|Linux|Darwin|Windows_NT|Started at|Ended   at|Ended at|#@# Surf Reg ..|\S+-Run-Time-\S+|FSRUNTIME@|#VMPC#|registration took) .*$|"
    r"^(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun) .*$|elapsed since .*|(?:starting=|done) *[\d.]+ min|TimeStamp: \S+|VmPeak +\d+|"
    r"^(sysname|hostname|machine|user|seed) .*$|segmentation took .*"
)


def _fs_script(ctx: Context, script: str, lines: Sequence[str], left: Sequence[str]) -> dict[str, Any]:  # fmt: skip
    """The answers of a script of FreeSurfer's to the lines, `!` before one: the defects reproduced; its logs, and the files that ``left``
    names by patterns, each taken away afterwards. FreeSurfer's own folder is ``fsh``; `fs_time`, whose lines are Linux's, is off."""
    out: dict[str, Any] = {}
    here = {os.fspath(p) for d in (ctx.dir, ctx.dir.resolve()) for p in (d, d.as_posix())}

    def masked(text: str) -> str:
        for name in sorted(here, key=len, reverse=True):
            text = text.replace(name + os.sep, "<dir>/").replace(name, "<dir>")
        text = re.sub(
            r"(tmpdir\.(?:label-cortex|seg2cc)\.|tmp\.pctsurfcon\.|tmp\.fslregister\.|reg0\.|mni152reg\.)[\d.]+",
            r"\1*",
            re.sub(_SCRIPT_HIDDEN, r"\1\2 *", text),
        )
        text = re.sub(r"\btmp\.\w{6}\b", "tmp.XXXXXX", text)
        # (a slow machine's minutes: told only where they are more than one)
        text = re.sub(r"(?m)^larmorx: .*FS-1504.*\n", "", text)
        # (a line that is the machine's name)
        text = re.sub(r"(?m)^(fslregister 8\.2\.0\n).*$", r"\1<machine>", text)
        # (`uname`'s line begins with the system's name)
        return re.sub(r"(?m)^(Linux|Darwin|Windows_NT) \*$", "<system> *", text)

    given = {
        "FREESURFER_HOME": "fsh", "FREESURFER": "fsh", "SUBJECTS_DIR": ".", "FS_TIME_ALLOW": "0", "HOST": "somewhere", "USER": "someone", "HOME": "/nowhere", "TZ": "UTC", "LC_ALL": "C",
        "LARMORX_OFFLINE": "1",
    }  # fmt: skip
    with _fs_files(ctx):
        for name in (
            "PWD",
            "FS_V8_XOPTS",
            "FS_GII",
            "PBS_JOBID",
            "SLURM_JOB_ID",
            "FREESURFER_SEED",
            "FSLDIR",
        ):
            os.environ.pop(name, None)
        for k, line in enumerate(lines):
            globals_ = ["--n-threads", "2", *(["--upstream-defects", "reproduce"] if line[:1] == "!" else [])]  # fmt: skip
            words = shlex.split(line.lstrip("!"))
            os.environ.update(given)
            while words and re.match(r"[A-Z0-9_]+=", words[0]):
                name, _, value = words.pop(0).partition("=")
                os.environ[name] = value
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", script, *words], [], None)  # fmt: skip
            for name in ("FS_V8_XOPTS", "FS_GII", "FREESURFER_SEED", "FSLDIR"):
                os.environ.pop(name, None)
            out.update(_status_outputs(f"{k}", (code, *map(masked, streams))))
            for log in sorted(ctx.dir.rglob("*.log")):
                name = re.sub(r"Y\d{4}\S*M\d\d(?=\.log)", "<minute>", log.relative_to(ctx.dir).as_posix())  # fmt: skip
                text = masked(log.read_bytes().decode()).encode()
                out[f"{k}:{name}"] = np.frombuffer(text, np.uint8)
                log.unlink()
            for path in sorted({p for pattern in left for p in ctx.dir.glob(pattern)}):
                b = path.read_bytes()
                if b[:3] == b"\xff\xff\xfe":
                    # (a surface: without the lines that name its maker and its command)
                    at = b.index(b"\n\n") + 2
                    b = b[at : at + int(8 + 12 * sum(np.frombuffer(b, ">i4", 2, at)))]
                if path.suffix in (".mgh", ".mgz"):
                    # (a volume: its content, without the command lines in its tags, which name the machine)
                    b = gzip.decompress(b) if b[:2] == b"\x1f\x8b" else b
                    b = re.sub(rb"\0\0\0\x03.{8}ProgramName: .*?CompilerVersion: [^\0]*", b"<command line>", b, flags=re.DOTALL)  # fmt: skip
                    for name in sorted(here, key=len, reverse=True):
                        # (a colour table's file, its name after its length)
                        named = b".{4}" + re.escape(name.encode()) + rb"[/\\]([^\0]*)\0"
                        b = re.sub(named, rb"<dir>/\1", b, flags=re.DOTALL)
                if path.suffix == ".gii":
                    # (who wrote it, and when)
                    b = re.sub(rb"(\[(?:UserName|Date)\]\]></Name>\s*<Value><!\[CDATA\[)[^\]]*", rb"\1*", b)  # fmt: skip
                if path.suffix == ".lta":
                    b = re.sub(rb"(?m)^(#|filename).*\n", b"", b)
                if path.suffix == ".stats":
                    # (a table of statistics: without the lines that describe the run)
                    b = re.sub(rb"(?m)^# (cmdline|ColorTable|sysname|hostname|machine|user|SUBJECTS_DIR|\S*Time[Ss]tamp).*\n", b"", b)  # fmt: skip
                out[f"{k}:{path.relative_to(ctx.dir).as_posix()}"] = np.frombuffer(b, np.uint8)
            for path in {p for pattern in left for p in ctx.dir.glob(pattern)}:
                path.unlink()
    return out


def _fs_subject(where: Path) -> None:
    """A subject ``s`` with what the registration of its surfaces reads, its base ``b``, the atlas's maps in ``at``, and FreeSurfer's
    folder ``fsh`` with the options of its version 8."""
    for name in ("s/surf", "s/scripts", "b/surf", "at", "fsh/etc"):
        (where / name).mkdir(parents=True)
    _fs_registration(where / "s/surf", 5, 32)
    (where / "s/surf/map.mgh").rename(where / "at/lh.map.mgh")
    (where / "at/rh.map.mgh").write_bytes((where / "at/lh.map.mgh").read_bytes())
    (where / "s/surf/lh.curv").write_bytes((where / "s/surf/lh.sulc").read_bytes())
    for path in list((where / "s/surf").iterdir()):
        path.with_name(f"rh{path.name[2:]}").write_bytes(path.read_bytes())
        (where / "b/surf" / path.name).write_bytes(path.read_bytes())
    (where / "b/surf/lh.sphere.reg").write_bytes((where / "b/surf/lh.sphere").read_bytes())
    (where / "fsh/build-stamp.txt").write_bytes(b"made by larmorx\n")
    (where / "fsh/etc/global-expert-options.v8.txt").write_bytes(b"# made\nmris_register -n 2 -a 16\nmri_x -y\n")  # fmt: skip
    (where / "x.txt").write_bytes(b"mris_register -dist 4\n")
    (where / "twice.txt").write_bytes(b"a 1\na 2\n")


@case("cli.freesurfer.rca-surfreg", covers=("cli:freesurfer rca-surfreg",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer rca-surfreg``: both hemispheres with the options of files, a longitudinal time point, dry runs with
    ``reproduce``, what is made already, messages."""
    _fs_subject(ctx.dir)
    at = "--tif-path at --tif-name map.mgh"
    (ctx.dir / "d").mkdir()
    shutil.copytree(ctx.dir / "s/surf", ctx.dir / "d/surf")
    (ctx.dir / "d/surf/lh.sphere.reg").write_bytes(b"made\n")
    for path in (ctx.dir / "d/surf").iterdir():
        os.utime(path, (10**9, 10**9))
    return _fs_script(ctx, "rca-surfreg", [
        f"--s s {at} --usenoneg", f"--s s --lh {at} --long b -expert x.txt --log my.log", "!--s s --dontrun -expert x.txt", "!--s s --rh --josa --dontrun --force --threads 3", "--s d --lh --nolog", f"!FS_V8_XOPTS=0 --s d --rh {at} --log my.log",
        "", "--version", "!-s a-help", "-s a-help", "--foo -n", "--s", "--s none", "--s s --long none", "--s s --threads x", "--s s -expert twice.txt", "--s s -expert none", "--s s --josa --lh", "--s s --nolog --lh --tif-path none",
    ], ["*/surf/*.fsaverage.sphere.reg", "s/surf/*.sphere.reg"])  # fmt: skip


@case("py.freesurfer.rca_surfreg", covers=("lx.freesurfer.rca_surfreg",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.rca_surfreg`` of one hemisphere, on two threads."""
    _fs_subject(ctx.dir)
    r = lx.freesurfer.rca_surfreg("s", left=True, atlases=ctx.dir / "at", atlas="map.mgh", subjects_dir=ctx.dir, expert_options=ctx.dir / "x.txt", n_threads=2, implementation="clean-room")  # fmt: skip
    return {"sphere": lx.freesurfer.read_surface(r.lh).vertices}


def _fs_atlases(where: Path) -> None:
    """The names of the atlases that recon-all looks for, in FreeSurfer's folder ``fsh``."""
    average = where / "fsh/average"
    average.mkdir()
    atlases = ["RB_all_2020-01-02.gca", "RB_all_withskull_2020_01_02.gca"]
    parcellations = ["DKaparc.atlas.acfb40.noaparc.i12.2016-08-02", "CDaparc.atlas.acfb40.noaparc.i12.2016-08-02", "DKTaparc.atlas.acfb40.noaparc.i12.2016-08-02"]  # fmt: skip
    folds = [f"{h}.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif" for h in ("lh", "rh")]
    for name in [*atlases, *folds, *(f"{h}.{p}.gcs" for h in ("lh", "rh") for p in parcellations)]:
        (average / name).write_bytes(b"")


@case("cli.freesurfer.recon-all", covers=("cli:freesurfer recon-all",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer recon-all``: the commands of the whole classic stream on a new subject and with ``reproduce`` on one that has
    surfaces, of one hemisphere side by side with flags of steps, of a base and of its time point (none run); three steps on a surface of
    a hundred vertices, in the workers that run its programs; the registration of a small sphere with a file of expert options (FS-1834, FS-2458);
    messages."""
    from larmorx.cli import own_program

    _fs_subject(ctx.dir)
    _fs_atlases(ctx.dir)
    labels = ctx.dir / "fsaverage/label"
    labels.mkdir(parents=True)
    areas = [
        "BA1",
        "BA2",
        "BA3a",
        "BA3b",
        "BA4a",
        "BA4p",
        "BA6",
        "BA44",
        "BA45",
        "V1",
        "V2",
        "MT",
        "entorhinal",
        "perirhinal",
    ]
    more = [f"{a}.mpm.vpnl" for a in ["FG1", "FG2", "FG3", "FG4", "hOc1", "hOc2", "hOc3v", "hOc4v"]]
    for name in [*(f"{a}_exvivo{e}" for a in areas for e in ("", ".thresh")), *more]:
        for h in ("lh", "rh"):
            (labels / f"{h}.{name}.label").write_bytes(b"")
    (ctx.dir / "s/mri/orig").mkdir(parents=True)
    size = np.array([1, 6, 6, 6, 1, 0, 0], ">i4").tobytes().ljust(284, b"\0")
    (ctx.dir / "s/mri/orig/001.mgz").write_bytes(gzip.compress(size + bytes(216), mtime=0))
    (ctx.dir / "s/surf/lh.orig.nofix").write_bytes((ctx.dir / "s/surf/lh.smoothwm").read_bytes())
    (ctx.dir / "b/base-tps").write_bytes(b"s\n")
    (ctx.dir / "x2.txt").write_bytes(b"mri_normalize -min_dist 1\nmris_smooth -n 3\n")
    for path in ctx.dir.rglob("*"):
        if path.is_file():
            os.utime(path, (10**9, 10**9))
    # (the list of commands stands for the log, which names the system, the shell's limits and the environment)
    dry = "-no-v8 -dontrun"
    os.environ["LARMORX_PROGRAM"] = own_program()
    try:
        told = _fs_script(ctx, "recon-all", [
            "", "-version", "-s s -all", "-s s -no-v8", "-s none -no-v8 -all", "-s s -no-v8 -samseg -all", "-s s -no-v8 -all -T9", "-s b -no-v8 -all", "-long none b -no-v8 -all", f"-s s -all {dry} -hemi lh -parallel",
            f"-s new -i s/surf/lh.sphere -all {dry} -openmp 3", f"!-s s -all {dry} -expert x2.txt -no-isrunning", f"-s s -autorecon2-wm -nofix -cw256 -T2pial {dry} -hemi rh", f"-base base -tp s -tp b -all {dry}", f"-long s b -all {dry}",
            "-s s -no-v8 -smooth1 -inflate1 -qsphere -hemi lh -xopts-overwrite -expert x2.txt -openmp 2",
            "FS_V8_XOPTS=0 -s s -no-v8 -surfreg -hemi lh -xopts-overwrite -expert x.txt -avgcurvtifpath at -avgcurvtif map.mgh",
        ], ["*/scripts/recon-all*.cmd", "s/surf/*.smoothwm.nofix", "s/surf/*.inflated.nofix", "s/surf/*.qsphere.nofix", "s/surf/*.sphere.reg"])  # fmt: skip
    finally:
        del os.environ["LARMORX_PROGRAM"]
    out: dict[str, Any] = {}
    here = {os.fspath(p) for d in (ctx.dir, ctx.dir.resolve()) for p in (d, d.as_posix())}
    day = r"\b(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun) \w{3} [ \d]\d [\d:]{8} UTC \d{4}"
    for name, value in told.items():
        # (the last two calls run programs, whose texts are their own cases')
        if name.endswith(".log") or name in ("15:stdout", "16:stdout"):
            continue
        if name.endswith(".cmd"):
            value = value.tobytes().decode()
            for folder in sorted(here, key=len, reverse=True):
                value = value.replace(folder + os.sep, "<dir>/").replace(folder, "<dir>")
        if isinstance(value, str):
            value = re.sub(r"(run-time-hours) [\d.]+", r"\1 *", re.sub(day, "<day>", value))
            value = re.sub(r"\S*larmorx\.answer\.[\d.]+", "<answer>", value)
            # (Linux's /etc/os-release)
            value = re.sub(r"(?m)^[A-Z_]+=.*\n", "", value)
            # (a whole name on Windows)
            value = value.replace("\\", "/")
        out[name] = value
    return out


@case("py.freesurfer.recon_all", covers=("lx.freesurfer.recon_all",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.recon_all``: two steps on one hemisphere, in another folder than the current one."""
    _fs_subject(ctx.dir)
    _fs_atlases(ctx.dir)
    surfaces = ctx.dir / "s/surf"
    (surfaces / "lh.orig.nofix").write_bytes((surfaces / "lh.smoothwm").read_bytes())
    saved = os.environ.get("FREESURFER_HOME")
    os.environ["FREESURFER_HOME"] = os.fspath(ctx.dir / "fsh")
    try:
        r = lx.freesurfer.recon_all("s", flags=["-smooth1", "-inflate1", "-hemi", "lh"], v8=False, openmp=2, subjects_dir=ctx.dir, implementation="clean-room")  # fmt: skip
    finally:
        if saved is None:
            del os.environ["FREESURFER_HOME"]
        else:
            os.environ["FREESURFER_HOME"] = saved
    read = lambda name: lx.freesurfer.read_surface(r.folder / "surf" / name).vertices  # noqa: E731
    return {"smoothed": read("lh.smoothwm.nofix"), "inflated": read("lh.inflated.nofix")}


def _fs_cortex_subject(where: Path) -> None:
    """A subject ``s`` of two octahedra with a segmentation around them (white matter, cortex, a hippocampus, an amygdala, the brainstem),
    ``d`` with its labels made, FreeSurfer's folder ``fsh`` with an option of version 8 and the volume it names, three labels."""
    _cortex(where)
    x, y, z = np.meshgrid(*[2 * np.arange(24) - 24] * 3, indexing="ij")
    x, y, z = -x, z, -y
    labels = np.zeros((24, 24, 24), np.int32)
    for c, (white, grey, hippocampus, amygdala) in ((-14, (2, 3, 17, 18)), (14, (41, 42, 53, 54))):
        far = abs(x - c) + abs(y) + abs(z)
        labels[far < 14], labels[far < 9] = grey, white
        labels[(abs(x - c // 2) < 4) & (abs(y) < 5) & (abs(z + 4) < 4)] = hippocampus
        labels[(abs(x - c // 2) < 3) & (abs(y - 6) < 3) & (abs(z + 4) < 4)] = amygdala
    labels[(abs(x) < 6) & (abs(y) < 5) & (abs(z) < 5)] = 16
    _fs_grid(where / "s/mri/aseg.presurf.mgz", labels, 1, 2.0)
    _fs_grid(where / "ento.mgz", np.where(abs(z) < 5, 3006, 0).astype(np.int32), 1, 2.0)
    for path in (where / "s/mri/aseg.presurf.mgz", where / "ento.mgz"):
        path.write_bytes(gzip.compress(path.read_bytes(), mtime=0))
    for side in ("lh", "rh"):
        (where / f"s/surf/{side}.white").rename(where / f"s/surf/{side}.white.preaparc")
        (where / f"s/label/{side}.cortex.label").unlink()
    for name in ("s/scripts", "fsh/etc"):
        (where / name).mkdir(parents=True)
    shutil.copytree(where / "s", where / "d")
    (where / "d/mri/entowm.mgz").write_bytes((where / "ento.mgz").read_bytes())
    (where / "d/label/lh.cortex.label").write_bytes(b"made\n")
    for path in [*(where / "d/surf").iterdir(), *(where / "d/mri").iterdir(), where / "d/label/lh.cortex.label"]:  # fmt: skip
        os.utime(path, (10**9, 10**9))
    (where / "fsh/build-stamp.txt").write_bytes(b"made by larmorx\n")
    (where / "fsh/sources.csh").write_bytes(b"")
    (where / "fsh/etc/global-expert-options.v8.txt").write_bytes(b"CortexLabelHA ento.mgz\n")
    rows = b"1  1.0 2.0 3.0 0.5\n7  1 1 1 0\n"
    for name, text in (("a", b"#!ascii  label , a\n2\n" + rows), ("b", b"b\n1\n9 1 1 1 0"), ("c", b"c\nx\n3 1\n")):  # fmt: skip
        (where / f"{name}.label").write_bytes(text)


@case("cli.freesurfer.label-cortex", covers=("cli:freesurfer label-cortex",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer label-cortex``: both hemispheres with the second label and an option of version 8's file, a folder of the labels'
    own, what is made already, every command of ``--fix-ga``, messages."""
    _fs_cortex_subject(ctx.dir)
    return _fs_script(ctx, "label-cortex", [
        "FS_V8_XOPTS=1 --s s --hip-amyg", "!--s s --lh --o made --nocleanup", "--s d --lh", "!--s d --dontrun --fix-ga --force --thresh 0.5", "--s d --lh --o d/label --hip-amyg --dontrun", "!--s d --lh --o d/label --hip-amyg", "FS_V8_XOPTS=1 FREESURFER=none --s s --hip-amyg",
        "", "--version", "-help", "!--s a-version", "--foo", "--s", "--s none", "--s s --fix-ga", "--s d --lh --fix-ga --force", "--s s --lh --log none/my.log",
    ], ["s/label/*.label", "made/*.label"])  # fmt: skip


def _fs_whole_subject(where: Path) -> None:
    """:func:`_cortex`'s subject ``s`` with what a subject has when recon-all measures it: its outer surfaces, their areas, `rawavg`, defects of the surfaces
    before their correction (``?h.orig.nofix``) and a segmentation around them; ``d``, whose results are made."""
    _cortex(where)
    for name in ("s/scripts", "s/stats", "fsh"):
        (where / name).mkdir()
    s = where / "s"
    for k, (side, away) in enumerate((("lh", -14), ("rh", 14))):
        white = (s / f"surf/{side}.white").read_bytes()
        begin = white.index(b"\n\n") + 2
        count, faces = struct.unpack(">2i", white[begin : begin + 8])
        at = np.frombuffer(white, ">f4", 3 * count, begin + 8).reshape(-1, 3)
        pial = ((at - (away, 0, 0)) * 1.25 + (away, 0, 0)).astype(">f4").tobytes()
        (s / f"surf/{side}.pial").write_bytes(white[: begin + 8] + pial + white[begin + 8 + 12 * count :])  # fmt: skip
        (s / f"surf/{side}.orig.nofix").write_bytes(white)
        v = np.arange(count) * 7919 * (k + 1)
        numbers = np.where(np.arange(count) % 61 < 7, np.arange(count) // 61 % 4, 0)
        for name, values in (("area", v % 97 / 64), ("area.pial", v % 89 / 64), ("defect_labels", numbers)):  # fmt: skip
            head = b"\xff\xff\xff" + struct.pack(">3i", count, faces, 1)
            (s / f"surf/{side}.{name}").write_bytes(head + values.astype(">f4").tobytes())
    (s / "mri/rawavg.mgz").write_bytes(gzip.compress((where / "mov.mgh").read_bytes(), mtime=0))
    x, y, z = np.meshgrid(*[2 * np.arange(24) - 24] * 3, indexing="ij")
    far = [abs(-x + away) + abs(y) + abs(z) for away in (-14, 14)]
    labels = np.where(-x > 0, np.select([far[0] < 9, far[0] < 14], [41, 42], 0), np.select([far[1] < 9, far[1] < 14], [2, 3], 0))  # fmt: skip
    labels[(abs(x) < 6) & (abs(y) < 5) & (abs(z) < 5)] = 16
    _fs_grid(s / "mri/aseg.presurf.mgz", labels.astype(np.int32), 1, 2.0)
    aseg = s / "mri/aseg.presurf.mgz"
    aseg.write_bytes(gzip.compress(aseg.read_bytes(), mtime=0))
    (where / "fsh/build-stamp.txt").write_bytes(b"made by larmorx\n")
    (where / "fsh/sources.csh").write_bytes(b"")
    shutil.copytree(s, where / "d")
    for made in ("area.mid", "volume"):
        shutil.copyfile(s / "surf/lh.area", where / f"d/surf/lh.{made}")
    for path in (where / "d").rglob("*.*"):
        os.utime(path, (10**9, 10**9))


def _fs_gifti(path: Path, values: np.ndarray) -> None:
    """A GIFTI file of a number a vertex, its numbers as text."""
    numbers = " ".join(f"{float(v):.6f}" for v in values)
    path.write_bytes(
        f"""<?xml version="1.0" encoding="UTF-8"?>
<GIFTI Version="1.0" NumberOfDataArrays="1">
<DataArray Intent="NIFTI_INTENT_SHAPE" DataType="NIFTI_TYPE_FLOAT32" ArrayIndexingOrder="RowMajorOrder" Dimensionality="1" Dim0="{len(values)}" Encoding="ASCII" Endian="LittleEndian" ExternalFileName="" ExternalFileOffset="">
<Data>{numbers}</Data>
</DataArray>
</GIFTI>
""".encode()
    )


@case("cli.freesurfer.vertexvol", covers=("cli:freesurfer vertexvol",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer vertexvol``: the space between the surfaces and the area times the thickness, other names, what is made already, a folder of the
    subjects' that is not whole, both ways (FS-1976), GIFTI's names and files, a whole name for the volume (FS-2464), messages."""
    _fs_whole_subject(ctx.dir)
    shutil.copytree(ctx.dir / "s", ctx.dir / "g")
    for name in ("area", "area.pial", "thickness"):
        held = (ctx.dir / f"s/surf/lh.{name}").read_bytes()
        _fs_gifti(ctx.dir / f"g/surf/lh.{name}.gii", np.frombuffer(held, ">f4", -1, 15))
    (ctx.dir / "x").mkdir()
    return _fs_script(ctx, "vertexvol", [
        "--s d --lh", "--s s --lh", "--s s --rh --no-th3", "--s s --lh --o v --no-th3", "--s s --rh --o rh.v.mgh", "!--s s --lh", "--s d --lh --o area.mid", "FS_GII=.gii --s s --lh --no-th3",
        "", "--help", "--version", "!--s a-help --lh", "--foo x", "--o", "--lh", "--s s", "--s none --lh", "--s fsh --lh", "!--s fsh --lh",
        "FS_GII=.gii --s g --lh --no-th3", f"--s s --lh --o {ctx.dir.as_posix()}/x/lh.v.mgh",
    ], ["g/surf/*.mid.gii", "g/surf/*.volume*", "x/*", "s/surf/*.volume*", "s/surf/*.mid*", "s/surf/*v*.crv", "s/surf/rh.v.mgh", "d/surf/lh.area.mid"])  # fmt: skip


@case("cli.freesurfer.pctsurfcon", covers=("cli:freesurfer pctsurfcon",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer pctsurfcon``: recon-all's call of both hemispheres and every option that changes the numbers, another image with its registration,
    a log that is there already, messages."""
    _fs_whole_subject(ctx.dir)
    # (a folder for `mri_segstats`' colour table: a Windows drive has no /tmp; every line after the first has it too)
    return _fs_script(ctx, "pctsurfcon", [
        f"TMPDIR={ctx.dir.as_posix()}/tmp --s s", "--s s --rh-only --neg --pial --no-mask --mgz --nearest --gm-proj-abs 1.5 --wm-proj-abs 2 --b x", "!--mov mov.mgh --reg start.dat --no-rh --gm-proj-frac 0.5 --nolog",
        "", "--version", "--help", "!--s a-version", "--foo", "--b", "--lh-only", "--s none", "--s s --fsvol none", "--s s --reg none", "--s s --gm-proj-abs 1 --gm-proj-frac 0.2", "--s s --lh-only --tmp t --wm-proj-abs x",
    ], ["s/surf/*.w-g.pct.*", "s/surf/rh.x.mgz", "s/stats/*.stats"])  # fmt: skip


@case("cli.freesurfer.defect2seg", covers=("cli:freesurfer defect2seg",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer defect2seg``: recon-all's call, each file by its name, one hemisphere, a log and a temporary folder of the user's, what FreeSurfer's
    script does wrong both ways, messages."""
    _fs_whole_subject(ctx.dir)
    (ctx.dir / "d/mri/aseg.presurf.mgz").unlink()
    left = "--lh s/surf/lh.orig.nofix s/surf/lh.defect_labels lh.points"
    seed = "FREESURFER_SEED=7"
    return _fs_script(ctx, "defect2seg", [
        f"{seed} --s s --cortex", f"!{seed} --s s --lh-only --log my.log --tmp t", f"{seed} --s s --rh-only --nolog", f"{seed} --o new/out.mgh --t s/mri/orig.mgz {left} 100 --rh s/surf/rh.orig.nofix s/surf/rh.defect_labels rh.points 200",
        "", "--help", "--version", "--foo", "--s", "--s none", "--s d --cortex", f"{left} 1", "--o a.mgz --t s/mri/orig.mgz", f"--o a.mgz {left} 1", f"{left}", f"!{left}", "!--s s --sd .", f"--o a.mgh --t s/mri/orig.mgz {left} 1 --cortex", f"!--o a.mgh --t s/mri/orig.mgz {left} 1 --cortex",
    ], ["s/mri/*surface.defects.mgz", "new/out.mgh", "s/surf/*.pointset", "?h.points", "s/label/*.nofix.cortex.label"])  # fmt: skip


@case("cli.freesurfer.fslregister", covers=("cli:freesurfer fslregister", "cli:freesurfer mni152reg"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer fslregister`` by larmorx's own FLIRT: a volume and one stored the other way round, its brain alone, everything that is written, a
    subject whose name FreeSurfer's script reads as arithmetic; ``mni152reg`` on a made standard brain; messages."""
    _fs_whole_subject(ctx.dir)
    mov = (ctx.dir / "mov.mgh").read_bytes()
    voxels = np.frombuffer(mov, ">f4", 22 * 12 * 12, 284).reshape(12, 12, 22)
    right = struct.pack(">3f", 1, 0, 0), struct.pack(">3f", 3, 0, 0)
    (ctx.dir / "turned.mgh").write_bytes(mov[:42] + right[0] + mov[54:78] + right[1] + mov[90:284] + voxels[:, :, ::-1].tobytes())  # fmt: skip
    for name in ("s", "d"):
        shutil.copyfile(ctx.dir / "s/mri/rawavg.mgz", ctx.dir / name / "mri/brainmask.mgz")
        (ctx.dir / name / "mri/transforms").mkdir()
    (ctx.dir / "d").rename(ctx.dir / "sub-01")
    standard = ctx.dir / "fsl/data/standard"
    standard.mkdir(parents=True)
    lx.save(lx.load(ctx.dir / "mov.mgh"), standard / "MNI152_T1_2mm_brain.nii.gz")
    short = "--reg out.dat --no-trans --maxangle 0"
    out = _fs_script(ctx, "fslregister", [
        f"--s s --mov mov.mgh {short} --lta out.lta --fslmat out.mat --out moved.mgh --niters 2", f"--s sub-01 --mov turned.mgh {short} --template-out t.mgh --noinitxfm --dof 7 --cost normcorr", f"--s s --mov mov.mgh {short} --betmov --nolog --fsvol orig.mgz",
        "", "--version", "--help", "!--s a--version", "--foo", "--s", "--s none", "--s s", "--s s --mov none", "--s s --mov mov.mgh", f"--s s --mov mov.mgh {short} --initfslmat none", f"--s s --mov mov.mgh {short} --fsvol none", f"!--s s --mov mov.mgh {short}",
    ], ["out.dat", "out.lta", "out.mat*", "moved.mgh", "t.mgh"])  # fmt: skip
    more = _fs_script(ctx, "mni152reg", [
        "FSLDIR=fsl --s s --o std.dat --save-vol", "", "-help", "--version", "FSLDIR=fsl --s none", "FSLDIR=fsl --s s --1", "--s s",
    ], ["std.dat", "s/mri/mni152.orig.mgz"])  # fmt: skip
    return out | {f"mni152reg {k}": v for k, v in more.items()}


@case("cli.freesurfer.classic_scripts", covers=("cli:freesurfer fs_temp_dir", "cli:freesurfer extract_talairach_avi_QA.awk"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer extract_talairach_avi_QA.awk``: the last answer of logs, titles that follow each other, words that are no numbers; ``fs_temp_dir`` in a
    folder that is there and one that is not, both ways."""
    title, rows = b"second partial in parameter space\n", b"1 2 3 4 5 6\n7 8 9 10 11 12.5\n"
    for name, text in (("a", title + rows + b"eta,q 0.123456 7\n"), ("b", title + rows[:12] + title + rows + b"0x10 inf nan 2.5 x .5\n")):  # fmt: skip
        (ctx.dir / name).write_bytes(text)
    (ctx.dir / "d").mkdir()
    out = _fs_script(ctx, "extract_talairach_avi_QA.awk", ["a", "b", "a b", "a none", "x=1 -- a"], [])  # fmt: skip
    more = _fs_script(ctx, "fs_temp_dir", ["--base d", "FS_TMPDIR=d --scratch", "--base none", "!TMPDIR=d --base none", "--foo", "--help"], [])  # fmt: skip
    return (
        out
        | {f"fs_temp_dir {k}": v for k, v in more.items()}
        | {"made": len(list(ctx.dir.glob("d/tmp.*")))}
    )


@case("cli.freesurfer.mri_mergelabels", covers=("cli:freesurfer mri_mergelabels",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_mergelabels``: labels with and without a last new line, a folder, a file that is no label, an output among
    the inputs, both ways; messages."""
    _fs_cortex_subject(ctx.dir)
    (ctx.dir / "l").mkdir()
    for name in ("b", "a"):
        (ctx.dir / f"l/{name}.label").write_bytes((ctx.dir / f"{name}.label").read_bytes())
    both, three = "-i b.label -i a.label", "-i b.label -i a.label -i c.label"
    return _fs_script(ctx, "mri_mergelabels", [
        "!-i l/a.label -i l/b.label -o l/b.label", f"{both} -o out/m.label", f"!{both} -o out/m.label", "-d l -i a.label -o out/m.label", f"{three} -o out/m.label", f"!{three} -o out/m.label", "",
        "-version", "-i", "-i a.label", both, "-i none.label", "-help",
    ], ["out/*.label", "l/b.label"])  # fmt: skip


@case(
    "cli.freesurfer.checks",
    covers=("cli:freesurfer UpdateNeeded", "cli:freesurfer fsr-checkxopts", "cli:freesurfer fs-check-os", "cli:freesurfer fs-check-version"),
)  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """recon-all's small checks: files newer and older, a file of options with a program twice, both ways of what FreeSurfer reads wrong; the system
    (only where its name is not asked for), the version's rule with a list and a variable, the script's own test; messages."""
    for name in ("fsh", "s/scripts", "list/s/scripts"):
        (ctx.dir / name).mkdir(parents=True)
    for name in ("fsh", "s/scripts", "list/s/scripts"):
        (ctx.dir / name / "build-stamp.txt").write_bytes(
            b"other\n" if name == "s/scripts" else b"this-version\n"
        )
    (ctx.dir / "list/fs-allowed-versions.txt").write_bytes(b"other this-version\n")
    (ctx.dir / "t").write_bytes(b"")
    (ctx.dir / "new").write_bytes(b"")
    os.utime(ctx.dir / "t", (10**9, 10**9))
    (ctx.dir / "twice.txt").write_bytes(b"a 1\n\n\na 2\n")
    (ctx.dir / "blank.txt").write_bytes(b"a 1\n\n\nb 2\n")
    lines = {
        "UpdateNeeded": ["", "t t", "t new", "t none", "none t"], "fsr-checkxopts": ["", "none", "twice.txt", "blank.txt", "!blank.txt"],
        "fs-check-os": ["", "--version", "--foo", "--sd", "--check --v", "--no-check --v", "FS_CHECK_OS=0 --v", "--v", "!--v"],
        "fs-check-version": ["", "--version", "--s s", "--o a --s none", "--o a --s s --log my.log", "--o a --require-match --s s", "--o a --sd list --s s", "REQUIRE_FS_MATCH=x:other --o a --s s", "!REQUIRE_FS_MATCH=NotSet --o a", "TMPDIR=tmp --test"],
    }  # fmt: skip
    out: dict[str, Any] = {}
    for script, asked in lines.items():
        for name, value in _fs_script(ctx, script, asked, ["a"]).items():
            text = (
                re.sub(r"\S*tmp\.XXXXXX\S*", "<answer>", value) if isinstance(value, str) else value
            )
            out[f"{script} {name}"] = re.sub(r"\S*fs-check-version-test-\d+", "<test>", text) if isinstance(text, str) else text  # fmt: skip
    return out


@case(
    "cli.freesurfer.small_scripts",
    covers=("cli:freesurfer fname2stem", "cli:freesurfer fsr-getxopts", "cli:freesurfer csvprint", "cli:freesurfer rca-config", "cli:freesurfer rca-config2csh"),
)  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """Names without their extensions; the options of a file for a program; columns of a table; recon-all's parameters read (every kind of value and of
    text), changed by arguments, written, and as lines of the shell; what FreeSurfer reads wrong, both ways; messages, Python's among them."""
    (ctx.dir / "fsh").mkdir()
    texts = {
        "a.opts": "# no\nmri_fill -a 1\n mri_fill -d 2\nmris_smooth -n\n01 x\n", "b.opts": 'mri_fill -c "x y"',
        "t.csv": 'subject,b,RID,Label\nbert,"2,3",41,a\nernie,"say ""no""",7,b\nshort,1\nlast,"two\nlines",7,b\r\n', "t.tsv": "a\tb\n1\t2,3\n",
        "in.yaml": "# parameters\nAtlas:\n    value: a.gca\n    flags: -gca\n    descr: The atlas\n\nFast:\n    value: No\n    flags: [-fast, --fast]\n    action: enable\n    descr: Don't be slow\n\nSeed:\n    value: [ 1, 0x1F, 1.50, ~, 'it''s' ]\n    flags: -seed\n    nargs: 3\n    descr: \"three: numbers\"\n\nNames:\n    value:\n    flags: -names\n    nargs: +\n    descr: two\n      lines\n",
        "values.yaml": "A: &x\n  value: |\n    two\n    lines\nB: *x\nC:\n  value: >-\n    one\n    line\nD:\n  value: 1:30\nE:\n  value: 2026-12-25\nF:\n  value: 1.0e-7\nG:\n  value: {a: [b, 1.0], c}\nH:\n  value:\n  - 12345678901234567890\n  - x y\nI:\n  value: say \"no\"\n",
        "bad.yaml": "A:\n  value: a: b\n", "open.yaml": "A:\n  value: [a, b\n", "none.yaml": "A:\n  value: 1\n  flags: -a\n",
    }  # fmt: skip
    for name, text in texts.items():
        (ctx.dir / name).write_bytes(text.encode())
    config = "in.yaml o.yaml r.txt"
    lines = {
        "fname2stem": ["", "f.mgz", "./f.nii.gz", "a/b/lh.thickness.mgh", "f.lta", ".mgz", "/f.mgz", "!/f.mgz", "f.MGZ", "!f.MGZ"],
        "fsr-getxopts": ["", "mri_fill a.opts b.opts", "1 a.opts", "mris_smooth a.opts", "!mris_smooth a.opts", "mri_fill none"],
        "csvprint": ["", "--csv t.csv --f b subject --rid 7", "--csv t.csv --f Label --s 0041", "!--csv t.csv --f RID --l b", "--csv t.csv --f b", "--csv t.tsv --f b", "--csv t.csv --f x", "--csv t.csv --f b --s x", "--csv none.csv --f b", "--csv t.csv", "--f b", "--x"],
        "rca-config": ["", "in.yaml o.yaml", config, f"{config} -s bert -gca=x -all --fast -seed 1 -2 .5 -names a b -- -gca", f"COLUMNS=80 {config} -gca", f"COLUMNS=80 {config} -fast=1", f"COLUMNS=60 {config} -seed 1", f"FS_RECON_VERSION=8 {config} -no", "bad.yaml o.yaml r.txt", "none.yaml o.yaml r.txt"],
        "rca-config2csh": ["", "in.yaml", "values.yaml", "bad.yaml", "open.yaml", "missing.yaml"],
    }  # fmt: skip
    out: dict[str, Any] = {}
    for script, asked in lines.items():
        for name, value in _fs_script(ctx, script, asked, ["o.yaml", "r.txt"]).items():
            out[f"{script} {name}"] = value
    return out


@case(
    "cli.freesurfer.longitudinal",
    covers=("cli:freesurfer make_upright", "cli:freesurfer longmc", "cli:freesurfer rca-base-init", "cli:freesurfer rca-long-tp-init"),
)  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """The scripts that begin the longitudinal stream, on a small head: a time point put into its base's space and begun anew from it, again where nothing
    is needed, every command where nothing is run; a head turned upright; what FreeSurfer does wrong, both ways; messages."""
    n = 16
    x, y, z = np.meshgrid(*(np.arange(n) - 7,) * 3, indexing="ij")
    r = (x + 1) ** 2 * 2 + y**2 + z**2
    image = (np.where(r < 60, 100 - r, 0) + 8 * ((x * 3 + y * 5 + z * 7) % 4) * (r < 50)).astype(np.float32)  # fmt: skip
    for name in ("one/mri/orig", "b/mri/transforms", "b/surf", "fsh"):
        (ctx.dir / name).mkdir(parents=True)
    _fs_grid(ctx.dir / "one/mri/orig/001.mgz", image, 3, 1.0)
    _fs_grid(ctx.dir / "b/mri/norm.mgz", image.astype(np.uint8), 0, 1.0)
    for path in (ctx.dir / "one/mri/orig/001.mgz", ctx.dir / "b/mri/norm.mgz"):
        path.write_bytes(gzip.compress(path.read_bytes(), mtime=0))
    side = "volume = 16 16 16\nvoxelsize = 1.0 1.0 1.0\nxras   = -1.0 0.0 0.0\nyras   = 0.0 0.0 -1.0\nzras   = 0.0 1.0 0.0\ncras   = 0.0 0.0 0.0\n"  # fmt: skip
    ends = "".join(f"{e} volume info\nvalid = 1  # volume info valid\nfilename = {e}.mgz\n{side}" for e in ("src", "dst"))  # fmt: skip
    lta = f"type      = 0 # LINEAR_VOX_TO_VOX\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n1.0 0.0 0.0 0.5\n0.0 1.0 0.0 -0.25\n0.0 0.0 1.0 1.0\n0.0 0.0 0.0 1.0\n{ends}subject \nfscale 0.000000\n"  # fmt: skip
    small = {"b/mri/transforms/one_to_b.lta": lta, "b/mri/transforms/talairach.lta": lta, "b/base-tps": "one\n", "x.opts": "longmc --no-force-update\n"}  # fmt: skip
    small |= {f"b/mri/{v}.mgz": f"{v}\n" for v in ("brainmask", "aseg")}
    small |= {f"b/surf/{h}.{s}": f"{h} {s}\n" for h in ("lh", "rh") for s in ("white", "pial", "sphere")}  # fmt: skip
    small |= {"fsh/build-stamp.txt": "made by larmorx\n", "kept/mri/orig.mgz": "made\n", "kept/mri/rawavg.mgz": "made\n"}  # fmt: skip
    (ctx.dir / "kept/mri").mkdir(parents=True)
    for name, text in small.items():
        (ctx.dir / name).write_bytes(text.encode())
    for path in ctx.dir.rglob("*"):
        os.utime(path, (10**9, 10**9))
    long = "-long one b"
    kept = [f"new/{d}" for d in ("mri/*.mgz", "mri/transforms/*.lta", "surf/*.*", "scripts/*.*", "touch/*.touch")]  # fmt: skip
    lines = {
        "longmc": ["", "--help", "--version", "-x", "-long one", "-long none b", "-long b one", f"{long} -s made", f"{long} -s kept -no-force-update", f"!RCA_LONGMC_FORCE_UPDATE=0 {long} -s kept --nolog", "!-sd . -x"],
        "rca-long-tp-init": ["", "--version", "-hemi lh", "!-hemi lh", f"{long} -hemi x", f"{long} -expert none", f"{long} -s new -dontrun -cf r.cmd", f"{long} -s new -expert x.opts -log r.log", f"{long} -s new -hemi rh -conf2hires -dontrun -cp-force -cp-fp", "-long-samseg b new -hemi lh"],
        "rca-base-init": ["", "--version", "-tp one", "!-tp one", "-base one -tp one", "-base b", "-base new -tp one -nobase-init -noskullstrip -log r.log -cf none/r.cmd"],
        "make_upright": ["", "b/mri/norm.mgz up.mgz up.lta", "none.mgz up.mgz up.lta", "!none.mgz up.mgz up.lta"],
    }  # fmt: skip
    out: dict[str, Any] = {}
    for script, asked in lines.items():
        for name, value in _fs_script(ctx, script, asked, ["made/mri/*.mgz", "r.cmd", "up.mgz"] if script != "rca-long-tp-init" else [*kept, "r.cmd"]).items():  # fmt: skip
            if isinstance(value, str):
                value = re.sub(r"tmp\.make_upright\.[\d.]+", "tmp.make_upright.*", value)
            elif name.endswith((".cmd", ".touch")):
                # (the commands, whose names are whole where the subjects' folder is not)
                text = bytes(value).decode()
                for d in {os.fspath(p) for f in (ctx.dir, ctx.dir.resolve()) for p in (f, f.as_posix())}:  # fmt: skip
                    text = text.replace(d, "<dir>")
                value = np.frombuffer(text.encode(), np.uint8)
            out[f"{script} {name}"] = value
    return out


@case("cli.freesurfer.fscalc", covers=("cli:freesurfer fscalc",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer fscalc``: chains of operations on volumes of every type, the types and the temporary volume asked for, both ways
    of what FreeSurfer reads wrong, messages, volumes that do not fit."""
    _fs_inputs(ctx.dir)
    (ctx.dir / "fsh").mkdir()
    for name in ("build-stamp.txt", "sources.csh"):
        (ctx.dir / "fsh" / name).write_bytes(b"made by larmorx\n")
    return _fs_script(ctx, "fscalc", [
        "float.mgh mul 2 add seg.mgh -o out.mgh", "!seg.mgh -sum mask.mgz -not --o new/out.mgz --tmp t --odt float", "mask.mgz abs -o out.mgz --log my.log --float", "frames.mgz sub 3 lrl 0 -o out.mgz --nolog", "float.mgh mul 2 -o out.mgz --no-run",
        "", "--help", "--version", "!a-version", "-o out.mgz", "float.mgh mul 2", "float.mgh mul 2 --odt", "none.mgz mul 2 -o out.mgz --nolog", "word mul float.mgh -o out.mgz --nolog", "!-2.5 mul float.mgh -o out.mgz --nolog", "3 mul 2 -o out.mgz --nolog", "3 mul float.mgh -o out.mgz --nolog", "float.mgh foo -o out.mgz --nolog",
        "!float.mgh -n -o out.mgz --nolog", "float.mgh mul -o out.mgz --nolog", "float.mgh mul other.mgh -o out.mgz --nolog", "float.mgh mul 2 -o file/out.mgz --nolog", "float.mgh mul 2 -o out.mgz --log none/my.log",
    ], ["out.mg?", "new/out.mgz", "t/tmp.mgh"])  # fmt: skip


@case("cli.freesurfer.mergeseg", covers=("cli:freesurfer mergeseg",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mergeseg``: a volume merged as it is, as one value, one label of it eroded, a colour table put in, messages,
    volumes that do not fit, the number of erosions as a shell reads it."""
    _fs_inputs(ctx.dir)
    (ctx.dir / "fsh").mkdir()
    for name in ("build-stamp.txt", "sources.csh"):
        (ctx.dir / "fsh" / name).write_bytes(b"made by larmorx\n")
    both = "--src seg.mgh --merge mask.mgz --o out.mgz"
    return _fs_script(ctx, "mergeseg", [
        both, f"!{both} --segid 9 --tmp t --log my.log", f"{both} --segid-only 2 --segid-erode 1 --nolog", f"{both} --segid-only 2 --segid 7 --ctab lut.txt --nolog",
        "", "--help", "--version", "!--o a-help", "--foo", "--src", "--src none.mgz", "--merge mask.mgz --o out.mgz", "--src seg.mgh --merge mask.mgz", f"!{both} --segid-only 2 --segid-erode x --nolog", f"{both} --segid-only 2 --segid-erode -e --nolog", "--src seg.mgh --merge other.mgh --o out.mgz --nolog",
        "--src seg.mgh --merge mask.mgz --o file/out.mgz --nolog",
    ], ["out.mgz", "t/*.mgh"])  # fmt: skip


@case("cli.freesurfer.seg2cc", covers=("cli:freesurfer seg2cc",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer seg2cc``: a segmentation in which no callosum is found, one that is copied for a hemisphere, what is made already,
    a volume that is not a cube (the volumes made to conform are there already), with FreeSurfer's colours and others, the file of options that
    nothing uses, messages."""
    rng = np.random.default_rng(27)
    for name, depth in (("s", 16), ("flat", 12)):
        (ctx.dir / name / "mri").mkdir(parents=True)
        _fs_grid(ctx.dir / name / "mri/norm.mgz", rng.integers(0, 120, (16, 16, depth)).astype(np.uint8), 0, 1.0)  # fmt: skip
        _fs_grid(ctx.dir / name / "mri/aseg.auto_noCCseg.mgz", rng.choice([0, 2, 41, 251], (16, 16, depth)).astype(np.int32), 1, 1.0)  # fmt: skip
        for path in (ctx.dir / name / "mri").iterdir():
            path.write_bytes(gzip.compress(path.read_bytes(), mtime=0))
    shutil.copytree(ctx.dir / "s", ctx.dir / "d")
    (ctx.dir / "d/mri/aseg.auto.mgz").write_bytes(b"made\n")
    flat = ctx.dir / "flat/mri"
    for name, made in (("norm", "norm.conf"), ("aseg.auto_noCCseg", "aseg.auto_noCCseg.conf")):
        shutil.copyfile(ctx.dir / f"s/mri/{name}.mgz", flat / f"{made}.mgz")
    whole = flat / "aseg.auto.conf.mgz"
    _fs_grid(whole, rng.choice([0, 2, 41, 251, 252, 253, 254, 255], (16, 16, 16)).astype(np.int32), 1, 1.0)  # fmt: skip
    whole.write_bytes(gzip.compress(whole.read_bytes(), mtime=0))
    for path in (*(ctx.dir / "d/mri").iterdir(), *flat.iterdir()):
        os.utime(path, (10**9, 10**9))
    (ctx.dir / "fsh").mkdir()
    (ctx.dir / "fsh/FreeSurferColorLUT.txt").write_bytes(
        b"0 Unknown 0 0 0 0\n2 Left 245 245 245 0\n251 Back 0 0 64 0\n255 Front 0 0 255 0\n"
    )
    (ctx.dir / "my.ctab").write_bytes(b"0 Nothing 0 0 0 0\n251 Mine 1 2 3 0\n")
    (ctx.dir / "fsh/build-stamp.txt").write_bytes(b"made by larmorx\n")
    (ctx.dir / "twice.txt").write_bytes(b"a 1\na 2\n")
    return _fs_script(ctx, "seg2cc", [
        "--s s -lh", "--s s --force-update", "--s s -rh --cc new --log my.log --tmp t --expert fsh/build-stamp.txt", "--s d", "--s d --force-update --lh-only --nolog", "--s flat --nolog",
        "", "--help", "--version", "!--s a-help", "--foo", "--s", "--cc x", "--s none", "--s s --n none", "!--s s --expert twice.txt", "--s s --expert twice.txt", "!--s s --expert none",
        "--s flat --ctab my.ctab --tmp t", "!--s flat --log my.log",
    ], ["s/mri/aseg.auto.mgz", "s/mri/new.mgz", "flat/mri/aseg.auto.mgz", "flat/mri/*.noconf.mgz"])  # fmt: skip


def _fs_patches(where: Path) -> None:
    """An octahedron as a subject's surface ``s/surf/lh.white`` and ``lh.white``, overlays of it with patches and holes (floats, whole numbers, a
    probability, an area)."""
    at, faces = _fs_octahedron(8, 3)
    (where / "s/surf").mkdir(parents=True)
    (where / "s/label").mkdir()
    write = lx.freesurfer.write_surface
    write(lx.freesurfer.Surface(at * 4, faces), where / "lh.white")
    shutil.copyfile(where / "lh.white", where / "s/surf/lh.white")
    n = len(at)
    patch = (at[:, 2] > 3) & (np.hypot(at[:, 0], at[:, 1]) > 1.5) | (at[:, 0] > 6)
    value = np.round(at[:, 2] * 8) / 64
    for name, kind, data in (("on", 3, patch.astype(np.float32)), ("ints", 1, (patch * (1 + np.arange(n) % 3)).astype(np.int32)), ("prob", 3, np.clip(value, 0, 1).astype(np.float32)), ("area", 3, (1 + np.arange(n) % 5 / 4).astype(np.float32))):  # fmt: skip
        _fs_grid(where / f"{name}.mgh", data.reshape(-1, 1, 1), kind, 1.0)


@case("cli.freesurfer.mri_cor2label", covers=("cli:freesurfer mri_cor2label",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_cor2label``: voxels by a value, a threshold, all of them; vertices, their patches cleaned, grown, eroded, a ring, an
    overlay, the best threshold; what FreeSurfer reads wrong, both ways; messages."""
    _fs_patches(ctx.dir)
    s, f, o = "--surf s lh", "--surf-path lh.white", "--l ./out.label"
    with mock.patch.dict(os.environ, {"SUBJECTS_DIR": "."}):
        return _fs_lines(ctx, "mri_cor2label", [
            f"--i seg.mgh --id 7 {o}", f"--i float.mgh --thresh 100.5 {o} --verbose", f"--i frames.mgz --stat {o}", "--i seg.mgh --id 2 --v out.txt", f"--i on.mgh {s} --id 1 {o} --remove-holes-islands", f"--i ints.mgh {f} --id 2 {o} --dilate 2 --erode 1 --m out.mgh 5", f"--i on.mgh {s} --id 1 {o} --ring 2",
            f"--i prob.mgh {s} --opt 40 .1 area.mgh {o}", f"--i on.mgh {s} --id 9 {o}", f"--i other.mgh {s} --id 1 {o}",
            f"--i on.mgh --id 1 {o} --stat {f}", f"!--i on.mgh --id 1 {o} --stat {f}", f"--i on.mgh --id 1 {s} {o} {f}", f"!--i on.mgh --id 1 {s} {o} {f}", f"!--i none.mgh --id 1 {o}", f"--i none.mgh --id 1 {o}", f"--i prob.mgh --opt 40 0 area.mgh {o}", f"--i on.mgh {s} --id 1 --l no/out", f"--i on.mgh --id 1 {o} --ring 1",
            "", "--help", "--version", "--foo", "--i", "--surf s", "--i on.mgh", "--i on.mgh --l x", "--i on.mgh --l x --id 1 --stat", "--i on.mgh --l x --id 1 --dilate 1",
        ])  # fmt: skip


@case("cli.freesurfer.mri_relabel_hypointensities", covers=("cli:freesurfer mri_relabel_hypointensities",))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_relabel_hypointensities``: both hemispheres and one, on surfaces near the voxels and far from some of them, both ways
    (FS-1647), a volume beside a surface (FS-608), messages."""
    _fs_hypos(ctx.dir)
    return _fs_lines(ctx, "mri_relabel_hypointensities", [
        "labels.mgh near out.mgh", "!labels.mgh near out.mgh", "-lh labels.mgh wide out.mgh", "!-lh labels.mgh wide out.mgh", "-RH-only floats.mgh near out.mgh", "-lh -rh labels.mgh near out.mgh", "beside.mgh near out.mgh", "!beside.mgh near out.mgh",
        "", "--version", "-lh --VERSION", "--help", "-foo", "labels.mgh near", "!labels.mgh near", "none.mgh near out.mgh", "labels.mgh none out.mgh", "labels.mgh near no/out.mgh", "!labels.mgh near no/out.mgh", "-debug_voxel 1 2 3 labels.mgh near out.mgh", "-debug_voxel 1",
    ])  # fmt: skip


def _fs_hypos(where: Path) -> None:
    """Segmentations with every label that ``mri_relabel_hypointensities`` knows, and two folders of octahedra as white surfaces in them."""
    rng = np.random.default_rng(31)
    labels = rng.choice([0, 2, 3, 3, 41, 42, 42, 77, 78, 79], (20, 18, 16)).astype(np.int32)
    _fs_grid(where / "labels.mgh", labels, 1, 2.0)
    _fs_grid(where / "floats.mgh", (labels + (labels % 2) / 4).astype(np.float32), 3, 2.0)
    _fs_grid(where / "beside.mgh", labels[:3, :4, :4], 1, 1.0)
    for name, size, side in (("near", 6, 1.5), ("wide", 5, 4.0)):
        (where / name).mkdir()
        at, faces = _fs_octahedron(size, 4)
        for hemi, x in (("lh", -8), ("rh", 8)):
            lx.freesurfer.write_surface(lx.freesurfer.Surface(at * side + np.array([x, 0, 0]), faces), where / name / f"{hemi}.white")  # fmt: skip


@case("cli.freesurfer.mri_volsynth", covers=("cli:freesurfer mri_volsynth",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_volsynth``: every distribution and shape on a grid of the options' and on a volume's, what is done to the values (their
    smoothing, by a Fourier transform too), the types; what FreeSurfer does wrong, both ways; noise like a series'; messages."""
    _fs_inputs(ctx.dir)
    (ctx.dir / "cp.dat").write_bytes(b"1 2 3\n-4 0 2\n3 -2 5\ninfo\nnumpoints 3\nuseRealRAS 0\n")
    g, t = "--dim 6 5 4 2 --seed 7 --o out.mgh", "--template frames.mgz --seed 7 --o out.mgh"
    return _fs_lines(ctx, "mri_volsynth", [
        *(f"{g} --pdf {x}" for x in ("gaussian --gmean 5 --gstd 0.5", "uniform", "chi2 --dof 3", "z", "t --dof 4", "F --dof-num 5 --dof-den 9", "tr", "Fr", "sphere --mm-radius 2.5", "delta --delta-crsf 1 2 3 1", "voxcrs")), f"!{g} --pdf tr", f"{g} --cube 2.5 --res 1 1 1 3 --p0 1 2 3", f"{g} --cdircos 0 1 0 --rdircos 1 0 0 --c_ras 1 2 3 --tr 9",
        *(f"{t} --pdf {x}" for x in ("const --val-a 3 --vox-size 3 3 3", "crs", "sliceno --nframes 1", "indexno --precision int")), f"{t} --checker --abs", f"{t} --grid 2 3 1", f"{t} --bb 1 2 3 2 2 2 --val-b -1", f"{t} --cp cp.dat", f"{t} --fwhm 4 --rescale --pdf t", f"!{t} --fwhm 4 --rescale --pdf Fr", f"{t} --hsc 0.5 2 --offset-mid --spike 1 --precision short",
        "--template float.mgh --seed 7 --o out.mgh --fwhm 4 --fft", "!--template float.mgh --seed 7 --o out.mgh --fwhm 4 --fft --pdf delta", f"{g} --sum2 out.txt", f"{g} --seedfile out.seed --no-output", "--hsynth frames.mgz mask.mgz 1 out.mgh", "!--hsynth frames.mgz none.mgz 0 out.mgh",
        "", "--version", "--help", "--foo", "-foo", "--dim 1 2", f"{g} --pdf none", "--o out.mgh --seed 1", "--dim 2 2 2 1", "--seed 1 --no-output", f"!{g} --spike 5", f"{g} --spike 5", f"{t} --nframes 4 --pdf voxcrs", f"{t} --grid 0 1 1", f"{t} --bb 9 9 9 9 9 9", f"{g} --precision double", f"{g} --val-b x", "--template none.mgh --o out.mgh --seed 1", f"{g} --o no/out.mgh",
    ])  # fmt: skip


@case("py.freesurfer.mri_volsynth", covers=("lx.freesurfer.mri_volsynth",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_volsynth`` on a grid of its own and on a volume's."""
    _fs_inputs(ctx.dir)
    room: dict[str, Any] = {"implementation": "clean-room"}
    own = lx.freesurfer.mri_volsynth(dim=(6, 5, 4, 2), pdf="z", seed=3, **room).output
    like = lx.freesurfer.mri_volsynth(template=ctx.dir / "float.mgh", pdf="sphere", vox_radius=3, seed=3, **room).output  # fmt: skip
    return {"own": own.data, "like": like.data, "affine": like.affine}


@case("py.freesurfer.mri_cor2label", covers=("lx.freesurfer.mri_cor2label",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_cor2label`` of a volume and of an overlay on a surface."""
    _fs_inputs(ctx.dir)
    _fs_patches(ctx.dir)
    room: dict[str, Any] = {"implementation": "clean-room"}
    voxels = lx.freesurfer.mri_cor2label(ctx.dir / "seg.mgh", id=7, **room).output
    patch = lx.freesurfer.mri_cor2label(ctx.dir / "on.mgh", thresh=0.5, surface=ctx.dir / "lh.white", remove_holes_islands=True, dilate=1, **room).output  # fmt: skip
    return {"voxels": voxels.positions, "vertices": patch.vertices, "positions": patch.positions}


@case("py.freesurfer.mri_relabel_hypointensities", covers=("lx.freesurfer.mri_relabel_hypointensities",))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_relabel_hypointensities`` of a file, on three threads."""
    _fs_hypos(ctx.dir)
    r = lx.freesurfer.mri_relabel_hypointensities(ctx.dir / "labels.mgh", ctx.dir / "wide", n_threads=3, implementation="clean-room")  # fmt: skip
    return {"labels": r.output.data}


@case("py.freesurfer.measure_scripts", covers=("lx.freesurfer.vertexvol", "lx.freesurfer.pctsurfcon", "lx.freesurfer.defect2seg"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer``'s ``vertexvol`` and ``pctsurfcon`` of one hemisphere, and ``defect2seg`` of both."""
    _fs_whole_subject(ctx.dir)
    room: dict[str, Any] = {"implementation": "clean-room", "subjects_dir": ctx.dir, "n_threads": 2}  # fmt: skip
    space = lx.freesurfer.vertexvol("s", left=True, **room)
    contrast = lx.freesurfer.pctsurfcon("s", rh_only=True, gm_proj_frac=0.5, **room)
    defects = lx.freesurfer.defect2seg("s", cortex=True, **room)
    return {
        "volume": lx.freesurfer.read_values(space.lh_volume), "area": lx.freesurfer.read_values(space.lh_area),
        "contrast": np.asarray(lx.load(contrast.rh_map).data), "mean": np.asarray(lx.freesurfer.read_stats(contrast.rh_table).columns["Mean"]),
        "defects": np.asarray(lx.load(defects.volume).data),
    }  # fmt: skip


@case("py.freesurfer.label_scripts", covers=("lx.freesurfer.label_cortex", "lx.freesurfer.mri_mergelabels"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer``'s ``label_cortex`` of one hemisphere, and that label merged with another in memory."""
    _fs_cortex_subject(ctx.dir)
    room: dict[str, Any] = {"implementation": "clean-room"}
    r = lx.freesurfer.label_cortex("s", left=True, hip_amyg=True, subjects_dir=ctx.dir, **room)
    label = lx.freesurfer.read_label(r.lh)
    more = lx.freesurfer.mri_mergelabels(labels=[r.lh, ctx.dir / "a.label"], **room)
    return {"label": label.vertices, "merged": more.output.vertices}


@case("py.freesurfer.mris_register", covers=("lx.freesurfer.mris_register",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_register`` of a sphere's file, its result in memory and in a file."""
    _fs_registration(ctx.dir, 5, 32)
    room: dict[str, Any] = {"implementation": "clean-room"}
    given = (ctx.dir / "lh.sphere", ctx.dir / "map.mgh")
    memory = lx.freesurfer.mris_register(*given, averages=4, steps=2, n_threads=2, **room)
    again = lx.freesurfer.mris_register(*given, ctx.dir / "lh.reg", averages=1, steps=1, curv=False, sigmas=[3, 1], jacobian=ctx.dir / "lh.jac", n_threads=3, **room)  # fmt: skip
    return {"coordinates": memory.output.vertices, "faces": memory.output.faces, "again": lx.freesurfer.read_surface(again.output).vertices, "jacobian": lx.freesurfer.read_values(again.jacobian)}  # fmt: skip


@case("py.freesurfer.mris_inflate", covers=("lx.freesurfer.mris_inflate",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_inflate`` of a surface in memory, and of a file to files."""
    at, faces = _fs_octahedron(6, 1)
    given = lx.freesurfer.Surface(at.astype(np.float32), faces.astype(np.int32), "lh")
    room: dict[str, Any] = {"implementation": "clean-room"}
    memory = lx.freesurfer.mris_inflate(given, steps=2, n_threads=2, **room)
    again = lx.freesurfer.mris_inflate(memory.output, ctx.dir / "rh.out", rh=True, steps=1, averages=2, dist=0.2, sulc="depth", scale=0, n_threads=3, **room)  # fmt: skip
    kept = lx.freesurfer.read_values(again.sulcal_depth)
    return {"coordinates": memory.output.vertices, "faces": memory.output.faces, "sulc": memory.sulcal_depth, "again": lx.freesurfer.read_surface(again.output).vertices, "depth": kept, "kept": kept}  # fmt: skip


def _two_hemispheres(folder: Path) -> None:
    """A subject ``sub`` of two small hemispheres: their white and pial surfaces, others that cross (``cross``) and one whose first face is
    flat, and a volume of 32 x 28 x 26 voxels with a segmentation."""
    (folder / "sub/surf").mkdir(parents=True)
    (folder / "sub/mri").mkdir()
    at, faces = _fs_octahedron(6, 5)
    head = b"\xff\xff\xfecreated by larmorx\n\n" + np.array([len(at), len(faces)], ">i4").tobytes()  # fmt: skip
    for hemi, side in (("lh", -8), ("rh", 8)):
        for name, size, shift in (("white", 0.875, 0), ("pial", 1.25, 0), ("cross", 1.5, side)):
            moved = at * np.float32(size) + np.array([side - shift * 0.75, 0.5, -1.25], np.float32)
            (folder / f"sub/surf/{hemi}.{name}").write_bytes(head + moved.astype(">f4").tobytes() + faces.astype(">i4").tobytes())  # fmt: skip
    x, y, z = np.meshgrid(*[np.arange(n) for n in (32, 28, 26)], indexing="ij")
    seg = ((x // 3 + y // 2 + z // 4) % 5).astype(np.uint8)
    seg = np.array([2, 3, 41, 42, 17], np.uint8)[seg] * ((x + y + z) % 7 > 0)
    _fs_grid(folder / "sub/mri/aseg.mgz", seg.astype(np.uint8), 0, 1)
    raw = (folder / "sub/mri/aseg.mgz").read_bytes()
    (folder / "sub/mri/aseg.mgz").write_bytes(gzip.compress(raw, mtime=0))
    (folder / "FreeSurferColorLUT.txt").write_text("".join(f"{n} L{n} {n} 1 2 0\n" for n in (0, 2, 3, 41, 42)), newline="\n")  # fmt: skip


@case("cli.freesurfer.mris_volmask", covers=("cli:freesurfer mris_volmask",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_volmask``: recon-all's call, the distances near and far, limits that measure nothing or are refused (FS-1903,
    FS-2430), surfaces that cross, one hemisphere (FS-1698), the segmentation's cortex, messages."""
    out: dict[str, Any] = {}
    crossing = "--surf_white cross --surf_pial cross"
    lines = [
        "--label_left_white 2 --label_left_ribbon 3 --label_right_white 41 --label_right_ribbon 42 --save_ribbon --parallel sub", "--save_distance sub", "--save_distance --cap_distance 9 --lh-only sub", "--save_distance --cap_distance 0.75 --rh-only sub",
        "!--cap_distance 3e9 --save_ribbon sub", "!--cap_distance -1 sub", "--cap_distance -1 sub", f"{crossing} --save_distance --save_ribbon sub", "--edit_aseg sub", f"{crossing} --edit_aseg sub", "--label_background 4 sub", "!--label_background 4 sub",
        "", "--zz", "--sd", "!--sd", "--label_left_white 300 sub", "--surf_pial none sub", "!--surf_pial none sub", "--out_root x sub", "--save_ribbon",
    ]  # fmt: skip
    with _fs_files(ctx) as masked:
        _two_hemispheres(ctx.dir)
        os.environ.update({"SUBJECTS_DIR": ".", "FREESURFER_HOME": "."})
        for k, line in enumerate(lines):
            globals_ = ["--n-threads", "2", *(["--upstream-defects", "reproduce"] if line[:1] == "!" else [])]  # fmt: skip
            words = line.lstrip("!").split()
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", "mris_volmask", *words], [], None)  # fmt: skip
            streams = [re.sub(r"took .*", "took", masked(s)) for s in streams]
            out.update(_status_outputs(f"{k}", (code, *streams)))
            for path in sorted((ctx.dir / "sub/mri").glob("*")):
                if path.name != "aseg.mgz":
                    out[f"{k}:{path.name}"] = np.frombuffer(gzip.decompress(path.read_bytes()), np.uint8)  # fmt: skip
                    path.unlink()
    return out


@case("py.freesurfer.mris_volmask", covers=("lx.freesurfer.mris_volmask",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_volmask`` of a subject's folder: the files it leaves there."""
    _two_hemispheres(ctx.dir)
    with mock.patch.dict(os.environ, {"FREESURFER_HOME": os.fspath(ctx.dir)}):
        r = lx.freesurfer.mris_volmask("sub", save_ribbon=True, label_right_white=7, subjects_dir=ctx.dir, implementation="clean-room", n_threads=2)  # fmt: skip
    names = {"ribbon": r.ribbon, "left": r.lh_ribbon, "right": r.rh_ribbon}
    return {k: np.asarray(lx.load(v).data) for k, v in names.items()}


def _topology_subject(folder: Path, side: int, seed: int, apart: bool = False) -> None:
    """A subject's folder for ``mris_fix_topology``: a ball of ``4 side side + 2`` vertices with a tube between two of its triangles
    (a handle; ``apart``: two that no edge joins, so that every edge lies in two of them) and two neighbours in each other's place on the
    sphere, its first surface dented; a brain bright inside it."""
    at, faces = _fs_octahedron(side, seed)
    at, faces = np.round(np.asarray(at, np.float64)), [list(map(int, t)) for t in faces]
    sphere = at * (100 / np.sqrt((at**2).sum(1)))[:, None]
    middle = np.array([sphere[t].sum(0) for t in faces])
    one = len(faces) // 3
    far = ((middle - middle[one]) ** 2).sum(1)
    near = set(faces[one]).union(*(t for t in faces if apart and set(t) & set(faces[one])))
    other = min((f for f in range(len(faces)) if not set(faces[f]) & near), key=lambda f: far[f])
    a, b = faces[one], [faces[other][k] for k in (0, 2, 1)]
    faces = [t for f, t in enumerate(faces) if f not in (one, other)]
    for k in range(3):
        j = (k + 1) % 3
        faces += [[a[k], a[j], b[k]], [a[j], b[j], b[k]]]
    dent = 1 + np.random.default_rng(seed).integers(-5, 6, len(at)) / 128
    first, inflated = sphere * (dent / 10)[:, None], sphere * 0.135
    v, w = faces[len(faces) - 40][:2]
    sphere[[v, w]] = sphere[[w, v]]
    (folder / "s/surf").mkdir(parents=True)
    (folder / "s/mri").mkdir()
    for name, points in (("qsphere", sphere), ("orig", first), ("inflated", inflated)):
        head = b"\xff\xff\xfecreated by larmorx\n\n" + struct.pack(">2i", len(at), len(faces))
        (folder / f"s/surf/lh.{name}.nofix").write_bytes(head + points.astype(">f4").tobytes() + np.array(faces, ">i4").tobytes())  # fmt: skip
    z, y, x = np.meshgrid(*[np.arange(32.0)] * 3, indexing="ij")
    r = np.sqrt((16 - x) ** 2 + (z - 16) ** 2 + (16 - y) ** 2)
    noise = np.random.default_rng(seed + 1).integers(0, 9, r.shape)
    brain = np.where(r < 10, 110, np.maximum(110 - np.floor(14 * (r - 10)), 0)) + noise
    for name, voxels in (("brain", brain), ("wm", np.where(r < 10, 110, 0))):
        head = struct.pack(">7ih", 1, 32, 32, 32, 1, 0, 0, 1)
        head += struct.pack(">15f", 1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
        content = head.ljust(284, b"\0") + voxels.astype(np.uint8).tobytes()
        (folder / f"s/mri/{name}.mgz").write_bytes(gzip.compress(content, 1, mtime=0))


def _surface_numbers(path: Path) -> np.ndarray:
    """A surface file's vertices and faces, without the user and the hour in its first line and the tags after them; another file whole."""
    b = path.read_bytes()
    if b[:3] == b"\xff\xff\xfe":
        at = b.index(b"\n\n") + 2
        b = b[at : at + 8 + 12 * int(sum(np.frombuffer(b, ">i4", 2, at)))]
    return np.frombuffer(b, np.uint8)


@case("cli.freesurfer.mris_fix_topology", covers=("cli:freesurfer mris_fix_topology",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_fix_topology``: recon-all's search, short, in both modes; the kinds of smoothing, the table of crossing edges,
    the greedy and the random search, long edges divided, a search's files, one defect alone (FS-2209), messages."""
    out: dict[str, Any] = {}
    names = "-sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out new"
    lines = [
        "-ga -seed 1234 -niters 4 -verbose_low", "!-ga -seed 1234 -niters 4 -verbose_low", "-ga -seed 5 -niters 1 -patches 5 -smooth 3 -edge_table 1 -s 2 -errors -intersect 1", "-ga -seed 5 -niters 1 -patches 4 -smooth 1 -match 0 -keep 1 -wi",
        "-noadd", "-ga -seed 5 -niters 0 -patches 3 -add", "-random 3 -seed 5 -noadd -s 0 -save saved -1", "-ga -seed 5 -niters 0 -correct_defect 0", "!-ga -seed 5 -niters 0 -correct_defect 0", "-ga -diagonly", "-ga -seed 5 -patches 2",
        "-ga -seed", "-zz", "-ga -brain none",
    ]  # fmt: skip
    with _fs_files(ctx) as masked:
        _topology_subject(ctx.dir, 9, 3)
        (ctx.dir / "saved").mkdir()
        os.environ["SUBJECTS_DIR"] = "."
        given = {p: p.read_bytes() for p in ctx.dir.rglob("*") if p.is_file()}
        for k, line in enumerate(lines):
            globals_ = ["--n-threads", "3", *(["--upstream-defects", "reproduce"] if line[:1] == "!" else [])]  # fmt: skip
            words = [*names.split(), *line.lstrip("!").split(), "s", "lh"]
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", "mris_fix_topology", *words], [], "clean-room")  # fmt: skip
            hide = r"(took|FSRUNTIME@ mris_fix_topology lh|VmPeak) .*"
            streams = [re.sub(hide, r"\1", masked(s)) for s in streams]
            # (a line of FreeSurfer's library that begins with the process' name)
            streams = [re.sub(r"(?m)^.*supposed to be reproducible but seed not set\n", "", s) for s in streams]  # fmt: skip
            out.update(_status_outputs(f"{k}", (code, *streams)))
            for path in sorted(p for p in ctx.dir.rglob("*") if p.is_file()):
                if path.read_bytes() != given.get(path):
                    out[f"{k}:{path.name}"] = _surface_numbers(path)
                    path.unlink()
            for path, content in given.items():
                path.write_bytes(content)
    return out


@case("cli.freesurfer.mris_topo_fixer", covers=("cli:freesurfer mris_topo_fixer",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_topo_fixer``: a handle cut open along loops of its faces, in both modes; one loop alone, no matching, each
    of the two terms alone, no try at all, the patches written, the surface as text, two pieces, messages."""
    out: dict[str, Any] = {}
    lines = [
        "-int -seed 1234 -pct .1 -nmin 2 -errors s lh", "!-int -seed 1234 -pct .1 -nmin 2 -errors s lh", "-int -minimal -seed 7 -errors s lh", "-seed 5 -pct .03 -nmin 1 -warnings s lh", "-int -seed 5 -pct .05 -nmin 1 -match 0 -asc s lh",
        "-int -seed 5 -pct .05 -curv 0 -usual_contrast s lh", "-int -seed 5 -pct .05 -unmri 0 -inverted_contrast s lh", "-int -seed 5 -pct .03 -nmin 1 -match 0 -smooth 2 -write s lh 1", "-int -seed 5 s lh 7", "-int -seed 5 -pct .03 -nmin 1 two lh",
        "-pct", "!-pct", "-seed 5 none lh", "-u",
    ]  # fmt: skip
    with _fs_files(ctx) as masked:
        _topology_subject(ctx.dir, 9, 3, apart=True)
        (ctx.dir / "s/surf/lh.qsphere.nofix").rename(ctx.dir / "s/surf/lh.qsphere")
        shutil.copytree(ctx.dir / "s", ctx.dir / "two")
        # (a second piece: a pyramid beside the ball)
        for name, far in (("qsphere", 0.0), ("orig.nofix", 13.0)):
            path = ctx.dir / f"two/surf/lh.{name}"
            b = path.read_bytes()
            at = b.index(b"\n\n") + 2
            n, f = (int(v) for v in np.frombuffer(b, ">i4", 2, at))
            points = np.frombuffer(b, ">f4", 3 * n, at + 8).reshape(-1, 3)
            faces = np.frombuffer(b, ">i4", 3 * f, at + 8 + 12 * n).reshape(-1, 3)
            more = np.array([[0, 0, 100], [96, 0, -28], [-48, 80, -28], [-48, -80, -28]]) * (0.01 if far else 1) + far  # fmt: skip
            points = np.concatenate([points, more.astype(">f4")])
            faces = np.concatenate([faces, n + np.array([[0, 1, 2], [0, 2, 3], [0, 3, 1], [1, 3, 2]])])  # fmt: skip
            head = b[:at] + struct.pack(">2i", len(points), len(faces))
            path.write_bytes(head + points.astype(">f4").tobytes() + faces.astype(">i4").tobytes())
        os.environ["SUBJECTS_DIR"] = "."
        given = {p for p in ctx.dir.rglob("*") if p.is_file()}
        for k, line in enumerate(lines):
            globals_ = ["--n-threads", "3", *(["--upstream-defects", "reproduce"] if line[:1] == "!" else [])]  # fmt: skip
            words = ["-orig_name", "orig.nofix", "-out_name", "new", *line.lstrip("!").split()]
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", "mris_topo_fixer", *words], [], "clean-room")  # fmt: skip
            streams = [re.sub(r"(topology fixing took) .*", r"\1", masked(s)) for s in streams]
            out.update(_status_outputs(f"{k}", (code, *streams)))
            for path in sorted(p for p in ctx.dir.rglob("*") if p.is_file() and p not in given):
                out[f"{k}:{path.name}"] = _surface_numbers(path)
                path.unlink()
    return out


@case("py.freesurfer.mris_topo_fixer", covers=("lx.freesurfer.mris_topo_fixer",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_topo_fixer`` of a subject's folder: the corrected surface."""
    _topology_subject(ctx.dir, 8, 4, apart=True)
    (ctx.dir / "s/surf/lh.qsphere.nofix").rename(ctx.dir / "s/surf/lh.qsphere")
    r = lx.freesurfer.mris_topo_fixer(
        "s", "lh", seed=1234, orig_name="orig.nofix", out_name="new", pct=0.05, nmin=2, keep_intersections=True,
        subjects_dir=ctx.dir, implementation="clean-room", n_threads=2,
    )  # fmt: skip
    new = lx.freesurfer.read_surface(r.output)
    return {"vertices": new.vertices, "faces": new.faces}


@case("py.freesurfer.mris_fix_topology", covers=("lx.freesurfer.mris_fix_topology",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_fix_topology`` of a subject's folder: the corrected surface, the defects each vertex belongs to."""
    _topology_subject(ctx.dir, 8, 4)
    r = lx.freesurfer.mris_fix_topology(
        "s", "lh", genetic=True, seed=1234, sphere="qsphere.nofix", inflated="inflated.nofix", orig="orig.nofix", out="new", niters=2, patches=5,
        subjects_dir=ctx.dir, implementation="clean-room", n_threads=2,
    )  # fmt: skip
    new = lx.freesurfer.read_surface(r.output)
    return {"vertices": new.vertices, "faces": new.faces, "labels": _surface_numbers(Path(r.defect_labels))}  # fmt: skip


def _letters(text: str) -> np.ndarray:
    return np.frombuffer(text.encode(), np.uint8)


def _first_surface_inputs(folder: Path) -> None:
    """The files of the small programs around a first surface: a volume of labels, the surface of a slab with a hole and a cube beside it, a
    curvature file of defects' numbers, a label."""
    rng = np.random.default_rng(11)
    voxels = np.zeros((9, 10, 11), np.uint8)
    voxels[1:7, 1:8, 1:9] = rng.choice([0, 127, 255], (6, 7, 8), p=(0.2, 0.1, 0.7))
    voxels[7, 8, 9] = 17
    head = struct.pack(">7ih", 1, 11, 10, 9, 1, 0, 0, 1)
    head += struct.pack(">15f", 1, 1.5, 0.5, -1, 0, 0, 0, 0, -1, 0, 1, 0, 5, -3, 7)
    (folder / "v.mgh").write_bytes(head.ljust(284, b"\0") + voxels.tobytes())
    solid = np.zeros((14, 6, 3), bool)
    solid[:6], solid[2:4, 2:4], solid[8:12, 1:5, :2] = True, False, True
    number: dict[tuple[int, ...], int] = {}
    faces = []
    filled = {tuple(map(int, v)) for v in np.argwhere(solid)}
    for v in sorted(filled):
        for axis, way in itertools.product(range(3), (0, 1)):
            other = tuple(c + (2 * way - 1) * (k == axis) for k, c in enumerate(v))
            if other in filled:
                continue
            a, b = (axis + 1) % 3, (axis + 2) % 3
            corners = [tuple(c + way * (k == axis) + i * (k == a) + j * (k == b) for k, c in enumerate(v)) for i, j in ((0, 0), (1, 0), (1, 1), (0, 1))]  # fmt: skip
            p, q, r, s = (number.setdefault(c, len(number)) for c in (corners if way else corners[::-1]))  # fmt: skip
            faces += [[p, q, r], [p, r, s]]
    at = np.array(list(number), float)
    at[7, 2] += 1.75
    head = b"\xff\xff\xfecreated by larmorx\n\n" + struct.pack(">2i", len(at), len(faces))
    (folder / "lh.two").write_bytes(head + at.astype(">f4").tobytes() + np.array(faces, ">i4").tobytes())  # fmt: skip
    value = np.repeat([0, 1, 2.5, 4], [len(at) - 60, 20, 25, 15]).astype(">f4")
    (folder / "lh.defects").write_bytes(b"\xff\xff\xff" + struct.pack(">3i", len(at), len(faces), 1) + value.tobytes())  # fmt: skip
    rows = "".join(f"{v} 0 0 0 0\n" for v in range(len(at) - 50, len(at) - 5))
    (folder / "some.label").write_text(f"#!ascii label  , from subject  vox2ras=TkReg\n45\n{rows}")


def _crossing_inputs(folder: Path) -> None:
    """The same files, and the slab's surface with a part of its top pushed through its bottom."""
    _first_surface_inputs(folder)
    b = (folder / "lh.two").read_bytes()
    start = b.index(b"\n\n") + 2
    n = int(np.frombuffer(b, ">i4", 1, start)[0])
    at = np.frombuffer(b, ">f4", 3 * n, start + 8).reshape(-1, 3).copy()
    at[(at[:, 2] == 3) & (at[:, 0] < 8) & (at[:, 1] > 3), 2] -= 4.25
    (folder / "lh.crossed").write_bytes(b[: start + 8] + at.tobytes() + b[start + 8 + 12 * n :])
    rows = "".join(f"{v} 0 0 0 0\n" for v in range(0, n, 2))
    (folder / "half.label").write_text(f"#!ascii label  , from subject  vox2ras=TkReg\n{(n + 1) // 2}\n{rows}")  # fmt: skip


def _first_surface_lines(
    ctx: Context, tool: str, lines: Sequence[str], inputs: Callable[[Path], None] = _first_surface_inputs
) -> dict[str, Any]:  # fmt: skip
    """The answers of one of these programs to some lines, with every file a line writes; ``!`` before a line: the defects reproduced."""
    out: dict[str, Any] = {}
    with _fs_files(ctx) as masked:
        inputs(ctx.dir)
        given = {p: p.read_bytes() for p in ctx.dir.rglob("*") if p.is_file()}
        for k, line in enumerate(lines):
            globals_ = ["--n-threads", "2", *(["--upstream-defects", "reproduce"] if line[:1] == "!" else [])]  # fmt: skip
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", tool, *shlex.split(line.lstrip("!"))], [], "clean-room")  # fmt: skip
            # (a message may name a file by the folder's whole name, as the system writes it)
            here = {os.fspath(p) for d in (ctx.dir, ctx.dir.resolve()) for p in (d, d.as_posix())}
            for name, sep in itertools.product(sorted(here, key=len, reverse=True), (os.sep, "/")):
                streams = [s.replace(name + sep, "<dir>/") for s in streams]
            streams = [re.sub(r"(#VMPC# \w+ ).*", r"\1*", masked(s)) for s in streams]
            streams = [re.sub(r"(?m)^.*supposed to be reproducible but seed not set\n", "", s) for s in streams]  # fmt: skip
            streams = [re.sub(r"(removal took )\S+", r"\1*", s) for s in streams]
            out.update(_status_outputs(f"{k}", (code, *streams)))
            for path in sorted(p for p in ctx.dir.rglob("*") if p.is_file()):
                content = path.read_bytes()
                if content != given.get(path):
                    if content[:3] == b"\xff\xff\xfe":
                        content = _surface_numbers(path).tobytes()
                    # (the command line kept after a surface of squares names the user, the machine and the time: it, its tag and its length)
                    if b"ProgramName: " in content:
                        content = content.split(b"ProgramName: ")[0][:-12]
                    out[f"{k}:{path.name}"] = np.frombuffer(content, np.uint8)
                    path.unlink()
            for path, content in given.items():
                path.write_bytes(content)
    return out


@case("cli.freesurfer.mri_tessellate", covers=("cli:freesurfer mri_tessellate",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_tessellate``: a label's surface and that of every value, both kinds of coordinates, the library's surface in three
    formats (FS-2401 in both modes), the limits, a label that is none (FS-1339), messages."""
    return _first_surface_lines(ctx, "mri_tessellate", [
        "v.mgh 255 x", "-a v.mgh 255 x", "-n v.mgh 127 x", "-h v.mgh 1 x", "v.mgh rh.x", "-new v.mgh 255 x", "-new -a v.mgh 255 x.asc", "-new v.mgh 255 x.stl", "!-new v.mgh 255 x.stl", "-maxv 90 v.mgh 255 x", "v.mgh abc x", "!v.mgh abc x", "-maxv", "-zz", "", "v.mgh x", "none.mgh 255 x",
    ])  # fmt: skip


@case("cli.freesurfer.mris_extract_main_component", covers=("cli:freesurfer mris_extract_main_component",))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_extract_main_component``: the larger of two pieces, as numbers and as text, a file that cannot be written in both
    modes (FS-1396), messages."""
    lines = ["lh.two x", "lh.two x.asc", "lh.two x.stl", "lh.two none/x", "!lh.two none/x", "", "none x"]  # fmt: skip
    return _first_surface_lines(ctx, "mris_extract_main_component", lines)


@case("cli.freesurfer.mris_euler_number", covers=("cli:freesurfer mris_euler_number",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_euler_number``: the counts, the holes' file, the steep edges taken out and the patch, messages."""
    lines = ["lh.two", "-o x lh.two", "-p lh.two", "-p -t 0.2 -o x lh.two", "-o none/x lh.two", "!-o none/x lh.two", "-t", "!-t", "-zz", "", "none"]  # fmt: skip
    return _first_surface_lines(ctx, "mris_euler_number", lines)


@case("cli.freesurfer.mris_defects_pointset", covers=("cli:freesurfer mris_defects_pointset",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_defects_pointset``: both formats, a label, numbers that are not whole in both modes (FS-1398), messages."""
    call = "-s lh.two -d lh.defects -o x"
    lines = [call, f"!{call}", f"{call} -c -l some.label", "-h", "-s lh.two", f"{call} -l none.label", "-s lh.two -d lh.defects -o none/x"]  # fmt: skip
    return _first_surface_lines(ctx, "mris_defects_pointset", lines)


@case("cli.freesurfer.mris_remove_intersection", covers=("cli:freesurfer mris_remove_intersection",))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_remove_intersection``: crossing faces drawn apart, with the holes filled and as text; a map of them after a
    move along the normals; notches as points and as a map with its colours; sharp folds smoothed; what cannot be written in both modes
    (FS-1509), a value that is missing (FS-1510), a label beyond the surface (FS-1513), messages."""
    lines = [
        "lh.crossed x", "-fill-holes lh.crossed x.asc", "lh.two x", "lh.crossed none/x", "!lh.crossed none/x", "-fill-holes -map lh.crossed x.mgh -0.5", "-notches lh.crossed 0.5 -9 half.label 1 -1 0 p x.mgh lh.two",
        "-notches lh.crossed 0.5 -9 half.label 1", "-notches lh.crossed 0.5 x half.label 1 -1 0 p", "-remove-hah lh.crossed 95 1 4 x m.mgh", "-V 7 lh.crossed x", "-zz", "none x",
    ]  # fmt: skip
    return _first_surface_lines(ctx, "mris_remove_intersection", lines, _crossing_inputs)


@case("py.freesurfer.mris_remove_intersection", covers=("lx.freesurfer.mris_remove_intersection",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_remove_intersection`` of a file, and of what comes back in memory."""
    _crossing_inputs(ctx.dir)
    room: dict[str, Any] = {"implementation": "clean-room"}
    r = lx.freesurfer.mris_remove_intersection(ctx.dir / "lh.crossed", fill_holes=True, **room)
    again = lx.freesurfer.mris_remove_intersection(r.output, **room)
    # (the last line names the temporary file the surface comes back by)
    first, second = (_letters(re.sub(r"(corrected surface to ).*", r"\1", str(x.log))) for x in (r, again))  # fmt: skip
    return {"vertices": r.output.vertices, "faces": r.output.faces, "log": first, "again": again.output.vertices, "log_again": second}  # fmt: skip


@case("py.freesurfer.first_surface", covers=("lx.freesurfer.mri_tessellate", "lx.freesurfer.mris_extract_main_component", "lx.freesurfer.mris_euler_number", "lx.freesurfer.mris_defects_pointset"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """The Python functions of the four small programs around a first surface: a surface around a label, its largest part, its counts, the
    defects' middles."""
    _first_surface_inputs(ctx.dir)
    room: dict[str, Any] = {"implementation": "clean-room"}
    first = lx.freesurfer.mri_tessellate(ctx.dir / "v.mgh", 255, **room).output
    main = lx.freesurfer.mris_extract_main_component(first, **room).output
    counts = lx.freesurfer.mris_euler_number(ctx.dir / "lh.two", holes_file=True, **room)
    points = lx.freesurfer.mris_defects_pointset(ctx.dir / "lh.two", defects=ctx.dir / "lh.defects", **room)  # fmt: skip
    return {"first": first.vertices, "faces": first.faces, "main": main.vertices, "main_faces": main.faces,
            "counts": _letters(str(counts.log)), "holes": _letters(str(counts.holes_file)), "points": _letters(str(points.output))}  # fmt: skip


def _two_heads(folder: Path) -> None:
    """Two subjects of a left and a right surface each (``src``, ``trg``: the target finer), their registered surfaces, labels, regions, a
    path, a transform, a mask, and a segmentation with cortex around the surfaces and structures at places."""
    for name, n, seed in (("src", 6, 3), ("trg", 9, 4)):
        for d in ("surf", "label", "mri/transforms"):
            (folder / name / d).mkdir(parents=True)
        at, faces = _fs_octahedron(n, seed)
        at = at * np.float32(1.5 if n == 6 else 1)
        head = b"\xff\xff\xfecreated by larmorx\n\n" + np.array([len(at), len(faces)], ">i4").tobytes()  # fmt: skip
        for hemi in ("lh", "rh"):
            for which, size in (("white", 1.5), ("pial", 1.75), ("sphere.reg", 8)):
                moved = (at if hemi == "lh" else at[:, [1, 2, 0]]) * np.float32(size)
                (folder / f"{name}/surf/{hemi}.{which}").write_bytes(head + moved.astype(">f4").tobytes() + faces.astype(">i4").tobytes())  # fmt: skip
        values = (np.arange(len(at)) % 7 / 4).astype(">f4").tobytes()
        (folder / f"{name}/surf/lh.thickness").write_bytes(b"\xff\xff\xff" + np.array([len(at), len(faces), 1], ">i4").tobytes() + values)  # fmt: skip
        if name == "trg":
            continue
        points = [(v, *(float(c) * 1.5 for c in at[v]), v / 8) for v in np.flatnonzero(at @ np.array([1, 2, 3]) > 9)]  # fmt: skip
        loose = [(-1, *p[1:]) for p in points[::3]]
        for label, rows in (("a", points), ("loose", loose), ("mixed", points[:5] + loose[:4] + points[:2])):  # fmt: skip
            text = "".join(f"{v}  {x:.3f}  {y:.3f}  {z:.3f} {s:.6f}\n" for v, x, y, z, s in rows)
            (folder / f"{label}.label").write_text(f"#!ascii label  , from subject src vox2ras=TkReg\n{len(rows)}\n{text}", newline="\n")  # fmt: skip
        path = "".join(f"{x:.3f} {y:.3f} {z:.3f} {v}\n" for v, x, y, z, _ in points[:6])
        (folder / "one.path").write_text(f"# Path file\nVERSION 2\nBEGINPATH\nNUMPOINTS 6\n{path}ENDPATH\n", newline="\n")  # fmt: skip
        region = np.where(at[:, 0] > 2, 1, 2) * (np.arange(len(at)) % 11 > 0)
        colours = [(9, 9, 9), (200, 10, 30), (10, 60, 250)]
        code = np.array([r + 256 * g + 65536 * b for r, g, b in colours])[region]
        rows = np.stack([np.arange(len(at)), code], 1).astype(">i4").tobytes()
        table = (
            np.array([1, -2, 3, 5], ">i4").tobytes() + b"made\0" + np.array([3], ">i4").tobytes()
        )
        for k, c in enumerate(colours):
            table += np.array([k, 3], ">i4").tobytes() + b"r%d\0" % k + np.array([*c, 0], ">i4").tobytes()  # fmt: skip
        (folder / "src/label/lh.p.annot").write_bytes(np.array([len(at)], ">i4").tobytes() + rows + table)  # fmt: skip
        _fs_grid(folder / "mask.mgh", (np.arange(len(at)) % 5 - 1.5).astype(np.float32).reshape(-1, 1, 1), 3, 1)  # fmt: skip
    x, y, z = np.meshgrid(*[np.arange(32) - 16] * 3, indexing="ij")
    far = abs(x) + abs(y) + abs(z)
    seg = np.where(far < 11, 2, np.where(far < 21, 3, 0)).astype(np.uint8)
    for (i, j, k), label in (((9, 2, 2), 4), ((6, 6, 3), 10), ((-8, 3, -2), 17), ((0, 9, 4), 25), ((2, -3, 9), 12)):  # fmt: skip
        seg[(x - i) ** 2 + (y - j) ** 2 + (z - k) ** 2 < 14] = label
    _fs_grid(folder / "seg.mgh", seg, 0, 1)
    (folder / "t.xfm").write_text("MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n1.125 0.0625 0 3\n0 0.9375 0.125 -2\n-0.125 0 1 1.5;\n", newline="\n")  # fmt: skip


@case("cli.freesurfer.mri_label2label", covers=("cli:freesurfer mri_label2label",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_label2label``: recon-all's two calls, points without a vertex, rings added and taken off, masks, a
    surface painted (FS-1456), path files, the volume's transform, the regions' holes and regions on another head, messages."""
    on = "--srcsubject src --trgsubject trg --hemi lh --regmethod surface --trglabel ./out.label --hashres 45"
    volume = "--srcsubject src --trgsubject trg --regmethod volume --trglabel ./out.label"
    white = "src/surf/lh.white"
    lines = [
        f"--srclabel a.label {on}", f"--srclabel mixed.label {on} --norevmap --projfrac 0.5 --outstat m.mgh", f"--srclabel loose.label {on} --dilate 2 --erode 1 --ring 1 --outmask m.mgh", f"--srclabel a.label {on} --src-invert --nohash --projabs -1",
        f"--srclabel a.label {on} --srcmask mask.mgh 0.5 mgh --srcmasksign abs", f"!--srclabel a.label {on} --srcmask mask.mgh 0.5 mgh", f"--srclabel loose.label {on} --paint 1.5 pial --dminmin d.mgh", f"!--srclabel loose.label {on} --paint 1.5 pial",
        f"--usepathfiles --srclabel one.path {on}", f"--srclabel a.label {volume} --xfm t.xfm --xfm-invert", f"--srclabel a.label {on} --direct p.annot lh.new", f"--srclabel a.label {on} --direct p.annot lh.new.mgh", f"--srclabel a.label {on} --sample trg/surf/lh.pial",
        f"--label-cortex {white} seg.mgh 1 ./out.label", f"--label-cortex {white} seg.mgh 0 ./out.label", f"--annot-fill-holes {white} src/label/lh.p.annot m.mgh", f"--surf-label2mask a.label {white} m.mgh", f"--baryfill {white} mixed.label 0.5 ./out.label", f"!--baryfill {white} a.label 0.5 ./out.label",
        "", "--zz", "--srclabel", f"--srclabel none.label {on}", "--srclabel a.label",
    ]  # fmt: skip
    out: dict[str, Any] = {}
    with _fs_files(ctx) as masked:
        _two_heads(ctx.dir)
        os.environ.update({"SUBJECTS_DIR": ".", "FREESURFER_HOME": "."})
        given = {p for p in ctx.dir.rglob("*") if p.is_file()}
        for k, line in enumerate(lines):
            globals_ = ["--n-threads", "2", "--implementation", "clean-room", *(["--upstream-defects", "reproduce"] if line[:1] == "!" else [])]  # fmt: skip
            words = line.lstrip("!").split()
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", "mri_label2label", *words], [], None)  # fmt: skip
            out.update(_status_outputs(f"{k}", (code, *map(masked, streams))))
            for path in sorted({p for p in ctx.dir.rglob("*") if p.is_file()} - given):
                out[f"{k}:{path.name}"] = np.frombuffer(path.read_bytes(), np.uint8)
                path.unlink()
    return out


@case("py.freesurfer.mri_label2label", covers=("lx.freesurfer.mri_label2label",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_label2label`` of a label's file and of a label in memory."""
    _two_heads(ctx.dir)
    room: dict[str, Any] = {"subjects_dir": ctx.dir, "implementation": "clean-room", "n_threads": 2, "hemisphere": "lh", "regmethod": "surface", "hashres": 45}  # fmt: skip
    with mock.patch.dict(os.environ, {"FREESURFER_HOME": os.fspath(ctx.dir)}):
        r = lx.freesurfer.mri_label2label(ctx.dir / "a.label", "src", "trg", dilate=1, **room)
        again = lx.freesurfer.mri_label2label(lx.freesurfer.read_label(ctx.dir / "mixed.label"), "src", "trg", revmap=False, **room)  # fmt: skip
    return {f"{k} {what}": getattr(v.output, what) for k, v in (("file", r), ("memory", again)) for what in ("vertices", "positions")}  # fmt: skip


def _regions_of(folder: Path) -> None:
    """Labels of the cortex and regions for :func:`_two_hemispheres`: some vertices without one, and a ribbon."""
    n = len(_fs_octahedron(6, 5)[0])
    colours = [(9, 9, 9), (200, 10, 30), (10, 60, 250), (70, 80, 90)]
    for hemi, turn in (("lh", 0), ("rh", 5)):
        inner = [v for v in range(n) if (v + turn) % 9 != 0]
        rows = "".join(f"{v}  0.000  0.000  0.000 0.000000\n" for v in inner)
        (folder / f"{hemi}.cortex.label").write_text(f"#!ascii label  , from subject sub vox2ras=TkReg\n{len(inner)}\n{rows}", newline="\n")  # fmt: skip
        region = (np.arange(n) + turn) // 40 % 4
        code = np.array([r + 256 * g + 65536 * b for r, g, b in colours])[region]
        code[(np.arange(n) + turn) % 13 < 3] = 0
        rows = np.stack([np.arange(n), code], 1).astype(">i4").tobytes()
        table = (
            np.array([1, -2, 4, 5], ">i4").tobytes() + b"made\0" + np.array([4], ">i4").tobytes()
        )
        for k, c in enumerate(colours):
            table += np.array([k, 3], ">i4").tobytes() + b"r%d\0" % k + np.array([*c, 0], ">i4").tobytes()  # fmt: skip
        (folder / f"{hemi}.p.annot").write_bytes(np.array([n], ">i4").tobytes() + rows + table)
    x, y, z = np.meshgrid(*[np.arange(k) for k in (32, 28, 26)], indexing="ij")
    ribbon = np.array([2, 3, 41, 42, 0], np.uint8)[(x // 4 + y // 3 + z // 2) % 5]
    _fs_grid(folder / "ribbon.mgh", ribbon, 0, 1)


@case("cli.freesurfer.mri_surf2volseg", covers=("cli:freesurfer mri_surf2volseg",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_surf2volseg``: recon-all's three calls, one hemisphere (FS-1951), hypointensities, a volume written over, one
    voxel's lines, messages."""
    side = " ".join(f"--{h}-white sub/surf/{h}.white --{h}-pial sub/surf/{h}.pial --{h}-cortex-mask {h}.cortex.label" for h in ("lh", "rh"))  # fmt: skip
    annot = "--lh-annot ./lh.p.annot 1000 --rh-annot ./rh.p.annot 2000"
    seg = "--i sub/mri/aseg.mgz --o out.mgh"
    lines = [
        f"{seg} --fix-presurf-with-ribbon ribbon.mgh {side}", f"{seg} --label-cortex {side} {annot}", f"!{seg} --label-cortex {side} {annot}", f"{seg} --label-wm {side} {annot} --wmparc-dmax 2 --nhops 2 --hashres 4", f"{seg} --label-wm {side} {annot} --lh", f"!{seg} --label-wm {side} {annot} --lh",
        f"{seg} --label-cortex {side} {annot} --src ribbon.mgh", f"{seg} --label-cortex {side} {annot} --crs-test 21 13 12", f"{seg} --fix-presurf-with-ribbon ribbon.mgh {side} --crs-test 5 13 12", "", "--zz", "--i", seg, f"{seg} --label-cortex {side}", f"{seg} --label-cortex {side} {annot} --lh-white none",
    ]  # fmt: skip
    out: dict[str, Any] = {}
    with _fs_files(ctx) as masked:
        _two_hemispheres(ctx.dir)
        _regions_of(ctx.dir)
        os.environ.update({"SUBJECTS_DIR": ".", "FREESURFER_HOME": "."})
        for k, line in enumerate(lines):
            globals_ = ["--n-threads", "2", "--implementation", "clean-room", *(["--upstream-defects", "reproduce"] if line[:1] == "!" else [])]  # fmt: skip
            words = line.lstrip("!").split()
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", "mri_surf2volseg", *words], [], None)  # fmt: skip
            streams = [re.sub(r"(?m)^\d+ avail|(?<=VmPeak  )\d+", "", masked(s)) for s in streams]
            out.update(_status_outputs(f"{k}", (code, *streams)))
            if (ctx.dir / "out.mgh").exists():
                out[f"{k}:out.mgh"] = np.frombuffer((ctx.dir / "out.mgh").read_bytes(), np.uint8)
                (ctx.dir / "out.mgh").unlink()
    return out


@case("py.freesurfer.mri_surf2volseg", covers=("lx.freesurfer.mri_surf2volseg",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_surf2volseg`` of files: the cortex's regions."""
    _two_hemispheres(ctx.dir)
    _regions_of(ctx.dir)
    d = ctx.dir
    given = {f"{h}_{k}": d / v.format(h=h) for h in ("lh", "rh") for k, v in {"white": "sub/surf/{h}.white", "pial": "sub/surf/{h}.pial", "cortex_mask": "{h}.cortex.label"}.items()}  # fmt: skip
    annot = {f"{h}_annot": (d / f"{h}.p.annot", offset) for h, offset in (("lh", 1000), ("rh", 2000))}  # fmt: skip
    with mock.patch.dict(os.environ, {"FREESURFER_HOME": os.fspath(ctx.dir)}):
        r = lx.freesurfer.mri_surf2volseg(d / "sub/mri/aseg.mgz", label_cortex=True, **given, **annot, subjects_dir=d, implementation="clean-room", n_threads=2)  # fmt: skip
    return {"labels": np.asarray(r.output.data)}


def _measured(ctx: Context, program: str, lines: Sequence[str], hide: Callable[[str], str] = str, plain: Callable[[str, bytes], bytes] = lambda name, b: b) -> dict[str, Any]:  # fmt: skip
    """Lines of a program of the measures' clean room in the case's folder, a ``!`` before those with FreeSurfer's defects: each one's status and
    streams (``hide``: what they say of the run itself taken out), and the files it leaves (``plain``: by their name, what they say of it taken
    out), which are then taken away."""
    out: dict[str, Any] = {}
    given = {p for p in ctx.dir.rglob("*") if p.is_file()}
    with _fs_files(ctx) as masked:
        given |= {p for p in ctx.dir.rglob("*") if p.is_file()}
        os.environ.update({"SUBJECTS_DIR": ".", "FREESURFER_HOME": "."})
        for k, line in enumerate(lines):
            globals_ = ["--n-threads", "2", "--implementation", "clean-room", *(["--upstream-defects", "reproduce"] if line[:1] == "!" else [])]  # fmt: skip
            words = line.lstrip("!").split()
            code, *streams = _core.cli_main(["larmorx", *globals_, "freesurfer", program, *words], [], None)  # fmt: skip
            out.update(_status_outputs(f"{k}", (code, *(hide(masked(s)) for s in streams))))
            for path in sorted({p for p in ctx.dir.rglob("*") if p.is_file()} - given):
                out[f"{k}:{path.name}"] = np.frombuffer(plain(path.name, path.read_bytes()), np.uint8)  # fmt: skip
                path.unlink()
    return out


# ---------------------------------------------------------------- FreeSurfer's small programs of volumes and transforms
# (the clean rooms of ``crates/larmorx-fs-volumes``; ``specs/freesurfer-longitudinal.md``, ``freesurfer-classic-small.md``, ``freesurfer-small-scripts.md``)


def _fs_lta(rows: str, kind: int, src: tuple[int, int, int], dst: tuple[int, int, int]) -> str:
    """A linear transform's file between two of :func:`_fs_volume`'s grids."""
    text = f"type      = {kind}\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n{rows}\n"
    for name, size in (("src", src), ("dst", dst)):
        text += f"{name} volume info\nvalid = 1\nfilename = {name}.mgh\nvolume = {size[0]} {size[1]} {size[2]}\nvoxelsize = 1.5 1 0.75\n"
        text += "xras   = -0.75 0.5 0.25\nyras   = 0.25 -0.125 -0.875\nzras   = 0 0.9375 -0.25\ncras   = 3.25 -7.5 11\n"
    return text + "subject bert\nfscale 0.25\n"


def _small_inputs(folder: Path) -> None:
    """What the small programs read besides :func:`_fs_inputs`: transforms, matrices, points, segmentations, morphs, a subject with edits."""
    _fs_inputs(folder)
    whole, part = (14, 12, 10), (9, 11, 8)
    rows = "1 0.125 0 2\n-0.125 0.875 0.25 -1\n0 0 1.25 0.5\n0 0 0 1"
    texts = {
        "one.lta": _fs_lta(rows, 0, whole, part), "two.lta": _fs_lta(rows.replace("0.125", "0.0625"), 1, part, whole), "back.lta": _fs_lta("1 0 0 1\n0 1 0 -2\n0 0 1 0\n0 0 0 1", 0, whole, whole),
        "a.dat": f"bert\n1.25\n2.5\n0.15\n{rows}\nround\n", "m.txt": f"# made\n{rows}\n", "p.dat": "1.5 2 3\n-10 20.25 30\ninfo\nnumpoints 2\nuseRealRAS 0\n",
        "set/TalairachingMean.adf": "# m\n1 0 0 0 1 0 0 0 1\n", "set/TalairachingCovariance.adf": "\n".join(" ".join("0.25" if i == j else "0" for j in range(9)) for i in range(9)) + "\n", "set/TalairachingProbas.adf": "# nrows 4\n0.25\n0.5\n0.0625\n0.75\n",
    }  # fmt: skip
    (folder / "set").mkdir(exist_ok=True)
    for name, text in texts.items():
        (folder / name).write_text(text, newline="\n")
    rng = np.random.default_rng(35)
    labels = rng.choice([0, 2, 10, 41, 251, 253, 1002], whole)
    base = rng.integers(0, 100, whole)
    _fs_volume(folder / "aseg.mgh", labels.astype(np.int32), 1)
    _fs_volume(folder / "plain.mgh", np.where((labels > 250) & (labels < 256), 2 + 39 * (base % 2), labels).astype(np.int32), 1)  # fmt: skip
    for k, name in enumerate(("base.mgh", "n1.mgh", "n2.mgh")):
        _fs_volume(folder / name, (base + rng.integers(-3, 4, whole) * k).clip(0, 255).astype(np.uint8), 0)  # fmt: skip
    mri = folder / "subjects/s/mri"
    for name, marks in (("brain", (1, 255)), ("wm", (1, 255)), ("brainmask", (9, 9)), ("brainmask.auto", ()), ("brain.finalsurfs", (1, 255)), ("aseg", (7, 8)), ("aseg.auto", ())):  # fmt: skip
        v = (base + 2).astype(np.uint8)
        for k, mark in enumerate(marks):
            v[len(name) % 5 + k, 3, 2] = mark
        _fs_volume(mri / f"{name}.mgz", v, 0)
    node = np.stack(np.meshgrid(*[np.arange(n) for n in (3, 4, 2)], indexing="ij"), -1).reshape(
        -1, 3
    )
    for name, shift in (("m1.m3z", 0.0), ("m2.m3z", 0.25)):
        nodes = np.zeros(len(node), dtype=[("place", ">f4", 6), ("own", ">i4", 3)])
        nodes["place"], nodes["own"] = np.concatenate([node, node * 1.5 + shift], 1), node
        b = (
            struct.pack(">f4if", 1.0, 3, 4, 2, 1, 20.0)
            + nodes.tobytes()
            + struct.pack(">2i", 11, 2)
        )
        (folder / name).write_bytes(gzip.compress(b, 6, mtime=0))


_SMALL_HIDE = (
    r"(?:cwd|cmdline|timestamp|sysname|hostname|machine|user) |#VMPC# |written by|# created by"
)


def _small_lines(
    ctx: Context, lines: dict[str, Sequence[str]], home: str = "subjects"
) -> dict[str, Any]:
    """:func:`_fs_lines` of several small programs."""
    out: dict[str, Any] = {}
    _small_inputs(ctx.dir)
    with mock.patch.dict(os.environ, {"FREESURFER_HOME": ".", "SUBJECTS_DIR": home}):
        for program, some in lines.items():
            given = _fs_lines(ctx, program, some, _SMALL_HIDE)
            out.update({f"{program}:{k}": v for k, v in given.items()})
    return out


@case("cli.freesurfer.mri_diff", covers=("cli:freesurfer mri_diff",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_diff``: every check with its log, the measures and the volumes of the values, a label, morphs, edits
    put together, FS-2098, messages."""
    log = "--no-exit-on-diff --log out.log"
    return _small_lines(ctx, {"mri_diff": [
        f"base.mgh n1.mgh {log} --ssd --rms --diff out.mgh --avg-diff out.txt --diff_label_suspicious outs.mgh", "n1.mgh n2.mgh --rss --diff out.mgh --avg-diff out.txt", "base.mgh n1.mgh --no-absdiff", "!base.mgh n1.mgh --no-absdiff --diffpct --thresh 90", "base.mgh n1.mgh --diffabs --verbose --thresh 2 --count-thresh 500",
        f"float.mgh seg.mgh {log} --diff-ctab", "float.mgh other.mgh --log out.log", "frames.mgz frames.mgz", "aseg.mgh plain.mgh --segdiff 251 out.mgh", "aseg.mgh plain.mgh --segdiff -1 out.mgh", "m1.m3z m2.m3z --verbose --thresh 0.5", "m1.m3z m2.m3z", "m1.m3z m1.m3z", "--merge-edits n1.mgh base.mgh n2.mgh out.mgh", "--merge-edits n1.mgh base.mgh n2.mgh none/out.mgh",
        "base.mgh n1.mgh --diff none/out.mgh", "", "--help", "base.mgh", "base.mgh --zz -y", "--thresh",
    ]})  # fmt: skip


@case("cli.freesurfer.small_volumes", covers=("cli:freesurfer mri_seg_diff", "cli:freesurfer mri_compile_edits", "cli:freesurfer mri_fuse_segmentations"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer``'s ``mri_seg_diff``, ``mri_compile_edits`` and ``mri_fuse_segmentations``: their work, FS-2095, a time point
    in another space, messages."""
    points = "-a aseg.mgh seg.mgh -c plain.mgh seg.mgh -n n1.mgh n2.mgh"
    return _small_lines(ctx, {
        "mri_seg_diff": ["--seg1 aseg.mgh --seg2 plain.mgh --diff out.mgh", "--seg aseg.mgh --diff-in plain.mgh --merged out.mgz", "--seg1 seg.mgh --seg2 seg.mgh --diff out.mgh --diff-force", "--seg1 seg.mgh --seg2 other.mgh --diff out.mgh", "", "--help", "--seg1 a", "-seg1"],
        "mri_compile_edits": ["s out.mgz", "-sdir none s out.mgz", "", "-x"],
        "mri_fuse_segmentations": [f"{points} base.mgh out.mgh", f"!{points} base.mgh out.mgh", f"{points} -s 1.5 float.mgh out.mgh", f"{points} -t back.lta identity.nofile base.mgh out.mgh", f"{points} -t two.lta one.lta base.mgh out.mgh", "", "-a x base.mgh out.mgh", "-x base.mgh out.mgh"],
    })  # fmt: skip


@case("cli.freesurfer.small_transforms", covers=("cli:freesurfer mri_concatenate_lta", "cli:freesurfer mri_map_cpdat", "cli:freesurfer mri_matrix_multiply", "cli:freesurfer avi2talxfm", "cli:freesurfer talairach_afd"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer``'s small programs of linear transforms: their work, FS-1675, messages."""
    return _small_lines(ctx, {
        "mri_concatenate_lta": ["one.lta two.lta out.lta", "-invert1 -invert2 -out_type 1 two.lta one.lta out.lta", "-invert1 one.lta identity.nofile out.xfm", "-tal float.mgh other.mgh one.lta t.xfm out.lta", "-rmsdiff 50 out.txt one.lta two.lta", "one.lta t.xfm out.lta", "", "-x", "-tal", "one.lta none.lta out.lta"],
        "mri_map_cpdat": ["-in p.dat -out out.dat -lta one.lta", "-in p.dat -out out.dat -lta two.lta", "-in p.dat", "-x y"],
        "mri_matrix_multiply": ["-im a.dat -iim t.xfm -im a.dat -om out.dat -om out.xfm", "!-im a.dat -im t.xfm -om out.dat", "-fsl -im t.mat -iim t.mat -im t.mat -om out", "-fsl -bin -im t.mat -om out", "", "-im a.dat", "-im none.dat -om out.dat"],
        "avi2talxfm": ["float.mgh other.mgh m.txt out.xfm", "float.mgh none.mgh m.txt out.xfm", ""],
        "talairach_afd": ["-xfm t.xfm -afd set", "-xfm t.xfm -afd set -T 0.9", "-subj subjects/s -afd set", "-xfm none.xfm -afd set", "-xfm t.xfm -afd none", "", "-x"],
    })  # fmt: skip


def _plain_file(name: str, b: bytes) -> bytes:
    """A file without the names and the hour that FreeSurfer's formats keep."""
    b = gzip.decompress(b) if b[:2] == b"\x1f\x8b" else b
    b = re.sub(
        rb"\0\0\0\x03.{8}ProgramName: .*?CompilerVersion: [^\0]*",
        b"<command line>",
        b,
        flags=re.DOTALL,
    )
    return re.sub(rb"(?m)^(# created by ).*$", rb"\1*", b)


@case("cli.freesurfer.mri_add_new_tp", covers=("cli:freesurfer mri_add_new_tp",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_add_new_tp``: a third time point of a small head, what is not there, messages."""
    x, y, z = np.indices((24, 26, 22))
    ball = 170 - (x - 13) ** 2 - (y - 12) ** 2 - (z - 11) ** 2
    head = (ball.clip(0) + (ball > 0) * ((x * 7 + y * 5 + z * 3) % 11)).astype(np.uint8)
    for name, by in (("b", 0), ("one", 1), ("two", -1), ("three", 2)):
        (ctx.dir / name / "mri/transforms").mkdir(parents=True)
        _fs_grid(ctx.dir / "grid.mgh", np.roll(head, by, axis=1), 0, 4)
        norm = gzip.compress((ctx.dir / "grid.mgh").read_bytes(), 1, mtime=0)
        (ctx.dir / name / "mri/norm.mgz").write_bytes(norm)
    for name, by in (("one", -1), ("two", 1)):
        text = _fs_lta(f"1 0 0 0\n0 1 0 {by}\n0 0 1 0\n0 0 0 1", 0, head.shape, head.shape)
        # (this head's own grid)
        for old, new in (("size = 1.5 1 0.75", "size = 4 4 4"), ("-0.75 0.5 0.25", "-1 0 0"), ("0.25 -0.125 -0.875", "0 0 -1"), ("0 0.9375 -0.25", "0 1 0"), ("3.25 -7.5 11", "0 0 0")):  # fmt: skip
            text = text.replace(old, new)
        (ctx.dir / f"b/mri/transforms/{name}_to_b.lta").write_text(text, newline="\n")
    (ctx.dir / "b/base-tps").write_text("one\ntwo\n", newline="\n")
    hide = lambda text: re.sub(r"took .* (seconds|minutes)", "took", text)  # noqa: E731
    out = _measured(ctx, "mri_add_new_tp", ["b three", "b one", "b none", "c three", ""], hide, _plain_file)  # fmt: skip
    return out | {"list": (ctx.dir / "b/base-tps").read_text()}


@case("py.freesurfer.small_programs", covers=("lx.freesurfer.mri_diff", "lx.freesurfer.mri_seg_diff", "lx.freesurfer.mri_compile_edits", "lx.freesurfer.mri_fuse_segmentations", "lx.freesurfer.mri_add_new_tp", "lx.freesurfer.mri_concatenate_lta", "lx.freesurfer.mri_map_cpdat", "lx.freesurfer.mri_matrix_multiply", "lx.freesurfer.avi2talxfm", "lx.freesurfer.talairach_afd"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer``'s functions of the small programs, of files; ``mri_add_new_tp`` that finds no base."""
    _small_inputs(ctx.dir)
    d, fs, room = ctx.dir, lx.freesurfer, {"implementation": "clean-room", "n_threads": 2}
    points = {"aseg": [d / "aseg.mgh"], "nocc": [d / "plain.mgh"], "norm": [d / "n1.mgh"]}
    r = fs.mri_diff(d / "base.mgh", d / "n1.mgh", ssd=True, diff=True, **room)
    out = {
        "diff": r.diff.data,
        "status": str(r.status),
        "same": str(fs.mri_diff(d / "base.mgh", d / "base.mgh", **room).status),
    }
    out["seg_diff"] = fs.mri_seg_diff(
        d / "aseg.mgh", seg2=d / "plain.mgh", diff=True, subjects_dir=d, **room
    ).diff.data
    out["edits"] = fs.mri_compile_edits("s", subjects_dir=d / "subjects", **room).output.data
    out["fused"] = fs.mri_fuse_segmentations(**points, input=d / "base.mgh", **room).output.data
    out["both"] = fs.mri_concatenate_lta(d / "one.lta", d / "two.lta", **room).output.matrix
    out["points"] = fs.mri_map_cpdat(d / "p.dat", lta=d / "one.lta", **room).output.split(
        "written"
    )[0]
    fs.mri_matrix_multiply(d / "o.dat", im=[d / "a.dat"], iim=[d / "t.xfm"], **room)
    out["product"] = (d / "o.dat").read_text()
    out["talairach"] = fs.avi2talxfm(d / "float.mgh", d / "other.mgh", d / "m.txt", **room).output
    out["outlier"] = fs.talairach_afd(xfm=d / "t.xfm", afd=d / "set", **room).log.split("(")[1]
    try:
        fs.mri_add_new_tp("none", "s", subjects_dir=d / "subjects", **room)
    except RuntimeError as e:
        out["no base"] = str(e).splitlines()[0]
    return {k: np.asarray(v) if not isinstance(v, str) else v for k, v in out.items()}


@case("cli.freesurfer.mris_label2annot", covers=("cli:freesurfer mris_label2annot",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_label2annot``: recon-all's call, labels that overlap, a threshold, "unknown" with a value, a label dilated (FS-1944), the
    labels that the table names (FS-1946), messages."""
    _two_heads(ctx.dir)
    for name in ("a", "mixed"):
        text = (ctx.dir / f"{name}.label").read_text().replace("\n-1  ", "\n7  ")
        (ctx.dir / f"lh.{name}.label").write_text(text, newline="\n")
    (ctx.dir / "t.ctab").write_text("0 unknown 25 5 25 0\n1 A 200 10 30 0\n4 mixed 10 60 250 0\n5 none 1 2 3 0\n", newline="\n")  # fmt: skip
    # the call that looks for the table's own labels: no name that differs from a label file's in its case alone (lh.a.label), Windows and macOS find that one
    (ctx.dir / "own.ctab").write_text(
        (ctx.dir / "t.ctab").read_text().replace("1 A ", "1 first "), newline="\n"
    )
    on = "--s src --h lh --ctab t.ctab --surf white --annot-path ./o.annot"
    both = "--l lh.a.label --l lh.mixed.label"
    lines = [
        f"{on} {both} --maxstatwinner --noverbose", f"{on} {both} --nhits n.mgh --prn-ctab p.txt", f"{on} {both} --maxstatwinner --do-unknown-stat", f"{on} {both} --thresh 2 --no-unknown", f"{on} {both} --dilate-into-unknown mixed", f"!{on} {both} --dilate-into-unknown mixed", on.replace("t.ctab", "own.ctab"),
        "--s src --h lh --ctab t.ctab --surf white --l lh.a.label --a new", "", "--zz", "--s", "--s src", f"{on} --l a.label --l t.ctab", f"{on} {both} --surf none", f"{on} {both} --dilate-into-unknown B",
    ]  # fmt: skip
    run = re.compile(r"(?m)^(cwd|cmdline|sysname|hostname|machine|user) .*$")
    return _measured(ctx, "mris_label2annot", lines, lambda t: run.sub(r"\1", t))


@case("cli.freesurfer.mris_jacobian", covers=("cli:freesurfer mris_jacobian",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_jacobian``: recon-all's call, the logarithm, the inverse, no scale, files of two formats, messages."""
    _two_heads(ctx.dir)
    on = "src/surf/lh.white src/surf/lh.sphere.reg"
    back = "src/surf/rh.sphere.reg src/surf/lh.white"
    lines = [f"{on} ./lh.out", f"-log {back} ./lh.out", f"!-log {back} ./lh.out", f"-invert {back} ./lh.out", f"-noscale -log -invert {back} ./lh.out", f"{on} ./out.mgh", "", "-x", on, "none a b", "src/surf/lh.white trg/surf/lh.white ./lh.out"]  # fmt: skip
    return _measured(ctx, "mris_jacobian", lines)


def _measured_head(folder: Path) -> None:
    """:func:`_two_hemispheres` with a brain mask, a transform and FreeSurfer's table of the statistics."""
    _two_hemispheres(folder)
    for d in ("mri/transforms", "stats"):
        (folder / "sub" / d).mkdir()
    x, y, z = np.meshgrid(*[np.arange(n) for n in (32, 28, 26)], indexing="ij")
    labels = np.array([0, 2, 3, 41, 42, 4, 77, 77, 10, 14, 16, 8, 47, 7, 253, 24, 78, 60], np.uint8)
    _fs_grid(folder / "sub/mri/aseg.mgh", labels[(x // 2 + 3 * y + z * z) % len(labels)], 0, 1.5)
    _fs_grid(folder / "sub/mri/mask.mgh", ((x * y + z) % 5).astype(np.uint8), 0, 1.5)
    for old, new in (("aseg.mgh", "aseg.mgz"), ("mask.mgh", "brainmask.mgz")):
        raw = (folder / "sub/mri" / old).read_bytes()
        (folder / "sub/mri" / new).write_bytes(gzip.compress(raw, mtime=0))
        (folder / "sub/mri" / old).unlink()
    (folder / "sub/mri/transforms/talairach.xfm").write_text("MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n1.125 0.0625 0 3\n0 0.9375 0.125 -2\n-0.125 0 1 1.5;\n", newline="\n")  # fmt: skip
    (folder / "ASegStatsLUT.txt").write_text("".join(f"{n} L{n} {n} 1 2 0\n" for n in (4, 7, 8, 10, 14, 16, 24, 47, 60, 77, 78, 253)), newline="\n")  # fmt: skip


@case("cli.freesurfer.mri_brainvol_stats", covers=("cli:freesurfer mri_brainvol_stats",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_brainvol_stats``: recon-all's call and messages."""
    _measured_head(ctx.dir)
    return _measured(
        ctx, "mri_brainvol_stats", ["--subject sub", "", "--help", "--subject none", "--zz"]
    )


def _tiff_maps(pages: np.ndarray, bits: int = 32, top: bool = False) -> bytes:
    """A TIFF file of pages (page, row, column) of floats, or of bytes, a strip a page."""
    kind, out, link = ("<f4" if bits == 32 else "u1"), bytearray(b"II*\0" + bytes(4)), 4
    for page in pages:
        at = len(out)
        out += page.astype(kind).tobytes()
        tags = [(256, 4, page.shape[1]), (257, 4, page.shape[0]), (258, 3, bits), (259, 3, 1), (262, 3, 1), (273, 4, at), (274, 3, 1 if top else 4), (277, 3, 1), (278, 4, page.shape[0]), (279, 4, len(out) - at), (284, 3, 1), (339, 3, 3 if bits == 32 else 1)]  # fmt: skip
        out[link : link + 4] = struct.pack("<I", len(out))
        out += struct.pack("<H", len(tags)) + b"".join(struct.pack("<HHII", k, t, 1, v) for k, t, v in tags)  # fmt: skip
        link = len(out)
        out += bytes(4)
    return bytes(out)


def _maps_and_fields(folder: Path) -> None:
    """:func:`_two_heads` with maps of 8 columns and 16 rows as pictures and as a volume, and fields of the source's vertices."""
    _two_heads(folder)
    k, r, c = np.meshgrid(np.arange(4), np.arange(16), np.arange(8), indexing="ij")
    maps = (((3 * r + 5 * c + 7 * k) % 17) / 8 - (k % 2 == 0)).astype(np.float32)
    (folder / "m.tif").write_bytes(_tiff_maps(maps))
    (folder / "top.tif").write_bytes(_tiff_maps(maps, top=True))
    (folder / "bytes.tif").write_bytes(_tiff_maps(maps * 8 + 8, bits=8))
    _fs_grid(folder / "m.mgh", maps.transpose(2, 1, 0), 3, 1)
    n = 146
    for name, v in (("sulc", np.arange(n) % 9 - 4), ("amygdala_dist", np.arange(n) % 31 / 2), ("curv", (np.arange(n) * 5 % 23 - 11) / 8)):  # fmt: skip
        (folder / f"src/surf/lh.{name}").write_bytes(b"\xff\xff\xff" + np.array([n, 288, 1], ">i4").tobytes() + v.astype(">f4").tobytes())  # fmt: skip


@case("cli.freesurfer.mrisp_paint", covers=("cli:freesurfer mrisp_paint",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mrisp_paint``: recon-all's call, maps of three formats, the frame's ways, averages, a variance's root, square roots,
    positions, a subject's field beside the map, a frame that is not there (FS-1614), a picture of bytes (FS-1615), messages."""
    _maps_and_fields(ctx.dir)
    on = "src/surf/lh.sphere.reg ./lh.out"
    lines = [
        f"-a 5 m.tif#2 {on}", f"!-a 5 m.tif#2 {on}", f"-n -a 1 m.mgh {on}", f"-s -f 1 top.tif {on}", f"-coords white m.tif {on[:-6]}out.asc", f"-variance src lh 1 m.tif {on}", f"-a 2 -variance src lh 7 m.tif#2 {on}", f"m.tif#4 {on}", f"bytes.tif#1 {on}", f"!bytes.tif {on}",
        "", "-x", "-a", f"none.tif {on}", f"m.tif none {on}", f"-variance src lh 16 m.tif {on}", f"-coords pial m.tif {on}", "-nframes 2",
    ]  # fmt: skip
    return _measured(ctx, "mrisp_paint", lines)


@case("cli.freesurfer.mris_curvature_stats", covers=("cli:freesurfer mris_curvature_stats",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_curvature_stats``: recon-all's call, the curvatures of a fitted sheet, files scaled and normalized, a label, a filter
    (FS-1625), a histogram, weights, messages."""
    _maps_and_fields(ctx.dir)
    label = (ctx.dir / "a.label").read_text()
    (ctx.dir / "src/label/lh.a.label").write_text(label, newline="\n")
    on = "-F white src lh"
    lines = [
        f"-m --writeCurvatureFiles -G -o ./t.txt {on} curv sulc", f"!-m -G {on} curv", f"-G --continuous --shapeIndex -m {on}", f"-n -a 2 -c 1.5 -m {on} curv", f"-d -1 -e 2 --postScale 0.5 {on} sulc", f"-l lh.a -m -G --signedPrincipals {on} curv", f"--lowPassFilter 1 --regionalPercentages -m {on} curv", f"!--lowPassFilter 1 -G -m {on} curv", f"-h 5 {on} curv", f"-p 4 -b 0.25 -i -0.5 {on} curv",
        f"-G -m --vertexAreaNormalize {on}", f"-z 3 -m {on} curv", f"{on} none curv", "-x", "-h 0", "-c", "-F none src lh", f"-l none {on}",
    ]  # fmt: skip
    return _measured(ctx, "mris_curvature_stats", lines)


def _many_forms(folder: Path) -> None:
    """:func:`_two_heads` with the source's left surface in a volume's geometry, whole and with a hole, a part of it cut out, a second surface
    and overlays in GIFTI files."""
    _two_heads(folder)
    at, faces = _fs_octahedron(6, 3)
    at = at * np.float32(2.25)
    grid = "valid = 1\nfilename = x.mgz\nvolume = 30 32 28\nvoxelsize = 1 1.5 2\nxras   = -1 0 0\nyras   = 0 0 -1\nzras   = 0 1 0\ncras   = 1 -2 3\n"
    tag = np.array([2, 0, 20], ">i4").tobytes() + grid.encode()
    for name, scale, kept in (
        ("white", 1.0, faces),
        ("orig", 0.9375, faces),
        ("open", 1.0, faces[5:]),
    ):
        counts = np.array([len(at), len(kept)], ">i4").tobytes()
        body = (at * np.float32(scale)).astype(">f4").tobytes() + kept.astype(">i4").tobytes()
        (folder / f"src/surf/lh.{name}").write_bytes(b"\xff\xff\xfecreated by larmorx\n\n" + counts + body + tag)  # fmt: skip
    inside = np.flatnonzero(at @ np.array([1, 2, 3]) > -9)
    rows = b"".join(np.array([v + 1 if at[v, 2] > -2 else -v - 1], ">i4").tobytes() + (at[v] * np.float32(1.25)).astype(">f4").tobytes() for v in inside)  # fmt: skip
    (folder / "src/surf/lh.cut.patch").write_bytes(np.array([-1, len(inside)], ">i4").tobytes() + rows)  # fmt: skip
    data = lambda v: base64.b64encode(zlib.compress(v.tobytes())).decode()  # noqa: E731
    value = np.arange(len(at)) % 13 / 4 - 1
    arrays = [("POINTSET", at.astype("<f4"), ""), ("TRIANGLE", faces.astype("<i4"), "")]
    arrays += [("SHAPE", value.astype("<f4"), "one"), ("SHAPE", (value * value).astype("<f4"), "")]
    arrays += [("TTEST", (value + k).astype("<f4"), "") for k in (0.5, 2)]
    text = f'<?xml version="1.0" encoding="UTF-8"?>\n<GIFTI Version="1.0" NumberOfDataArrays="{len(arrays)}">\n<MetaData/>\n<LabelTable/>\n'
    for intent, v, name in arrays:
        dims = " ".join(f'Dim{i}="{n}"' for i, n in enumerate(v.shape))
        said = [("Name", name)] * bool(name) + [("ShapeDataType", "Curvature")] * (
            intent == "SHAPE"
        )
        meta = "".join(f"<MD><Name>{a}</Name><Value>{b}</Value></MD>" for a, b in said)
        kind = "INT32" if intent == "TRIANGLE" else "FLOAT32"
        text += f'<DataArray Intent="NIFTI_INTENT_{intent}" DataType="NIFTI_TYPE_{kind}" ArrayIndexingOrder="RowMajorOrder" Dimensionality="{v.ndim}" {dims} Encoding="GZipBase64Binary" Endian="LittleEndian" ExternalFileName="" ExternalFileOffset="">\n<MetaData>{meta}</MetaData>\n<Data>{data(v)}</Data>\n</DataArray>\n'
    (folder / "all.gii").write_text(text + "</GIFTI>\n", newline="\n")
    (folder / "src/label/lh.cortex.label").write_bytes((folder / "a.label").read_bytes())
    (folder / "t.txt").write_text("r1 2.5\nr2 -1\nr9 4\n", newline="\n")


def _unsigned(name: str, b: bytes) -> bytes:
    """A surface's or a GIFTI file's content without its writer, its day, the commands that made it and its
    volume's whole name; a GIFTI file's numbers unpacked."""
    if name.endswith(".gii"):
        b = re.sub(rb"<Data>([^<]*)</Data>", lambda m: b"<Data>" + zlib.decompress(base64.b64decode(m[1])).hex().encode() + b"</Data>", b)  # fmt: skip
        return re.sub(rb"(\[(?:UserName|Date|VolGeomFname|TAG_CMDLINE#\d+)\]\]></Name>\s*<Value><!\[CDATA\[)[^\]]*", rb"\1", b)  # fmt: skip
    if b[:3] == b"\xff\xff\xfe":
        # (the tags after the numbers: what says how the file was made, last)
        b = b[:3] + b[b.index(b"\n") :]
        return b[: b.rindex(b"cras")]
    return b


@case("cli.freesurfer.mris_convert", covers=("cli:freesurfer mris_convert",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mris_convert``: a surface in every format and space, moved, turned, finer (FS-2437 where it has a hole), its overlays,
    regions and labels, a part of it, a GIFTI file's overlays one by one (FS-394, FS-2145), two surfaces as one (FS-2462), the normals of a
    surface turned round (FS-2448), the measures that end the program, messages."""
    _many_forms(ctx.dir)
    white, orig = "src/surf/lh.white", "src/surf/lh.orig"
    lines = [
        *(f"{white} ./{o}" for o in ("lh.o", "o.gii", "o.asc", "o.vtk", "o.stl", "o.geo", "o.tri", "o.mgh")), f"--to-scanner {white} ./lh.o", f"--to-scanner --cras_subtract {white} ./o.asc", f"--center --left-right-rev -s 1.5 {white} ./o.gii", f"--to-surf {orig} --vol-geom mask.mgh {white} ./o.gii",
        f"--left-right-rev {white} ./o.stl", f"!--left-right-rev {white} ./o.stl", f"--upsample 2 1 {white} ./o.asc", f"--upsample 1 4 {white} ./o.stl", "--upsample 1 0 src/surf/lh.open ./o.asc", "!--upsample 1 0 src/surf/lh.open ./o.stl",
        f"-c thickness {white} ./lh.o", f"-c thickness {white} ./lh.o.gii", f"--mergegifti -c thickness lh.thickness {white} ./o.gii", f"-c none {white} ./o.asc", f"!-c none {white} ./o.asc",
        f"--annot p.annot {white} ./o.gii", f"--annot p.annot --no-writect {white} ./o.gii", f"--annot p.annot {white} ./o.mgh", f"--annot p.annot --parcstats t.txt {white} ./o.asc", f"--label a.label V1 {white} ./lh.o.annot", f"--label a.label V1 --labelstats ./s.gii {white} ./o.gii",
        f"-n {white} ./o.asc", f"-v {white} ./o.txt", f"-a {white} ./o.txt", "-p src/surf/lh.cut.patch ./lh.o", "-p src/surf/lh.cut.patch ./o.asc", "!-p src/surf/lh.cut.patch ./o.gii", f"-p -o {orig} src/surf/lh.cut.patch ./o.gii",
        "--splitgifti --giftioutdir . all.gii ./o.asc", "!--splitgifti --giftioutdir . all.gii ./o.stl", f"--combinesurfs {white} {orig} ./lh.both", f"!--combinesurfs {white} {orig} ./lh.both", f"--combinesurfs {white} {orig} ./o.gii",
        f"--volume2 {orig} {white} nolabel ./lh.v", "--volume src lh ./v.mgh", f"--area {white} ./a.mgh", f"--angle {white} ./a.mgh", f"--max-edge-stat {white} 0 ./e.mgh", f"--max-edge-stat {white} 2 ./e.mgh", f"--label2mask {white} a.label ./m.mgh", f"--to-curv mask.mgh {white} ./lh.c",
        "", "--zz", "--da_num", white, "none ./lh.o", f"--to-scanner --to-tkr {white} ./lh.o", f"-r {white} ./lh.o", "-p --upsample 1 1 src/surf/lh.cut.patch ./lh.o", f"--annot none {white} ./o.gii",
    ]  # fmt: skip
    return _measured(ctx, "mris_convert", lines, plain=_unsigned)


@case("py.freesurfer.mris_convert", covers=("lx.freesurfer.mris_convert",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_convert``: a surface into memory, turned and finer; its regions in a file."""
    _many_forms(ctx.dir)
    room: dict[str, Any] = {"implementation": "clean-room", "n_threads": 2}
    a = lx.freesurfer.mris_convert(ctx.dir / "all.gii", left_right_rev=True, upsample=(1, 1), **room)  # fmt: skip
    b = lx.freesurfer.mris_convert(ctx.dir / "src/surf/lh.white", ctx.dir / "o.annot", annot=ctx.dir / "src/label/lh.p.annot", **room)  # fmt: skip
    regions = lx.freesurfer.read_annotation(b.output)
    return {"vertices": a.output.vertices, "faces": a.output.faces, "regions": regions.regions}


@case("py.freesurfer.mrisp_paint", covers=("lx.freesurfer.mrisp_paint", "lx.freesurfer.mris_curvature_stats"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer``'s ``mrisp_paint`` and ``mris_curvature_stats`` of files."""
    _maps_and_fields(ctx.dir)
    room: dict[str, Any] = {"implementation": "clean-room", "n_threads": 2}
    a = lx.freesurfer.mrisp_paint(ctx.dir / "m.tif", ctx.dir / "src/surf/lh.sphere.reg", frame=2, averages=1, **room)  # fmt: skip
    b = lx.freesurfer.mris_curvature_stats("src", "lh", curvatures=["curv"], surface="white", own=True, extremes=True, subjects_dir=ctx.dir, **room)  # fmt: skip
    return {"values": np.asarray(a.output), "table": b.table}


@case("py.freesurfer.mris_label2annot", covers=("lx.freesurfer.mris_label2annot", "lx.freesurfer.mris_jacobian", "lx.freesurfer.mri_brainvol_stats"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer``'s ``mris_label2annot``, ``mris_jacobian`` and ``mri_brainvol_stats`` of files."""
    _two_heads(ctx.dir)
    _measured_head(ctx.dir)
    (ctx.dir / "lh.a.label").write_bytes((ctx.dir / "a.label").read_bytes())
    (ctx.dir / "t.ctab").write_text("0 unknown 25 5 25 0\n1 a 200 10 30 0\n", newline="\n")
    room: dict[str, Any] = {"implementation": "clean-room", "n_threads": 2}
    with mock.patch.dict(os.environ, {"FREESURFER_HOME": os.fspath(ctx.dir)}):
        a = lx.freesurfer.mris_label2annot("src", "lh", ctab=ctx.dir / "t.ctab", labels=[ctx.dir / "lh.a.label"], surf="white", subjects_dir=ctx.dir, **room)  # fmt: skip
        j = lx.freesurfer.mris_jacobian(ctx.dir / "src/surf/lh.white", ctx.dir / "src/surf/lh.sphere.reg", **room)  # fmt: skip
        s = lx.freesurfer.mri_brainvol_stats("sub", subjects_dir=ctx.dir, **room)
    table = lx.freesurfer.read_stats(s.table)
    return {"regions": a.output.regions, "ratio": np.asarray(j.output), "volumes": np.array([m.value for m in table.measures.values()])}  # fmt: skip


@case("py.freesurfer.mris_sphere", covers=("lx.freesurfer.mris_sphere",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mris_sphere`` of a surface in memory, and of a file to files."""
    at, faces = _fs_octahedron(6, 1)
    given = lx.freesurfer.Surface(at.astype(np.float32), faces.astype(np.int32), "lh")
    room: dict[str, Any] = {"implementation": "clean-room"}
    memory = lx.freesurfer.mris_sphere(given, quick=True, averages=4, seed=1, n_threads=2, **room)
    again = lx.freesurfer.mris_sphere(memory.output, ctx.dir / "rh.out", quick=True, averages=1, steps=2, seed=3, neighbors=(3, 4), radius=50, inflation_steps=3, n_threads=3, **room)  # fmt: skip
    return {"coordinates": memory.output.vertices, "faces": memory.output.faces, "again": lx.freesurfer.read_surface(again.output).vertices}  # fmt: skip


@case("cli.freesurfer.mri_binarize", covers=("cli:freesurfer mri_binarize",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx freesurfer mri_binarize`` (``--noverbose``: the report names the machine): ranges,
    labels, a mask and a merge, the changes of a mask, a crop in both modes (FS-269), islands and
    holes, replacements, the options that are programs of their own, messages."""
    io, seg = "--noverbose --i float.mgh --o out.mgh", "--noverbose --i seg.mgh --o out.mgh"
    return _fs_lines(ctx, "mri_binarize", [
        f"{io} --min 20 --max 90", f"{io} --rmax 1.1 --rmin 0.3 --mask mask.mgz --merge seg.mgh", "--noverbose --i frames.mgz --o out.mgz --max 9 --uchar --zero-edges", f"{io} --pct 12.5 --abs --dilate 1 --erode-edge 1 --bincol",
        f"{seg} --match 2 41 --count out.txt", f"{seg} --gm", f"{seg} --scm-lh --binval 3", "--noverbose --i mask.mgz --o out.mgh --min 1 --bb 0", "!--noverbose --i mask.mgz --o out.mgh --min 1 --bb 0", f"{seg} --replaceonly 2 3 --replaceonly 3 9",
        f"{seg} --replaceonly-nn 2 3", "--noverbose --i frames.mgz --o out.mgh --frame-sum --min 30 --neg", "--ohe seg.mgh out.mgh 2 41", "--crop-around-ras out.mgh seg.mgh nolta 1 0 0 5 4 3",
        "", "--foo", "-min 3", f"{seg} --min 1 --match 2", "--i seg.mgh", f"{seg} --match 2 --remove-islands --binval 0",
    ])  # fmt: skip


@case("py.freesurfer.mri_binarize", covers=("lx.freesurfer.mri_binarize",))
def _(ctx: Context) -> dict[str, Any]:
    """``lx.freesurfer.mri_binarize`` of files and of an image in memory."""
    _fs_inputs(ctx.dir)
    grid = np.arange(8 * 9 * 10, dtype=np.float32).reshape(8, 9, 10) % 89
    affine = np.array([[-2.0, 0, 0, 9], [0, 0, 1.5, -8], [0, -1, 0, 7], [0, 0, 0, 1]])
    labels = lx.freesurfer.mri_binarize(ctx.dir / "seg.mgh", structures="wm", mask=ctx.dir / "mask.mgz", uint8=True)  # fmt: skip
    moved = lx.freesurfer.mri_binarize(ctx.dir / "seg.mgh", replace={2: 3, 3: 41})
    memory = lx.freesurfer.mri_binarize((grid, affine), minimum=40, erode=1, erode_neighbours="face", bounding_box=1, n_threads=2)  # fmt: skip
    return {"labels": labels.data, "moved": moved.data, "memory": memory.data, "affine": memory.affine}  # fmt: skip


def _workbench_ball(n: int, rng: np.random.Generator, shaken: float = 0.0) -> lx.workbench.Surface:
    """An octahedron whose triangles are divided ``n`` times, its vertices moved a little, on a sphere of
    radius 100 (whole numbers and square roots alone)."""
    seen: dict[tuple[int, int, int], int] = {}
    triangles = []
    for x, y, z in ((x, y, z) for x in (1, -1) for y in (1, -1) for z in (1, -1)):

        def at(i: int, j: int, x: int = x, y: int = y, z: int = z) -> int:
            return seen.setdefault((x * (n - i - j), y * i, z * j), len(seen))

        for i in range(n):
            for j in range(n - i):
                some = [(at(i, j), at(i + 1, j), at(i, j + 1))]
                if i + j < n - 1:
                    some.append((at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)))
                triangles += some if x * y * z > 0 else [(a, c, b) for a, b, c in some]
    points = np.array(list(seen), float) + rng.integers(-64, 65, (len(seen), 3)) / 64 * shaken
    points *= 100 / np.sqrt((points * points).sum(1, keepdims=True))
    return lx.workbench.Surface(points.astype(np.float32), np.array(triangles), "CortexLeft")


_WORKBENCH_CLEAN = {"implementation": "clean-room", "n_threads": 2, "provenance": False}


@case("py.workbench.surfaces", covers=("lx.workbench.metric_mask", "lx.workbench.surface_affine_regression", "lx.workbench.surface_apply_affine", "lx.workbench.surface_modify_sphere"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """The clean room of Workbench's simple commands: a mask with NaN and -0 on both sides, an affine from
    millimetres and one of FLIRT's between two volumes, the affine between two surfaces, a sphere moved to
    the origin and given another radius."""
    rng, wb = np.random.default_rng(31), lx.workbench
    ball = _workbench_ball(6, rng, 0.25)
    n = len(ball.coordinates)
    values = rng.integers(-500, 500, (n, 3)).astype(np.float32) / 16
    values[::7, 1], values[1::7, 2] = np.nan, -0.0
    masked = wb.metric_mask(values, rng.integers(-1, 2, n) * 0.5, **_WORKBENCH_CLEAN)
    affine = np.array([[0.9, 0.1, -0.02, 3], [-0.1, 1.05, 0.03, -7.5], [0.01, 0.02, 0.97, 10]])
    moved = wb.surface_apply_affine(ball, affine, **_WORKBENCH_CLEAN)
    volumes = (ctx.dir / "one.nii", ctx.dir / "two.nii.gz")
    for name, shape, m in (
        (volumes[0], (9, 11, 7), [[-2, 0, 0, 9], [0, 2, 0, -8], [0, 0, 3, 7], [0, 0, 0, 1]]),
        (volumes[1], (8, 8, 8), [[1, 0.25, 0, -4], [-0.25, 1, 0, 5], [0, 0, 1, 6], [0, 0, 0, 1]]),
    ):
        lx.Image(np.zeros(shape, np.uint8), np.array(m, float)).save(name)
    flirt = wb.surface_apply_affine(ball, affine, flirt=volumes, **_WORKBENCH_CLEAN)
    found = wb.surface_affine_regression(ball, flirt, implementation="clean-room", n_threads=2)
    sphere = wb.surface_modify_sphere(moved, 42.5, recenter=True, **_WORKBENCH_CLEAN)
    return {
        "masked": np.nan_to_num(masked.data, nan=1e9),
        "moved": moved.coordinates,
        "flirt": flirt.coordinates,
        "affine": np.array(found.matrix),
        "sphere": sphere.coordinates,
    }


def _workbench_meshes(mode: str) -> dict[str, Any]:
    """Values, a surface and a sphere taken to another mesh; some triangles have two corners at one
    place."""
    rng, wb = np.random.default_rng(32), lx.workbench
    fine, coarse = _workbench_ball(11, rng, 0.2), _workbench_ball(7, rng, 0.3)
    joined = coarse.coordinates.copy()
    for t in coarse.triangles[[3, 17, 44, 71, 88, 99]]:
        joined[t[0]] = joined[t[1]]
    coarse = wb.Surface(joined, coarse.triangles, "CortexLeft")
    n = len(fine.coordinates)
    shapes = [
        wb.Surface(s.coordinates * np.float32([0.5, 0.75, 0.25]), s.triangles, "CortexLeft")
        for s in (fine, coarse)
    ]
    how = {**_WORKBENCH_CLEAN, "upstream_defects": mode}
    values = rng.integers(-4000, 4000, (n, 2)).astype(np.float32) / 32
    region = rng.integers(0, 4, n) > 0
    down = wb.metric_resample(values, fine, coarse, "ADAP_BARY_AREA", area_surfs=(shapes[0], shapes[1]), current_roi=region, valid_roi=True, **how)  # fmt: skip
    up = wb.metric_resample(down.data, coarse, fine, "BARYCENTRIC", largest=True, **how)
    surface = wb.surface_resample(shapes[1], coarse, fine, **how)
    after = _workbench_ball(7, np.random.default_rng(33), 0.6)
    after = wb.Surface(after.coordinates, coarse.triangles, "CortexRight")
    moved = wb.surface_sphere_project_unproject(fine, coarse, after, **how)
    assert down.valid is not None
    return {"down": down.data, "valid": down.valid.data, "up": up.data, "surface": surface.coordinates, "moved": moved.coordinates}  # fmt: skip


@case("py.workbench.meshes", covers=("lx.workbench.metric_resample", "lx.workbench.surface_resample", "lx.workbench.surface_sphere_project_unproject"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """The clean room of Workbench's commands from one mesh to another, triangles without an inside taken
    for their edges (WB-11 corrected)."""
    return _workbench_meshes("fix")


@case("py.workbench.meshes.reproduce")
def _(ctx: Context) -> dict[str, Any]:
    """The same with Workbench's half-line in such a triangle's place (WB-11)."""
    return _workbench_meshes(REPRODUCE)


def _workbench_columns(mode: str) -> dict[str, Any]:
    """Regions without holes and islands, and the three ways of the dilation."""
    rng, wb = np.random.default_rng(35), lx.workbench
    ball = _workbench_ball(8, rng, 0.25)
    n = len(ball.coordinates)
    how = {**_WORKBENCH_CLEAN, "upstream_defects": mode}
    region = (rng.integers(0, 5, (n, 2)) > [1, 2]).astype(np.float32)
    areas = rng.integers(1, 9, n).astype(np.float32) / 4
    values = rng.integers(-900, 900, (n, 3)).astype(np.float32) / 8
    values[rng.integers(0, 3, n) == 0] = 0
    bad = rng.integers(0, 2, n).astype(np.float32)
    out = {
        "filled": wb.metric_fill_holes(ball, region, **how),
        "alone": wb.metric_remove_islands(ball, region, corrected_areas=areas, **how),
        "mean": wb.metric_dilate(values, ball, 30, corrected_areas=areas, **how),
        "legacy": wb.metric_dilate(values, ball, 30, exponent=2, legacy_cutoff=True, **how),
        "nearest": wb.metric_dilate(values, ball, 25, "nearest", bad_vertices=bad, **how),
        "linear": wb.metric_dilate(values, ball, 40, "linear", data_roi=1 - bad, **how),
    }
    return {name: metric.data for name, metric in out.items()}


@case("py.workbench.columns", covers=("lx.workbench.metric_dilate", "lx.workbench.metric_fill_holes", "lx.workbench.metric_remove_islands"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """The clean room of Workbench's commands on regions and on values without data."""
    return _workbench_columns("fix")


@case("py.workbench.columns.reproduce")
def _(ctx: Context) -> dict[str, Any]:
    """The same with Workbench's defects."""
    return _workbench_columns(REPRODUCE)


def _workbench_volumes(mode: str) -> dict[str, Any]:
    """A surface moved by a field, volumes of signed distances, and a volume's values on a surface by each
    method."""
    rng, wb = np.random.default_rng(36), lx.workbench
    ball = _workbench_ball(5, rng, 0.25)
    n = len(ball.coordinates)
    inner, middle, outer = (
        wb.Surface(ball.coordinates * np.float32(r / 100), ball.triangles, "CortexLeft")
        for r in (5.25, 6.5, 7.75)
    )
    affine = np.array([[-1.5, 0.125, 0, 11], [0.125, 1.5, 0.25, -12], [0, -0.25, 1.75, -11], [0, 0, 0, 1]])  # fmt: skip
    how = {**_WORKBENCH_CLEAN, "upstream_defects": mode}
    field = lx.Image(rng.integers(-64, 65, (16, 16, 14, 3)).astype(np.float32) / 32, affine)
    volume = lx.Image(rng.integers(0, 4000, (16, 16, 14, 2)).astype(np.int16), affine)
    region = lx.Image((rng.integers(0, 6, (16, 16, 14)) > 0).astype(np.uint8), affine)
    out: dict[str, Any] = {"warped": wb.surface_apply_warpfield(middle, field, **how).coordinates}
    for winding in ("EVEN_ODD", "NORMALS"):
        d = wb.create_signed_distance_volume(middle, region, exact_limit=2, approx_limit=5, fill_value=-1, winding=winding, roi=True, **how)  # fmt: skip
        assert d.roi is not None
        out |= {f"{winding}.distance": d.distance.data, f"{winding}.roi": d.roi.data}
    ribbon, thickness = functools.partial(wb.RibbonConstrained, inner, outer), np.full(n, 2.5)
    methods = {
        "trilinear": "trilinear",
        "cubic": "cubic",
        "enclosing": "enclosing",
        "ribbon": ribbon(volume_roi=region, dilate_missing=4.0),
        "thin": ribbon(volume_roi=region, weighted=True, thin_columns=True, gaussian=1.5),
        "points": ribbon(voxel_subdiv=2, interpolate="trilinear"),
        "myelin": wb.MyelinStyle(region, thickness, 1.5),
    }
    for name, method in methods.items():
        some = {"bad_vertices": True, "voxel_weights": True} if name in ("ribbon", "thin") else {}
        mapped = wb.volume_to_surface_mapping(volume, middle, method, **some, **how)
        out[name] = np.nan_to_num(mapped.data, nan=1e9)
        if some:
            assert mapped.bad_vertices is not None and mapped.voxel_weights is not None
            out[f"{name}.bad"] = mapped.bad_vertices.data
            out[f"{name}.weights"] = np.concatenate([np.c_[w.indices, w.weights] for w in mapped.voxel_weights])  # fmt: skip
    return out


@case("py.workbench.volumes", covers=("lx.workbench.create_signed_distance_volume", "lx.workbench.surface_apply_warpfield", "lx.workbench.volume_to_surface_mapping"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """The clean room of Workbench's commands with volumes."""
    return _workbench_volumes("fix")


@case("py.workbench.volumes.reproduce")
def _(ctx: Context) -> dict[str, Any]:
    """The same with Workbench's defects."""
    return _workbench_volumes(REPRODUCE)


@case("cli.workbench.wb_command", covers=("cli:workbench wb_command",))
def _(ctx: Context) -> dict[str, Any]:
    """``larmorx workbench wb_command``'s clean room: a file it writes, byte for byte (its own compressor), and
    a line that is refused."""
    rng = np.random.default_rng(34)
    ball = _workbench_ball(5, rng, 0.25)
    n = len(ball.coordinates)
    ball.save(ctx.dir / "in.surf.gii")
    values = rng.integers(-500, 500, (n, 2)).astype(np.float32) / 16
    lx.workbench.Metric(values, ("one", "a <b>"), "CortexLeft").save(ctx.dir / "in.func.gii")
    line = ("--n-threads", "2", "workbench", "wb_command")
    files = [str(ctx.dir / f) for f in ("in.func.gii", "in.func.gii", "out.func.gii")]
    cli(*line, "-metric-mask", *files, "-disable-provenance")
    spheres = [str(ctx.dir / f) for f in ("in.surf.gii", "out.surf.gii")]
    cli(*line, "-surface-modify-sphere", spheres[0], "50", spheres[1], "-disable-provenance")
    refused, _ = cli_status(*line, "-metric-mask", *files, "-column", "3")
    return {
        "metric": (ctx.dir / "out.func.gii").read_bytes(),
        "surface": (ctx.dir / "out.surf.gii").read_bytes(),
        "hints": cli(*line, "-completion", "-metric-mask", "a").encode(),
        "refused": str(refused).encode(),
    }


@case("py.workbench.files", covers=("lx.workbench.Metric.load", "lx.workbench.Metric.save", "lx.workbench.Surface.load", "lx.workbench.Surface.save"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """``lx.workbench``'s GIFTI files written and read again, and a metric of another program: a big-endian
    table stored column by column in base64, and whole numbers as text."""
    rng = np.random.default_rng(12)
    values = rng.integers(-900, 900, (20, 2)).astype(np.float32) / 8
    metric = lx.workbench.Metric(values, ("one", "a <b> & c"), "CortexRight", {"by": "hand"})
    metric.save(ctx.dir / "m.func.gii")
    surface = lx.workbench.Surface(
        values.reshape(-1)[:39].reshape(13, 3), rng.integers(0, 13, (7, 3)), "CortexLeft"
    )
    surface.save(ctx.dir / "s.surf.gii")
    table = base64.b64encode(values.astype(">f4").tobytes(order="F")).decode()
    head = '<DataArray Intent="NIFTI_INTENT_NONE" ArrayIndexingOrder="ColumnMajorOrder" ExternalFileName="" ExternalFileOffset=""'
    given = {
        "table.func.gii": f'{head} DataType="NIFTI_TYPE_FLOAT32" Dimensionality="2" Dim0="20" Dim1="2" Encoding="Base64Binary" Endian="BigEndian"><Data>{table}</Data></DataArray>',
        "text.func.gii": f'{head} DataType="NIFTI_TYPE_INT32" Dimensionality="1" Dim0="3" Encoding="ASCII" Endian="LittleEndian"><Data>\n5 -6\n7 </Data></DataArray>',
    }
    out: dict[str, Any] = {}
    for name, array in given.items():
        (ctx.dir / name).write_text(
            f'<GIFTI Version="1.0" NumberOfDataArrays="1">{array}</GIFTI>', encoding="utf-8"
        )
    for name in ("m.func.gii", *given):
        m = lx.workbench.Metric.load(ctx.dir / name)
        out[name] = m.data
        out[f"{name}.words"] = f"{m.names} {m.structure} {dict(m.metadata)}".encode()
    s = lx.workbench.Surface.load(ctx.dir / "s.surf.gii")
    return out | {"points": s.coordinates, "triangles": s.triangles, "words": str(s.structure).encode()}  # fmt: skip


# --- DICOM ------------------------------------------------------------------------------------------


def _element(group: int, element: int, vr: str, value: Any) -> bytes:
    """A DICOM element (explicit types, the lowest byte first)."""
    if vr == "US":
        data = struct.pack(f"<{len(value)}H", *value) if isinstance(value, tuple) else struct.pack("<H", value)  # fmt: skip
    elif vr == "FD":
        data = struct.pack(f"<{len(value)}d", *value)
    else:
        data = value.encode() if isinstance(value, str) else bytes(value)
    if len(data) % 2:
        data += b"\0" if vr in ("UI", "OB") else b" "
    head = struct.pack("<HH2s", group, element, vr.encode())
    if vr in ("OB", "OW"):
        return head + struct.pack("<xxI", len(data)) + data
    return head + struct.pack("<H", len(data)) + data


def _scanned(path: Path, elements: dict[tuple[int, int], tuple[str, Any]]) -> None:
    """A DICOM file (part 10) of these elements."""
    meta = _element(2, 2, "UI", "1.2.840.10008.5.1.4.1.1.4") + _element(2, 3, "UI", "1.2.3.4")
    meta += _element(2, 16, "UI", "1.2.840.10008.1.2.1")
    body = b"".join(_element(*tag, *elements[tag]) for tag in sorted(elements))
    size = _element(2, 0, "UL", struct.pack("<I", len(meta)))
    path.write_bytes(bytes(128) + b"DICM" + size + meta + body)


def dicom_folder(root: Path) -> Path:
    """Three series of a Siemens scanner in two folders: 3 volumes of 4 slices with their times (an accent
    in the protocol's name), 4 diffusion volumes of 3 slices with their gradients, and a colour image."""
    folder = root / "scan"
    (folder / "more").mkdir(parents=True)

    def common(series: int, number: int, protocol: str, z: float) -> dict:
        return {
            (8, 5): ("CS", "ISO_IR 192"),
            (8, 8): ("CS", "ORIGINAL\\PRIMARY\\M\\ND"),
            (8, 0x18): ("UI", f"1.2.3.{series}.{number}"),
            (8, 0x20): ("DA", "20240102"),
            (8, 0x22): ("DA", "20240102"),
            (8, 0x30): ("TM", "101010"),
            (8, 0x60): ("CS", "MR"),
            (8, 0x70): ("LO", "SIEMENS"),
            (8, 0x103E): ("LO", f"series {series}"),
            (0x10, 0x10): ("PN", "Name^Given"),
            (0x18, 0x23): ("CS", "2D"),
            (0x18, 0x50): ("DS", "3"),
            (0x18, 0x80): ("DS", "2000"),
            (0x18, 0x81): ("DS", "30"),
            (0x18, 0x1020): ("LO", "syngo MR B17"),
            (0x18, 0x1030): ("LO", protocol),
            (0x18, 0x1312): ("CS", "COL"),
            (0x18, 0x5100): ("CS", "HFS"),
            (0x20, 0xD): ("UI", "1.2.3"),
            (0x20, 0xE): ("UI", f"1.2.3.{series}"),
            (0x20, 0x11): ("IS", str(series)),
            (0x20, 0x12): ("IS", "1"),
            (0x20, 0x13): ("IS", str(number)),
            (0x20, 0x32): ("DS", f"-10\\-8\\{z}"),
            (0x20, 0x37): ("DS", "1\\0\\0\\0\\1\\0"),
            (0x28, 2): ("US", 1),
            (0x28, 4): ("CS", "MONOCHROME2"),
            (0x28, 0x10): ("US", 6),
            (0x28, 0x11): ("US", 8),
            (0x28, 0x30): ("DS", "2\\2.5"),
            (0x28, 0x100): ("US", 16),
            (0x28, 0x101): ("US", 12),
            (0x28, 0x102): ("US", 11),
            (0x28, 0x103): ("US", 0),
        }

    voxels = ints(1212, (48, 24), 0, 4096).astype("<u2")
    for n in range(12):
        volume, z = divmod(n, 4)
        its = common(3, n + 1, "Kopf Übersicht", 3 * z)
        tenth = 101010000 + 2000 * volume + 500 * (z * 2 % 4 + z // 2)
        its |= {
            (8, 0x32): ("TM", f"{tenth // 1000}.{tenth % 1000:03d}"),
            (0x18, 0x20): ("CS", "EP"),
            (0x7FE0, 0x10): ("OW", voxels[:, n].tobytes()),
        }
        _scanned(folder / f"{(7 * n) % 12:02d}.dcm", its)
    directions = [(0.0, 0.0, 0.0), (0.6, 0.8, 0.0), (0.0, -0.6, 0.8), (1.0, 0.0, 0.0)]
    for n in range(12):
        volume, z = divmod(n, 3)
        its = common(5, n + 1, "diff", 3 * z)
        its |= {
            (0x18, 0x20): ("CS", "EP"),
            (0x19, 0x10): ("LO", "SIEMENS MR HEADER"),
            (0x19, 0x100C): ("IS", str(1000 * (volume > 0))),
            (0x7FE0, 0x10): ("OW", voxels[:, 12 + n].tobytes()),
        }
        if volume:
            its[0x19, 0x100E] = ("FD", directions[volume])
        _scanned(folder / "more" / f"d{n:02d}", its)
    its = common(9, 1, "colour", 0) | {
        (0x28, 2): ("US", 3),
        (0x28, 4): ("CS", "RGB"),
        (0x28, 6): ("US", 0),
        (0x28, 0x100): ("US", 8),
        (0x28, 0x101): ("US", 8),
        (0x28, 0x102): ("US", 7),
        (0x7FE0, 0x10): ("OW", ints(1213, (144,), 0, 256).astype(np.uint8).tobytes()),
    }
    _scanned(folder / "more" / "colour.dcm", its)
    return folder


#: larmorx's version, which a conversion's words and sidecars name.
_VERSION = rb"larmorx \d+\.\d+\.\d+[-.a-z\d]*"


def _dicom_text(text: str, ctx: Context) -> str:
    """What a conversion says without larmorx's version, the time it took and the folder."""
    text = text.replace(str(ctx.dir), "<folder>").replace(os.sep, "/")
    text = re.sub(_VERSION.decode(), "larmorx <version>", text)
    text = re.sub(r"\(\d+-bit \w+\)", "(<system>)", text)
    return re.sub(r"Conversion required .*", "Conversion required <time>", text)


def _dicom_help(text: str) -> str:
    """The help without what the program words by the system: on Windows there is no ``-u``, and ``--progress``
    and the examples are others."""
    text = text[: text.index(" Examples :\n")]
    lines = [s for s in text.splitlines() if not s.startswith(("  -u :", "  --progress :"))]
    return "\n".join(lines)


def _dicom_file(path: Path) -> bytes:
    """A file of a conversion, without larmorx's version where it is told."""
    data = path.read_bytes()
    told = path.suffix in (".json", ".nrrd")
    return re.sub(_VERSION, b"larmorx <version>", data) if told else data


@case("py.dicom.memory", covers=("lx.dicom.dcm2niix", "lx.dicom.DicomSeries.load", "lx.dicom.find_files"))  # fmt: skip
def _(ctx: Context) -> dict[str, Any]:
    """Three series into memory, corrected and as dcm2niix has them: voxels, headers, gradients, sidecars, the
    files each is made of."""
    folder = dicom_folder(ctx.dir)
    found = lx.dicom.find_files(folder)
    out: dict[str, Any] = {"found": "\n".join(p.relative_to(folder).as_posix() for p in found)}
    for mode in ("fix", REPRODUCE):
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            # (The files one by one: as the disk lists a folder is not the same everywhere.)
            done = lx.dcm2niix(found, name="%s_%p_%d", n_threads=2, upstream_defects=mode)
        out[f"{mode}.names"] = "\n".join(s.name for s in done)
        for s in done:
            at = f"{mode}.{s.number}"
            image = s.load()
            out[f"{at}.data"], out[f"{at}.affine"] = image.data, image.affine
            if image.header is not None:
                out[f"{at}.header"] = image.header.to_bytes()
            out[f"{at}.sidecar"] = _dicom_text(s.sidecar_text, ctx)
            out[f"{at}.files"] = "\n".join(p.name for p in s.files)
            if s.gradients is not None:
                out[f"{at}.bvals"], out[f"{at}.bvecs"] = s.gradients.bvals, s.gradients.bvecs
    return out


@case("py.dicom.files", covers=("lx.dicom.dcm2niix", "lx.dicom.rename_files"))
def _(ctx: Context) -> dict[str, Any]:
    """Compressed files with BIDS names and folders, an NRRD file, sidecars alone, and the DICOM files copied
    under names of their own."""
    folder = dicom_folder(ctx.dir)
    out: dict[str, Any] = {}
    for at, options in {
        "gz": {"name": "%p/%s_%n", "compress": 9, "crop": True, "comment": "golden", "big_endian": True},
        "nrrd": {"name": "%s", "format": "nrrd", "anonymous": False},
        "only": {"name": "%s", "sidecar": "only", "ignore_derived": True},
    }.items():  # fmt: skip
        into = ctx.dir / at
        into.mkdir()
        lx.dcm2niix(folder, into, **options)
        for name in files_under(str(into)).split("\n"):
            out[f"{at}/{name}"] = _dicom_file(into / name)
    into = ctx.dir / "renamed"
    into.mkdir()
    lx.dicom.rename_files(folder, into)
    out["renamed"] = files_under(str(into))
    return out


@case("cli.dcm2niix", covers=("cli:dcm2niix",))
def _(ctx: Context) -> dict[str, Any]:
    """The command with the program's own arguments, corrected and reproduced."""
    folder = dicom_folder(ctx.dir)
    out: dict[str, Any] = {}
    for mode in ("fix", REPRODUCE):
        into = ctx.dir / mode
        into.mkdir()
        # (A list for the program's way: it takes a folder's files as the disk lists them.)
        source = folder if mode == "fix" else ctx.dir / "list.txt"
        listed = sorted(p for p in folder.rglob("*") if p.is_file())
        (ctx.dir / "list.txt").write_text("\n".join(map(str, listed)) + "\n", encoding="utf-8")
        args = ["-g", "i", "-z", "y", "-f", "%s_%p_é", "-s", "n" if mode == "fix" else "y"]
        said = cli("--n-threads", "2", "dcm2niix", *args, "-o", str(into), str(source), upstream_defects=mode)  # fmt: skip
        if mode == "fix":
            out["said"] = _dicom_text(said, ctx)
        for name in files_under(str(into)).split("\n"):
            out[f"{mode}/{name}"] = _dicom_file(into / name)
    # (the help names the settings file in the user's home: a home of the case's own, on every system)
    was = {name: os.environ.get(name) for name in ("HOME", "USERPROFILE")}
    os.environ.update(dict.fromkeys(was, str(ctx.dir)))
    try:
        said = _dicom_text(cli("dcm2niix", "-g", "i", "-h"), ctx)
    finally:
        for name, value in was.items():
            if value is None:
                del os.environ[name]
            else:
                os.environ[name] = value
    out["help"] = _dicom_help(said)
    return out


def _par_rec(folder: Path) -> None:
    """A Philips scan of two volumes of four turned slices of 6 x 5 pixels, coronal ones called transverse."""
    top = {
        "Protocol name": "EPI rest", "Acquisition nr": 4, "Max. number of echoes": 1, "Max. number of slices/locations": 4,
        "Max. number of dynamics": 2, "Repetition time [ms]": 2000.0,
        "Angulation midslice(ap,fh,rl)[degr]": "3.00 -5.00 10.00", "Off Centre midslice(ap,fh,rl) [mm]": "4.0 -6.0 2.0",
    }  # fmt: skip
    text = "# CLINICAL TRYOUT   Research image export tool   V4.2\n"
    text += (
        "".join(f".    {k:<35}:   {v}\n" for k, v in top.items()) + "# === IMAGE INFORMATION ===\n"
    )
    # (The slices' middles, 3 mm apart along the third axis of a coronal slice turned so.)
    middles = [(-0.41, -6.79, 1.61), (2.53, -6.26, 1.87), (5.47, -5.74, 2.13), (8.41, -5.21, 2.39)]
    for n in range(8):
        k, t = n % 4, n // 4
        ap, fh, rl = middles[k]
        text += (
            f"{k + 1} 1 {t + 1} 1 0 1 {n} 16 100 6 5 0.0 1.5 0.01 1 2 3.00 -5.00 10.00 {ap} {fh} {rl} "
            f"3.0 0.0 0 1 0 2 2.0 2.0 30.0 {2.0 * t} 0.0 0.0 1 90.0 0 0 0 1 0.0 1 1 8 0 0 0 0 1\n"
        )
    (folder / "scan.PAR").write_text(text, encoding="utf-8")
    (folder / "scan.REC").write_bytes(ints(1301, (240,), 0, 4096).astype("<i2").tobytes())


def _ecat(folder: Path) -> None:
    """Three frames of an emission scan, 5 x 4 x 3 voxels, each with its scale and duration; the last comes
    first in the file."""
    out = bytearray(512 * 9)
    for at, form, *values in [
        (0, "14s32sHHH", b"MATRIX72v", b"phantom", 72, 962, 7),
        (62, "I8sf32s", 1_400_000_000, b"F-18", 6586.2, b"FDG"),
        (110, "f", 10.0),  # the tilt
        (144, "f", 1.0),
        (352, "4H", 3, 3, 1, 1),  # planes, frames
        (512, "4i", 28, 2, 0, 3),
    ]:
        struct.pack_into(">" + form, out, at, *values)
    voxels = ints(1302, (3, 60), -3000, 20000).astype(">i2")
    for i, frame in enumerate((3, 1, 2)):
        block = 3 + 2 * i
        struct.pack_into(">4i", out, 528 + 16 * i, frame | 1 << 16 | 1 << 24, block, block + 1, 1)
        sub = (6, 3, 5, 4, 3, 0.0, 0.0, 0.0, 1.0, 0.5 * frame, 0, 32767, 0.2, 0.2, 0.425)
        struct.pack_into(">5h5f2h3f2i", out, 512 * (block - 1), *sub, 1000 * frame, 500 * frame)
        data = voxels[i].tobytes()
        out[512 * block : 512 * block + len(data)] = data
    (folder / "pet.v").write_bytes(bytes(out))


@case("cli.dcm2niix.other-files", covers=("cli:dcm2niix",))
def _(ctx: Context) -> dict[str, Any]:
    """Philips PAR/REC and ECAT 7 files, corrected and reproduced."""
    out: dict[str, Any] = {}
    for kind, make in {"par": _par_rec, "ecat": _ecat}.items():
        folder = ctx.dir / kind
        folder.mkdir()
        make(folder)
        for mode in ("fix", REPRODUCE):
            into = ctx.dir / f"{kind}-{mode}"
            into.mkdir()
            said = cli("--n-threads", "1", "dcm2niix", "-f", "%s_%p", "-o", str(into), str(folder), upstream_defects=mode)  # fmt: skip
            out[f"{kind}-{mode}/said"] = _dicom_text(said, ctx)
            for name in files_under(str(into)).split("\n"):
                out[f"{kind}-{mode}/{name}"] = _dicom_file(into / name)
    return out
