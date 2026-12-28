# SPDX-License-Identifier: Apache-2.0
"""A functional run made ready to be resampled: its reference, its head motion, its slices' times, its
brain and its way to the T1w (docs/larmorprepx/design.md).

:func:`fit_bold` calls 1, 2, 4 and 5 in order, and the field map's part between the last two. Each stage can be
called alone:

1. :func:`motion_reference`: the volumes before the signal is steady, and one sharp volume.
2. :func:`head_motion`: each volume's rigid transform to it.
3. :func:`correct_slice_timing`: every slice at one time.
4. :func:`coregistration_reference`: the reference without its bias field, and its brain mask.
5. :func:`register_to_t1w`: the rigid way from the reference to the T1w.

The field map's part is :func:`.distortion.unwarp_reference`; resampling and the confounds are in
:mod:`.series`, the whole run in :mod:`.functional`.

Ported from fMRIPrep 25.2.6 (Apache-2.0, the NiPreps developers): ``workflows/bold/reference.py``,
``hmc.py``, ``stc.py`` and ``registration.py`` (``init_fsl_bbr_wf``, ``compare_xforms``); niworkflows
1.15.4's ``func/util.py`` (``init_enhance_and_skullstrip_bold_wf``), ``utils/images.py``
(``dseg_label``) and ``interfaces/itk.py`` (``MCFLIRT2ITK``); nipype 1.12.0's
``algorithms/rapidart.py`` (``_calc_norm_affine``).

Corrected by default (``upstream_defects="reproduce"`` gives fMRIPrep's result):

- PIPE-100: niworkflows' ``CopyXForm`` reads ``3dTshift``'s file and writes it again in its type. A series
  stored as integers with a scale is so rounded a second time, to other steps. Here the values stay as
  ``3dTshift`` gives them (float32).
- PIPE-97: niworkflows means N4 to fit the reference's bias field on an image shrunk by 2 and hands the number
  to nipype's node instead of to N4, which shrinks by its own 4. Here by 2: the white matter ends evener in every
  recorded run, for a third of a second more (``n4_shrink.py``).
- PIPE-108: with FreeSurfer, the way to the T1w is made of two, to FreeSurfer's space and from there to the T1w's, and
  fMRIPrep multiplies them in the wrong order. The second is nearly nothing when ``recon-all`` was given this very T1w
  (0.07 mm in the recorded runs at most), not when the reconstruction was made from another image.
- PIPE-101: niworkflows lays the template's brain on the functional reference to tell N4 where to look,
  and does not look whether it lies on the head: in images that cover a part of it, it often does not.
  Here a crude mask of the image itself (AFNI's ``3dAutomask``) is the judge, and takes its place when the
  two hardly meet.
"""

from __future__ import annotations

import os
import shutil
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import TYPE_CHECKING, Any

import numpy as np

from larmorx import _defects, _nipype, afni, ants, fsl
from larmorx.image import Image
from larmorx.pipelines.larmorprepx._images import data_path, read, write_like
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.surfaces import Cortex, Reconstruction
from larmorx.pipelines.larmorprepx.templates import BoldTemplate
from larmorx.pipelines.larmorprepx.tools import Tool, freesurfer_variables, own, port, whole_names
from larmorx.pipelines.larmorprepx.work import Work, stage
from larmorx.transforms._linalg import inv, matmul

if TYPE_CHECKING:
    from larmorx.pipelines.larmorprepx.distortion import Fieldmap

__all__ = [
    "BoldBrain",
    "BoldFit",
    "Coregistration",
    "HeadMotion",
    "MotionReference",
    "coregistration_reference",
    "correct_slice_timing",
    "fit_bold",
    "head_motion",
    "motion_reference",
    "programs",
    "register_to_cortex",
    "register_to_t1w",
]


# ------------------------------------------------------------------------------------------------
# 1. The motion reference


@dataclass(frozen=True)
class MotionReference:
    """``bold``: the run with its header checked (the raw file when nothing was wrong with it);
    ``image``: one volume, the median of the volumes with the strongest contrast after they were
    aligned; ``dummy_scans``: the volumes to leave out at the start (``detected``: the ones found, which
    a number given by the user replaces)."""

    bold: Path
    image: Path
    dummy_scans: int
    detected: int
    header_note: str | None = None
    tools: tuple[Tool, ...] = ()


