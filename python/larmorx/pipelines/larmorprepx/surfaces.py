# SPDX-License-Identifier: Apache-2.0
"""The participant's cortex as surfaces, from FreeSurfer's reconstruction of it (docs/larmorprepx/design.md).

1. :func:`reconstruction`: FreeSurfer's folder of a participant, whose files the stages below read.
2. :func:`register_reconstruction`: FreeSurfer's head and the T1w reference, one laid on the other.
3. :func:`refine_brain_mask`: the pipeline's brain mask and FreeSurfer's made one.
4. :func:`segmentation_on_t1w`: FreeSurfer's segmentations on the T1w's grid.
5. :func:`native_surfaces`: the surfaces in the T1w's space, and what is measured on them.
6. :func:`cortical_ribbon`: the voxels between the two surfaces; :func:`cortex_masks`: the vertices that are cortex.
7. :func:`register_to_fslr`: the way to fsLR, the template surface both hemispheres share; :func:`refine_by_folds`: the same
   refined by the folds.
8. :func:`surfaces_on_fslr`, :func:`maps_on_fslr`: the surfaces and the measures there.
9. :func:`second_contrast`: the T2w image on the T1w, by the cortex' surface.

A pair of files is the left hemisphere's and the right one's, in this order.

Ported from sMRIPrep 0.19.2, fMRIPrep 25.2.6's (Apache-2.0, the NiPreps developers): ``workflows/surfaces.py``,
``workflows/anatomical.py`` (``init_anat_fit_wf``'s stages 5 to 11), ``interfaces/surf.py`` (``normalize_surfs``,
``make_ribbon``), ``interfaces/gifti.py`` (``MetricMath``) and ``interfaces/cifti.py`` (``GenerateDScalar``); niworkflows
1.15.2's ``interfaces/freesurfer.py`` (``refine_aseg``, ``grow_mask``).

Corrected by default (``upstream_defects="reproduce"`` gives fMRIPrep's result):

- PIPE-106: the GIFTI files keep what FreeSurfer and Workbench wrote about the computer they ran on: the account's and the
  computer's name, the folders, the command lines, the time (FreeSurfer 8 one entry a program, back to the first). Here a file says what it is and nothing of where it was made.
- PIPE-107: a voxel of the refined mask's rim is judged by the grey matter around it; within seven voxels of the image's
  first planes the neighbourhood comes out empty (a negative start of a slice counts from the other end), so such
  a voxel is never taken in. Here the neighbourhood ends at the border.
- PIPE-114: the T2w's way to the T1w is made of two, as a functional run's, and multiplied in the wrong order, as there (PIPE-108).
"""

from __future__ import annotations

import logging
import os
import re
import shutil
from collections.abc import Mapping
from dataclasses import dataclass, field, replace
from pathlib import Path
from typing import Any, Literal

import numpy as np

from larmorx import _defects
from larmorx.pipelines.larmorprepx import _cifti, _gifti, _lta
from larmorx.pipelines.larmorprepx._images import read, write_like
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.templates import FsLR
from larmorx.pipelines.larmorprepx.tools import Tool, freesurfer_variables, own, port
from larmorx.pipelines.larmorprepx.work import Work, stage

__all__ = [
    "BrainMask",
    "Cortex",
    "CortexMaps",
    "FoldsWay",
    "FsLRSurfaces",
    "HeadWay",
    "Pair",
    "Reconstruction",
    "ReconstructionError",
    "SecondContrast",
    "Surfaces",
    "cortex_masks",
    "cortical_ribbon",
    "fit_cortex",
    "maps_on_fslr",
    "native_surfaces",
    "programs",
    "reconstruction",
    "refine_brain_mask",
    "refine_by_folds",
    "register_reconstruction",
    "register_to_fslr",
    "second_contrast",
    "segmentation_on_t1w",
    "surfaces_on_fslr",
]

_LOGGER = logging.getLogger("larmorx.larmorprepx")
#: The left hemisphere's file and the right one's.
Pair = tuple[Path, Path]
HEMISPHERES = (("L", "lh"), ("R", "rh"))


# ------------------------------------------------------------------------------------------------
# 1. FreeSurfer's folder


class ReconstructionError(ValueError):
    """A FreeSurfer folder that is not there or not complete."""


VOLUMES = ("mri/T1.mgz", "mri/orig.mgz", "mri/brainmask.mgz", "mri/aseg.mgz", "mri/aparc+aseg.mgz")
ON_SURFACE = ("white", "pial", "inflated", "sphere", "sphere.reg", "thickness", "sulc", "curv")


@dataclass(frozen=True)
class Reconstruction:
    """FreeSurfer's ``folder`` of a participant and the ``files`` the pipeline reads in it, by their names below it
    (``"surf/lh.white"``); ``tools``: what made it, when larmorprepx did (:mod:`.reconall`)."""

    folder: Path = field(metadata={"not_in_key": True})
    files: Mapping[str, Path]
    tools: tuple[Tool, ...] = field(default=(), metadata={"not_in_key": True})

    def __getitem__(self, name: str) -> Path:
        return self.files[name]

    def pair(self, name: str) -> Pair:
        """Both hemispheres' (``"surf/white"``, ``"label/cortex.label"``)."""
        folder, _, rest = name.partition("/")
        return self.files[f"{folder}/lh.{rest}"], self.files[f"{folder}/rh.{rest}"]


