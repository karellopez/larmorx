# SPDX-License-Identifier: Apache-2.0
"""The results written as BIDS derivatives, with fMRIPrep's names.

Names, data types, header fixes and JSON files are niworkflows' ``DerivativesDataSink``'s
(:func:`larmorx.niworkflows.derivatives_data_sink`); which files and which entities are sMRIPrep
0.19.2's ``workflows/outputs.py`` (``init_ds_template_wf``, ``init_ds_mask_wf``,
``init_ds_dseg_wf``, ``init_ds_tpms_wf``, ``init_ds_template_registration_wf``,
``init_ds_anat_volumes_wf``, and with FreeSurfer ``init_ds_fs_registration_wf``, ``init_ds_surfaces_wf``,
``init_ds_surface_metrics_wf``, ``init_ds_surface_masks_wf``, ``init_ds_fs_segs_wf``, ``init_ds_grayord_metrics_wf``;
Apache-2.0, the NiPreps developers).

The functional files' (:class:`RunDerivatives`) are fMRIPrep 25.2.6's ``workflows/bold/outputs.py``
(``init_ds_boldref_wf``, ``init_ds_boldmask_wf``, ``init_ds_registration_wf``, ``init_ds_hmc_wf``,
``init_ds_bold_native_wf``, ``init_ds_volumes_wf``, ``prepare_timing_parameters``) and
``interfaces/bids.py`` (``BIDSURI``; Apache-2.0, the NiPreps developers).

Every JSON file has one field more than fMRIPrep's: ``GeneratedBy``, with larmorprepx's version,
the port and version of each tool that made the file, and the stage (its name in ``log/<run>/larmorprepx.json``, which says
how long it took and how much memory it held).

Corrected by default (``upstream_defects="reproduce"`` gives fMRIPrep's result):

- PIPE-94: ``RawSources`` of the brain mask holds the raw images' absolute paths on the computer
  that ran fMRIPrep (``_bids_relative`` builds the relative ones and returns its input). Here
  they are relative to the dataset, as BIDS asks.
- PIPE-105: the same of a field map's ``RawSources`` (sdcflows').
- PIPE-110: the same of the ``Sources`` of the cortex' vertices, which are derivatives: here BIDS addresses.
- PIPE-99: the T1w's JSON file says ``"SkullStripped": false`` also for an image that came without
  its skull.
"""

from __future__ import annotations

import json
import os
import re
import shutil
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field, replace
from pathlib import Path
from typing import Any

import numpy as np

from larmorx import __version__, _defects
from larmorx.niworkflows import derivatives_data_sink
from larmorx.pipelines.larmorprepx.anatomy import Anatomy, StandardVolumes, Tissues
from larmorx.pipelines.larmorprepx.bold import BoldFit
from larmorx.pipelines.larmorprepx.distortion import Fieldmap
from larmorx.pipelines.larmorprepx.grayordinates import Grayordinates
from larmorx.pipelines.larmorprepx.onsurface import OnSurface
from larmorx.pipelines.larmorprepx.participants import BoldRun
from larmorx.pipelines.larmorprepx.series import Combined, Confounds, Series, SeriesInSpace
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.surfaces import FsLRSurfaces, Pair, Surfaces
from larmorx.pipelines.larmorprepx.templates import Space, TemplateHead, Templates
from larmorx.pipelines.larmorprepx.tools import Tool, port
from larmorx.pipelines.larmorprepx.work import stage_of

__all__ = ["Derivatives", "RunDerivatives", "Written", "timing"]

#: The ``desc-`` of the sphere refined by the folds, where MSM's is ``msmsulc`` in fMRIPrep's: who made it, by what.
FOLDS = "larmorxsulc"


@dataclass(frozen=True)
class Written:
    """The derivatives of one part of the pipeline, by what they are (``"t1w"``, ``"mask"``, ...;
    ``"to MNI152NLin2009cAsym"``)."""

    files: Mapping[str, Path]

    def __getitem__(self, name: str) -> Path:
        return self.files[name]


