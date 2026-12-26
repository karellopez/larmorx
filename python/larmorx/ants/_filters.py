# SPDX-License-Identifier: Apache-2.0
"""Helpers shared by the wrappers of ANTs' image programs (ImageMath, ThresholdImage, ...).

ANTs programs read their images as ``float`` (``itk::Image<float, D>``), and masks often as
``int``. The wrappers do the same: a path is read as ITK 5.4.5 reads it (geometry and
scaling, as for :func:`larmorx.ants.apply_transforms`), and every input is converted the way
a C++ ``static_cast`` converts it. Results keep the input's affine and header.

Spatial filters also need ITK's **spacing** of every axis: for a path, the spacing ITK reads
(the time spacing of a 4D image in seconds); for an in-memory image, the lengths of the
affine's columns, and the header's repetition time for a fourth axis (1 without a header),
as :func:`larmorx.ants.image_math` places in-memory images.

**Adding a wrapper for a new filter group:** write ``python/larmorx/ants/<group>.py`` with
one function per filter that calls :func:`float_input` (and :func:`mask_input`), the
group's ``_core.ants_*`` binding, and :func:`result`; export it from
``larmorx/ants/__init__.py``; add the binding's stub to ``larmorx/_core.pyi``.
"""

from __future__ import annotations

import os
from dataclasses import dataclass
from typing import Any

import numpy as np

from larmorx import _core
from larmorx.image import Image, as_image

__all__ = [
    "VOXEL_INTENTS",
    "FloatInput",
    "described_image",
    "extra_spacing",
    "float_input",
    "mask_input",
    "memory_image",
    "result",
    "voxel_intent",
]

#: Seconds per NIfTI time unit, as ITK's reader scales a fourth axis.
_TIME_SCALE = {"msec": 1e-3, "usec": 1e-6}


@dataclass(frozen=True)
class FloatInput:
    """An input image as ANTs holds it: float32 voxels, the RAS+ affine, the NIfTI header, and
    ITK's spacing of every axis (mm; seconds for a fourth axis)."""

    data: np.ndarray
    affine: np.ndarray
    header: Any = None
    spacing: tuple[float, ...] = ()


def extra_spacing(header: Any, ndim: int) -> list[float] | None:
    """The spacing ITK reads for the axes after the third (``pixdim[4:]``, the time step in
    seconds), from a NIfTI header; ``None`` without a header or a fourth axis."""
    if header is None or ndim < 4:
        return None
    scale = _TIME_SCALE.get(getattr(header, "time_unit", "sec"), 1.0)
    out = [float(header.pixdim[4]) * scale]
    out += [float(header.pixdim[i]) for i in range(5, min(ndim, 7) + 1)]
    return [v if np.isfinite(v) and v > 0 else 1.0 for v in out]


def _memory_spacing(affine: np.ndarray, header: Any, ndim: int) -> tuple[float, ...]:
    rzs = np.asarray(affine, dtype=np.float64)[:3, :3]
    spatial = [float(v) for v in np.sqrt(np.sum(rzs * rzs, axis=0))]
    extra = extra_spacing(header, ndim) or []
    extra += [1.0] * (ndim - 3 - len(extra))
    return tuple((spatial + extra)[:ndim])


def _is_nifti(path: str | os.PathLike[str]) -> bool:
    name = os.fspath(path).lower()
    return name.endswith((".nii", ".nii.gz", ".hdr", ".img", ".hdr.gz", ".img.gz"))


def file_header(path: str | os.PathLike[str]) -> tuple[Any, tuple[int, ...], tuple[float, ...]]:
    """The NIfTI header of an image file (:func:`itk_header`) with the size and spacing ITK reads."""
    if _is_nifti(path):
        from larmorx.io import read_header

        header = read_header(path)
        geometry = header.itk_geometry
        return header, tuple(geometry.size), tuple(geometry.spacing)
    data, info = _core.itk_read_image(os.fspath(path), 1)
    size, spacing = info["size"], info["spacing"]
    return itk_header(path, data, info), tuple(size), tuple(float(v) for v in spacing)


