# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's ``mri_concat`` (FreeSurfer 8.2.0): the frames of several volumes in one, and what is made
of each voxel's frames.

A clean room (``crates/larmorx-fs-volumes``, Apache-2.0, written from ``specs/mri_concat.md``);
``implementation="replica"`` runs FreeSurfer's exact replica, the program ``larmorx-freesurfer``.
"""

from __future__ import annotations

import os
import tempfile
from collections.abc import Sequence
from typing import Any

import numpy as np

from larmorx import _defects
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run
from larmorx.image import Image

__all__ = ["mri_concat"]

#: What is made of the frames, by the program's option.
REDUCTIONS = {
    "mean": "--mean", "median": "--median", "sum": "--sum", "std": "--std", "var": "--var", "max": "--max", "min": "--min",
    "max-index": "--max-index", "conjunction": "--conjunct", "vote": "--vote", "vote-without-0": "--vote-ex0", "first-non-zero": "--first-non-zero",
    "mean-of-positive": "--combine", "sort": "--sort", "cumulative-sum": "--cumsum", "normalize": "--fnorm",
    "divide-by-mean": "--norm-mean", "divide-by-first": "--norm1", "rms": "--rms", "correlation": "--scm",
}  # fmt: skip
PAIRS = {
    "mean": "--paired-avg", "sum": "--paired-sum", "difference": "--paired-diff",
    "difference-over-mean": "--paired-diff-norm", "difference-over-first": "--paired-diff-norm1", "difference-over-second": "--paired-diff-norm2",
}  # fmt: skip


def mri_concat(
    images: Any,
    output: str | os.PathLike[str] | None = None,
    *,
    reduction: str | None = None,
    pairs: str | None = None,
    matrix: Any = None,
    weights: Sequence[float] | None = None,
    frame: int | None = None,
    multiply: float | None = None,
    add: float | None = None,
    repeat: int | None = None,
    mask: Any = None,
    prune: bool = False,
    keep_datatype: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """FreeSurfer's ``mri_concat``: the frames of images one after the other, and what is made of each
    voxel's frames.

    Parameters
    ----------
    images
        An image, or a list of images of one grid: files, or images in memory.
    output
        The file to write, in the format its name gives.
    reduction
        What is made of each voxel's frames: ``"mean"``, ``"median"``, ``"sum"``, ``"std"``, ``"var"``,
        ``"max"``, ``"min"``, ``"max-index"`` (the frame of the largest value, from 1),
        ``"conjunction"`` (the value nearest to 0), ``"vote"`` and ``"vote-without-0"`` (the most
        frequent value, and its share as a second frame), ``"first-non-zero"``, ``"mean-of-positive"``,
        ``"rms"``; or of every frame: ``"sort"``, ``"cumulative-sum"``, ``"normalize"`` (mean 0, length
        1), ``"divide-by-mean"``, ``"divide-by-first"``; ``"correlation"`` of every voxel with every
        other.
    pairs
        What is made of frames 1 and 2, 3 and 4, ... first: ``"mean"``, ``"sum"``, ``"difference"``,
        ``"difference-over-mean"``, ``"difference-over-first"``, ``"difference-over-second"``.
    matrix
        A matrix the frames are multiplied by first (a row for each frame that comes out).
    weights
        A number for each frame, which multiplies it.
    frame
        Only this frame of each image.
    multiply, add
        Numbers that every value is multiplied by, and added to, at the end.
    repeat
        The frames so many times one after the other.
    mask
        A volume: ``"sort"``, ``"vote"``, ``"first-non-zero"`` and ``"cumulative-sum"`` leave out the
        voxels where it is below 0.5.
    prune
        0 where a frame is 0.
    keep_datatype
        The values as the last image's type holds them; ``float32`` otherwise.
    n_threads
        The threads (the same values for any count).

    Returns
    -------
    Image
        Failures raise :class:`RuntimeError` with FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mri_concat", implementation)
    for name, value, known in (("reduction", reduction, REDUCTIONS), ("pairs", pairs, PAIRS)):
        if value is not None and value not in known:
            raise ValueError(f"{name} must be one of {', '.join(known)}, not {value!r}")
    # (a pair of an array and its affine is one image)
    one = isinstance(images, (str, os.PathLike)) or not isinstance(images, (list, tuple))
    if isinstance(images, tuple) and len(images) == 2 and isinstance(images[0], np.ndarray):
        one = True
    images = [images] if one else list(images)
    if not images:
        raise ValueError("mri_concat needs an image")
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:

        def volume(v: Any, name: str) -> str:
            return _run.volume(v, folder, nifti=True, name=name, frames=True)

        def text(rows: Any, name: str) -> str:
            path = os.path.join(folder, name)
            with open(path, "w", encoding="utf-8") as f:
                for row in np.atleast_2d(np.asarray(rows, float)):
                    f.write(" ".join(repr(float(v)) for v in row) + "\n")
            return path

        words = [w for k, v in enumerate(images) for w in ("--i", volume(v, f"{k}.mgh"))]
        words += [REDUCTIONS[reduction]] if reduction else []
        words += [PAIRS[pairs]] if pairs else []
        if matrix is not None:
            words += ["--mtx", text(matrix, "matrix.txt")]
        if weights is not None:
            words += ["--w", text(np.reshape(weights, (-1, 1)), "weights.txt")]
        for option, value in (("--in-frame", frame), ("--rep", repeat)):
            words += [option, str(int(value))] if value is not None else []
        for option, value in (("--mul", multiply), ("--add", add)):
            words += [option, repr(float(value))] if value is not None else []
        if mask is not None:
            words += ["--mask", volume(mask, "mask.mgh")]
        words += ["--prune"] if prune else []
        words += ["--keep-datatype"] if keep_datatype else []
        out = os.path.join(folder, "output.mgh")
        if output is not None:
            out = os.path.abspath(os.fspath(output))
        _run.run("mri_concat", [*words, "--o", out], n_threads=n_threads, upstream_defects=upstream_defects, implementation=implementation, rounding=rounding)  # fmt: skip
        return _run.read_volume(out)
