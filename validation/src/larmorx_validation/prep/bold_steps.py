# SPDX-License-Identifier: Apache-2.0
"""The functional steps of the comparison: what fMRIPrep recorded for every functional run of a
participant, and larmorprepx's function run on fMRIPrep's own input of that step.

A result's name begins with its run's (``task_rest: motion``).
"""

from __future__ import annotations

import ast
import json
from collections.abc import Callable
from pathlib import Path
from typing import Any

from larmorx.pipelines.larmorprepx import bold
from larmorx.pipelines.larmorprepx._images import read
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.templates import Templates
from larmorx.pipelines.larmorprepx.work import Work
from larmorx_validation.prep.record import Recorded

__all__ = ["STEPS"]

FIT = "bold_{}_wf/bold_fit_wf"
MASK = f"{FIT}/enhance_and_skullstrip_bold_wf"
COREG = f"{FIT}/bold_reg_wf/fsl_bbr_wf"
STC = "bold_{}_wf/bold_native_wf/bold_stc_wf"

One = Callable[[Recorded, str], dict[str, Any]]
Ours = Callable[[Recorded, str, Settings, Path], dict[str, Any]]


def _all(one: One) -> Callable[[Recorded], dict[str, Any]]:
    """``one`` for every functional run."""

    def every(run: Recorded) -> dict[str, Any]:
        return {f"{b}: {k}": v for b in run.bold_runs for k, v in one(run, b).items()}

    return every


def _each(ours: Ours) -> Callable[[Recorded, Settings, Path], dict[str, Any]]:
    def every(run: Recorded, settings: Settings, folder: Path) -> dict[str, Any]:
        out = {}
        for b in run.bold_runs:
            place = folder / b
            place.mkdir(parents=True)
            out |= {f"{b}: {k}": v for k, v in ours(run, b, settings, place).items()}
        return out

    return every


def _templates(run: Recorded) -> Templates:
    return Templates(run.run.mounts["/templateflow"])


# -- the motion reference -----------------------------------------------------------------------


def _dummies(run: Recorded, b: str) -> Any:
    return run.node(f"{FIT.format(b)}/hmc_boldref_wf/validation_and_dummies_wf/get_dummy")


def _raw(run: Recorded, b: str) -> Path:
    found = run.input(_dummies(run, b), "in_file")
    assert found is not None
    return found


def _reference_recorded(run: Recorded, b: str) -> dict[str, Any]:
    return {
        "dummy scans": int(_dummies(run, b).outputs["n_dummy"]),
        "boldref": run.output(f"{FIT.format(b)}/hmc_boldref_wf/gen_avg"),
    }


