# SPDX-License-Identifier: Apache-2.0
"""The anatomy's steps: what fMRIPrep recorded for each, and larmorprepx's function run on
fMRIPrep's own input of that step.

A step has a name, what it covers, ``recorded(run)`` (its results on record, by name) and
``ours(run, settings, folder)`` (the same names, from larmorprepx). ``chain`` is the whole
anatomy from the raw images, each stage on our own results.
"""

from __future__ import annotations

from collections.abc import Callable, Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from larmorx.pipelines.larmorprepx import anatomy, brain
from larmorx.pipelines.larmorprepx._images import read, write_like
from larmorx.pipelines.larmorprepx.conform import Grid, conform, template_dimensions
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.templates import Templates, parse_space
from larmorx.pipelines.larmorprepx.work import Work
from larmorx_validation.prep import bold_steps, series_steps, surface_steps
from larmorx_validation.prep.measure import Transform
from larmorx_validation.prep.record import Recorded

__all__ = ["STEPS", "Step"]

Results = Mapping[str, Any]
TEMPLATE_WF = "anat_fit_wf/anat_template_wf"
BRAIN_WF = "anat_fit_wf/brain_extraction_wf"
ATROPOS_WF = f"{BRAIN_WF}/atropos_wf"
REGISTER = "anat_fit_wf/register_template_wf/_template_*"
SPACE = "MNI152NLin2009cAsym:res-2"


@dataclass(frozen=True)
class Step:
    """One step of the comparison."""

    name: str
    covers: str
    recorded: Callable[[Recorded], Results]
    ours: Callable[[Recorded, Settings, Path], Results]
    #: Whether the step runs a nonlinear registration (tens of minutes).
    long: bool = False
    #: Whether the step is one of the functional runs'.
    functional: bool = False


def _templates(run: Recorded) -> Templates:
    return Templates(run.run.mounts["/templateflow"])


def _numbered(name: str, items: list[Any]) -> dict[str, Any]:
    return {name if len(items) == 1 else f"{name}{i}": v for i, v in enumerate(items, 1)}


# -- the reference ------------------------------------------------------------------------------


def _grid_recorded(run: Recorded) -> Results:
    import ast

    out = run.node(f"{TEMPLATE_WF}/anat_ref_dimensions").outputs
    return {
        "zooms": ast.literal_eval(out["target_zooms"]),
        "shape": ast.literal_eval(out["target_shape"]),
        "images": len(run._paths(out["anat_valid_list"])),
    }


def _grid(run: Recorded, settings: Settings, folder: Path) -> Results:
    g = template_dimensions(run.t1w)
    return {"zooms": g.zooms, "shape": g.shape, "images": len(g.images)}


def _denoised(run: Recorded) -> list[Path]:
    return run.outputs(f"{TEMPLATE_WF}/denoise", "output_image")


def _denoise(run: Recorded, settings: Settings, folder: Path) -> Results:
    return _numbered(
        "denoised",
        [
            anatomy._denoised(t, folder / f"denoised{i}.nii.gz", settings)
            for i, t in enumerate(run.t1w)
        ],
    )


def _conformed(run: Recorded) -> list[Path]:
    return run.outputs(f"{TEMPLATE_WF}/anat_conform")


def _conform(run: Recorded, settings: Settings, folder: Path) -> Results:
    g = _grid_recorded(run)
    grid = Grid(g["zooms"], g["shape"], tuple(run.t1w))
    return _numbered(
        "conformed",
        [
            conform(d, grid, folder / f"conformed{i}.nii.gz", settings)
            for i, d in enumerate(_denoised(run))
        ],
    )


def _average_recorded(run: Recorded) -> Results:
    if len(run.t1w) == 1:
        return {}
    files = run.outputs(f"{TEMPLATE_WF}/concat_xfms", "out_xfm")
    average = run.output(f"{TEMPLATE_WF}/anat_reorient")
    mask = run.derivative("*_desc-brain_mask.nii.gz")
    return {
        "average": average,
        **_numbered("to_reference", [Transform((f,), mask) for f in files]),
    }


def _average(run: Recorded, settings: Settings, folder: Path) -> Results:
    average, transforms, _ = anatomy._average(_conformed(run), False, folder, settings)
    mask = run.derivative("*_desc-brain_mask.nii.gz")
    return {
        "average": average,
        **_numbered("to_reference", [Transform((f,), mask) for f in transforms]),
    }


def _reference(run: Recorded, settings: Settings, folder: Path) -> Results:
    made = anatomy.anatomical_reference(run.t1w, out_dir=folder, settings=settings)
    return {"reference": made.image}


