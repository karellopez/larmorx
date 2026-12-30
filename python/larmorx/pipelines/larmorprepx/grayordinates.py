# SPDX-License-Identifier: Apache-2.0
"""A functional run on the cortex' surface and in the structures below it, as one CIFTI file (docs/larmorprepx/design.md).

:func:`good_voxels`: the voxels whose signal is steady enough to stand for the cortex around them (on request).
:func:`on_grayordinates`: the run's volumes in the T1w's space go onto the participant's cortex, from there to fsLR's
vertices; its volumes in MNI152NLin6Asym give the voxels of the structures below.

Ported from fMRIPrep 25.2.6 (Apache-2.0, the NiPreps developers): ``workflows/bold/resampling.py``
(``init_goodvoxels_bold_mask_wf``, ``init_bold_fsLR_resampling_wf``, ``init_bold_grayords_wf``), and niworkflows 1.15.2's ``interfaces/cifti.py``
(``GenerateCifti``).

Corrected by default (``upstream_defects="reproduce"`` gives fMRIPrep's result):

- PIPE-109: the JSON file and the CIFTI file name the cortex' surfaces ``CIFTI_STRUCTURE_LEFT_CORTEX`` and
  ``..._RIGHT_CORTEX``; the structures of the format, and of the file's own rows, are ``CIFTI_STRUCTURE_CORTEX_LEFT`` and
  ``..._RIGHT``.
- PIPE-115: for ``--cifti-output 170k`` the run is interpolated twice below the cortex, onto voxels of 1 mm and from these onto
  the file's of 1.6 mm. Here it comes on the file's own grid at once.
- PIPE-116: that file's volume space is described by an address, ``tpl-MNI152NLin6Asym_res-06_T1w.nii.gz``, where TemplateFlow never had
  a file. The structures' own (``..._res-06_atlas-HCP_dseg.nii.gz``), which defines the grid, is named here.
"""

from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import numpy as np

from larmorx import _defects
from larmorx.image import Image
from larmorx.pipelines.larmorprepx import _cifti
from larmorx.pipelines.larmorprepx._images import read, write_like
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.surfaces import (
    _TEMPLATES,
    HEMISPHERES,
    Pair,
    _workbench,
    cortex_rows,
)
from larmorx.pipelines.larmorprepx.templates import FsLR
from larmorx.pipelines.larmorprepx.tools import Tool, port
from larmorx.pipelines.larmorprepx.work import stage

__all__ = ["Grayordinates", "good_voxels", "on_grayordinates"]

#: The structures below the cortex in the file's order, with FreeSurfer's label of each.
BELOW = {
    "ACCUMBENS_LEFT": 26,
    "ACCUMBENS_RIGHT": 58,
    "AMYGDALA_LEFT": 18,
    "AMYGDALA_RIGHT": 54,
    "BRAIN_STEM": 16,
    "CAUDATE_LEFT": 11,
    "CAUDATE_RIGHT": 50,
    "CEREBELLUM_LEFT": 8,
    "CEREBELLUM_RIGHT": 47,
    "DIENCEPHALON_VENTRAL_LEFT": 28,
    "DIENCEPHALON_VENTRAL_RIGHT": 60,
    "HIPPOCAMPUS_LEFT": 17,
    "HIPPOCAMPUS_RIGHT": 53,
    "PALLIDUM_LEFT": 13,
    "PALLIDUM_RIGHT": 52,
    "PUTAMEN_LEFT": 12,
    "PUTAMEN_RIGHT": 51,
    "THALAMUS_LEFT": 10,
    "THALAMUS_RIGHT": 49,
}


