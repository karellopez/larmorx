# SPDX-License-Identifier: Apache-2.0
"""One run of larmorprepx: a dataset in, derivatives out.

:class:`Request` is what the command was asked for. :func:`run` looks at everything that can stop
the run before it starts any work (the images, the templates, the programs), then processes one
participant after the other, its functional runs side by side (:mod:`.parallel`): what fails is said and the
others go on. Beside the
derivatives it writes ``dataset_description.json``, ``.bidsignore`` and, for each participant,
``log/<run>/`` with the run's messages, its settings and its stages.

The files' words follow fMRIPrep 25.2.6's ``utils/bids.py`` (``write_derivative_description``,
``write_bidsignore``; Apache-2.0, the NiPreps developers). No path of the computer is written into a
file that is published with the derivatives, except in what an error said.
"""

from __future__ import annotations

import json
import logging
import os
import platform
import re
import time
import traceback
import uuid
import warnings
from collections.abc import Callable, Iterator, Mapping, Sequence
from contextlib import contextmanager
from dataclasses import dataclass, replace
from pathlib import Path
from typing import Any

from larmorx import __version__
from larmorx._defects import UpstreamDefectWarning
from larmorx.pipelines.larmorprepx import anatomy, functional, surfaces
from larmorx.pipelines.larmorprepx.derivatives import Derivatives
from larmorx.pipelines.larmorprepx.distortion import Fieldmap
from larmorx.pipelines.larmorprepx.functional import OnCortex, Options, Plan, Target
from larmorx.pipelines.larmorprepx.parallel import Result, Task, side_by_side
from larmorx.pipelines.larmorprepx.participants import (
    BoldRun,
    Group,
    ParticipantError,
    collect,
    groups,
    read_filters,
)
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.templates import (
    GRAYORDINATES,
    BoldTemplate,
    FsLR,
    Space,
    TemplateHead,
    Templates,
)
from larmorx.pipelines.larmorprepx.tools import check
from larmorx.pipelines.larmorprepx.work import Done, Work

__all__ = ["Outcome", "Request", "RequestError", "run"]

_LOGGER = logging.getLogger("larmorx.larmorprepx")
CODE_URL = "https://github.com/karellopez/larmorx"
#: The template every head is registered to, as in fMRIPrep, whatever the output spaces.
ALWAYS = Space("MNI152NLin2009cAsym")
#: The brain extraction's template, fMRIPrep's default.
HEADS = Space("OASIS30ANTs")
#: The volume a CIFTI file's structures below the cortex lie in.
BELOW = Space("MNI152NLin6Asym")
#: fMRIPrep's: what a BIDS validator does not know.
BIDSIGNORE = (
    "*.html", "logs/", "figures/", "*_xfm.*", "*.surf.gii", "*_boldref.nii.gz",
    "*_bold.func.gii", "*_mixing.tsv", "*_timeseries.tsv",
)  # fmt: skip


class RequestError(ValueError):
    """A run that cannot begin."""


@dataclass(frozen=True)
class Request:
    """What to process and how.

    ``spaces``: the standard spaces the results are written in; ``level``: ``"full"``, or
    ``"minimal"`` and ``"resampling"`` without those; ``reference``: how several T1w images become
    one (fMRIPrep's ``--subject-anatomical-reference``: ``"first-lex"``, ``"unbiased"``, or
    ``"sessionwise"``, each session alone); ``functional``: how the functional images are processed
    (``None``: only the anatomy); ``native``, ``in_t1w``: write them in the run's own space, in the T1w's;
    ``memory``: what it may use (GB; ``None``: not said);
    ``skull_strip``: ``"force"``, ``"skip"`` or ``"auto"``; ``reconstructions``: FreeSurfer's folder of participants, whose
    surfaces are then used (``None``: the volume alone); ``cifti``: write CIFTI files of this kind (``"91k"``, ``"170k"``);
    ``command``: the words the run was started with, for its record."""

    dataset: Path
    output: Path
    work: Path
    settings: Settings
    templates: Templates
    participants: tuple[str, ...] | None = None
    sessions: tuple[str, ...] | None = None
    spaces: tuple[Space, ...] = (ALWAYS,)
    level: str = "full"
    functional: Options | None = None
    native: bool = False
    in_t1w: bool = False
    reference: str = "first-lex"
    skull_strip: str = "force"
    skull_strip_template: Space = HEADS
    filters: Path | None = None
    memory: float | None = None
    reconstructions: Path | None = None
    cifti: str | None = None
    stop_on_error: bool = False
    command: tuple[str, ...] = ()