# -- the brain ----------------------------------------------------------------------------------


def _first_n4(run: Recorded) -> Path:
    return run.outputs(f"{BRAIN_WF}/inu_n4", "output_image")[0]


def _n4(run: Recorded, settings: Settings, folder: Path) -> Results:
    made = brain._first_correction(run.reference, settings)
    return {"first_n4": write_like(made, read(run.reference), folder / "first_n4.nii.gz")}


def _brain_transform(run: Recorded) -> Results:
    norm = run.file(f"{BRAIN_WF}/norm")
    files = (
        norm / "anat_to_template0GenericAffine.mat",
        norm / "anat_to_template1InverseWarp.nii.gz",
    )
    mask = run.derivative("*_desc-brain_mask.nii.gz")
    return {"head_to_template": Transform(files, mask, (True, False))}


def _brain_registration(run: Recorded, settings: Settings, folder: Path) -> Results:
    corrected = read(_first_n4(run))
    template = _templates(run).brain()
    files = brain._register_to_template(
        run.reference, corrected, template, folder / "registration", settings
    )
    mask = run.derivative("*_desc-brain_mask.nii.gz")
    return {"head_to_template": Transform(tuple(files), mask, (True, False))}


def _brain_recorded(run: Recorded) -> Results:
    copied = f"{ATROPOS_WF}/copy_xform"
    return {
        "t1w": run.output(copied, "bias_corrected"),
        "mask": run.output(copied, "out_mask"),
        "brain": run.outputs(f"{ATROPOS_WF}/apply_mask")[0],
        "bias": run.output(copied, "bias_image"),
        "labels": run.output(copied, "out_segm"),
    }


def _brain_files(made: brain.Brain) -> Results:
    return {k: getattr(made, k) for k in ("t1w", "mask", "brain", "bias", "labels")}


def _refine(run: Recorded, settings: Settings, folder: Path) -> Results:
    made = brain.refine_brain(
        run.reference,
        read(_first_n4(run)),
        read(run.output(f"{BRAIN_WF}/thr_brainmask", "output_image")),
        read(run.output(f"{BRAIN_WF}/map_wmmask", "output_image")),
        out_dir=folder,
        settings=settings,
    )
    return _brain_files(made)


def _brain(run: Recorded, settings: Settings, folder: Path) -> Results:
    made = brain.extract_brain(
        run.reference, _templates(run).brain(), out_dir=folder, settings=settings
    )
    return _brain_files(made)


# -- the tissues, the templates -----------------------------------------------------------------


def _tissues_recorded(run: Recorded) -> Results:
    fast = run.file("anat_fit_wf/fast")
    csf, gm, wm = (next(fast.glob(f"*_pve_{i}.nii.gz")) for i in range(3))
    return {
        "segmentation": run.output("anat_fit_wf/lut_t1w_dseg", "out"),
        "gm": gm,
        "wm": wm,
        "csf": csf,
    }


def _tissues_files(made: anatomy.Tissues) -> Results:
    return {k: getattr(made, k) for k in ("segmentation", "gm", "wm", "csf")}


def _tissues(run: Recorded, settings: Settings, folder: Path) -> Results:
    source = run.outputs(f"{ATROPOS_WF}/apply_mask")[0]
    return _tissues_files(anatomy.segment_tissues(source, out_dir=folder, settings=settings))


def _ways(run: Recorded, to_template: Path, from_template: Path) -> Results:
    head = _templates(run).head(parse_space(SPACE), 1)
    mask = run.derivative("*_desc-brain_mask.nii.gz")
    return {
        "to_template": Transform((to_template,), head.brain_mask),
        "from_template": Transform((from_template,), mask),
    }


def _normalization_recorded(run: Recorded) -> Results:
    folder = run.file(f"{REGISTER}/registration")
    return _ways(
        run, folder / "ants_t1_to_mniComposite.h5", folder / "ants_t1_to_mniInverseComposite.h5"
    )


def _normalization(run: Recorded, settings: Settings, folder: Path) -> Results:
    source = _brain_recorded(run)
    made = anatomy.normalize(
        source["t1w"],
        source["mask"],
        _templates(run).head(parse_space(SPACE), 1),
        run.lesion,
        out_dir=folder,
        settings=settings,
    )
    return _ways(run, made.to_template, made.from_template)


