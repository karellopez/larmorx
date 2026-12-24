# SPDX-License-Identifier: Apache-2.0
"""``lta_convert``: a linear transform from one program's file to another's (FreeSurfer 8.2.0).

A clean room (``crates/larmorx-fs-volumes``, Apache-2.0, written from ``specs/lta_convert.md``);
``implementation="replica"`` runs FreeSurfer's exact replica, the program ``larmorx-freesurfer``.
"""

from __future__ import annotations

import os
import tempfile
import warnings
from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Literal

import numpy as np

from larmorx import _defects
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run

__all__ = ["LinearTransform", "lta_convert"]

#: The kinds of transform files, with the options' endings: ``--in<...>`` and ``--out<...>``.
_FORMATS = {"lta": "lta", "fsl": "fsl", "mni": "mni", "register.dat": "reg", "niftyreg": "niftyreg", "itk": "itk", "vox": "vox"}  # fmt: skip
Format = Literal["lta", "fsl", "mni", "register.dat", "niftyreg", "itk", "vox"]
Grid = Literal["conformed", "conformed-min", "conformed-keep-directions"]
_TYPES = {"ras2ras": [], "vox2vox": ["--ltavox2vox"], "tkreg": ["--ltatkreg"]}
_GRIDS = {"conformed": "conform", "conformed-min": "conform-min", "conformed-keep-directions": "conform-dc"}  # fmt: skip


@dataclass(frozen=True, eq=False)
class LinearTransform:
    """A linear transform between two volumes.

    Attributes
    ----------
    matrix
        4 × 4, from the source's scanner coordinates (RAS+, mm) to the target's.
    outputs
        The files written, by their format.
    """

    matrix: np.ndarray
    outputs: dict[str, Path]


def _lta(matrix: np.ndarray) -> str:
    """A matrix between scanner coordinates as FreeSurfer's ``.lta``, no volume named."""
    rows = "".join(" ".join(f"{v:.17g}" for v in row) + "\n" for row in matrix)
    return f"type      = 1\nnxforms   = 1\nmean      = 0 0 0\nsigma     = 1\n1 4 4\n{rows}"


def lta_convert(
    transform: str | os.PathLike[str] | np.ndarray | Literal["identity"],
    outputs: Mapping[Format, str | os.PathLike[str]] | None = None,
    *,
    kind: Format = "lta",
    src: Any = None,
    trg: Any = None,
    invert: bool = False,
    lta_type: Literal["ras2ras", "vox2vox", "tkreg"] = "ras2ras",
    subject: str | None = None,
    src_grid: Grid | float | None = None,
    trg_grid: Grid | float | None = None,
    fsl_output_type: str = "NIFTI_GZ",
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> LinearTransform:
    """FreeSurfer's ``lta_convert``: reads a linear transform and writes it for other programs.

    Parameters
    ----------
    transform
        A file; ``"identity"``; or a 4 × 4 matrix between scanner coordinates, from the source's
        to the target's.
    outputs
        The files to write: ``{"itk": "affine.txt", "fsl": "affine.mat"}``.
    kind
        What the file is: ``"lta"`` (FreeSurfer's; also an ``.xfm``, ``.dat`` or ``.fslmat`` by its
        name), ``"fsl"``, ``"mni"``, ``"register.dat"``, ``"niftyreg"``, ``"itk"``, ``"vox"`` (a
        matrix between the source's voxels).
    src, trg
        The volumes at the two ends (files or images): their grids. Every kind but ``"lta"`` needs
        them, and so do the outputs of a transform that does not hold them.
    invert
        The transform from the target to the source.
    lta_type
        What the ``.lta`` output's matrix is between.
    subject
        The subject's name in the outputs that hold one.
    src_grid, trg_grid
        First put a volume on recon-all's grid: ``"conformed"`` (256³ voxels of 1 mm), a voxel size
        in mm, ``"conformed-min"`` (its smallest voxel size), or ``"conformed-keep-directions"``.
    fsl_output_type
        FSL's ``FSLOUTPUTTYPE``, which FreeSurfer asks for with FSL's matrices.

    Returns
    -------
    LinearTransform
        The matrix and the files written. Failures raise :class:`RuntimeError` with FreeSurfer's
        message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("lta_convert", implementation)
    outputs = dict(outputs or {})
    for name in (kind, *outputs):
        if name not in _FORMATS:
            raise ValueError(f"a transform's format is one of {', '.join(_FORMATS)}, not {name!r}")
    if lta_type not in _TYPES:
        raise ValueError(f"lta_type must be 'ras2ras', 'vox2vox' or 'tkreg', not {lta_type!r}")
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:
        if isinstance(transform, np.ndarray):
            if transform.shape != (4, 4) or kind != "lta":
                raise ValueError("a matrix is 4 × 4, between scanner coordinates (kind='lta')")
            given = os.path.join(folder, "matrix.lta")
            Path(given).write_text(_lta(transform), encoding="utf-8")
        elif transform == "identity":
            given = "identity.nofile"
        else:
            given = os.path.abspath(os.fspath(transform))
        words = [f"--in{_FORMATS[kind]}", given]
        for side, volume, grid in (("src", src, src_grid), ("trg", trg, trg_grid)):
            if volume is not None:
                words += [f"--{side}", _run.volume(volume, folder, nifti=True, name=f"{side}.mgh")]
            if isinstance(grid, str):
                if grid not in _GRIDS:
                    raise ValueError(f"{side}_grid must be a voxel size or one of {', '.join(_GRIDS)}")  # fmt: skip
                words.append(f"--{side}{_GRIDS[grid]}")
            elif grid is not None:
                words += [f"--{side}conform-size", repr(float(grid))]
        if invert:
            words.append("--invert")
        if subject is not None:
            words += ["--subject", subject]
        written = {name: Path(os.path.abspath(os.fspath(path))) for name, path in outputs.items()}
        options = [w for name, path in written.items() for w in (f"--out{_FORMATS[name]}", str(path))]  # fmt: skip
        settings = {"FSLOUTPUTTYPE": fsl_output_type}
        # the matrix from an .lta of its own, with every digit: another type would change the outputs
        whole = os.path.join(folder, "whole.lta")
        calls = [[*words, *_TYPES[lta_type], *options]] if options else []
        for k, call in enumerate([*calls, [*words, "--outlta", whole]]):
            with warnings.catch_warnings():
                if k > 0:  # (said once)
                    warnings.simplefilter("ignore", _defects.UpstreamDefectWarning)
                _run.run(
                    "lta_convert",
                    call,
                    upstream_defects=upstream_defects,
                    implementation=implementation,
                    rounding=rounding,
                    settings=settings,
                )
        lines = Path(whole).read_text(encoding="utf-8", errors="replace").splitlines()
        start = lines.index("1 4 4") + 1
        matrix = np.array([[float(v) for v in line.split()] for line in lines[start : start + 4]])
    return LinearTransform(matrix, dict(written))
