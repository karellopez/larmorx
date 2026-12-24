# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's ``mri_segstats`` (FreeSurfer 8.2.0): the volume of every label of a segmentation, and the
statistics of an image within it.

A clean room (``crates/larmorx-fs-volumes``, Apache-2.0, written from ``specs/mri_segstats.md``);
``implementation="replica"`` runs FreeSurfer's exact replica, the program ``larmorx-freesurfer``.
"""

from __future__ import annotations

import os
import re
import tempfile
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from typing import Any

import numpy as np

from larmorx import _defects
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run

__all__ = ["SegmentStatistics", "SegmentationStatistics", "mri_segstats"]


@dataclass(frozen=True)
class SegmentStatistics:
    """A label's row, with the decimals of FreeSurfer's table: how many voxels, their volume in mm³
    (corrected for the partial volumes when asked for), and of the image within them the mean, standard
    deviation, least and largest value (``None`` without an image)."""

    label: int
    name: str
    voxels: int
    volume: float
    mean: float | None = None
    std: float | None = None
    min: float | None = None
    max: float | None = None


@dataclass(frozen=True)
class SegmentationStatistics:
    """What ``mri_segstats`` gives: a row per label, the subject's measures by FreeSurfer's names
    (``eTIV``, ``BrainSegVol``, ...), the image's mean in each frame (a column per label), and the
    summary file's text."""

    rows: tuple[SegmentStatistics, ...]
    measures: Mapping[str, float] = field(default_factory=dict)
    waveforms: np.ndarray | None = None
    text: str = ""

    def __getitem__(self, label: int | str) -> SegmentStatistics:
        """The row of a label, by its number or its name."""
        for row in self.rows:
            if label in (row.label, row.name):
                return row
        raise KeyError(label)


def _row(line: str, with_image: bool) -> SegmentStatistics:
    head, numbers = line, []
    if with_image:
        words = line.split()
        numbers = [float(v) for v in words[-5:]]
        head = " ".join(words[:-5])
    _, label, voxels, volume, *name = head.split(maxsplit=4)
    return SegmentStatistics(
        int(label), name[0].strip() if name else "", int(voxels), float(volume), *numbers[:4]
    )


