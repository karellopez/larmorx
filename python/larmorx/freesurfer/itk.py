# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's two programs around ITK's filters: ``AntsN4BiasFieldCorrectionFs`` and
``AntsDenoiseImageFs`` (FreeSurfer 8.2.0).

Clean rooms (``crates/larmorx-fs-volumes``, Apache-2.0, written from
``specs/AntsN4BiasFieldCorrectionFs.md`` and ``specs/AntsDenoiseImageFs.md``) around larmorx's own
filters, those of ``lx.ants``; ``implementation="replica"`` runs FreeSurfer's exact replicas, the
program ``larmorx-freesurfer``.
"""

from __future__ import annotations

import os
import tempfile
from collections.abc import Sequence
from typing import Any

from larmorx import _defects
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run
from larmorx.image import Image

__all__ = ["ants_denoise_image_fs", "ants_n4_bias_field_correction_fs"]


def _threads(n_threads: int) -> int:
    n = int(n_threads)
    if n < 0:
        raise ValueError(f"n_threads must be 0 (all) or positive, not {n_threads}")
    return n or os.cpu_count() or 1


def _result(output: str | os.PathLike[str] | None, folder: str) -> str:
    if output is None:
        return os.path.join(folder, "output.mgh")
    return os.path.abspath(os.fspath(output))


def ants_n4_bias_field_correction_fs(
    image: Any,
    output: str | os.PathLike[str] | None = None,
    *,
    mask: Any = None,
    shrink: int = 4,
    iterations: Sequence[int] = (50, 50, 50, 50),
    dtype: str = "float",
    replace_zeros: tuple[float, float, bool] | None = None,
    rescale: tuple[float, Any, Sequence[int]] | None = None,
    rescale_only: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """FreeSurfer's ``AntsN4BiasFieldCorrectionFs``: ``image`` without its slow variation of
    intensity, by N4 (Tustison et al. 2010). recon-all runs it first of all on ``orig.mgz``.

    Parameters
    ----------
    image
        A volume: a file (``.mgz``, ``.mgh`` and NIfTI are read as they are) or an image in memory.
    output
        The file to write; the format its name gives.
    mask
        A volume on the same grid: only its voxels above 0 are used to find the variation, which is
        taken out everywhere (``-m``).
    shrink
        N4 works on every ``shrink``-th voxel of each axis (``-s``).
    iterations
        How many of each fitting level (``-t``); as many levels as numbers.
    dtype
        The output's type, ``"float"``, ``"uchar"`` or ``"int"`` (``-d``).
    replace_zeros
        ``(offset, scale, remask)``: first give the voxels of 0 or less the value ``offset`` plus a
        random part of ``scale``; ``remask`` puts the 0 back afterwards (``-r``).
    rescale
        ``(target, segmentation, labels)``: last, scale the volume so that the voxels of those labels
        have the mean ``target`` (``-c``); ``rescale_only``: do only that.
    n_threads
        0: every logical CPU. The result does not depend on it (FreeSurfer's does, FS-1332).

    Returns
    -------
    Image
        The corrected volume. Failures raise :class:`RuntimeError` with FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("AntsN4BiasFieldCorrectionFs", implementation)
    n = _threads(n_threads)
    if rescale_only and rescale is None:
        raise ValueError("rescale_only needs rescale")
    options = ["-s", str(int(shrink)), "-t", *(str(int(i)) for i in iterations), "-d", dtype]
    if replace_zeros is not None:
        offset, scale, remask = replace_zeros
        options += ["-r", repr(float(offset)), repr(float(scale)), str(int(remask))]
    if rescale_only:
        options.append("--rescale-only")
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        source = _run.volume(image, folder, nifti=True, name="image.mgh", frames=True)
        if mask is not None:
            options += ["-m", _run.volume(mask, folder, nifti=True, name="mask.mgh")]
        if rescale is not None:
            target, segmentation, labels = rescale
            seg = _run.volume(segmentation, folder, nifti=True, name="seg.mgh")
            options += ["-c", repr(float(target)), seg, *(str(int(i)) for i in labels)]
        out = _result(output, folder)
        words = ["-i", source, "-o", out, *options]
        _run.run("AntsN4BiasFieldCorrectionFs", words, upstream_defects=upstream_defects, implementation=implementation, rounding=rounding, n_threads=n)  # fmt: skip
        return _run.read_volume(out)


def ants_denoise_image_fs(
    image: Any,
    output: str | os.PathLike[str] | None = None,
    *,
    rician: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """FreeSurfer's ``AntsDenoiseImageFs``: every volume of ``image`` denoised by an adaptive non-local
    means filter (Manjón et al. 2010). recon-all runs it on ``brain.mgz``.

    Parameters
    ----------
    image
        A file (``.mgz``, ``.mgh`` and NIfTI are read as they are) or an image in memory.
    output
        The file to write; the format its name gives.
    rician
        The noise is Rician, not Gaussian (``--rician``).
    n_threads
        0: every logical CPU. The result does not depend on it.

    Returns
    -------
    Image
        The denoised volume, of the input's type. Failures raise :class:`RuntimeError` with
        FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("AntsDenoiseImageFs", implementation)
    n = _threads(n_threads)
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        source = _run.volume(image, folder, nifti=True, name="image.mgh", frames=True)
        out = _result(output, folder)
        words = ["-i", source, "-o", out, *(["--rician"] if rician else [])]
        _run.run(
            "AntsDenoiseImageFs",
            words,
            upstream_defects=upstream_defects,
            implementation=implementation,
            rounding=rounding,
            n_threads=n,
        )
        return _run.read_volume(out)
