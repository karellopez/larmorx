# SPDX-License-Identifier: Apache-2.0
"""What a finished folder of derivatives holds of one participant, found by the files' BIDS names.

The folder may be larmorprepx's or fMRIPrep's: the names are the same. Nothing outside it is read, and nothing in it is needed but
the T1w and its brain mask: a part whose files are not there is left out of the report, which says so.
"""

from __future__ import annotations

import json
import re
from collections.abc import Iterator, Mapping
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

__all__ = ["File", "Folder", "FolderError", "Run", "participants"]

#: The endings with two parts.
_DOUBLE = (".nii.gz", ".surf.gii", ".shape.gii", ".func.gii", ".label.gii", ".dscalar.nii", ".dtseries.nii")  # fmt: skip


class FolderError(ValueError):
    """A folder no report can be made of."""


@dataclass(frozen=True)
class File:
    """A derivative: its ``path`` and the parts of its name (``{"task": "rest", "desc": "preproc"}``)."""

    path: Path
    entities: Mapping[str, str]
    suffix: str
    ending: str

    def about(self) -> dict[str, Any]:
        """Its JSON file (empty when there is none)."""
        name = self.path.name.removesuffix(self.ending) + ".json"
        try:
            found = json.loads((self.path.parent / name).read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return {}
        return found if isinstance(found, dict) else {}


def _parse(path: Path) -> File | None:
    ending = next((e for e in _DOUBLE if path.name.endswith(e)), path.suffix)
    *pairs, suffix = path.name.removesuffix(ending).split("_")
    entities = {}
    for pair in pairs:
        key, dash, value = pair.partition("-")
        if not dash:
            return None
        entities[key] = value
    return File(path, entities, suffix, ending) if "sub" in entities else None


@dataclass(frozen=True)
class Run:
    """A functional run: the entities its files share (without ``sub``), and them."""

    entities: Mapping[str, str]
    files: tuple[File, ...]

    @property
    def name(self) -> str:
        return "_".join(f"{k}-{v}" for k, v in self.entities.items())

    def find(self, suffix: str, **wanted: str | None) -> File | None:
        return _find(self.files, suffix, wanted)


def _find(files: tuple[File, ...], suffix: str, wanted: Mapping[str, str | None]) -> File | None:
    """The file with this ``suffix`` and these entities (``None``: without it); of several the first by name."""
    ending = wanted.get("ending", ".nii.gz")
    for f in files:
        if f.suffix != suffix or f.ending != ending:
            continue
        if all(f.entities.get(k.rstrip("_")) == v for k, v in wanted.items() if k != "ending"):
            return f
    return None


#: What tells a run from another in the names of its files.
_OF_A_RUN = ("ses", "task", "acq", "ce", "rec", "dir", "run", "echo", "part")


@dataclass(frozen=True)
class Folder:
    """A participant's files in ``root``."""

    root: Path
    label: str
    files: tuple[File, ...]
    #: Of the whole folder: its ``dataset_description.json``.
    dataset: Mapping[str, Any] = field(default_factory=dict)

    @classmethod
    def read(cls, root: Path, label: str) -> Folder:
        root, label = Path(root), label.removeprefix("sub-")
        place = root / f"sub-{label}"
        if not place.is_dir():
            there = ", ".join(participants(root)[:8]) or "none"
            raise FolderError(f"{root} holds no participant {label} (there: {there})")
        found = [
            f
            for p in sorted(place.rglob("*"))
            if p.is_file() and p.suffix != ".json" and "figures" not in p.parts and "log" not in p.relative_to(place).parts
            and (f := _parse(p)) is not None
        ]  # fmt: skip
        try:
            about = json.loads((root / "dataset_description.json").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            about = {}
        made = cls(root, label, tuple(found), about if isinstance(about, dict) else {})
        if made.anat("T1w", desc="preproc") is None or made.anat("mask", desc="brain") is None:
            raise FolderError(f"{place} holds no T1w with its brain mask (*_desc-preproc_T1w.nii.gz, *_desc-brain_mask.nii.gz)")  # fmt: skip
        return made

    def _anatomy(self) -> tuple[File, ...]:
        return tuple(f for f in self.files if f.path.parent.name == "anat")

    def anat(self, suffix: str, **wanted: str | None) -> File | None:
        """A file of the anatomy, in the T1w's own space unless ``space`` is given."""
        return _find(self._anatomy(), suffix, {"space": None, **wanted})

    def standard(self) -> list[tuple[str, dict[str, str]]]:
        """The templates' spaces the T1w was written in: a name, and the entities that tell it (space, cohort, resolution)."""
        out = []
        for f in self._anatomy():
            if f.suffix == "T1w" and "space" in f.entities and f.ending == ".nii.gz":
                which = {k: v for k, v in f.entities.items() if k in ("space", "cohort", "res")}
                out.append((":".join([which["space"], *(f"{k}-{v}" for k, v in which.items() if k != "space")]), which))  # fmt: skip
        return sorted(out, key=lambda o: (not o[0].startswith("MNI152NLin2009cAsym"), o[0]))

    def runs(self) -> list[Run]:
        """The functional runs, in the order of their names."""
        groups: dict[tuple[tuple[str, str], ...], list[File]] = {}
        for f in self.files:
            if f.path.parent.name == "func":
                key = tuple((k, v) for k, v in f.entities.items() if k in _OF_A_RUN)
                groups.setdefault(key, []).append(f)
        # (the files of each echo beside those of the run)
        whole = [dict(k) for k in groups if "echo" not in dict(k)]
        out = []
        for key, files in sorted(groups.items(), key=lambda g: _order(g[0])):
            which = dict(key)
            if "echo" in which and {k: v for k, v in which.items() if k != "echo"} in whole:
                continue
            out.append(Run(which, tuple(files)))
        return out

    def fieldmaps(self) -> dict[str, dict[str, File]]:
        """The field maps by their identifier: the field (``field``), its reference image (``reference``), mask and coefficients."""
        kinds = {"preproc": "field", "magnitude": "reference", "epi": "reference", "brain": "mask"}
        out: dict[str, dict[str, File]] = {}
        for f in self.files:
            if f.path.parent.name != "fmap" or "fmapid" not in f.entities or f.ending != ".nii.gz":
                continue
            here, desc = out.setdefault(f.entities["fmapid"], {}), f.entities.get("desc", "")
            if desc in kinds:
                here[kinds[desc]] = f
            elif desc.startswith("coeff"):
                here[desc] = f
        return {k: v for k, v in sorted(out.items()) if "field" in v}

    def log(self) -> tuple[dict[str, Any], str]:
        """larmorprepx's record of its last run for this participant, and its messages (empty for another program's folder)."""
        found = sorted(p for p in (self.root / f"sub-{self.label}").rglob("larmorprepx.json"))
        if not found:
            return {}, ""
        try:
            record = json.loads(found[-1].read_text(encoding="utf-8"))
        except (OSError, ValueError):
            record = {}
        try:
            messages = (found[-1].parent / "larmorprepx.log").read_text(encoding="utf-8")
        except OSError:
            messages = ""
        return record, messages

    def crashes(self) -> list[str]:
        """What a failed run left: the text of ``crash.txt`` of larmorprepx's last run, the names of fMRIPrep's crash files."""
        logs = sorted(p for p in (self.root / f"sub-{self.label}").rglob("larmorprepx.json"))
        texts = []
        if logs and (crash := logs[-1].parent / "crash.txt").is_file():
            texts.append(crash.read_text(encoding="utf-8"))
        theirs = (self.root / f"sub-{self.label}").glob("log/*/crash-*")
        return texts + [p.name for p in sorted(theirs)]

    def freesurfer(self) -> Path | None:
        """The participant's FreeSurfer folder, when it lies in the derivatives."""
        for name in (f"sub-{self.label}",):
            place = self.root / "sourcedata" / "freesurfer" / name
            if (place / "surf").is_dir():
                return place
        return None


def _order(key: tuple[tuple[str, str], ...]) -> list[tuple[str, int, str]]:
    return [(k, int(v) if v.isdigit() else -1, v) for k, v in key]


def participants(root: Path) -> list[str]:
    """The labels of the participants a folder of derivatives holds."""
    return sorted(
        p.name[4:] for p in Path(root).glob("sub-*") if p.is_dir() and re.fullmatch(r"sub-[0-9A-Za-z]+", p.name)
    )  # fmt: skip


def outputs(folder: Folder) -> Iterator[File]:
    """Every file of the participant, the working notes left out."""
    yield from folder.files
