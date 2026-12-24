# SPDX-License-Identifier: Apache-2.0
"""``ImageMath``: the generic :func:`image_math` and the typed wrappers of its operations.

:func:`image_math` mirrors the command line (``larmorx ants ImageMath 3 out.nii.gz op ...``)
on in-memory images: it runs exactly the command-line code, with the same argument handling
and quirks. The typed functions (:func:`truncate_image_intensity`, :func:`image_arithmetic`,
...) call the same Rust code directly, with Python arguments.
"""

from __future__ import annotations

import os
from dataclasses import dataclass, field
from typing import Any

import numpy as np

from larmorx import _core
from larmorx._defects import UpstreamDefectsName, check, parse_line, warn
from larmorx.ants._filters import (
    described_image,
    float_input,
    mask_input,
    memory_image,
    result,
    voxel_intent,
)
from larmorx.image import Image

__all__ = [
    "ARITHMETIC",
    "ImageMathError",
    "ImageMathOutputs",
    "add_to_zero",
    "image_arithmetic",
    "image_math",
    "image_math_operations",
    "image_math_outputs",
    "negative_image",
    "normalize_image",
    "rescale_image",
    "truncate_image_intensity",
]

_STEM, _EXTENSION = "lx-output", ".nii.gz"
_OUTPUT = _STEM + _EXTENSION
#: The operations whose output is a table: their output's name ends in ``.csv``.
_TABLES = {
    "ComputeTimeSeriesLeverage",
    "DiceAndMinDistSum",
    "LabelStats",
    "ROIStatistics",
    "RandomlySampleImageSetToCSV",
    "TimeSeriesToMatrix",
}
#: The operations whose output is another kind of file, or a prefix.
_OUTPUTS = {
    "BlobDetector": _OUTPUT,
    "ConvertImageSetToEigenvectors": _STEM,
    "ConvertLandmarkFile": f"{_STEM}.txt",
    "CoordinateComponentImages": _STEM,
    "MakeAffineTransform": f"{_STEM}.mat",
    "MatchBlobs": _STEM,
    "ReflectionMatrix": f"{_STEM}.mat",
}


class ImageMathError(RuntimeError):
    """An ImageMath operation failed; the message is what the program printed."""


def image_math_operations() -> dict[str, str]:
    """The ImageMath operations larmorx implements, with their usage lines."""
    return dict(_core.ants_image_math_operations())


def _operand(value: Any, index: int, inputs: dict[str, Any]) -> str:
    if isinstance(value, bool):
        return str(int(value))
    if isinstance(value, (int, float, np.integer, np.floating)):
        return repr(float(value)) if isinstance(value, (float, np.floating)) else str(int(value))
    if isinstance(value, (str, os.PathLike)):
        return os.fspath(value)
    name = f"lx-input-{index}.nii.gz"
    intent = voxel_intent(value)
    inputs[name] = (*memory_image(value), intent) if intent else memory_image(value)
    return name


def _read(value: Any) -> Any:
    """An image in memory: a path is read (an operation that writes over it must not)."""
    if isinstance(value, (str, os.PathLike)):
        from larmorx.io import load

        return load(value)
    return value


@dataclass(frozen=True)
class ImageMathOutputs:
    """What an ImageMath operation writes and prints (:func:`image_math_outputs`)."""

    #: The images by what the operation adds to the output's name: ``""`` for the output
    #: itself, ``"0001"``, ``"0002"``, ... (``AverageLabels``), ``"0"``, ``"1"``, ...
    #: (``CoordinateComponentImages``, ``SplitAlternatingTimeSeries``), ``"_Mask"``
    #: (``MajorityVoting`` with a fraction), ``"_corrected"`` (``CompCorrAuto``), ``"face"``
    #: (``EnumerateLabelInterfaces``, which puts it before the name). An operation that takes
    #: names for further outputs gets them as ``lx-output<key>.nii.gz``.
    images: dict[str, Image] = field(default_factory=dict)
    #: The text file it writes (``ConvertImageToFile``, ``LabelStats``), else empty; the table of
    #: ``DiceAndMinDistSum``, which writes a log too; a transform as ITK's text file
    #: (``ReflectionMatrix``).
    text: str = ""
    #: What it prints (``PearsonCorrelation``, ``MinMaxMean``, ``Where``, ``total``, ...).
    printed: str = ""
    #: Every text file by what the operation adds to the output's name
    #: (``"evecs_for_label1.csv"``).
    texts: dict[str, str] = field(default_factory=dict)


