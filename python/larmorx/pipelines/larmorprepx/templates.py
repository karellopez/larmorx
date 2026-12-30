# SPDX-License-Identifier: Apache-2.0
"""The templates larmorprepx registers to, from TemplateFlow or from a folder laid out as its.

:class:`Templates` finds a file by its entities as ``templateflow.api.get`` does: an entity
given as ``None`` must be absent from the name, one not given may be anything. With a folder
(``--templates``) only that folder is read and nothing is fetched. Without one TemplateFlow's
client (the ``[prep]`` extra) knows the files, and those of larmorx's own table (``larmorx fetch``) come
in the one version it names, on first use; any other through the client, in TemplateFlow's newest.

The choices are niworkflows' and sMRIPrep's (``get_template_specs``, ``fetch_template_files``,
``init_brain_extraction_wf``; Apache-2.0, the NiPreps developers).
"""

from __future__ import annotations

import json
import logging
import os
import re
import warnings
from collections.abc import Sequence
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
    "SurfaceSpace",
    "TemplateError",
    "TemplateHead",
    "Templates",
    "parse_space",
    "parse_spaces",
    "parse_surfaces",
    "templates_of",
]


_LOGGER = logging.getLogger("larmorx.larmorprepx")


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
    ``subcortex``: the structures below the cortex in MNI152NLin6Asym; ``fine``: fsLR's sphere with 164,000 vertices, and
    ``folds``: how deep the average person's folds are at each (positive on a fold's crown), which the refined way to fsLR
    goes by (``None``: not asked for). ``name``, ``grayordinates``, ``voxel``: the kind of CIFTI file (``"91k"``, ``"91,282"``, ``"2mm"``)."""

    density: str
    name: str
    grayordinates: str
    voxel: str
    sphere: tuple[Path, Path]
    cortex: tuple[Path, Path]
    fsaverage: tuple[Path, Path]
    fsaverage_on_fslr: tuple[Path, Path]
    subcortex: Path
    fine: tuple[Path, Path] | None = None
    folds: tuple[Path, Path] | None = None


@dataclass(frozen=True)
class SurfaceSpace:
    """A surface the functional images are written on, by fMRIPrep's ``name`` of it: ``"fsnative"``, FreeSurfer's of the
    participant; fsaverage with its vertices or some of them (:data:`FSAVERAGE`), whose left and right ``sphere`` and
    ``parcels`` (which tell the cortex from the middle wall) come from the template; or a template's with a ``density``
    (:data:`BY_FSLR`: ``"onavg"``, ``"10k"``), whose ``sphere`` lies on fsLR's."""

    name: str
    sphere: tuple[Path, Path] | None = None
    parcels: tuple[Path, Path] | None = None
    density: str | None = None


#: fsaverage's names in FreeSurfer, with TemplateFlow's word for how many vertices each has. (``fsaverage3``, of
#: 642, is not in TemplateFlow.)
FSAVERAGE = {"fsaverage": "164k", "fsaverage6": "41k", "fsaverage5": "10k", "fsaverage4": "3k"}


#: The templates whose vertices TemplateFlow has on fsLR's sphere: a surface of theirs is ``<name>:den-<density>``.
BY_FSLR = ("fsLR", "onavg")


def parse_surfaces(text: str) -> tuple[str, ...]:
    """The surfaces one of ``--output-spaces`` names (``fsnative``, ``fsaverage5``, ``fsaverage:den-10k:den-164k``,
    ``onavg:den-10k``), fsaverage's by FreeSurfer's names; empty when it names none."""
    name, *modifiers = text.rstrip(":").split(":")
    if name in BY_FSLR:
        if not modifiers or not all(m.startswith("den-") for m in modifiers):
            raise ValueError(f"output space {text!r}: say how many vertices, {name}:den-<density> (32k for fsLR, 10k for onavg)")  # fmt: skip
        return tuple(f"{name}:{m}" for m in modifiers)
    if name != "fsnative" and not re.fullmatch(r"fsaverage\d*", name):
        return ()
    known = {den: k for k, den in FSAVERAGE.items()}
    choices = f"{', '.join(FSAVERAGE)} (or fsaverage:den-{', den-'.join(known)}) and fsnative"
    if name not in ("fsnative", *FSAVERAGE):
        raise ValueError(f"output space {text!r}: the surfaces there are {choices}")
    if not modifiers:
        return (name,)
    wanted = [m.removeprefix("den-") for m in modifiers]
    if name != "fsaverage" or not all(m.startswith("den-") for m in modifiers) or set(wanted) - set(known):  # fmt: skip
        raise ValueError(f"output space {text!r}: the surfaces there are {choices}")
    return tuple(known[den] for den in wanted)


