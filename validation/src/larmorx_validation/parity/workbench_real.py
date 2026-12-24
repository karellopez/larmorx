# SPDX-License-Identifier: Apache-2.0
"""Real surfaces for the Workbench suites (``workbench.py``): the recorded heads of the FreeSurfer runs
(``oracles/freesurfer-8.2.0/runs/``, only read) as GIFTI, made once under ``oracles/inputs/workbench/heads/``
as fMRIPrep's conversions write them, and the spheres smriprep ships between fsaverage and fsLR; and
functional series of three heads in their T1w image's space (``oracles/fmriprep-25.2.6/``) with the surfaces
in that space, made under ``oracles/inputs/workbench/series/``. Open to clean-room implementers."""

from __future__ import annotations

import gzip
import hashlib
import importlib.util
import os
import shutil
import urllib.request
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
#: Functional series fMRIPrep resampled into the space of the T1w image, with the recorded head whose surfaces lie
#: in it: 2 s and 3 x 3 x 4 mm, a child's, multiband with 1.4 mm voxels.
SERIES = {
    "adult": ("ds000005-sub-01-classic", "ds000005-sub-01-noreconall/out/sub-01/func/sub-01_task-mixedgamblestask_run-01_space-T1w_desc-preproc_bold.nii.gz"),
    "child": ("ds000228-sub-pixar008-classic", "ds000228-sub-pixar008-noreconall/out/sub-pixar008/func/sub-pixar008_task-pixar_space-T1w_desc-preproc_bold.nii.gz"),
    "multiband": ("ds005454-sub-16-classic", "ds005454-sub-16-noreconall/out/sub-16/func/sub-16_task-rest_space-T1w_desc-preproc_bold.nii.gz"),
}  # fmt: skip
AFFINE = "0.99 0.02 -0.01 1.5\n-0.02 1.01 0.03 -2\n0.01 -0.03 0.98 3.25\n0 0 0 1\n"


#: The volume of each head, by its header alone: a conformed one, a finer one and one turned a little.
VOLUMES = {
    "adult": ((256, 256, 256), [[-1, 0, 0, 128], [0, 0, 1, -128], [0, -1, 0, 128]]),
    "child": ((200, 240, 220), [[0.9, 0, 0, -90], [0, 0.9, 0, -115], [0, 0, 0.9, -100]]),
    "moved": ((176, 224, 224), [[1, 0.02, 0.05, -100], [-0.02, 1, 0.1, -115], [-0.05, -0.1, 1, -90]]),
}  # fmt: skip


def subject(head: str) -> Path | None:
    """The recorded subject's folder; ``head``: a key of :data:`HEADS`, or a run's name."""
    ws = workspace()
    runs = ws / "oracles/freesurfer-8.2.0/runs" / HEADS.get(head, head) / "subjects" if ws else None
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


#: TemplateFlow's fsLR spheres with 32,492 vertices, by hemisphere, with their SHA-256.
FSLR = {
    "L": "1846b053f870405466776d004d714cc1da0cec7361761c65a864782dd09f30a8",
    "R": "1a898433a9f1070e4e0435d4db966776ecc3291bfcd444efc7910aeffb91561c",
}


def fslr_sphere(side: str) -> Path:
    """TemplateFlow's fsLR sphere of a hemisphere, fetched at the first call."""
    ws = workspace()
    assert ws is not None
    name = f"tpl-fsLR_hemi-{side}_den-32k_sphere.surf.gii"
    at = ws / "oracles/inputs/workbench/atlases" / name
    if not at.exists():
        at.parent.mkdir(parents=True, exist_ok=True)
        url = f"https://templateflow.s3.amazonaws.com/tpl-fsLR/{name}"
        with urllib.request.urlopen(url, timeout=60) as answer:
            content = answer.read()
        if hashlib.sha256(content).hexdigest() != FSLR[side]:
            raise ValueError(f"{url} is not the file expected")
        at.write_bytes(content)
    return at


