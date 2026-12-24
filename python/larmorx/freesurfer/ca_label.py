# SPDX-License-Identifier: Apache-2.0
"""``mri_ca_label``: every voxel of a head labelled with its brain structure (FreeSurfer 8.2.0).

The program gives each voxel the structure that a probabilistic atlas finds most likely there: by how
bright the voxel is, how often the structure was at that place of the atlas, and which structures were
beside it (Fischl et al. 2002, "Whole brain segmentation: automated labeling of neuroanatomical
structures in the human brain", Neuron 33:341-355). recon-all runs it on the head ``mri_ca_register``
has registered to the atlas; its result, ``aseg.auto_noCCseg.mgz``, holds the subcortical labels.

larmorx's is a clean room of the whole program (``crates/larmorx-fs-atlas``, Apache-2.0, written from
``specs/mri_ca_label.md``), built for speed: seconds where FreeSurfer's takes half an hour. Its labels
are FreeSurfer's, voxel for voxel. ``implementation="replica"`` runs
FreeSurfer's exact replica, the program ``larmorx-freesurfer``.

The atlas is a file of FreeSurfer's (``$FREESURFER_HOME/average/RB_all_2020-01-02.gca``), which
larmorx does not ship.
"""

from __future__ import annotations

import os
import tempfile
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Any

from larmorx import _defects, _replica
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run
from larmorx.freesurfer.ca_register import LabelIntensity, _read_intensities
from larmorx.image import Image

__all__ = ["CaLabelResult", "mri_ca_label"]

_TOOL = "mri_ca_label"


@dataclass(frozen=True)
class CaLabelResult:
    """What ``mri_ca_label`` found and wrote.

    Attributes
    ----------
    labels
        Each voxel's structure (FreeSurfer's label numbers) on the head's grid.
    label_intensities
        How each structure's brightness in the atlas was matched to the head's
        (:class:`LabelIntensity`) by label number; empty without ``align``.
    log
        The program's standard output.
    files
        The files written, by what they hold (``"labels"``, and ``"label_intensities"`` with
        ``align``), when ``output`` was given; empty otherwise.
    implementation
        What computed them (:class:`larmorx.Implementation`: larmorx's clean room).
    """

    labels: Image
    label_intensities: dict[int, LabelIntensity]
    log: str
    files: dict[str, str]
    implementation: _replica.Implementation