def reconstruction(folder: str | os.PathLike[str]) -> Reconstruction:
    """The FreeSurfer reconstruction in ``folder`` (``<SUBJECTS_DIR>/<subject>``). :class:`ReconstructionError` when files
    are missing: ``recon-all`` has not finished there."""
    root = Path(folder).absolute()
    names = [*VOLUMES]
    names += [f"surf/{h}.{s}" for _, h in HEMISPHERES for s in ON_SURFACE]
    names += [f"label/{h}.cortex.label" for _, h in HEMISPHERES]
    missing = [n for n in names if not (root / n).is_file()]
    if missing:
        some = ", ".join(missing[:4]) + (", ..." if len(missing) > 4 else "")
        raise ReconstructionError(
            f"{root} is no complete FreeSurfer reconstruction: it has no {some}"
        )
    # the middle surface under fMRIPrep's name, or the one it had before
    for _, h in HEMISPHERES:
        for name in (f"surf/{h}.midthickness", f"surf/{h}.graymid"):
            if (root / name).is_file():
                names.append(name)
                break
    if (
        root / "mri/T2.mgz"
    ).is_file():  # the T2w image that recon-all refined the outer surface with
        names.append("mri/T2.mgz")
    return Reconstruction(root, {n: root / n for n in names})


def programs(second: bool = False) -> list[tuple[str, str, str]]:
    """The programs with a clean room and a replica, or a replica alone, that these stages run, and what for
    (:func:`.tools.check`); ``second``: with a T2w image (:func:`second_contrast`)."""
    t2w = [
        ("freesurfer", p, "the T2w image on the T1w") for p in ("bbregister", "tkregister2_cmdl")
    ]
    return [
        ("freesurfer", "mri_robust_register", "FreeSurfer's head on the T1w"),
        ("freesurfer", "mri_vol2vol", "FreeSurfer's segmentations on the T1w"),
        ("freesurfer", "mris_convert", "the surfaces as GIFTI files"),
        ("freesurfer", "mris_expand", "the surface in the middle of the cortex"),
        ("workbench", "wb_command", "the cortical ribbon and fsLR"),
        *(t2w if second else ()),
    ]


def _workbench(settings: Settings) -> tuple[dict[str, Any], Tool]:
    """The words every function of ``larmorx.workbench`` takes, and the program's record."""
    implementation, tool = port("workbench", "wb_command", settings)
    words = {
        **settings.tool,
        "implementation": implementation,
        "provenance": settings.reproduce,  # PIPE-106
    }
    return words, tool


# ------------------------------------------------------------------------------------------------
# 2. FreeSurfer's head and the T1w


@dataclass(frozen=True)
class HeadWay:
    """The rigid way between FreeSurfer's head and the T1w reference, as ITK's text files: ``to_t1w`` moves images from
    FreeSurfer's space to the T1w's, ``from_t1w`` back."""

    to_t1w: Path
    from_t1w: Path
    tools: tuple[Tool, ...] = ()


@stage("fsway", version=1)
def register_reconstruction(head: Path, t1w: Path, *, out_dir: Path, settings: Settings) -> HeadWay:
    """FreeSurfer's ``mri_robust_register --satit --iscale``. ``head``: its ``T1.mgz``; ``t1w``: the reference ``recon-all``
    was given."""
    from larmorx import freesurfer
    from larmorx.transforms._linalg import inv
    from larmorx.transforms.chain import _itk_linear_text

    out = Path(out_dir)
    implementation, tool = port("freesurfer", "mri_robust_register", settings)
    found = out / "way.lta"
    with freesurfer_variables(settings):
        freesurfer.mri_robust_register(
            head, t1w, found, satit=True, iscale=True, implementation=implementation, **settings.tool
        )  # fmt: skip
    way = _lta.read_way(found)
    files = [(way, out / "to_t1w.txt"), (inv(way), out / "from_t1w.txt")]
    for matrix, path in files:
        path.write_text(_itk_linear_text(matrix), encoding="utf-8", newline="\n")
    found.unlink()
    return HeadWay(files[0][1], files[1][1], (tool,))


def _way(path: Path) -> np.ndarray:
    from larmorx.transforms.chain import Affine, load_itk_linear

    found = load_itk_linear(path)
    assert isinstance(found, Affine)
    return np.asarray(found.matrix, dtype=np.float64)


# ------------------------------------------------------------------------------------------------
# 3. The brain mask; 4. the segmentations


def _on_t1w(
    segmentation: Path, head: Path, t1w: Path, to_t1w: Path, path: Path, settings: Settings
) -> Tool:
    """``mri_vol2vol --interp nearest``: a segmentation of FreeSurfer's on the T1w's grid."""
    from larmorx import freesurfer

    implementation, tool = port("freesurfer", "mri_vol2vol", settings)
    way = path.with_name(f"{path.name.partition('.')[0]}.lta")
    _lta.write_way(_way(to_t1w), way, moving=head, target=t1w)
    with freesurfer_variables(settings):
        freesurfer.mri_vol2vol(
            segmentation, t1w, path, lta=way, interp="nearest", implementation=implementation, **settings.tool
        )  # fmt: skip
    way.unlink()
    return tool