def _standard_recorded(run: Recorded) -> Results:
    space = "*_space-MNI152NLin2009cAsym_res-2_"
    names = {
        "t1w": "desc-preproc_T1w",
        "mask": "desc-brain_mask",
        "segmentation": "dseg",
        "gm": "label-GM_probseg",
        "wm": "label-WM_probseg",
        "csf": "label-CSF_probseg",
    }
    return {k: run.derivative(f"{space}{v}.nii.gz") for k, v in names.items()}


def _standard_files(made: anatomy.StandardVolumes) -> Results:
    return {k: getattr(made, k) for k in ("t1w", "mask", "segmentation", "gm", "wm", "csf")}


def _standard(run: Recorded, settings: Settings, folder: Path) -> Results:
    space = parse_space(SPACE)
    made = anatomy.standard_volumes(
        run.derivative("*_desc-preproc_T1w.nii.gz"),
        run.derivative("*_desc-brain_mask.nii.gz"),
        anatomy.Tissues(
            run.derivative("*_dseg.nii.gz"),
            run.derivative("*_label-GM_probseg.nii.gz"),
            run.derivative("*_label-WM_probseg.nii.gz"),
            run.derivative("*_label-CSF_probseg.nii.gz"),
        ),
        run.derivative("*_from-T1w_to-MNI152NLin2009cAsym_mode-image_xfm.h5"),
        space,
        _templates(run).head(space, int(space.resolution)).head,
        out_dir=folder,
        settings=settings,
    )
    return _standard_files(made)


# -- everything ---------------------------------------------------------------------------------


def _chain_recorded(run: Recorded) -> Results:
    return {
        "reference": run.reference,
        **_brain_recorded(run),
        **_tissues_recorded(run),
        **_normalization_recorded(run),
        **{f"standard {k}": v for k, v in _standard_recorded(run).items()},
    }


def _chain(run: Recorded, settings: Settings, folder: Path) -> Results:
    space = parse_space(SPACE)
    work = Work(folder)
    templates = _templates(run)
    made = anatomy.fit_anatomy(
        run.t1w, [space], templates, work, settings, lesion=run.lesion, skull_strip="force"
    )
    way = made.normalization(space)
    volumes = work.run(
        anatomy.standard_volumes,
        made.brain.t1w,
        made.brain.mask,
        made.tissues,
        way.to_template,
        space,
        templates.head(space, int(space.resolution)).head,
        settings=settings,
    )
    return {
        "reference": made.reference.image,
        **_brain_files(made.brain),
        **_tissues_files(made.tissues),
        **_ways(run, way.to_template, way.from_template),
        **{f"standard {k}": v for k, v in _standard_files(volumes).items()},
    }


STEPS: tuple[Step, ...] = (
    Step("grid", "the reference's voxel size and matrix, from the raw T1w images", _grid_recorded, _grid),
    Step("denoise", "each raw T1w denoised", lambda r: _numbered("denoised", _denoised(r)), _denoise),
    Step("conform", "each denoised T1w in RAS on the reference's grid", lambda r: _numbered("conformed", _conformed(r)), _conform),
    Step("average", "several T1w images registered and averaged", _average_recorded, _average),
    Step("reference", "the T1w reference from the raw images (the four steps and the header's check)", lambda r: {"reference": r.reference}, _reference),
    Step("first-n4", "the first bias field, from the reference", lambda r: {"first_n4": _first_n4(r)}, _n4),
    Step("brain-registration", "the head to OASIS30ANTs, from the first bias field's result", _brain_transform, _brain_registration, long=True),
    Step("brain-mask", "Atropos, the mask and the final bias field, from the first bias field's result and the template's mapped mask and white matter", _brain_recorded, _refine),
    Step("brain", "the whole brain extraction, from the reference", _brain_recorded, _brain, long=True),
    Step("tissues", "FAST, from the brain", _tissues_recorded, _tissues),
    Step("normalization", "the T1w to MNI152NLin2009cAsym, from the T1w and its mask", _normalization_recorded, _normalization, long=True),
    Step("standard", "the outputs at 2 mm in MNI152NLin2009cAsym, from the derivatives", _standard_recorded, _standard),
    Step("chain", "everything from the raw images, each stage on our own results", _chain_recorded, _chain, long=True),
    *(Step(*step) for step in surface_steps.STEPS),
    *(
        Step(name, covers, bold_steps._all(recorded), bold_steps._each(ours), long, functional=True)
        for name, covers, recorded, ours, long in (*bold_steps.STEPS, *surface_steps.BOLD_STEPS, *series_steps.STEPS)
    ),
    Step(*series_steps.FIELDMAPS, functional=True),
)  # fmt: skip