@stage("goodvox", version=1)
def good_voxels(series: Path, ribbon: Path, *, out_dir: Path, settings: Settings) -> Path:
    """The voxels of ``series`` (in the T1w's space) but those that vary much more than the cortex near them, large vessels for
    instance (fMRIPrep's ``--project-goodvoxels``, after the HCP pipelines): the variation over the mean, evened by its smooth
    average over the ribbon, below the ribbon's mean and half a standard deviation. ``ribbon``: on the T1w's grid."""
    from larmorx import ants, fsl

    implementation, _ = port("fsl", "fslmaths", settings)
    counting, _ = port("fsl", "fslstats", settings)

    def maths(image: Any, *operations: Any) -> Any:
        return fsl.fslmaths(image, *operations, implementation=implementation, **settings.tool)

    def over(image: Any, mask: Any) -> tuple[float, float]:
        """The mean and the standard deviation of the voxels inside, with the digits ``fslstats`` prints."""
        said = fsl.fslstats(
            maths(image, "-mas", mask), "-M", "-S", implementation=counting, **settings.tool
        )
        middle, spread = (float(word) for word in said.split())
        return middle, spread

    mean = maths(series, "-Tmean")
    varies = maths(maths(series, "-Tstd"), "-div", mean)
    laid = ants.apply_transforms(ribbon, mean, [], interpolation="MultiLabel", **settings.tool)
    average = f"{over(varies, laid)[0]:.8f}"
    inside = maths(maths(varies, "-mas", laid), "-div", average)
    weight = maths(inside, "-bin", "-s", 5)
    smooth = maths(inside, "-s", 5, "-div", weight, "-dilD")
    evened = maths(maths(varies, "-div", average), "-div", smooth)
    middle, spread = over(evened, laid)
    wild = maths(evened, "-thr", f"{middle + spread * 0.5:.10f}")
    good = maths(wild, "-bin", "-sub", maths(mean, "-bin"), "-mul", -1)
    kept = np.asarray(good.data) > 0.5
    return write_like(kept.astype(np.uint8), good, Path(out_dir) / "good.nii.gz")


@dataclass(frozen=True)
class Grayordinates:
    """``image``: the run as a CIFTI file (``.dtseries.nii``); ``description``: what its JSON file says of it."""

    image: Path
    description: Mapping[str, Any]
    tools: tuple[Tool, ...] = ()


@stage("gray", version=1)
def on_grayordinates(
    in_t1w: Path,
    in_mni: Path,
    white: Pair,
    pial: Pair,
    midthickness: Pair,
    on_fslr: Pair,
    sphere: Pair,
    cortex: Pair,
    template: FsLR,
    repetition_time: float,
    *,
    good_voxels: Path | None = None,
    out_dir: Path,
    settings: Settings,
) -> Grayordinates:
    """``in_t1w``, ``in_mni``: the run's volumes in the T1w's space and in MNI152NLin6Asym at the file's voxel size (as
    :meth:`.templates.Templates.below_cortex` gives the grid; from another one they are interpolated once more).
    ``midthickness`` and ``on_fslr``: the middle surface with the participant's vertices and with fsLR's; ``sphere``: the
    participant's, on fsLR; ``cortex``: the vertices that are cortex; ``good_voxels``: only these voxels give their
    values to the surface."""
    from larmorx import workbench

    words, tool = _workbench(settings)
    words["provenance"] = False
    parts: list[_cifti.Cortex | _cifti.Voxels] = [*cortex_rows(template)]
    columns = []
    for i in range(len(HEMISPHERES)):
        middle = midthickness[i]
        ribbon = workbench.RibbonConstrained(white[i], pial[i], volume_roi=good_voxels)
        on_cortex = workbench.volume_to_surface_mapping(in_t1w, middle, ribbon, **words)
        filled = workbench.metric_dilate(on_cortex, middle, 10, "nearest", **words)
        inside = workbench.metric_mask(filled, cortex[i], **words)
        moved = workbench.metric_resample(
            inside, sphere[i], template.sphere[i], "ADAP_BARY_AREA",
            area_surfs=(middle, on_fslr[i]), current_roi=cortex[i], **words,
        )  # fmt: skip
        part = parts[i]
        assert isinstance(part, _cifti.Cortex)
        columns.append(np.asarray(moved.data)[part.vertices].T)
    below, grid = read(in_mni), read(template.subcortex)
    if np.asarray(below.data).shape[:3] != np.asarray(grid.data).shape:
        below = _once_more(below, grid, settings)
    if template.name == "170k":
        detail = "the run is laid on the file's voxels of 1.6 mm at once (fMRIPrep: on voxels of 1 mm, and from these on the file's)"
        if settings.reproduce:
            detail = "the run is laid on voxels of 1 mm, and from these on the file's of 1.6 mm"
        _defects.warn([("PIPE-115", "fMRIPrep init_bold_wf", settings.upstream_defects, detail)])
    volumes, affine = _left_first(below)
    labels, _ = _left_first(grid)
    backwards = labels.T  # so that the first axis runs fastest, as in the HCP's files
    for name, label in BELOW.items():
        k, j, i = np.nonzero(backwards == label)
        parts.append(_cifti.Voxels(f"CIFTI_STRUCTURE_{name}", np.stack([i, j, k], axis=1)))
        columns.append(np.asarray(volumes[i, j, k], dtype=np.float32).T)
    about = _described(template, settings)
    path = _cifti.write_series(
        Path(out_dir) / "bold.dtseries.nii",
        np.concatenate(columns, axis=1),
        parts,
        (volumes.shape[:3], affine),
        repetition_time,
        about,
    )
    return Grayordinates(path, about, (tool,))