@dataclass(frozen=True)
class Derivatives:
    """Where a participant's derivatives go. ``folder``: the output dataset; ``dataset``: the raw
    one (``None``: the raw images' paths are kept whole)."""

    folder: Path
    templates: Templates
    settings: Settings
    dataset: Path | None = None
    #: The folders of earlier runs whose files are taken (``--derivatives``), by their names.
    links: Mapping[str, Path] = field(default_factory=dict)

    def write(
        self,
        file: Path,
        sources: Sequence[Path],
        tools: Sequence[Tool],
        *,
        metadata: Mapping[str, Any] | None = None,
        compress: bool | None = None,
        dismiss: Sequence[str] = (),
        **entities: Any,
    ) -> Path:
        """One file, named after what its ``sources`` share and ``entities`` (``from_`` for
        BIDS' ``from``), with its JSON file."""
        names = {k.rstrip("_"): v for k, v in entities.items() if v is not None}
        space = names.get("space")
        described = {space: self.templates.description(space)} if "resolution" in names else None
        done = derivatives_data_sink(
            os.fspath(file),
            [os.fspath(s) for s in sources],
            base_directory=self.folder,
            out_path_base="",
            compress=compress,
            dismiss_entities=dismiss,
            entities=names,
            metadata={**(metadata or {}), "GeneratedBy": [_made_by(tools, file)]},
            template_metadata=described,
            templateflow_version=self.templates.version,
            upstream_defects=self.settings.upstream_defects,
            n_threads=self.settings.n_threads,
        )
        return Path(done.out_file[0])

    def uri(self, file: Path) -> str:
        """A file as BIDS names it, wherever the folders are: ``bids::sub-01/...`` in the derivatives,
        ``bids:raw:...`` in the raw dataset, ``bids:templateflow:...`` a template's."""
        if (name := self.templates.name_of(file)) is not None:
            return f"bids:templateflow:{name}"  # (in larmorx's data cache, perhaps)
        places = {"bids:templateflow:": self.templates.root, "bids::": Path(self.folder)}
        if self.dataset is not None:
            places["bids:raw:"] = Path(self.dataset)
        places |= {f"bids:{name}:": Path(folder) for name, folder in self.links.items()}
        found = [
            (len(file.relative_to(folder).parts), word + file.relative_to(folder).as_posix())
            for word, folder in places.items()
            if file.is_relative_to(folder)
        ]
        return min(found)[1] if found else os.fspath(file)

    def fieldmap(self, made: Fieldmap) -> tuple[Fieldmap, Written]:
        """A field map's files, as sdcflows names them (``fmap/``). Returns the field map with
        them in place of the working folder's, and the files."""
        placed = {}
        for file in made.files:
            path = placed[file] = Path(self.folder) / file.relative_to(made.folder)
            path.parent.mkdir(parents=True, exist_ok=True)
            if path.suffix != ".json":
                shutil.copyfile(file, path)
                continue
            about = json.loads(file.read_text(encoding="utf-8"))
            about["RawSources"] = self._raw([Path(p) for p in about["RawSources"]])
            about["GeneratedBy"] = [_made_by(made.tools, file)]
            path.write_text(
                json.dumps(about, sort_keys=True, indent=2), encoding="utf-8", newline="\n"
            )
        there = replace(
            made,
            image=placed[made.image],
            reference=placed[made.reference],
            coefficients=tuple(placed[c] for c in made.coefficients),
            mask=placed[made.mask],
            folder=Path(self.folder),
            files=tuple(placed.values()),
        )
        return there, Written({p.name: p for p in placed.values()})

    def _raw(self, sources: Sequence[Path]) -> list[str]:
        if self.settings.reproduce or self.dataset is None:  # PIPE-94
            return [os.fspath(s) for s in sources]
        root = Path(self.dataset).absolute()
        return [
            s.relative_to(root).as_posix() if s.is_relative_to(root) else os.fspath(s)
            for s in sources
        ]

    def anatomy(self, made: Anatomy) -> tuple[Anatomy, Written]:
        """The anatomy in the T1w's own space. Returns the files, and the anatomy with the
        derivatives in place of the working folder's files: what the stages after it read, as
        in fMRIPrep. What an earlier run had made (``made.found``) is not written again: its files stand for these."""
        reference, brain, tissues = made.reference, made.brain, made.tissues
        sources = reference.sources
        files: dict[str, Path] = {}

        def add(name: str, file: Path, of: Sequence[Path], tools: Sequence[Tool], **more: Any) -> None:  # fmt: skip
            if name not in made.found:
                files[name] = self.write(file, of, tools, **more)

        if made.skull_stripped and "t1w" not in made.found:  # PIPE-99
            mode = self.settings.upstream_defects
            detail = f"{sources[0].name} came without its skull, and its JSON file says "
            detail += "it has one" if self.settings.reproduce else "so (sMRIPrep's: it has one)"
            _defects.warn([("PIPE-99", "sMRIPrep init_ds_template_wf", mode, detail)])
        both = (*reference.tools, *brain.tools)
        stripped = made.skull_stripped and not self.settings.reproduce
        add("t1w", brain.t1w, sources, both, metadata={"SkullStripped": stripped}, compress=True, desc="preproc")  # fmt: skip
        about = {"Type": "Brain", "RawSources": self._raw(sources)}
        add("mask", brain.mask, sources, both, metadata=about, compress=True, desc="brain", suffix="mask")  # fmt: skip
        plain: dict[str, Any] = {"compress": True, "dismiss": ("desc",)}
        add("segmentation", tissues.segmentation, sources, tissues.tools, suffix="dseg", **plain)
        if (t2w := made.t2w) is not None:
            add("t2w", t2w.image, t2w.sources, t2w.tools, metadata={"SkullStripped": False}, compress=True, desc="preproc")  # fmt: skip
        for label in ("GM", "WM", "CSF"):
            name = label.lower()
            add(name, getattr(tissues, name), sources, tissues.tools, suffix="probseg", label=label, **plain)  # fmt: skip
        common: dict[str, Any] = {"mode": "image", "suffix": "xfm"}
        for source, transform in zip(sources, reference.transforms, strict=False):
            add(f"from {source.name}", transform, [source], reference.tools, from_="orig", to="T1w", extension="txt", **common)  # fmt: skip
        common["dismiss"] = ("desc",)
        for way in made.normalizations:
            add(f"to {way.space}", way.to_template, sources, way.tools, from_="T1w", to=way.space, **common)  # fmt: skip
            add(f"from {way.space}", way.from_template, sources, way.tools, from_=way.space, to="T1w", **common)  # fmt: skip
        there = {**files, **made.found}
        written = replace(
            made,
            brain=replace(brain, t1w=there["t1w"], mask=there["mask"]),
            tissues=Tissues(
                *(there[k] for k in ("segmentation", "gm", "wm", "csf")), tissues.tools
            ),
            normalizations=tuple(
                replace(
                    w, to_template=there[f"to {w.space}"], from_template=there[f"from {w.space}"]
                )
                for w in made.normalizations
            ),
        )
        return written, Written(files)

    def cortex(self, made: Anatomy) -> tuple[Anatomy, Written]:
        """The surface part's files. Returns them, and the anatomy with these files in place of the working folder's."""
        c, sources = made.cortex, made.reference.sources
        if c is None:
            return made, Written({})
        files: dict[str, Path] = {}
        common: dict[str, Any] = {"mode": "image", "suffix": "xfm", "extension": "txt"}
        ways = {k: made.found[k] for k in ("to fsnative", "from fsnative") if k in made.found}
        if not ways:
            files["to fsnative"] = self.write(
                c.way.from_t1w, sources, c.way.tools, from_="T1w", to="fsnative", **common
            )
            files["from fsnative"] = self.write(
                c.way.to_t1w, sources, c.way.tools, from_="fsnative", to="T1w", **common
            )
            ways = {k: files[k] for k in ("to fsnative", "from fsnative")}
        by = c.made.tools
        maker = (*by, *c.way.tools)
        for name, path, desc in (("aseg", c.aseg, "aseg"), ("aparc", c.aparc, "aparcaseg")):
            files[name] = self.write(path, sources, maker, compress=True, desc=desc, suffix="dseg")

        def pair(name: str, two: Pair, tools: Sequence[Tool], about: Any = (None, None), **entities: Any) -> Pair:  # fmt: skip
            left, right = (
                self.write(path, sources, tools, metadata=said, hemi=h, **entities)
                for h, path, said in zip("LR", two, about, strict=True)
            )
            files[f"{name} L"], files[f"{name} R"] = left, right
            return left, right

        s, surface, shape = c.surfaces, {"extension": ".surf.gii"}, {"extension": ".shape.gii"}
        reg = {"desc": "reg", "suffix": "sphere", **surface}
        made_by = (*by, *s.tools)
        there = Surfaces(
            **{
                k: pair(k, getattr(s, k), made_by, suffix=k, **surface)
                for k in ("white", "pial", "midthickness", "inflated", "sphere")
            },
            registration=pair("registration", s.registration, made_by, space="fsaverage", **reg),
            thickness=pair("thickness", s.thickness, made_by, suffix="thickness", **shape),
            sulc=pair("sulc", s.sulc, made_by, suffix="sulc", **shape),
            curvature=pair("curvature", s.curvature, made_by, suffix="curv", **shape),
            tools=s.tools,
        )
        raw = {"Type": "ROI", "RawSources": self._raw(sources)}
        ribbon = files["ribbon"] = self.write(
            c.ribbon, sources, c.tools, metadata=raw, compress=True, desc="ribbon", suffix="mask"
        )
        vertices = []
        for i, h in enumerate("LR"):
            made_of = [there.midthickness[i], there.thickness[i]]
            # PIPE-110
            names = [os.fspath(f) if self.settings.reproduce else self.uri(f) for f in made_of]
            path = self.write(
                c.vertices[i],
                sources,
                c.tools,
                metadata={"Type": "ROI", "Sources": names},
                hemi=h,
                desc="cortex",
                suffix="mask",
                extension=".label.gii",
            )
            files[f"cortex {h}"] = path
            vertices.append(path)
        sphere = pair("sphere on fsLR", c.sphere, c.tools, space="fsLR", **reg)
        folds, on_fslr, maps = c.folds, c.on_fslr, c.maps
        if folds is not None:
            about = [
                {
                    "FoldsAgreement": round(folds.agreement[i], 4),
                    "Ambiguity": round(folds.ambiguity[i], 4),
                    "AreaChange": round(folds.area[i], 4),
                    "ShapeChange": round(folds.shape[i], 4),
                    "DistanceFromReg": round(folds.moved[i], 3),
                    "RegKept": folds.kept[i],
                }
                for i in range(2)
            ]
            refined = pair("refined sphere on fsLR", folds.sphere, folds.tools, about, space="fsLR", **{**reg, "desc": FOLDS})  # fmt: skip
            folds = replace(folds, sphere=refined)
        if on_fslr is not None and maps is not None:
            density = {"space": "fsLR", "density": maps.density, **surface}
            on_fslr = FsLRSurfaces(
                **{
                    k: pair(f"{k} on fsLR", getattr(on_fslr, k), on_fslr.tools, suffix=k, **density)
                    for k in ("white", "pial", "midthickness")
                },
                tools=on_fslr.tools,
            )
            for k, suffix in (("curvature", "curv"), ("sulc", "sulc"), ("thickness", "thickness")):
                files[f"{k} on fsLR"] = self.write(
                    getattr(maps, k), sources, maps.tools, metadata=maps.description, compress=False,
                    space="fsLR", density=maps.grayordinates, suffix=suffix, extension=".dscalar.nii",
                )  # fmt: skip
        placed = replace(
            c,
            way=replace(c.way, to_t1w=ways["from fsnative"], from_t1w=ways["to fsnative"]),
            aseg=files["aseg"],
            aparc=files["aparc"],
            surfaces=there,
            ribbon=ribbon,
            vertices=(vertices[0], vertices[1]),
            sphere=sphere,
            folds=folds,
            on_fslr=on_fslr,
        )
        return replace(made, cortex=placed), Written(files)

    def names_of_labels(self, source: Path) -> None:
        """The names and colours of the two segmentations' labels, the table ``source``, beside the participants' folders."""
        for name in ("aseg", "aparcaseg"):
            shutil.copyfile(source, Path(self.folder) / f"desc-{name}_dseg.tsv")

    def standard(self, volumes: StandardVolumes, sources: Sequence[Path]) -> Written:
        """The anatomy in an output space."""
        space = volumes.space
        common = {
            "space": space.template,
            "cohort": space.cohort,
            "resolution": space.resolution,
            "compress": True,
        }

        def write(name: str, **more: Any) -> Path:
            return self.write(getattr(volumes, name), sources, volumes.tools, **common, **more)

        files = {
            "t1w": write("t1w", desc="preproc", metadata={"SkullStripped": True}),
            "mask": write("mask", desc="brain", suffix="mask", metadata={"Type": "Brain"}),
            "segmentation": write("segmentation", suffix="dseg"),
        }
        for label in ("GM", "WM", "CSF"):
            files[label.lower()] = write(label.lower(), suffix="probseg", label=label)
        return Written(files)


