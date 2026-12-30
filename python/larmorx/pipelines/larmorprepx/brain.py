# SPDX-License-Identifier: Apache-2.0
"""The brain in a T1w image: bias field, brain mask, and the three tissues' first labels.

:func:`extract_brain` is niworkflows' ``init_brain_extraction_wf`` with ``init_atropos_wf``
(``anat/ants.py``, 1.15.4, Apache-2.0, the NiPreps developers; the same in 1.15.2, fMRIPrep
25.2.6's), itself after ANTs' ``antsBrainExtraction.sh``. The template's brain is mapped onto the
head by a nonlinear registration; Atropos then labels the tissues inside it, and the mask is
grown back from the labels. The last bias field is fitted where Atropos and the template agree
that there is white matter.

:func:`mask_stripped_brain` is ``init_n4_only_wf``, for an image that comes without its skull
(:func:`is_skull_stripped`).

Each step is one line on images in memory; the files written are the result's and the ones the
registration reads (removed at the end).

Corrected by default (``upstream_defects="reproduce"`` gives fMRIPrep's result):

- PIPE-93: ``init_n4_only_wf`` takes as brain every voxel above 2, whatever the image's units:
  a skull-stripped T1w scaled to 0-1 gives an empty mask. Here the threshold is 2 only for an
  image whose intensities reach 100, else 2 % of its 99th percentile above zero.
- PIPE-102: sMRIPrep takes an image whose borders are empty for a brain, a whole head on a background
  of 0 (a defaced one) with it. Here the image must also hold no more than a brain does.
"""

from __future__ import annotations

import dataclasses
import os
import shutil
from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx import _defects, _nipype, ants
from larmorx._defects import UpstreamDefectsName
from larmorx.image import Image
from larmorx.pipelines.larmorprepx._images import data_path, on_grid, read, write_like
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.templates import BrainTemplate
from larmorx.pipelines.larmorprepx.tools import Tool, own, whole_names
from larmorx.pipelines.larmorprepx.work import stage

__all__ = ["Brain", "extract_brain", "is_skull_stripped", "mask_stripped_brain", "refine_brain"]

#: Atropos' labels for a T1w (niworkflows' ``ATROPOS_MODELS``): dark to bright.
CSF, GM, WM = 1, 2, 3
#: The voxels added around the image so that growing the mask cannot meet its border.
PADDING = 10


@dataclass(frozen=True)
class Brain:
    """A head's brain.

    ``t1w``: the image corrected for its bias field (``bias``), not masked; ``mask``: the brain
    (int16); ``brain``: ``t1w`` inside the mask; ``labels``: Atropos' tissues (1 CSF, 2 grey,
    3 white), which only FreeSurfer's mask refinement reads."""

    t1w: Path
    mask: Path
    brain: Path
    bias: Path | None = None
    labels: Path | None = None
    tools: tuple[Tool, ...] = ()


#: Litres: the largest brain mask on record holds 1.9 (with a glioma), the smallest head 2.7.
LARGEST_BRAIN = 2.2


def is_skull_stripped(
    image: str | os.PathLike[str], upstream_defects: UpstreamDefectsName = "fix"
) -> bool:
    """Whether an image shows a brain without its head. sMRIPrep's ``_is_skull_stripped`` asks whether
    the magnitudes on its six faces sum to less than 10; larmorprepx also whether what it shows is
    not larger than a brain."""
    img = read(image)
    data = np.asanyarray(img.data)
    faces = (data[0], data[-1], data[:, 0], data[:, -1], data[:, :, 0], data[:, :, -1])
    if not sum(np.abs(f.astype(np.float64)).sum() for f in faces) < 10:
        return False
    shown = data[data > 0]
    if not shown.size:
        return True
    voxel = abs(np.linalg.det(np.asarray(img.affine)[:3, :3]))
    litres = np.count_nonzero(shown > 0.02 * np.percentile(shown, 99)) * voxel / 1e6
    if litres <= LARGEST_BRAIN:
        return True
    detail = f"{Path(image).name} has empty borders and shows {litres:.1f} litres: "
    detail += "taken for a brain" if upstream_defects == "reproduce" else "a head, not a brain"
    _defects.warn([("PIPE-102", "sMRIPrep _is_skull_stripped", upstream_defects, detail)])
    return upstream_defects == "reproduce"


