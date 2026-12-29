# SPDX-License-Identifier: Apache-2.0
"""The surface part's steps: what fMRIPrep recorded from FreeSurfer's reconstruction on, and larmorprepx's function run on
fMRIPrep's own input of each (the three runs with surfaces: ``fmriprep-25.2.6-yardstick/*-surfaces``).

The FreeSurfer folder is the recorded one, read only: no program runs in it.
"""

from __future__ import annotations

import shutil
from dataclasses import replace
from functools import cache
from pathlib import Path
from typing import Any

from larmorx.pipelines.larmorprepx import bold, grayordinates, surfaces
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.templates import Templates
from larmorx_validation.prep import bold_steps
from larmorx_validation.prep.record import Recorded

__all__ = ["BOLD_STEPS", "STEPS"]

FIT = "anat_fit_wf"
Results = dict[str, Any]


def _made(run: Recorded) -> surfaces.Reconstruction:
    (folder,) = (run.run.root / "out" / "sourcedata" / "freesurfer").glob("sub-*")
    return surfaces.reconstruction(folder)


def _has(run: Recorded) -> bool:
    return (run.run.root / "out" / "sourcedata" / "freesurfer").is_dir()


def _pair(run: Recorded, name: str) -> surfaces.Pair:
    """Both hemispheres' derivative: ``name`` follows ``hemi-L_``."""
    folder = run.derivative("*_desc-preproc_T1w.nii.gz").parent
    left, right = (next(iter(folder.glob(f"*_hemi-{h}_{name}"))) for h in "LR")
    return left, right


def _named(name: str, pair: surfaces.Pair) -> Results:
    return {f"{name} {h}": p for h, p in zip("LR", pair, strict=True)}


def _t1w(run: Recorded) -> Path:
    return run.derivative("*_desc-preproc_T1w.nii.gz")


def _to_t1w(run: Recorded) -> Path:
    return run.derivative("*_from-fsnative_to-T1w_mode-image_xfm.txt")


@cache
def _fslr(run: Recorded) -> Any:
    """fsLR's files, from TemplateFlow's client and larmorx's data cache: the recorded runs' own template folder has no
    fsaverage sphere (sMRIPrep brings its own copy of it)."""
    return Templates().fslr()


# -- FreeSurfer's head, the mask, the segmentations -----------------------------------------------


def _way_recorded(run: Recorded) -> Results:
    if not _has(run):
        return {}
    back = run.derivative("*_from-T1w_to-fsnative_mode-image_xfm.txt")
    return {"to T1w": _to_t1w(run), "from T1w": back}


def _way(run: Recorded, settings: Settings, folder: Path) -> Results:
    made = surfaces.register_reconstruction(
        _made(run)["mri/T1.mgz"], run.reference, out_dir=folder, settings=settings
    )
    return {"to T1w": made.to_t1w, "from T1w": made.from_t1w}


ATROPOS = f"{FIT}/brain_extraction_wf/atropos_wf/copy_xform"


def _mask_recorded(run: Recorded) -> Results:
    if not _has(run):
        return {}
    return {
        "refined mask": run.output(f"{FIT}/refinement_wf/refine"),
        "refined brain": run.output(f"{FIT}/applyrefined"),
    }


def _mask(run: Recorded, settings: Settings, folder: Path) -> Results:
    made = _made(run)
    found = surfaces.refine_brain_mask(
        run.output(ATROPOS, "bias_corrected"),
        run.output(ATROPOS, "out_segm"),
        made["mri/aseg.mgz"],
        made["mri/T1.mgz"],
        _to_t1w(run),
        out_dir=folder,
        settings=settings,
    )
    return {"refined mask": found.mask, "refined brain": found.brain}


def _segs_recorded(run: Recorded) -> Results:
    if not _has(run):
        return {}
    return {
        k: run.derivative(f"*_desc-{v}_dseg.nii.gz") for k, v in (("aseg labels", "aseg"), ("aparc labels", "aparcaseg"))
    }  # fmt: skip


def _segs(run: Recorded, settings: Settings, folder: Path) -> Results:
    made, out = _made(run), {}
    for name, file in (("aseg labels", "mri/aseg.mgz"), ("aparc labels", "mri/aparc+aseg.mgz")):
        place = folder / name.split()[0]
        place.mkdir()
        out[name] = surfaces.segmentation_on_t1w(
            made[file], made["mri/T1.mgz"], _t1w(run), _to_t1w(run), out_dir=place, settings=settings
        )  # fmt: skip
    return out


# -- the surfaces ---------------------------------------------------------------------------------

FILES = {
    "white": "white.surf.gii",
    "pial": "pial.surf.gii",
    "midthickness": "midthickness.surf.gii",
    "inflated": "inflated.surf.gii",
    "sphere": "sphere.surf.gii",
    "registration": "space-fsaverage_desc-reg_sphere.surf.gii",
    "thickness": "thickness.shape.gii",
    "sulc": "sulc.shape.gii",
    "curvature": "curv.shape.gii",
}


