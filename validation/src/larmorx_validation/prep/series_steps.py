# SPDX-License-Identifier: Apache-2.0
"""The second half of the functional steps: the field maps, a run's distortion, its series in every
space, the confounds, and the whole run as its files (:mod:`.bold_steps` has the first half).

The recorded results are fMRIPrep's derivatives, by the end of their names (``desc-preproc_bold``,
``space-T1w_desc-brain_mask``); the recorded inputs come from the nodes' reports.
"""

from __future__ import annotations

import ast
import re
from functools import cache
from pathlib import Path
from typing import Any

from larmorx.pipelines.larmorprepx import anatomy, bold, distortion, functional, series
from larmorx.pipelines.larmorprepx.brain import Brain
from larmorx.pipelines.larmorprepx.derivatives import Derivatives
from larmorx.pipelines.larmorprepx.distortion import Correction, Fieldmap, Head
from larmorx.pipelines.larmorprepx.participants import BoldRun
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.templates import Templates, parse_space
from larmorx.pipelines.larmorprepx.work import Work
from larmorx_validation.prep.bold_steps import FIT, MASK, _files, _raw
from larmorx_validation.prep.record import Recorded

__all__ = ["FIELDMAPS", "STEPS"]

NATIVE = "bold_{}_wf/bold_native_wf"
SPACE = "MNI152NLin2009cAsym:res-2"
STD = "space-MNI152NLin2009cAsym_res-2_"


def _templates(run: Recorded) -> Templates:
    return Templates(run.run.mounts["/templateflow"])


def _echo_nodes(run: Recorded, b: str) -> list[str]:
    found = sorted(p.name for p in run.subject.glob(f"{NATIVE.format(b)}/_echoidx_*"))
    return [f"/{name}" for name in found] or [""]


@cache
def _layout(run: Recorded) -> Any:
    from larmorx.pipelines.larmorprepx.estimators import fmriprep_layout

    label = re.search(r"--participant-label (\S+)", run.run.arguments)
    return fmriprep_layout(run.run.mounts["/data"], [label[1]] if label else None)


def _bold_run(run: Recorded, b: str) -> BoldRun:
    """A run as larmorprepx finds it in the dataset."""
    raw = _raw(run, b)
    for found in _runs(run):
        if found.file == raw:
            return found
    raise FileNotFoundError(f"{run.name}: larmorprepx does not find {raw.name} as a run")


@cache
def _runs(run: Recorded) -> list[BoldRun]:
    from larmorx.pipelines.larmorprepx.participants import collect, functional_runs, groups

    layout = _layout(run)
    label = re.search(r"--participant-label (\S+)", run.run.arguments)
    (group,) = groups(layout, [label[1]] if label else [])
    return functional_runs(layout, collect(layout, group))


# -- the field maps -----------------------------------------------------------------------------


def _maps_recorded(run: Recorded) -> dict[str, Any]:
    out = {}
    for path in sorted((run.run.root / "out").rglob("fmap/*_fmapid-*.nii.gz")):
        name, what = re.search(r"fmapid-([^_]+)_(.+)\.nii\.gz", path.name).groups()  # type: ignore[union-attr]
        out[f"{name}: {what.replace('desc-brain_mask', 'mask')}"] = path
    return out


def _estimators(
    run: Recorded, settings: Settings
) -> tuple[dict[str, distortion.Estimator], dict[Path, str]]:
    syn = "--use-syn-sdc" in run.run.arguments
    label = re.search(r"--participant-label (\S+)", run.run.arguments)
    runs = [r.echoes for r in _runs(run)]
    return distortion.find_estimators(
        _layout(run), label[1] if label else "", None, runs, without_fieldmap=syn, settings=settings
    )


def _head(run: Recorded, estimator: distortion.Estimator) -> Head | None:
    """fMRIPrep's anatomy, for a field map made from it."""
    if estimator.kind != "ANAT":
        return None
    return Head(
        run.derivative("*_desc-preproc_T1w.nii.gz"),
        run.derivative("*_desc-brain_mask.nii.gz"),
        run.derivative("*_from-MNI152NLin2009cAsym_to-T1w_mode-image_xfm.h5"),
    )