@stage("boldref", version=2)
def motion_reference(
    bold: Path, dummy_scans: int | None = None, *, out_dir: Path, settings: Settings
) -> MotionReference:
    """fMRIPrep's ``init_raw_boldref_wf``: the first volumes, before the signal is steady, make the
    best reference (they have the strongest contrast); without them, the last 20 of the first 40."""
    from larmorx.niworkflows import nonsteady_states_detector, robust_average, validate_image

    out, versions = Path(out_dir), settings.versions
    checked = validate_image(bold, out_dir=out, **settings.tool)
    (out / "report.html").unlink()
    found = nonsteady_states_detector(bold, numpy_version=versions.numpy, **settings.tool)
    average = robust_average(
        checked.out_file,
        found.t_mask,
        out_dir=out / "average",
        numpy_version=versions.numpy,
        **settings.tool,
    )
    assert average.out_file is not None
    # float32, as the derivative fMRIPrep's next steps read
    made = read(average.out_file)
    image = write_like(made, made, out / "boldref.nii.gz", dtype=np.float32)
    for f in (out / "average").iterdir():
        f.unlink()
    (out / "average").rmdir()
    return MotionReference(
        bold=Path(checked.out_file),
        image=image,
        dummy_scans=found.n_dummy if dummy_scans is None else dummy_scans,
        detected=found.n_dummy,
        header_note=checked.warning,
        tools=own("3dvolreg"),
    )


# ------------------------------------------------------------------------------------------------
# 2. Head motion


@dataclass(frozen=True)
class HeadMotion:
    """``transforms``: one rigid transform a volume, from the reference's points to the volume's
    (an ITK text file)."""

    transforms: Path
    volumes: int
    tools: tuple[Tool, ...] = ()


@stage("motion", version=1)
def head_motion(bold: Path, reference: Path, *, out_dir: Path, settings: Settings) -> HeadMotion:
    """fMRIPrep's ``init_bold_hmc_wf``: FSL's ``mcflirt`` against the reference, before any other
    change of the run."""
    from larmorx.mri import hmc
    from larmorx.transforms.chain import _itk_linear_text

    implementation, tool = port("fsl", "mcflirt", settings)
    found = hmc(
        bold, reference=reference, resample=False, implementation=implementation, **settings.tool
    )
    path = Path(out_dir) / "motion.txt"
    grid = read(reference)
    ways = [_from_fsl(m, grid, grid) for m in found.matrices]
    text = "\n".join(_itk_linear_text(m, i) for i, m in enumerate(ways))
    path.write_text(text, encoding="utf-8", newline="\n")
    return HeadMotion(path, len(ways), (tool,))


# ------------------------------------------------------------------------------------------------
# 3. Slice timing


#: The program of :func:`correct_slice_timing`.
SLICE_TIMING = own("3dTshift")


@stage("slices", version=2)
def correct_slice_timing(
    bold: Path,
    slice_times: Sequence[float],
    tr: float,
    *,
    direction: str | None = None,
    dummy_scans: int = 0,
    reference: float = 0.5,
    out_dir: Path,
    settings: Settings,
) -> Path:
    """fMRIPrep's ``init_bold_stc_wf``: AFNI's ``3dTshift`` to one time of the acquisition
    (``reference``: a part of it, 0.5 its middle). ``slice_times`` and ``direction`` are BIDS'
    ``SliceTiming`` and ``SliceEncodingDirection``."""
    times = [float(t) for t in slice_times]
    first, last = min(times), max(times)
    zero = float(np.round(first + reference * (last - first), 3))
    if direction is not None and direction.endswith("-"):
        times.reverse()
    shifted = afni.tshift(
        bold, slice_times=times, tr=tr, tzero=zero, ignore=dummy_scans, **settings.tool
    )
    like = read(bold)
    values = np.asarray(shifted.data)
    kind = np.float32 if values.dtype == np.float64 else values.dtype
    # what 3dTshift's own file holds: integers with a scale where the raw file does, float32 for uint16
    stored = shifted.header.data_dtype if shifted.header is not None else kind
    if values.dtype.kind == "f" and np.dtype(stored).kind in "iu":
        detail = f"{Path(bold).name} is stored as {np.dtype(stored)} with a scale: "
        if settings.reproduce:
            kind = stored
            detail += "the corrected series is rounded to such integers again"
        else:
            detail += "the corrected series is kept as float32 (fMRIPrep rounds it again)"
        _defects.warn([("PIPE-100", "niworkflows CopyXForm", settings.upstream_defects, detail)])
    path = Path(out_dir) / "bold.nii"  # not compressed: read again at once
    return write_like(shifted, like, path, dtype=kind, n_threads=settings.n_threads)


