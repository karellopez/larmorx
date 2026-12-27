# SPDX-License-Identifier: Apache-2.0
"""The templates larmorprepx registers to, from TemplateFlow or from a folder laid out as its.

:class:`Templates` finds a file by its entities as ``templateflow.api.get`` does: an entity
given as ``None`` must be absent from the name, one not given may be anything. With a folder
(``--templates``) only that folder is read and nothing is fetched; without one TemplateFlow's
client (the ``[prep]`` extra) finds the file and downloads it on first use.

The choices are niworkflows' and sMRIPrep's (``get_template_specs``, ``fetch_template_files``,
``init_brain_extraction_wf``; Apache-2.0, the NiPreps developers).
"""

from __future__ import annotations

import json
import os
import re
import warnings
from dataclasses import dataclass, field
from functools import cached_property
from pathlib import Path
from typing import Any

__all__ = [
    "GRAYORDINATES",
    "BoldTemplate",
    "BrainTemplate",
    "FsLR",
    "Space",
    "TemplateError",
    "TemplateHead",
    "Templates",
    "parse_space",
    "parse_spaces",
    "templates_of",
]


class TemplateError(RuntimeError):
    """A template file that does not exist, is not unique or was never downloaded."""


@dataclass(frozen=True)
class Space:
    """One of ``--output-spaces``: a template (``MNI152NLin2009cAsym``), its cohort when it has
    several, and the resolution of the outputs: a TemplateFlow index (``"2"``) or ``"native"``
    (the T1w's voxel size)."""

    template: str
    cohort: str | None = None
    resolution: str = "native"

    @property
    def name(self) -> str:
        """sMRIPrep's name of the template with its cohort (``MNIPediatricAsym+3``)."""
        return self.template if self.cohort is None else f"{self.template}+{self.cohort}"


def parse_space(text: str) -> Space:
    """``MNI152NLin2009cAsym:res-2`` or ``MNIPediatricAsym:cohort-3:res-1``."""
    template, *modifiers = text.split(":")
    values: dict[str, str] = {}
    for m in modifiers:
        name, sep, value = m.partition("-")
        name = {"resolution": "res"}.get(name, name)
        if not sep or not value or name not in ("res", "cohort") or name in values:
            raise ValueError(f"output space {text!r}: {m!r} is not res-<index> or cohort-<index>")
        values[name] = value
    if not template:
        raise ValueError(f"output space {text!r} names no template")
    return Space(template, values.get("cohort"), values.get("res", "native"))


#: Words of ``--output-spaces`` that name the participant's own images, not a template.
OWN_SPACES = frozenset(
    (
        "T1w",
        "T2w",
        "anat",
        "func",
        "run",
        "bold",
        "boldref",
        "sbref",
        "session",
        "individual",
        "dwi",
    )
)


def parse_spaces(text: str) -> list[Space]:
    """fMRIPrep's one word for several spaces: ``MNI152NLin2009cAsym:res-1:res-2`` is two."""
    template, *modifiers = text.rstrip(":").split(":")
    if template in OWN_SPACES and modifiers:
        raise ValueError(f"output space {text!r}: {template} takes no cohort or resolution")
    cohorts = [m for m in modifiers if m.startswith("cohort-")]
    others = [m for m in modifiers if not m.startswith("cohort-")]
    return [
        parse_space(":".join(w for w in (template, cohort, other) if w))
        for cohort in cohorts or [""]
        for other in others or [""]
    ]


@dataclass(frozen=True)
class BrainTemplate:
    """What the brain extraction needs of its template: the head, the brain's probability (or
    mask), the mask that limits the registration, and the white matter's and brain stem's
    probabilities when the template has them."""

    head: Path
    brain: Path
    registration_mask: Path | None
    white_matter: Path | None
    brain_stem: Path | None


@dataclass(frozen=True)
class BoldTemplate:
    """What the functional reference's mask needs: the template's mean functional image, its brain
    mask, and its brain's probability."""

    reference: Path
    mask: Path
    brain: Path


@dataclass(frozen=True)
class TemplateHead:
    """What the normalisation needs of its template."""

    space: str
    head: Path
    brain_mask: Path


