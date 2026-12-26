# SPDX-License-Identifier: Apache-2.0
"""Several images of one head registered and averaged: FreeSurfer's ``mri_robust_template``, as
sMRIPrep calls it (niworkflows' ``StructuralReference``)."""

from __future__ import annotations

import os
from collections.abc import Sequence
from pathlib import Path

import numpy as np

from larmorx.image import Image
from larmorx.pipelines.larmorprepx._images import read
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.tools import Tool, port

__all__ = ["average_in_place", "read_lta", "robust_template", "write_lta"]


def read_lta(path: str | os.PathLike[str]) -> np.ndarray:
    """The matrix of a FreeSurfer ``.lta`` between scanner coordinates (type 1), from the source
    to the target."""
    lines = [line.split("#")[0].strip() for line in Path(path).read_text("utf-8").splitlines()]
    lines = [line for line in lines if line]
    fields = dict(line.replace(" ", "").split("=", 1) for line in lines if "=" in line)
    if fields.get("type") != "1" or fields.get("nxforms") != "1":
        raise ValueError(f"{path}: one transform between scanner coordinates was expected")
    start = lines.index("1 4 4") + 1
    return np.array([[float(v) for v in line.split()] for line in lines[start : start + 4]])


def write_lta(matrix: np.ndarray, source: Image, target: Image, path: Path) -> Path:
    """``matrix`` (scanner coordinates of ``source`` to ``target``'s) as FreeSurfer's ``.lta``, with
    both grids."""

    def grid(image: Image) -> list[str]:
        shape = np.array(image.shape[:3])
        axes = np.asarray(image.affine)[:3, :3]
        zooms = np.sqrt((axes**2).sum(axis=0))
        centre = np.asarray(image.affine) @ [*(shape / 2), 1]
        rows = {
            "volume": shape,
            "voxelsize": zooms,
            **dict(zip(("xras", "yras", "zras"), (axes / zooms).T, strict=True)),
            "cras": centre[:3],
        }
        words = [f"{k:<9} = {' '.join(f'{v:.17g}' for v in values)}" for k, values in rows.items()]
        return ["valid = 1  # volume info valid", "filename = image.nii", *words]

    text = ["type      = 1 # LINEAR_RAS_TO_RAS", "nxforms   = 1", "mean      = 0 0 0"]
    text += ["sigma     = 1", "1 4 4"]
    text += [" ".join(f"{v:.17g}" for v in row) for row in np.asarray(matrix)]
    text += ["src volume info", *grid(source), "dst volume info", *grid(target)]
    path.write_text("\n".join(text) + "\n", encoding="utf-8", newline="\n")
    return path


def _run(images: Sequence[Path], template: Path, words: Sequence[str], settings: Settings) -> Tool:
    """The program on ``images``, in the template's folder."""
    from larmorx.freesurfer import _run

    implementation, tool = port("freesurfer", "mri_robust_template", settings)
    args = ["--mov", *(os.path.abspath(i) for i in images), "--template", os.fspath(template)]
    _run.run(
        "mri_robust_template",
        [*args, *words],
        # (every name is absolute; the clean room runs in this process, which has its own folder)
        cwd=os.fspath(template.parent) if implementation == "replica" else None,
        implementation=implementation,
        n_threads=min(len(images), settings.n_threads),
        upstream_defects=settings.upstream_defects,
    )
    return tool


def robust_template(
    images: Sequence[Path], out_dir: Path, *, unbiased: bool, settings: Settings
) -> tuple[Path, list[np.ndarray], Tool]:
    """The average of ``images``, each one's matrix to it (scanner coordinates) and the port that
    ran. The images are registered to the first (rigidly, with one intensity scale each); with
    ``unbiased`` the average is then refined until it favours none."""
    out = Path(out_dir).absolute()  # the program runs in it
    average = out / "robust.nii.gz"
    matrices = [out / f"robust{i}.lta" for i in range(1, len(images) + 1)]
    words = ["--satit", "--inittp", "1", "--iscale", "--subsample", "200"]
    words += [] if unbiased else ["--fixtp", "--noit"]
    words += ["--lta", *map(os.fspath, matrices)]
    tool = _run(images, average, words, settings)
    found = [read_lta(m) for m in matrices]
    for m in matrices:
        m.unlink()
    return average, found, tool


def average_in_place(
    images: Sequence[Path], matrices: Sequence[np.ndarray], grid: Path, settings: Settings
) -> Path:
    """The average of ``images`` by the same program, each moved by its matrix and none registered:
    their median on ``grid``'s voxels, every image scaled to the first one's median intensity in
    the head. It replaces ``grid``."""
    target = read(grid)
    first = np.asarray(read(images[0]).data, dtype=np.float64)
    level = np.median(first[first > first.mean()])
    given = []
    for i, (path, matrix) in enumerate(zip(images, matrices, strict=True), 1):
        image = read(path)
        values = np.asarray(image.data, dtype=np.float64)
        scale = grid.parent / f"place{i}.txt"
        scale.write_text(f"{level / np.median(values[values > values.mean()]):.17g}\n", "utf-8")
        given.append((write_lta(matrix, image, target, scale.with_suffix(".lta")), scale))
    words = ["--noit", "--fixtp", "--inittp", "1", "--iscale"]
    words += ["--ixforms", *(os.fspath(lta) for lta, _ in given)]
    words += ["--iscalein", *(os.fspath(scale) for _, scale in given)]
    average = grid.with_name("place.nii.gz")
    _run(images, average, words, settings)
    for pair in given:
        for f in pair:
            f.unlink()
    return average.replace(grid)