# ------------------------------------------------------------------------------------------------
# 4. The coregistration reference


@dataclass(frozen=True)
class BoldBrain:
    """``image``: the reference without its bias field; ``mask``: its brain (uint8)."""

    image: Path
    mask: Path
    tools: tuple[Tool, ...] = ()


@stage("boldmask", version=2)
def coregistration_reference(
    reference: Path, template: BoldTemplate, *, out_dir: Path, settings: Settings
) -> BoldBrain:
    """niworkflows' ``init_enhance_and_skullstrip_bold_wf``: the template's brain laid on the
    reference by an affine registration says where N4 looks; then BET, and AFNI's ``3dAutomask`` on
    the image with its contrast evened, and the voxels both take for brain."""
    out = Path(out_dir)
    expected = _checked_brain(
        reference, _expected_brain(reference, template, out / "registration", settings), settings
    )
    image = _without_bias(reference, expected, out / "image.nii.gz", settings)
    mask, bet = _brain_mask(image, out / "mask.nii.gz", settings)
    names = ("antsAI", "antsRegistration", "N4BiasFieldCorrection", "3dUnifize", "3dAutomask")
    return BoldBrain(image, mask, (*own(*names), bet))


#: The overlap (Dice) of the template's brain with a crude mask of the image below which it lies
#: elsewhere: 0.87 or more in 23 recorded runs, at most 0.38 in the three where it went astray.
MEETS = 0.7


def _checked_brain(reference: Path, expected: Image, settings: Settings) -> Image:
    """``expected``, or the image's own crude mask when it lies elsewhere (PIPE-101)."""
    rough = afni.automask(reference, **settings.tool).mask
    a, b = np.asarray(expected.data) > 0.5, np.asarray(rough.data) > 0
    overlap = 2 * np.count_nonzero(a & b) / max(np.count_nonzero(a) + np.count_nonzero(b), 1)
    if overlap >= MEETS:
        return expected
    detail = (
        f"{Path(reference).name}: the template's brain hardly meets the head (Dice {overlap:.2f}): "
    )
    if settings.reproduce:
        detail += "N4 looks there all the same"
    else:
        detail += "N4 looks where the image itself has a head"
        expected = Image(np.asarray(rough.data, np.float32), expected.affine, expected.header)
    name = "niworkflows init_enhance_and_skullstrip_bold_wf"
    _defects.warn([("PIPE-101", name, settings.upstream_defects, detail)])
    return expected


def _without_bias(
    reference: Path, expected: Image, path: Path, settings: Settings, *, shrink: int | None = None
) -> Path:
    """The reference corrected for its bias field, fitted where the brain is ``expected`` (0 to 1), on an image
    ``shrink`` times smaller (2, fMRIPrep's 4 with ``"reproduce"``: PIPE-97)."""
    if shrink is None:
        shrink = 4 if settings.reproduce else 2
        detail = f"{Path(reference).name}: the bias field is fitted on an image shrunk by "
        detail += (
            "4, as fMRIPrep's is" if settings.reproduce else "2, as niworkflows means it to be"
        )
        name = "niworkflows init_enhance_and_skullstrip_bold_wf"
        _defects.warn([("PIPE-97", name, settings.upstream_defects, detail)])
    head = read(reference)
    # both from files: ITK takes a file's voxel size from its header, an image's in memory from its axes, and refuses
    # two that differ by a millionth
    where = write_like(np.asarray(expected.data, np.float32), head, path.with_name("expected.nii"))
    even = ants.n4_bias_field_correction(
        reference,
        weight=where,
        shrink_factor=shrink,
        bspline_fitting=200,
        rescale_intensities=True,
        **settings.tool,
    ).corrected
    where.unlink()
    # nipype stores N4's result in the input's type (PIPE-16); larmorx keeps N4's values
    kind = head.header.data_dtype if settings.reproduce and head.header else np.float32
    return write_like(even, head, path, dtype=kind)


