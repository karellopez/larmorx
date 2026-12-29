# SPDX-License-Identifier: Apache-2.0
"""``mri_ca_register``: the nonlinear registration of a head to a labelled atlas (FreeSurfer 8.2.0).

A grid of nodes (one every 2 mm in FreeSurfer's atlas) is moved through the head until each node lies
on tissue of the brightness its structure has in the atlas, smoothly and without folds (Fischl et
al. 2002, "Whole brain segmentation: automated labeling of neuroanatomical structures in the human
brain", Neuron 33:341-355; Fischl et al. 2004, "Sequence-independent segmentation of magnetic
resonance images", NeuroImage 23:S69-S84). recon-all's classic stream runs it on the
intensity-normalised, skull-stripped head, and labels the subcortical structures from its morph; it
is one of the slowest steps of the stream.

larmorx's is a clean room of the whole program (``crates/larmorx-fs-atlas``, Apache-2.0, written from
``specs/freesurfer-mri-ca-register.md``), built for speed. Most of its morphs are FreeSurfer's to the last bit;
where a last digit differs once in some 500 steps the two take different ways from there, and stay within
FreeSurfer's own spread, how far its morphs move when the input's voxels change by one unit
(``docs/validation/freesurfer-mri-ca-register-clean-room.md``).
``implementation="replica"`` runs FreeSurfer's exact replica, the program ``larmorx-freesurfer``.

The atlas is a file of FreeSurfer's (``$FREESURFER_HOME/average/RB_all_2020-01-02.gca`` in recon-all),
which larmorx does not ship.
"""

from __future__ import annotations

import gzip
import os
import tempfile
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Any, Literal

import numpy as np

from larmorx import _defects, _replica
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName, RoundingName
from larmorx.freesurfer import _run

__all__ = ["CaRegisterResult", "LabelIntensity", "mri_ca_register"]

_TOOL = "mri_ca_register"


@dataclass(frozen=True)
class LabelIntensity:
    """How a structure's brightness in the atlas was matched to the head's (``align_after``): the
    atlas's mean times ``scale`` plus ``offset``; ``peak`` is the mode of the head's voxels there."""

    name: str
    scale: float
    offset: float
    peak: float


@dataclass(frozen=True)
class CaRegisterResult:
    """What ``mri_ca_register`` found and wrote.

    Attributes
    ----------
    positions
        Where each node of the atlas's grid lies in the head: ``(nx, ny, nz, 3)``, in the head's
        voxel coordinates (single precision, as the morph's file holds them).
    original
        The nodes' positions before the registration (the linear transform's), in the same form.
    labels
        Each node's structure (FreeSurfer's label numbers): ``(nx, ny, nz)``.
    spacing
        The grid's step in the atlas's voxels.
    label_intensities
        The structures' brightness (:class:`LabelIntensity`) by label number; empty where it was not
        matched.
    log
        The program's standard output.
    files
        The files written, by what they hold: ``"morph"``; ``"label_intensities"`` where the atlas's
        brightness was matched; ``"transforms"`` with ``align_before`` (each structure's own); ``"invalid"``
        and ``"status"`` with ``previous`` (the earlier morph's nodes); ``"control_points"`` with
        ``control_points``; ``"atlas"`` and ``"vector_field"`` when they were asked for. Without ``output``
        only the last two.
    implementation
        What computed them (:class:`larmorx.Implementation`: larmorx's clean room).
    """

    positions: np.ndarray
    original: np.ndarray
    labels: np.ndarray
    spacing: int
    label_intensities: dict[int, LabelIntensity]
    log: str
    files: dict[str, str]
    implementation: _replica.Implementation


