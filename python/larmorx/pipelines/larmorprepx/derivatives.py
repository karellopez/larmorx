# SPDX-License-Identifier: Apache-2.0
"""The results written as BIDS derivatives, with fMRIPrep's names.

Names, data types, header fixes and JSON files are niworkflows' ``DerivativesDataSink``'s
(:func:`larmorx.niworkflows.derivatives_data_sink`); which files and which entities are sMRIPrep
0.19.2's ``workflows/outputs.py`` (``init_ds_template_wf``, ``init_ds_mask_wf``,
``init_ds_dseg_wf``, ``init_ds_tpms_wf``, ``init_ds_template_registration_wf``,
``init_ds_anat_volumes_wf``; Apache-2.0, the NiPreps developers).

Every JSON file has one field more than fMRIPrep's: ``GeneratedBy``, with larmorprepx's version
and the port and version of each tool that made the file.

Corrected by default (``upstream_defects="reproduce"`` gives fMRIPrep's result):

- PIPE-94: ``RawSources`` of the brain mask holds the raw images' absolute paths on the computer
  that ran fMRIPrep (``_bids_relative`` builds the relative ones and returns its input). Here
  they are relative to the dataset, as BIDS asks.
- PIPE-99: the T1w's JSON file says ``"SkullStripped": false`` also for an image that came without
  its skull.
"""

from __future__ import annotations

import os
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, replace
from pathlib import Path
from typing import Any

from larmorx import __version__, _defects
from larmorx.niworkflows import derivatives_data_sink
from larmorx.pipelines.larmorprepx.anatomy import Anatomy, StandardVolumes, Tissues
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.templates import Templates
from larmorx.pipelines.larmorprepx.tools import Tool

__all__ = ["Derivatives", "Written"]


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
        made = {
            "Name": "larmorprepx",
            "Version": __version__,
            "Tools": [
                {"Name": t.name, "Port": t.port, "Package": t.package, "Version": t.version}
                for t in tools
            ],
        }
        done = derivatives_data_sink(
            os.fspath(file),
            [os.fspath(s) for s in sources],
            base_directory=self.folder,
            out_path_base="",
            compress=compress,
            dismiss_entities=dismiss,
            entities=names,
            metadata={**(metadata or {}), "GeneratedBy": [made]},
            template_metadata=described,
            templateflow_version=self.templates.version,
            upstream_defects=self.settings.upstream_defects,
            n_threads=self.settings.n_threads,
        )
        return Path(done.out_file[0])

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
        in fMRIPrep."""
        reference, brain, tissues = made.reference, made.brain, made.tissues
        sources = reference.sources
        if made.skull_stripped:  # PIPE-99
            mode = self.settings.upstream_defects
            detail = f"{sources[0].name} came without its skull, and its JSON file says "
            detail += "it has one" if self.settings.reproduce else "so (sMRIPrep's: it has one)"
            _defects.warn([("PIPE-99", "sMRIPrep init_ds_template_wf", mode, detail)])
        files = {
            "t1w": self.write(
                brain.t1w,
                sources,
                (*reference.tools, *brain.tools),
                metadata={"SkullStripped": made.skull_stripped and not self.settings.reproduce},
                compress=True,
                desc="preproc",
            ),
            "mask": self.write(
                brain.mask,
                sources,
                (*reference.tools, *brain.tools),
                metadata={"Type": "Brain", "RawSources": self._raw(sources)},
                compress=True,
                desc="brain",
                suffix="mask",
            ),
            "segmentation": self.write(
                tissues.segmentation,
                sources,
                tissues.tools,
                compress=True,
                dismiss=("desc",),
                suffix="dseg",
            ),
        }
        for label in ("GM", "WM", "CSF"):
            files[label.lower()] = self.write(
                getattr(tissues, label.lower()),
                sources,
                tissues.tools,
                compress=True,
                dismiss=("desc",),
                suffix="probseg",
                label=label,
            )
        for source, transform in zip(sources, reference.transforms, strict=False):
            files[f"from {source.name}"] = self.write(
                transform,
                [source],
                reference.tools,
                from_="orig",
                to="T1w",
                mode="image",
                suffix="xfm",
                extension="txt",
            )
        ways = []
        for way in made.normalizations:
            common = {"mode": "image", "suffix": "xfm", "dismiss": ("desc",)}
            there = self.write(
                way.to_template, sources, way.tools, from_="T1w", to=way.space, **common
            )
            back = self.write(
                way.from_template, sources, way.tools, from_=way.space, to="T1w", **common
            )
            files[f"to {way.space}"], files[f"from {way.space}"] = there, back
            ways.append(replace(way, to_template=there, from_template=back))
        written = replace(
            made,
            brain=replace(brain, t1w=files["t1w"], mask=files["mask"]),
            tissues=Tissues(
                *(files[k] for k in ("segmentation", "gm", "wm", "csf")), tissues.tools
            ),
            normalizations=tuple(ways),
        )
        return written, Written(files)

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