def _brain_mask(image: Path, path: Path, settings: Settings) -> tuple[Path, Tool]:
    """What BET, and AFNI's ``3dAutomask`` on the image with its contrast evened, both take for
    brain; and the port of BET that ran."""
    from larmorx.niworkflows.morphology import image_binary_dilation

    run, head = settings.tool, read(image)
    implementation, tool = port("fsl", "bet", settings)
    brain = fsl.bet(image, frac=0.2, mask=True, implementation=implementation, **run)
    assert brain.brain is not None and brain.mask is not None
    inside = np.asarray(brain.mask.data) > 0
    around = image_binary_dilation(inside, radius=6, **run) > 0
    generous = Image(np.asarray(brain.brain.data) * around, head.affine, head.header)
    flat = afni.unifize(generous, t2=True, clfrac=0.2, radius=18.3, percentiles=(65, 90), **run)
    second = afni.automask(Image(flat.image.data, head.affine, head.header), dilate=1, **run)
    both = inside & (np.asarray(second.mask.data) > 0)
    return write_like(both.astype(np.uint8), head, path), tool


def _expected_brain(
    reference: Path, template: BoldTemplate, folder: Path, settings: Settings
) -> Image:
    """The template's brain probability on the reference's grid."""
    from larmorx.transforms import itk

    folder.mkdir()
    run = settings.tool
    # niworkflows starts with a rigid transform from 1.15.3 on
    affine = settings.versions.niworkflows == "1.15.2"
    start = ants.ai(
        template.reference,
        reference,
        transform="Affine" if affine else "Rigid",
        gradient_step=0.1,
        metric="Mattes",
        bins=32,
        sampling="Regular",
        sampling_percentage=0.2,
        search_factor=20,
        arc_fraction=0.12,
        translation_search_grid=(40, (0, 40, 40)),
        iterations=10,
        convergence_threshold=1e-6,
        convergence_window=10,
        fixed_mask=template.mask,
        random_seed=settings.ants_seed,
        **run,
    )
    itk.write(folder / "start.mat", [start.transform])
    command = _nipype.registration(
        cwd=folder,
        from_file=data_path("epi_atlasbased_brainmask.json"),
        fixed_image=[os.fspath(template.reference)],
        moving_image=[os.fspath(reference)],
        initial_moving_transform=[os.fspath(folder / "start.mat")],
    )
    _nipype.run(whole_names(command), ants_random_seed=settings.ants_seed, **run)
    back = [Path(p) for p in command.outputs["reverse_transforms"]]
    flags = list(command.outputs["reverse_invert_flags"])
    laid = ants.apply_transforms(template.brain, reference, back, invert=flags, **run)
    shutil.rmtree(folder)
    return laid


# ------------------------------------------------------------------------------------------------
# 5. The registration to the T1w


@dataclass(frozen=True)
class Coregistration:
    """``transform``: the way from the T1w's points to the reference's (an ITK text file, which moves
    images from the reference to the T1w); ``method``: the program it comes from; ``distance``: how
    far apart the two programs' results move the head (mm, at most): the first one's is kept when it is
    more than 15."""

    transform: Path
    method: str
    distance: float | None
    tools: tuple[Tool, ...] = ()
    #: ``bbregister``'s cost of the result: below 0.5 it lies well on the boundary, near 1 it does not.
    cost: float | None = None


#: fMRIPrep's limit between a refinement and a registration that went astray (``compare_xforms``).
FAR = 15.0


