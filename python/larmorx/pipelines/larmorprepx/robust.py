# SPDX-License-Identifier: Apache-2.0
"""Several images of one head registered and averaged: FreeSurfer's ``mri_robust_template``, as
sMRIPrep calls it (niworkflows' ``StructuralReference``)."""

from __future__ import annotations

import os
from collections.abc import Sequence
from pathlib import Path

import numpy as np

from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.tools import Tool, port

__all__ = ["read_lta", "robust_template"]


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


def robust_template(
    images: Sequence[Path], out_dir: Path, *, unbiased: bool, settings: Settings
) -> tuple[Path, list[np.ndarray], Tool]:
    """The average of ``images``, each one's matrix to it (scanner coordinates) and the port that
    ran. The images are registered to the first (rigidly, with one intensity scale each); with
    ``unbiased`` the average is then refined until it favours none."""
    from larmorx.freesurfer import _run

    implementation, tool = port("freesurfer", "mri_robust_template", settings)
    out = Path(out_dir).absolute()  # the program runs in it
    average = out / "robust.nii.gz"
    matrices = [out / f"robust{i}.lta" for i in range(1, len(images) + 1)]
    args = ["--satit"]
    args += [] if unbiased else ["--fixtp"]
    args += ["--mov", *(os.path.abspath(i) for i in images), "--inittp", "1", "--iscale"]
    args += [] if unbiased else ["--noit"]
    args += ["--template", os.fspath(average), "--subsample", "200"]
    args += ["--lta", *map(os.fspath, matrices)]
    _run.run(
        "mri_robust_template",
        args,
        cwd=os.fspath(out),
        implementation=implementation,
        n_threads=min(len(images), settings.n_threads),
        upstream_defects=settings.upstream_defects,
    )
    found = [read_lta(m) for m in matrices]
    for m in matrices:
        m.unlink()
    return average, found, tool