@stage("fssegs", version=1)
def segmentation_on_t1w(
    segmentation: Path,
    head: Path,
    t1w: Path,
    to_t1w: Path,
    *,
    out_dir: Path,
    settings: Settings,
) -> Path:
    """A segmentation of FreeSurfer's (``aseg.mgz``, ``aparc+aseg.mgz``) on the T1w's grid, its labels as they are.
    ``head``: FreeSurfer's ``T1.mgz``."""
    path = Path(out_dir) / "segmentation.nii.gz"
    _on_t1w(segmentation, head, t1w, to_t1w, path, settings)
    return path


@dataclass(frozen=True)
class BrainMask:
    """``mask``: the refined brain mask (uint8); ``brain``: the T1w inside it."""

    mask: Path
    brain: Path
    tools: tuple[Tool, ...] = ()


@stage("brainmask", version=1)
def refine_brain_mask(
    t1w: Path,
    labels: Path,
    segmentation: Path,
    head: Path,
    to_t1w: Path,
    *,
    out_dir: Path,
    settings: Settings,
) -> BrainMask:
    """FreeSurfer's brain (its ``aseg``) with its folds and holes closed, grown by the voxels around it that Atropos took
    for grey matter or that are as bright as the grey matter near them. ``labels``: Atropos' (2 is grey matter)."""
    from larmorx import fsl

    out = Path(out_dir)
    resampled = out / "aseg.nii.gz"
    tool = _on_t1w(segmentation, head, t1w, to_t1w, resampled, settings)
    image = read(t1w)
    grown = _grown(
        np.asarray(image.data, dtype=np.float32),
        np.asarray(read(resampled).data).astype(np.int16),
        np.asarray(read(labels).data).astype(np.int16),
        settings,
        Path(t1w).name,
    )
    resampled.unlink()
    mask = write_like(grown, image, out / "mask.nii.gz", dtype=np.uint8)
    implementation, maths = port("fsl", "fslmaths", settings)
    inside = fsl.apply_mask(t1w, mask, implementation=implementation, **settings.tool)
    brain = write_like(inside, image, out / "brain.nii.gz", dtype=np.float32)
    return BrainMask(mask, brain, (tool, maths))


def _grown(
    anatomy: np.ndarray, aseg: np.ndarray, labels: np.ndarray, settings: Settings, name: str
) -> np.ndarray:
    """niworkflows' ``grow_mask``."""
    from larmorx import ndimage, skimage

    ball, n = skimage.ball(4), settings.n_threads
    brain = ndimage.binary_dilation(aseg > 0, ball, n_threads=n)
    brain = ndimage.binary_erosion(brain, ball, border_value=1, n_threads=n)
    brain = ndimage.binary_fill_holes(brain, ball, n_threads=n)
    rim = np.argwhere(ndimage.binary_dilation(brain, ball, n_threads=n) & ~brain)
    grey = np.where((aseg == 3) | (aseg == 42), anatomy, np.float32(0))
    at = tuple(rim.T)
    taken = labels[at] == 2
    half, beside = 7, 0
    for i in np.flatnonzero(~taken):
        start, end = rim[i] - half, rim[i] + half
        if (start < 0).any():
            beside += 1
            if settings.reproduce:
                continue
            start = np.maximum(start, 0)
        window = grey[start[0] : end[0], start[1] : end[1], start[2] : end[2]]
        window = window[window > 0]
        if window.size:
            spread = max(window.std(), 1.0e-5)
            taken[i] = abs(anatomy[tuple(rim[i])] - window.mean()) / spread < 2.0
    if beside:
        detail = f"{name}: {beside} voxels of the brain mask's rim lie within {half} voxels of the image's border: "
        detail += "never taken in" if settings.reproduce else "judged like the others"
        _defects.warn([("PIPE-107", "niworkflows grow_mask", settings.upstream_defects, detail)])
    grown = brain.copy()
    grown[at] = taken
    grown = ndimage.binary_erosion(grown, ball, border_value=1, n_threads=n)
    return ndimage.binary_dilation(grown, ball, n_threads=n).astype(np.uint8)


# ------------------------------------------------------------------------------------------------
# 5. The surfaces as GIFTI files


@dataclass(frozen=True)
class Surfaces:
    """The surfaces in the T1w's space (``white``: below the cortex, ``pial``: above it, ``midthickness``: in its middle,
    ``inflated``), the spheres (``sphere``, and ``registration``: laid on fsaverage's folds), and the measures on their
    vertices (``thickness``, ``sulc``: the folds' depth, ``curvature``)."""

    white: Pair
    pial: Pair
    midthickness: Pair
    inflated: Pair
    sphere: Pair
    registration: Pair
    thickness: Pair
    sulc: Pair
    curvature: Pair
    tools: tuple[Tool, ...] = ()


