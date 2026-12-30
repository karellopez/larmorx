# SPDX-License-Identifier: Apache-2.0
"""The anatomy of a participant: one T1w reference, its brain, its tissues and its way to the
templates; with FreeSurfer's reconstruction the cortex too (:mod:`.surfaces`; docs/larmorprepx/design.md).

:func:`fit_anatomy` calls the stages in order; each can be called alone:

1. :func:`anatomical_reference`: every T1w denoised and put on one grid, averaged when there are
   several, its header checked.
2. :func:`.brain.extract_brain` (or :func:`.brain.mask_stripped_brain`).
3. :func:`segment_tissues`: grey matter, white matter and cerebrospinal fluid.
4. :func:`normalize`: the nonlinear registration to each template.

:func:`standard_volumes` then puts the results in an output space.

Ported from sMRIPrep 0.19.2, fMRIPrep 25.2.6's (Apache-2.0, the NiPreps developers):
``workflows/anatomical.py`` (``init_anat_fit_wf`` without FreeSurfer, ``init_anat_template_wf``),
``workflows/fit/registration.py``, ``workflows/outputs.py`` (``init_ds_anat_volumes_wf``),
``utils/misc.py`` (``apply_lut``); and niworkflows 1.15.4's ``interfaces/norm.py``
(``SpatialNormalization``, ``mask``, ``create_cfm``), the same in 1.15.2.

Corrected by default (``upstream_defects="reproduce"`` gives fMRIPrep's result):

- PIPE-91: a lesion mask is subtracted from a mask of ones in the lesion mask's own type. In an
  unsigned type a lesion marked with any value above 1 (255, or a label) wraps to a large
  number, and the registration then *uses* the lesion it was told to leave out. Here every
  voxel that is not 0 is lesion.
- PIPE-95: several T1w images are averaged as ``mri_robust_template`` registered them, unseen: an
  image it turned away from the others spoils the reference and everything after it. Here an image that
  agrees clearly less with the first one after its registration than where the scanner put it stays
  where the scanner put it.
"""

from __future__ import annotations

import os
import shutil
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field, replace
from pathlib import Path
from typing import Literal

import numpy as np

from larmorx import _defects, _nipype, ants, fsl
from larmorx.image import Image
from larmorx.io import save_nibabel
from larmorx.pipelines.larmorprepx._images import data_path, read, write_like
from larmorx.pipelines.larmorprepx.brain import (
    Brain,
    extract_brain,
    is_skull_stripped,
    mask_stripped_brain,
)
from larmorx.pipelines.larmorprepx.conform import conform, template_dimensions
from larmorx.pipelines.larmorprepx.precomputed import Found, take
from larmorx.pipelines.larmorprepx.reconall import ToMake, contrast, obtain
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.surfaces import (
    Cortex,
    HeadWay,
    Reconstruction,
    SecondContrast,
    fit_cortex,
    refine_brain_mask,
    register_reconstruction,
    second_contrast,
)
from larmorx.pipelines.larmorprepx.templates import FsLR, Space, TemplateHead, Templates
from larmorx.pipelines.larmorprepx.tools import Tool, check, own, port, whole_names
from larmorx.pipelines.larmorprepx.work import Work, stage

__all__ = [
    "Anatomy",
    "Normalization",
    "NormalizationError",
    "Reference",
    "StandardVolumes",
    "Tissues",
    "anatomical_reference",
    "astray",
    "fit_anatomy",
    "given_reference",
    "memory",
    "normalize",
    "programs",
    "segment_tissues",
    "standard_volumes",
]


# ------------------------------------------------------------------------------------------------
# 1. The reference


@dataclass(frozen=True)
class Reference:
    """The participant's T1w reference (``image``): the images it was made from (``sources``),
    each one's rigid transform to it (``transforms``, ITK text files; empty for one image, which
    is not moved), the images left out for their large voxels, its grid, and what was wrong with
    its header (``None``: nothing)."""

    image: Path
    sources: tuple[Path, ...]
    transforms: tuple[Path, ...]
    dropped: tuple[Path, ...]
    zooms: tuple[float, float, float]
    shape: tuple[int, int, int]
    header_note: str | None
    tools: tuple[Tool, ...] = ()