def _run(
    operation: str,
    operands: tuple[Any, ...],
    output: str,
    dimension: int,
    n_threads: int,
    upstream_defects: UpstreamDefectsName,
) -> tuple[ImageMathOutputs, str]:
    """Run the operation in memory: its outputs, and what it said on standard error."""
    check(upstream_defects)
    inputs: dict[str, Any] = {}
    args = [str(int(dimension)), output, operation]
    if operation == "Check3TissueLabeling" and len(operands) == 7:
        # It reads its output and its last three operands, and writes over them.
        labels, *operands = operands  # type: ignore[assignment]
        inputs[output] = memory_image(_read(labels))
        args += [_operand(v, i, inputs) for i, v in enumerate(operands[:3])]
        for k, v in enumerate(operands[3:], 1):
            name = f"{_STEM}{k}{_EXTENSION}"
            inputs[name] = memory_image(_read(v))
            args.append(name)
    else:
        args += [_operand(v, i, inputs) for i, v in enumerate(operands)]
    code, out, err, produced = _core.ants_program(
        "ImageMath", args, inputs, [_STEM + "*", f"face{_STEM}*"], n_threads, upstream_defects
    )
    for line in err.splitlines():
        warning = parse_line(line)
        if warning is not None:
            import warnings

            warnings.warn(warning, stacklevel=3)
    if code != 0:
        message = "\n".join(s for s in (err.strip(), out.strip()) if s)
        raise ImageMathError(message or f"ImageMath {operation} failed")
    images, texts, text = {}, {}, ""
    for name, value in sorted(produced.items()):
        if isinstance(value, str):
            text = texts[name.replace(_STEM, "", 1)] = value
            continue
        data, affine, _descrip, *described = value
        key = name.replace(_STEM, "", 1).removesuffix(_EXTENSION)
        images[key] = (
            described_image(data, affine, *described) if described else Image(data, affine)
        )
    return ImageMathOutputs(images, text, out, texts), err


def image_math_outputs(
    operation: str,
    *operands: Any,
    dimension: int = 3,
    n_threads: int = 1,
    upstream_defects: UpstreamDefectsName = "fix",
) -> ImageMathOutputs:
    """:func:`image_math` for an operation that writes several images or a text file, or
    prints its result: everything it writes and prints, as :class:`ImageMathOutputs`.

    ``image_math_outputs("PearsonCorrelation", a, b).printed``,
    ``image_math_outputs("SplitAlternatingTimeSeries", asl, dimension=4).images["0"]``,
    ``image_math_outputs("LabelStats", labels, t1w).text``.

    ``Check3TissueLabeling`` writes over the images it is given on the command line; here its
    operands are the labels, the three priors and the three posteriors, and what it would write
    comes back as ``images[""]`` (the labels) and ``images["1"]`` to ``["3"]`` (the posteriors).
    """
    output = f"{_STEM}.csv" if operation in _TABLES else _OUTPUTS.get(operation, _OUTPUT)
    outputs, _ = _run(operation, operands, output, dimension, n_threads, upstream_defects)
    return outputs