@dataclass(frozen=True)
class FsLR:
    """fsLR, the surface both hemispheres share, at one ``density`` (``"32k"``), and what a CIFTI file on it needs. A
    pair is the left hemisphere's file and the right one's: ``sphere``; ``cortex``: 1 on every vertex that is not on the
    middle wall; ``fsaverage``: fsaverage's sphere; ``fsaverage_on_fslr``: its vertices where fsLR has them;
    ``subcortex``: the structures below the cortex in MNI152NLin6Asym. ``name``, ``grayordinates``, ``voxel``: the kind of
    CIFTI file (``"91k"``, ``"91,282"``, ``"2mm"``)."""

    density: str
    name: str
    grayordinates: str
    voxel: str
    sphere: tuple[Path, Path]
    cortex: tuple[Path, Path]
    fsaverage: tuple[Path, Path]
    fsaverage_on_fslr: tuple[Path, Path]
    subcortex: Path


#: The two kinds of CIFTI file: fsLR's density, how many values, the voxels' size, TemplateFlow's resolution.
GRAYORDINATES = {"91k": ("32k", "91,282", "2mm", "02"), "170k": ("59k", "170,494", "1.6mm", "06")}


_MESHES = "https://raw.githubusercontent.com/Washington-University/HCPpipelines/v5.0.0/global/templates/standard_mesh_atlases"
#: The HCP pipelines' files that say where fsaverage's vertices lie on fsLR's sphere (sMRIPrep holds the same two).
ATLAS = tuple(
    (name, f"{_MESHES}/fs_{h}/{name}", size, sha256)
    for h, name, size, sha256 in (
        (
            "L",
            "fs_L-to-fs_LR_fsaverage.L_LR.spherical_std.164k_fs_L.surf.gii",
            4323015,
            "a92b7c63eff6d04d8ce74b38e9f0060390b88d24b7c109bf13b194f0e8a54221",
        ),
        (
            "R",
            "fs_R-to-fs_LR_fsaverage.R_LR.spherical_std.164k_fs_R.surf.gii",
            4320251,
            "d4b5808a75df1d9499f9f8339931fd385766ba625953823d662cb11f4b5e68cf",
        ),
    )
)

_ENTITY = re.compile(r"([a-zA-Z]+)-([^_]+)$")
_LONG = {"resolution": "res", "density": "den"}


def _parse(name: str) -> dict[str, str]:
    """The entities, suffix and extension of a TemplateFlow file name."""
    stem, dot, extension = name.partition(".")
    *parts, suffix = stem.split("_")
    out = {"suffix": suffix, "extension": dot + extension}
    for part in parts:
        if m := _ENTITY.match(part):
            out[m[1]] = m[2]
    return out


def _same(entity: str, stored: str, wanted: Any) -> bool:
    if entity == "res" and stored.isdigit() and str(wanted).isdigit():
        return int(stored) == int(wanted)
    return stored == str(wanted)


def _has(entities: dict[str, str], wanted: dict[str, Any]) -> bool:
    for entity, value in wanted.items():
        if value is None:
            if entity in entities:
                return False
        elif isinstance(value, tuple):
            if entities.get(entity) not in value:
                return False
        elif entity not in entities or not _same(entity, entities[entity], value):
            return False
    return True


def _is_there(path: Path) -> bool:
    return path.is_file() and path.stat().st_size > 0