def _reference(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    made = bold.motion_reference(_raw(run, b), out_dir=folder, settings=settings)
    return {"dummy scans": made.detected, "boldref": made.image}


# -- head motion --------------------------------------------------------------------------------


def _checked(run: Recorded, b: str) -> Path:
    return run.output(f"{FIT.format(b)}/hmc_boldref_wf/validation_and_dummies_wf/val_bold")


def _hmc_reference(run: Recorded, b: str) -> Path:
    found = run.input(run.node(f"{FIT.format(b)}/bold_hmc_wf/mcflirt"), "ref_file")
    assert found is not None
    return found


def _motion_recorded(run: Recorded, b: str) -> dict[str, Any]:
    return {"motion": run.file(f"{FIT.format(b)}/bold_hmc_wf/fsl2itk/mat2itk.txt")}


def _motion(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    made = bold.head_motion(
        _checked(run, b), _hmc_reference(run, b), out_dir=folder, settings=settings
    )
    return {"motion": made.transforms}


# -- slice timing -------------------------------------------------------------------------------


def _echoes(run: Recorded, b: str) -> list[str]:
    """The folders of each echo's nodes below ``bold_native_wf`` (one, empty, for a single echo; none
    for a run without slice times)."""
    if not list(run.subject.glob(STC.format(b))):
        return []
    found = sorted(p.name for p in run.subject.glob(f"{STC.format(b)}/_echoidx_*"))
    return [f"/{name}" for name in found] or [""]


def _slices_recorded(run: Recorded, b: str) -> dict[str, Any]:
    return {
        "slice timing" if not e else f"slice timing, echo {i}": run.output(
            f"{STC.format(b)}{e}/copy_xform"
        )
        for i, e in enumerate(_echoes(run, b), 1)
    }


def _slices(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    out = {}
    for i, e in enumerate(_echoes(run, b), 1):
        node = run.node(f"{STC.format(b)}{e}/slice_timing_correction")
        place = folder / str(i)
        place.mkdir()
        out["slice timing" if not e else f"slice timing, echo {i}"] = bold.correct_slice_timing(
            run.output(f"bold_{b}_wf/bold_native_wf{e}/validate_bold"),
            ast.literal_eval(node.inputs["slice_timing"]),
            float(node.inputs["tr"].removesuffix("s")),
            direction=node.inputs["slice_encoding_direction"],
            dummy_scans=int(node.inputs["ignore"]),
            out_dir=place,
            settings=settings,
        )
    return out


# -- the coregistration reference ---------------------------------------------------------------


def _expected_recorded(run: Recorded, b: str) -> dict[str, Any]:
    return {"expected brain": run.output(f"{MASK.format(b)}/map_brainmask", "output_image")}


def _expected(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    from larmorx.pipelines.larmorprepx._images import write_like

    reference = _hmc_reference(run, b)
    laid = bold._expected_brain(
        reference, _templates(run).bold(), folder / "registration", settings
    )
    return {"expected brain": write_like(laid, read(reference), folder / "expected.nii.gz")}


def _bias_recorded(run: Recorded, b: str) -> dict[str, Any]:
    return {"without bias": run.output(f"{MASK.format(b)}/n4_correct", "output_image")}


def _bias(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    source = run.input(run.node(f"{MASK.format(b)}/n4_correct"), "input_image")
    assert source is not None
    expected = read(run.output(f"{MASK.format(b)}/fix_header"))
    return {"without bias": bold._without_bias(source, expected, folder / "image.nii.gz", settings)}


def _mask_recorded(run: Recorded, b: str) -> dict[str, Any]:
    return {"mask": run.output(f"{MASK.format(b)}/combine_masks")}


def _mask(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    source = run.output(f"{MASK.format(b)}/n4_correct", "output_image")
    return {"mask": bold._brain_mask(source, folder / "mask.nii.gz", settings)[0]}


# -- the registration to the T1w ----------------------------------------------------------------


def _coreg_recorded(run: Recorded, b: str) -> dict[str, Any]:
    fallback = run.node(f"{COREG.format(b)}/compare_transforms").outputs["out"] == "True"
    return {
        "to T1w": run.output(f"{COREG.format(b)}/xfm2itk", "out_xfm"),
        "method": "mri_coreg" if fallback else "flirt",
    }


def _coreg(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    source = run.input(run.node(f"{COREG.format(b)}/flt_bbr"), "in_file")
    assert source is not None
    made = bold.register_to_t1w(
        source,
        run.derivative("*_desc-preproc_T1w.nii.gz"),
        run.derivative("*_desc-brain_mask.nii.gz"),
        run.derivative("*_dseg.nii.gz"),
        out_dir=folder,
        settings=settings,
    )
    (folder / "distance.json").write_text(json.dumps(made.distance), "utf-8")
    return {"to T1w": made.transform, "method": made.method}


# -- everything ---------------------------------------------------------------------------------


def _fit_recorded(run: Recorded, b: str) -> dict[str, Any]:
    if list(run.subject.glob(f"{FIT.format(b)}/fmapreg_wf")):  # its reference is unwarped first
        return {}
    return {
        **_reference_recorded(run, b),
        **_motion_recorded(run, b),
        **_bias_recorded(run, b),
        **_mask_recorded(run, b),
        **_coreg_recorded(run, b),
    }


def _fit(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    if not _fit_recorded(run, b):
        return {}
    source = run.input(run.node(f"{MASK.format(b)}/n4_correct"), "input_image")
    assert source is not None
    made = bold.fit_bold(
        _raw(run, b),
        run.derivative("*_desc-preproc_T1w.nii.gz"),
        run.derivative("*_desc-brain_mask.nii.gz"),
        run.derivative("*_dseg.nii.gz"),
        _templates(run).bold(),
        Work(folder),
        settings,
        sbref=source if "sbref" in source.name else None,
    )
    return {
        "dummy scans": made.reference.detected,
        "boldref": made.reference.image,
        "motion": made.motion.transforms,
        "without bias": made.brain.image,
        "mask": made.brain.mask,
        "to T1w": made.coregistration.transform,
        "method": made.coregistration.method,
    }


STEPS = (
    ("bold-reference", "the functional run's dummy scans and its motion reference, from the raw run", _reference_recorded, _reference, False),
    ("bold-motion", "head motion, from the checked run and its reference", _motion_recorded, _motion, False),
    ("bold-slices", "slice timing, from the checked run", _slices_recorded, _slices, False),
    ("bold-expected", "the template's brain on the motion reference (an affine registration)", _expected_recorded, _expected, False),
    ("bold-bias", "the reference's bias field, from where the template expects the brain", _bias_recorded, _bias, False),
    ("bold-mask", "the reference's brain mask, from the image without its bias field", _mask_recorded, _mask, False),
    ("bold-t1w", "the coregistration reference to the T1w, from the derivatives", _coreg_recorded, _coreg, False),
    ("bold-chain", "a run without a field map from the raw run, on fMRIPrep's anatomy, each stage on our own results", _fit_recorded, _fit, True),
)  # fmt: skip