@stage("surfaces", version=1)
def native_surfaces(
    made: Reconstruction, to_t1w: Path, *, out_dir: Path, settings: Settings
) -> Surfaces:
    """The reconstruction's surfaces as GIFTI files (``mris_convert``), moved to the T1w's space. The middle surface is
    ``mris_expand -thickness`` by half, when the reconstruction does not hold it already."""
    out = Path(out_dir)
    way = _way(to_t1w)
    implementation, convert = port("freesurfer", "mris_convert", settings)
    tools: tuple[Tool, ...] = (convert,)

    def file(name: str, h: str, extension: str) -> Path:
        return out / f"{h}.{name}.{extension}"

    def converted(source: Path, name: str, h: str, *, anatomical: bool = True) -> Path:
        from larmorx import freesurfer

        path = file(name, h, "surf.gii")
        raw = out / f"{h}.{source.name.partition('.')[2]}.gii"
        with freesurfer_variables(settings):
            freesurfer.mris_convert(
                source, raw, to_scanner=anatomical, implementation=implementation, **settings.tool
            )
        _placed(raw, path, way if anatomical else None, source, settings)
        raw.unlink()
        return path

    def measured(source: Path, name: str, h: str) -> Path:
        from larmorx import freesurfer

        path = file(name, h, "shape.gii")
        with freesurfer_variables(settings):
            freesurfer.mris_convert(
                made[f"surf/{h}.white"], path, overlays=[source], implementation=implementation, **settings.tool
            )  # fmt: skip
        if not settings.reproduce:
            gifti = _gifti.read(path)
            _clean(gifti, source)
            _gifti.write(gifti, path)
        return path

    def both(function: Any, name: str, source: str, **more: Any) -> Pair:
        left, right = (function(p, name, h, **more) for p, (_, h) in zip(made.pair(f"surf/{source}"), HEMISPHERES, strict=True))  # fmt: skip
        return left, right

    detail = "what FreeSurfer's programs write about the computer they run on is "
    detail += (
        "kept in the surfaces' files" if settings.reproduce else "taken out of the surfaces' files"
    )
    name = "sMRIPrep init_gifti_surfaces_wf"
    _defects.warn([("PIPE-106", name, settings.upstream_defects, detail)])
    middle = []
    for _, h in HEMISPHERES:
        there = made.files.get(f"surf/{h}.midthickness") or made.files.get(f"surf/{h}.graymid")
        if there is None:
            there, expand = _middle(made, h, out, settings)
            tools = (convert, expand)
        middle.append(converted(there, "midthickness", h))
        if there.parent == out:
            there.unlink()
    return Surfaces(
        white=both(converted, "white", "white"),
        pial=both(converted, "pial", "pial"),
        midthickness=(middle[0], middle[1]),
        inflated=both(converted, "inflated", "inflated"),
        sphere=both(converted, "sphere", "sphere", anatomical=False),
        registration=both(converted, "registration", "sphere.reg", anatomical=False),
        thickness=both(measured, "thickness", "thickness"),
        sulc=both(measured, "sulc", "sulc"),
        curvature=both(measured, "curvature", "curv"),
        tools=tools,
    )


def _middle(made: Reconstruction, h: str, out: Path, settings: Settings) -> tuple[Path, Tool]:
    """The surface halfway through the cortex, by FreeSurfer's ``mris_expand``. (With ``"reproduce"`` the program reads its
    icosahedron from an installed FreeSurfer, ``FREESURFER_HOME``, as FreeSurfer's does.)"""
    from larmorx import freesurfer

    implementation, tool = port("freesurfer", "mris_expand", settings)
    # the program looks for the other files beside the surface it is given
    beside = out / "expand"
    beside.mkdir(exist_ok=True)
    for name in ("white", "pial", "thickness", "sphere"):
        shutil.copyfile(made[f"surf/{h}.{name}"], beside / f"{h}.{name}")
    path = out / f"{h}.midthickness"
    with freesurfer_variables(settings):
        freesurfer.mris_expand(
            beside / f"{h}.white", 0.5, path, thickness=True,
            thickness_name=os.fspath(beside / f"{h}.thickness"), pial_name=os.fspath(beside / f"{h}.pial"),
            implementation=implementation, **settings.tool,
        )  # fmt: skip
    shutil.rmtree(beside)
    return path, tool


def _placed(
    raw: Path, path: Path, way: np.ndarray | None, source: Path, settings: Settings
) -> None:
    """sMRIPrep's ``normalize_surfs``: the points moved by ``way``, and the metadata made to fit: the volume's axes
    FreeSurfer writes are taken out (its programs would apply them a second time), and names of kinds corrected."""
    from larmorx.transforms._linalg import affine_points, inv

    gifti = _gifti.read(raw)
    points = gifti.of("POINTSET")
    if way is not None and not np.allclose(way, np.eye(4)):
        points.data = affine_points(inv(way), points.data, n_threads=settings.n_threads)
    meta = points.metadata
    if "midthickness" in path.name:
        meta.setdefault("AnatomicalStructureSecondary", "MidThickness")
        meta.setdefault("GeometricType", "Anatomical")
    if meta.get("GeometricType") == "Sphere":
        meta["GeometricType"] = "Spherical"
    else:
        for axis in "XYZC":
            for along in "RAS":
                meta.pop(f"VolGeom{axis}_{along}", None)
    if not settings.reproduce:
        _clean(gifti, source)
    _gifti.write(gifti, path)


#: What a program writes about the computer it runs on, or that changes from one run to the next.
_PRIVATE = ("UserName", "Date", "WorkingDirectory", "ProgramProvenance", "Provenance", "ParentProvenance", "UniqueID")  # fmt: skip