def mri_ca_register(
    image: Any,
    atlas: str | os.PathLike[str],
    output: str | os.PathLike[str] | None = None,
    *,
    transform: str | os.PathLike[str] | None = None,
    mask: Any = None,
    align_after: bool = False,
    levels: int | None = None,
    averages: int | None = None,
    iterations: int | None = None,
    integration: Literal["both", "fixed", "optimal"] = "both",
    dt: float | None = None,
    momentum: float | None = None,
    tolerance: float | None = None,
    small_steps: int | None = None,
    sigma: float | None = None,
    blur: float | None = None,
    log_likelihood: float | None = None,
    label: float | None = None,
    label_distance: float | None = None,
    smoothness: float | None = None,
    scale_smoothness: int | None = None,
    jacobian: float | None = None,
    exp_k: float | None = None,
    max_gradient: float | None = None,
    folds: int | None = None,
    min_averages: int | None = None,
    reset_averages: int | None = None,
    reset: bool = False,
    regularize: float | None = None,
    regularize_mean: float | None = None,
    use_variance: bool = False,
    hemisphere: Literal["both", "left", "right"] = "both",
    cerebellum: bool = True,
    intensity_scales: Sequence[str | os.PathLike[str]] = (),
    previous: str | os.PathLike[str] | None = None,
    previous_transform: str | os.PathLike[str] | None = None,
    align_before: bool = False,
    same_start: bool = False,
    second_pass: bool = False,
    big_ventricles: bool = False,
    renormalize: Literal["map", "tissues", "subjects"] | None = None,
    intensities: str | os.PathLike[str] | None = None,
    example: tuple[Any, Any] | None = None,
    flash: bool = False,
    tissue_parameters: str | os.PathLike[str] | None = None,
    repetition_time: float | None = None,
    echo_time: float | None = None,
    flip_angle: float | None = None,
    insertions: Sequence[tuple[int, int, int, int, int, int]] = (),
    atlas_smoothing: float | None = None,
    t2_mask: tuple[Any, float] | None = None,
    aseg_mask: tuple[Any, Any, float] | None = None,
    likelihood: float | None = None,
    prior_likelihood: float | None = None,
    distance: float | None = None,
    area: float | None = None,
    relabel: bool = False,
    relabel_averages: int | None = None,
    uncompress: bool = False,
    compression_ratio: float | None = None,
    white_matter_first: bool = False,
    temporal_lobe_atlas: str | os.PathLike[str] | None = None,
    control_points: str | os.PathLike[str] | None = None,
    atlas_output: str | os.PathLike[str] | None = None,
    vector_field: str | os.PathLike[str] | None = None,
    implementation: ImplementationName = "auto",
    rounding: RoundingName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
    n_threads: int = 1,
) -> CaRegisterResult:
    """FreeSurfer's ``mri_ca_register``: the morph that carries the atlas ``atlas`` onto ``image``.

    ``image`` is a path or an in-memory image: the head after ``mri_ca_normalize`` (recon-all's
    ``norm.mgz``). ``.mgh`` and ``.mgz`` files are read as they are; any other is loaded
    (:func:`larmorx.load`) and its first volume used. ``mask`` (``-mask``), of the same kind, keeps
    the voxels where it is not 0. For an atlas of several contrasts ``image`` is a list, an image a
    contrast. ``atlas`` is a ``.gca`` or ``.gcz`` file. ``transform`` (``-T``) is
    the head's linear transform to the atlas, an ``.lta`` file (recon-all's
    ``transforms/talairach.lta``); without it the two voxel grids are taken as they are.

    ``output`` (``.m3z``, compressed, or ``.m3d``) writes the morph there, and with
    ``align_after`` the label intensities, ``<name>.label_intensities.txt``, beside it (the command
    writes them in the current folder). Without it nothing is written and the result holds everything.

    recon-all's call is ``align_after=True`` (``-align-after``: after a first, stiff registration the
    atlas's brightness is matched to the head's, structure by structure) with ``transform`` and
    ``mask``. The other options are FreeSurfer's; ``None`` leaves FreeSurfer's default
    (``docs/api/freesurfer-mri-ca-register.md`` says what each does). ``hemisphere`` keeps one
    hemisphere's structures of the atlas (``-LH``, ``-RH``), ``cerebellum=False`` removes the
    cerebellum's; ``folds`` is ``-NONEG``'s number (1, the default: no folds; 0: folds allowed while
    the registration runs). ``atlas_output`` (``-write_gca``, with ``align_after``) writes the matched
    atlas, ``vector_field`` (``-VF``) each node's displacement as text.

    ``previous`` is a morph to start from (``-X``), moved by the inverse of the transform
    ``previous_transform`` (``-L``, recon-all's longitudinal call: the subject's template's morph and the
    transform to the template). ``align_before`` matches the atlas's brightness before the first
    registration (``-align``), with ``second_pass`` twice, and then draws the nodes to where the structures
    were found, unless ``same_start`` (``-no-re-init``) or ``previous`` is given. ``big_ventricles``
    (``-bigventricles``) registers enlarged ventricles before everything else. ``renormalize`` matches it from histograms instead: of every structure
    (``"map"``), of the tissues (``"tissues"``) or of the subjects the atlas was made from (``"subjects"``).
    ``likelihood``, ``prior_likelihood`` (``-MAP``), ``distance`` and ``area`` are the weights of terms that
    recon-all leaves out.

    The result does not depend on ``n_threads`` (0: every logical CPU); a 1 mm head takes minutes.
    A run that fails raises :class:`RuntimeError` with the program's messages, a missing input
    ``FileNotFoundError``. ``implementation="replica"`` runs FreeSurfer's exact replica (the
    program ``larmorx-freesurfer``), which ``"auto"`` takes where it is found.
    """
    _defects.check(upstream_defects)
    chosen = _run.choose(_TOOL, implementation)
    n = int(n_threads)
    if n < 0:
        raise ValueError(f"n_threads must be 0 (all) or positive, not {n_threads}")
    if integration not in ("both", "fixed", "optimal"):
        raise ValueError(f"integration must be 'both', 'fixed' or 'optimal', not {integration!r}")
    if hemisphere not in ("both", "left", "right"):
        raise ValueError(f"hemisphere must be 'both', 'left' or 'right', not {hemisphere!r}")
    if atlas_output is not None and not (align_after or align_before):
        raise ValueError("atlas_output is the atlas align_after makes: give align_after=True too")
    if align_after and align_before:
        raise ValueError("align_after and align_before exclude each other")
    if previous_transform is not None and previous is None:
        raise ValueError("previous_transform moves the morph previous: give that too")
    if renormalize not in (None, "map", "tissues", "subjects"):
        raise ValueError(f"renormalize must be 'map', 'tissues' or 'subjects', not {renormalize!r}")
    if output is not None and not os.fspath(output).endswith((".m3z", ".m3d")):
        raise ValueError(f"output must end with .m3z or .m3d, not {os.fspath(output)!r}")

    args: list[str] = []
    for option, number in (
        ("-dt", dt),
        ("-M", momentum),
        ("-tol", tolerance),
        ("-S", sigma),
        ("-B", blur),
        ("-LL", log_likelihood),
        ("-LABEL", label),
        ("-LDIST", label_distance),
        ("-SMOOTH", smoothness),
        ("-J", jacobian),
        ("-K", exp_k),
        ("-MAX_GRAD", max_gradient),
        ("-GSMOOTH", atlas_smoothing),
        ("-TR", repetition_time),
        ("-TE", echo_time),
        ("-ALPHA", flip_angle),
        ("-LIKELIHOOD", likelihood),
        ("-MAP", prior_likelihood),
        ("-DIST", distance),
        ("-area", area),
        ("-rthresh", compression_ratio),
    ):
        if number is not None:
            args += [option, repr(float(number))]
    for option, count in (
        ("-levels", levels),
        ("-A", averages),
        ("-N", iterations),
        ("-SMALL", small_steps),
        ("-SCALE_SMOOTHNESS", scale_smoothness),
        ("-NONEG", folds),
        ("-MIN_AVGS", min_averages),
        ("-RESET_AVGS", reset_averages),
        ("-RELABEL_AVGS", relabel_averages),
    ):
        if count is not None:
            args += [option, str(int(count))]
    if integration != "both":
        args.append("-FIXED" if integration == "fixed" else "-OPTIMAL")
    if hemisphere != "both":
        args.append("-LH" if hemisphere == "left" else "-RH")
    for option, given in (
        ("-NOCEREBELLUM", not cerebellum),
        ("-USEVAR", use_variance),
        ("-RESET", reset),
        ("-align-after", align_after),
        ("-align", align_before),
        ("-no-re-init", same_start),
        ("-secondpassrenorm", second_pass),
        ("-bigventricles", big_ventricles),
        ("-RENORM_MAP", renormalize == "map"),
        ("-cross-sequence-new", renormalize == "tissues"),
        ("-histo-norm", renormalize == "subjects"),
        ("-FLASH", flash),
        ("-uncompress", uncompress),
        ("-WM", white_matter_first),
    ):
        if given:
            args.append(option)
    # after -align-after, which sets both to 0.5
    if regularize is not None:
        args += ["-REGULARIZE", repr(float(regularize))]
    if regularize_mean is not None:
        args += ["-REGULARIZE_MEAN", repr(float(regularize_mean))]
    for scales in intensity_scales:
        args += ["-ri", _existing(scales, "intensity scales")]
    if relabel:
        args += ["-RELABEL", "1"]
    for one in insertions:
        args += ["-INSERT", *(str(int(v)) for v in one)]
    if previous is not None:
        morph = _existing(previous, "earlier morph")
        if previous_transform is None:
            args += ["-X", morph]
        else:
            args += ["-L", morph, _existing(previous_transform, "transform")]
    for option, path, what in (
        ("-T", transform, "transform"),
        ("-RENORM", intensities, "intensities"),
        ("-FLASH_PARMS", tissue_parameters, "tissue parameters"),
        ("-TL", temporal_lobe_atlas, "temporal lobe atlas"),
        ("-TWM", control_points, "control points"),
    ):
        if path is not None:
            args += [option, _existing(path, what)]

    images = image if isinstance(image, list) else [image]
    with tempfile.TemporaryDirectory(prefix="larmorx-ca-register-") as tmp:
        # the files go beside the morph: the program names the label intensities after it and
        # writes them where it runs
        out = (
            os.path.join(tmp, "morph.m3z") if output is None else os.path.abspath(os.fspath(output))
        )
        folder, name = os.path.split(out)
        os.makedirs(folder, exist_ok=True)
        files = {"morph": out}
        base = os.path.join(folder, os.path.splitext(name)[0])
        by_structure = align_after or align_before or renormalize == "subjects"
        if by_structure or (renormalize == "map" and previous is not None):
            files["label_intensities"] = f"{base}.label_intensities.txt"
        if align_before and previous is None and len(images) == 1:
            files["transforms"] = f"{base}_array.lta"
        if previous is not None:
            files |= {"invalid": f"{base}.invalid.mgz", "status": f"{base}.status.mgz"}
        if control_points is not None:
            files["control_points"] = os.path.join(folder, "twm.morphed.mgz")
        for option, what, path in (
            ("-write_gca", "atlas", atlas_output),
            ("-VF", "vector_field", vector_field),
        ):
            if path is not None:
                files[what] = os.path.abspath(os.fspath(path))
                args += [option, files[what]]

        def volume(given: Any, name: str) -> str:
            own = os.path.join(tmp, name)
            os.mkdir(own)
            return _run.volume(given, own)

        if mask is not None:
            args += ["-mask", volume(mask, "mask")]
        if example is not None:
            args += ["-EXAMPLE", volume(example[0], "t1"), volume(example[1], "segmentation")]
        if t2_mask is not None:
            args += ["-T2MASK", volume(t2_mask[0], "t2"), repr(float(t2_mask[1]))]
        if aseg_mask is not None:
            aseg, t2, least = aseg_mask
            args += ["-AMASK", volume(aseg, "aseg"), volume(t2, "aseg-t2"), repr(float(least))]
        heads = [volume(one, f"input-{k}") for k, one in enumerate(images)]
        log, _, ran = _run.run_chosen(
            _TOOL,
            [*args, *heads, _existing(atlas, "atlas"), name],
            chosen,
            cwd=folder,
            n_threads=n,
            upstream_defects=upstream_defects,
            rounding=rounding,
        )
        original, positions, labels, spacing = _read_morph(out)
        written = {k: v for k, v in files.items() if os.path.isfile(v)}
        scales = written.get("label_intensities")
        matched = _read_intensities(scales) if scales else {}
    if output is None:
        written = {k: v for k, v in written.items() if k in ("atlas", "vector_field")}
    return CaRegisterResult(
        positions=positions,
        original=original,
        labels=labels,
        spacing=spacing,
        label_intensities=matched,
        log=log,
        files=written,
        implementation=ran,
    )