@stage("brain", version=1)
def extract_brain(
    t1w: Path, template: BrainTemplate, *, out_dir: Path, settings: Settings
) -> Brain:
    """The brain of a head (``--skull-strip-mode force``, or ``auto`` on an image with its
    skull)."""
    run = settings.tool
    corrected = _first_correction(t1w, settings)

    # The head registered to the template: rotations and shifts tried on 4 mm images, then a
    # nonlinear registration of the T1w and its edges (Laplacian) together.
    files = Path(out_dir) / "registration"
    to_template = _register_to_template(t1w, corrected, template, files, settings)

    # The template's brain and white matter on the head
    def on_head(image: Path | Image) -> Image:
        return ants.apply_transforms(
            image, t1w, to_template, invert=[True, False], interpolation="Gaussian", **run
        )

    first_mask = ants.threshold_image(
        on_head(template.brain), 0.5, 1.0, n_threads=settings.n_threads
    )
    wm_prior = None
    if template.white_matter is not None:
        prior: Path | Image = template.white_matter
        if template.brain_stem is not None:
            prior = _sum_to_one(template.white_matter, template.brain_stem)
        wm_prior = on_head(prior)
    shutil.rmtree(files)
    return refine_brain(t1w, corrected, first_mask, wm_prior, out_dir=out_dir, settings=settings)


def _first_correction(t1w: Path, settings: Settings) -> Image:
    """The bias field's first estimate, on the image with its extreme intensities cut."""
    run = settings.tool
    cut = ants.truncate_image_intensity(t1w, 0.01, 0.999, 256, **run)
    return ants.n4_bias_field_correction(
        cut, shrink_factor=4, convergence=((50,) * 4, 1e-7), bspline_fitting=200, **run
    ).corrected


def _register_to_template(
    t1w: Path, corrected: Image, template: BrainTemplate, folder: Path, settings: Settings
) -> list[Path]:
    """The transforms from the head to the template: ``[affine, inverse warp]``."""
    from larmorx.niworkflows import regrid_to_zooms

    folder.mkdir()
    run = settings.tool
    # The registration reads files: uncompressed, removed when it is done
    header = read(t1w)
    head = write_like(corrected, header, folder / "head.nii")
    head_edges = write_like(
        ants.image_math("Laplacian", head, 1.5, 1, **run), header, folder / "head_edges.nii"
    )
    template_edges = write_like(
        ants.image_math("Laplacian", template.head, 1.5, 1, **run),
        read(template.head),
        folder / "template_edges.nii",
    )
    coarse = [
        regrid_to_zooms(
            image,
            (4, 4, 4),
            smooth=True,
            out_dir=folder,
            numpy_version=settings.versions.numpy,
            n_threads=settings.n_threads,
        ).out_file
        for image in (template.head, head)
    ]
    start = ants.ai(
        *coarse,
        transform="Affine",
        gradient_step=0.1,
        metric="Mattes",
        bins=32,
        sampling="Regular",
        sampling_percentage=0.25,
        search_factor=15,
        arc_fraction=0.1,
        translation_search_grid=(40, (0, 40, 40)),
        iterations=10,
        convergence_threshold=1e-6,
        convergence_window=10,
        fixed_mask=template.registration_mask,
        random_seed=settings.ants_seed,
        **run,
    )
    from larmorx.transforms import itk

    itk.write(folder / "start.mat", [start.transform])
    masks = {}
    if template.registration_mask is not None:
        masks["fixed_image_masks"] = [os.fspath(template.registration_mask)]
    quality = "testing" if settings.sloppy else "precise"
    command = _nipype.registration(
        cwd=folder,
        from_file=data_path(f"antsBrainExtraction_{quality}.json"),
        fixed_image=[os.fspath(template.head), os.fspath(template_edges)],
        moving_image=[os.fspath(head), os.fspath(head_edges)],
        initial_moving_transform=[os.fspath(folder / "start.mat")],
        float=True,
        **masks,
    )
    _nipype.run(whole_names(command), ants_random_seed=settings.ants_seed, **run)
    return [Path(p) for p in command.outputs["reverse_transforms"]]