@stage("coreg", version=1)
def register_to_t1w(
    reference: Path,
    t1w: Path,
    mask: Path,
    segmentation: Path,
    *,
    dof: int = 6,
    boundary: bool | None = None,
    schedule: Path | None = None,
    out_dir: Path,
    settings: Settings,
) -> Coregistration:
    """fMRIPrep's ``init_fsl_bbr_wf``: FreeSurfer's ``mri_coreg``, then FSL's ``flirt`` on the
    white matter's boundary. ``boundary``: ``None`` keeps the second result unless it lies far from
    the first; ``True`` always, ``False`` never runs it.

    ``schedule``: how ``flirt`` searches. ``None`` is larmorprepx's own ``bbr.sch``, which gives the
    results of FSL's to the last bit and was written from larmorx's specification of it."""
    from larmorx import freesurfer
    from larmorx.transforms.chain import _itk_linear_text

    if dof not in (6, 9, 12):
        raise ValueError(f"dof must be 6, 9 or 12, not {dof}")
    out, run = Path(out_dir), settings.tool
    head = read(t1w)
    brain_data = np.asanyarray(head.data) * (np.asarray(read(mask).data) > 0.5)
    brain = write_like(brain_data, head, out / "t1w_brain.nii.gz", dtype=head.header.data_dtype)
    implementation, coreg = port("freesurfer", "mri_coreg", settings)
    found = out / "coreg.lta"
    freesurfer.mri_coreg(
        reference,
        brain,
        found,
        dof=dof,
        separations=(4,),
        ftol=1e-4,
        linmintol=0.01,
        implementation=implementation,
        **run,
    )
    implementation, _ = port("freesurfer", "lta_convert", settings)
    start = out / "start.mat"
    first = freesurfer.lta_convert(
        found,
        {"fsl": start},
        implementation=implementation,
        upstream_defects=settings.upstream_defects,
    ).matrix
    way, method, tools, distance = inv(first), "mri_coreg", (coreg,), None
    if boundary is not False:
        white = np.asarray(read(segmentation).data).astype(np.int16) == 2
        implementation, flirt = port("fsl", "flirt", settings)
        second = fsl.flirt(
            reference,
            brain,
            init=start,
            dof=dof,
            search_cost="bbr",
            schedule=data_path("bbr.sch") if schedule is None else schedule,
            wm_seg=write_like(white.astype(np.uint8), head, out / "white.nii.gz"),
            base_scale=1,
            out=False,
            implementation=implementation,
            **run,
        )
        way = _from_fsl(np.loadtxt(start), read(reference), head)
        refined = _from_fsl(second.matrix, read(reference), head)
        distance = _displacement(way, refined)
        if boundary or distance <= FAR:
            way, method, tools = refined, "flirt", (coreg, flirt)
    path = out / "to_t1w.txt"
    path.write_text(_itk_linear_text(way), encoding="utf-8", newline="\n")
    for f in out.iterdir():
        if f != path:
            f.unlink()
    return Coregistration(path, method, distance, tools)