def _maps(run: Recorded, settings: Settings, folder: Path) -> dict[str, Any]:
    out = {}
    for name, estimator in _estimators(run, settings)[0].items():
        head = _head(run, estimator)
        place = folder / name
        place.mkdir(parents=True)
        made = distortion.estimate_fieldmap(estimator, head, out_dir=place, settings=settings)
        for path in made.files:
            if path.suffix != ".json":
                what = re.search(r"fmapid-([^_]+)_(.+)\.nii\.gz", path.name)
                assert what is not None
                key = f"{what[1]}: {what[2].replace('desc-brain_mask', 'mask')}"
                out[key] = path
    return out


FIELDMAPS = ("fieldmaps", "the participant's field maps, from the raw images", _maps_recorded, _maps, False)  # fmt: skip


def _fieldmap(run: Recorded, b: str) -> Fieldmap | None:
    """The field map fMRIPrep gave a run."""
    if not list(run.subject.glob(f"{FIT.format(b)}/fmap_select")):
        return None
    node = run.node(f"{FIT.format(b)}/fmap_select")
    name = node.inputs["key"]
    reference, mask = (run._paths(node.outputs[k])[0] for k in ("fmap_ref", "fmap_mask"))
    image = next(reference.parent.glob(re.sub(r"_desc-.*", "_desc-preproc_fieldmap.nii.gz", reference.name)))  # fmt: skip
    method = node.outputs["sdc_method"]
    kind = next(
        (
            k
            for word, k in (("PEB", "PEPOLAR"), ("FLB", "ANAT"), ("phase", "PHASEDIFF"))
            if word in method
        ),
        "MAPPED",
    )  # fmt: skip
    return Fieldmap(
        name=name,
        kind=kind,
        method=method,
        image=image,
        reference=reference,
        coefficients=tuple(run._paths(node.outputs["fmap_coeff"])),
        mask=mask,
        folder=run.run.root / "out",
        files=(),
    )


def _jacobian(run: Recorded, b: str) -> bool:
    return run.node(f"{FIT.format(b)}/unwarp_boldref").inputs["jacobian"] == "True"


# -- the run's distortion -----------------------------------------------------------------------


def _unwarp_recorded(run: Recorded, b: str) -> dict[str, Any]:
    if _fieldmap(run, b) is None:
        return {}
    files = _files(run, b)
    way = next(v for k, v in files.items() if k.endswith("desc-fmap_xfm"))
    return {
        "to field map": way,
        "unwarped reference": files["desc-coreg_boldref"],
        "final mask": files["desc-brain_mask"],
    }