@stage("reference", version=2)
def anatomical_reference(
    images: Sequence[Path], *, longitudinal: bool = False, out_dir: Path, settings: Settings
) -> Reference:
    """sMRIPrep's ``init_anat_template_wf`` and ``anat_validate``. ``longitudinal``: the average
    of several images favours none of them (else it stays on the first one's position)."""
    from larmorx.niworkflows import validate_image

    out = Path(out_dir)
    grid = template_dimensions(images)
    conformed = []
    for i, image in enumerate(grid.images, 1):
        denoised = _denoised(image, out / f"denoised{i}.nii.gz", settings)
        conformed.append(conform(denoised, grid, out / f"conformed{i}.nii.gz", settings))
    transforms: tuple[Path, ...] = ()
    average = conformed[0]
    tools = own("DenoiseImage")
    if len(conformed) > 1:
        names = [p.name for p in grid.images]
        average, transforms, tool = _average(conformed, longitudinal, out, settings, names)
        tools += (*own("N4BiasFieldCorrection"), tool)
    checked = validate_image(
        average,
        out_dir=out,
        upstream_defects=settings.upstream_defects,
        n_threads=settings.n_threads,
    )
    (out / "report.html").unlink()
    result = Path(checked.out_file).replace(out / "reference.nii.gz")
    for f in out.glob("denoised*.nii*"):
        f.unlink()
    for f in out.glob("conformed*.nii.gz"):
        f.unlink()
    return Reference(
        image=result,
        sources=grid.images,
        transforms=transforms,
        dropped=grid.dropped,
        zooms=grid.zooms,
        shape=grid.shape,
        header_note=checked.warning,
        tools=tools,
    )


@stage("given", version=1)
def given_reference(
    t1w: Path, images: Sequence[Path], *, out_dir: Path, settings: Settings
) -> Reference:
    """A T1w whose bias field an earlier run took out (``--derivatives``), in the place of :func:`anatomical_reference`'s: its header
    checked as there. ``images``: the raw ones, by whose names the files are called."""
    from larmorx.niworkflows import validate_image

    out = Path(out_dir)
    checked = validate_image(
        t1w, out_dir=out, upstream_defects=settings.upstream_defects, n_threads=settings.n_threads
    )
    (out / "report.html").unlink()
    result = out / "reference.nii.gz"
    if (made := Path(checked.out_file)) != Path(t1w):
        made.replace(result)
    else:
        shutil.copyfile(t1w, result)
    image = read(result)
    assert image.header is not None
    x, y, z = (float(v) for v in image.header.pixdim[1:4])
    i, j, k = image.shape[:3]
    return Reference(result, tuple(images), (), (), (x, y, z), (i, j, k), checked.warning)


def _denoised(image: Path, path: Path, settings: Settings) -> Path:
    """``DenoiseImage -n Rician``: the image's own header kept (ANTs writes a new one, its
    orientation rounded again: about 5e-6 mm)."""
    if settings.reproduce:
        command = _nipype.denoise_image(
            cwd=path.parent, input_image=os.fspath(image), noise_model="Rician"
        )
        _nipype.run(whole_names(command), **settings.tool)
        made = Path(command.outputs["output_image"])  # compressed when the raw image is
        return made.replace(path if made.suffix == ".gz" else path.with_suffix(""))
    clean = ants.denoise_image(image, "Rician", **settings.tool).denoised
    return write_like(clean, read(image), path, n_threads=settings.n_threads)


