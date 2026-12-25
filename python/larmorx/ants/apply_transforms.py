# SPDX-License-Identifier: Apache-2.0
"""``antsApplyTransforms`` and ``antsApplyTransformsToPoints``."""

from __future__ import annotations

import os
from collections.abc import Sequence
from typing import Any, Literal

import numpy as np

from larmorx import _core
from larmorx._defects import UpstreamDefectsName, check, warn
from larmorx.image import Image, as_image
from larmorx.transforms import ItkTransform
from larmorx.transforms.itk import _read_parts

__all__ = ["apply_transforms", "apply_transforms_to_points", "combine_transforms"]

PathLike = str | os.PathLike[str]
Precision = Literal["float64", "float32"]
ImageType = Literal[
    "scalar",
    "vector",
    "tensor",
    "time-series",
    "multichannel",
    "five-dimensional",
    "physical-vector",
]
TransformLike = PathLike | ItkTransform | Sequence[ItkTransform]

# ANTs' -n names (lowercased) and short aliases.
_INTERPOLATORS = {
    "linear": "linear",
    "nearestneighbor": "nearestneighbor",
    "nearest": "nearestneighbor",
    "bspline": "bspline",
    "gaussian": "gaussian",
    "multilabel": "multilabel",
    "genericlabel": "genericlabel",
    "cosinewindowedsinc": "cosinewindowedsinc",
    "cosine": "cosinewindowedsinc",
    "hammingwindowedsinc": "hammingwindowedsinc",
    "hamming": "hammingwindowedsinc",
    "lanczoswindowedsinc": "lanczoswindowedsinc",
    "lanczos": "lanczoswindowedsinc",
    "blackmanwindowedsinc": "blackmanwindowedsinc",
    "blackman": "blackmanwindowedsinc",
    "welchwindowedsinc": "welchwindowedsinc",
    "welch": "welchwindowedsinc",
}


def _interpolator(name: str) -> str:
    key = name.lower().replace("_", "").replace("-", "")
    try:
        return _INTERPOLATORS[key]
    except KeyError:
        raise ValueError(
            f"unknown interpolation {name!r}; use one of: "
            "linear, nearest, bspline, gaussian, multilabel, genericlabel, "
            "lanczos, hamming, cosine, welch, blackman (or the ANTs names)"
        ) from None


def _transform_items(
    transforms: TransformLike | Sequence[TransformLike],
    invert: Sequence[bool] | None,
    precision: Precision = "float64",
    upstream_defects: str = "fix",
) -> list[tuple[list[tuple[str, np.ndarray, np.ndarray]], bool]]:
    if isinstance(transforms, (str, os.PathLike, ItkTransform)):
        transforms = [transforms]
    items = list(transforms)
    if items and all(isinstance(t, ItkTransform) for t in items) and items[0].is_composite:
        items = [items]  # one composite given as its parts
    flags = [False] * len(items) if invert is None else [bool(f) for f in invert]
    if len(flags) != len(items):
        raise ValueError(f"{len(items)} transforms but {len(flags)} invert flags")
    out = []
    for t, flag in zip(items, flags, strict=True):
        if isinstance(t, (str, os.PathLike)):
            out.append((_read_parts(t, precision, upstream_defects), flag))
            continue
        parts = [t] if isinstance(t, ItkTransform) else list(t)
        out.append(([p._as_tuple() for p in parts], flag))
    return out


def _grid_of(image: Image) -> dict[str, Any]:
    shape = (*image.shape[:3], 1, 1)[:3]
    return _core.grid_from_ras_affine(shape, image.affine)


def _cast(values: np.ndarray, dtype: Any, upstream_defects: str) -> np.ndarray:
    """ANTs' output cast (``-u``): floats round, integers truncate toward zero; out of an
    integer type's range clamped (NaN to 0), or wrapped as ANTs on x86-64 converts them with
    ``upstream_defects="reproduce"`` (ANTS-06). The types ``-u`` writes go through the Rust
    cast (``antsApplyTransforms``' own); the others are clamped either way."""
    dtype = np.dtype(dtype)
    if dtype.name in ("int8", "uint8", "int16", "int32", "float32", "float64"):
        out, notices = _core.ants_cast_output(
            np.asarray(values, dtype=np.float64), dtype.name, upstream_defects
        )
        warn(notices, stacklevel=3)
        return out
    if dtype.kind in "iu":
        info = np.iinfo(dtype)
        values = np.nan_to_num(np.trunc(values), nan=0.0)
        return np.clip(values, info.min, info.max).astype(dtype)
    return values.astype(dtype, copy=False)


