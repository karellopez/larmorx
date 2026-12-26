# SPDX-License-Identifier: Apache-2.0
"""The distortion a scanner's uneven field leaves in functional images: which field map each run gets, the
field maps themselves, and a run's reference without its distortion (docs/larmorprepx/design.md).

1. :func:`find_estimators`: the ways to a field map the dataset offers (two phases, a phase difference, a
   measured field, images of opposite phase encoding, or the T1w alone when asked), and each run's.
2. :func:`estimate_fieldmap`: one field map, by sdcflows' workflow for its kind.
3. :func:`unwarp_reference`: the field map laid on a run's reference, the reference without its distortion, and its
   brain mask, which is the run's from there on.

The steps are fMRIPrep's and sdcflows', ported in :mod:`.estimators`, :mod:`.fieldmaps` and
:mod:`larmorx.sdcflows`; here they are stages of the pipeline (:mod:`.work`): files in, a typed result out.
"""

from __future__ import annotations

import os
import shutil
import tempfile
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import numpy as np

from larmorx.pipelines.larmorprepx._images import read, write_like
from larmorx.pipelines.larmorprepx.bold import BoldBrain
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.tools import Tool, own, port
from larmorx.pipelines.larmorprepx.work import stage

__all__ = [
    "Correction",
    "Estimator",
    "Fieldmap",
    "Head",
    "Unwarped",
    "check",
    "estimate_fieldmap",
    "find_estimators",
    "programs",
    "unwarp_reference",
]


#: Fields that say where files are: a stage's result does not depend on them.
_NOT_IN_KEY = {"not_in_key": True}

# ------------------------------------------------------------------------------------------------
# 1. What the dataset offers


@dataclass(frozen=True)
class Estimator:
    """One way to a field map: its ``name`` (BIDS' ``B0FieldIdentifier``, or ``auto_00000``), its ``kind``
    (``"PHASEDIFF"``, ``"MAPPED"``, ``"PEPOLAR"``: images of opposite phase encoding, ``"ANAT"``: from the T1w), the
    images it takes and their metadata. ``plan``: sdcflows' own object for it."""

    name: str
    kind: str
    sources: tuple[Path, ...]
    metadata: tuple[Mapping[str, Any], ...]
    plan: Any = field(default=None, repr=False, compare=False, metadata=_NOT_IN_KEY)


def find_estimators(
    layout: Any,
    participant: str,
    sessions: Sequence[str] | None,
    runs: Sequence[Sequence[Path]],
    *,
    ignore: bool = False,
    without_fieldmap: bool | str = False,
    also_without: bool = False,
    filters: Mapping[str, Any] | None = None,
    settings: Settings,
) -> tuple[dict[str, Estimator], dict[Path, str]]:
    """fMRIPrep's ``map_fieldmap_estimation``: the estimators a run uses, by name, and each run's (by its
    first echo; a run without one is not in it).

    ``runs``: each run's echoes. ``ignore``: no field map of the dataset (``--ignore fieldmaps``);
    ``without_fieldmap``: estimate from the T1w for runs without one (``--use-syn-sdc``: ``"error"`` or
    ``"warn"`` when that cannot be); ``also_without``: for every run (``--force syn-sdc``)."""
    from larmorx.pipelines.larmorprepx.estimators import map_fieldmap_estimation
    from larmorx.sdcflows.estimators import FieldmapRegistry

    found, of_run = map_fieldmap_estimation(
        layout,
        participant,
        None if sessions is None else list(sessions),
        [[os.fspath(p) for p in run] for run in runs],
        ignore,
        without_fieldmap,
        also_without,
        filters,
        registry=FieldmapRegistry(),
        sdcflows_version="2.15" if settings.versions.sdcflows.startswith("2.15") else "2.17.1",
        upstream_defects=settings.upstream_defects,
    )
    estimators = {
        e.bids_id: Estimator(
            e.bids_id,
            e.method.name,
            tuple(Path(s.path) for s in e.sources),
            tuple(dict(s.metadata) for s in e.sources),
            e,
        )
        for e in found
    }
    return estimators, {Path(k): v for k, v in of_run.items()}