def _made_by(tools: Sequence[Tool], file: Path) -> dict[str, Any]:
    """Who made ``file``, a file of a stage's folder or of an earlier derivative's."""
    stage = stage_of(file)
    return {
        "Name": "larmorprepx",
        "Version": __version__,
        **({} if stage is None else {"Stage": stage}),
        "Tools": [
            {"Name": t.name, "Port": t.port, "Package": t.package, "Version": t.version}
            for t in dict.fromkeys(tools)
        ],
    }


# ------------------------------------------------------------------------------------------------
# A functional run


def timing(metadata: Mapping[str, Any], slice_timing: bool, reference: float) -> dict[str, Any]:
    """fMRIPrep's ``prepare_timing_parameters``: when the volumes were taken, in words that hold after
    the resampling. ``SliceTiming`` is no longer true of any voxel: what it said about pauses between volumes becomes
    ``DelayTime`` (or ``AcquisitionDuration``), and the time the slices were corrected to ``StartTime``.
    ``slice_timing``: whether they were, to ``reference`` (a part of the acquisition)."""
    names = ("RepetitionTime", "VolumeTiming", "DelayTime", "AcquisitionDuration")
    out = {k: metadata[k] for k in names if k in metadata}
    times = sorted(metadata.get("SliceTiming") or [])
    corrected = out["SliceTimingCorrected"] = len(times) > 1 and slice_timing
    if len(times) > 1:
        duration = times[-1] + (times[1] - times[0])  # the last slice's start and its length
        if "RepetitionTime" in out:
            tr = out["RepetitionTime"]
            if not np.isclose(tr, duration) and duration < tr:
                out["DelayTime"] = tr - duration
        elif "VolumeTiming" in out:
            out["AcquisitionDuration"] = duration
        if corrected:
            middle = times[0] + reference * (times[-1] - times[0])
            out["StartTime"] = float(np.round(middle, 3))
    return out