def apply_transforms(
    image: Any,
    reference: Any,
    transforms: TransformLike | Sequence[TransformLike] = (),
    *,
    invert: Sequence[bool] | None = None,
    interpolation: str = "linear",
    sigma: float | Sequence[float] | None = None,
    alpha: float | None = None,
    order: int = 3,
    time_series: bool | None = None,
    image_type: ImageType | None = None,
    dimension: Literal[2, 3, 4] = 3,
    default_value: float = 0.0,
    dtype: Any = None,
    precision: Precision = "float64",
    n_threads: int = 1,
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image:
    """Resample ``image`` onto the grid of ``reference`` through ``transforms``
    (``antsApplyTransforms``).

    Parameters
    ----------
    image, reference
        Paths to NIfTI files, :class:`~larmorx.Image` objects, nibabel images or
        ``(array, affine)`` pairs. Files are read as ITK reads them (geometry and scaling),
        which is what makes the result match ANTs bit for bit. In-memory images are placed by
        their affine.
    transforms
        Transform files (``.mat``, ``.txt``, ``.h5``, warp ``.nii.gz``; B-spline transforms included,
        as antsRegistration's ``BSpline`` stage writes them) or
        :class:`~larmorx.transforms.ItkTransform` lists, in ``-t`` order: for each point of
        the output grid the first transform is applied first, so ``[warp, affine]`` moves the
        image by the affine, then the warp, as ``-t warp -t affine`` does.
    invert
        One flag per transform (``-t [file,1]``); linear transforms only. Nothing is
        inverted by default. Unlike ANTsPy, larmorx never guesses.
    interpolation
        ``linear``, ``nearest``, ``bspline`` (``order`` 0–5), ``gaussian`` and ``multilabel``
        (``sigma`` in mm, default the input spacing; ``alpha`` in sigmas, default 1 and 4),
        ``genericlabel``, or a windowed sinc: ``lanczos``, ``hamming``, ``cosine``,
        ``welch``, ``blackman``. ANTs' names (``LanczosWindowedSinc``, ...) work too.
    time_series
        Resample each volume of a 4D image (``-e 3``). The default resamples 4D images as
        time series. ``False`` with a 4D image is an error, as with ``-e 0``.
    image_type
        What ``image`` holds (``-e``). By default a scalar image or, with a fourth axis, a time
        series. ``"vector"`` (vectors on the image's index axes) and ``"physical-vector"`` (in
        LPS millimetres) are resampled component by component, then turned by the transforms'
        rotation; ``"tensor"`` (3D diffusion tensors) as matrix logarithms, then turned so that
        their principal direction follows the transforms; ``"multichannel"`` channel by channel;
        ``"five-dimensional"`` (AFNI's statistics) sub-brick by sub-brick. An array holds the
        components along its last axis: ``(x, y, z, c)``, or ``(x, y, z, 1, c)`` as a NIfTI file
        does; a tensor's six are the lower triangle of the matrix row by row, NIfTI's order. The
        result has the file's form, and its header the NIfTI intent.
    dimension
        The dimension of the images and of the transforms (``-d``): 2, 3 or 4. With 2, a series
        has its images along the third axis; with 4, a 4D image is one image resampled in space
        and time through 4D transforms.
    default_value
        The value of output voxels outside the input (``-f``); for tensors the diffusivity of the
        background, outside the input and where a tensor is exactly 0.
    dtype
        Output type (``-u``). The default is the computation type (``precision``), as in ANTs.
        Integer types truncate toward zero and saturate outside their range (NaN becomes 0);
        ANTs on x86-64 wraps out-of-range values instead (ANTS-06), which
        ``upstream_defects="reproduce"`` gives.
    precision
        The computation type: ``"float64"`` (ANTs' default) or ``"float32"``, which computes
        in single precision exactly as ``antsApplyTransforms --float 1`` does: the image is
        read as float32, transform files are read in float (text files' numbers are rounded
        once to float), points, transforms and continuous indices are float, and the result is
        float32.
    n_threads
        Worker threads (0 = all). The result does not depend on it.
    upstream_defects
        ``"fix"`` (the default) corrects ITK's and ANTs' defects: the floor of indices just
        below an integer (ITK-01), versors that fail to load in single precision (ITK-10), the
        ``dtype`` cast (ANTS-06), the order in which a chain's rotations turn vectors and tensors
        (ANTS-187, ITK-120), a scale in the header of a vector image (ITK-121); ``"reproduce"``
        gives ANTs' result, MultiLabel's ``alpha`` ignored as ANTs ignores it (ANTS-33). An :class:`~larmorx.UpstreamDefectWarning`
        names each defect that changed the result (``docs/api/upstream-defects.md``).
    """
    check(upstream_defects)
    if precision not in ("float64", "float32"):
        raise ValueError(f"precision must be 'float64' or 'float32', not {precision!r}")
    if image_type is not None and image_type not in _IMAGE_TYPES:
        raise ValueError(f"image_type must be one of {', '.join(_IMAGE_TYPES)}, not {image_type!r}")
    if dimension not in (2, 3, 4):
        raise ValueError(f"dimension must be 2, 3 or 4, not {dimension!r}")
    if image_type in ("scalar", "time-series"):
        if time_series is not None and time_series != (image_type == "time-series"):
            raise ValueError(f"time_series={time_series} contradicts image_type={image_type!r}")
        time_series = image_type == "time-series"
    elif image_type is not None and time_series:
        raise ValueError(f"time_series=True contradicts image_type={image_type!r}")
    if dimension != 3 or image_type not in (None, "scalar", "time-series"):
        if image_type is None:
            image_type = "time-series" if time_series else "scalar"
        return _apply_program(
            image,
            reference,
            transforms,
            invert,
            _option(interpolation, sigma, alpha, order, dimension),
            image_type,
            dimension,
            default_value,
            dtype,
            precision,
            n_threads,
            upstream_defects,
        )
    # The input image.
    if isinstance(image, (str, os.PathLike)):
        data, info = _core.itk_read_image(os.fspath(image), n_threads)
        grid = info["grid"]
        if info["ndim"] < 3:
            data = data.reshape(tuple(grid["size"]), order="F")
        template = None
        if data.ndim == 4:
            from larmorx.ants._filters import itk_header

            template = itk_header(image, data, info)
    else:
        img = as_image(image)
        data, grid, template = img.data, _grid_of(img), img.header
        if data.dtype not in (np.float32, np.float64):
            data = data.astype(np.float64)
        if data.ndim < 3:
            data = data.reshape(tuple(grid["size"]), order="F")
    if data.ndim > 4:
        raise ValueError(f"{data.ndim}D images are not supported (scalar and time series are)")
    if data.ndim == 4 and time_series is False:
        raise ValueError("a 4D image needs time_series=True (antsApplyTransforms -e 3)")
    if data.ndim == 3 and time_series:
        data = data[..., np.newaxis]
    if precision == "float32" and data.dtype != np.float32:
        # ImageFileReader<Image<float>>: the voxels cast to float.
        data = data.astype(np.float32)

    # The reference grid.
    if isinstance(reference, (str, os.PathLike)):
        ref_grid = _core.itk_grid(os.fspath(reference))
    else:
        ref_grid = _grid_of(as_image(reference))

    if sigma is not None:
        s = np.broadcast_to(np.asarray(sigma, dtype=np.float64), (3,))
        sigma = tuple(float(v) for v in s)
    values, notices = _core.ants_apply_transforms(
        data,
        grid,
        ref_grid,
        _transform_items(transforms, invert, precision, upstream_defects),
        _interpolator(interpolation),
        sigma,
        alpha,
        order,
        float(default_value),
        n_threads,
        precision,
        upstream_defects,
    )
    warn(notices)
    out = values if dtype is None else _cast(values, dtype, upstream_defects)
    header = template if out.ndim == 4 else None
    return Image(out, _core.grid_ras_affine(ref_grid), header)


_IMAGE_TYPES = {
    "scalar": 0,
    "vector": 1007,
    "tensor": 1005,
    "time-series": 0,
    "multichannel": 1007,
    "five-dimensional": 0,
    "physical-vector": 1007,
}
# The types -u writes.
_OUTPUT_TYPES = {
    "int8": "char",
    "uint8": "uchar",
    "int16": "short",
    "int32": "int",
    "float32": "float",
    "float64": "double",
}


def _option(
    interpolation: str,
    sigma: float | Sequence[float] | None,
    alpha: float | None,
    order: int,
    dimension: int,
) -> str:
    """The ``-n`` option's value."""
    name = _interpolator(interpolation)
    if name == "bspline":
        return f"BSpline[{int(order)}]"
    if name not in ("gaussian", "multilabel") or (sigma is None and alpha is None):
        return name
    if sigma is None:
        raise ValueError(f"{interpolation}: give sigma with alpha")
    s = np.broadcast_to(np.asarray(sigma, dtype=np.float64), (dimension,))
    values = ["x".join(repr(float(v)) for v in s)]
    if alpha is not None:
        values.append(repr(float(alpha)))
    return f"{name}[{','.join(values)}]"


def _apply_program(
    image: Any,
    reference: Any,
    transforms: Any,
    invert: Sequence[bool] | None,
    interpolation: str,
    image_type: str,
    dimension: int,
    default_value: float,
    dtype: Any,
    precision: str,
    n_threads: int,
    upstream_defects: UpstreamDefectsName,
) -> Image:
    """:func:`apply_transforms` through the command line's code on in-memory images: the kinds of
    image and the dimensions its 3D path does not take."""
    import tempfile
    import warnings
    from pathlib import Path

    from larmorx._defects import parse_line
    from larmorx.ants._filters import memory_image
    from larmorx.io.nifti import NiftiHeader
    from larmorx.transforms import write

    if isinstance(transforms, (str, os.PathLike, ItkTransform)):
        transforms = [transforms]
    chain = list(transforms)
    if chain and all(isinstance(t, ItkTransform) for t in chain) and chain[0].is_composite:
        chain = [chain]
    flags = [False] * len(chain) if invert is None else [bool(f) for f in invert]
    if len(flags) != len(chain):
        raise ValueError(f"{len(chain)} transforms but {len(flags)} invert flags")
    inputs: dict[str, Any] = {}

    def placed(value: Any, name: str, intent: int) -> str:
        if isinstance(value, (str, os.PathLike)):
            return os.fspath(value)
        data, affine, descrip, spacing = memory_image(value)
        inputs[name] = (data, affine, descrip, spacing, intent)
        return name

    output = "lx-output.nii.gz"
    args = ["-d", str(dimension), "-e", image_type, "-n", interpolation]
    args += ["-i", placed(image, "lx-input.nii.gz", _IMAGE_TYPES[image_type])]
    args += ["-r", placed(reference, "lx-reference.nii.gz", 0)]
    args += ["-f", repr(float(default_value)), "-o", output]
    if precision == "float32":
        args += ["--float", "1"]
    cast = None
    if dtype is not None:
        cast = np.dtype(dtype)
        if cast.name in _OUTPUT_TYPES:
            args += ["-u", _OUTPUT_TYPES[cast.name]]
            cast = None
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        for i, (t, flag) in enumerate(zip(chain, flags, strict=True)):
            if isinstance(t, (str, os.PathLike)):
                path = os.fspath(t)
            else:
                path = os.fspath(Path(folder) / f"transform-{i}.h5")
                write(path, [t] if isinstance(t, ItkTransform) else list(t))
            args += ["-t", f"[{path},1]" if flag else path]
        code, _out, err, produced = _core.ants_program(
            "antsApplyTransforms", args, inputs, [output], n_threads, upstream_defects
        )
    messages = []
    for line in err.splitlines():
        warning = parse_line(line)
        if warning is None:
            messages.append(line)
        else:
            warnings.warn(warning, stacklevel=3)
    if code != 0 or output not in produced:
        text = "\n".join(m for m in messages if m.strip())
        raise ValueError(text or "antsApplyTransforms failed")
    data, affine, _descrip, intent, spacing, origin = produced[output]
    if cast is not None:
        data = _cast(data, cast, upstream_defects)
    header = None
    if intent or data.ndim > 3:
        fields = _core.nifti_header_for_image(list(data.shape), data.dtype.name, affine)
        pixdim = list(fields["pixdim"])
        for axis, value in enumerate(spacing[3:], 4):
            pixdim[axis] = float(value)
        fields["pixdim"] = pixdim
        fields["toffset"] = float(origin[3]) if len(origin) > 3 else 0.0
        fields["intent_code"] = int(intent)
        header = NiftiHeader.from_dict(fields)
    return Image(data, affine, header)


def apply_transforms_to_points(
    points: Any,
    transforms: TransformLike | Sequence[TransformLike] = (),
    *,
    invert: Sequence[bool] | None = None,
    coordinates: Literal["lps", "ras"] = "lps",
    n_threads: int = 1,
) -> np.ndarray:
    """Map points through ``transforms`` (``antsApplyTransformsToPoints``).

    ``points`` is an ``(n, 3)`` array (extra columns, such as ANTs' ``t``, are kept
    unchanged). ANTs works in LPS millimetres; with ``coordinates="ras"`` the points are
    given and returned in RAS+. Transforms map points the way ``apply_transforms`` maps output
    voxels to input positions, so to move points from the moving image to the fixed image, give
    the inverse transforms, as with ANTs. The points are mapped on one thread: ``n_threads``
    (0 = all) is accepted as by every program's call, and the result does not depend on it.
    """
    if int(n_threads) < 0:
        raise ValueError(f"n_threads must be 0 (all) or positive, not {n_threads}")
    pts = np.array(points, dtype=np.float64, ndmin=2)
    if pts.ndim != 2 or pts.shape[1] < 3:
        raise ValueError(f"points must have shape (n, 3) or more columns, not {pts.shape}")
    xyz = pts[:, :3].copy()
    flip = np.array([-1.0, -1.0, 1.0])
    if coordinates == "ras":
        xyz *= flip
    elif coordinates != "lps":
        raise ValueError(f"coordinates must be 'lps' or 'ras', not {coordinates!r}")
    mapped = _core.ants_transform_points(
        np.ascontiguousarray(xyz), _transform_items(transforms, invert)
    )
    if coordinates == "ras":
        mapped *= flip
    pts[:, :3] = mapped
    return pts


def combine_transforms(
    transforms: TransformLike | Sequence[TransformLike] = (),
    *,
    invert: Sequence[bool] | None = None,
    output: Literal["composite", "linear", "displacement_field"] = "composite",
    invert_linear: bool = False,
    reference: Any = None,
    precision: Precision = "float64",
    n_threads: int = 1,
    upstream_defects: UpstreamDefectsName = "fix",
) -> list[ItkTransform]:
    """``antsApplyTransforms``' transform outputs: the chain of ``transforms`` (``-t``, with
    ``invert`` as for :func:`apply_transforms`) as ANTs holds it, collapsed or sampled.

    - ``output="composite"`` (``-o CompositeTransform[file]``): a ``CompositeTransform``
      followed by every transform of the chain, each with the class ITK reads it as; an
      inverted one has the class ITK's inverse makes (a ``MatrixOffsetTransformBase`` for an
      inverted Euler, versor or similarity transform). An empty chain is an identity
      ``MatrixOffsetTransformBase``.
    - ``output="linear"`` (``-o Linear[file,invert]``): the linear chain collapsed to one
      ``AffineTransform`` (ANTs's ``CollapseLinearTransforms``), inverted with
      ``invert_linear``. A chain with a displacement field is refused, as by ANTs.
    - ``output="displacement_field"`` (``-o DisplacementField[file]``): the chain as a
      ``DisplacementFieldTransform`` on the grid of ``reference`` (an image or a path).

    ``precision="float32"`` computes as ``--float 1`` does (``_float_3_3`` classes). Write the
    result with :func:`larmorx.transforms.write` (the ITK formats; ``larmorx ants
    antsApplyTransforms -o DisplacementField[field.nii.gz]`` writes a field as a NIfTI image).
    """
    check(upstream_defects)
    if output not in ("composite", "linear", "displacement_field"):
        raise ValueError(
            f"output must be 'composite', 'linear' or 'displacement_field', not {output!r}"
        )
    grid = None
    if output == "displacement_field":
        if reference is None:
            raise ValueError("a displacement field needs a reference image")
        grid = _grid_of(as_image(reference))
    parts, notices = _core.ants_transform_output(
        _transform_items(transforms, invert, precision, upstream_defects),
        output,
        invert_linear,
        grid,
        precision,
        upstream_defects,
        n_threads,
    )
    warn(notices)
    return [ItkTransform(name, params, fixed) for name, params, fixed in parts]