def _clean(gifti: _gifti.Gifti, source: Path) -> None:
    """The metadata without the computer's names (PIPE-106): file names stay, from the participant's
    FreeSurfer folder on."""
    own = f"{source.parent.name}/{source.name}"
    for entries in (gifti.metadata, *(a.metadata for a in gifti.arrays)):
        for name in [n for n in entries if n in _PRIVATE or "TAG_CMDLINE" in n]:
            del entries[name]
        for name in ("Name", "VolGeomFname"):
            # (a path of another computer's, perhaps of another system's: a reconstruction may have been moved)
            parts = re.split(r"[\\/]", entries.get(name, ""))
            if len(parts) > 2:
                entries[name] = own if name == "Name" else "/".join(parts[-2:])


# ------------------------------------------------------------------------------------------------
# 6. The ribbon and the cortex' vertices


@stage("ribbon", version=1)
def cortical_ribbon(
    t1w: Path, white: Pair, pial: Pair, *, out_dir: Path, settings: Settings
) -> Path:
    """The voxels of the T1w outside the white matter's surface and inside the pial one: how far each voxel lies from a
    surface, and on which side, is Workbench's ``-create-signed-distance-volume``."""
    from larmorx import workbench

    words, _ = _workbench(settings)
    words.pop("provenance")
    image = read(t1w)
    inside = np.zeros(image.shape, dtype=bool)
    for below, above in zip(white, pial, strict=True):
        outside_white, inside_pial = (
            np.asarray(workbench.create_signed_distance_volume(s, t1w, **words).distance.data)
            for s in (below, above)
        )
        inside |= (outside_white > 0) & (inside_pial < 0)
    return write_like(inside, image, Path(out_dir) / "ribbon.nii.gz", dtype=np.uint8)


def _measure(path: Path, letter: str, name: str, how: str) -> Any:
    """sMRIPrep's ``MetricMath`` on a file of one measure: as :class:`larmorx.workbench.Metric`."""
    from larmorx.workbench import Metric

    values = _gifti.read(path).arrays[0].data
    values = {"invert": -values, "abs": np.abs(values), "bin": (values > 0).astype(np.float32)}[how]
    structure = {"L": "CortexLeft", "R": "CortexRight"}[letter]
    return Metric(values, (name,), structure)


@stage("cortex", version=1)
def cortex_masks(midthickness: Pair, thickness: Pair, *, out_dir: Path, settings: Settings) -> Pair:
    """The vertices with a thickness, their holes filled and their islands removed: the cortex, without the
    middle wall."""
    from larmorx import workbench

    words, _ = _workbench(settings)
    made = []
    for surface, source, (letter, h) in zip(midthickness, thickness, HEMISPHERES, strict=True):
        thick = _measure(source, letter, f"sub-XYZ_{letter}_roi", "abs")
        roi = workbench.Metric((thick.data > 0).astype(np.float32), thick.names, thick.structure)
        filled = workbench.metric_fill_holes(surface, roi, **words)
        path = Path(out_dir) / f"{h}.cortex.label.gii"
        workbench.metric_remove_islands(surface, filled, out=path, **words)
        _finish(path, settings)
        made.append(path)
    return made[0], made[1]


def _finish(path: Path, settings: Settings) -> None:
    """A file of Workbench's without the computer's names (PIPE-106)."""
    if settings.reproduce:
        return
    gifti = _gifti.read(path)
    _clean(gifti, path)
    _gifti.write(gifti, path)


# ------------------------------------------------------------------------------------------------
# 7. The way to fsLR; 8. surfaces and measures there


@stage("fslrway", version=1)
def register_to_fslr(
    registration: Pair, template: FsLR, *, out_dir: Path, settings: Settings
) -> Pair:
    """The sphere laid on fsaverage's folds, taken on to fsLR's sphere by the atlas' own way between the two
    (``wb_command -surface-sphere-project-unproject``)."""
    from larmorx import workbench

    words, _ = _workbench(settings)
    made = []
    for i, (_, h) in enumerate(HEMISPHERES):
        path = Path(out_dir) / f"{h}.fslr.surf.gii"
        workbench.surface_sphere_project_unproject(
            registration[i], template.fsaverage[i], template.fsaverage_on_fslr[i], out=path, **words
        )
        _finish(path, settings)
        made.append(path)
    return made[0], made[1]


@dataclass(frozen=True)
class FoldsWay:
    """The participant's ``sphere`` on fsLR, laid there by its folds, and of each hemisphere what tells whether it is laid well.
    ``agreement``: the correlation of its folds' depth with the average's. ``ambiguity``: how little the place stands out.
    ``area``, ``shape``: how much the triangles' areas and shapes changed (the logarithm to base 2, the mean; 1: doubled or
    halved). ``moved``: how far the vertices lie from where FreeSurfer's registration puts them (mm on a sphere of 100 mm, the
    mean). ``kept``: the folds found no clear place, so the sphere is FreeSurfer's, and the numbers are those of the one turned
    away."""

    sphere: Pair
    agreement: tuple[float, float]
    ambiguity: tuple[float, float]
    area: tuple[float, float]
    shape: tuple[float, float]
    moved: tuple[float, float]
    kept: tuple[bool, bool]
    tools: tuple[Tool, ...] = ()


