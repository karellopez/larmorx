# SPDX-License-Identifier: Apache-2.0
"""One run of larmorprepx: a dataset in, derivatives out.

:class:`Request` is what the command was asked for. :func:`run` looks at everything that can stop
the run before it starts any work (the images, the templates, the programs), then processes the
participants, as many tasks side by side as the processors and the memory allow (:mod:`.parallel`: an anatomy, then its
functional runs): what fails is said and the others go on. Beside the
derivatives it writes ``dataset_description.json``, ``.bidsignore`` and, for each participant,
``log/<run>/`` with the run's messages, its settings and its stages.

The files' words follow fMRIPrep 25.2.6's ``utils/bids.py`` (``write_derivative_description``,
``write_bidsignore``; Apache-2.0, the NiPreps developers). No path of the computer is written into a
file that is published with the derivatives, except in what an error said.
"""

from __future__ import annotations

import contextlib
import json
import logging
import os
import platform
import re
import time
import uuid
import warnings
from collections.abc import Callable, Iterator, Mapping, Sequence
from contextlib import contextmanager
from dataclasses import dataclass, replace
from pathlib import Path
from typing import Any, Literal

from larmorx import __version__
from larmorx._defects import UpstreamDefectWarning
from larmorx.pipelines.larmorprepx import anatomy, functional, precomputed, reconall, surfaces
from larmorx.pipelines.larmorprepx.derivatives import Derivatives
from larmorx.pipelines.larmorprepx.distortion import Fieldmap
from larmorx.pipelines.larmorprepx.functional import OnCortex, Options, Plan, Target
from larmorx.pipelines.larmorprepx.parallel import STOP, Result, Task, group_of, side_by_side
from larmorx.pipelines.larmorprepx.participants import (
    BoldRun,
    Group,
    ParticipantError,
    collect,
    groups,
    read_filters,
)
from larmorx.pipelines.larmorprepx.precomputed import Found
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.templates import (
    BoldTemplate,
    FsLR,
    Space,
    SurfaceSpace,
    TemplateHead,
    Templates,
)
from larmorx.pipelines.larmorprepx.tools import check
from larmorx.pipelines.larmorprepx.work import Done, Work, file_digest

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
    (``None``: only the anatomy); ``native``, ``in_t1w``: write them in the run's own space, in the T1w's; ``surfaces``: on
    these surfaces (``"fsnative"``, ``"fsaverage5"``, ``"onavg:den-10k"``);
    ``memory``: what it may use (GB; ``None``: not said);
    ``skull_strip``: ``"force"``, ``"skip"`` or ``"auto"``; ``reconstructions``: FreeSurfer's folder of participants, whose
    surfaces are then used (``None``: the volume alone); ``reconstruct``: make there those that are missing, and with
    ``submillimetre`` those of small voxels at their own size (:func:`.reconall.reconstruct`); ``contrasts``: which other images of the
    head are used with a reconstruction (``"t2w"``, ``"flair"``); ``cifti``: write CIFTI files of this kind (``"91k"``, ``"170k"``);
    ``folds``: refine the way to fsLR by the folds, and how much that may stretch (``None``: FreeSurfer's registration alone);
    ``derivatives``: folders of earlier runs with their names, whose anatomical files are taken in the place of the stages that would make
    them (:mod:`.precomputed`; a later one goes before an earlier); ``command``: the words the run was started with, for its record."""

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
    surfaces: tuple[str, ...] = ()
    reference: str = "first-lex"
    skull_strip: str = "force"
    skull_strip_template: Space = HEADS
    filters: Path | None = None
    memory: float | None = None
    reconstructions: Path | None = None
    reconstruct: bool = False
    contrasts: tuple[str, ...] = ("t2w", "flair")
    submillimetre: bool = True
    cifti: str | None = None
    folds: Literal["gentle", "moderate"] | None = "gentle"
    stop_on_error: bool = False
    derivatives: tuple[tuple[str, Path], ...] = ()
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
        heads: dict[str, surfaces.Reconstruction | reconall.ToMake] = {}
        for g in found:
            if g.name in problems or r.reconstructions is None:
                continue
            try:
                heads[g.name] = _reconstruction(r, r.reconstructions, g)
            except surfaces.ReconstructionError as exc:
                problems[g.name] = str(exc)
        before: dict[str, Found] = {}
        for g in found:
            if g.name in problems or not r.derivatives:
                continue
            try:
                before[g.name] = _before(r, g)
            except precomputed.PrecomputedError as exc:
                problems[g.name] = str(exc)
        todo = [g for g in found if g.name not in problems]
        if not todo:
            raise ParticipantError("; ".join(f"{k}: {v}" for k, v in problems.items()))
        needed = dict.fromkeys(p for g in todo for p in anatomy.programs(g.images["t1w"]))
        cortex = r.reconstructions is not None
        to_make = any(isinstance(heads.get(g.name), reconall.ToMake) for g in todo)
        needed |= dict.fromkeys(reconall.programs() if to_make else ())
        second = any(_contrasts(r, g)[0] for g in todo)
        needed |= dict.fromkeys(surfaces.programs(second) if cortex else ())
        needed |= dict.fromkeys(
            p
            for t in plans.values()
            for p in functional.programs(
                t, cortex=cortex, surfaces=any(":" not in s for s in r.surfaces)
            )
        )
        check(needed, r.settings)
        if to_make:
            reconall.atlases(
                r.settings, any(any(reconall.contrast(*_contrasts(r, g))) for g in todo)
            )
            for g in todo:
                if isinstance(head := heads.get(g.name), reconall.ToMake):
                    reconall.check_folder(
                        r.work / f"sub-{g.participant}", head.place.name, r.settings
                    )
        spaces = _spaces(r)
    r.output.mkdir(parents=True, exist_ok=True)
    describe(r)
    if spaces.labels is not None:
        _out(r).names_of_labels(spaces.labels)
    name = f"{time.strftime('%Y%m%d-%H%M%S')}_{uuid.uuid4()}"
    _LOGGER.info(
        "larmorprepx %s, %s threads: %s",
        __version__,
        r.settings.n_threads,
        _said(todo, plans, heads, r),
    )
    _check_memory(r, todo, plans, spaces)
    outcomes = [Outcome(k, 0.0, error=v) for k, v in problems.items()]
    for k, v in problems.items():
        _LOGGER.warning("%s is left out: %s", k, v)
    cases = {
        g.name: _Case(r, g, plans.get(g.name), heads.get(g.name), spaces, before.get(g.name), name)
        for g in todo
    }
    made: list[Outcome] = []

    def then(task: Task, result: Result) -> Sequence[Task]:
        case = cases[str(task.group)]
        more = case.after(task, result)
        if case.outcome is None:
            return more
        made.append(case.outcome)
        case.close()
        return STOP if case.outcome.error is not None and r.stop_on_error else more

    with contextlib.ExitStack() as stack:
        stack.callback(_LOGGER.setLevel, _LOGGER.level)
        _LOGGER.setLevel(logging.DEBUG)  # the log files hold more than the screen shows
        for case in cases.values():
            stack.callback(case.close)
        side_by_side(
            [case.first() for case in cases.values()],
            n_threads=r.settings.n_threads,
            memory=r.memory,
            then=then,
        )
    order = list(cases)
    return outcomes + sorted(made, key=lambda o: order.index(o.name))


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


def _reconstruction(
    r: Request, folder: Path, group: Group
) -> surfaces.Reconstruction | reconall.ToMake:
    """The participant's FreeSurfer reconstruction: fMRIPrep's names of it (``sub-01``, ``sub-01_ses-a``). One that is there and was not
    made by larmorprepx is used as it is; with ``r.reconstruct`` one that is not there is to be made."""
    name = f"sub-{group.participant}"
    if group.sessions is not None and len(group.sessions) == 1:
        name += f"_ses-{group.sessions[0]}"
    place = folder / name
    if not r.reconstruct:
        return surfaces.reconstruction(place)
    if not place.exists() or reconall.is_ours(place):
        return reconall.ToMake(place, r.submillimetre)
    try:
        made = surfaces.reconstruction(place)
    except surfaces.ReconstructionError as exc:
        raise surfaces.ReconstructionError(
            f"{exc}. larmorprepx did not make it: finish it there, or take it away to have it made anew"
        ) from exc
    _LOGGER.info("%s: the FreeSurfer reconstruction that is there is used as it is", group.name)
    return made


def _before(r: Request, group: Group) -> Found:
    """What earlier runs left of the participant's anatomy (``--derivatives``)."""
    alone = group.sessions is not None and len(group.sessions) == 1
    session = group.sessions[0] if alone and group.sessions is not None else None
    spaces = [s.name for s in _registered(r)]
    made = precomputed.find(dict(r.derivatives), group.participant, session, spaces)
    names = [*made.files, *(["the sphere on fsLR"] if made.folds is not None else [])]
    if names:
        _LOGGER.info("%s: from earlier runs (--derivatives): %s", group.name, ", ".join(names))
    else:
        folders = ", ".join(name for name, _ in r.derivatives)
        _LOGGER.warning("%s: --derivatives (%s) hold nothing of its anatomy", group.name, folders)
    return made


def _contrasts(r: Request, group: Group) -> tuple[tuple[Path, ...], tuple[Path, ...]]:
    """The participant's T2w and FLAIR images, those that are used."""
    t2w, flair = (group.images.get(k, ()) if k in r.contrasts else () for k in ("t2w", "flair"))
    return tuple(t2w), tuple(flair)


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
    (``below``) of CIFTI files; FreeSurfer's ``surfaces`` the functional images are written on, and the names of
    its ``labels``."""

    registered: tuple[Space, ...]
    written: tuple[tuple[Space, TemplateHead], ...]
    bold: BoldTemplate | None
    fslr: FsLR | None = None
    below: TemplateHead | None = None
    surfaces: tuple[SurfaceSpace, ...] = ()
    labels: Path | None = None


def _registered(r: Request) -> tuple[Space, ...]:
    """The templates every head is registered to."""
    also = (BELOW,) if r.cifti is not None else ()
    return tuple({s.name: s for s in (*r.spaces, ALWAYS, *also)}.values())


def _spaces(r: Request) -> _Spaces:
    """Every template file the run reads, fetched now."""
    written = tuple(dict.fromkeys(r.spaces)) if r.level == "full" else ()
    registered = _registered(r)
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
        None
        if r.reconstructions is None
        else r.templates.fslr(r.cifti or "91k", folds=r.folds is not None),
        None
        if r.cifti is None
        else r.templates.below_cortex(r.cifti, once=not r.settings.reproduce),
        _surfaces(r),
        _labels(r),
    )


def _labels(r: Request) -> Path | None:
    if r.reconstructions is None:
        return None
    found = r.templates.names_of_labels()
    if found is None:
        _LOGGER.warning(
            "no names of the segmentations' labels (desc-aseg_dseg.tsv): the templates' folder has no "
            "tpl-fsaverage/tpl-fsaverage_seg-aparc_dseg.tsv"
        )
    return found


def _surfaces(r: Request) -> tuple[SurfaceSpace, ...]:
    if r.functional is None or r.level != "full":
        return ()
    names = dict.fromkeys(r.surfaces)
    return tuple(r.templates.surface(n, parcels=r.functional.wall_nan) for n in names)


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
            made = reconall.memory(r.settings) if r.reconstruct else 0
            needed[g.name] = max(anatomy.memory(g.images["t1w"]), *each, made)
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


def _said(
    todo: Sequence[Group],
    plans: Mapping[str, Plan],
    heads: Mapping[str, surfaces.Reconstruction | reconall.ToMake],
    r: Request,
) -> str:
    """What the run will do, in one line."""
    count = sum(len(g.images["t1w"]) for g in todo)
    names = ", ".join(g.name for g in todo[:6]) + (", ..." if len(todo) > 6 else "")
    spaces = ", ".join(["T1w", *(f"{s.name} (res-{s.resolution})" for s in r.spaces)])
    images = f"{count} T1w image{'s' * (count > 1)}"
    if plans:
        runs = sum(len(p.runs) for p in plans.values())
        maps = sum(len(p.estimators) for p in plans.values())
        images += f", {runs} functional run{'s' * (runs != 1)}, {maps} field map{'s' * (maps != 1)}"
    if r.reconstructions is not None:
        to_make = any(isinstance(heads.get(g.name), reconall.ToMake) for g in todo)
        images += ", recon-all" if to_make else ", FreeSurfer's surfaces"
    else:
        images += ", the volume alone"
    if plans:
        spaces += "".join(f", {name}" for name in r.surfaces)
    spaces += f", fsLR ({r.cifti} CIFTI files)" if r.cifti is not None else ""
    return f"{names}; {images}; output spaces: {spaces}"


# -- one participant ----------------------------------------------------------------------------


#: The processors an anatomy gets at least, when there are so many: its registrations gain by them.
FOR_AN_ANATOMY = 4


class _Case:
    """A participant on the way: :meth:`first` is its anatomy (with its field maps), :meth:`after` takes what a task left and gives
    those that follow, its functional runs. ``outcome``: what became of it, once nothing is left to do; a failure is
    written down, not raised."""

    def __init__(
        self,
        r: Request,
        group: Group,
        plan: Plan | None,
        head: surfaces.Reconstruction | reconall.ToMake | None,
        spaces: _Spaces,
        before: Found | None,
        name: str,
    ) -> None:
        self.r, self.group, self.plan, self.head, self.spaces = r, group, plan, head, spaces
        self.before = before
        folder = r.output / f"sub-{group.participant}"
        if group.sessions is not None and len(group.sessions) == 1:
            folder /= f"ses-{group.sessions[0]}"
        self.folder = folder / "log" / name
        self.work = r.work / f"sub-{group.participant}"
        self.hide = _hidden(r)
        self.start = time.perf_counter()
        self.done: dict[str, _Left] = {}
        self.order = [group.name]
        self.left, self.failed = 1, list[Result]()
        self.outcome: Outcome | None = None
        self.log = _LogFile(self.folder / "larmorprepx.log", self.hide, group.name)
        _LOGGER.addHandler(self.log)

    def close(self) -> None:
        _LOGGER.removeHandler(self.log)
        self.log.close()

    def say(self, level: int, text: str, *words: Any) -> None:
        """A message of the participant's, whatever runs meanwhile."""
        _LOGGER.log(level, text, *words, extra={"group": self.group.name})

    def first(self) -> Task:
        g = self.group
        words = (self.r, g, self.head, self.plan, self.spaces, self.before, self.work)
        return Task(
            g.name,
            _anatomy_first,
            words,
            memory=_memory(g, self.head, self.r.settings),
            threads=FOR_AN_ANATOMY,
            group=g.name,
        )

    def after(self, task: Task, result: Result) -> list[Task]:
        """The tasks that follow from ``task``; :attr:`outcome` is there when it was the last."""
        self.left -= 1
        more: list[Task] = []
        if result.error is not None:
            self.failed.append(result)
        else:
            self.done[task.name] = result.value
            if task.function is _anatomy_first and self.plan is not None:
                more = self._runs(result.value)
                self.order += [t.name for t in more]
                self.left += len(more)
        if not self.left:
            self._end()
        return more

    def _runs(self, first: _First) -> list[Task]:
        """The participant's functional runs, on the anatomy as it was written."""
        r, plan, spaces, made = self.r, self.plan, self.spaces, first.made
        assert plan is not None and spaces.bold is not None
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
            what = "no field map" if name is None else f"field map {name}"
            self.say(logging.INFO, "%s: %s", run.name, what)
            fieldmap = None if name is None else first.maps[name]
            words = (
                r,
                run,
                made,
                fieldmap,
                spaces.bold,
                targets,
                cifti,
                spaces.surfaces,
                self.work,
            )
            memory = functional.memory(run, grids)
            tasks.append(Task(run.name, _one_run, words, memory=memory, group=self.group.name))
        return tasks

    def _end(self) -> None:
        r, plan, seconds = self.r, self.plan, time.perf_counter() - self.start
        error, name = None, self.group.name
        parts = [n for n in self.order if n in self.done]  # in the runs' order
        done = [self.done[n] for n in parts]
        files = tuple(f for d in done for f in d.files)
        defects = sorted({e for d in done for e in d.defects})
        if self.failed:
            error = "; ".join(
                str(f.error) if f.name == name else f"{f.name}: {f.error}" for f in self.failed
            )
            trace = "\n".join(f"{f.name}\n{f.trace or f.error}" for f in self.failed)
            self.say(logging.ERROR, "%s failed: %s", name, error)
            self.say(logging.DEBUG, "%s", trace)
            self.folder.mkdir(parents=True, exist_ok=True)
            (self.folder / "crash.txt").write_text(self.hide(trace), encoding="utf-8")
        if defects:
            self.say(
                logging.INFO,
                "%s in the original programs %s: %s (what each does: larmorprepx.log)",
                "known errors" if len(defects) > 1 else "a known error",
                "reproduced" if r.settings.reproduce else "corrected",
                ", ".join(defects),
            )
        if error is None:
            count, spent = len(files), _minutes(seconds)
            self.say(logging.INFO, "%s: done, %d files, %s", name, count, spent)
        record = {
            "Name": "larmorprepx",
            "Version": __version__,
            "Command": [self.hide(word) for word in r.command],
            "Platform": f"{platform.system()} {platform.machine()}, Python {platform.python_version()}",
            "Threads": r.settings.n_threads,
            "Settings": r.settings.key(),
            "OutputSpaces": [*(f"{s.name}:res-{s.resolution}" for s in r.spaces), *r.surfaces],
            "Surfaces": self.head is not None,
            "Templates": {k: file_digest(p) for k, p in sorted(r.templates.used.items())},
            "Inputs": {
                kind: [p.relative_to(r.dataset).as_posix() for p in images]
                for kind, images in self.group.images.items()
                if images
                and kind in ("t1w", "roi", *(r.contrasts if self.head is not None else ()))
            }
            | ({} if plan is None else _runs_read(r, plan)),
            "Derivatives": {}
            if self.before is None
            else {k: _below(r.derivatives, p) for k, p in self.before.files.items()},
            "UpstreamDefects": {
                "Mode": r.settings.upstream_defects,
                "Entries": defects,
            },
            "Anatomy": self.done[self.group.name].facts if self.group.name in self.done else {},
            "Runs": {n: d.facts for n, d in self.done.items() if n != self.group.name},
            "Stages": [
                {
                    "Name": d.name,
                    "Of": name,
                    "Folder": d.folder.name,
                    "ReadFromBefore": d.read,
                    "Seconds": d.seconds,
                    "Memory": d.memory,
                    "Options": dict(d.options),
                }
                for name, part in zip(parts, done, strict=True)
                for d in part.stages
            ],
            "Seconds": round(seconds, 1),
            "Error": None if error is None else self.hide(error),
        }
        _write(self.folder / "larmorprepx.json", record)
        self.outcome = Outcome(name, seconds, files, error)


def _memory(
    group: Group, head: surfaces.Reconstruction | reconall.ToMake | None, settings: Settings
) -> float:
    """What a participant's anatomy needs (GB)."""
    needed = _or_none(anatomy.memory, group.images["t1w"]) or 0.0
    return max(needed, reconall.memory(settings)) if isinstance(head, reconall.ToMake) else needed


def _or_none(function: Callable[..., Any], *args: Any) -> Any:
    """What ``function`` returns, ``None`` for a file that is no image (its task fails and says so)."""
    try:
        return function(*args)
    except (OSError, ValueError):
        return None


def _below(folders: Sequence[tuple[str, Path]], file: Path) -> str:
    """A file of one of the named ``folders``, without where on this computer it lies."""
    for name, folder in folders:
        if file.is_relative_to(folder):
            return f"<{name}>/{file.relative_to(folder).as_posix()}"
    return file.name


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
class _Left:
    """What a task leaves: its files, its stages, the entries of the defects it met, and what else its record says."""

    files: tuple[Path, ...]
    stages: tuple[Done, ...]
    defects: tuple[str, ...]
    facts: Mapping[str, Any]


@dataclass(frozen=True)
class _First(_Left):
    """Of a participant's first task: the anatomy and the field maps, as they were written."""

    made: anatomy.Anatomy
    maps: Mapping[str, Fieldmap]


def _one_run(
    r: Request,
    run: BoldRun,
    made: anatomy.Anatomy,
    fieldmap: Fieldmap | None,
    template: BoldTemplate,
    targets: tuple[Target, ...],
    cifti: OnCortex | None,
    surfaces: tuple[SurfaceSpace, ...],
    folder: Path,
    *,
    n_threads: int,
) -> _Left:
    """One functional run, perhaps in a process of its own."""
    assert r.functional is not None
    settings, work = replace(r.settings, n_threads=n_threads), Work(folder)
    out = _out(replace(r, settings=settings))
    facts: dict[str, Any] = {}
    with _warnings_as_messages() as defects:
        written = functional.process_run(
            run, made, fieldmap, template, out, work, r.functional, settings,
            native=r.native, in_t1w=r.in_t1w, targets=targets, cifti=cifti, surfaces=surfaces, level=r.level, facts=facts,
        )  # fmt: skip
    return _Left(tuple(written.values()), tuple(work.history), tuple(defects), facts)


def _anatomy_first(
    r: Request,
    group: Group,
    head: surfaces.Reconstruction | reconall.ToMake | None,
    plan: Plan | None,
    spaces: _Spaces,
    before: Found | None,
    folder: Path,
    *,
    n_threads: int,
) -> _First:
    """A participant's anatomy and its field maps, perhaps in a process of its own."""
    r = replace(r, settings=replace(r.settings, n_threads=n_threads))
    work, maps = Work(folder), dict[str, Fieldmap]()
    with _warnings_as_messages() as defects:
        _LOGGER.info("%s: the anatomy", group.name)
        made, files = _anatomy(r, group, head, spaces, before, work)
        if plan is not None:
            assert r.functional is not None
            out = _out(r)
            maps, more = functional.field_maps(plan, made, out, work, r.functional, r.settings)
            files += more
    head = made.reference
    facts = {
        "Images": [p.name for p in head.sources],
        "LeftOut": [p.name for p in head.dropped],
        "Size": list(head.shape),
        "VoxelSize": [round(float(z), 4) for z in head.zooms],
        "HeaderNote": head.header_note,
        "FieldMaps": {} if plan is None else {k: e.kind for k, e in plan.estimators.items()},
    }
    return _First(files, tuple(work.history), tuple(defects), facts, made, maps)


def _anatomy(
    r: Request,
    group: Group,
    head: surfaces.Reconstruction | reconall.ToMake | None,
    spaces: _Spaces,
    before: Found | None,
    work: Work,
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
        distortion=r.folds or "gentle",
        cifti=r.cifti is not None,
        t2w=_contrasts(r, group)[0],
        flair=_contrasts(r, group)[1],
        found=before,
    )
    out = _out(r)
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


def _out(r: Request) -> Derivatives:
    return Derivatives(r.output, r.templates, r.settings, r.dataset, dict(r.derivatives))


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
    for name, folder in r.derivatives:
        if there := _link(folder, r.output):
            links[name] = there
        else:
            _LOGGER.info("the JSON files name files of --derivatives as bids:%s:...: add DatasetLinks.%s to publish them", name, name)  # fmt: skip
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
    if r.reconstructions is not None:
        folders["<freesurfer>"] = r.reconstructions
    folders |= {f"<{name}>": folder for name, folder in r.derivatives}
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


class _LogFile(logging.FileHandler):
    """A participant's messages, written to its own file from the first one on."""

    def __init__(self, path: Path, hide: Callable[[str], str], name: str) -> None:
        super().__init__(path, encoding="utf-8", delay=True)
        self.setFormatter(_Hiding(hide))
        self.addFilter(lambda record: group_of(record) == name)

    def _open(self) -> Any:
        Path(self.baseFilename).parent.mkdir(parents=True, exist_ok=True)
        return super()._open()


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