def _once_more(series: Any, grid: Any, settings: Settings) -> Image:
    """nilearn's ``resample_to_img`` (cubic splines) for two grids whose axes are parallel: ``series`` on ``grid``."""
    from larmorx.ndimage import affine_transform
    from larmorx.transforms._linalg import matmul, scipy_inv

    scipy, there = settings.versions.scipy, np.asarray(grid.affine, dtype=np.float64)
    way = matmul(scipy_inv(np.asarray(series.affine, np.float64), scipy_version=scipy), there)
    steps = np.diag(way[:3, :3])
    if not np.array_equal(np.diag(steps), way[:3, :3]):
        raise ValueError("the series' axes are not parallel to those of the structures below the cortex")  # fmt: skip
    data = np.asanyarray(series.data)
    out = np.zeros((*np.asarray(grid.data).shape, data.shape[3]), dtype=np.float32, order="F")
    for t in range(data.shape[3]):
        out[..., t] = affine_transform(
            data[..., t], steps, way[:3, 3], out.shape[:3], np.float32, order=3,
            scipy_version=scipy, **settings.tool,
        )  # fmt: skip
    return Image(out, there)


def _left_first(image: Any) -> tuple[np.ndarray, np.ndarray]:
    """An image's values and axes with the first axis running from right to left, the others to the front and up."""
    affine = np.asarray(image.affine, dtype=np.float64)
    along = np.argmax(np.abs(affine[:3, :3]), axis=0)
    if sorted(along.tolist()) != [0, 1, 2]:
        raise ValueError("the image's axes do not follow the head's")
    order = np.argsort(along)
    data = np.asarray(image.data)
    data = data.transpose(*order, *range(3, data.ndim))
    affine = affine[:, [*order, 3]]
    for axis, wanted in enumerate((-1, 1, 1)):
        if np.sign(affine[axis, axis]) != wanted:
            data = np.flip(data, axis)
            affine = affine.copy()
            affine[:3, 3] += affine[:3, axis] * (data.shape[axis] - 1)
            affine[:3, axis] *= -1
    return data, affine + 0.0  # (no zero with a sign, as nibabel's)


def _described(template: FsLR, settings: Settings) -> dict[str, Any]:
    surface = f"{_TEMPLATES}/tpl-fsLR/tpl-fsLR_den-{template.density}_hemi-%s_midthickness.surf.gii"
    resolution = template.subcortex.name.split("_res-")[-1].split("_")[0]
    what = "T1w"
    if template.name == "170k":
        detail = "the file's volume space is described by "
        detail += "a file that TemplateFlow never had" if settings.reproduce else "the image of its structures (niworkflows: by a file that TemplateFlow never had)"  # fmt: skip
        _defects.warn([("PIPE-116", "niworkflows GenerateCifti", settings.upstream_defects, detail)])  # fmt: skip
        what = "T1w" if settings.reproduce else "atlas-HCP_dseg"
    volume = f"{_TEMPLATES}/tpl-MNI152NLin6Asym/tpl-MNI152NLin6Asym_res-{resolution}_{what}.nii.gz"
    names = ("CORTEX_LEFT", "CORTEX_RIGHT")
    detail = "the surfaces' addresses stand under "
    if settings.reproduce:
        names = ("LEFT_CORTEX", "RIGHT_CORTEX")
        detail += "names no structure of the CIFTI format has"
    else:
        detail += (
            "the names of the CIFTI format's structures (niworkflows': LEFT_CORTEX, RIGHT_CORTEX)"
        )
    name = "niworkflows GenerateCifti"
    _defects.warn([("PIPE-109", name, settings.upstream_defects, detail)])
    return {
        "Density": f"{template.grayordinates} grayordinates corresponding to all of the grey matter sampled at a "
        f"{template.voxel} average vertex spacing on the surface and as {template.voxel} voxels subcortically",
        "SpatialReference": {
            "VolumeReference": volume,
            f"CIFTI_STRUCTURE_{names[0]}": surface % "L",
            f"CIFTI_STRUCTURE_{names[1]}": surface % "R",
        },
    }