def _existing(path: str | os.PathLike[str], what: str) -> str:
    """The absolute path of an input file, or ``FileNotFoundError``."""
    full = os.path.abspath(os.fspath(path))
    if not os.path.exists(full):
        raise FileNotFoundError(f"{what} {os.fspath(path)} does not exist")
    return full


def _read_morph(path: str) -> tuple[np.ndarray, np.ndarray, np.ndarray, int]:
    """A morph file's nodes (``specs/freesurfer-mri-ca-register.md`` §3.5): their original positions,
    their positions, their labels, and the grid's step."""
    with open(path, "rb") as f:
        data = f.read()
    if data[:2] == b"\x1f\x8b":
        data = gzip.decompress(data)
    nx, ny, nz, spacing = (int(v) for v in np.frombuffer(data, ">i4", 4, 4))
    n = nx * ny * nz
    nodes = np.frombuffer(data, np.dtype([("p", ">f4", 6), ("node", ">i4", 3)]), n, 24)
    points = nodes["p"].astype(np.float32).reshape(nx, ny, nz, 6)
    # after the nodes: the tag 10 and the two images' geometries (588 bytes each), the tag 11 and the
    # nodes' type, the tag 12 and their labels
    at = 24 + n * nodes.itemsize + 4 + 2 * 588 + 12
    labels = np.frombuffer(data, ">i4", n, at).astype(np.int32).reshape(nx, ny, nz)
    return points[..., :3].copy(), points[..., 3:].copy(), labels, spacing


def _read_intensities(path: str) -> dict[int, LabelIntensity]:
    """A ``.label_intensities.txt`` file: a line per label, its number, its name (nothing for a label
    FreeSurfer's table does not name), its scale, offset and peak."""
    out = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            number, *name, scale, offset, peak = line.split()
            out[int(number)] = LabelIntensity(
                " ".join(name), float(scale), float(offset), float(peak)
            )
    return out
