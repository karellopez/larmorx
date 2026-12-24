# SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
"""One grid for a participant's T1w images: what it is, and each image put on it.

Ported from niworkflows 1.15.4 (Apache-2.0, the NiPreps developers; the same in 1.15.2, fMRIPrep
25.2.6's): ``interfaces/images.py`` (``TemplateDimensions``: :func:`template_dimensions`;
``Conform``: :func:`conform`), and from nilearn 0.14.1 and 0.11.1 (BSD-3-Clause, the Nilearn
developers) the part of ``image.resample_img(img, affine, shape)`` that ``Conform`` calls
(cubic spline, no non-finite voxels, clipped to the image's range).

Corrected by default (``upstream_defects="reproduce"`` gives niworkflows' result):

- PIPE-92: when the matrix grows, ``Conform`` moves the image's origin by a whole number of
  **millimetres** of scanner space ("integer shifts to avoid unnecessary interpolation"), in
  proportion to the origin's own coordinates. With voxels that are not 1 mm, or an oblique
  image, that is no whole number of voxels, so the image is interpolated (blurred) for nothing;
  and an image whose origin has a positive coordinate loses its first slices although the new
  matrix is larger. Here the image is centred on the new grid by whole voxels: it is copied, not
  interpolated, and nothing is cut.
"""

from __future__ import annotations

import os
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx import _defects
from larmorx.image import Image
from larmorx.io import load_nibabel, save_nibabel
from larmorx.pipelines.larmorprepx.settings import Settings

__all__ = ["Grid", "conform", "template_dimensions"]


@dataclass(frozen=True)
class Grid:
    """The grid of the T1w reference: voxel sizes and matrix (in RAS order), the images that
    share it and the ones left out because their voxels are too large."""

    zooms: tuple[float, float, float]
    shape: tuple[int, int, int]
    images: tuple[Path, ...]
    dropped: tuple[Path, ...] = ()


def _canonical(path: str | os.PathLike[str], n_threads: int = 1) -> tuple[Image, bool]:
    """The image in RAS order and whether it had to be reordered."""
    from larmorx.niworkflows.images import as_closest_canonical

    image = load_nibabel(path, n_threads=n_threads)
    canonical = as_closest_canonical(image)
    return canonical, canonical is not image


def _zooms(image: Image) -> np.ndarray:
    """``img.header.get_zooms()[:3]`` (float32, as the header holds them)."""
    assert image.header is not None
    return np.asarray(image.header.pixdim, dtype=np.float32)[1:4]


def template_dimensions(images: Sequence[str | os.PathLike[str]], max_scale: float = 3.0) -> Grid:
    """niworkflows' ``TemplateDimensions``: along each axis the smallest voxel size and the
    largest matrix of the images. An image that would have to be enlarged ``max_scale`` times or
    more along an axis is left out (the coarsest first, until the others agree)."""
    paths = [Path(p) for p in images]
    if not paths:
        raise ValueError("no images")
    reordered = [_canonical(p)[0] for p in paths]
    zooms = np.array([_zooms(i) for i in reordered])
    shapes = np.array([i.shape[:3] for i in reordered])
    valid = np.ones(len(paths), dtype=bool)
    while valid.any():
        scales = zooms[valid] / zooms[valid].min(axis=0)
        if np.all(scales < max_scale):
            break
        valid[valid] ^= np.any(scales == scales.max(), axis=1)
    if not valid.any():
        raise ValueError(f"max_scale must be above 1, not {max_scale}")
    return Grid(
        tuple(zooms[valid].min(axis=0).tolist()),
        tuple(shapes[valid].max(axis=0).tolist()),
        tuple(p for p, v in zip(paths, valid, strict=True) if v),
        tuple(p for p, v in zip(paths, valid, strict=True) if not v),
    )


#: ``Conform``'s tolerances in the header's unit: a voxel size changes above ``fine``, the
#: image is resampled above ``gross``.
_TOLERANCES = {"meter": (1e-6, 5e-5), "mm": (0.001, 0.05), "micron": (1.0, 50.0)}
_UNITS = {0: "mm", 1: "meter", 2: "mm", 3: "micron"}


