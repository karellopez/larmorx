# SPDX-License-Identifier: Apache-2.0
"""What a dataset holds for each participant, and which of it is processed together.

:func:`groups` lists the runs of the pipeline (a participant, or one session of it) and
:func:`collect` a group's images. Ported from niworkflows 1.15.4's ``utils/bids.py``
(``DEFAULT_BIDS_QUERIES``, ``collect_data``; the same in 1.15.2) and fMRIPrep 25.2.6's
``config.py`` (``_create_processing_groups``) and ``cli/parser.py`` (``_bids_filter``); Apache-2.0,
the NiPreps developers. The dataset is a :class:`larmorx.bids.BIDSLayout`
(:func:`.estimators.fmriprep_layout`).

Corrected by default (``upstream_defects="reproduce"`` gives fMRIPrep's result):

- PIPE-96: in a participant with sessions, fMRIPrep 25.2 asks for the images of these sessions
  (``--track-sessions``, its default), so an image that names none, a T1w beside the sessions'
  folders for instance, is not found. Here it is the participant's like the others.
- PIPE-104: of a run with two echoes fMRIPrep makes two runs whose files have the same names (the echo is
  left out of them), so one overwrites the other; its own check for this case is never reached. Here such a run
  is an error that says what to choose, in both modes: which echo's files stay is chance.
- PIPE-98: fMRIPrep takes any mask of the anat folder (``*_roi``) for a lesion the registration leaves
  out, whatever its label says it is, and stops when there are two. Here the lesion is the mask
  labelled so (``label-lesion``) or one without a label.
"""

from __future__ import annotations

import json
import os
import re
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from larmorx import _defects
from larmorx._defects import UpstreamDefectsName
from larmorx.bids import BIDSLayout, Query
from larmorx.bids.layout import listify

__all__ = [
    "BoldRun",
    "Group",
    "ParticipantError",
    "collect",
    "functional_runs",
    "groups",
    "read_filters",
]

#: fMRIPrep's queries: what each kind of image is, in BIDS' words.
QUERIES: dict[str, dict[str, Any]] = {
    "bold": {"datatype": "func", "suffix": "bold", "part": ["mag", None]},
    "flair": {"datatype": "anat", "suffix": "FLAIR", "part": ["mag", None]},
    "roi": {"datatype": "anat", "suffix": "roi"},
    "sbref": {"datatype": "func", "suffix": "sbref", "part": ["mag", None]},
    "t1w": {"datatype": "anat", "suffix": "T1w", "part": ["mag", None]},
    "t2w": {"datatype": "anat", "suffix": "T2w", "part": ["mag", None]},
}


class ParticipantError(ValueError):
    """A participant whose images cannot be processed."""


@dataclass(frozen=True)
class Group:
    """Images processed together: a participant's (``sessions``: which; ``None``: they have no
    sessions), by their kind (``t1w``, ``t2w``, ``flair``, ``roi``, ``bold``, ``sbref``)."""

    participant: str
    sessions: tuple[str, ...] | None
    images: Mapping[str, tuple[Path, ...]] = field(default_factory=dict)

    @property
    def name(self) -> str:
        """``sub-01``, or ``sub-01_ses-pre`` for one session."""
        if self.sessions is not None and len(self.sessions) == 1:
            return f"sub-{self.participant}_ses-{self.sessions[0]}"
        return f"sub-{self.participant}"

    @property
    def lesion(self) -> Path | None:
        """The lesion mask, if there is one (``*_label-lesion_roi``)."""
        found = self.images.get("roi", ())
        if len(found) > 1:
            names = ", ".join(p.name for p in found)
            raise ParticipantError(
                f"{len(found)} lesion masks ({names}) and the registration takes one: choose it "
                'with --bids-filter-file, {"roi": {"run": 1}} for instance'
            )
        return found[0] if found else None


@dataclass(frozen=True)
class BoldRun:
    """A functional run: its ``echoes`` (the shortest first; one, for most data), each one's BIDS metadata, and
    its single-band references (``sbref``, the shortest echo first)."""

    echoes: tuple[Path, ...]
    metadata: tuple[Mapping[str, Any], ...]
    sbref: tuple[Path, ...] = ()

    @property
    def file(self) -> Path:
        """The run's first echo: head motion, the reference and the names of the outputs come from it."""
        return self.echoes[0]

    @property
    def name(self) -> str:
        """``task-rest_run-01``: the file's name without the participant, the echo and the suffix."""
        parts = self.file.name.split("_")[1:-1]
        return "_".join(p for p in parts if not (p.startswith("echo-") and len(self.echoes) > 1))

    @property
    def multi_echo(self) -> bool:
        return len(self.echoes) > 1


def functional_runs(
    layout: BIDSLayout,
    group: Group,
    *,
    echo: int | None = None,
    use_sbref: bool = True,
    filters: Mapping[str, Mapping[str, Any]] | None = None,
) -> list[BoldRun]:
    """``group``'s functional runs, in the order of their names: fMRIPrep's ``bold_runs`` and
    ``get_sbrefs`` (``filters``: the ones of ``sbref`` apply). ``echo``: only this echo of every run."""

    def metadata(path: Path) -> dict[str, Any]:
        return dict(layout.get_metadata(os.fspath(path)))

    together: dict[str, list[Path]] = {}
    for path in group.images.get("bold", ()):
        found = re.search(r"_echo-(\d+)", path.name)
        if echo is not None and (found is None or int(found[1]) != echo):
            continue
        together.setdefault(re.sub(r"_echo-\d+", "", os.fspath(path)), []).append(path)
    runs = []
    for files in together.values():
        known = {p: metadata(p) for p in files}
        files = sorted(files, key=lambda p: known[p].get("EchoTime", 0))
        if len(files) == 2:
            raise ParticipantError(
                f"{files[0].name} has two echoes: three or more can be combined, of two choose one "
                "with --echo-idx (PIPE-104: fMRIPrep writes the files of both under the same names)"
            )
        sbref: list[Path] = []
        if use_sbref:
            from larmorx.bids import parse_file_entities

            each = [parse_file_entities(os.fspath(p)) for p in files]
            shared = {
                k: sorted({e[k] for e in each if k in e}) for e in each for k in e if k != "echo"
            }
            query: dict[str, Any] = {k: v[0] if len(v) == 1 else v for k, v in shared.items()}
            query |= {"suffix": "sbref", "extension": [".nii", ".nii.gz"]}
            query |= dict((filters or {}).get("sbref", {}))
            sbref = [Path(p) for p in layout.get(return_type="file", **query)]
            sbref.sort(key=lambda p: metadata(p).get("EchoTime", 0))
        runs.append(BoldRun(tuple(files), tuple(known[p] for p in files), tuple(sbref)))
    return runs