def mri_segstats(
    segmentation: Any,
    image: Any = None,
    output: str | os.PathLike[str] | None = None,
    *,
    partial_volume: Any = None,
    mask: Any = None,
    labels: Sequence[int] = (),
    exclude: Sequence[int] = (),
    colour_table: str | os.PathLike[str] | None = None,
    empty: bool = False,
    replace: Mapping[int, int] | None = None,
    erode: int = 0,
    robust_percent: float | None = None,
    scale: float | None = None,
    frame: int = 0,
    waveforms: bool = False,
    subject: str | os.PathLike[str] | None = None,
    etiv: bool = False,
    brain_volumes: bool = False,
    surface_volumes: bool = False,
    holes: bool = False,
    n_threads: int = 1,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
) -> SegmentationStatistics:
    """FreeSurfer's ``mri_segstats``: the volume of every label of a segmentation and the statistics of
    an image within it.

    Parameters
    ----------
    segmentation
        A volume of labels: a file, or an image in memory.
    image
        The image whose statistics are made, on the segmentation's grid.
    output
        FreeSurfer's summary file to write (``aseg.stats``); its text is returned in any case.
    partial_volume
        An image (``norm.mgz``) by whose intensities the voxels at a label's border are shared between
        two labels.
    mask
        A volume: voxels where it is not above 0.5 are left out.
    labels
        The labels to report: every one of the segmentation, or of ``colour_table``, when empty.
    exclude
        Labels to leave out (0, the background, usually).
    colour_table
        A colour table's file: the labels' names.
    empty
        Labels without a voxel are reported too.
    replace
        Labels to replace first: ``{old: new}``.
    erode
        How many times each label is shrunk by a voxel first.
    robust_percent
        The statistics without so many per cent of the values at each end.
    scale
        The image's values are multiplied by it first.
    frame
        The image's volume that is used.
    waveforms
        The mean of every volume of ``image`` within each label.
    subject
        A subject's folder of recon-all, for the four options below.
    etiv
        The intracranial volume, from ``mri/transforms/talairach.xfm``.
    brain_volumes, surface_volumes
        The brain's volumes from the segmentation, and the white matter's and cortex' from the
        surfaces, as ``stats/brainvol.stats`` holds them.
    holes
        The holes of ``surf/?h.orig.nofix``.
    n_threads
        The threads (the same numbers for any count).

    Returns
    -------
    SegmentationStatistics
        Failures raise :class:`RuntimeError` with FreeSurfer's message.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("mri_segstats", implementation)
    if subject is None and (etiv or brain_volumes or surface_volumes or holes):
        raise ValueError("etiv, brain_volumes, surface_volumes and holes need a subject's folder")
    if waveforms and image is None:
        raise ValueError("waveforms are those of an image")
    with tempfile.TemporaryDirectory(prefix="larmorx-") as folder:

        def volume(v: Any, name: str) -> str:
            return _run.volume(v, folder, nifti=True, name=name, frames=True)

        table = os.path.join(folder, "summary.stats")
        words = ["--seg", volume(segmentation, "seg.mgh")]
        if output is not None:
            table = os.path.abspath(os.fspath(output))
        words += ["--sum", table]
        if image is not None:
            words += ["--in", volume(image, "image.mgh"), "--frame", str(int(frame))]
        if partial_volume is not None:
            same = partial_volume is image
            words += ["--pv", words[words.index("--in") + 1] if same else volume(partial_volume, "pv.mgh")]  # fmt: skip
        if mask is not None:
            words += ["--mask", volume(mask, "mask.mgh")]
        if labels:
            words += ["--id", *(str(int(v)) for v in labels)]
        if exclude:
            words += ["--excludeid", *(str(int(v)) for v in exclude)]
        if colour_table is not None:
            words += ["--ctab", os.path.abspath(os.fspath(colour_table))]
        if empty:
            words.append("--empty")
        for old, new in (replace or {}).items():
            words += ["--replace", str(int(old)), str(int(new))]
        if erode:
            words += ["--seg-erode", str(int(erode))]
        if robust_percent is not None:
            words += ["--robust", repr(float(robust_percent))]
        if scale is not None:
            words += ["--mul", repr(float(scale))]
        waves = os.path.join(folder, "waves.dat")
        if waveforms:
            words += ["--avgwf", waves]
        settings = {}
        if subject is not None:
            path = os.path.abspath(os.fspath(subject))
            settings["SUBJECTS_DIR"] = os.path.dirname(path)
            words += ["--subject", os.path.basename(path)]
            words += ["--etiv"] if etiv else []
            words += ["--brain-vol-from-seg", "--subcortgray"] if brain_volumes else []
            words += ["--surf-wm-vol", "--surf-ctx-vol", "--totalgray", "--supratent"] if surface_volumes else []  # fmt: skip
            words += ["--euler"] if holes else []
        _run.run("mri_segstats", words, upstream_defects=upstream_defects, implementation=implementation, rounding=rounding, n_threads=n_threads,
                 settings=settings)  # fmt: skip
        with open(table, encoding="utf-8", errors="replace") as f:
            text = f.read()
        lines = text.splitlines()
        rows = tuple(_row(s, image is not None) for s in lines if s and not s.startswith("#"))
        measures = {}
        for line in lines:
            if m := re.match(r"# Measure [^,]*, ([^,]*), .*, ([^,]*), [^,]*$", line):
                measures[m[1]] = float(m[2])
        found = None
        if waveforms:
            found = np.loadtxt(waves, ndmin=2)
        return SegmentationStatistics(rows, measures, found, text)