def _surfaces_recorded(run: Recorded) -> Results:
    if not _has(run):
        return {}
    return {k: v for n, f in FILES.items() for k, v in _named(n, _pair(run, f)).items()}


def _surfaces(run: Recorded, settings: Settings, folder: Path) -> Results:
    found = surfaces.native_surfaces(_made(run), _to_t1w(run), out_dir=folder, settings=settings)
    return {k: v for n in FILES for k, v in _named(n, getattr(found, n)).items()}


def _middle_recorded(run: Recorded) -> Results:
    return _named("midthickness", _pair(run, FILES["midthickness"])) if _has(run) else {}


def _middle(run: Recorded, settings: Settings, folder: Path) -> Results:
    """The middle surface made again: the recorded folder holds the one fMRIPrep put there."""
    made = _made(run)
    made = replace(made, files={k: v for k, v in made.files.items() if "mid" not in k})
    found = surfaces.native_surfaces(made, _to_t1w(run), out_dir=folder, settings=settings)
    return _named("midthickness", found.midthickness)


def _native(run: Recorded) -> surfaces.Surfaces:
    return surfaces.Surfaces(**{n: _pair(run, f) for n, f in FILES.items()})


def _ribbon_recorded(run: Recorded) -> Results:
    if not _has(run):
        return {}
    return {
        "ribbon mask": run.derivative("*_desc-ribbon_mask.nii.gz"),
        **_named("cortex", _pair(run, "desc-cortex_mask.label.gii")),
    }


def _ribbon(run: Recorded, settings: Settings, folder: Path) -> Results:
    s = _native(run)
    ribbon = surfaces.cortical_ribbon(_t1w(run), s.white, s.pial, out_dir=folder, settings=settings)
    cortex = surfaces.cortex_masks(s.midthickness, s.thickness, out_dir=folder, settings=settings)
    return {"ribbon mask": ribbon, **_named("cortex", cortex)}


def _fslr_way_recorded(run: Recorded) -> Results:
    return _named("fsLR sphere", _pair(run, "space-fsLR_desc-reg_sphere.surf.gii")) if _has(run) else {}  # fmt: skip


def _fslr_way(run: Recorded, settings: Settings, folder: Path) -> Results:
    made = surfaces.register_to_fslr(
        _native(run).registration, _fslr(run), out_dir=folder, settings=settings
    )
    return _named("fsLR sphere", made)


def _sphere(run: Recorded) -> surfaces.Pair:
    """The sphere fMRIPrep went on with: MSM's."""
    return _pair(run, "space-fsLR_desc-msmsulc_sphere.surf.gii")


def _folds_recorded(run: Recorded) -> Results:
    return _named("refined fsLR sphere", _sphere(run)) if _has(run) else {}


def _folds(run: Recorded, settings: Settings, folder: Path) -> Results:
    s = _native(run)
    before = _pair(run, "space-fsLR_desc-reg_sphere.surf.gii")
    made = surfaces.refine_by_folds(
        s.sphere, s.sulc, before, _fslr(run), out_dir=folder, settings=settings
    )
    return _named("refined fsLR sphere", made.sphere)


def _on_fslr_recorded(run: Recorded) -> Results:
    if not _has(run):
        return {}
    out: Results = {}
    for name in ("white", "pial", "midthickness"):
        out |= _named(f"{name} on fsLR", _pair(run, f"space-fsLR_den-32k_{name}.surf.gii"))
    folder = _t1w(run).parent
    for name in ("curv", "sulc", "thickness"):
        (out[f"{name} on fsLR"],) = folder.glob(f"*_space-fsLR_den-91k_{name}.dscalar.nii")
    return out


def _on_fslr(run: Recorded, settings: Settings, folder: Path) -> Results:
    s, template, sphere = _native(run), _fslr(run), _sphere(run)
    made = surfaces.surfaces_on_fslr(
        s.white, s.pial, s.midthickness, sphere, template, out_dir=folder, settings=settings
    )
    maps = surfaces.maps_on_fslr(
        s, _pair(run, "desc-cortex_mask.label.gii"), sphere,
        _pair(run, "space-fsLR_den-32k_midthickness.surf.gii"), template,
        subject=_t1w(run).name.split("_")[0], out_dir=folder, settings=settings,
    )  # fmt: skip
    out: Results = {}
    for name in ("white", "pial", "midthickness"):
        out |= _named(f"{name} on fsLR", getattr(made, name))
    return out | {
        "curv on fsLR": maps.curvature,
        "sulc on fsLR": maps.sulc,
        "thickness on fsLR": maps.thickness,
    }