def _sum_to_one(a: Path, b: Path) -> Image:
    """niworkflows' ``_imsum``: two probability maps added, scaled to a maximum of 1."""
    first = read(a, dtype=np.float32)
    total = np.asarray(first.data) + np.asarray(read(b, dtype=np.float32).data)
    total /= total.max()
    return Image(total, first.affine, first.header)


@stage("stripped", version=1)
def mask_stripped_brain(t1w: Path, *, out_dir: Path, settings: Settings) -> Brain:
    """The brain of an image without its skull (``--skull-strip-mode skip``, or ``auto`` on such
    an image): niworkflows' ``init_n4_only_wf``."""
    image = read(t1w, settings.n_threads)
    values = np.asarray(image.data, dtype=np.float32)
    threshold = brightness_of_a_brain(values, Path(t1w).name, settings)
    first_mask = Image((values > threshold).astype(np.uint8), image.affine, image.header)
    corrected = ants.n4_bias_field_correction(
        t1w,
        shrink_factor=4,
        convergence=((50,) * 5, 1e-7),
        bspline_fitting=200,
        rescale_intensities=True,
        **settings.tool,
    ).corrected
    brain = refine_brain(t1w, corrected, first_mask, None, out_dir=out_dir, settings=settings)
    # init_n4_only_wf returns the threshold's mask, not Atropos'
    mask = write_like(first_mask, image, brain.mask)
    return dataclasses.replace(
        brain, mask=mask, tools=own("N4BiasFieldCorrection", "Atropos", "ImageMath")
    )


def brightness_of_a_brain(values: np.ndarray, name: str, settings: Settings) -> float:
    """What is brighter is brain, in an image without its skull (PIPE-93)."""
    threshold = 2.0
    top = float(np.percentile(values[values > 0], 99)) if (values > 0).any() else 0.0
    if top < 100:
        detail = f"{name}: its intensities reach {top:.4g}; brain above "
        if settings.reproduce:
            detail += "2 as niworkflows does, whatever the image's units"
        else:
            threshold = 0.02 * top
            detail += f"{threshold:.4g} (niworkflows: 2, whatever the image's units)"
        _defects.warn(
            [("PIPE-93", "niworkflows init_n4_only_wf", settings.upstream_defects, detail)]
        )
    return threshold