def image_math(
    operation: str,
    *operands: Any,
    dimension: int = 3,
    n_threads: int = 1,
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """Run ImageMath ``operation`` on ``operands``, as
    ``ImageMath <dimension> <output> <operation> <operands...>`` does.

    Operands are images (:class:`~larmorx.Image`, nibabel images, ``(array, affine)``
    pairs), paths, numbers or strings, in the command line's order. In-memory images are
    passed without files; numbers are passed as their shortest round-trip text, so
    ``image_math("TruncateImageIntensity", img, 0.01, 0.999, 256)`` is exactly
    ``ImageMath 3 out.nii.gz TruncateImageIntensity img.nii.gz 0.01 0.999 256``.

    Returns the image the operation writes (in the type ANTs writes, usually float32), with
    the geometry ANTs gives it. Raises :class:`ImageMathError` with the program's messages
    when it fails or writes nothing. See :func:`image_math_operations` for the operations, and
    :func:`image_math_outputs` for those that write several images or text, or print.

    ANTs' defects are corrected as on the command line; ``upstream_defects="reproduce"`` gives
    ANTs' result (``LARMORX_UPSTREAM_DEFECTS=reproduce``), and an
    :class:`~larmorx.UpstreamDefectWarning` names each defect that changed the result
    (``docs/api/ants-image-math.md``).
    """
    outputs, said = _run(operation, operands, _OUTPUT, dimension, n_threads, upstream_defects)
    if "" not in outputs.images:
        why = (
            f"ImageMath {operation} wrote no image under the output's own name; "
            "lx.ants.image_math_outputs returns everything it writes and prints"
        )
        raise ImageMathError(
            "\n".join(s for s in (said.strip(), outputs.printed.strip(), why) if s)
        )
    return outputs.images[""]


# --- arithmetic --------------------------------------------------------------------------------

#: Friendly names of :func:`image_arithmetic`'s operations, with ImageMath's own names.
ARITHMETIC = {
    "multiply": "m",
    "add": "+",
    "subtract": "-",
    "divide": "/",
    "power": "^",
    "exp": "exp",
    "max": "max",
    "abs": "abs",
    "addtozero": "addtozero",
    "overadd": "overadd",
    "decision": "Decision",
    "total": "total",
    "mean": "mean",
}


def _op_name(operation: str) -> str:
    if operation in ARITHMETIC.values():
        return operation
    try:
        return ARITHMETIC[operation.lower()]
    except KeyError:
        raise ValueError(
            f"unknown operation {operation!r}; use one of {sorted(ARITHMETIC)} "
            f"or ImageMath's names {sorted(set(ARITHMETIC.values()))}"
        ) from None


def image_arithmetic(
    image: Any,
    operation: str,
    operand: Any = 1.0,
    *,
    n_threads: int = 1,
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """ImageMath's voxel-wise arithmetic (``m``, ``+``, ``-``, ``/``, ``^``, ``exp``, ``max``,
    ``abs``, ``addtozero``, ``overadd``, ``Decision``, ``total``, ``mean``), in float32 as
    ANTs computes it.

    ``operand`` is a number or an image. An image is read at ``image``'s voxel indices (its
    geometry is ignored, as in ANTs), so it may be larger. ANTs' defects are corrected:
    ``divide`` divides wherever the divisor is not 0 and gives 0 where it is (ANTS-08; ANTs
    keeps the previous voxel's value where the divisor is not positive); ``total`` and ``mean``
    fill the image with the total or the mean (ANTS-09; ANTs writes the running sum); a smaller
    second image is an error (ANTS-07; ANTs reads outside it). ``upstream_defects="reproduce"``
    gives ANTs' results. The friendly names in :data:`ARITHMETIC` work too.
    """
    check(upstream_defects)
    op = _op_name(operation)
    a = float_input(image, n_threads)
    if isinstance(operand, (int, float, np.integer, np.floating)):
        b: Any = float(operand)
    else:
        b = np.asfortranarray(float_input(operand, n_threads).data)
    data, _result, _count, notices = _core.ants_arithmetic(
        op, np.asfortranarray(a.data), b, n_threads, upstream_defects
    )
    warn(notices)
    return result(data, a)


def add_to_zero(
    image: Any,
    other: Any,
    *,
    n_threads: int = 1,
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """``ImageMath addtozero``: ``other`` added where ``image`` is zero (fMRIPrep combines
    brain-extraction masks this way)."""
    return image_arithmetic(
        image, "addtozero", other, n_threads=n_threads, upstream_defects=upstream_defects
    )


def negative_image(
    image: Any, *, n_threads: int = 1, upstream_defects: UpstreamDefectsName = "fix"
) -> Image:
    """``ImageMath Neg``: ``max - v`` over the image's range. ANTs finds the range with an
    ``else if`` that can miss the minimum (ANTS-11, ``docs/api/ants-image-math.md``); larmorx
    uses the true range unless ``upstream_defects="reproduce"``."""
    check(upstream_defects)
    a = float_input(image, n_threads)
    data, notices = _core.ants_negative_image(
        np.asfortranarray(a.data), n_threads, upstream_defects
    )
    warn(notices)
    return result(data, a)


# --- intensity ---------------------------------------------------------------------------------


def truncate_image_intensity(
    image: Any,
    lower_quantile: float = 0.025,
    upper_quantile: float | None = None,
    bins: int = 64,
    *,
    mask: Any = None,
    n_threads: int = 1,
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """``ImageMath TruncateImageIntensity``: clip the image to the quantiles of a ``bins``-bin
    histogram of its positive voxels (inside ``mask``, where its value is at least 1).

    ``upper_quantile`` defaults to ``1 - lower_quantile``. fMRIPrep uses
    ``truncate_image_intensity(t1w, 0.01, 0.999, 256)``. The histogram covers the voxels'
    true range; ANTs' can leave the brightest voxel out (ANTS-12), which
    ``upstream_defects="reproduce"`` gives.
    """
    check(upstream_defects)
    a = float_input(image, n_threads)
    m = None if mask is None else np.asfortranarray(mask_input(mask, a.data.shape, n_threads))
    data, _lower, _upper, notices = _core.ants_truncate_image_intensity(
        np.asfortranarray(a.data),
        float(lower_quantile),
        None if upper_quantile is None else float(upper_quantile),
        int(bins),
        m,
        n_threads,
        upstream_defects,
    )
    warn(notices)
    return result(data, a)


def normalize_image(
    image: Any,
    mask: Any = None,
    *,
    by_mean: bool = False,
    n_threads: int = 1,
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """``ImageMath Normalize``: to ``[0, 1]`` over the image's range; divided by the mean of
    all voxels with ``by_mean``; or divided by the mean inside ``mask`` (voxels where it is
    not zero). The range is the image's true one; ANTs starts it from 0 and 1e9 (ANTS-13),
    which ``upstream_defects="reproduce"`` gives."""
    check(upstream_defects)
    a = float_input(image, n_threads)
    if mask is not None:
        m = np.asfortranarray(mask_input(mask, a.data.shape, n_threads).astype(np.float32))
        data, notices = _core.ants_normalize_image(
            np.asfortranarray(a.data), "mask", m, n_threads, upstream_defects
        )
    else:
        mode = "mean" if by_mean else "range"
        data, notices = _core.ants_normalize_image(
            np.asfortranarray(a.data), mode, None, n_threads, upstream_defects
        )
    warn(notices)
    return result(data, a)


def rescale_image(image: Any, minimum: float, maximum: float, *, n_threads: int = 1) -> Image:
    """``ImageMath RescaleImage``: map the image's range linearly onto ``[minimum, maximum]``
    (ITK's ``RescaleIntensityImageFilter``)."""
    a = float_input(image, n_threads)
    data = _core.ants_rescale_image(
        np.asfortranarray(a.data), float(minimum), float(maximum), n_threads
    )
    return result(data, a)