@dataclass(frozen=True)
class Outcome:
    """What became of a participant: ``error`` is ``None`` when all went well."""

    name: str
    seconds: float
    files: tuple[Path, ...] = ()
    error: str | None = None


def run(request: Request) -> list[Outcome]:
    """The whole run. :class:`RequestError`, :class:`.templates.TemplateError`,
    :class:`.tools.MissingToolError` or :class:`.participants.ParticipantError` before any work
    when it cannot begin."""
    r = request
    with _warnings_as_messages(defects=logging.INFO):  # which images are used, and which not
        _check_folders(r)
        layout, found = _find(r)
        problems = {g.name: said for g in found if (said := _problem(g)) is not None}
        plans: dict[str, Plan] = {}
        for g in found:
            if g.name in problems or r.functional is None:
                continue
            try:
                plans[g.name] = _plan(r, layout, g)
            except (ParticipantError, NotImplementedError) as exc:
                problems[g.name] = str(exc)
        heads: dict[str, surfaces.Reconstruction] = {}
        for g in found:
            if g.name in problems or r.reconstructions is None:
                continue
            try:
                heads[g.name] = _reconstruction(r.reconstructions, g)
            except surfaces.ReconstructionError as exc:
                problems[g.name] = str(exc)
        todo = [g for g in found if g.name not in problems]
        if not todo:
            raise ParticipantError("; ".join(f"{k}: {v}" for k, v in problems.items()))
        needed = dict.fromkeys(p for g in todo for p in anatomy.programs(g.images["t1w"]))
        cortex = r.reconstructions is not None
        needed |= dict.fromkeys(surfaces.programs() if cortex else ())
        needed |= dict.fromkeys(
            p for t in plans.values() for p in functional.programs(t, cortex=cortex)
        )
        check(needed, r.settings)
        spaces = _spaces(r)
    r.output.mkdir(parents=True, exist_ok=True)
    describe(r)
    name = f"{time.strftime('%Y%m%d-%H%M%S')}_{uuid.uuid4()}"
    _LOGGER.info(
        "larmorprepx %s, %s threads: %s", __version__, r.settings.n_threads, _said(todo, plans, r)
    )
    _check_memory(r, todo, plans, spaces)
    outcomes = [Outcome(k, 0.0, error=v) for k, v in problems.items()]
    for k, v in problems.items():
        _LOGGER.warning("%s is left out: %s", k, v)
    for g in todo:
        outcomes.append(_participant(r, g, plans.get(g.name), heads.get(g.name), spaces, name))
        if outcomes[-1].error is not None and r.stop_on_error:
            break
    return outcomes


# -- before any work ----------------------------------------------------------------------------


def _check_folders(r: Request) -> None:
    dataset, output, work = (p.resolve() for p in (r.dataset, r.output, r.work))
    if not (dataset / "dataset_description.json").is_file():
        raise RequestError(f"{r.dataset} is no BIDS dataset: it has no dataset_description.json")
    if output == dataset:
        raise RequestError(
            f"the output folder is the dataset itself: choose another one, for instance "
            f"{r.dataset / 'derivatives' / 'larmorprepx'}"
        )
    if work.is_relative_to(dataset):
        raise RequestError(
            "the working folder (-w) lies inside the dataset: choose one outside, its files would "
            "be taken for the dataset's"
        )
    theirs = output / "dataset_description.json"
    if not theirs.is_file():
        return
    try:
        made = json.loads(theirs.read_text(encoding="utf-8")).get("GeneratedBy") or [{}]
        by = {str(m.get("Name")): str(m.get("Version", "?")) for m in made}
    except (ValueError, AttributeError):
        by = {}
    if "larmorprepx" not in by:
        who = ", ".join(f"{k} {v}" for k, v in by.items() if k != "None") or "something else"
        raise RequestError(
            f"{r.output} holds the output of {who}, whose files have the same names as "
            "larmorprepx's: choose another folder"
        )
    if by["larmorprepx"] != __version__:
        _LOGGER.warning(
            "%s holds results of larmorprepx %s; this is %s",
            r.output,
            by["larmorprepx"],
            __version__,
        )