def _average(
    images: Sequence[Path],
    longitudinal: bool,
    out: Path,
    settings: Settings,
    names: Sequence[str] = (),
) -> tuple[Path, tuple[Path, ...], Tool]:
    """Several images of one head, registered and averaged: a bias field of each removed first
    (the average of images with different fields has none that N4 could model), then
    FreeSurfer's ``mri_robust_template``. ``names``: the raw images', for the messages."""
    from larmorx.niworkflows.images import as_closest_canonical
    from larmorx.pipelines.larmorprepx.robust import average_in_place, robust_template
    from larmorx.transforms._linalg import inv
    from larmorx.transforms.chain import _itk_linear_text

    corrected = []
    for i, image in enumerate(images, 1):
        even = ants.n4_bias_field_correction(image, **settings.tool).corrected
        corrected.append(write_like(even, read(image), out / f"even{i}.nii.gz"))
    robust, matrices, tool = robust_template(
        corrected, out, unbiased=longitudinal, settings=settings
    )
    if away := astray(corrected, matrices, settings):
        those = ", ".join((names or [p.name for p in images])[i] for i in away)
        detail = f"{len(away)} of {len(images)} T1w images agree less with the first one after "
        detail += f"their registration to it than where the scanner put them ({those}): "
        if settings.reproduce:
            detail += "averaged all the same"
        else:
            detail += "left where the scanner put them"
            here = [i for i in range(len(images)) if i not in away]
            if longitudinal:  # the middle of all the images counted the astray ones
                together = [np.eye(4)]
                if len(here) > 1:
                    kept = [corrected[i] for i in here]
                    robust, together, _ = robust_template(
                        kept, out, unbiased=True, settings=settings
                    )
                else:
                    shutil.copyfile(corrected[here[0]], robust)
                for i, matrix in zip(here, together, strict=True):
                    matrices[i] = matrix
            for i in away:
                matrices[i] = matrices[0]
            robust = average_in_place(corrected, matrices, robust, settings)
        _defects.warn(
            [("PIPE-95", "sMRIPrep init_anat_template_wf", settings.upstream_defects, detail)]
        )
    average = out / "average.nii.gz"
    save_nibabel(as_closest_canonical(read(robust)), average, n_threads=settings.n_threads)
    transforms = []
    for i, matrix in enumerate(matrices, 1):
        # ITK's files hold the way back: from a point of the reference to one of the image
        path = out / f"to_reference{i}.txt"
        path.write_text(_itk_linear_text(inv(matrix)), encoding="utf-8", newline="\n")
        transforms.append(path)
    for f in (robust, *corrected):
        f.unlink()
    return average, tuple(transforms), tool


#: How much an image's correlation with the first one may fall by its registration to it.
#: Interpolation alone moves it by a few thousandths.
ASTRAY = 0.02


def astray(images: Sequence[Path], matrices: Sequence[np.ndarray], settings: Settings) -> list[int]:
    """The images that agree clearly less with the first one where their registration put them than
    where the scanner did: by the correlation of the voxels where the first is above its mean.
    ``matrices``: each one's to the reference, in scanner coordinates."""
    from larmorx.transforms._linalg import inv, matmul
    from larmorx.transforms.itk import ItkTransform

    first = np.asarray(read(images[0]).data, dtype=np.float64)
    head = first > first.mean()

    def agreement(image: Path, matrix: np.ndarray) -> float:
        """Of ``image`` moved by ``matrix``, a way from it to the first."""
        turn = np.diag([-1.0, -1.0, 1.0, 1.0])  # ITK's coordinates
        back = matmul(turn, matmul(inv(matrix), turn))
        back = ItkTransform(
            "AffineTransform_double_3_3", np.r_[back[:3, :3].ravel(), back[:3, 3]], np.zeros(3)
        )
        moved = ants.apply_transforms(image, images[0], [back], **settings.tool)
        values = np.asarray(moved.data, dtype=np.float64)
        return float(np.corrcoef(values[head], first[head])[0, 1])

    out = []
    for i, image in enumerate(images[1:], 1):
        registered = matmul(inv(matrices[0]), matrices[i])
        if agreement(image, registered) < agreement(image, np.eye(4)) - ASTRAY:
            out.append(i)
    return out


# ------------------------------------------------------------------------------------------------
# 3. The tissues


@dataclass(frozen=True)
class Tissues:
    """``segmentation``: 1 grey matter, 2 white matter, 3 cerebrospinal fluid (int16);
    ``gm``, ``wm``, ``csf``: each one's fraction of every voxel (float32)."""

    segmentation: Path
    gm: Path
    wm: Path
    csf: Path
    tools: tuple[Tool, ...] = ()

    @property
    def probabilities(self) -> tuple[Path, Path, Path]:
        return self.gm, self.wm, self.csf


