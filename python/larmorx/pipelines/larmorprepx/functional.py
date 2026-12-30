# SPDX-License-Identifier: Apache-2.0
"""A participant's functional images, start to end (docs/larmorprepx/design.md): which runs there are and which field
map each gets (:func:`plan`), the field maps (:func:`field_maps`), and one run after the other (:func:`process_run`).

The order of the stages and what is written when are fMRIPrep 25.2.6's (Apache-2.0, the NiPreps
developers): ``workflows/base.py`` (``init_single_subject_wf``) and ``workflows/bold/base.py``
(``init_bold_wf``), without the report.

Corrected by default (``upstream_defects="reproduce"`` gives fMRIPrep's result):

- PIPE-112: the images on other templates' surfaces (``--output-spaces onavg:den-10k``, ``fsLR:den-32k``) are written only with
  ``--cifti-output``; without it they are left out, and nothing says so.
"""

from __future__ import annotations

import logging
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Literal

import numpy as np

from larmorx import _defects
from larmorx.pipelines.larmorprepx import bold, distortion, onsurface, series
from larmorx.pipelines.larmorprepx.anatomy import Anatomy
from larmorx.pipelines.larmorprepx.bold import BoldFit
from larmorx.pipelines.larmorprepx.derivatives import Derivatives, RunDerivatives, timing
from larmorx.pipelines.larmorprepx.distortion import Correction, Estimator, Fieldmap, Head
from larmorx.pipelines.larmorprepx.fieldmaps import fieldmap_jacobian
from larmorx.pipelines.larmorprepx.grayordinates import good_voxels, on_grayordinates
from larmorx.pipelines.larmorprepx.onsurface import on_surface, on_template
from larmorx.pipelines.larmorprepx.participants import (
    BoldRun,
    Group,
    ParticipantError,
    functional_runs,
)
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.surfaces import Cortex
from larmorx.pipelines.larmorprepx.templates import (
    BoldTemplate,
    FsLR,
    Space,
    SurfaceSpace,
    TemplateHead,
)
from larmorx.pipelines.larmorprepx.tools import Tool
from larmorx.pipelines.larmorprepx.work import Work

__all__ = [
    "OnCortex",
    "Options",
    "Plan",
    "Target",
    "field_maps",
    "memory",
    "plan",
    "process_run",
    "programs",
]

_LOGGER = logging.getLogger("larmorx.larmorprepx")
#: A run of so few volumes is left out, as in fMRIPrep.
TOO_SHORT = 5


@dataclass(frozen=True)
class Options:
    """What was asked for about the functional images (the command's options of the same meaning).

    ``task``, ``echo``: only this task's runs, only this echo of each; ``sbref``: use single-band
    references; ``dummy_scans``: how many volumes to leave out at the start (``None``: found);
    ``slice_timing``, ``slice_time_ref``: correct the slices' times, to which part of the acquisition;
    ``dof``, ``boundary``, ``start``: the registration to the T1w (:func:`.bold.register_to_t1w`, :func:`.bold.register_to_cortex`);
    ``fieldmaps``, ``without_fieldmap``, ``also_without``: :func:`.distortion.find_estimators`;
    ``jacobian``: correct the brightness for the stretching (``None``: with field maps from images of
    opposite phase encoding); ``fallback_readout``: a readout time where the metadata give none, or ``"estimated"``;
    ``fit``: how T2* is fitted; ``save_echoes``: write each echo's series; ``all_components``,
    ``fd_threshold``, ``dvars_threshold``: the confounds'; ``good_voxels``: only voxels with a steady signal give their
    values to fsLR's cortex; ``wall_nan``: "not a number" on the middle wall of FreeSurfer's surfaces."""

    task: str | None = None
    echo: int | None = None
    sbref: bool = True
    dummy_scans: int | None = None
    slice_timing: bool = True
    slice_time_ref: float = 0.5
    dof: int = 6
    boundary: bool | None = None
    start: Literal["auto", "t1w", "t2w", "header"] = "auto"
    fieldmaps: bool = True
    without_fieldmap: bool | str = False
    also_without: bool = False
    jacobian: bool | None = None
    fallback_readout: float | str | None = None
    fit: Literal["curvefit", "loglin"] = "curvefit"
    save_echoes: bool = False
    all_components: bool = False
    fd_threshold: float = 0.5
    dvars_threshold: float = 1.5
    good_voxels: bool = False
    wall_nan: bool = False