def _find(r: Request) -> tuple[Any, list[Group]]:
    """The dataset's index, and the groups of images to process."""
    from larmorx.niworkflows import collect_participants
    from larmorx.niworkflows.participants import BIDSError
    from larmorx.pipelines.larmorprepx.estimators import fmriprep_layout

    defects = r.settings.upstream_defects
    layout = fmriprep_layout(r.dataset, r.participants, upstream_defects=defects)
    try:
        labels = collect_participants(layout, r.participants, strict=True)
    except BIDSError as exc:
        there = sorted(p.name[4:] for p in r.dataset.glob("sub-*") if p.is_dir())
        if not there:
            raise RequestError(f"{r.dataset} has no participant (no folder sub-...)") from exc
        missing = sorted(set(r.participants or ()) - set(there))
        some = ", ".join(there[:8]) + (", ..." if len(there) > 8 else "")
        raise RequestError(
            f"{r.dataset} has no participant {', '.join(missing) or '?'}; it has {some}"
        ) from exc
    filters = read_filters(r.filters) if r.filters is not None else None
    sessionwise = r.reference == "sessionwise"
    return layout, [
        collect(
            layout,
            g,
            chosen=sessionwise or bool(r.sessions),
            filters=filters,
            task=None if r.functional is None else r.functional.task,
            upstream_defects=defects,
        )
        for g in groups(layout, labels, sessions=r.sessions, sessionwise=sessionwise)
    ]


def _plan(r: Request, layout: Any, group: Group) -> Plan:
    """The participant's functional runs and their field maps."""
    assert r.functional is not None
    return functional.plan(
        layout,
        group,
        r.functional,
        r.settings,
        chosen=r.reference == "sessionwise" or bool(r.sessions),
        filters=read_filters(r.filters) if r.filters is not None else None,
    )


def _reconstruction(folder: Path, group: Group) -> surfaces.Reconstruction:
    """The participant's FreeSurfer reconstruction: fMRIPrep's names of it (``sub-01``, ``sub-01_ses-a``)."""
    name = f"sub-{group.participant}"
    if group.sessions is not None and len(group.sessions) == 1:
        name += f"_ses-{group.sessions[0]}"
    return surfaces.reconstruction(folder / name)


def _problem(group: Group) -> str | None:
    """Why a participant cannot be processed, or ``None``."""
    if not group.images["t1w"]:
        return "no T1w image found (*_T1w.nii.gz in the anat folder): the anatomy needs one"
    try:
        _ = group.lesion
    except ParticipantError as exc:
        return str(exc)
    return None


@dataclass(frozen=True)
class _Spaces:
    """The templates to register to, each output space with its template's head, the functional
    images' template; the surfaces' (``fslr``), and the head whose grid holds the structures below the cortex
    (``below``) of CIFTI files."""

    registered: tuple[Space, ...]
    written: tuple[tuple[Space, TemplateHead], ...]
    bold: BoldTemplate | None
    fslr: FsLR | None = None
    below: TemplateHead | None = None