#: Above this ambiguity a cortex may have been laid on the wrong folds (docs/api/surface-register.md).
AMBIGUOUS = 0.75


@stage("folds", version=1)
def refine_by_folds(
    sphere: Pair,
    sulc: Pair,
    before: Pair,
    template: FsLR,
    *,
    distortion: Literal["gentle", "moderate"] = "gentle",
    lesion: Path | None = None,
    white: Pair | None = None,
    pial: Pair | None = None,
    out_dir: Path,
    settings: Settings,
) -> FoldsWay:
    """The participant's cortex laid on fsLR by the folds alone: larmorx's own registration (:func:`larmorx.surface.register`), in
    the place where fMRIPrep runs MSM. ``sphere``: before any registration; ``sulc``: the folds' depth, FreeSurfer's;
    ``before``: :func:`register_to_fslr`'s, which stands where the folds find no clear place. ``distortion``: how much it may
    stretch: ``"gentle"``, about as much as MSM, or ``"moderate"``, about half of FreeSurfer's registration.
    ``lesion``: a mask on the T1w's grid: what the folds say there counts nothing (with ``white`` and ``pial``, which say where
    the cortex is)."""
    from larmorx import surface

    if template.fine is None or template.folds is None:
        raise ValueError("the way refined by the folds needs fsLR's fine sphere and its folds")
    files, found = [], []
    for i, (_, h) in enumerate(HEMISPHERES):
        weight = None
        if lesion is not None:
            assert white is not None and pial is not None
            weight = surface.lesion_weight(lesion, white[i], pial[i], n_threads=settings.n_threads)
        done = surface.register(
            sphere[i], sulc[i], template.fine[i], template.folds[i],
            invert=True, distortion=distortion, weight=weight, n_threads=settings.n_threads,
        )  # fmt: skip
        path = Path(out_dir) / f"{h}.folds.surf.gii"
        if done.ambiguity > AMBIGUOUS:
            shutil.copyfile(before[i], path)
        else:
            done.sphere.save_sphere(path)
        files.append(path)
        found.append(done)
    left, right = found

    def both(value: Any) -> Any:
        return value(left), value(right)

    return FoldsWay(
        (files[0], files[1]),
        agreement=both(lambda d: d.agreement[0]),
        ambiguity=both(lambda d: d.ambiguity),
        area=both(lambda d: d.area_mean),
        shape=both(lambda d: d.shape_mean),
        moved=tuple(_apart(d.sphere.points, p) for d, p in zip(found, before, strict=True)),  # type: ignore[arg-type]
        kept=both(lambda d: d.ambiguity > AMBIGUOUS),
        tools=own("lx.surface.register"),
    )


def _tell(folds: FoldsWay) -> None:
    """How well it went, in the run's messages (also when the stage's result is one from before)."""
    _LOGGER.info(
        "fsLR: the folds agree with the average's at %.2f and %.2f; %.1f and %.1f mm from FreeSurfer's registration",
        *folds.agreement, *folds.moved,
    )  # fmt: skip
    for side, kept in zip(("left", "right"), folds.kept, strict=True):
        if kept:
            _LOGGER.warning(
                "the %s hemisphere's folds find no clear place on fsLR: FreeSurfer's registration stands", side
            )  # fmt: skip


def _apart(points: np.ndarray, other: Path) -> float:
    """How far two spheres' points lie from each other on the sphere (mm, radius 100; the mean)."""
    a, b = (np.asarray(p, dtype=np.float64) for p in (points, _gifti.read(other).of("POINTSET").data))  # fmt: skip
    a, b = (p / np.linalg.norm(p, axis=1, keepdims=True) for p in (a, b))
    return float(200 * np.arcsin(np.minimum(np.linalg.norm(a - b, axis=1) / 2, 1)).mean())


@dataclass(frozen=True)
class FsLRSurfaces:
    """The participant's surfaces with fsLR's vertices."""

    white: Pair
    pial: Pair
    midthickness: Pair
    tools: tuple[Tool, ...] = ()


@stage("fslrsurf", version=1)
def surfaces_on_fslr(
    white: Pair,
    pial: Pair,
    midthickness: Pair,
    sphere: Pair,
    template: FsLR,
    *,
    out_dir: Path,
    settings: Settings,
) -> FsLRSurfaces:
    """``sphere``: the participant's, on fsLR."""
    from larmorx import workbench

    words, tool = _workbench(settings)
    made: dict[str, Pair] = {}
    for name, pair in (("white", white), ("pial", pial), ("midthickness", midthickness)):
        files = []
        for i, (_, h) in enumerate(HEMISPHERES):
            path = Path(out_dir) / f"{h}.{name}.surf.gii"
            workbench.surface_resample(
                pair[i], sphere[i], template.sphere[i], "BARYCENTRIC", out=path, **words
            )
            _finish(path, settings)
            files.append(path)
        made[name] = (files[0], files[1])
    return FsLRSurfaces(**made, tools=(tool,))