def cortex(run: Recorded, folder: Path) -> surfaces.Cortex | None:
    """fMRIPrep's surfaces as larmorprepx's functional part reads its own (``None``: a run without them). The programs
    find the head by its FreeSurfer folder: a copy in ``folder``, so that nothing is written beside the recorded one."""
    if not _has(run):
        return None
    made = _made(run)
    copied = folder / "subjects" / made.folder.name
    files = {}
    for name, path in made.files.items():
        files[name] = copied / name
        files[name].parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, files[name])
    on_fslr = [_pair(run, f"space-fsLR_den-32k_{n}.surf.gii") for n in ("white", "pial", "midthickness")]  # fmt: skip
    return surfaces.Cortex(
        surfaces.Reconstruction(copied, files),
        surfaces.HeadWay(_to_t1w(run), _way_recorded(run)["from T1w"]),
        *_segs_recorded(run).values(),
        _native(run),
        run.derivative("*_desc-ribbon_mask.nii.gz"),
        _pair(run, "desc-cortex_mask.label.gii"),
        _sphere(run),
        on_fslr=surfaces.FsLRSurfaces(*on_fslr),
    )


# -- the functional runs --------------------------------------------------------------------------

BBR = f"{bold_steps.FIT}/bold_reg_wf/bbreg_wf"


def _bbr_recorded(run: Recorded, b: str) -> Results:
    if not _has(run):
        return {}
    fallback = run.node(f"{BBR.format(b)}/compare_transforms").outputs["out"] == "True"
    return {
        "to T1w": run.output(f"{BBR.format(b)}/concat_xfm", "out_xfm"),
        "method": "mri_coreg" if fallback else "bbregister",
    }


def _bbr(run: Recorded, b: str, settings: Settings, folder: Path) -> Results:
    source = bold_steps._files(run, b)["desc-coreg_boldref"]
    there = cortex(run, folder)
    assert there is not None
    out = folder / "out"
    out.mkdir()
    found = bold.register_to_cortex(
        source, there.made, there.way.to_t1w, out_dir=out, settings=settings
    )
    shutil.rmtree(there.made.folder)
    return {"to T1w": found.transform, "method": found.method}


def _gray_recorded(run: Recorded, b: str) -> Results:
    if not _has(run):
        return {}
    return {"grayordinates": bold_steps._files(run, b)["space-fsLR_den-91k_bold"]}


def _gray(run: Recorded, b: str, settings: Settings, folder: Path) -> Results:
    from larmorx_validation.prep.series_steps import _bold_run

    s = _native(run)
    in_t1w = run.input(run.node(f"bold_{b}_wf/bold_fsLR_resampling_wf/_hemi_L/volume_to_surface"), "volume_file")  # fmt: skip
    in_mni = run.input(run.node(f"bold_{b}_wf/bold_grayords_wf/gen_cifti"), "bold_file")
    assert in_t1w is not None and in_mni is not None
    made = grayordinates.on_grayordinates(
        in_t1w, in_mni, s.white, s.pial, s.midthickness,
        _pair(run, "space-fsLR_den-32k_midthickness.surf.gii"), _sphere(run),
        _pair(run, "desc-cortex_mask.label.gii"), _fslr(run),
        _bold_run(run, b).metadata[0]["RepetitionTime"], out_dir=folder, settings=settings,
    )  # fmt: skip
    return {"grayordinates": made.image}


BOLD_STEPS = (
    ("bold-bbr", "the run's way to the T1w on the cortex' boundary (bbregister), from its reference", _bbr_recorded, _bbr, False),
    ("bold-gray", "the run on the cortex and below it, as a CIFTI file, from the volumes in the T1w's space and MNI152NLin6Asym", _gray_recorded, _gray, False),
)  # fmt: skip

STEPS = (
    ("fs-way", "FreeSurfer's head and the T1w, one laid on the other", _way_recorded, _way),
    ("fs-mask", "the brain mask refined by FreeSurfer's, from the brain extraction's result", _mask_recorded, _mask),
    ("fs-labels", "FreeSurfer's segmentations on the T1w's grid", _segs_recorded, _segs),
    ("surfaces", "the surfaces and their measures as GIFTI files, from FreeSurfer's folder", _surfaces_recorded, _surfaces),
    ("middle", "the surface in the middle of the cortex (mris_expand)", _middle_recorded, _middle, True),
    ("ribbon", "the cortical ribbon and the cortex' vertices, from the surfaces", _ribbon_recorded, _ribbon),
    ("fslr-way", "the way to fsLR, from the sphere laid on fsaverage", _fslr_way_recorded, _fslr_way),
    ("fslr-folds", "the way to fsLR refined by the folds: larmorx's own registration, against fMRIPrep's by MSM", _folds_recorded, _folds),
    ("fslr", "surfaces and maps on fsLR, from fMRIPrep's sphere there (MSM's)", _on_fslr_recorded, _on_fslr),
)  # fmt: skip
