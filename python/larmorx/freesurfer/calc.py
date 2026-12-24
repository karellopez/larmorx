# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's ``mris_calc`` (FreeSurfer 8.2.0): arithmetic on the values of volumes and curvature files.

A clean room (``crates/larmorx-fs-volumes``, Apache-2.0, written from ``specs/mris_calc.md``);
``implementation="replica"`` runs FreeSurfer's exact replica, the program ``larmorx-freesurfer``.
"""

from __future__ import annotations

import os
import re
import struct
import tempfile
from dataclasses import dataclass
from numbers import Real
from typing import Any

import numpy as np

from larmorx import _defects
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run
from larmorx.image import Image

__all__ = ["CalcStatistics", "mris_calc", "mris_calc_stats"]

#: The first bytes of a curvature file.
_CURVATURE = b"\xff\xff\xff"


@dataclass(frozen=True)
class CalcStatistics:
    """What ``mris_calc stats`` says of an image's values, with the six decimals it prints. An index
    counts the values with the slices fastest, then the rows, the columns and the frames."""

    size: int
    min: float
    min_index: int
    max: float
    max_index: int
    mean: float
    std: float
    sum: float
    negative: int
    zero: int
    positive: int
    product: float


def _input(image: Any, folder: str, name: str) -> tuple[str, bool]:
    """An input as the program reads it, and whether it is a curvature file."""
    if isinstance(image, (str, os.PathLike)):
        path = os.path.abspath(os.fspath(image))
        if os.path.isfile(path):
            with open(path, "rb") as f:
                if f.read(3) == _CURVATURE:
                    return path, True
    elif isinstance(image, np.ndarray) and image.ndim == 1:
        path = os.path.join(folder, f"{name}.crv")
        with open(path, "wb") as f:
            f.write(_CURVATURE + struct.pack(">3i", image.size, 0, 1))
            f.write(image.astype(">f4").tobytes())
        return path, True
    return _run.volume(image, folder, nifti=True, name=f"{name}.mgh", frames=True), False


def _curvature(path: str) -> np.ndarray:
    with open(path, "rb") as f:
        content = f.read()
    (count,) = struct.unpack(">i", content[3:7])
    return np.frombuffer(content, ">f4", count, 15).astype(np.float32)


def mris_calc(
    image: Any,
    action: str,
    other: Any = None,
    output: str | os.PathLike[str] | None = None,
    *,
    label: str | os.PathLike[str] | None = None,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> Image | np.ndarray:
    """FreeSurfer's ``mris_calc``: an action on every value of an image, or on every pair of values of
    two.

    Parameters
    ----------
    image
        A volume (a file, or an image in memory), a curvature file (``lh.thickness``), or the values
        of a surface's vertices as an array of one dimension.
    action
        Of two values: ``"mul"``, ``"div"``, ``"mod"``, ``"add"``, ``"pow"``, ``"sub"``, ``"sub0"``,
        ``"sratio"``, ``"pctdiff"``, ``"pctdiff0"``, ``"sqd"``, ``"atan2"``, ``"bcor"``,
        ``"mag"``, ``"eq"``, ``"lt"``, ``"lte"``, ``"gt"``, ``"gte"``, ``"masked"``, ``"and"``,
        ``"or"``, ``"andbw"``, ``"orbw"``, ``"upperlimit"``, ``"lowerlimit"``. Of one: ``"sqr"``,
        ``"sqrt"``, ``"not"``, ``"sig2p"``, ``"log10"``, ``"abs"``, ``"inv"``, ``"sign"``,
        ``"log"``, ``"norm"``.
    other
        The second image, of the same kind and size, or a number.
    output
        The file to write: a volume's in the format its name gives, a curvature file's ``.crv``.
    label
        A label's file: the action is done on its vertices alone, the others become 0.
    n_threads
        The threads for the voxels of a volume (the same values for any number).

    Returns
    -------
    Image or numpy.ndarray
        The values as ``float32``: an image like the last volume given, or one value per vertex.
        Failures raise :class:`RuntimeError` with FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mris_calc", implementation)
    if action in ("stats", "size", "min", "max", "mean", "std", "sum", "prod", "ascii"):
        raise ValueError(f"{action!r} gives no image: mris_calc_stats gives the statistics")
    if action == "set":
        raise ValueError("'set' writes the second image over the first one's file: copy it instead")
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        first, curvature = _input(image, folder, "first")
        words = [first, action]
        if isinstance(other, Real):
            words.append(repr(float(other)))
        elif other is not None:
            words.append(_input(other, folder, "second")[0])
        ending = "crv" if curvature else "mgh"
        out = os.path.join(folder, f"output.{ending}")
        if output is not None:
            out = os.path.abspath(os.fspath(output))
        options = ["-o", out, *(["-l", os.path.abspath(os.fspath(label))] if label else [])]
        _run.run(
            "mris_calc",
            [*options, *words],
            n_threads=n_threads,
            upstream_defects=upstream_defects,
            implementation=implementation,
            rounding=rounding,
        )
        return _curvature(out) if curvature else _run.read_volume(out)


def mris_calc_stats(
    image: Any,
    *,
    label: str | os.PathLike[str] | None = None,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> CalcStatistics:
    """``mris_calc <image> stats``: the size, extremes, mean, deviation, sum and product of an image's
    values, and how many are below, at and above 0; those of the vertices of ``label`` alone."""
    _defects.check(upstream_defects)
    _run.check_implementation("mris_calc", implementation)
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        words = [_input(image, folder, "first")[0], "stats"]
        if label:
            words = ["-l", os.path.abspath(os.fspath(label)), *words]
        chosen = _run.choose("mris_calc", implementation)
        _, err, _ = _run.run_chosen("mris_calc", words, chosen, upstream_defects=upstream_defects, rounding=rounding)  # fmt: skip
    said = dict(re.findall(r"^ *(\S+) +\[ (.*) \]$", err, re.MULTILINE))
    least, largest = (said[f"{k}@(index)"].split() for k in ("Min", "Max"))
    counts = (int(float(said[f"{k}Count"])) for k in ("neg", "zero", "pos"))
    return CalcStatistics(
        int(said["Size"]),
        float(least[0]),
        int(least[1].strip("()")),
        float(largest[0]),
        int(largest[1].strip("()")),
        *(float(said[k]) for k in ("Mean", "Std", "Sum")),
        *counts,
        float(said["Prod"]),
    )