@dataclass(frozen=True)
class CortexMaps:
    """Curvature, the folds' depth and thickness on fsLR's cortex, each a CIFTI file of one map (HCP's signs: a
    fold's crown is positive). ``density``, ``grayordinates``: fsLR's and the file's (``"32k"``, ``"91k"``)."""

    curvature: Path
    sulc: Path
    thickness: Path
    description: Mapping[str, Any]
    density: str
    grayordinates: str
    tools: tuple[Tool, ...] = ()


@stage("fslrmaps", version=1)
def maps_on_fslr(
    surfaces: Surfaces,
    cortex: Pair,
    sphere: Pair,
    on_fslr: Pair,
    template: FsLR,
    *,
    subject: str,
    out_dir: Path,
    settings: Settings,
) -> CortexMaps:
    """``cortex``: the vertices that are cortex; ``sphere``: the participant's, on fsLR; ``on_fslr``: the middle surface
    with fsLR's vertices, whose areas weigh the resampling; ``subject``: the maps' name."""
    from larmorx import workbench

    words, tool = _workbench(settings)
    parts = cortex_rows(template)
    about = _described(template)
    made = {}
    for field_name, name, how in (
        ("curvature", "curv", "invert"),
        ("sulc", "sulc", "invert"),
        ("thickness", "thickness", "abs"),
    ):
        rows = []
        for i, (letter, _) in enumerate(HEMISPHERES):
            source = getattr(surfaces, field_name)[i]
            metric = _measure(source, letter, f"{subject}_{letter}_{name}", how)
            middle = surfaces.midthickness[i]
            if name != "sulc":
                metric = workbench.metric_dilate(metric, middle, 10, "nearest", **words)
            moved = workbench.metric_resample(
                metric, sphere[i], template.sphere[i], "ADAP_BARY_AREA",
                area_surfs=(middle, on_fslr[i]), current_roi=cortex[i], **words,
            )  # fmt: skip
            rows.append(moved.data[parts[i].vertices, 0])
        table = np.concatenate(rows)[None]
        made[field_name] = _cifti.write_maps(
            Path(out_dir) / f"{name}.dscalar.nii", table, parts, [name], about
        )
    return CortexMaps(
        **made,
        description=about,
        density=template.density,
        grayordinates=template.name,
        tools=(tool,),
    )


def cortex_rows(template: FsLR) -> tuple[_cifti.Cortex, _cifti.Cortex]:
    """The vertices of fsLR that a CIFTI file holds: those not on the middle wall."""
    left, right = (
        _cifti.Cortex(f"CIFTI_STRUCTURE_CORTEX_{side}", np.flatnonzero(values), len(values))
        for side, values in zip(
            ("LEFT", "RIGHT"), (_gifti.read(p).arrays[0].data for p in template.cortex), strict=True
        )
    )
    return left, right


_TEMPLATES = "https://templateflow.s3.amazonaws.com"


def _described(template: FsLR) -> dict[str, Any]:
    """What the maps' JSON file says."""
    surface = f"{_TEMPLATES}/tpl-fsLR/tpl-fsLR_den-{template.density}_hemi-%s_midthickness.surf.gii"
    return {
        "Density": f"{template.grayordinates} grayordinates corresponding to all of the grey matter sampled at a "
        f"{template.voxel} average vertex spacing on the surface",
        "SpatialReference": {
            "CIFTI_STRUCTURE_CORTEX_LEFT": surface % "L",
            "CIFTI_STRUCTURE_CORTEX_RIGHT": surface % "R",
        },
    }


# ------------------------------------------------------------------------------------------------
# 9. The T2w image


@dataclass(frozen=True)
class SecondContrast:
    """The T2w ``image`` on the T1w's grid, and the raw images (``sources``) it was made from."""

    image: Path
    sources: tuple[Path, ...] = field(metadata={"not_in_key": True})
    tools: tuple[Tool, ...] = ()


@stage("t2w", version=1)
def second_contrast(
    reference: Path,
    made: Reconstruction,
    to_t1w: Path,
    t1w: Path,
    sources: tuple[Path, ...],
    *,
    out_dir: Path,
    settings: Settings,
) -> SecondContrast:
    """sMRIPrep's stage 7: ``reference``, the participant's T2w image or the average of several, registered to the cortex' surface
    (``bbregister --t2 --init-coreg``) and interpolated once on the grid of the ``t1w`` (Lanczos)."""
    from larmorx import ants, freesurfer
    from larmorx.transforms._linalg import matmul
    from larmorx.transforms.chain import _itk_linear_text

    out = Path(out_dir)
    implementation, tool = port("freesurfer", "bbregister", settings)
    found = out / "bbregister.lta"
    with freesurfer_variables(settings, made.folder.parent):
        freesurfer.bbregister(
            reference, made.folder.name, found, t2=True, init_coreg=True, dof6=True, gm_proj_abs=2, wm_proj_abs=1, nolog=True,
            subjects_dir=made.folder.parent, implementation=implementation, **settings.tool,
        )  # fmt: skip
    way, head = _lta.read_way(found), _way(to_t1w)
    whole, theirs = matmul(way, head), matmul(head, way)
    corners = np.array([[x, y, z, 1.0] for x in (-80, 80) for y in (-110, 80) for z in (-60, 90)])
    apart = float(np.linalg.norm((corners @ (whole - theirs).T)[:, :3], axis=1).max())
    if apart > 0:
        detail = "the way from FreeSurfer's space to the T1w's is multiplied on the wrong side of the way to it: "
        detail += f"{apart:.3g} mm on the head's outside" if settings.reproduce else f"on its own here ({apart:.3g} mm on the head's outside)"  # fmt: skip
        _defects.warn([("PIPE-114", "sMRIPrep init_anat_fit_wf", settings.upstream_defects, detail)])  # fmt: skip
    path = out / "to_t1w.txt"
    path.write_text(_itk_linear_text(theirs if settings.reproduce else whole), encoding="utf-8", newline="\n")  # fmt: skip
    laid = ants.apply_transforms(
        reference, t1w, path, interpolation="LanczosWindowedSinc", precision="float32", **settings.tool
    )  # fmt: skip
    image = write_like(np.asarray(laid.data, dtype=np.float32), read(t1w), out / "t2w.nii.gz", n_threads=settings.n_threads)  # fmt: skip
    for f in out.iterdir():
        if f not in (path, image):
            shutil.rmtree(f) if f.is_dir() else f.unlink()
    return SecondContrast(image, tuple(sources), (tool, *own("antsApplyTransforms")))