@dataclass(frozen=True)
class Plan:
    """A participant's functional ``runs``, the ``estimators`` of the field maps they use by name, and each run's
    (``of_run``, by the run's file)."""

    runs: tuple[BoldRun, ...]
    estimators: Mapping[str, Estimator] = field(default_factory=dict)
    of_run: Mapping[Path, str] = field(default_factory=dict)


def plan(
    layout: Any,
    group: Group,
    options: Options,
    settings: Settings,
    *,
    chosen: bool = False,
    filters: Mapping[str, Mapping[str, Any]] | None = None,
) -> Plan:
    """What there is to do for ``group``. :class:`.participants.ParticipantError` when a run cannot be
    processed as it is."""
    from larmorx.io import read_header

    runs = []
    for run in functional_runs(
        layout, group, echo=options.echo, use_sbref=options.sbref, filters=filters
    ):
        shapes = {p.name: read_header(p).shape for p in run.echoes}
        shape = shapes[run.file.name]
        if len(shape) < 4 or shape[3] <= TOO_SHORT - settings.sloppy:
            count = shape[3] if len(shape) > 3 else 1
            _LOGGER.warning("%s has %d volumes, too few: it is left out", run.file.name, count)
            continue
        if len(set(shapes.values())) > 1:
            each = ", ".join(f"{k}: {' x '.join(map(str, v))}" for k, v in shapes.items())
            raise ParticipantError(f"the echoes of {run.name} differ in size ({each})")
        for path, about in zip(run.echoes, run.metadata, strict=True):
            needed = ["RepetitionTime"] + ["EchoTime"] * run.multi_echo
            if missing := [k for k in needed if about.get(k) is None]:
                raise ParticipantError(
                    f"the metadata of {path.name} have no {' and no '.join(missing)}"
                )
        if options.slice_timing and (problem := _untimed(run, shape)):
            raise ParticipantError(
                f"{problem} --ignore slicetiming leaves the slices' times as they are."
            )
        runs.append(run)
    if not runs:
        what = f" of the task {options.task}" if options.task else ""
        raise ParticipantError(
            f"no functional run{what} to process (*_bold.nii.gz); --anat-only processes the anatomy alone"
        )
    estimators, of_run = distortion.find_estimators(
        layout,
        group.participant,
        group.sessions if chosen else None,
        [run.echoes for run in runs],
        ignore=not options.fieldmaps,
        without_fieldmap=options.without_fieldmap,
        also_without=options.also_without,
        filters=(filters or {}).get("fmap"),
        settings=settings,
    )
    try:
        distortion.check(
            estimators,
            of_run,
            {r.file: r.metadata[0] for r in runs},
            options.fallback_readout,
            settings,
        )
    except (ValueError, NotImplementedError) as exc:
        raise ParticipantError(
            f"{exc} --ignore fieldmaps processes the functional images without field maps."
        ) from exc
    return Plan(tuple(runs), estimators, of_run)


def _untimed(run: BoldRun, shape: Sequence[int]) -> str | None:
    """Why the slices' times in a run's metadata cannot be corrected."""
    times = run.metadata[0].get("SliceTiming")
    if not times:
        return None
    way = run.metadata[0].get("SliceEncodingDirection", "k")
    if way not in ("k", "k-"):
        return f"{run.file.name}: its slices lie along {way!r}, and 3dTshift takes them along 'k' alone."
    if len(times) != shape[2]:
        return f"{run.file.name} has {shape[2]} slices, and its metadata name {len(times)} times."
    return None


def programs(
    todo: Plan, *, cortex: bool = False, surfaces: bool = False
) -> list[tuple[str, str, str]]:
    """The programs with a clean room and a replica that ``todo`` runs (:func:`.tools.check`); ``cortex``: with
    the participant's surfaces; ``surfaces``: written on FreeSurfer's too."""
    needed = bold.programs(cortex) + distortion.programs(list(todo.estimators.values()))
    needed += onsurface.programs() if surfaces else []
    if any(r.multi_echo for r in todo.runs):
        needed.append(("tedana", "t2smap", "several echoes"))
    return needed