#: What a T2* map's JSON file says.
T2STAR = {
    "Units": "s",
    "EstimationReference": "doi:10.1002/mrm.20900",
    "EstimationAlgorithm": "monoexponential decay model",
}


class RunDerivatives:
    """One functional run's files. ``written``: what is there by now, by what it is; the later files name the
    earlier ones as their ``Sources``.

    ``keep_echo``: the run is one echo of several (``--echo-idx``), and its files' names say which."""

    def __init__(
        self, out: Derivatives, run: BoldRun, times: Mapping[str, Any], *, keep_echo: bool = False
    ) -> None:
        self.out, self.run, self.times = out, run, dict(times)
        self.dismiss = () if keep_echo else ("echo",)
        self.written: dict[str, Path] = {}
        if task := run.metadata[0].get("TaskName"):
            self.times["TaskName"] = task

    def _write(
        self,
        name: str,
        file: Path,
        tools: Sequence[Tool],
        sources: Sequence[Path] | None,
        *,
        metadata: Mapping[str, Any] | None = None,
        named: Sequence[Path] | None = None,
        dismiss: Sequence[str] | None = None,
        **entities: Any,
    ) -> Path:
        about = dict(metadata or {})
        if sources is not None:
            about["Sources"] = [self.out.uri(s) for s in sources]
        self.written[name] = self.out.write(
            file,
            named or [self.run.file],
            tools,
            metadata=about,
            dismiss=self.dismiss if dismiss is None else dismiss,
            **entities,
        )
        return self.written[name]

    def fit(self, made: BoldFit, fieldmap: Fieldmap | None) -> BoldFit:
        """The run's references, mask and transforms. Returns the fit with these files in place of the
        working folder's."""
        raw, reference, motion = [self.run.file], made.reference, made.motion
        hmc = self._write(
            "motion reference", reference.image, reference.tools, raw,
            compress=True, desc="hmc", suffix="boldref",
        )  # fmt: skip
        xfm = {"mode": "image", "suffix": "xfm", "extension": ".txt"}
        moves = self._write(
            "motion", motion.transforms, motion.tools, raw,
            from_="orig", to="boldref", desc="hmc", **xfm,
        )  # fmt: skip
        # what the brain was made from: a single-band reference stays the raw dataset's
        source = hmc if made.source == reference.image else made.source
        if made.source != reference.image and self.run.sbref:
            source = self.run.sbref[0]
        sources, way = [source], None
        if fieldmap is not None and made.to_fieldmap is not None:
            way = self._write(
                "to field map", made.to_fieldmap, made.brain.tools, [source, fieldmap.reference],
                from_="boldref", to=re.sub(r"[^a-zA-Z0-9]", "", fieldmap.name), desc="fmap",
                dismiss=(*self.dismiss, "part"), **xfm,
            )  # fmt: skip
            sources += [way, *fieldmap.coefficients]
        brain = made.brain
        coreg = self._write(
            "reference", brain.image, brain.tools, sources,
            compress=True, desc="coreg", suffix="boldref",
        )  # fmt: skip
        mask = self._write(
            "mask", brain.mask, brain.tools, [coreg], compress=True, desc="brain", suffix="mask"
        )
        cost = made.coregistration.cost
        t1w = self._write(
            "to T1w", made.coregistration.transform, made.coregistration.tools, [coreg],
            metadata=None if cost is None else {"FinalCost": cost},
            from_="boldref", to="T1w", desc="coreg", dismiss=(*self.dismiss, "part"), **xfm,
        )  # fmt: skip
        return replace(
            made,
            reference=replace(reference, image=hmc),
            motion=replace(motion, transforms=moves),
            brain=replace(brain, image=coreg, mask=mask),
            coregistration=replace(made.coregistration, transform=t1w),
            to_fieldmap=way,
        )

    def native(self, series: Series | Combined, tools: Sequence[Tool]) -> None:
        """The series in the run's own space, and the T2* map of several echoes."""
        self._write(
            "series", series.image, tools, self.run.echoes, named=self.run.echoes,
            metadata={**self.times, "SkullStripped": self.run.multi_echo},
            compress=True, desc="preproc",
        )  # fmt: skip
        if isinstance(series, Combined):
            self._write(
                "T2*", series.t2star, series.tools, self.run.echoes, named=self.run.echoes,
                metadata=T2STAR, compress=True, space="boldref", suffix="T2starmap",
            )  # fmt: skip

    def echoes(self, series: Sequence[Series], tools: Sequence[Tool]) -> None:
        """Each echo's series (``--me-output-echos``)."""
        for i, (raw, about, made) in enumerate(
            zip(self.run.echoes, self.run.metadata, series, strict=True), 1
        ):
            self._write(
                f"echo {i}", made.image, tools, None, named=[raw], dismiss=(),
                metadata={**self.times, "SkullStripped": False, "EchoTime": about["EchoTime"]},
                compress=True, desc="preproc",
            )  # fmt: skip

    def in_space(
        self,
        made: SeriesInSpace,
        tools: Sequence[Tool],
        space: Space | None = None,
        head: TemplateHead | None = None,
        to_template: Path | None = None,
    ) -> None:
        """The series, its reference and its mask in the T1w's space, or in ``space``."""
        w = self.written
        fit = [w[k] for k in ("reference", "motion", "to field map", "to T1w") if k in w]
        sources = [*self.run.echoes, *fit]
        name, common = "T1w", {"space": "T1w", "compress": True}
        if space is not None:
            assert head is not None and to_template is not None
            name = f"{space.name}:{space.resolution}"
            sources += [to_template, head.head]
            common |= {"space": space.template, "cohort": space.cohort}
            common |= {"resolution": space.resolution}
        self._write(
            f"series {name}", made.image, tools, sources,
            metadata={**self.times, "SkullStripped": self.run.multi_echo}, desc="preproc", **common,
        )  # fmt: skip
        self._write(
            f"reference {name}", made.reference, made.tools, sources, suffix="boldref", **common
        )
        self._write(
            f"mask {name}", made.mask, made.tools, sources, desc="brain", suffix="mask", **common
        )
        if made.t2star is not None:
            self._write(
                f"T2* {name}", made.t2star, made.tools, sources,
                metadata=T2STAR, suffix="T2starmap", **common,
            )  # fmt: skip

    def on_surface(self, made: OnSurface, tools: Sequence[Tool], from_fsnative: Path) -> None:
        """The series on a surface, a file a hemisphere. ``from_fsnative``: the way from FreeSurfer's space to the T1w's, as it was
        written."""
        sources = [self.run.file, self.written["motion"], self.written["to T1w"], from_fsnative]
        name = made.space if made.density is None else f"{made.space}:{made.density}"
        for h, path in zip("LR", made.files, strict=True):
            self._write(
                # (fMRIPrep names no Sources of the images on other templates' surfaces)
                f"series {name} {h}", path, (*tools, *made.tools), sources if made.density is None else None,
                metadata=self.times, hemi=h, space=made.space, density=made.density, suffix="bold", extension=".func.gii",
            )  # fmt: skip

    def confounds(self, made: Confounds) -> None:
        """The table of confounds, and what its columns are."""
        about = json.loads(made.description.read_text(encoding="utf-8"))
        self._write(
            "confounds", made.table, made.tools, None,
            metadata=about, desc="confounds", suffix="timeseries",
        )  # fmt: skip

    def good_voxels(self, mask: Path) -> Path:
        """The voxels that give their values to the cortex' surface (``--project-goodvoxels``)."""
        return self._write(
            "good voxels", mask, [port("fsl", "fslmaths", self.out.settings)[1]], None, compress=True, space="T1w", desc="goodvoxels", suffix="mask"
        )  # fmt: skip

    def grayordinates(self, made: Grayordinates, tools: Sequence[Tool], density: str) -> None:
        """The series on fsLR's cortex and in the structures below it."""
        self._write(
            "grayordinates", made.image, (*tools, *made.tools), None,
            metadata={**self.times, **made.description},
            compress=False, space="fsLR", density=density, suffix="bold", extension=".dtseries.nii",
        )  # fmt: skip