def _unwarp(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    fieldmap = _fieldmap(run, b)
    if fieldmap is None:
        return {}
    source = run.input(run.node(f"{MASK.format(b)}/n4_correct"), "input_image")
    assert source is not None
    made = distortion.unwarp_reference(
        _raw(run, b),
        dict(_bold_run(run, b).metadata[0]),
        fieldmap,
        source,
        bold.BoldBrain(
            run.output(f"{MASK.format(b)}/n4_correct", "output_image"),
            run.output(f"{MASK.format(b)}/combine_masks"),
        ),
        jacobian=_jacobian(run, b),
        out_dir=folder,
        settings=settings,
    )
    return {
        "to field map": made.to_fieldmap,
        "unwarped reference": made.image,
        "final mask": made.mask,
    }


# -- the series ---------------------------------------------------------------------------------


def _correction(run: Recorded, b: str) -> Correction | None:
    fieldmap = _fieldmap(run, b)
    if fieldmap is None:
        return None
    way = _unwarp_recorded(run, b)["to field map"]
    return Correction(fieldmap, way, dict(_bold_run(run, b).metadata[0]), _jacobian(run, b))


def _moves(run: Recorded, b: str) -> Path:
    return _files(run, b)["from-orig_to-boldref_mode-image_desc-hmc_xfm"]


def _name(e: str, i: int, what: str) -> str:
    return f"{what}, echo {i}" if e else what


def _native_recorded(run: Recorded, b: str) -> dict[str, Any]:
    nodes = _echo_nodes(run, b)
    return {
        _name(e, i, "own space"): run.output(f"{NATIVE.format(b)}{e}/boldref_bold")
        for i, e in enumerate(nodes, 1)
    }


def _native(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    out = {}
    for i, e in enumerate(_echo_nodes(run, b), 1):
        source = run.input(run.node(f"{NATIVE.format(b)}{e}/boldref_bold"), "in_file")
        assert source is not None
        place = folder / str(i)
        place.mkdir()
        made = series.native_series(
            source, _raw(run, b), _files(run, b)["desc-coreg_boldref"], _moves(run, b),
            _correction(run, b), out_dir=place, settings=settings,
        )  # fmt: skip
        out[_name(e, i, "own space")] = made.image
    return out


def _echoes_recorded(run: Recorded, b: str) -> dict[str, Any]:
    if len(_echo_nodes(run, b)) < 2:
        return {}
    node = f"{NATIVE.format(b)}/bold_t2smap_wf/t2smap_node"
    return {"combined": run.output(node, "optimal_comb"), "T2*": run.output(node, "t2star_map")}


def _echoes(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    if len(_echo_nodes(run, b)) < 2:
        return {}
    node = run.node(f"{NATIVE.format(b)}/bold_t2smap_wf/t2smap_node")
    made = series.combine_echoes(
        run._paths(node.inputs["in_files"]),
        ast.literal_eval(node.inputs["echo_times"]),
        _files(run, b)["desc-brain_mask"],
        out_dir=folder,
        settings=settings,
    )
    return {"combined": made.image, "T2*": made.t2star}


PARTS = {"desc-preproc_bold": "image", "boldref": "reference", "desc-brain_mask": "mask", "T2starmap": "t2star"}  # fmt: skip


def _space_recorded(run: Recorded, b: str) -> dict[str, Any]:
    files = _files(run, b)
    return {
        f"{space}{k}": files[f"{space}{k}"]
        for space in ("space-T1w_", STD)
        for k in PARTS
        if f"{space}{k}" in files
    }


def _space(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    files, templates, space = _files(run, b), _templates(run), parse_space(SPACE)
    head = templates.head(space, 2)
    several = len(_echo_nodes(run, b)) > 1
    decay = _echoes_recorded(run, b).get("T2*")
    out = {}
    for name, target, mask, way in (
        ("space-T1w_", run.derivative("*_desc-preproc_T1w.nii.gz"), run.derivative("*_desc-brain_mask.nii.gz"), None),
        (STD, head.head, head.brain_mask, run.derivative("*_from-T1w_to-MNI152NLin2009cAsym_mode-image_xfm.h5")),
    ):  # fmt: skip
        if name == "space-T1w_":
            node = f"bold_{b}_wf/bold_anat_wf/resample"
        else:
            node = f"bold_{b}_wf/bold_std_wf/_in_tuple_*/resample"
        source = run.input(run.node(node), "in_file")
        assert source is not None
        place = folder / name
        place.mkdir()
        made = series.series_in_space(
            source, files["desc-coreg_boldref"], files["desc-brain_mask"], target, mask,
            files["from-boldref_to-T1w_mode-image_desc-coreg_xfm"], way,
            None if several else _moves(run, b), None if several else _correction(run, b),
            native=way is None, t2star=decay,
            out_dir=place, settings=settings,
        )  # fmt: skip
        out |= {f"{name}{k}": getattr(made, v) for k, v in PARTS.items() if getattr(made, v)}
    return out


# -- the confounds ------------------------------------------------------------------------------


def _confounds_recorded(run: Recorded, b: str) -> dict[str, Any]:
    return {"confounds": _files(run, b)["desc-confounds_timeseries"]}


def _tissues(run: Recorded) -> tuple[Path, Path, Path]:
    gm, wm, csf = (run.derivative(f"*_label-{k}_probseg.nii.gz") for k in ("GM", "WM", "CSF"))
    return gm, wm, csf


def _confounds(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    files = _files(run, b)
    source = run.input(run.node(f"bold_{b}_wf/bold_confounds_wf/dvars"), "in_file")
    assert source is not None
    skip = run.node(f"bold_{b}_wf/bold_confounds_wf/tcompcor").inputs["ignore_initial_volumes"]
    made = series.confounds(
        source, files["desc-brain_mask"], files["desc-hmc_boldref"], _moves(run, b), int(skip),
        run.derivative("*_desc-brain_mask.nii.gz"), _tissues(run),
        files["from-boldref_to-T1w_mode-image_desc-coreg_xfm"],
        _bold_run(run, b).metadata[0].get("RepetitionTime"),
        reconstructed="--fs-no-reconall" not in run.run.arguments, out_dir=folder, settings=settings,
    )  # fmt: skip
    return {"confounds": made.table}


# -- the whole run ------------------------------------------------------------------------------


def _anatomy(run: Recorded, folder: Path) -> anatomy.Anatomy:
    """fMRIPrep's anatomy, as larmorprepx's functional part reads its own (``folder``: for a copy of what its programs
    must find)."""
    from larmorx_validation.prep.surface_steps import cortex

    t1w, mask = (run.derivative(f"*_desc-{k}.nii.gz") for k in ("preproc_T1w", "brain_mask"))
    return anatomy.Anatomy(
        anatomy.Reference(t1w, tuple(run.t1w), (), (), (1, 1, 1), (1, 1, 1), None),
        Brain(t1w, mask, t1w, t1w, t1w),
        anatomy.Tissues(run.derivative("*_dseg.nii.gz"), *_tissues(run)),
        (
            anatomy.Normalization(
                "MNI152NLin2009cAsym",
                run.derivative("*_from-T1w_to-MNI152NLin2009cAsym_mode-image_xfm.h5"),
                run.derivative("*_from-MNI152NLin2009cAsym_to-T1w_mode-image_xfm.h5"),
                "",
            ),
        ),
        False,
        cortex(run, folder),
    )


def _below(run: Recorded, made: anatomy.Anatomy) -> functional.OnCortex | None:
    """What a run's CIFTI file needs, when fMRIPrep wrote one."""
    from larmorx_validation.prep.surface_steps import _fslr

    if made.cortex is None:
        return None
    head = _templates(run).head(parse_space("MNI152NLin6Asym:res-2"), 2)
    way = run.derivative("*_from-T1w_to-MNI152NLin6Asym_mode-image_xfm.h5")
    return functional.OnCortex(_fslr(run), head.brain_mask, way)


def _whole_recorded(run: Recorded, b: str) -> dict[str, Any]:
    files = _files(run, b)
    out = dict(sorted(files.items()))
    return out | {
        f"{k}.json": p.parent / (p.name.split(".", 1)[0] + ".json") for k, p in files.items()
    }


def _whole(
    run: Recorded, b: str, settings: Settings, folder: Path, own_map: bool = False
) -> dict[str, Any]:
    """The run from the raw images to its files, on fMRIPrep's anatomy and field map (``own_map``: on
    larmorprepx's own field map)."""
    templates, space = _templates(run), parse_space(SPACE)
    made, this = _anatomy(run, folder), _bold_run(run, b)
    out = Derivatives(folder / "out", templates, settings, Path(run.run.mounts["/data"]))
    work, fieldmap, files = Work(folder / "work"), _fieldmap(run, b), {}
    if own_map:
        found, of_run = _estimators(run, settings)
        estimator = found[of_run[this.file]]
        fieldmap, written = out.fieldmap(
            work.run(
                distortion.estimate_fieldmap, estimator, _head(run, estimator), settings=settings
            )
        )
        name = fieldmap.image.name
        files["field map"] = next(p for k, p in written.files.items() if k == name)
    target = functional.Target(
        space, templates.head(space, 2), made.normalization(space).to_template
    )
    functional.process_run(
        this, made, fieldmap, templates.bold(), out, work,
        functional.Options(), settings, native=True, in_t1w=True, targets=[target],
        cifti=_below(run, made),
    )  # fmt: skip
    root = folder / "out" / this.file.parent.relative_to(run.run.mounts["/data"])
    theirs = _whole_recorded(run, b)
    return files | {
        k: root / v.name if (root / v.name).is_file() else None for k, v in theirs.items()
    }


def _own_map_recorded(run: Recorded, b: str) -> dict[str, Any]:
    fieldmap = _fieldmap(run, b)
    return {"field map": fieldmap.image, **_whole_recorded(run, b)} if fieldmap else {}


def _own_map(run: Recorded, b: str, settings: Settings, folder: Path) -> dict[str, Any]:
    return _whole(run, b, settings, folder, True) if _fieldmap(run, b) else {}


STEPS = (
    ("bold-unwarp", "the run's way to its field map, its reference without the distortion and the final mask", _unwarp_recorded, _unwarp, False),
    ("bold-native", "each echo's series in the run's own space, from the slice-timed one", _native_recorded, _native, False),
    ("bold-echoes", "the echoes combined, and T2*", _echoes_recorded, _echoes, False),
    ("bold-space", "the series, reference, mask and T2* in the T1w's space and the template's", _space_recorded, _space, False),
    ("bold-confounds", "the table of confounds, from the series in the run's own space", _confounds_recorded, _confounds, False),
    ("bold-chain", "a run from the raw images to all its files, on fMRIPrep's anatomy and field map", _whole_recorded, _whole, True),
    ("bold-chain-map", "the same with larmorprepx's own field map, for the runs that have one", _own_map_recorded, _own_map, True),
)  # fmt: skip