def itk_header(path: str | os.PathLike[str], data: np.ndarray, info: dict[str, Any]) -> Any:
    """The NIfTI header of the file ``path``, read as ITK reads it into ``data`` and ``info``: the
    file's own, or for one of ITK's other formats a new one with its grid and time step."""
    from larmorx.io import NiftiHeader, read_header

    if _is_nifti(path):
        return read_header(path)
    affine = np.asarray(info["ras_affine"])
    fields = _core.nifti_header_for_image(list(data.shape), data.dtype.name, affine)
    header = NiftiHeader.from_dict(fields)
    pixdim = list(header.pixdim)
    for k, step in enumerate(info["spacing"][3:], 4):
        pixdim[k] = float(step)
    return header.replace(pixdim=tuple(pixdim), xyzt_units=10)


def _raw(image: Any, n_threads: int) -> tuple[np.ndarray, np.ndarray, Any, tuple[float, ...]]:
    """The voxels as ITK's reader produces them (for a path) or as given, with the affine,
    header and ITK spacing."""
    if isinstance(image, (str, os.PathLike)):
        data, info = _core.itk_read_image(os.fspath(image), n_threads)
        spacing = tuple(float(s) for s in info["spacing"])
        return data, np.asarray(info["ras_affine"]), itk_header(image, data, info), spacing
    img = as_image(image)
    data = np.asarray(img.data)
    if data.dtype.kind == "c":
        raise ValueError("complex images are not supported")
    return data, img.affine, img.header, _memory_spacing(img.affine, img.header, data.ndim)


def float_input(image: Any, n_threads: int = 1) -> FloatInput:
    """``image`` (a path, :class:`~larmorx.Image`, nibabel image or ``(array, affine)``) as a
    float32 image. A path is read as ITK reads it."""
    data, affine, header, spacing = _raw(image, n_threads)
    if data.dtype != np.float32:
        data = data.astype(np.float32)
    return FloatInput(data, affine, header, spacing)


def mask_input(mask: Any, shape: tuple[int, ...], n_threads: int = 1) -> np.ndarray:
    """A mask's voxels as float64 (the bindings convert them to the pixel type ANTs reads the
    mask as); its shape must match the image's. An array is taken as is."""
    data = mask if isinstance(mask, np.ndarray) else _raw(mask, n_threads)[0]
    data = np.asarray(data, dtype=np.float64)
    if data.shape != tuple(shape):
        raise ValueError(f"the mask shape {data.shape} differs from the image shape {tuple(shape)}")
    return data


def memory_image(image: Any) -> tuple[np.ndarray, np.ndarray, bytes | None, list[float] | None]:
    """An in-memory image as the bindings place it (``(data, affine, descrip, extra
    spacing)``): float32 or float64 voxels, the RAS+ affine, the header's ``descrip``, and the
    header's time step for a fourth axis."""
    img = as_image(image)
    data = np.asarray(img.data)
    if data.dtype not in (np.float32, np.float64):
        data = data.astype(np.float64)
    descrip = None if img.header is None else img.header.descrip.split(b"\x00", 1)[0][:79]
    return (
        data,
        np.asarray(img.affine, dtype=np.float64),
        descrip,
        extra_spacing(img.header, data.ndim),
    )


#: The NIfTI intents of images of several values per voxel: symmetric matrices, displacement
#: vectors, vectors, colours.
VOXEL_INTENTS = (1005, 1006, 1007, 2003)


def voxel_intent(image: Any) -> int:
    """The intent of an in-memory image whose header says that its fifth axis holds the values of a
    voxel, else 0."""
    img = as_image(image)
    intent = 0 if img.header is None else int(img.header.intent_code)
    return intent if intent in VOXEL_INTENTS and np.ndim(img.data) == 5 else 0


def described_image(
    data: np.ndarray,
    affine: np.ndarray,
    intent: int,
    spacing: Any,
    origin: Any,
) -> Image:
    """An output whose header says what its array does not: the axes after the third and the
    intent."""
    from larmorx.io.nifti import NiftiHeader

    if not intent and data.ndim <= 3:
        return Image(data, affine, None)
    fields = _core.nifti_header_for_image(list(data.shape), data.dtype.name, affine)
    pixdim = list(fields["pixdim"])
    for axis, value in enumerate(spacing[3:], 4):
        pixdim[axis] = float(value)
    fields["pixdim"] = pixdim
    fields["toffset"] = float(origin[3]) if len(origin) > 3 else 0.0
    fields["intent_code"] = int(intent)
    return Image(data, affine, NiftiHeader.from_dict(fields))


def result(data: np.ndarray, like: FloatInput) -> Image:
    """An output with the input's affine and header."""
    return Image(np.asfortranarray(data), like.affine, like.header)