@stage("tissues", version=1)
def segment_tissues(brain: Path, *, out_dir: Path, settings: Settings) -> Tissues:
    """FSL's ``fast -I 0 -N -p -g -S 1`` on the brain, already corrected for its bias field, with
    BIDS' order and labels (FAST's are 1 fluid, 2 grey, 3 white)."""
    implementation, tool = port("fsl", "fast", settings)
    found = fsl.fast(
        brain, bias_iterations=0, no_bias=True, implementation=implementation, **settings.tool
    )
    assert found.partial_volumes is not None and found.pve_segmentation is not None
    out, like = Path(out_dir), read(brain)
    bids_label = np.array([0, 3, 1, 2], dtype=np.int16)
    labels = bids_label[np.asarray(found.pve_segmentation.data).astype(int)]
    csf, gm, wm = found.partial_volumes
    n = settings.n_threads
    return Tissues(
        segmentation=write_like(labels, like, out / "segmentation.nii.gz", n_threads=n),
        gm=write_like(gm, like, out / "gm.nii.gz", n_threads=n),
        wm=write_like(wm, like, out / "wm.nii.gz", n_threads=n),
        csf=write_like(csf, like, out / "csf.nii.gz", n_threads=n),
        tools=(tool,),
    )


# ------------------------------------------------------------------------------------------------
# 4. The normalisation


class NormalizationError(RuntimeError):
    """No settings registered the head to the template."""


@dataclass(frozen=True)
class Normalization:
    """The way between the participant and a template (``space``): composite transforms for
    ``antsApplyTransforms`` (``to_template`` moves images to the template, ``from_template`` back)
    and the settings file that worked."""

    space: str
    to_template: Path
    from_template: Path
    registration_settings: str
    tools: tuple[Tool, ...] = ()


@stage("normalization", version=1)
def normalize(
    t1w: Path,
    mask: Path,
    template: TemplateHead,
    lesion: Path | None = None,
    *,
    out_dir: Path,
    settings: Settings,
) -> Normalization:
    """sMRIPrep's ``init_register_template_wf`` for one template: both heads cut to their brains,
    an affine start, then niworkflows' three settings files in turn until one works.

    ``lesion``: a mask (on the T1w's grid) of tissue the template has no counterpart for; the
    registration leaves it out."""
    out, run = Path(out_dir), settings.tool
    header = read(t1w)
    cut = ants.truncate_image_intensity(t1w, 0.01, 0.999, 256, **run)
    moving = _masked(Image(cut.data, header.affine, header.header), mask, out / "moving.nii")
    fixed = _masked(read(template.head), template.brain_mask, out / "fixed.nii")
    masks = {}
    if lesion is not None:
        everywhere = read(template.brain_mask)
        masks["fixed_image_masks"] = [
            os.fspath(
                write_like(np.ones(everywhere.shape, np.uint8), everywhere, out / "everywhere.nii")
            )
        ]
        masks["moving_image_masks"] = [
            os.fspath(_without_lesion(lesion, read(mask), out / "without_lesion.nii", settings))
        ]
    # fMRIPrep asks for 10 iterations; antsAffineInitializer has always run 20 (ANTS-54)
    start = ants.affine_initializer(
        fixed, moving, search_factor=15, radian_fraction=0.1, local_search_iterations=20, **run
    )
    from larmorx.transforms import itk

    itk.write(out / "start.mat", [start])
    quality = "testing" if settings.sloppy else "precise"
    failures = []
    for number in range(3):
        name = f"t1w-mni_registration_{quality}_{number:03d}.json"
        command = _nipype.registration(
            cwd=out,
            from_file=data_path(name),
            fixed_image=[os.fspath(fixed)],
            moving_image=[os.fspath(moving)],
            initial_moving_transform=[os.fspath(out / "start.mat")],
            write_composite_transform=True,
            float=True,
            **masks,
        )
        try:
            _nipype.run(whole_names(command), ants_random_seed=settings.ants_seed, **run)
            break
        except RuntimeError as exc:
            failures.append(f"{name}: {exc}")
    else:
        raise NormalizationError(
            f"the registration of {t1w} to {template.space} failed with every settings file:\n"
            + "\n".join(failures)
        )
    to_template = Path(command.outputs["composite_transform"]).rename(out / "to_template.h5")
    back = Path(command.outputs["inverse_composite_transform"]).rename(out / "from_template.h5")
    for f in out.iterdir():
        if f not in (to_template, back):
            f.unlink()
    tools = own("antsAffineInitializer", "antsRegistration")
    return Normalization(template.space, to_template, back, name, tools)