def field_maps(
    todo: Plan,
    made: Anatomy,
    out: Derivatives,
    work: Work,
    options: Options,
    settings: Settings,
) -> tuple[dict[str, Fieldmap], tuple[Path, ...]]:
    """The field maps the runs use, by name, written; and their files."""
    maps, files = {}, []
    for name, estimator in todo.estimators.items():
        _LOGGER.info(
            "field map %s (%s) from %s",
            name, estimator.kind, ", ".join(p.name for p in estimator.sources),
        )  # fmt: skip
        head = None
        if estimator.kind == "ANAT":
            way = made.normalization(Space("MNI152NLin2009cAsym"))
            head = Head(made.brain.t1w, made.brain.mask, way.from_template)
        found = work.run(
            distortion.estimate_fieldmap, estimator, head,
            fallback_readout=options.fallback_readout, settings=settings,
        )  # fmt: skip
        maps[name], written = out.fieldmap(found)
        files += written.files.values()
    return maps, tuple(files)


@dataclass(frozen=True)
class Target:
    """An output space of the functional images: ``space`` with its template's files and the way to it
    from the T1w."""

    space: Space
    head: TemplateHead
    to_template: Path


@dataclass(frozen=True)
class OnCortex:
    """What a run's CIFTI file needs besides the participant's surfaces: ``template``: fsLR's files; ``mask``: an image in
    MNI152NLin6Asym on whose grid the run is laid for the structures below the cortex (:meth:`.templates.Templates.below_cortex`);
    ``to_template``: the way to it from the T1w."""

    template: FsLR
    mask: Path
    to_template: Path


def process_run(
    run: BoldRun,
    made: Anatomy,
    fieldmap: Fieldmap | None,
    template: BoldTemplate,
    out: Derivatives,
    work: Work,
    options: Options,
    settings: Settings,
    *,
    native: bool = False,
    in_t1w: bool = True,
    targets: Sequence[Target] = (),
    cifti: OnCortex | None = None,
    surfaces: Sequence[SurfaceSpace] = (),
    level: str = "full",
    facts: dict[str, Any] | None = None,
) -> dict[str, Path]:
    """One run from the raw images to its files (by what they are). ``made``: the anatomy, as it was written; ``facts``: filled
    with what no file of the output says (:func:`_facts`);
    ``native``: write the series in the run's own space; ``in_t1w``: in the T1w's; ``targets``: in these
    templates'; ``cifti``: write the run on the cortex and below it as a CIFTI file; ``surfaces``: on these surfaces of FreeSurfer's;
    ``level``: ``"minimal"`` stops after the fit, ``"resampling"`` after the run's own space."""
    about = run.metadata[0]
    jacobian = _jacobian(fieldmap, options)
    fit = bold.fit_bold(
        run.file,
        made.brain.t1w,
        made.brain.mask,
        made.tissues.segmentation,
        template,
        work,
        settings,
        sbref=run.sbref[0] if run.sbref else None,
        fieldmap=fieldmap,
        metadata=about,
        jacobian=jacobian,
        fallback_readout=options.fallback_readout,
        dummy_scans=options.dummy_scans,
        dof=options.dof,
        boundary=options.boundary,
        start=options.start,
        cortex=made.cortex,
    )
    times = timing(about, options.slice_timing, options.slice_time_ref)
    if facts is not None:
        facts |= _facts(run, fit, fieldmap, times, jacobian, options)
    files = RunDerivatives(out, run, times, keep_echo=options.echo is not None)
    fit = files.fit(fit, fieldmap)
    if level == "minimal":
        return files.written
    correction = None
    if fieldmap is not None and fit.to_fieldmap is not None:
        correction = Correction(
            fieldmap, fit.to_fieldmap, about, jacobian, options.fallback_readout
        )
    timed, echoes, tools = _own_space(run, fit, correction, work, options, settings)
    whole: series.Series | series.Combined = echoes[0]
    t2star = None
    start = {"motion": fit.motion.transforms, "correction": correction}
    if run.multi_echo:
        whole = work.run(
            series.combine_echoes, [e.image for e in echoes],
            [m["EchoTime"] for m in run.metadata], fit.brain.mask, fit=options.fit, settings=settings,
        )  # fmt: skip
        # motion and distortion are out of the combined series already
        timed, t2star, start = whole.image, whole.t2star, {"motion": None, "correction": None}
        tools = (*tools, *whole.tools)
    if options.save_echoes and run.multi_echo:
        files.echoes(echoes, tools)
    if level == "resampling":
        return files.written
    if native:
        files.native(whole, tools)

    def in_space(head: Path, mask: Path, on: bool, to: Path | None) -> series.SeriesInSpace:
        return work.run(
            series.series_in_space, timed, fit.brain.image, fit.brain.mask, head, mask,
            fit.coregistration.transform, to, **start, native=on, t2star=t2star, settings=settings,
        )  # fmt: skip

    if in_t1w or cifti is not None or surfaces:
        on_head = in_space(made.brain.t1w, made.brain.mask, True, None)
        if in_t1w:
            files.in_space(on_head, tools)
    for t in targets:
        found = in_space(
            t.head.head, t.head.brain_mask, t.space.resolution == "native", t.to_template
        )
        files.in_space(found, tools, t.space, t.head, t.to_template)
    if cifti is not None or surfaces:
        below = (
            None if cifti is None else in_space(cifti.mask, cifti.mask, False, cifti.to_template)
        )
        _on_surfaces(on_head, below, made.cortex, surfaces, cifti, files, tools, about["RepetitionTime"], work, options, settings)  # fmt: skip
    signals = work.run(
        series.confounds, whole.image, fit.brain.mask, fit.reference.image,
        fit.motion.transforms, fit.reference.dummy_scans, made.brain.mask,
        made.tissues.probabilities, fit.coregistration.transform, about.get("RepetitionTime"),
        all_components=options.all_components, fd_threshold=options.fd_threshold,
        dvars_threshold=options.dvars_threshold, reconstructed=made.cortex is not None, settings=settings,
    )  # fmt: skip
    files.confounds(signals)
    return files.written