def groups(
    layout: BIDSLayout,
    participants: Sequence[str],
    *,
    sessions: Sequence[str] | None = None,
    sessionwise: bool = False,
) -> list[Group]:
    """The groups to process, without their images: one a participant, or with ``sessionwise`` one a
    session. ``sessions``: only these."""
    out = []
    for label in participants:
        found = layout.get_sessions(
            scope="raw", subject=label, session=list(sessions) if sessions else Query.OPTIONAL
        )
        if sessions and not found:
            raise ParticipantError(f"sub-{label} has no session {' or '.join(sessions)}")
        if sessionwise and found:
            out += [Group(label, (s,)) for s in found]
        else:
            out.append(Group(label, tuple(found) or None))
    return out


def collect(
    layout: BIDSLayout,
    group: Group,
    *,
    chosen: bool = False,
    filters: Mapping[str, Mapping[str, Any]] | None = None,
    task: str | None = None,
    upstream_defects: UpstreamDefectsName = "fix",
) -> Group:
    """``group`` with its images. ``chosen``: its sessions were asked for, so images without a
    session are not its; ``filters``: more entities for a kind of image
    (``--bids-filter-file``), which may choose among the sessions but not add one; ``task``: only this
    task's functional runs."""
    sessions = list(group.sessions) if group.sessions is not None else None
    queries = {kind: dict(query) for kind, query in QUERIES.items()}
    for kind, entities in (filters or {}).items():
        if kind not in queries:  # a kind of image this pipeline does not read
            continue
        for entity, ours in (("subject", [group.participant]), ("session", sessions)):
            wanted = entities.get(entity)
            if ours is None or wanted is None:
                continue
            if not set(listify(wanted)) <= set(ours):
                raise ParticipantError(
                    f"the filter of {kind} asks for {entity} {wanted}, and {group.name} is processed "
                    f"with {', '.join(ours)}"
                )
        queries[kind].update(entities)
    if task is not None:
        queries["bold"]["task"] = task
    common = {
        "return_type": "file",
        "subject": group.participant,
        "extension": [".nii", ".nii.gz"],
    }

    def found(session: Any) -> dict[str, tuple[Path, ...]]:
        return {
            kind: tuple(
                Path(p) for p in sorted(layout.get(**{**common, "session": session, **query}))
            )
            for kind, query in queries.items()
        }

    images = found(sessions if chosen and sessions else Query.OPTIONAL)
    if sessions and not chosen:
        named = found(sessions)
        if left_out := [p.name for k in images for p in images[k] if p not in named[k]]:
            more = f" and {len(left_out) - 3} more" if len(left_out) > 3 else ""
            detail = f"{group.name} has sessions, and {', '.join(left_out[:3])}{more} name none: "
            if upstream_defects == "reproduce":
                images = named
                detail += "left out"
            else:
                detail += "used like the others"
            _defects.warn(
                [("PIPE-96", "fMRIPrep _create_processing_groups", upstream_defects, detail)]
            )
    lesions = tuple(p for p in images["roi"] if _is_lesion(p))
    if len(lesions) < len(images["roi"]):
        others = ", ".join(p.name for p in images["roi"] if p not in lesions)
        detail = f"{others} of {group.name}: "
        if upstream_defects == "reproduce":
            detail += "taken for a lesion"
        else:
            detail += "not a lesion by its label, not used"
            images["roi"] = lesions
        _defects.warn([("PIPE-98", "fMRIPrep roi", upstream_defects, detail)])
    return Group(group.participant, group.sessions, images)


def _is_lesion(mask: Path) -> bool:
    """Whether a mask's name says lesion, or nothing."""
    label = re.search(r"_label-([^_]+)", mask.name)
    return label is None or label[1].lower() == "lesion"


def read_filters(path: Path) -> dict[str, dict[str, Any]]:
    """``--bids-filter-file``: ``{"t1w": {"acquisition": "highres", "run": null}}``; ``null``: the
    entity is absent, ``"*"``: it is there, whatever its value."""

    def word(value: Any) -> Any:
        if isinstance(value, list):
            return [word(v) for v in value]
        return {None: Query.NONE, "*": Query.ANY}.get(value, value)

    try:
        given = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        raise ValueError(f"{path} is not valid JSON: {exc}") from exc
    if not isinstance(given, dict) or not all(isinstance(v, dict) for v in given.values()):
        raise ValueError(f'{path}: one object a kind of image was expected, as {{"t1w": {{...}}}}')
    if unknown := set(given) - {*QUERIES, "fmap", "dwi", "pet", "asl"}:
        raise ValueError(f"{path}: no kind of image is called {', '.join(sorted(unknown))}")
    return {k: {e: word(v) for e, v in entities.items()} for k, entities in given.items()}