def mri_ca_label(
    image: Any,
    transform: str | os.PathLike[str] | None,
    atlas: str | os.PathLike[str],
    output: str | os.PathLike[str] | None = None,
    *,
    align: bool = False,
    prior: float | None = None,
    relabel_unlikely: tuple[int, float] | None = None,
    neighbours: bool = True,
    hippocampus: bool = True,
    hypointensities: bool = True,
    hemisphere: str | None = None,
    cerebellum: bool = True,
    max_passes: int | None = None,
    label_intensities: Sequence[str | os.PathLike[str]] = (),
    mask: Any = None,
    options: Sequence[str] = (),
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
    n_threads: int = 1,
) -> CaLabelResult:
    """FreeSurfer's ``mri_ca_label``: the structure of every voxel of ``image``.

    ``image`` is a path or an in-memory image: the brain, its intensities normalised with the atlas
    (recon-all's ``norm.mgz``). ``.mgh`` and ``.mgz`` files are read as they are; any other is loaded
    (:func:`larmorx.load`) and its first volume used. ``transform`` takes it to the atlas: a morph of
    ``mri_ca_register`` (``.m3z``), a linear transform from voxels to voxels (``.lta``), or ``None``
    for none. ``atlas`` is a ``.gca`` or ``.gcz`` file.

    recon-all's call is ``align=True, prior=0.5, relabel_unlikely=(9, 0.3)``.

    - ``align``: the atlas's brightness is first matched to the head's, structure by structure
      (``-align``).
    - ``prior``: how much the structures beside a voxel count (``-prior``; FreeSurfer's default is 1).
    - ``relabel_unlikely``: a window's size and a prior: labels rarer than that prior at their place are
      given up where the window's voxels gain by it (``-relabel_unlikely``).
    - ``neighbours=False``: each voxel by itself (``-nogibbs``); ``hippocampus=False``: without the
      rules about the hippocampus and the amygdala (``-nohippo``); ``hypointensities=False``: none
      labelled (``-nowmsa``); ``max_passes``: over the voxels, the first one
      counted (``-n`` with one less: FreeSurfer's number is of the passes after the first).
    - ``hemisphere`` (``"left"`` or ``"right"``: the other one's structures taken out of the atlas,
      ``-lh`` and ``-rh``), ``cerebellum=False`` (``-nocerebellum``).
    - ``label_intensities``: files of an earlier run's, whose scales are applied to the atlas
      (``-ri``); ``mask``: an image, the labels where it is below 1 set to 0 (``-m``).

    ``options`` takes any other options of FreeSurfer's program as its command line does, for example
    ``("-write_probs", "probabilities")``: ``docs/api/freesurfer-mri-ca-label.md`` lists them all. The
    files they name are looked for, and written, in the output's folder unless their path is absolute.

    ``output`` writes the labels there, an ``.mgz`` or ``.mgh`` file, and with ``align`` the
    label intensities beside it (``<name>.label_intensities.txt``). Without it nothing is written and
    the result holds everything.

    The result does not depend on ``n_threads`` (0: every logical CPU). A run that fails raises
    :class:`RuntimeError` with the program's messages, a missing input ``FileNotFoundError``.
    ``implementation="replica"`` runs FreeSurfer's exact replica (the program
    ``larmorx-freesurfer``), which ``"auto"`` takes where it is found.
    """
    _defects.check(upstream_defects)
    chosen = _run.choose(_TOOL, implementation)
    n = int(n_threads)
    if n < 0:
        raise ValueError(f"n_threads must be 0 (all) or positive, not {n_threads}")
    if output is not None and not os.fspath(output).lower().endswith((".mgz", ".mgh")):
        raise ValueError(f"output must be an .mgz or .mgh file, not {os.fspath(output)!r}")
    if hemisphere not in (None, "left", "right"):
        raise ValueError(f"hemisphere must be 'left', 'right' or None, not {hemisphere!r}")
    if max_passes is not None and max_passes < 1:
        raise ValueError(f"max_passes must be at least 1, not {max_passes}")

    args: list[str] = []
    if relabel_unlikely is not None:
        window, least = relabel_unlikely
        args += ["-relabel_unlikely", str(int(window)), repr(float(least))]
    if prior is not None:
        args += ["-prior", repr(float(prior))]
    for option, given in (
        ("-align", align),
        ("-nogibbs", not neighbours),
        ("-nohippo", not hippocampus),
        ("-nowmsa", not hypointensities),
        ("-lh", hemisphere == "left"),
        ("-rh", hemisphere == "right"),
        ("-nocerebellum", not cerebellum),
    ):
        if given:
            args.append(option)
    if max_passes is not None:
        args += ["-n", str(int(max_passes) - 1)]
    for path in label_intensities:
        args += ["-ri", _existing(path, "label intensities")]
    args += [os.fspath(v) for v in options]
    place = "none" if transform is None else _existing(transform, "transform")

    with tempfile.TemporaryDirectory(prefix="larmorx-ca-label-") as tmp:
        out = (
            os.path.join(tmp, "labels.mgh")
            if output is None
            else os.path.abspath(os.fspath(output))
        )
        os.makedirs(os.path.dirname(out), exist_ok=True)
        if mask is not None:
            masks = os.path.join(tmp, "mask")
            os.mkdir(masks)
            args += ["-m", _run.volume(mask, masks)]
        log, _, ran = _run.run_chosen(
            _TOOL,
            [*args, _run.volume(image, tmp), place, _existing(atlas, "atlas"), out],
            chosen,
            cwd=os.path.dirname(out),
            n_threads=n,
            upstream_defects=upstream_defects,
            rounding=rounding,
        )
        labels = _run.read_volume(out)
        intensities = f"{os.path.splitext(out)[0]}.label_intensities.txt"
        matched = _read_intensities(intensities) if align else {}
    files = {}
    if output is not None:
        files = {"labels": out, **({"label_intensities": intensities} if align else {})}
    return CaLabelResult(
        labels=labels,
        label_intensities=matched,
        log=log,
        files=files,
        implementation=ran,
    )


def _existing(path: str | os.PathLike[str], what: str) -> str:
    """The absolute path of an input file, or ``FileNotFoundError``."""
    full = os.path.abspath(os.fspath(path))
    if not os.path.exists(full):
        raise FileNotFoundError(f"{what} {os.fspath(path)} does not exist")
    return full