@dataclass(frozen=True)
class Templates:
    """Where templates come from: ``folder``, or TemplateFlow's client when it is ``None``."""

    folder: Path | None = None
    _descriptions: dict[str, dict[str, Any]] = field(default_factory=dict, repr=False)

    def __getstate__(self) -> dict[str, Any]:
        """What a process beside this one gets: not the client, which cannot be sent once it has fetched a file (it
        holds a data base's connection). That process makes its own."""
        return {k: v for k, v in self.__dict__.items() if k != "_client"}

    # -- finding files ----------------------------------------------------------------------

    @cached_property
    def _client(self) -> Any:
        try:
            from templateflow import TemplateFlowClient
        except ImportError as exc:
            raise TemplateError(
                'templates need TemplateFlow\'s client: pip install "larmorx[prep]", or give a '
                "folder with --templates"
            ) from exc
        return TemplateFlowClient()

    @cached_property
    def root(self) -> Path:
        """The folder the templates are in (TemplateFlow's own without ``folder``)."""
        return (
            Path(self.folder) if self.folder is not None else Path(self._client.cache.config.root)
        )

    @property
    def version(self) -> str:
        """TemplateFlow's client's version, which the JSON files name; ``"unknown"`` without
        it."""
        from importlib.metadata import PackageNotFoundError, version

        try:
            return version("templateflow")
        except PackageNotFoundError:
            return "unknown"

    def _files(self, template: str) -> list[Path]:
        folder = self.root / f"tpl-{template}"
        if not folder.is_dir():
            raise TemplateError(f"no template {template} in {self.root}")
        return sorted(p for p in folder.rglob("tpl-*") if p.is_file() or p.is_symlink())

    def find(self, template: str, **entities: Any) -> list[Path]:
        """The files whose names have the ``entities`` (``suffix``, ``resolution``, ``desc``,
        ``label``, ``cohort``, ...; ``None``: absent), images only unless ``extension`` is
        given. Nothing is downloaded: a file may be an empty placeholder."""
        entities.setdefault("extension", (".nii.gz", ".nii"))
        wanted = {_LONG.get(k, k): v for k, v in entities.items()}
        return [p for p in self._files(template) if _has(_parse(p.name), wanted)]

    def get(self, template: str, *, optional: bool = False, **entities: Any) -> Path | None:
        """The one file with these entities, downloaded if need be. ``optional``: ``None`` when
        there is none."""
        what = ", ".join(f"{k}={v}" for k, v in entities.items() if v is not None)
        found = self.find(template, **entities)
        if not found:
            if optional:
                return None
            raise TemplateError(f"template {template} has no file with {what}")
        if len(found) > 1:
            names = ", ".join(p.name for p in found[:4])
            raise TemplateError(f"template {template}: {what} fits {len(found)} files ({names})")
        path = found[0]
        if not _is_there(path):
            if self.folder is not None:
                raise TemplateError(f"{path} is an empty placeholder: it was never downloaded")
            self._client.get(template, **{**entities, "extension": path.name.partition(".")[2]})
            if not _is_there(path):
                raise TemplateError(f"TemplateFlow could not fetch {path.name}")
        return path

    def description(self, template: str) -> dict[str, Any]:
        """The template's ``template_description.json``."""
        if template not in self._descriptions:
            path = self.root / f"tpl-{template}" / "template_description.json"
            text = path.read_text(encoding="utf-8")
            self._descriptions[template] = json.loads(text)
        return self._descriptions[template]

    def resolution(self, template: str, wanted: int) -> int | None:
        """niworkflows' choice of a resolution: ``wanted`` when the template has it, else its
        first, with a warning (``None``: its files have no resolution)."""
        names = [_parse(p.name).get("res", "") for p in self._files(template)]
        available = sorted({int(r) for r in names if r.isdigit()})
        if wanted in available:
            return wanted
        fallback = available[0] if available else None
        warnings.warn(
            f"template {template} has no resolution {wanted}; its resolution {fallback} is used",
            stacklevel=2,
        )
        return fallback

    def check(self, space: Space) -> None:
        """Whether ``space`` exists: its template, its cohort, its resolution."""
        entities = [_parse(p.name) for p in self._files(space.template)]
        cohorts = sorted(
            {e["cohort"] for e in entities if "cohort" in e}, key=lambda c: (len(c), c)
        )
        if space.cohort is None and cohorts:
            raise TemplateError(
                f"{space.template} is several templates: choose one of them, "
                f"{space.template}:cohort-{cohorts[0]} to cohort-{cohorts[-1]}"
            )
        if space.cohort is not None and space.cohort not in cohorts:
            there = f"its cohorts are {', '.join(cohorts)}" if cohorts else "it has no cohorts"
            raise TemplateError(f"{space.template} has no cohort {space.cohort}: {there}")
        if space.resolution != "native" and not space.resolution.isdigit():
            raise TemplateError(
                f"{space.template}:res-{space.resolution}: a resolution is TemplateFlow's number "
                "(res-1, res-2) or res-native"
            )

    # -- what the stages need ---------------------------------------------------------------

    def brain(self, template: str = "OASIS30ANTs", cohort: str | None = None) -> BrainTemplate:
        """The files of niworkflows' brain extraction."""
        common: dict[str, Any] = {"resolution": self.resolution(template, 1)}
        if cohort is not None:
            common["cohort"] = cohort
        head = self.get(template, suffix="T1w", desc=None, atlas=None, **common)
        brain = self.get(
            template, optional=True, label="brain", suffix="probseg", **common
        ) or self.get(template, desc="brain", suffix="mask", **common)
        assert head is not None and brain is not None
        return BrainTemplate(
            head,
            brain,
            self.get(
                template, optional=True, desc="BrainCerebellumExtraction", suffix="mask", **common
            ),
            self.get(template, optional=True, label="WM", suffix="probseg", **common),
            self.get(template, optional=True, label="BS", suffix="probseg", **common),
        )

    def bold(self) -> BoldTemplate:
        """The files of the functional reference's mask."""
        name = "MNI152NLin2009cAsym"
        reference = self.get(name, resolution=2, desc="fMRIPrep", suffix="boldref")
        mask = self.get(name, resolution=2, desc="brain", suffix="mask")
        brain = self.get(name, resolution=1, label="brain", suffix="probseg")
        assert reference is not None and mask is not None and brain is not None
        return BoldTemplate(reference, mask, brain)

    def fslr(self, name: str = "91k") -> FsLR:
        """The files of the surface part, for CIFTI files of ``name`` (:data:`GRAYORDINATES`)."""
        density, values, voxel, resolution = GRAYORDINATES[name]
        surface: dict[str, Any] = {"density": density, "extension": ".surf.gii", "suffix": "sphere"}

        def pair(template: str, **entities: Any) -> tuple[Path, Path]:
            left, right = (self.get(template, hemi=h, **entities) for h in "LR")
            assert left is not None and right is not None
            return left, right

        subcortex = self.get(
            "MNI152NLin6Asym", resolution=resolution, atlas="HCP", desc=None, suffix="dseg"
        )
        assert subcortex is not None
        return FsLR(
            density,
            name,
            values,
            voxel,
            sphere=pair("fsLR", space=None, desc=None, **surface),
            cortex=pair(
                "fsLR", density=density, desc="nomedialwall", suffix="dparc", extension=".label.gii"
            ),
            fsaverage=pair("fsaverage", **{**surface, "density": "164k", "desc": "std"}),
            fsaverage_on_fslr=self._fsaverage_on_fslr(),
            subcortex=subcortex,
        )

    def _fsaverage_on_fslr(self) -> tuple[Path, Path]:
        """fsaverage's vertices where fsLR has them: the atlas of the HCP pipelines (Washington University and
        others, under their licence), which TemplateFlow does not hold. In ``folder`` it is read from ``atlases/``; else
        it is fetched once into larmorx's data cache."""
        from larmorx import _core, _fetch

        if self.folder is not None:
            place = Path(self.folder) / "atlases"
        else:
            place = _core.surface_standard_files("fsLR")[0].parent / "fsaverage-on-fsLR"
        missing = [f for f in ATLAS if not _is_there(place / f[0])]
        if missing and self.folder is not None:
            where = "".join(f"\n  {url}\n    as {place / name}" for name, url, _, _ in missing)
            raise TemplateError(f"the surfaces need two files TemplateFlow does not have:{where}")
        try:
            _fetch.fetch("fsaverage's vertices on fsLR", place, missing)
        except _fetch.FetchError as exc:
            raise TemplateError(str(exc)) from exc
        return place / ATLAS[0][0], place / ATLAS[1][0]

    def head(self, space: Space, resolution: int) -> TemplateHead:
        """A space's head and brain mask at ``resolution`` (or the template's first)."""
        common: dict[str, Any] = {"resolution": self.resolution(space.template, resolution)}
        if space.cohort is not None:
            common["cohort"] = space.cohort
        head = self.get(space.template, suffix="T1w", desc=None, atlas=None, **common)
        mask = self.get(
            space.template, optional=True, desc="brain", suffix="mask", **common
        ) or self.get(space.template, label="brain", suffix="mask", **common)
        assert head is not None and mask is not None
        return TemplateHead(space.name, head, mask)


def templates_of(folder: str | os.PathLike[str] | None) -> Templates:
    """:class:`Templates` for ``--templates`` (``None``: TemplateFlow's client)."""
    return Templates(None if folder is None else Path(folder).absolute())