def refine_brain(
    t1w: Path,
    corrected: Image,
    first_mask: Image,
    wm_prior: Image | None,
    *,
    out_dir: Path,
    settings: Settings,
) -> Brain:
    """niworkflows' ``init_atropos_wf``: the tissues inside ``first_mask`` labelled, the mask
    grown back from them, and the final bias field.

    ``corrected`` is the image Atropos reads; ``wm_prior`` the template's white matter on the
    head (``None``: a template without one)."""
    run = settings.tool
    head = read(t1w, settings.n_threads)
    first_mask = on_grid(first_mask, corrected)

    # Label the tissues in the mask, grown by two voxels
    grown = ants.morphological_dilate(first_mask, 2, n_threads=settings.n_threads)
    search = ants.largest_component(grown, **run)
    tissues = ants.atropos(
        corrected,
        search,
        classes=3,
        initialization="kmeans",
        iterations=3,
        convergence_threshold=0.0,
        mrf_smoothing=0.1,
        mrf_radius=1,
        use_random_seed=False,
        **run,
    )
    labels = _pad(tissues.labels)

    # Clean the labels: one piece of white matter; one piece of grey matter without holes, with
    # the deep inside of the fluid (the ventricles) given to it
    white = _largest(labels == WM, settings)
    grey = _largest(labels == GM, settings)
    grey = grey * _filled(grey, settings)
    fluid = _eroded(labels == CSF, 10, settings)
    grey = np.where(grey == 0, fluid, grey)
    clean = np.where(white != 0, WM * white, GM * grey)

    # The mask: grey and white matter, smoothed, joined with the template's, closed
    mask = np.isin(clean, (GM, WM))
    mask = _largest(_eroded(mask, 2, settings), settings)
    mask = _filled(_dilated(mask, 4, settings), settings)
    mask = np.where(mask == 0, _pad(first_mask), mask)
    mask = _eroded(_dilated(mask, 5, settings), 5, settings)

    # The final bias field, fitted where Atropos and the template see white matter
    posteriors = tissues.posteriors
    if wm_prior is None:
        weight = posteriors[WM - 1]
    else:
        overlaps = [_fuzzy_dice(np.asarray(p.data), np.asarray(wm_prior.data)) for p in posteriors]
        best = posteriors[int(np.argmax(overlaps))]
        weight = Image(_white_matter_weight(best, wm_prior, first_mask), best.affine)
    final = ants.n4_bias_field_correction(
        t1w,
        weight=on_grid(weight, corrected),
        shrink_factor=4,
        convergence=((50,) * 5, 1e-7),
        bspline_fitting=200,
        rescale_intensities=True,
        **run,
    )

    # nipype stores N4's result in the input's type (PIPE-16); larmorx keeps N4's values
    kind = head.header.data_dtype if settings.reproduce and head.header else np.float32
    out, n = Path(out_dir), settings.n_threads
    t1w_file = write_like(final.corrected, head, out / "t1w.nii.gz", dtype=kind, n_threads=n)
    inside = _crop(mask).astype(np.int16)
    values = np.asanyarray(read(t1w_file, n).data)
    return Brain(
        t1w=t1w_file,
        mask=write_like(inside, head, out / "mask.nii.gz", n_threads=n),
        brain=write_like(
            values * (inside > 0.5), head, out / "brain.nii.gz", dtype=kind, n_threads=n
        ),
        bias=write_like(final.bias_field, head, out / "bias.nii.gz", dtype=kind, n_threads=n),
        labels=write_like(_crop(clean).astype(np.uint8), head, out / "labels.nii.gz", n_threads=n),
        tools=own("N4BiasFieldCorrection", "antsAI", "antsRegistration", "Atropos", "ImageMath"),
    )


def _fuzzy_dice(reference: np.ndarray, test: np.ndarray) -> float:
    """nipype's ``FuzzyOverlap`` for one class (``class_fdi``)."""
    a, b = (np.abs(v.astype(np.float64)) for v in (reference, test))
    a, b = (v / v.max() if v.max() > 1 else v for v in (a, b))
    jaccard = np.minimum(a, b).sum() / np.maximum(a, b).sum()
    return float(2 * jaccard / (jaccard + 1))


def _white_matter_weight(posterior: Image, prior: Image, mask: Image) -> np.ndarray:
    """niworkflows' ``_improd``: half the normalised product of the two white matter maps inside
    the mask, half the mask."""
    inside = np.asarray(mask.data) > 0
    product = np.asarray(posterior.data, np.float32) * np.asarray(prior.data, np.float32)
    product[~inside] = 0
    product[product < 0] = 0
    if product.max() > 0:
        product /= product.max()
    return (0.5 * (product + inside)).astype(np.float32)


# -- label images as arrays (ANTs' morphology works in voxels, so they need no geometry) --------


def _pad(image: Image) -> np.ndarray:
    return np.pad(np.asarray(image.data, dtype=np.float32), PADDING)


def _crop(data: np.ndarray) -> np.ndarray:
    inner = slice(PADDING, -PADDING)
    return data[inner, inner, inner]


def _as_image(data: np.ndarray) -> Image:
    return Image(np.asfortranarray(data, dtype=np.float32), np.eye(4))


def _dilated(data: np.ndarray, radius: int, settings: Settings) -> np.ndarray:
    return ants.morphological_dilate(_as_image(data), radius, n_threads=settings.n_threads).data


def _eroded(data: np.ndarray, radius: int, settings: Settings) -> np.ndarray:
    return ants.morphological_erode(_as_image(data), radius, **settings.tool).data


def _largest(data: np.ndarray, settings: Settings) -> np.ndarray:
    return ants.largest_component(_as_image(data), **settings.tool).data


def _filled(data: np.ndarray, settings: Settings) -> np.ndarray:
    return ants.fill_holes(_as_image(data), 2, **settings.tool).data