def check(
    estimators: Mapping[str, Estimator],
    of_run: Mapping[Path, str],
    metadata: Mapping[Path, Mapping[str, Any]],
    fallback_readout: float | str | None,
    settings: Settings,
) -> None:
    """What would stop a field map or a run's correction after hours of work, said now: ``ValueError`` for
    images whose metadata give no readout time or phase-encoding direction, ``NotImplementedError`` for a mixture of images of
    opposite phase encoding that fMRIPrep refuses too."""
    from larmorx.pipelines.larmorprepx.estimators import check_pepolar_scheme
    from larmorx.pipelines.larmorprepx.fieldmaps import MISSING_READOUT_TIME, _distortion
    from larmorx.sdcflows.base import check_readout

    estimate = fallback_readout == "estimated"
    for e in estimators.values():
        check_pepolar_scheme(e.plan)
        if fallback_readout is None or estimate:
            try:
                check_readout(e.plan, use_metadata_estimates=estimate)
            except RuntimeError as exc:
                raise ValueError(f"{MISSING_READOUT_TIME} ({exc})") from exc
    if settings.reproduce:  # fMRIPrep goes on without the field map (PIPE-20)
        return
    for run, name in of_run.items():
        _distortion(metadata[run], run, fallback_readout, os.fspath(run), name, "fix")


def programs(estimators: Sequence[Estimator]) -> list[tuple[str, str, str]]:
    """The programs with a clean room and a replica that these field maps and a run's correction
    need, and what for (:func:`.tools.check`)."""
    if not estimators:
        return []
    needed = [("fsl", "fslmaths", "the unwarped functional reference's mask")]
    kinds = {e.kind for e in estimators}
    if "PHASEDIFF" in kinds:
        needed.append(("fsl", "prelude", "a field map from phases"))
    if "PEPOLAR" in kinds:
        needed.append(("fsl", "topup", "a field map from images of opposite phase encoding"))
    return needed


# ------------------------------------------------------------------------------------------------
# 2. A field map


@dataclass(frozen=True)
class Fieldmap:
    """A field map: ``image`` (Hz), ``coefficients`` (the smooth field it is, as B-splines), its
    ``reference`` image and that one's brain ``mask``; ``method``: how it was made, in words;
    ``files``: these files and the image's JSON file, below ``folder`` as they go into the derivatives."""

    name: str
    kind: str
    method: str
    image: Path
    reference: Path
    coefficients: tuple[Path, ...]
    mask: Path
    folder: Path = field(metadata=_NOT_IN_KEY)
    files: tuple[Path, ...] = field(metadata=_NOT_IN_KEY)
    sources: tuple[Path, ...] = field(metadata=_NOT_IN_KEY)
    tools: tuple[Tool, ...] = ()


@dataclass(frozen=True)
class Head:
    """The anatomy a field map made without one needs: the T1w, its brain mask and the way from
    ``MNI152NLin2009cAsym`` to it."""

    t1w: Path
    mask: Path
    from_template: Path


@stage("fieldmap", version=1)
def estimate_fieldmap(
    estimator: Estimator,
    head: Head | None = None,
    *,
    fallback_readout: float | str | None = None,
    out_dir: Path,
    settings: Settings,
) -> Fieldmap:
    """sdcflows' workflow for one estimator, as fMRIPrep sets it up. ``head``: only for the kind
    ``"ANAT"``. ``fallback_readout``: a readout time (s) for images whose metadata give none, or
    ``"estimated"`` (from what the metadata give)."""
    from larmorx.pipelines.larmorprepx.estimators import plan_fieldmap_estimation

    versions, run = settings.versions, settings.tool
    out = Path(out_dir)
    prelude, unwrapping = port("fsl", "prelude", settings)
    topup, opposite = port("fsl", "topup", settings)
    plan = plan_fieldmap_estimation(
        [estimator.plan],
        output_dir=out / "derivatives",
        subject=estimator.sources[0].name.split("_")[0].removeprefix("sub-"),
        omp_nthreads=settings.n_threads,
        fallback_total_readout_time=fallback_readout,
        sloppy=settings.sloppy,
        exit_on_missing_readout=False,
        syn_options={
            "ants_random_seed": settings.ants_seed,
            "niworkflows_version": versions.niworkflows,
            "numpy_version": versions.numpy,
            "scipy_version": versions.scipy,
            "nilearn_version": versions.nilearn,
        },
        ants_random_seed=settings.ants_seed,
        niworkflows_version=versions.niworkflows,
        numpy_version=versions.numpy,
        scipy_version=versions.scipy,
        prelude_implementation=prelude,
        topup_implementation=topup,
        wiring=".".join(versions.sdcflows.split(".")[:2]),
        **run,
    )
    if plan.needs_anat and head is None:
        raise ValueError(f"the field map {estimator.name} is made from the T1w: give the head")
    needs = {} if head is None or not plan.needs_anat else {
        "t1w_preproc": head.t1w, "t1w_mask": head.mask, "std2anat_xfm": head.from_template,
    }  # fmt: skip
    # the nodes' files: a short name, for Windows' limit on paths
    nodes = Path(tempfile.mkdtemp(prefix="n", dir=out))
    made = plan.run(work_dir=nodes, **needs)
    shutil.rmtree(nodes)
    (image,), (reference,) = made.estimates.fmap, made.estimates.fmap_ref
    (coefficients,), (mask,) = made.estimates.fmap_coeff, made.estimates.fmap_mask
    tools = {
        "PHASEDIFF": (*own("N4BiasFieldCorrection"), unwrapping),
        "MAPPED": own("N4BiasFieldCorrection"),
        "PEPOLAR": (*own("3dvolreg"), opposite),
        "ANAT": own("antsRegistration", "DenoiseImage"),
    }[estimator.kind]
    return Fieldmap(
        name=estimator.name,
        kind=estimator.kind,
        method=str(made.estimates.sdc_method[0]),
        image=Path(image),
        reference=Path(reference),
        coefficients=tuple(Path(c) for c in coefficients),
        mask=Path(mask),
        folder=out / "derivatives",
        files=tuple(sorted(p for p in (out / "derivatives").rglob("*") if p.is_file())),
        sources=tuple(
            p for p in estimator.sources if not p.name.endswith(("_T1w.nii", "_T1w.nii.gz"))
        ),
        tools=tools,
    )