@stage("bbr", version=1)
def register_to_cortex(
    reference: Path,
    made: Reconstruction,
    to_t1w: Path,
    *,
    dof: int = 6,
    boundary: bool | None = None,
    start: str = "auto",
    out_dir: Path,
    settings: Settings,
) -> Coregistration:
    """fMRIPrep's ``init_bbreg_wf``: FreeSurfer's ``mri_coreg``, then its ``bbregister`` on the cortex' own surface.
    ``made``: the participant's FreeSurfer reconstruction; ``to_t1w``: the way from its space to the T1w's;
    ``boundary`` as in :func:`register_to_t1w`. ``start``: what ``mri_coreg`` lays the run on: the T2w image that the
    reconstruction holds when it was made with one, whose contrast is a functional image's (``"auto"``, ``"t2w"``), the T1w
    (``"t1w"``), or nothing: the scanner's positions (``"header"``; ``bbregister`` is then kept whatever it finds)."""
    from larmorx import freesurfer
    from larmorx.pipelines.larmorprepx import _lta
    from larmorx.transforms.chain import _itk_linear_text, load_itk_linear

    if dof not in (6, 9, 12):
        raise ValueError(f"dof must be 6, 9 or 12, not {dof}")
    out, run = Path(out_dir), settings.tool
    whose = {"subject": made.folder.name, "subjects_dir": made.folder.parent}
    if start not in ("auto", "t1w", "t2w", "header"):
        raise ValueError(f"start must be 'auto', 't1w', 't2w' or 'header', not {start!r}")
    second = made.files.get("mri/T2.mgz") if start in ("auto", "t2w") else None
    way, method, tools, distance, cost = None, "", (), None, None
    begin: dict[str, Any] = {"init_header": True}
    if start == "header":
        if boundary is False:
            raise ValueError(
                "a start from the scanner's positions needs the registration on the cortex' boundary"
            )
        boundary = True
    else:
        implementation, coreg = port("freesurfer", "mri_coreg", settings)
        first = out / "coreg.lta"
        begin = {"init_reg": first}
        target = {} if second is None else {"reference": second, "no_ref_mask": True}
        with freesurfer_variables(settings, made.folder.parent):
            freesurfer.mri_coreg(
                reference, output=first, dof=dof, separations=(4,), ftol=1e-4, linmintol=0.01,
                implementation=implementation, **whose, **target, **run,
            )  # fmt: skip
        way, method, tools = _lta.read_way(first), "mri_coreg", (coreg,)
    if boundary is not False:
        implementation, boundary_program = port("freesurfer", "bbregister", settings)
        found, costs = out / "bbregister.lta", [out / "start.cost"]
        with freesurfer_variables(settings, made.folder.parent):
            freesurfer.bbregister(
                reference, output=found, t2=True, **begin, nolog=True, initcost=costs[0], **{f"dof{dof}": True},
                implementation=implementation, **whose, **run,
            )  # fmt: skip
        refined = _lta.read_way(found)
        distance = None if way is None else _displacement(way, refined)
        if boundary or (distance is not None and distance <= FAR):
            way, method, tools = refined, "bbregister", (*tools, boundary_program)
            costs = [*out.glob("*.mincost")]
        cost = float(costs[0].read_text("utf-8").split()[0]) if costs else None
    head = np.asarray(load_itk_linear(to_t1w).matrix, dtype=np.float64)
    # a point of the T1w goes to FreeSurfer's space first, from there to the reference's
    whole, theirs = matmul(way, head), matmul(head, way)
    apart = _displacement(whole, theirs)
    detail = "the way from FreeSurfer's space to the T1w's is multiplied on the wrong side of the way to it: "
    if settings.reproduce:
        whole = theirs
        detail += f"{apart:.3g} mm on the head's outside"
    else:
        detail += f"on its own here ({apart:.3g} mm on the head's outside)"
    if apart > 0:
        _defects.warn([("PIPE-108", "fMRIPrep init_bbreg_wf", settings.upstream_defects, detail)])
    path = out / "to_t1w.txt"
    path.write_text(_itk_linear_text(whole), encoding="utf-8", newline="\n")
    for f in out.iterdir():
        if f != path:
            shutil.rmtree(f) if f.is_dir() else f.unlink()
    return Coregistration(path, method, distance, tools, cost)


def _fsl_grid(image: Image) -> np.ndarray:
    """The matrix from scanner coordinates to FSL's millimetres (voxels times their size, the first
    axis turned round in an image whose axes are right-handed), as nitransforms computes it."""
    from larmorx.sdcflows.pepolar import _fsl_aff_adapt

    affine = np.asarray(image.affine, dtype=np.float64)
    turned, scaled = _fsl_aff_adapt(affine, image.shape)
    return matmul(matmul(turned, scaled), inv(affine))


def _from_fsl(matrix: np.ndarray, moving: Image, target: Image) -> np.ndarray:
    """An FSL matrix from ``moving`` to ``target`` as the way of the target's points to the moving
    image's in scanner coordinates (nitransforms' ``FSLLinearTransform.to_ras``, its products in their
    order: the last digit written depends on it)."""
    from larmorx.sdcflows.pepolar import _fsl_aff_adapt

    affine = np.asarray(moving.affine, dtype=np.float64)
    turned, scaled = _fsl_aff_adapt(affine, moving.shape)
    post = matmul(affine, inv(matmul(turned, scaled)))
    back = np.swapaxes(inv(np.asarray(matrix, dtype=np.float64).T), 0, 1)
    way = np.array(matmul(matmul(post, back), _fsl_grid(target)))
    way[3] = (0, 0, 0, 1)
    return way