def _spaces(r: Request) -> _Spaces:
    """Every template file the run reads, fetched now."""
    written = tuple(dict.fromkeys(r.spaces)) if r.level == "full" else ()
    also = (BELOW,) if r.cifti is not None else ()
    registered = tuple({s.name: s for s in (*r.spaces, ALWAYS, *also)}.values())
    finest = 2 if r.settings.sloppy else 1
    atlas = (r.skull_strip_template,) if r.skull_strip != "skip" else ()
    for s in (*registered, *written, *atlas):
        r.templates.check(s)
    for s in registered:
        r.templates.head(s, finest)
    for s in atlas:
        r.templates.brain(s.template, s.cohort)
    return _Spaces(
        registered,
        tuple(
            (s, r.templates.head(s, finest if s.resolution == "native" else int(s.resolution)))
            for s in written
        ),
        None if r.functional is None else r.templates.bold(),
        None if r.reconstructions is None else r.templates.fslr(r.cifti or "91k"),
        None if r.cifti is None else r.templates.head(BELOW, int(GRAYORDINATES[r.cifti][3])),
    )


def _check_memory(
    r: Request, todo: Sequence[Group], plans: Mapping[str, Plan], spaces: _Spaces
) -> None:
    """Whether ``--mem`` is enough for the largest images: said, not refused, as it is an estimate."""
    needed = {}
    for g in todo:
        try:
            runs = plans[g.name].runs if g.name in plans else ()
            grids = [head.head for _, head in spaces.written]
            each = [functional.memory(run, grids) for run in runs]
            needed[g.name] = max(anatomy.memory(g.images["t1w"]), *each, 0)
        except (OSError, ValueError):  # a file that is no image: its participant fails and says so
            continue
    if not needed:
        return
    name = max(needed, key=lambda k: needed[k])
    if r.memory is not None and needed[name] > r.memory:
        _LOGGER.warning(
            "%s needs about %.1f GB of memory and --mem gives %.1f: the system may stop it",
            name,
            needed[name],
            r.memory,
        )
    else:
        _LOGGER.info("memory: about %.1f GB at most (%s)", needed[name], name)


def _said(todo: Sequence[Group], plans: Mapping[str, Plan], r: Request) -> str:
    """What the run will do, in one line."""
    count = sum(len(g.images["t1w"]) for g in todo)
    names = ", ".join(g.name for g in todo[:6]) + (", ..." if len(todo) > 6 else "")
    spaces = ", ".join(["T1w", *(f"{s.name} (res-{s.resolution})" for s in r.spaces)])
    images = f"{count} T1w image{'s' * (count > 1)}"
    if plans:
        runs = sum(len(p.runs) for p in plans.values())
        maps = sum(len(p.estimators) for p in plans.values())
        images += f", {runs} functional run{'s' * (runs != 1)}, {maps} field map{'s' * (maps != 1)}"
    return f"{names}; {images}; output spaces: {spaces}"


# -- one participant ----------------------------------------------------------------------------