# ------------------------------------------------------------------------------------------------
# 3. A run's reference without its distortion


@dataclass(frozen=True)
class Correction:
    """What a run's resampling needs of its field map: the map, the way from the run's reference to it
    (``to_fieldmap``), the run's ``metadata`` (its phase encoding and readout time), whether the
    brightness is corrected for the stretching (``jacobian``), and what stands for a missing readout
    time."""

    fieldmap: Fieldmap
    to_fieldmap: Path
    metadata: Mapping[str, Any]
    jacobian: bool
    fallback_readout: float | str | None = None


@dataclass(frozen=True)
class Unwarped:
    """``image``: the run's reference without its distortion; ``mask``: its brain; ``to_fieldmap``: the way from
    the reference to the field map (an ITK text file)."""

    image: Path
    mask: Path
    to_fieldmap: Path
    tools: tuple[Tool, ...] = ()


@stage("unwarp", version=1)
def unwarp_reference(
    bold: Path,
    metadata: Mapping[str, Any],
    fieldmap: Fieldmap,
    reference: Path,
    brain: BoldBrain,
    *,
    jacobian: bool = False,
    fallback_readout: float | str | None = None,
    out_dir: Path,
    settings: Settings,
) -> Unwarped:
    """fMRIPrep's field-map part of ``init_bold_fit_wf``. ``reference``: the image the run's mask was made from
    (the motion reference, or a single-band one); ``brain``: it without its bias field, and its mask."""
    from larmorx.pipelines.larmorprepx.fieldmaps import FieldmapEstimates, bold_fit_fieldmap

    out = Path(out_dir)
    bet, tool = port("fsl", "bet", settings)
    _, maths = port("fsl", "fslmaths", settings)
    nodes = Path(tempfile.mkdtemp(prefix="n", dir=out))
    made = bold_fit_fieldmap(
        bold,
        metadata,
        fieldmap.name,
        FieldmapEstimates(
            [fieldmap.name],
            [fieldmap.reference],
            [list(fieldmap.coefficients)],
            [fieldmap.mask],
            [fieldmap.method],
            [fieldmap.image],
        ),
        reference,
        brain.image,
        brain.mask,
        out_dir=nodes,
        jacobian=jacobian,
        fallback_total_readout_time=fallback_readout,
        sloppy=settings.sloppy,
        ants_random_seed=settings.ants_seed,
        fsl_implementation=bet,
        **settings.tool,
    )
    image = Path(shutil.copyfile(made.unwarped_boldref, out / "image.nii.gz"))
    like = read(made.bold_mask)
    mask = write_like((np.asarray(like.data) > 0).astype(np.uint8), like, out / "mask.nii.gz")
    way = Path(shutil.copyfile(made.boldref2fmap_xfm, out / "to_fieldmap.txt"))
    shutil.rmtree(nodes)
    return Unwarped(image, mask, way, (*own("antsRegistration", "3dUnifize"), tool, maths))