def conform(
    image: str | os.PathLike[str],
    grid: Grid,
    out_file: str | os.PathLike[str],
    settings: Settings,
) -> Path:
    """niworkflows' ``Conform``: ``image`` in RAS order on ``grid``, written to ``out_file``.
    Voxel sizes that differ by less than 0.05 mm are only renamed; otherwise, or when the matrix
    differs, the image is resampled (cubic spline). An image that needs nothing is not written:
    its own path is returned."""
    from larmorx.transforms._linalg import matmul

    reordered, changed = _canonical(image, settings.n_threads)
    assert reordered.header is not None
    zooms = _zooms(reordered).astype(np.float64)
    shape = np.array(reordered.shape[:3])
    target_zooms, target_shape = np.array(grid.zooms), np.array(grid.shape)
    fine, gross = _TOLERANCES[_UNITS[int(reordered.header.to_dict()["xyzt_units"]) % 8]]
    # niworkflows compares float32 zooms with the float64 target
    update = not np.allclose(_zooms(reordered), target_zooms, atol=fine, rtol=0)
    rescale = not np.allclose(_zooms(reordered), target_zooms, atol=gross, rtol=0)
    resize = not np.all(shape == target_shape)
    if not (update or resize):
        if not changed:
            return Path(image)
        save_nibabel(reordered, out_file, n_threads=settings.n_threads)
        return Path(out_file)

    affine = np.array(reordered.affine, dtype=np.float64)
    if update:
        affine[:3, :3] = matmul(affine[:3, :3], np.diag(target_zooms / _zooms(reordered)))
    if resize:
        origin = reordered.affine[:3, 3]
        factor = target_shape * target_zooms / (_zooms(reordered) * shape)
        shift = (origin * factor - origin).astype(int)
        if settings.reproduce:
            affine[:3, 3] = origin + shift
        else:
            # PIPE-92: centred by whole voxels of the new grid
            own = np.rint(shape * zooms / target_zooms).astype(int)
            before = (target_shape - own) // 2
            affine[:3, 3] = origin - affine[:3, :3] @ before
            _defects.warn(
                [
                    (
                        "PIPE-92",
                        "niworkflows Conform",
                        "fix",
                        f"{Path(image).name}: centred on the {'x'.join(map(str, grid.shape))} grid "
                        f"by whole voxels (niworkflows moves its origin by {shift.tolist()} mm, "
                        "in proportion to the origin's coordinates)",
                    )
                ]
            )
    if rescale or resize:
        out = _resample(reordered, affine, grid.shape, settings)
    else:
        out = Image(reordered.data, affine, reordered.header)
    save_nibabel(out, out_file, n_threads=settings.n_threads)
    return Path(out_file)


def _resample(
    image: Image, affine: np.ndarray, shape: tuple[int, int, int], settings: Settings
) -> Image:
    """nilearn's ``resample_img(image, affine, shape)`` (``interpolation="continuous"``), its
    data under ``image``'s header (``Conform`` keeps only ``resample_img``'s ``dataobj``)."""
    from larmorx.ndimage import affine_transform
    from larmorx.niworkflows.sampling import _crop_offsets, _minor
    from larmorx.transforms._linalg import matmul, scipy_inv

    data = np.asanyarray(image.data)
    own = np.asarray(image.affine, dtype=np.float64)
    if np.all(np.array(shape) == data.shape[:3]) and np.allclose(affine, own):
        return Image(data, affine, image.header)
    if np.all(affine == own):
        to_own = np.eye(4)
    else:
        inverse = scipy_inv(
            own, scipy_version=settings.versions.scipy, upstream_defects=settings.upstream_defects
        )
        to_own = matmul(inverse, affine)
    matrix, offset = to_own[:3, :3], to_own[:3, 3]
    kind = data.dtype.newbyteorder("=")
    if kind.kind == "i":
        kind = np.dtype({1: "float32", 2: "float32", 4: "float32", 8: "float64"}[kind.itemsize])
    out = np.zeros(shape, order="F", dtype=kind)
    # Same voxels, moved by a whole number of them: copied. nilearn 0.11 does so when the numbers
    # say it exactly; the corrected conform always moves by whole voxels, so rounding is meant.
    whole = np.rint(offset)
    if settings.reproduce:
        copy = _minor(settings.versions.nilearn) < (0, 13)
        copy = copy and bool(np.all(matrix == np.eye(3)) and np.all(offset == whole))
    else:
        copy = np.allclose(matrix, np.eye(3), atol=1e-6) and np.allclose(offset, whole, atol=1e-3)
    if copy:
        box = _crop_offsets(data) if settings.reproduce else tuple(slice(0, n) for n in data.shape)
        put, take = [], []
        for part, w, n in zip(box, whole.astype(int), shape, strict=True):
            start, stop = max(0, part.start - w), min(n, part.stop - w)
            put.append(slice(start, stop))
            first = part.start if settings.reproduce else start + w
            take.append(slice(first, first + stop - start))
        out[tuple(put)] = data[tuple(take)]
    else:
        if np.all(np.diag(np.diag(matrix)) == matrix):
            matrix = np.diag(matrix)
        out[...] = affine_transform(
            data,
            matrix,
            offset=offset,
            output_shape=shape,
            output=out.dtype,
            order=3,
            scipy_version=settings.versions.scipy,
            n_threads=settings.n_threads,
            upstream_defects=settings.upstream_defects,
        )
    np.clip(out, min(np.nanmin(data), 0), max(np.nanmax(data), 0), out=out)
    return Image(out, affine, image.header)