def _masked(image: Image, mask: Path, path: Path) -> Path:
    """niworkflows' ``mask``: ``image`` with 0 where ``mask`` is 0, in the type of its header."""
    data = np.array(image.data, dtype=np.float64)
    data[np.asanyarray(read(mask).data) == 0] = 0
    save_nibabel(Image(data, image.affine, image.header), path)
    return path


def _without_lesion(lesion: Path, like: Image, path: Path, settings: Settings) -> Path:
    """niworkflows' ``create_cfm``: 1 everywhere but in the lesion."""
    from larmorx.niworkflows.images import as_closest_canonical

    values = np.asanyarray(as_closest_canonical(read(lesion)).data)
    if values.shape != like.shape:
        raise ValueError(
            f"the lesion mask {lesion} has the size {values.shape} and the T1w reference "
            f"{like.shape}: draw it on the T1w image (of a participant with one T1w)"
        )
    inside = values != 0
    theirs = np.fmax(np.ones(values.shape, dtype=np.uint8) - values, 0)
    wrapped = int(np.count_nonzero(theirs[inside]))
    keep = theirs if settings.reproduce else (~inside).astype(np.uint8)
    if wrapped:
        what = "marked with values that are not 1"
        detail = f"{wrapped} of {int(inside.sum())} lesion voxels are {what}: "
        detail += (
            "the registration uses them, as fMRIPrep's does"
            if settings.reproduce
            else "left out like the others (fMRIPrep's registration uses them)"
        )
        _defects.warn([("PIPE-91", "niworkflows create_cfm", settings.upstream_defects, detail)])
    save_nibabel(Image(keep, like.affine, like.header), path, dtype=np.uint8)
    return path


# ------------------------------------------------------------------------------------------------
# The results in a standard space


@dataclass(frozen=True)
class StandardVolumes:
    """The brain (``t1w``), its mask, the segmentation and the tissues' fractions on a template's
    grid."""

    space: Space
    t1w: Path
    mask: Path
    segmentation: Path
    gm: Path
    wm: Path
    csf: Path
    tools: tuple[Tool, ...] = ()


@stage("standard", version=1)
def standard_volumes(
    t1w: Path,
    mask: Path,
    tissues: Tissues,
    to_template: Path,
    space: Space,
    template_head: Path,
    *,
    out_dir: Path,
    settings: Settings,
) -> StandardVolumes:
    """sMRIPrep's ``init_ds_anat_volumes_wf`` for one output space. ``template_head``: the
    template's T1w at the output's resolution (or, for ``native``, its finest, whose field of
    view gets the T1w's voxel size)."""
    from larmorx.niworkflows import generate_sampling_reference

    out, run = Path(out_dir), settings.tool
    grid = Path(
        generate_sampling_reference(
            template_head,
            t1w,
            keep_native=space.resolution == "native",
            out_dir=out,
            niworkflows_version=settings.versions.niworkflows,
            nilearn_version=settings.versions.nilearn,
            scipy_version=settings.versions.scipy,
            **run,
        )
    )
    like = read(grid)
    head = read(t1w)
    brain = Image(
        np.asanyarray(head.data) * (np.asanyarray(read(mask).data) > 0.5), head.affine, head.header
    )

    def moved(image: Path, name: str, how: str, dtype: str, precision: str = "float64") -> Path:
        result = ants.apply_transforms(
            image, grid, to_template, interpolation=how, precision=precision, **run
        )
        values = np.asarray(result.data)
        if dtype != "float32":  # labels, interpolated in floating point
            values = np.rint(values).astype(dtype)
        return write_like(values, like, out / name, n_threads=settings.n_threads)

    head_only = write_like(brain, head, out / "brain.nii")
    volumes = StandardVolumes(
        space=space,
        t1w=moved(head_only, "t1w.nii.gz", "LanczosWindowedSinc", "float32", "float32"),
        mask=moved(mask, "mask.nii.gz", "MultiLabel", "uint8"),
        segmentation=moved(tissues.segmentation, "segmentation.nii.gz", "MultiLabel", "int16"),
        gm=moved(tissues.gm, "gm.nii.gz", "Gaussian", "float32", "float32"),
        wm=moved(tissues.wm, "wm.nii.gz", "Gaussian", "float32", "float32"),
        csf=moved(tissues.csf, "csf.nii.gz", "Gaussian", "float32", "float32"),
        tools=own("antsApplyTransforms"),
    )
    head_only.unlink()
    if grid.parent == out:
        grid.unlink()
    return volumes