def _participant(
    r: Request,
    group: Group,
    plan: Plan | None,
    head: surfaces.Reconstruction | None,
    spaces: _Spaces,
    name: str,
) -> Outcome:
    """A participant's images and their files; a failure is written down, not raised."""
    folder = r.output / f"sub-{group.participant}"
    if group.sessions is not None and len(group.sessions) == 1:
        folder /= f"ses-{group.sessions[0]}"
    folder = folder / "log" / name
    folder.mkdir(parents=True, exist_ok=True)
    work = Work(r.work / f"sub-{group.participant}")
    start, error, files = time.perf_counter(), None, ()
    hide = _hidden(r)
    with _log_file(folder / "larmorprepx.log", hide), _warnings_as_messages() as defects:
        _LOGGER.info("%s", group.name)
        try:
            made, files = _anatomy(r, group, head, spaces, work)
            if plan is not None:
                files += _functional(r, plan, made, spaces, work, defects)
        except Exception as exc:
            error = f"{type(exc).__name__}: {exc}"
            _LOGGER.error("%s failed: %s", group.name, error)
            trace = exc.trace if isinstance(exc, _RunsFailedError) else traceback.format_exc()
            _LOGGER.debug("%s", trace)
            (folder / "crash.txt").write_text(hide(trace), encoding="utf-8")
        seconds = time.perf_counter() - start
        if defects:
            _LOGGER.info(
                "%s in the original programs %s: %s (what each does: larmorprepx.log)",
                "known errors" if len(defects) > 1 else "a known error",
                "reproduced" if r.settings.reproduce else "corrected",
                ", ".join(sorted(defects)),
            )
        if error is None:
            _LOGGER.info("%s: done, %d files, %s", group.name, len(files), _minutes(seconds))
    record = {
        "Name": "larmorprepx",
        "Version": __version__,
        "Command": [hide(word) for word in r.command],
        "Platform": f"{platform.system()} {platform.machine()}, Python {platform.python_version()}",
        "Threads": r.settings.n_threads,
        "Settings": r.settings.key(),
        "OutputSpaces": [f"{s.name}:res-{s.resolution}" for s in r.spaces],
        "Inputs": {
            kind: [p.relative_to(r.dataset).as_posix() for p in images]
            for kind, images in group.images.items()
            if images and kind in ("t1w", "roi")
        }
        | ({} if plan is None else _runs_read(r, plan)),
        "UpstreamDefects": {
            "Mode": r.settings.upstream_defects,
            "Entries": sorted(defects),
        },
        "Stages": [
            {
                "Name": d.name,
                "Folder": d.folder.name,
                "ReadFromBefore": d.read,
                "Seconds": d.seconds,
            }
            for d in work.history
        ],
        "Seconds": round(seconds, 1),
        "Error": None if error is None else hide(error),
    }
    _write(folder / "larmorprepx.json", record)
    return Outcome(group.name, seconds, files, error)


def _runs_read(r: Request, plan: Plan) -> dict[str, Any]:
    """The functional images a participant's results come from, for the run's record."""

    def name(p: Path) -> str:
        return p.relative_to(r.dataset).as_posix() if p.is_relative_to(r.dataset) else p.name

    return {
        "bold": [name(p) for run in plan.runs for p in run.echoes],
        "sbref": [name(p) for run in plan.runs for p in run.sbref],
        "fmap": {k: [name(p) for p in e.sources] for k, e in plan.estimators.items()},
    }


@dataclass(frozen=True)
class _RunDone:
    """What a functional run leaves: its files, its stages and the entries of the defects it met."""

    files: tuple[Path, ...]
    stages: tuple[Done, ...]
    defects: tuple[str, ...]


class _RunsFailedError(RuntimeError):
    """Some of a participant's functional runs failed (``trace``: where)."""

    def __init__(self, failed: Sequence[Result]) -> None:
        super().__init__("; ".join(f"{f.name}: {f.error}" for f in failed))
        self.trace = "\n".join(f"{f.name}\n{f.trace or f.error}" for f in failed)


def _one_run(
    r: Request,
    run: BoldRun,
    made: anatomy.Anatomy,
    fieldmap: Fieldmap | None,
    template: BoldTemplate,
    targets: tuple[Target, ...],
    cifti: OnCortex | None,
    folder: Path,
    *,
    n_threads: int,
) -> _RunDone:
    """One functional run, perhaps in a process of its own."""
    assert r.functional is not None
    settings, work = replace(r.settings, n_threads=n_threads), Work(folder)
    out = Derivatives(r.output, r.templates, settings, r.dataset)
    with _warnings_as_messages() as defects:
        written = functional.process_run(
            run, made, fieldmap, template, out, work, r.functional, settings,
            native=r.native, in_t1w=r.in_t1w, targets=targets, cifti=cifti, level=r.level,
        )  # fmt: skip
    return _RunDone(tuple(written.values()), tuple(work.history), tuple(defects))


