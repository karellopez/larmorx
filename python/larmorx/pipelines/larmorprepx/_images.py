# SPDX-License-Identifier: Apache-2.0
"""Small helpers the stages share: writing a result with its reference's header, and
label images as numpy arrays."""

from __future__ import annotations

import os
from pathlib import Path
from typing import Any

import numpy as np

from larmorx.image import Image
from larmorx.io import load_nibabel, save_nibabel

__all__ = ["data_path", "on_grid", "read", "write_like"]


def data_path(name: str) -> Path:
    """A file of ``larmorprepx/data``."""
    return Path(__file__).parent / "data" / name


def read(path: str | os.PathLike[str], n_threads: int = 1, dtype: Any = None) -> Image:
    """An image as nibabel reads it."""
    return load_nibabel(path, dtype=dtype, n_threads=n_threads)


def write_like(
    data: Any,
    like: Image,
    path: str | os.PathLike[str],
    *,
    dtype: Any = None,
    n_threads: int = 1,
) -> Path:
    """``data`` on ``like``'s grid with ``like``'s header, stored as ``dtype`` (the array's own
    type by default)."""
    values = np.asarray(data.data if isinstance(data, Image) else data)
    kind = values.dtype if dtype is None else np.dtype(dtype)
    save_nibabel(Image(values, like.affine, like.header), path, dtype=kind, n_threads=n_threads)
    return Path(path)


def on_grid(data: Any, like: Image) -> Image:
    """``data`` with ``like``'s affine and header, for ANTs' programs that take several images. ITK refuses
    images whose voxel sizes differ by a millionth, and an image in memory has its axes' own lengths
    (0.9999975 mm in a tilted head's file whose header says 1): ``like`` is an image one of them gave back."""
    values = data.data if isinstance(data, Image) else data
    return Image(np.asarray(values), like.affine, like.header)