# ------------------------------------------------------------------------------------------------
# Everything, in order


@dataclass(frozen=True)
class Anatomy:
    """What the functional part needs of the anatomy (``cortex``: with FreeSurfer's reconstruction)."""

    reference: Reference
    brain: Brain
    tissues: Tissues
    normalizations: tuple[Normalization, ...]
    skull_stripped: bool
    cortex: Cortex | None = None
    #: The T2w image on the T1w's grid (with FreeSurfer's reconstruction).
    t2w: SecondContrast | None = None
    #: What an earlier run made and this one took (:mod:`.precomputed`), by the names of :class:`.derivatives.Written`: not written again.
    found: Mapping[str, Path] = field(default_factory=dict)

    def normalization(self, space: Space) -> Normalization:
        """The registration to ``space``'s template."""
        for n in self.normalizations:
            if n.space == space.name:
                return n
        raise KeyError(f"the anatomy was not registered to {space.name}")


def programs(images: Sequence[Path]) -> list[tuple[str, str, str]]:
    """The programs with a clean room and a replica, or a replica alone, that the anatomy of
    ``images`` runs, and what for (:func:`.tools.check`)."""
    needed = [("fsl", "fast", "the tissues")]
    if len(images) > 1:
        needed.append(("freesurfer", "mri_robust_template", f"{len(images)} T1w images to average"))
    return needed


def memory(images: Sequence[Path]) -> float:
    """About how much memory the anatomy of ``images`` takes at its peak (GB, the brain extraction or the
    normalisation): measured at 2.4 for a head of 12.6 million voxels and 2.7 for one of 14.7, the
    templates' part included (docs/larmorprepx/comparison.md)."""
    from larmorx.io import read_header

    largest = max(int(np.prod(read_header(p).shape[:3])) for p in images)
    return round(0.8 + 0.13 * largest / 1e6, 1)