# ------------------------------------------------------------------------------------------------
# Everything, in order


@dataclass(frozen=True)
class Cortex:
    """What the surface part gives. ``made``: FreeSurfer's folder; ``way``: between its head and the T1w; ``aseg``,
    ``aparc``: its segmentations on the T1w's grid; ``surfaces``; ``ribbon``: the cortex' voxels; ``vertices``: the cortex'
    vertices; ``sphere``: the participant's, on fsLR, by FreeSurfer's registration; ``folds``: the same refined by the folds
    (``None``: not asked for); for CIFTI files, the surfaces and maps there."""

    made: Reconstruction
    way: HeadWay
    aseg: Path
    aparc: Path
    surfaces: Surfaces
    ribbon: Path
    vertices: Pair
    sphere: Pair
    folds: FoldsWay | None = None
    on_fslr: FsLRSurfaces | None = None
    maps: CortexMaps | None = None
    #: What made the ribbon, the cortex' vertices and the sphere on fsLR.
    tools: tuple[Tool, ...] = ()
    #: The sphere on fsLR as an earlier run refined it by the folds (:mod:`.precomputed`).
    refined: Pair | None = None

    @property
    def to_fslr(self) -> Pair:
        """The sphere that leads to fsLR: the refined one when there is one."""
        if self.refined is not None:
            return self.refined
        return self.sphere if self.folds is None else self.folds.sphere


def fit_cortex(
    made: Reconstruction,
    way: HeadWay,
    t1w: Path,
    template: FsLR,
    work: Work,
    settings: Settings,
    *,
    lesion: Path | None = None,
    distortion: Literal["gentle", "moderate"] = "gentle",
    cifti: bool = False,
    refined: Pair | None = None,
) -> Cortex:
    """Stages 4 to 8. ``way`` is :func:`register_reconstruction`'s; ``t1w``: the T1w without its bias field; ``lesion``: a
    mask on its grid; ``cifti``: surfaces and maps on fsLR too. The way to fsLR is refined by the folds when ``template``
    holds the average's, with this ``distortion`` (:func:`refine_by_folds`); ``refined``: the participant's sphere on fsLR as an earlier run
    refined it, taken instead."""
    head = made["mri/T1.mgz"]
    aseg, aparc = (
        work.run(segmentation_on_t1w, made[f"mri/{name}.mgz"], head, t1w, way.to_t1w, settings=settings)
        for name in ("aseg", "aparc+aseg")
    )  # fmt: skip
    native = work.run(native_surfaces, made, way.to_t1w, settings=settings)
    ribbon = work.run(cortical_ribbon, t1w, native.white, native.pial, settings=settings)
    vertices = work.run(cortex_masks, native.midthickness, native.thickness, settings=settings)
    sphere = work.run(register_to_fslr, native.registration, template, settings=settings)
    folds = None
    if refined is not None:
        for one, own in zip(refined, native.sphere, strict=True):
            count, wanted = (len(_gifti.read(p).arrays[0].data) for p in (one, own))
            if count != wanted:
                raise ValueError(f"{one.name} has {count:,} vertices and the reconstruction {wanted:,}: it is another one's")  # fmt: skip
    if template.folds is not None and refined is None:
        hidden = {} if lesion is None else {"lesion": lesion, "white": native.white, "pial": native.pial}  # fmt: skip
        folds = work.run(
            refine_by_folds, native.sphere, native.sulc, sphere, template, distortion=distortion, **hidden, settings=settings
        )  # fmt: skip
        _tell(folds)
    tools = (_workbench(settings)[1],)
    done = Cortex(
        made,
        way,
        aseg,
        aparc,
        native,
        ribbon,
        vertices,
        sphere,
        folds,
        tools=tools,
        refined=refined,
    )
    if not cifti:
        return done
    there = work.run(
        surfaces_on_fslr, native.white, native.pial, native.midthickness, done.to_fslr, template,
        settings=settings,
    )  # fmt: skip
    maps = work.run(
        maps_on_fslr, native, vertices, done.to_fslr, there.midthickness, template,
        subject=made.folder.name, settings=settings,
    )  # fmt: skip
    return replace(done, on_fslr=there, maps=maps)