def _displacement(a: np.ndarray, b: np.ndarray) -> float:
    """nipype's ``_calc_norm_affine``: how far apart two transforms move six points on the head's
    outside (mm, the furthest)."""
    points = np.vstack([np.hstack([np.diag([70, 70, 75]), np.diag([-70, -110, -45])]), np.ones(6)])
    return float(np.sqrt((((b - a) @ points)[:3] ** 2).sum(axis=0)).max())


# ------------------------------------------------------------------------------------------------
# Everything, in order


@dataclass(frozen=True)
class BoldFit:
    """What resampling and the confounds need of a run. ``brain``: its reference (without its bias field and, with a
    field map, without its distortion) and its mask: what the run is registered by and resampled onto;
    ``source``: the image those were made from (the motion reference, or a single-band one);
    ``to_fieldmap``: the way from the reference to the field map."""

    reference: MotionReference
    motion: HeadMotion
    source: Path
    brain: BoldBrain
    coregistration: Coregistration
    to_fieldmap: Path | None = None


def programs(cortex: bool = False) -> list[tuple[str, str, str]]:
    """The programs with a clean room and a replica, or a replica alone, that a functional run needs, and
    what for (:func:`.tools.check`); ``cortex``: with the participant's surfaces."""
    boundary = ("freesurfer", "bbregister") if cortex else ("fsl", "flirt")
    # (the replica of bbregister starts it)
    more = [("freesurfer", "tkregister2_cmdl", "the same")] if cortex else []
    return [
        ("fsl", "mcflirt", "head motion"),
        ("fsl", "bet", "the functional reference's mask"),
        ("freesurfer", "mri_coreg", "every functional run's registration to the T1w"),
        (*boundary, "the same, on the white matter's boundary"),
        *more,
    ]


def fit_bold(
    bold: Path,
    t1w: Path,
    mask: Path,
    segmentation: Path,
    template: BoldTemplate,
    work: Work,
    settings: Settings,
    *,
    sbref: Path | None = None,
    fieldmap: Fieldmap | None = None,
    metadata: Mapping[str, Any] | None = None,
    jacobian: bool = False,
    fallback_readout: float | str | None = None,
    dummy_scans: int | None = None,
    dof: int = 6,
    boundary: bool | None = None,
    start: str = "auto",
    cortex: Cortex | None = None,
) -> BoldFit:
    """fMRIPrep's ``init_bold_fit_wf``.

    ``bold``: the raw run (of several echoes the shortest); ``t1w``, ``mask``, ``segmentation``: the
    anatomy's; ``sbref``: a single-band reference, which then takes the place of the run's own for the
    mask and the registration, never for head motion; ``fieldmap``: the run's field map
    (:func:`.distortion.estimate_fieldmap`), with the run's ``metadata``, whether its brightness is corrected for the
    stretching (``jacobian``) and a readout time where they give none; ``cortex``: the participant's surfaces, on which
    the run is then registered."""
    from larmorx.pipelines.larmorprepx.distortion import unwarp_reference

    reference = work.run(motion_reference, bold, dummy_scans, settings=settings)
    motion = work.run(head_motion, reference.bold, reference.image, settings=settings)
    source = reference.image
    if sbref is not None:
        source = sbref
        if len(read(sbref).shape) > 3:
            source = work.run(motion_reference, sbref, settings=settings).image
    brain = work.run(coregistration_reference, source, template, settings=settings)
    to_fieldmap = None
    if fieldmap is not None:
        unwarped = work.run(
            unwarp_reference, bold, dict(metadata or {}), fieldmap, source, brain,
            jacobian=jacobian, fallback_readout=fallback_readout, settings=settings,
        )  # fmt: skip
        brain = BoldBrain(unwarped.image, unwarped.mask, (*brain.tools, *unwarped.tools))
        to_fieldmap = unwarped.to_fieldmap
    if cortex is not None:
        way = work.run(
            register_to_cortex, brain.image, cortex.made, cortex.way.to_t1w,
            dof=dof, boundary=boundary, start=start, settings=settings,
        )  # fmt: skip
    else:
        way = work.run(
            register_to_t1w, brain.image, t1w, mask, segmentation,
            dof=dof, boundary=boundary, settings=settings,
        )  # fmt: skip
    return BoldFit(reference, motion, source, brain, way, to_fieldmap)