def fit_anatomy(
    images: Sequence[str | os.PathLike[str]],
    spaces: Sequence[Space],
    templates: Templates,
    work: Work,
    settings: Settings,
    *,
    lesion: str | os.PathLike[str] | None = None,
    skull_strip: str = "force",
    skull_strip_template: Space | None = None,
    longitudinal: bool = False,
    reconstruction: Reconstruction | ToMake | None = None,
    fslr: FsLR | None = None,
    distortion: Literal["gentle", "moderate"] = "gentle",
    cifti: bool = False,
    t2w: Sequence[Path] = (),
    flair: Sequence[Path] = (),
    found: Found | None = None,
) -> Anatomy:
    """sMRIPrep's ``init_anat_fit_wf``.

    ``images``: the participant's T1w images. ``spaces``: the templates to register to (each
    once, whatever its resolutions). ``lesion``: a lesion mask (``*_label-lesion_roi``).
    ``skull_strip``: ``"force"`` (the heads have their skulls: fMRIPrep's default), ``"skip"`` (they are
    brains already) or ``"auto"`` (look at the images). ``reconstruction``: the participant's from FreeSurfer, or where to make it
    (:mod:`.reconall`): its brain refines the mask, which the tissues and the registrations then use, and its surfaces are the ``cortex``; ``fslr``: their
    template's files; ``distortion``: how much the way there that is refined by the folds may stretch; ``cifti``: the surfaces and maps of CIFTI files too.
    ``t2w``, ``flair``: the participant's images of these kinds: with a reconstruction the T2w is laid on the T1w, and one that is
    made here has its outer surface refined by one of them (:func:`.reconall.contrast`). ``found``: what an earlier run made, taken in the
    place of the stages that would make it."""
    if skull_strip not in ("auto", "force", "skip"):
        raise ValueError(f"skull_strip must be 'auto', 'force' or 'skip', not {skull_strip!r}")
    paths = tuple(Path(i).absolute() for i in images)
    atlas = skull_strip_template or Space("OASIS30ANTs")
    # Everything the run needs before any work: a missing program or template stops it at once
    check(programs(paths), settings)
    brain_template = templates.brain(atlas.template, atlas.cohort)
    quality = 2 if settings.sloppy else 1
    heads = {s.name: templates.head(s, quality) for s in reversed(spaces)}

    given = found or Found()
    if (t1w := given.get("t1w")) is None:
        reference = work.run(
            anatomical_reference, paths, longitudinal=longitudinal, settings=settings
        )
    else:
        reference = work.run(given_reference, t1w, paths, settings=settings)
    stripped = skull_strip == "skip" or (
        skull_strip == "auto"
        and all(is_skull_stripped(p, settings.upstream_defects) for p in paths)
    )
    if t1w is not None and (given.get("mask") is not None or stripped):
        taken = work.run(take, reference.image, given.get("mask"), settings=settings)
        brain = Brain(reference.image, taken.mask, taken.brain)
    elif (mask := given.get("mask")) is not None:
        taken = work.run(take, reference.image, mask, settings=settings)
        brain = work.run(mask_stripped_brain, taken.brain, settings=settings)
        brain = replace(brain, mask=mask)
    elif stripped:
        brain = work.run(mask_stripped_brain, reference.image, settings=settings)
    else:
        brain = work.run(extract_brain, reference.image, brain_template, settings=settings)
        if t1w is not None:  # its bias field was taken out before
            brain = replace(brain, t1w=reference.image)
    way = None
    if isinstance(reconstruction, ToMake):
        by_t2w, by_flair = contrast(t2w, flair)
        reconstruction = obtain(
            reconstruction, reference.image, brain.brain, work, settings, t2w=by_t2w, flair=by_flair
        )  # fmt: skip
    if reconstruction is not None:
        head = reconstruction["mri/T1.mgz"]
        if (known := given.both("fsnative")) is not None:
            way = HeadWay(known[1], known[0])
        else:
            way = work.run(register_reconstruction, head, reference.image, settings=settings)
        if brain.labels is not None and given.get("mask") is None:
            refined = work.run(
                refine_brain_mask, brain.t1w, brain.labels, reconstruction["mri/aseg.mgz"], head, way.to_t1w,
                settings=settings,
            )  # fmt: skip
            brain = replace(
                brain, mask=refined.mask, brain=refined.brain, tools=(*brain.tools, *refined.tools)
            )
    labels, maps = given.get("segmentation"), given.probabilities
    if labels is None or maps is None:
        tissues = work.run(segment_tissues, brain.brain, settings=settings)
        tissues = replace(tissues, segmentation=labels or tissues.segmentation)
        if maps is not None:
            tissues = replace(tissues, gm=maps[0], wm=maps[1], csf=maps[2])
    else:
        tissues = Tissues(labels, *maps)
    ways = [
        Normalization(head.space, *known, "")
        if (known := given.both(head.space)) is not None
        else work.run(
            normalize,
            brain.t1w,
            brain.mask,
            head,
            None if lesion is None else Path(lesion).absolute(),
            settings=settings,
        )
        for head in reversed(heads.values())
    ]
    cortex = None
    if reconstruction is not None and way is not None:
        if fslr is None:
            raise ValueError("a reconstruction's surfaces need fsLR's files: give fslr")
        cortex = fit_cortex(
            reconstruction, way, brain.t1w, fslr, work, settings,
            lesion=None if lesion is None else Path(lesion).absolute(), distortion=distortion, cifti=cifti,
            refined=given.folds if fslr.folds is not None else None,
        )  # fmt: skip
    second = None
    if t2w and reconstruction is not None and way is not None:
        average = work.run(anatomical_reference, tuple(t2w), longitudinal=longitudinal, settings=settings)  # fmt: skip
        second = work.run(
            second_contrast, average.image, reconstruction, way.to_t1w, brain.t1w, average.sources, settings=settings
        )  # fmt: skip
        second = replace(second, tools=(*average.tools, *second.tools))
    return Anatomy(reference, brain, tissues, tuple(ways), stripped, cortex, second, given.files)