def _functional(
    r: Request, plan: Plan, made: anatomy.Anatomy, spaces: _Spaces, work: Work, defects: list[str]
) -> tuple[Path, ...]:
    """The participant's functional runs, on the anatomy as it was written: as many side by side as the
    processors and the memory allow. ``work`` and ``defects`` get their stages and entries.
    :class:`_RunsFailedError` when some failed, after the others are done."""
    assert r.functional is not None and spaces.bold is not None
    out = Derivatives(r.output, r.templates, r.settings, r.dataset)
    maps, files = functional.field_maps(plan, made, out, work, r.functional, r.settings)
    targets = tuple(
        Target(s, head, made.normalization(s).to_template) for s, head in spaces.written
    )
    cifti = None
    if r.cifti is not None and spaces.fslr is not None and spaces.below is not None:
        way = made.normalization(BELOW).to_template
        cifti = OnCortex(spaces.fslr, spaces.below.brain_mask, way)
    grids = [t.head.head for t in targets] + ([] if cifti is None else [cifti.mask])
    tasks = []
    for run in plan.runs:
        name = plan.of_run.get(run.file)
        _LOGGER.info("%s: %s", run.name, "no field map" if name is None else f"field map {name}")
        fieldmap = None if name is None else maps[name]
        words = (r, run, made, fieldmap, spaces.bold, targets, cifti, work.folder)
        tasks.append(
            Task(
                run.name,
                _one_run,
                words,
                memory=functional.memory(run, grids),
            )
        )
    done = side_by_side(tasks, n_threads=r.settings.n_threads, memory=r.memory)
    for d in done:
        if d.value is not None:
            files += d.value.files
            work.history += d.value.stages
            defects += [e for e in d.value.defects if e not in defects]
    if failed := [d for d in done if d.error is not None]:
        raise _RunsFailedError(failed)
    return files


def _anatomy(
    r: Request, group: Group, head: surfaces.Reconstruction | None, spaces: _Spaces, work: Work
) -> tuple[anatomy.Anatomy, tuple[Path, ...]]:
    images = group.images["t1w"]
    if r.skull_strip == "force" and all(anatomy.is_skull_stripped(p) for p in images):
        _LOGGER.warning(
            "%s: the T1w has no skull (nothing on its borders), and the brain extraction expects one; "
            "--skull-strip-t1w auto or skip takes it as it is",
            group.name,
        )
    made = anatomy.fit_anatomy(
        images,
        spaces.registered,
        r.templates,
        work,
        r.settings,
        lesion=group.lesion,
        skull_strip=r.skull_strip,
        skull_strip_template=r.skull_strip_template,
        longitudinal=r.reference == "unbiased",
        reconstruction=head,
        fslr=spaces.fslr,
        cifti=r.cifti is not None,
    )
    out = Derivatives(r.output, r.templates, r.settings, r.dataset)
    made, written = out.anatomy(made)
    made, of_cortex = out.cortex(made)
    files = [*written.files.values(), *of_cortex.files.values()]
    for space, head in spaces.written:
        volumes = work.run(
            anatomy.standard_volumes,
            made.brain.t1w,
            made.brain.mask,
            made.tissues,
            made.normalization(space).to_template,
            space,
            head.head,
            settings=r.settings,
        )
        files += out.standard(volumes, made.reference.sources).files.values()
    return made, tuple(files)


# -- the output folder's own files --------------------------------------------------------------


def describe(r: Request) -> None:
    """``dataset_description.json`` and ``.bidsignore`` of the output folder."""
    try:
        source = json.loads((r.dataset / "dataset_description.json").read_text(encoding="utf-8"))
    except ValueError as exc:
        raise RequestError(
            f"{r.dataset / 'dataset_description.json'}: not valid JSON ({exc})"
        ) from exc
    about: dict[str, Any] = {
        "Name": "larmorprepx: functional MRI preprocessed with larmorx",
        "BIDSVersion": "1.9.0",
        "DatasetType": "derivative",
        "GeneratedBy": [{"Name": "larmorprepx", "Version": __version__, "CodeURL": CODE_URL}],
    }
    if doi := source.get("DatasetDOI"):
        address = re.sub(r"^(doi:|https?://(dx\.)?doi\.org/)", "", str(doi).strip(), flags=re.I)
        about["SourceDatasets"] = [{"URL": f"https://doi.org/{address}", "DOI": address}]
    if licence := source.get("License"):
        about["License"] = licence
    links = {"templateflow": "https://github.com/templateflow/templateflow"}
    if raw := _link(r.dataset, r.output):
        links["raw"] = raw
    elif r.functional is not None:
        _LOGGER.info(
            "the JSON files name the raw images as bids:raw:...; dataset_description.json does not say where that "
            "is, as it would tell this computer's folders: add DatasetLinks.raw to publish them"
        )
    about["DatasetLinks"] = links
    _write(r.output / "dataset_description.json", about)
    ignore = r.output / ".bidsignore"
    ignore.write_text("\n".join(BIDSIGNORE) + "\n", encoding="utf-8", newline="\n")