#: The two ends of each axis of the scanner.
_ENDS = (("Left", "Right"), ("Posterior", "Anterior"), ("Inferior", "Superior"))


def _facts(
    run: BoldRun, fit: BoldFit, fieldmap: Fieldmap | None, times: Mapping[str, Any], jacobian: bool, options: Options
) -> dict[str, Any]:  # fmt: skip
    """What the run's record says of it, for the report: how it was acquired, and what was chosen for it."""
    from larmorx.io import load_nibabel
    from larmorx.niworkflows import aff2axcodes

    image, about = load_nibabel(run.file), run.metadata[0]
    codes = "".join(aff2axcodes(np.asarray(image.affine)))
    direction, words = about.get("PhaseEncodingDirection"), None
    if direction:
        end = codes["ijk".index(direction[0])]
        far = next(a for a in _ENDS if end in (a[0][0], a[1][0]))
        near, away = far if far[1][0] == end else far[::-1]
        words = f"{away}-{near}" if direction.endswith("-") else f"{near}-{away}"
    way = fit.coregistration
    return {
        "Orientation": codes,
        "Volumes": int(np.asarray(image.data).shape[3]) if np.asarray(image.data).ndim > 3 else 1,
        "RepetitionTime": about.get("RepetitionTime"),
        "PhaseEncodingDirection": direction,
        "PhaseEncoding": words,
        "TotalReadoutTime": about.get("TotalReadoutTime"),
        "EchoTimes": [m.get("EchoTime") for m in run.metadata],
        "SingleBandReference": bool(run.sbref) and options.sbref,
        "DummyScans": fit.reference.dummy_scans,
        "DummyScansFound": fit.reference.detected,
        "SliceTimingCorrected": bool(times.get("SliceTimingCorrected")),
        "FieldMap": None if fieldmap is None else fieldmap.name,
        "FieldMapMethod": None if fieldmap is None else fieldmap.method,
        "BrightnessCorrected": jacobian,
        "Registration": {
            "Program": way.method,
            "DegreesOfFreedom": options.dof,
            "Cost": way.cost,
            "FromFirstStep": None if way.distance is None else round(way.distance, 2),
        },
        "HeaderNote": fit.reference.header_note,
    }


