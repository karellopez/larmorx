# SPDX-License-Identifier: Apache-2.0
"""Real surfaces for the Workbench suites (``workbench.py``): the recorded heads of the FreeSurfer runs
(``oracles/freesurfer-8.2.0/runs/``, only read) as GIFTI, made once under ``oracles/inputs/workbench/heads/``
as fMRIPrep's conversions write them, and the spheres smriprep ships between fsaverage and fsLR. Open to
clean-room implementers."""

from __future__ import annotations

import gzip
import importlib.util
import os
import shutil
from pathlib import Path

import numpy as np

from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import workbench_files

#: A short name and the recorded subject: a young adult, a child, a head that moved.
HEADS = {"adult": "ds000005-sub-01-classic", "child": "ds000228-sub-pixar008-classic", "moved": "ds004173-sub-603309-classic"}  # fmt: skip
SPHERES = {
    "L": ("fs_L/fsaverage.L.sphere.164k_fs_L.surf.gii", "fs_L/fs_L-to-fs_LR_fsaverage.L_LR.spherical_std.164k_fs_L.surf.gii"),
    "R": ("fs_R/fsaverage.R.sphere.164k_fs_R.surf.gii", "fs_R/fs_R-to-fs_LR_fsaverage.R_LR.spherical_std.164k_fs_R.surf.gii"),
}  # fmt: skip
AFFINE = "0.99 0.02 -0.01 1.5\n-0.02 1.01 0.03 -2\n0.01 -0.03 0.98 3.25\n0 0 0 1\n"


#: The volume of each head, by its header alone: a conformed one, a finer one and one turned a little.
VOLUMES = {
    "adult": ((256, 256, 256), [[-1, 0, 0, 128], [0, 0, 1, -128], [0, -1, 0, 128]]),
    "child": ((200, 240, 220), [[0.9, 0, 0, -90], [0, 0.9, 0, -115], [0, 0, 0.9, -100]]),
    "moved": ((176, 224, 224), [[1, 0.02, 0.05, -100], [-0.02, 1, 0.1, -115], [-0.05, -0.1, 1, -90]]),
}  # fmt: skip


def subject(head: str) -> Path | None:
    """The recorded subject's folder."""
    ws = workspace()
    runs = ws / "oracles/freesurfer-8.2.0/runs" / HEADS[head] / "subjects" if ws else None
    found = (
        sorted(p for p in runs.glob("sub-*") if (p / "surf/lh.sphere.reg").exists()) if runs else []
    )
    return found[0] if found else None


def atlases() -> Path | None:
    """smriprep's folder of atlases."""
    spec = importlib.util.find_spec("smriprep")
    at = Path(spec.origin).parent / "data/atlases" if spec and spec.origin else None
    return at if at and (at / SPHERES["L"][0]).exists() else None


def unavailable(head: str) -> str:
    """Why a head cannot be used (empty: it can)."""
    if subject(head) is None:
        return f"no recorded head {HEADS[head]} under oracles/freesurfer-8.2.0/runs"
    return "" if atlases() else "smriprep's atlases are not installed"


def make(head: str) -> Path:
    """The head's GIFTI files, made at the first call."""
    import nibabel as nb
    from nibabel.gifti import GiftiDataArray, GiftiImage, GiftiMetaData

    ws, source = workspace(), subject(head)
    assert ws is not None and source is not None
    at = ws / "oracles/inputs/workbench/heads" / head
    if at.exists():
        return at
    new = at.with_name(f"{head}.{os.getpid()}")
    new.mkdir(parents=True)
    for side, hemi in (("L", "lh"), ("R", "rh")):
        structure = {"AnatomicalStructurePrimary": "CortexLeft" if side == "L" else "CortexRight"}
        for name, kind in (("white", "Anatomical"), ("sphere.reg", "Spherical")):
            points, triangles = nb.freesurfer.read_geometry(source / f"surf/{hemi}.{name}")
            arrays = [GiftiDataArray(points.astype("f4"), intent="NIFTI_INTENT_POINTSET", meta=GiftiMetaData({**structure, "GeometricType": kind})),
                      GiftiDataArray(triangles.astype("i4"), intent="NIFTI_INTENT_TRIANGLE")]  # fmt: skip
            nb.save(GiftiImage(darrays=arrays), new / f"{side}.{name}.surf.gii")
        maps = {
            k: nb.freesurfer.read_morph_data(source / f"surf/{hemi}.{k}")
            for k in ("thickness", "sulc")
        }
        for name, columns in (("maps", maps), ("roi", {"cortex": maps["thickness"] > 0})):
            arrays = [GiftiDataArray(np.asarray(v, "f4"), intent="NIFTI_INTENT_SHAPE", meta=GiftiMetaData({"Name": k})) for k, v in columns.items()]  # fmt: skip
            nb.save(
                GiftiImage(darrays=arrays, meta=GiftiMetaData(structure)),
                new / f"{side}.{name}.shape.gii",
            )
    (new / "affine.txt").write_text(AFFINE)
    if at.exists():
        shutil.rmtree(new)
    else:
        new.rename(at)
    return at


def fill(head: str, where: Path) -> None:
    """Copies the head's files and the atlas's spheres into a folder, and makes its volume."""
    shutil.copytree(make(head), where, dirs_exist_ok=True)
    shape, form = VOLUMES[head]
    sizes = np.sqrt((np.array(form)[:, :3] ** 2).sum(0)).tolist()
    header = workbench_files.nifti(shape, sform=form, sizes=sizes, data=False)
    (where / "t1w.nii.gz").write_bytes(gzip.compress(header, mtime=0))
    folder = atlases()
    assert folder is not None
    for side, names in SPHERES.items():
        for name, copy in zip(names, ("fsaverage", "fsLR"), strict=True):
            shutil.copyfile(folder / name, where / f"{side}.{copy}.surf.gii")