def _link(dataset: Path, output: Path) -> str | None:
    """Where the raw dataset is, seen from the output folder, when the two lie side by side or one in the
    other; ``None`` when the way would tell the folders of this computer."""
    dataset, output = dataset.resolve(), output.resolve()
    if not output.is_relative_to(dataset.parent):
        return None
    return Path(os.path.relpath(dataset, output)).as_posix()


def _write(path: Path, value: Mapping[str, Any]) -> None:
    """A JSON file, whole or not at all (several runs may write one output folder)."""
    partial = path.with_name(f"{path.name}.{uuid.uuid4().hex[:6]}")
    partial.write_text(
        json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n"
    )
    partial.replace(path)


# -- messages -----------------------------------------------------------------------------------


def _minutes(seconds: float) -> str:
    return f"{seconds:.0f} s" if seconds < 90 else f"{seconds / 60:.0f} min"


def _hidden(r: Request) -> Callable[[str], str]:
    """A function that puts words in the place of this computer's folders."""
    folders = {"<work>": r.work, "<output>": r.output, "<dataset>": r.dataset}
    if r.templates.folder is not None:
        folders["<templates>"] = r.templates.folder
    folders["~"] = Path.home()
    pairs = []
    for word, folder in folders.items():
        for path in dict.fromkeys((folder, folder.absolute(), folder.resolve())):
            if len(path.parts) > 1:
                pairs.append((os.fspath(path), word))
    pairs.sort(key=lambda p: -len(p[0]))

    def hide(text: str) -> str:
        for path, word in pairs:
            text = text.replace(path, word)
        return text

    return hide


class _Hiding(logging.Formatter):
    """Messages with their time, this computer's folders hidden."""

    def __init__(self, hide: Callable[[str], str]) -> None:
        super().__init__("%(asctime)s %(levelname)s %(message)s", "%Y-%m-%d %H:%M:%S")
        self.hide = hide

    def format(self, record: logging.LogRecord) -> str:
        return self.hide(super().format(record))


@contextmanager
def _log_file(path: Path, hide: Callable[[str], str]) -> Iterator[None]:
    """The messages written to ``path`` too."""
    handler = logging.FileHandler(path, encoding="utf-8")
    handler.setFormatter(_Hiding(hide))
    level = _LOGGER.level
    _LOGGER.setLevel(logging.DEBUG)
    _LOGGER.addHandler(handler)
    try:
        yield
    finally:
        _LOGGER.setLevel(level)
        _LOGGER.removeHandler(handler)
        handler.close()


@contextmanager
def _warnings_as_messages(defects: int = logging.DEBUG) -> Iterator[list[str]]:
    """larmorx's warnings as messages of the run, each text once, and the entries of the defects among
    them (``ANTS-43``). ``defects``: the level of their explanations, by default for the log and, with
    ``-v``, the screen, as for the other libraries' warnings."""
    said: set[str] = set()
    entries: list[str] = []

    def show(message: Any, category: Any, *_: Any, **__: Any) -> None:
        text = " ".join(str(message).split())
        if text in said:
            return
        said.add(text)
        defect = isinstance(message, UpstreamDefectWarning)
        if defect and message.entry not in entries:
            entries.append(message.entry)
        other = logging.WARNING if issubclass(category, UserWarning) else logging.DEBUG
        _LOGGER.log(defects if defect else other, "%s", text)

    with warnings.catch_warnings():
        warnings.simplefilter("always")
        warnings.showwarning = show
        yield entries