def series_unavailable(head: str) -> str:
    """Why a functional series cannot be used (empty: it can)."""
    ws, (run, bold) = workspace(), SERIES[head]
    if subject(run) is None:
        return f"no recorded head {run} under oracles/freesurfer-8.2.0/runs"
    assert ws is not None
    return "" if (ws / "oracles/fmriprep-25.2.6" / bold).exists() else f"no {bold}"


def series(head: str, volumes: int) -> Path:
    """A series' first volumes (0: all) as ``bold.nii.gz``, where it can be trusted (``good.nii.gz``) and how much
    (``weights.nii.gz``), and the head's surfaces and metrics, made at the first call."""
    import nibabel as nb
    from nibabel.gifti import GiftiDataArray, GiftiImage, GiftiMetaData

    run, bold = SERIES[head]
    ws, source = workspace(), subject(run)
    assert ws is not None and source is not None
    at = ws / "oracles/inputs/workbench/series" / f"{head}-{volumes or 'all'}"
    if at.exists():
        return at
    new = at.with_name(f"{at.name}.{os.getpid()}")
    new.mkdir(parents=True)
    for side, hemi in (("L", "lh"), ("R", "rh")):
        structure = {"AnatomicalStructurePrimary": "CortexLeft" if side == "L" else "CortexRight"}

        def save(points: np.ndarray, triangles: np.ndarray, kind: str, name: str, structure: dict[str, str] = structure, side: str = side) -> None:  # fmt: skip
            arrays = [GiftiDataArray(points.astype("f4"), intent="NIFTI_INTENT_POINTSET", meta=GiftiMetaData({**structure, "GeometricType": kind})),
                      GiftiDataArray(triangles.astype("i4"), intent="NIFTI_INTENT_TRIANGLE")]  # fmt: skip
            nb.save(GiftiImage(darrays=arrays), new / f"{side}.{name}.surf.gii")

        both = {}
        for name in ("white", "pial"):
            points, triangles, more = nb.freesurfer.read_geometry(source / f"surf/{hemi}.{name}", read_metadata=True)  # fmt: skip
            # from the surface's own origin to the scanner's
            both[name] = points + more["cras"]
            save(both[name], triangles, "Anatomical", name)
        save((both["white"] + both["pial"]) / 2, triangles, "Anatomical", "midthickness")
        for name in ("sphere", "sphere.reg"):
            save(*nb.freesurfer.read_geometry(source / f"surf/{hemi}.{name}"), "Spherical", name)
        thickness = np.abs(nb.freesurfer.read_morph_data(source / f"surf/{hemi}.thickness"))
        for name, values in (("thickness", thickness), ("roi", thickness > 0)):
            array = GiftiDataArray(values.astype("f4"), intent="NIFTI_INTENT_SHAPE", meta=GiftiMetaData({"Name": name}))  # fmt: skip
            nb.save(
                GiftiImage(darrays=[array], meta=GiftiMetaData(structure)),
                new / f"{side}.{name}.shape.gii",
            )
    image = nb.load(ws / "oracles/fmriprep-25.2.6" / bold)
    values = np.asarray(image.dataobj[..., : volumes or None], np.float32)
    nb.save(nb.Nifti1Image(values, image.affine, image.header), new / "bold.nii.gz")
    mean, spread = values.mean(-1), values.std(-1)
    bright = np.percentile(mean, 98)
    good = (mean > 0.2 * bright) & (spread < 0.2 * mean)
    nb.save(nb.Nifti1Image(good.astype(np.uint8), image.affine), new / "good.nii.gz")
    nb.save(nb.Nifti1Image(np.clip(mean / bright, 0, 1), image.affine), new / "weights.nii.gz")
    # the T1w image's grid, of which these commands read the header alone
    t1w = nb.load(source / "mri/orig.mgz")
    header = workbench_files.nifti(t1w.shape, sform=t1w.affine, sizes=(1.0, 1.0, 1.0), data=False)
    (new / "t1w.nii.gz").write_bytes(gzip.compress(header, mtime=0))
    if at.exists():
        shutil.rmtree(new)
    else:
        new.rename(at)
    return at