def _on_surfaces(
    on_head: series.SeriesInSpace,
    below: series.SeriesInSpace | None,
    cortex: Cortex | None,
    spaces: Sequence[SurfaceSpace],
    cifti: OnCortex | None,
    files: RunDerivatives,
    tools: tuple[Tool, ...],
    repetition_time: float,
    work: Work,
    options: Options,
    settings: Settings,
) -> None:
    """The run on surfaces, from its volumes in the T1w's space (``on_head``), and for a CIFTI file ``below``: in the space of the
    structures below the cortex."""
    if cortex is None or (cifti is not None and cortex.on_fslr is None):
        raise ValueError("the functional images on surfaces need the participant's reconstruction")
    there = cortex.surfaces
    templates = [s for s in spaces if s.density is not None]
    if templates and cifti is None:
        names = ", ".join(f"{s.name}:den-{s.density}" for s in templates)
        detail = f"{names}: " + (
            "left out without --cifti-output"
            if settings.reproduce
            else "written without --cifti-output too"
        )
        _defects.warn([("PIPE-112", "fMRIPrep init_bold_wf", settings.upstream_defects, detail)])
        templates = [] if settings.reproduce else templates
    for space in spaces:
        if space.density is None:
            found = work.run(
                on_surface, on_head.image, cortex.made, cortex.way.to_t1w, space, wall_nan=options.wall_nan, settings=settings,
            )  # fmt: skip
            files.on_surface(found, tools, cortex.way.to_t1w)
    good = None
    if options.good_voxels and (templates or cifti is not None):
        good = work.run(good_voxels, on_head.image, cortex.ribbon, settings=settings)
        good = files.good_voxels(good)
    for space in templates:
        found = work.run(
            on_template, on_head.image, there.white, there.pial, there.midthickness, cortex.to_fslr, space,
            good_voxels=good, settings=settings,
        )  # fmt: skip
        files.on_surface(found, tools, cortex.way.to_t1w)
    if cifti is not None and below is not None and cortex.on_fslr is not None:
        gray = work.run(
            on_grayordinates, on_head.image, below.image, there.white, there.pial, there.midthickness,
            cortex.on_fslr.midthickness, cortex.to_fslr, cortex.vertices, cifti.template, repetition_time,
            good_voxels=good, settings=settings,
        )  # fmt: skip
        files.grayordinates(gray, tools, cifti.template.name)


def _jacobian(fieldmap: Fieldmap | None, options: Options) -> bool:
    if fieldmap is None or options.jacobian is not None:
        return fieldmap is not None and bool(options.jacobian)
    return fieldmap_jacobian(fieldmap.kind)


def _own_space(
    run: BoldRun,
    fit: BoldFit,
    correction: Correction | None,
    work: Work,
    options: Options,
    settings: Settings,
) -> tuple[Path, list[series.Series], tuple]:
    """Each echo slice-timed, then on the run's reference: the first echo's slice-timed series, every
    echo's in the run's own space, and the programs that made them."""
    about = run.metadata[0]
    first, moved = None, []
    tools: tuple = ()
    for i, raw in enumerate(run.echoes):
        timed = (
            fit.reference.bold
            if i == 0
            else work.run(series.check_header, raw, settings=settings).image
        )
        if options.slice_timing and about.get("SliceTiming"):
            timed = work.run(
                bold.correct_slice_timing, timed, about["SliceTiming"], about["RepetitionTime"],
                direction=about.get("SliceEncodingDirection"),
                dummy_scans=fit.reference.dummy_scans, reference=options.slice_time_ref,
                settings=settings,
            )  # fmt: skip
            tools = bold.SLICE_TIMING
        first = first or timed
        moved.append(
            work.run(
                series.native_series,
                timed,
                run.file,
                fit.brain.image,
                fit.motion.transforms,
                correction,
                settings=settings,
            )
        )
    assert first is not None
    return first, moved, (*fit.motion.tools, *tools, *moved[0].tools)


def memory(run: BoldRun, grids: Sequence[Path] = ()) -> float:
    """About how much memory a run takes at its peak (GB): its largest series, in its own space or on one of
    ``grids`` (the templates'), three times in floating point. Measured: 5.1 GB to make 600
    volumes at 2 mm in the template's space (650 million voxels), 11 bytes a voxel to write such a series."""
    from larmorx.io import read_header

    shape = read_header(run.file).shape
    volumes = shape[3] if len(shape) > 3 else 1
    sizes = [float(np.prod(s)) for s in (shape[:3], *(read_header(g).shape[:3] for g in grids))]
    return round(0.5 + 12 * max(sizes) * volumes / 1e9, 1)