#: The two kinds of CIFTI file: fsLR's density, how many values, the voxels' size, TemplateFlow's resolution of the structures below
#: the cortex. (At 1.6 mm TemplateFlow has these alone, no head and no brain mask.)
GRAYORDINATES = {"91k": ("32k", "91,282", "2mm", "02"), "170k": ("59k", "170,494", "1.6mm", "06")}


#: The HCP pipelines' files that say where fsaverage's vertices lie on fsLR's sphere (sMRIPrep holds the same two), by the
#: names of larmorx's table, which has their addresses and checksums.
ATLAS = tuple(f"fs_{h}-to-fs_LR_fsaverage.{h}_LR.spherical_std.164k_fs_{h}.surf.gii" for h in "LR")

#: The same pipelines' fsLR sphere with 164,000 vertices and the average depth of the folds on it, a side
#: after the other: :func:`larmorx.surface.register` knows them as ``"fsLR"``.
FINE = tuple(
    f"{name}.164k_fs_LR.{kind}.gii"
    for h in "LR"
    for name, kind in ((f"fsaverage.{h}_LR.spherical_std", "surf"), (f"{h}.refsulc", "shape"))
)

_ENTITY = re.compile(r"([a-zA-Z]+)-([^_]+)$")
_LONG = {"resolution": "res", "density": "den", "segmentation": "seg"}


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
    """Where templates come from: ``folder``, or larmorx's table and TemplateFlow's client when it is ``None``. ``used``: the
    files given out so far, by their names below the folder they lie in (a run's record names them with their checksums:
    TemplateFlow has changed files under the same names)."""

    folder: Path | None = None
    used: dict[str, Path] = field(default_factory=dict, repr=False, compare=False)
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
        name = path.relative_to(self.root).as_posix()
        if name not in self.used:
            if self.folder is None:
                path = self._fetched(template, path, name, entities)
            elif not _is_there(path):
                raise TemplateError(f"{path} is an empty placeholder: it was never downloaded")
            self.used[name] = path
        return self.used[name]

    def _fetched(self, template: str, path: Path, name: str, entities: dict[str, Any]) -> Path:
        """The file ``name``, which TemplateFlow's folder has as ``path``, perhaps empty. One of larmorx's table: that very version,
        from there or from larmorx's data cache, fetched if need be. Another: as it is there, fetched by TemplateFlow's client."""
        from larmorx import _fetch

        if name in _fetch.known("templateflow"):
            try:
                there = _fetch.need("templateflow", name, say=_LOGGER.info, home=self.root)
            except _fetch.FetchError as exc:
                raise TemplateError(
                    f"{exc}; or --templates names a folder laid out as TemplateFlow's, whose files are taken as they are"
                ) from exc
            return Path(there)
        if not _is_there(path):
            if _fetch.offline():
                raise TemplateError(
                    f"{name} is not in {self.root}, and LARMORX_OFFLINE is set, so nothing is downloaded: TemplateFlow's client "
                    "fetches it on a computer with a network"
                )
            self._client.get(template, **{**entities, "extension": path.name.partition(".")[2]})
            if not _is_there(path):
                raise TemplateError(f"TemplateFlow could not fetch {path.name}")
        return path

    def name_of(self, file: Path) -> str | None:
        """The name of a template's file that was given out below TemplateFlow's folder, wherever it lies."""
        names = (n for n, path in self.used.items() if path == file and n.startswith("tpl-"))
        return next(names, None)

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

    def fslr(self, name: str = "91k", *, folds: bool = True) -> FsLR:
        """The files of the surface part, for CIFTI files of ``name`` (:data:`GRAYORDINATES`). ``folds``: with those of
        the way that is refined by the folds."""
        density, values, voxel, resolution = GRAYORDINATES[name]
        surface: dict[str, Any] = {"density": density, "extension": ".surf.gii", "suffix": "sphere"}
        pair = self._pair
        subcortex = self.get(
            "MNI152NLin6Asym", resolution=resolution, atlas="HCP", desc=None, suffix="dseg"
        )
        assert subcortex is not None
        fine = self._fslr_folds() if folds else None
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
            fine=None if fine is None else (fine[0], fine[2]),
            folds=None if fine is None else (fine[1], fine[3]),
        )

    def _pair(self, template: str, **entities: Any) -> tuple[Path, Path]:
        left, right = (self.get(template, hemi=h, **entities) for h in "LR")
        assert left is not None and right is not None
        return left, right

    def surface(self, name: str, *, parcels: bool = False) -> SurfaceSpace:
        """The surface ``name`` (one of :func:`parse_surfaces`'); ``parcels``: with what tells fsaverage's middle wall. fsaverage's
        sphere holds the same numbers as FreeSurfer's own ``fsaverage/surf/lh.sphere.reg``, so no FreeSurfer is needed."""
        if name == "fsnative":
            return SurfaceSpace(name)
        template, _, density = name.partition(":den-")
        if density:
            space = {"space": None if template == "fsLR" else "fsLR", "desc": None}
            sphere = self._pair(template, density=density, suffix="sphere", extension=".surf.gii", **space)  # fmt: skip
            return SurfaceSpace(template, sphere, density=density)
        common: dict[str, Any] = {"density": FSAVERAGE[name], "desc": None}
        sphere = self._pair("fsaverage", suffix="sphere", extension=".surf.gii", **common)
        known = {"atlas": "Destrieux2009", "suffix": "dseg", "extension": ".label.gii"}
        return SurfaceSpace(
            name, sphere, self._pair("fsaverage", **known, **common) if parcels else None
        )

    def names_of_labels(self) -> Path | None:
        """The names and colours of FreeSurfer's labels, a table (``.tsv``); ``None`` in a folder without it."""
        try:
            return self.get(
                "fsaverage",
                hemi=None,
                atlas=None,
                segmentation="aparc",
                suffix="dseg",
                extension=".tsv",
            )
        except TemplateError:
            if self.folder is None:
                raise
            return None

    def _fsaverage_on_fslr(self) -> tuple[Path, Path]:
        """fsaverage's vertices where fsLR has them: the atlas of the HCP pipelines (Washington University and
        others, under their licence), which TemplateFlow does not hold. In ``folder`` it is read from ``atlases/``; else
        it is fetched once into larmorx's data cache."""
        left, right = self._atlas(ATLAS)
        return left, right

    def _fslr_folds(self) -> tuple[Path, ...]:
        """:data:`FINE`'s files, found as :meth:`_fsaverage_on_fslr`'s are."""
        return self._atlas(FINE, " (--no-msm does without these)")

    def _atlas(self, files: Sequence[str], otherwise: str = "") -> tuple[Path, ...]:
        """``files`` of the HCP pipelines: in ``atlases/`` of ``folder``, or in larmorx's data cache, fetched there when missing.
        ``otherwise``: what a user without them can do."""
        from larmorx import _fetch

        if self.folder is None:
            try:
                found = tuple(Path(_fetch.need("surface", f, say=_LOGGER.info)) for f in files)
            except _fetch.FetchError as exc:
                raise TemplateError(str(exc)) from exc
        else:
            found = tuple(Path(self.folder) / "atlases" / f for f in files)
            known = _fetch.known("surface")
            missing = [p for p in found if not _is_there(p)]
            if missing:
                where = "".join(f"\n  {known[p.name][1]}\n    as {p}" for p in missing)
                raise TemplateError(
                    f"the surfaces need files TemplateFlow does not have{otherwise}:{where}"
                )
        self.used.update({f"atlases/{p.name}": p for p in found})
        return found

    def below_cortex(self, name: str = "91k", *, once: bool = True) -> TemplateHead:
        """The grid in MNI152NLin6Asym that a run is laid on for the structures below the cortex of a CIFTI file (``name`` of
        :data:`GRAYORDINATES`). fMRIPrep lays it on the template's head: at 2 mm, and for ``"170k"``, whose voxels have 1.6 mm, at
        1 mm; ``once``: on the structures' own grid instead, so that the run is interpolated only once (PIPE-115)."""
        space, resolution = Space("MNI152NLin6Asym"), GRAYORDINATES[name][3]
        if name == "91k" or not once:
            return self.head(space, 2 if name == "91k" else 1)
        grid = self.get(
            space.template, resolution=resolution, atlas="HCP", desc=None, suffix="dseg"
        )
        assert grid is not None
        return TemplateHead(space.name, grid, grid)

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
    """:class:`Templates` for ``--templates`` (``None``: larmorx's table and TemplateFlow's client)."""
    return Templates(None if folder is None else Path(folder).absolute())
